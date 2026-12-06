//! Simulator thread: integrates captured mouse input into control positions
//! and keeps the simulator's ailerons, elevator and rudder in step with them.

use std::io;
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use crate::axes::Axes;
use crate::config;
use crate::logln;
use crate::simconnect::{self, Client, Recv, Transport};
use crate::state::{self, *};

const TICK: Duration = Duration::from_millis(8);
const RECONNECT_EVERY: Duration = Duration::from_secs(2);
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(3);
/// While the yoke is on, positions are re-sent this often even if unchanged,
/// so they survive an aircraft reload.
const REFRESH_EVERY: Duration = Duration::from_millis(250);

const APP_NAME: &str = "DuckYoke";
const EVENTS: [(u32, &str); 3] =
    [(1, "AXIS_AILERONS_SET"), (2, "AXIS_ELEVATOR_SET"), (3, "AXIS_RUDDER_SET")];

pub fn spawn() {
    std::thread::spawn(run);
}

fn run() {
    let mut axes = Axes::default();
    let mut client: Option<Client> = None;
    let mut sent: Option<[i32; 3]> = None;
    let mut sent_at = Instant::now();
    let mut next_connect = Instant::now();

    loop {
        let dx = ACC_DX.swap(0, Relaxed);
        let dy = ACC_DY.swap(0, Relaxed);
        let wheel = ACC_WHEEL.swap(0, Relaxed);
        let hwheel = ACC_HWHEEL.swap(0, Relaxed);
        if state::active() {
            let tuning = config::with(|c| c.tuning());
            axes.apply_mouse(dx, dy, &tuning);
            axes.apply_wheel(wheel, hwheel, &tuning);
        }
        if REQ_CENTER_ALL.swap(false, Relaxed) {
            axes = Axes::default();
        }
        if REQ_CENTER_RUDDER.swap(false, Relaxed) {
            axes.rudder = 0.0;
        }
        POS_ROLL.store((axes.roll * POS_SCALE) as i32, Relaxed);
        POS_PITCH.store((axes.pitch * POS_SCALE) as i32, Relaxed);
        POS_RUDDER.store((axes.rudder * POS_SCALE) as i32, Relaxed);

        let now = Instant::now();
        if client.is_none() && now >= next_connect {
            next_connect = now + RECONNECT_EVERY;
            let (connected, link) = connect();
            client = connected;
            state::set_link(link);
            // Connecting with the yoke off must not move the controls: treat
            // the current positions as already sent.
            sent = if ENABLED.load(Relaxed) { None } else { Some(axes.to_sim()) };
        }
        if let Some(active_client) = client.as_mut() {
            if let Err(error) = service(active_client, &axes, &mut sent, &mut sent_at) {
                logln!("simulator connection lost: {error}");
                client = None;
                state::set_link(Link::Disconnected);
                next_connect = Instant::now() + RECONNECT_EVERY;
            }
        }

        std::thread::sleep(TICK);
    }
}

/// Tries every endpoint and client identity until the simulator answers.
/// Without a client, the link state says whether anything answered at all.
fn connect() -> (Option<Client>, Link) {
    let mut refused = false;
    for endpoint in simconnect::default_endpoints() {
        for flavor in [simconnect::MSFS, simconnect::FSX_SP2] {
            // A missing pipe or closed port just means the simulator is not
            // running; that is the normal idle state and is not logged.
            let Ok(transport) = Transport::connect(&endpoint) else { break };
            state::set_link(Link::Connecting);
            refused = true;
            match Client::handshake(transport, &flavor, APP_NAME, HANDSHAKE_TIMEOUT) {
                Ok(mut client) => {
                    logln!(
                        "connected to \"{}\" version {:?} over {:?} (identity {})",
                        client.sim_name,
                        client.sim_version,
                        endpoint,
                        flavor.name
                    );
                    let mapped: io::Result<()> =
                        EVENTS.iter().try_for_each(|(id, name)| client.map_event(*id, name));
                    match mapped {
                        Ok(()) => return (Some(client), Link::Connected),
                        Err(error) => logln!("could not map the events: {error}"),
                    }
                }
                Err(error) => {
                    logln!("open refused at {:?} (identity {}): {error}", endpoint, flavor.name)
                }
            }
        }
    }
    (None, if refused { Link::Error } else { Link::Disconnected })
}

fn service(
    client: &mut Client,
    axes: &Axes,
    sent: &mut Option<[i32; 3]>,
    sent_at: &mut Instant,
) -> io::Result<()> {
    for message in client.poll()? {
        match message {
            Recv::Quit => return Err(io::Error::other("simulator closed")),
            Recv::Exception { code, send_id, index } => logln!(
                "SimConnect exception {code} ({}) on send {send_id}, index {index}",
                simconnect::exception_name(code)
            ),
            Recv::Open { .. } | Recv::Other(_) => {}
        }
    }

    let want = axes.to_sim();
    let refresh = ENABLED.load(Relaxed) && sent_at.elapsed() >= REFRESH_EVERY;
    if *sent == Some(want) && !refresh {
        return Ok(());
    }
    for (i, (event_id, _)) in EVENTS.iter().enumerate() {
        if refresh || sent.map(|s| s[i]) != Some(want[i]) {
            client.transmit(*event_id, want[i])?;
        }
    }
    *sent = Some(want);
    *sent_at = Instant::now();
    Ok(())
}
