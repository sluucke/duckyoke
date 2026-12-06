//! Native SimConnect client.
//!
//! Speaks the SimConnect wire protocol straight to the simulator's named pipe
//! (or local TCP port), so no `SimConnect.dll` is needed. Only the three calls
//! a yoke needs are implemented: open, map a client event, transmit an event.

use std::fs::{File, OpenOptions};
use std::io::{self, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::os::windows::io::AsRawHandle;
use std::ptr::null_mut;
use std::time::{Duration, Instant};

use windows_sys::Win32::System::Pipes::PeekNamedPipe;

const HEADER_LEN: usize = 16;
const RECV_HEADER_LEN: usize = 12;
const MAX_PACKET: usize = 1 << 20;

const PACKET_OPEN: u32 = 0x01;
const PACKET_MAP_CLIENT_EVENT: u32 = 0x04;
const PACKET_TRANSMIT_CLIENT_EVENT: u32 = 0x05;

const RECV_ID_EXCEPTION: u32 = 1;
const RECV_ID_OPEN: u32 = 2;
const RECV_ID_QUIT: u32 = 3;

const OBJECT_ID_USER: u32 = 0;
const GROUP_PRIORITY_HIGHEST: u32 = 1;
const EVENT_FLAG_GROUPID_IS_PRIORITY: u32 = 0x10;

/// Client identity announced in the open packet. The simulator accepts the
/// identity of its own SDK and, for old add-ons, the FSX one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flavor {
    pub name: &'static str,
    pub protocol: u32,
    pub alias: [u8; 3],
    pub version: [u32; 4],
}

pub const MSFS: Flavor =
    Flavor { name: "MSFS", protocol: 4, alias: *b"HK\0", version: [11, 0, 62651, 3] };
pub const FSX_SP2: Flavor =
    Flavor { name: "FSX SP2", protocol: 4, alias: *b"XSF", version: [10, 0, 61259, 0] };

#[derive(Clone, Debug, PartialEq)]
pub enum Endpoint {
    Pipe(String),
    Tcp(SocketAddr),
}

/// Where a local simulator listens with its stock `SimConnect.xml`.
pub fn default_endpoints() -> Vec<Endpoint> {
    vec![
        Endpoint::Pipe(r"\\.\pipe\Microsoft Flight Simulator\SimConnect".into()),
        Endpoint::Pipe(r"\\.\pipe\Custom\SimConnect".into()),
        Endpoint::Tcp(SocketAddr::from(([127, 0, 0, 1], 500))),
    ]
}

#[derive(Debug, PartialEq)]
pub enum Recv {
    Open { app_name: String, app_version: [u32; 4] },
    Quit,
    Exception { code: u32, send_id: u32, index: u32 },
    Other(u32),
}

pub fn exception_name(code: u32) -> &'static str {
    match code {
        1 => "ERROR",
        2 => "SIZE_MISMATCH",
        3 => "UNRECOGNIZED_ID",
        4 => "UNOPENED",
        5 => "VERSION_MISMATCH",
        7 => "NAME_UNRECOGNIZED",
        9 => "EVENT_ID_DUPLICATE",
        _ => "?",
    }
}

pub fn encode_packet(protocol: u32, packet_type: u32, send_id: u32, payload: &[u8]) -> Vec<u8> {
    let mut packet = Vec::with_capacity(HEADER_LEN + payload.len());
    packet.extend_from_slice(&((HEADER_LEN + payload.len()) as u32).to_le_bytes());
    packet.extend_from_slice(&protocol.to_le_bytes());
    packet.extend_from_slice(&(0xF000_0000 | packet_type).to_le_bytes());
    packet.extend_from_slice(&send_id.to_le_bytes());
    packet.extend_from_slice(payload);
    packet
}

/// Fixed 256-byte, NUL-padded string field.
fn string256(text: &str) -> [u8; 256] {
    let mut field = [0u8; 256];
    let bytes = text.as_bytes();
    let len = bytes.len().min(255);
    field[..len].copy_from_slice(&bytes[..len]);
    field
}

pub fn open_payload(app_name: &str, flavor: &Flavor) -> Vec<u8> {
    let mut p = Vec::with_capacity(280);
    p.extend_from_slice(&string256(app_name));
    p.extend_from_slice(&0u32.to_le_bytes());
    p.push(0);
    p.extend_from_slice(&flavor.alias);
    for part in flavor.version {
        p.extend_from_slice(&part.to_le_bytes());
    }
    p
}

