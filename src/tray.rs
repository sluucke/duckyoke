//! System tray: the DuckYoke brand icons, the tooltip, notifications and the
//! menu. The icons are the provided `.ico` files, embedded as resources.

use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::null;
use std::sync::atomic::Ordering::Relaxed;

use windows_sys::Win32::Foundation::{HWND, POINT};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIIF_LARGE_ICON, NIIF_USER,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::{self, TrayStyle};
use crate::i18n::{self, Lang};
use crate::state::{self, Link, ENABLED};
use crate::theme;

/// Resource ids, mirrored from `assets/duckyoke.rc`.
pub const ICON_APP: u16 = 1;
const ICON_TRAY_COLOR: u16 = 2;
/// White duck, for dark taskbars.
const ICON_TRAY_ON_DARK: u16 = 3;
/// Navy duck, for light taskbars.
const ICON_TRAY_ON_LIGHT: u16 = 4;
const ICON_TRAY_INACTIVE: u16 = 5;
const ICON_TRAY_YOKE: u16 = 6;

pub const WM_APP_TRAY: u32 = WM_APP + 2;

/// A choice from the tray menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Open = 1,
    Toggle,
    Center,
    OpenConfig,
    Reload,
    OpenLog,
    Exit,
}

impl Command {
    const ALL: [Command; 7] = [
        Command::Open,
        Command::Toggle,
        Command::Center,
        Command::OpenConfig,
        Command::Reload,
        Command::OpenLog,
        Command::Exit,
    ];
}

/// Which icon the tray shows:
/// the duck holding the yoke while the yoke is on, the grey duck while there
/// is no simulator, otherwise the idle duck in the user's chosen style.
pub fn icon_id(enabled: bool, link: Link, style: TrayStyle, taskbar_dark: bool) -> u16 {
    if enabled {
        ICON_TRAY_YOKE
    } else if link != Link::Connected {
        ICON_TRAY_INACTIVE
    } else if style == TrayStyle::Color {
        ICON_TRAY_COLOR
    } else if taskbar_dark {
        ICON_TRAY_ON_DARK
    } else {
        ICON_TRAY_ON_LIGHT
    }
}

thread_local! {
    static ICONS: RefCell<HashMap<(u16, i32), HICON>> = RefCell::new(HashMap::new());
}

/// Loads an embedded icon at `size` pixels, choosing the closest frame.
pub fn load_icon(id: u16, size: i32) -> HICON {
    ICONS.with(|icons| {
        *icons.borrow_mut().entry((id, size)).or_insert_with(|| unsafe {
            LoadImageW(GetModuleHandleW(null()), id as usize as *const u16, IMAGE_ICON, size, size, 0)
        })
    })
}

fn copy_wide(target: &mut [u16], text: &str) {
    let units: Vec<u16> = text.encode_utf16().take(target.len() - 1).collect();
    target[..units.len()].copy_from_slice(&units);
    target[units.len()] = 0;
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn data(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data: NOTIFYICONDATAW = zeroed();
    data.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data
}

/// The link state in words, in the current language.
pub fn link_label(link: Link) -> &'static str {
    let t = i18n::t();
    match link {
        Link::Connected => t.link_connected,
        Link::Connecting => t.link_connecting,
        Link::Disconnected => t.link_disconnected,
        Link::Error => t.link_error,
    }
}

/// What the tray currently shows; compare to know when to call [`update`].
pub fn snapshot() -> (u16, bool, Link, Lang) {
    let enabled = ENABLED.load(Relaxed);
    let link = state::link();
    let style = config::with(|c| c.tray_style());
    (icon_id(enabled, link, style, theme::taskbar_dark()), enabled, link, i18n::current())
}

unsafe fn notify(hwnd: HWND, action: u32) {
    let (icon, enabled, link, _) = snapshot();
    let t = i18n::t();
    let mut data = data(hwnd);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_APP_TRAY;
    data.hIcon = load_icon(icon, GetSystemMetrics(SM_CXSMICON));
    copy_wide(
        &mut data.szTip,
        &format!(
            "DuckYoke\n{}: {}\n{}: {}",
            t.yoke,
            if enabled { t.yoke_on } else { t.yoke_off },
            t.simulator,
            link_label(link)
        ),
    );
    Shell_NotifyIconW(action, &data);
}

