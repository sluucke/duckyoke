//! State shared between the UI thread, the mouse hook thread and the
//! simulator thread. Everything is a plain atomic so the hook never blocks.

use std::sync::atomic::{
    AtomicBool, AtomicI32, AtomicIsize, AtomicU32, AtomicU8, Ordering::Relaxed,
};

/// Posted to the main window when a mouse button bound to "toggle" is pressed.
pub const WM_APP_TOGGLE: u32 = 0x8000 + 1;
/// Posted by a second instance: bring the running window to the front.
pub const WM_APP_SHOW: u32 = 0x8000 + 3;

/// The user switched the yoke on.
pub static ENABLED: AtomicBool = AtomicBool::new(false);
/// The simulator owns the foreground window.
pub static SIM_FOCUSED: AtomicBool = AtomicBool::new(false);
/// The UI is recording a new shortcut, so the registered ones must not fire.
pub static SUSPEND_HOTKEYS: AtomicBool = AtomicBool::new(false);

/// State of the SimConnect link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Link {
    /// No simulator endpoint answers.
    Disconnected = 0,
    /// An endpoint answered and the handshake is running.
    Connecting = 1,
    Connected = 2,
    /// An endpoint answered but refused the session.
    Error = 3,
}

static LINK: AtomicU8 = AtomicU8::new(Link::Disconnected as u8);

pub fn link() -> Link {
    match LINK.load(Relaxed) {
        1 => Link::Connecting,
        2 => Link::Connected,
        3 => Link::Error,
        _ => Link::Disconnected,
    }
}

pub fn set_link(link: Link) {
    LINK.store(link as u8, Relaxed);
}

pub fn connected() -> bool {
    link() == Link::Connected
}

/// Mirrors of config values the hook reads on every mouse event.
pub static REQUIRE_FOCUS: AtomicBool = AtomicBool::new(true);
pub static LOCK_CURSOR: AtomicBool = AtomicBool::new(true);
pub static ACCEPT_INJECTED: AtomicBool = AtomicBool::new(false);
pub static BTN_TOGGLE: AtomicU32 = AtomicU32::new(0);
pub static BTN_CENTER: AtomicU32 = AtomicU32::new(0);
pub static BTN_CENTER_RUDDER: AtomicU32 = AtomicU32::new(0);

/// Mouse movement and wheel units captured by the hook, not yet applied.
pub static ACC_DX: AtomicI32 = AtomicI32::new(0);
pub static ACC_DY: AtomicI32 = AtomicI32::new(0);
pub static ACC_WHEEL: AtomicI32 = AtomicI32::new(0);
pub static ACC_HWHEEL: AtomicI32 = AtomicI32::new(0);

pub static REQ_CENTER_ALL: AtomicBool = AtomicBool::new(false);
pub static REQ_CENTER_RUDDER: AtomicBool = AtomicBool::new(false);

/// Current control positions scaled by [`POS_SCALE`], for the indicator.
pub const POS_SCALE: f64 = 10_000.0;
pub static POS_ROLL: AtomicI32 = AtomicI32::new(0);
pub static POS_PITCH: AtomicI32 = AtomicI32::new(0);
pub static POS_RUDDER: AtomicI32 = AtomicI32::new(0);

pub static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);

/// Mouse capture is allowed in the window that currently has focus.
pub fn gate_open() -> bool {
    SIM_FOCUSED.load(Relaxed) || !REQUIRE_FOCUS.load(Relaxed)
}

/// The mouse is driving the controls right now.
pub fn active() -> bool {
    ENABLED.load(Relaxed) && gate_open()
}

pub fn clear_accumulators() {
    ACC_DX.store(0, Relaxed);
    ACC_DY.store(0, Relaxed);
    ACC_WHEEL.store(0, Relaxed);
    ACC_HWHEEL.store(0, Relaxed);
}