pub fn map_event_payload(event_id: u32, event_name: &str) -> Vec<u8> {
    let mut p = Vec::with_capacity(260);
    p.extend_from_slice(&event_id.to_le_bytes());
    p.extend_from_slice(&string256(event_name));
    p
}

pub fn transmit_payload(event_id: u32, value: i32) -> Vec<u8> {
    let mut p = Vec::with_capacity(20);
    p.extend_from_slice(&OBJECT_ID_USER.to_le_bytes());
    p.extend_from_slice(&event_id.to_le_bytes());
    p.extend_from_slice(&value.to_le_bytes());
    p.extend_from_slice(&GROUP_PRIORITY_HIGHEST.to_le_bytes());
    p.extend_from_slice(&EVENT_FLAG_GROUPID_IS_PRIORITY.to_le_bytes());
    p
}

fn u32_at(bytes: &[u8], offset: usize) -> u32 {
    bytes
        .get(offset..offset + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .unwrap_or(0)
}

fn decode(packet: &[u8]) -> Recv {
    let body = &packet[RECV_HEADER_LEN..];
    match u32_at(packet, 8) {
        RECV_ID_OPEN => {
            let name = &body[..body.len().min(256)];
            let end = name.iter().position(|&b| b == 0).unwrap_or(name.len());
            Recv::Open {
                app_name: String::from_utf8_lossy(&name[..end]).into_owned(),
                app_version: [
                    u32_at(body, 256),
                    u32_at(body, 260),
                    u32_at(body, 264),
                    u32_at(body, 268),
                ],
            }
        }
        RECV_ID_QUIT => Recv::Quit,
        RECV_ID_EXCEPTION => Recv::Exception {
            code: u32_at(body, 0),
            send_id: u32_at(body, 4),
            index: u32_at(body, 8),
        },
        other => Recv::Other(other),
    }
}

/// Removes every complete packet from the front of `buffer`.
pub fn drain_packets(buffer: &mut Vec<u8>) -> io::Result<Vec<Recv>> {
    let mut out = Vec::new();
    loop {
        if buffer.len() < RECV_HEADER_LEN {
            return Ok(out);
        }
        let size = u32_at(buffer, 0) as usize;
        if !(RECV_HEADER_LEN..=MAX_PACKET).contains(&size) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("SimConnect packet with an invalid size ({size})"),
            ));
        }
        if buffer.len() < size {
            return Ok(out);
        }
        out.push(decode(&buffer[..size]));
        buffer.drain(..size);
    }
}

pub enum Transport {
    Pipe(File),
    Tcp(TcpStream),
}

impl Transport {
    pub fn connect(endpoint: &Endpoint) -> io::Result<Transport> {
        match endpoint {
            Endpoint::Pipe(path) => {
                OpenOptions::new().read(true).write(true).open(path).map(Transport::Pipe)
            }
            Endpoint::Tcp(address) => {
                let stream = TcpStream::connect_timeout(address, Duration::from_millis(300))?;
                stream.set_nodelay(true)?;
                Ok(Transport::Tcp(stream))
            }
        }
    }

    fn send(&mut self, data: &[u8]) -> io::Result<()> {
        match self {
            Transport::Pipe(file) => file.write_all(data),
            Transport::Tcp(stream) => stream.write_all(data),
        }
    }

    /// Appends whatever the simulator already sent, without waiting for more.
    fn receive_available(&mut self, out: &mut Vec<u8>) -> io::Result<()> {
        let mut chunk = [0u8; 4096];
        match self {
            Transport::Pipe(file) => loop {
                let mut available = 0u32;
                let ok = unsafe {
                    PeekNamedPipe(
                        file.as_raw_handle() as _,
                        null_mut(),
                        0,
                        null_mut(),
                        &mut available,
                        null_mut(),
                    )
                };
                if ok == 0 {
                    return Err(io::Error::last_os_error());
                }
                if available == 0 {
                    return Ok(());
                }
                let want = (available as usize).min(chunk.len());
                let got = file.read(&mut chunk[..want])?;
                if got == 0 {
                    return Err(io::ErrorKind::UnexpectedEof.into());
                }
                out.extend_from_slice(&chunk[..got]);
            },
            Transport::Tcp(stream) => {
                stream.set_nonblocking(true)?;
                let result = loop {
                    match stream.read(&mut chunk) {
                        Ok(0) => break Err(io::ErrorKind::UnexpectedEof.into()),
                        Ok(got) => out.extend_from_slice(&chunk[..got]),
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => break Ok(()),
                        Err(e) => break Err(e),
                    }
                };
                stream.set_nonblocking(false)?;
                result
            }
        }
    }
}