pub unsafe fn add(hwnd: HWND) {
    notify(hwnd, NIM_ADD);
}

pub unsafe fn update(hwnd: HWND) {
    notify(hwnd, NIM_MODIFY);
}

pub unsafe fn remove(hwnd: HWND) {
    Shell_NotifyIconW(NIM_DELETE, &data(hwnd));
}

/// A notification from the tray icon, with the brand icon.
pub unsafe fn notification(hwnd: HWND, text: &str) {
    let mut data = data(hwnd);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON;
    data.hBalloonIcon = load_icon(ICON_APP, GetSystemMetrics(SM_CXICON));
    copy_wide(&mut data.szInfoTitle, "DuckYoke");
    copy_wide(&mut data.szInfo, text);
    Shell_NotifyIconW(NIM_MODIFY, &data);
}

/// Shows the tray menu and waits for a choice.
pub unsafe fn menu(hwnd: HWND) -> Option<Command> {
    let t = i18n::t();
    let (toggle_key, center_key) = config::with(|c| (c.toggle.clone(), c.center.clone()));
    let enabled = ENABLED.load(Relaxed);
    let with_key = |label: &str, key: &str| {
        if key.is_empty() {
            label.to_string()
        } else {
            format!("{label}\t{key}")
        }
    };

    let menu = CreatePopupMenu();
    let item = |menu: HMENU, command: Command, label: &str| {
        AppendMenuW(menu, MF_STRING, command as usize, wide(label).as_ptr());
    };
    item(menu, Command::Open, t.menu_open);
    SetMenuDefaultItem(menu, Command::Open as u32, 0);
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    item(menu, Command::Toggle, &with_key(if enabled { t.turn_off } else { t.turn_on }, &toggle_key));
    item(menu, Command::Center, &with_key(t.key_center, &center_key));
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    // Status line: information only.
    let status = format!("{}: {}", t.simulator, link_label(state::link()));
    AppendMenuW(menu, MF_STRING | MF_GRAYED, 0, wide(&status).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    let files = CreatePopupMenu();
    item(files, Command::OpenConfig, t.menu_open_file);
    item(files, Command::Reload, t.menu_reload);
    item(files, Command::OpenLog, t.open_log);
    AppendMenuW(menu, MF_POPUP, files as usize, wide(t.menu_settings).as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    item(menu, Command::Exit, t.menu_exit);

    let mut cursor = POINT { x: 0, y: 0 };
    GetCursorPos(&mut cursor);
    // Without foreground status the menu would not close on an outside click.
    SetForegroundWindow(hwnd);
    let chosen = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
        cursor.x,
        cursor.y,
        0,
        hwnd,
        null(),
    );
    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(menu);
    Command::ALL.into_iter().find(|command| *command as i32 == chosen)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_icon_follows_state() {
        use Link::*;
        // Yoke on: always the duck holding the yoke.
        for link in [Disconnected, Connecting, Connected, Error] {
            assert_eq!(icon_id(true, link, TrayStyle::Auto, true), ICON_TRAY_YOKE);
        }
        // No simulator: grey duck, whatever the style.
        for link in [Disconnected, Connecting, Error] {
            assert_eq!(icon_id(false, link, TrayStyle::Color, false), ICON_TRAY_INACTIVE);
        }
        // Idle and connected: the style decides, and "auto" matches the taskbar.
        assert_eq!(icon_id(false, Connected, TrayStyle::Auto, true), ICON_TRAY_ON_DARK);
        assert_eq!(icon_id(false, Connected, TrayStyle::Auto, false), ICON_TRAY_ON_LIGHT);
        assert_eq!(icon_id(false, Connected, TrayStyle::Color, true), ICON_TRAY_COLOR);
    }
}
