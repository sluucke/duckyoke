//! Global low-level mouse hook.
//!
//! While the yoke is active the hook captures mouse movement and wheel
//! rotation and keeps them from reaching the simulator: the cursor stays put
//! and the wheel no longer zooms. When the yoke is off every event passes
//! through untouched.
//!
//! The callback only touches atomics. Windows silently removes a low-level
//! hook whose callback is slow, so it runs on its own thread and never waits.

use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetCursorPos, GetMessageW, PostMessageW, SetWindowsHookExW,
    UnhookWindowsHookEx, LLMHF_INJECTED, MSLLHOOKSTRUCT, WH_MOUSE_LL, WM_MBUTTONDOWN,
    WM_MBUTTONUP, WM_MOUSEHWHEEL, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_XBUTTONDOWN, WM_XBUTTONUP,
};

use crate::bind::MouseButton;
use crate::logln;
use crate::state::{self, *};

/// Buttons whose press was swallowed, one bit per button code. The matching
/// release is swallowed too, so the simulator never sees half a click.
static SWALLOWED: AtomicU32 = AtomicU32::new(0);

pub fn spawn() {
    std::thread::spawn(|| unsafe {
        let hook = SetWindowsHookExW(WH_MOUSE_LL, Some(hook_proc), GetModuleHandleW(null()), 0);
        if hook.is_null() {
            logln!("ERROR: could not install the mouse hook");
            return;
        }
        logln!("mouse hook installed");
        let mut message = std::mem::zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {}
        UnhookWindowsHookEx(hook);
    });
}

unsafe extern "system" fn hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == 0 && handle(wparam as u32, &*(lparam as *const MSLLHOOKSTRUCT)) {
        return 1;
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}

/// Returns `true` when the event must not reach any other program.
fn handle(message: u32, info: &MSLLHOOKSTRUCT) -> bool {
    // Synthetic input is not the user's hand, unless the user opted in
    // (remote-play tools deliver every mouse event this way).
    if info.flags & LLMHF_INJECTED != 0 && !ACCEPT_INJECTED.load(Relaxed) {
        return false;
    }
    match message {
        WM_MOUSEMOVE => {
            if !state::active() {
                return false;
            }
            // The hook runs before the cursor moves, so the distance to the
            // current cursor position is exactly this event's movement.
            let mut cursor = POINT { x: 0, y: 0 };
            if unsafe { GetCursorPos(&mut cursor) } == 0 {
                return false;
            }
            ACC_DX.fetch_add(info.pt.x - cursor.x, Relaxed);
            ACC_DY.fetch_add(info.pt.y - cursor.y, Relaxed);
            LOCK_CURSOR.load(Relaxed)
        }
        WM_MOUSEWHEEL | WM_MOUSEHWHEEL => {
            if !state::active() {
                return false;
            }
            let units = (info.mouseData >> 16) as u16 as i16 as i32;
            let accumulator = if message == WM_MOUSEWHEEL { &ACC_WHEEL } else { &ACC_HWHEEL };
            accumulator.fetch_add(units, Relaxed);
            true
        }
        WM_MBUTTONDOWN | WM_XBUTTONDOWN => {
            let Some(button) = button_code(message, info) else { return false };
            let handled = on_button_down(button);
            if handled {
                SWALLOWED.fetch_or(1 << button, Relaxed);
            }
            handled
        }
        WM_MBUTTONUP | WM_XBUTTONUP => {
            let Some(button) = button_code(message, info) else { return false };
            let bit = 1 << button;
            SWALLOWED.fetch_and(!bit, Relaxed) & bit != 0
        }
        _ => false,
    }
}

fn button_code(message: u32, info: &MSLLHOOKSTRUCT) -> Option<u32> {
    let button = match message {
        WM_MBUTTONDOWN | WM_MBUTTONUP => MouseButton::Middle,
        _ => match info.mouseData >> 16 {
            1 => MouseButton::X1,
            2 => MouseButton::X2,
            _ => return None,
        },
    };
    Some(button as u32)
}

fn on_button_down(button: u32) -> bool {
    if button == BTN_TOGGLE.load(Relaxed) && state::gate_open() {
        unsafe { PostMessageW(MAIN_HWND.load(Relaxed) as HWND, WM_APP_TOGGLE, 0, 0) };
        return true;
    }
    if !state::active() {
        return false;
    }
    if button == BTN_CENTER.load(Relaxed) {
        REQ_CENTER_ALL.store(true, Relaxed);
        return true;
    }
    if button == BTN_CENTER_RUDDER.load(Relaxed) {
        REQ_CENTER_RUDDER.store(true, Relaxed);
        return true;
    }
    false
}