pub struct Client {
    transport: Transport,
    protocol: u32,
    send_id: u32,
    received: Vec<u8>,
    pub sim_name: String,
    pub sim_version: [u32; 4],
}

impl Client {
    /// Sends the open packet and waits for the simulator to acknowledge it.
    pub fn handshake(
        transport: Transport,
        flavor: &Flavor,
        app_name: &str,
        timeout: Duration,
    ) -> io::Result<Client> {
        let mut client = Client {
            transport,
            protocol: flavor.protocol,
            send_id: 1,
            received: Vec::new(),
            sim_name: String::new(),
            sim_version: [0; 4],
        };
        client.send(PACKET_OPEN, &open_payload(app_name, flavor))?;

        let deadline = Instant::now() + timeout;
        loop {
            for message in client.poll()? {
                match message {
                    Recv::Open { app_name, app_version } => {
                        client.sim_name = app_name;
                        client.sim_version = app_version;
                        return Ok(client);
                    }
                    Recv::Exception { code, .. } => {
                        return Err(io::Error::other(format!(
                            "the simulator refused the session: exception {code} ({})",
                            exception_name(code)
                        )));
                    }
                    Recv::Quit => return Err(io::Error::other("simulator is closing")),
                    Recv::Other(_) => {}
                }
            }
            if Instant::now() >= deadline {
                return Err(io::Error::new(io::ErrorKind::TimedOut, "no answer to the open request"));
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn send(&mut self, packet_type: u32, payload: &[u8]) -> io::Result<()> {
        let packet = encode_packet(self.protocol, packet_type, self.send_id, payload);
        self.send_id = self.send_id.wrapping_add(1);
        self.transport.send(&packet)
    }

    pub fn map_event(&mut self, event_id: u32, event_name: &str) -> io::Result<()> {
        self.send(PACKET_MAP_CLIENT_EVENT, &map_event_payload(event_id, event_name))
    }

    pub fn transmit(&mut self, event_id: u32, value: i32) -> io::Result<()> {
        self.send(PACKET_TRANSMIT_CLIENT_EVENT, &transmit_payload(event_id, value))
    }

    /// Messages the simulator sent since the last call. Never blocks.
    pub fn poll(&mut self) -> io::Result<Vec<Recv>> {
        self.transport.receive_available(&mut self.received)?;
        drain_packets(&mut self.received)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn recv_packet(id: u32, body: &[u8]) -> Vec<u8> {
        let mut p = Vec::new();
        p.extend_from_slice(&((RECV_HEADER_LEN + body.len()) as u32).to_le_bytes());
        p.extend_from_slice(&4u32.to_le_bytes());
        p.extend_from_slice(&id.to_le_bytes());
        p.extend_from_slice(body);
        p
    }

    fn open_body(name: &str, version: [u32; 4]) -> Vec<u8> {
        let mut body = string256(name).to_vec();
        for part in version {
            body.extend_from_slice(&part.to_le_bytes());
        }
        body.extend_from_slice(&[0u8; 24]);
        body
    }

    #[test]
    fn packet_header_layout() {
        let packet = encode_packet(4, 0x05, 7, &[0xAA, 0xBB]);
        assert_eq!(
            packet,
            [
                18, 0, 0, 0, // total size
                4, 0, 0, 0, // protocol
                0x05, 0, 0, 0xF0, // type
                7, 0, 0, 0, // send id
                0xAA, 0xBB,
            ]
        );
    }

    #[test]
    fn open_payload_layout() {
        let p = open_payload("duckduck-yoke", &MSFS);
        assert_eq!(p.len(), 280);
        assert_eq!(&p[..13], b"duckduck-yoke");
        assert!(p[13..260].iter().all(|&b| b == 0));
        assert_eq!(&p[260..264], [0, b'H', b'K', 0]);
        assert_eq!(u32_at(&p, 264), 11);
        assert_eq!(u32_at(&p, 268), 0);
        assert_eq!(u32_at(&p, 272), 62651);
        assert_eq!(u32_at(&p, 276), 3);

        let fsx = open_payload("x", &FSX_SP2);
        assert_eq!(&fsx[260..264], [0, b'X', b'S', b'F']);
    }

    #[test]
    fn event_payload_layouts() {
        let map = map_event_payload(3, "AXIS_RUDDER_SET");
        assert_eq!(map.len(), 260);
        assert_eq!(u32_at(&map, 0), 3);
        assert_eq!(&map[4..19], b"AXIS_RUDDER_SET");
        assert_eq!(map[19], 0);

        let tx = transmit_payload(2, -16383);
        assert_eq!(tx.len(), 20);
        assert_eq!(u32_at(&tx, 0), 0);
        assert_eq!(u32_at(&tx, 4), 2);
        assert_eq!(u32_at(&tx, 8), (-16383i32) as u32);
        assert_eq!(u32_at(&tx, 12), 1);
        assert_eq!(u32_at(&tx, 16), 0x10);
    }

    #[test]
    fn drains_whole_packets_and_keeps_the_partial_tail() {
        let mut buffer = recv_packet(RECV_ID_OPEN, &open_body("KittyHawk", [11, 0, 282174, 999]));
        buffer.extend(recv_packet(RECV_ID_EXCEPTION, &[7, 0, 0, 0, 42, 0, 0, 0, 1, 0, 0, 0]));
        buffer.extend(recv_packet(99, &[]));
        buffer.extend(recv_packet(RECV_ID_QUIT, &[]));
        buffer.extend_from_slice(&[12, 0, 0]);

        let messages = drain_packets(&mut buffer).unwrap();
        assert_eq!(
            messages,
            vec![
                Recv::Open { app_name: "KittyHawk".into(), app_version: [11, 0, 282174, 999] },
                Recv::Exception { code: 7, send_id: 42, index: 1 },
                Recv::Other(99),
                Recv::Quit,
            ]
        );
        assert_eq!(buffer, [12, 0, 0]);
    }

    #[test]
    fn rejects_a_corrupt_length() {
        let mut buffer = vec![3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert!(drain_packets(&mut buffer).is_err());
    }

    fn read_packet(stream: &mut TcpStream) -> (u32, u32, Vec<u8>) {
        let mut header = [0u8; HEADER_LEN];
        stream.read_exact(&mut header).unwrap();
        let size = u32_at(&header, 0) as usize;
        let mut payload = vec![0u8; size - HEADER_LEN];
        stream.read_exact(&mut payload).unwrap();
        (u32_at(&header, 8), u32_at(&header, 12), payload)
    }

    /// Runs the real client against a stand-in simulator on a local socket.
    #[test]
    fn client_talks_to_a_fake_simulator() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();

        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut seen = Vec::new();

            let (kind, send_id, payload) = read_packet(&mut stream);
            assert_eq!((kind, send_id), (0xF000_0001, 1));
            assert_eq!(payload, open_payload("test", &MSFS));
            stream
                .write_all(&recv_packet(RECV_ID_OPEN, &open_body("SunRise", [12, 1, 0, 0])))
                .unwrap();

            for _ in 0..4 {
                let (kind, _, payload) = read_packet(&mut stream);
                seen.push((kind, payload));
            }
            stream.write_all(&recv_packet(RECV_ID_QUIT, &[])).unwrap();
            seen
        });

        let transport = Transport::connect(&Endpoint::Tcp(address)).unwrap();
        let mut client =
            Client::handshake(transport, &MSFS, "test", Duration::from_secs(5)).unwrap();
        assert_eq!(client.sim_name, "SunRise");
        assert_eq!(client.sim_version, [12, 1, 0, 0]);

        client.map_event(1, "AXIS_AILERONS_SET").unwrap();
        client.map_event(2, "AXIS_ELEVATOR_SET").unwrap();
        client.map_event(3, "AXIS_RUDDER_SET").unwrap();
        client.transmit(3, 8000).unwrap();

        let seen = server.join().unwrap();
        assert_eq!(seen[0], (0xF000_0004, map_event_payload(1, "AXIS_AILERONS_SET")));
        assert_eq!(seen[2], (0xF000_0004, map_event_payload(3, "AXIS_RUDDER_SET")));
        assert_eq!(seen[3], (0xF000_0005, transmit_payload(3, 8000)));

        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            match client.poll() {
                Ok(messages) if messages.contains(&Recv::Quit) => break,
                Ok(_) => assert!(Instant::now() < deadline, "QUIT never arrived"),
                // The fake simulator hangs up right after QUIT.
                Err(_) => break,
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn handshake_fails_when_the_simulator_refuses() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            read_packet(&mut stream);
            stream
                .write_all(&recv_packet(RECV_ID_EXCEPTION, &[5, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0]))
                .unwrap();
            // Keep the socket open until the client has read the refusal.
            let _ = stream.read(&mut [0u8; 1]);
        });

        let transport = Transport::connect(&Endpoint::Tcp(address)).unwrap();
        let result = Client::handshake(transport, &MSFS, "test", Duration::from_secs(5));
        assert!(result.is_err_and(|e| e.to_string().contains("VERSION_MISMATCH")));
        server.join().unwrap();
    }
}
