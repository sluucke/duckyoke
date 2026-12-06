//! UI thread: owns the window, the tray icon, the keyboard shortcuts and the
//! timer that follows the simulator's focus.

use std::cell::Cell;
use std::mem::{size_of, zeroed};
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering::Relaxed;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTOPRIMARY};
use windows_sys::Win32::System::Diagnostics::Debug::Beep;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows_sys::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT,
};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::bind::Binding;
use crate::config::{self, Config};
use crate::i18n::Lang;
use crate::state::{self, *};
use crate::tray::{self, Command};
use crate::{gfx, hook, i18n, log, logln, overlay, theme, window, worker};

const APP_TITLE: &str = "DuckYoke";
const MAIN_CLASS: &str = "DuckYokeMain";
const LOG_FILE: &str = "duckyoke.log";
const INSTANCE_MUTEX: &str = "Local\\DuckYoke-instance";
/// Where the "Star on GitHub" button leads.
pub const REPOSITORY_URL: &str = "https://github.com/sluucke/duckyoke";

/// Fixed-size window with the native title bar and its controls.
const WINDOW_STYLE: u32 = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;

const TIMER_TICK: usize = 1;
const TICK_MS: u32 = 33;
/// Settings changed in the window reach the file after this pause, so that
/// dragging a slider does not write on every step.
const SAVE_DELAY: Duration = Duration::from_millis(400);

const HOTKEY_TOGGLE: i32 = 1;
const HOTKEY_CENTER: i32 = 2;
const HOTKEY_CENTER_RUDDER: i32 = 3;

// DWMWINDOWATTRIBUTE values.
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_CAPTION_COLOR: u32 = 35;
const DWMWA_TEXT_COLOR: u32 = 36;

/// Never equal to a real window handle; forces the focus check to run again.
const NO_WINDOW: HWND = usize::MAX as HWND;

struct Ui {
    overlay: Cell<HWND>,
    taskbar_created: Cell<u32>,
    last_foreground: Cell<HWND>,
    foreground_is_sim: Cell<bool>,
    hotkeys_registered: Cell<bool>,
    was_active: Cell<bool>,
    tray_shown: Cell<Option<(u16, bool, Link, Lang)>>,
    overlay_visible: Cell<bool>,
    overlay_drawn: Cell<Option<(i32, i32, i32, bool)>>,
    save_at: Cell<Option<Instant>>,
    told_about_tray: Cell<bool>,
}

thread_local! {
    // Plain `Cell`s on purpose: menus and message boxes pump messages, so the
    // window procedure re-enters while an outer call is still running.
    static UI: Ui = const {
        Ui {
            overlay: Cell::new(null_mut()),
            taskbar_created: Cell::new(0),
            last_foreground: Cell::new(NO_WINDOW),
            foreground_is_sim: Cell::new(false),
            hotkeys_registered: Cell::new(false),
            was_active: Cell::new(false),
            tray_shown: Cell::new(None),
            overlay_visible: Cell::new(false),
            overlay_drawn: Cell::new(None),
            save_at: Cell::new(None),
            told_about_tray: Cell::new(false),
        }
    };
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn exe_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|path| path.parent().map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn config_path() -> PathBuf {
    exe_dir().join(config::FILE_NAME)
}

pub fn log_path() -> PathBuf {
    exe_dir().join(LOG_FILE)
}

/// A native message box owned by `owner` (null for none). Returns the button
/// that closed it.
pub fn message_box(owner: HWND, text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(owner, wide(text).as_ptr(), wide(APP_TITLE).as_ptr(), MB_SETFOREGROUND | style) }
}

pub fn run() {
    unsafe {
        // The manifest already asks for this; the call covers a stripped one.
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Two instances would both swallow the mouse and fight over the axes,
        // so a second launch only brings the first one's window forward.
        CreateMutexW(null(), 0, wide(INSTANCE_MUTEX).as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let running = FindWindowW(wide(MAIN_CLASS).as_ptr(), null());
            if !running.is_null() {
                PostMessageW(running, WM_APP_SHOW, 0, 0);
                SetForegroundWindow(running);
            }
            return;
        }

        log::init(&log_path());
        logln!("DuckYoke {} starting", env!("CARGO_PKG_VERSION"));

        let config_error = match config::load_or_create(&config_path()) {
            Ok(loaded) => {
                config::install(loaded);
                None
            }
            Err(error) => {
                logln!("invalid settings, using the defaults: {error}");
                config::install(Config::default());
                Some(error)
            }
        };
        theme::apply(config::with(|c| c.theme()));
        i18n::set(config::with(|c| c.lang()));
        gfx::startup();

        let instance = GetModuleHandleW(null());
        register_class(instance, MAIN_CLASS, main_proc, true);
        register_class(instance, overlay::CLASS, overlay_proc, false);

        let hwnd = CreateWindowExW(
            0,
            wide(MAIN_CLASS).as_ptr(),
            wide(APP_TITLE).as_ptr(),
            WINDOW_STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            message_box(null_mut(), i18n::t().error_window, MB_OK | MB_ICONERROR);
            return;
        }
        MAIN_HWND.store(hwnd as isize, Relaxed);
        size_window(hwnd, GetDpiForWindow(hwnd), None);
        style_title_bar(hwnd);

        UI.with(|ui| {
            ui.overlay.set(overlay::create(instance));
            ui.taskbar_created.set(RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        });
        tray::add(hwnd);

        hook::spawn();
        worker::spawn();
        SetTimer(hwnd, TIMER_TICK, TICK_MS, None);

        if let Some(error) = config_error {
            message_box(
                null_mut(),
                &i18n::fill(
                    i18n::t().error_config_default,
                    &[("file", config::FILE_NAME), ("error", &error)],
                ),
                MB_OK | MB_ICONWARNING,
            );
        }
        if config::with(|c| c.start_minimized) {
            UI.with(|ui| ui.told_about_tray.set(true));
            tray::notification(
                hwnd,
                &match config::with(|c| c.toggle.clone()) {
                    key if key.is_empty() => i18n::t().note_in_tray.to_string(),
                    key => i18n::fill(i18n::t().note_in_tray_key, &[("key", &key)]),
                },
            );
        } else {
            show_window(hwnd);
        }

        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }
        logln!("exiting");
    }
}

unsafe fn register_class(
    instance: HINSTANCE,
    name: &str,
    procedure: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    with_icon: bool,
) {
    let name = wide(name);
    let mut class: WNDCLASSEXW = zeroed();
    class.cbSize = size_of::<WNDCLASSEXW>() as u32;
    class.lpfnWndProc = Some(procedure);
    class.hInstance = instance;
    class.lpszClassName = name.as_ptr();
    class.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    if with_icon {
        class.hIcon = tray::load_icon(tray::ICON_APP, GetSystemMetrics(SM_CXICON));
        class.hIconSm = tray::load_icon(tray::ICON_APP, GetSystemMetrics(SM_CXSMICON));
    }
    RegisterClassExW(&class);
}

/// Gives the window its fixed client size at `dpi`. Without an `origin` the
/// window is centred on its monitor's work area.
unsafe fn size_window(hwnd: HWND, dpi: u32, origin: Option<(i32, i32)>) {
    let (client_width, client_height) = window::client_size(dpi);
    let mut frame = RECT { left: 0, top: 0, right: client_width, bottom: client_height };
    AdjustWindowRectExForDpi(&mut frame, WINDOW_STYLE, 0, 0, dpi);
    let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
    let (x, y) = origin.unwrap_or_else(|| {
        let mut info: MONITORINFO = zeroed();
        info.cbSize = size_of::<MONITORINFO>() as u32;
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY), &mut info);
        let work = info.rcWork;
        ((work.left + work.right - width) / 2, (work.top + work.bottom - height) / 2)
    });
    SetWindowPos(hwnd, null_mut(), x, y, width, height, SWP_NOZORDER | SWP_NOACTIVATE);
}

/// Makes the native title bar follow the theme. Windows 10 only honours the
/// dark-mode flag; the colours need Windows 11.
unsafe fn style_title_bar(hwnd: HWND) {
    let palette = theme::current();
    let set = |attribute: u32, value: u32| {
        DwmSetWindowAttribute(hwnd, attribute, &value as *const u32 as *const _, size_of::<u32>() as u32);
    };
    set(DWMWA_USE_IMMERSIVE_DARK_MODE, theme::is_dark() as u32);
    set(DWMWA_CAPTION_COLOR, palette.background.colorref());
    set(DWMWA_TEXT_COLOR, palette.foreground.colorref());
    set(DWMWA_BORDER_COLOR, palette.border.colorref());
}

unsafe fn show_window(hwnd: HWND) {
    ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
    SetForegroundWindow(hwnd);
}

/// Closing the window does not exit: the yoke keeps working from the tray.
unsafe fn hide_window(hwnd: HWND) {
    ShowWindow(hwnd, SW_HIDE);
    flush_config(hwnd);
    if !UI.with(|ui| ui.told_about_tray.replace(true)) {
        tray::notification(hwnd, i18n::t().note_still_running);
    }
}

unsafe extern "system" fn overlay_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    DefWindowProcW(hwnd, message, wparam, lparam)
}

unsafe extern "system" fn main_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        WM_HOTKEY => {
            match wparam as i32 {
                HOTKEY_TOGGLE => toggle(),
                HOTKEY_CENTER => REQ_CENTER_ALL.store(true, Relaxed),
                HOTKEY_CENTER_RUDDER => REQ_CENTER_RUDDER.store(true, Relaxed),
                _ => {}
            }
            0
        }
        WM_APP_TOGGLE => {
            toggle();
            0
        }
        WM_APP_SHOW => {
            show_window(hwnd);
            0
        }
        tray::WM_APP_TRAY => {
            match lparam as u32 & 0xFFFF {
                WM_LBUTTONUP => show_window(hwnd),
                WM_RBUTTONUP => tray_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_TIMER if wparam == TIMER_TICK => {
            tick(hwnd);
            0
        }
        WM_CLOSE => {
            hide_window(hwnd);
            0
        }
        WM_DESTROY => {
            flush_config(hwnd);
            tray::remove(hwnd);
            PostQuitMessage(0);
            0
        }
        // Windows' light / dark setting changed.
        WM_SETTINGCHANGE => {
            let before = (theme::is_dark(), theme::taskbar_dark());
            theme::apply(config::with(|c| c.theme()));
            if before != (theme::is_dark(), theme::taskbar_dark()) {
                style_title_bar(hwnd);
                window::invalidate(hwnd);
            }
            DefWindowProcW(hwnd, message, wparam, lparam)
        }
        WM_DPICHANGED => {
            let suggested = &*(lparam as *const RECT);
            gfx::release_fonts();
            size_window(hwnd, (wparam & 0xFFFF) as u32, Some((suggested.left, suggested.top)));
            window::invalidate(hwnd);
            0
        }
        _ => {
            // Explorer restarted: the tray lost our icon.
            let taskbar_created = UI.with(|ui| ui.taskbar_created.get());
            if taskbar_created != 0 && message == taskbar_created {
                tray::add(hwnd);
                return 0;
            }
            match window::handle(hwnd, message, wparam, lparam) {
                Some(result) => result,
                None => DefWindowProcW(hwnd, message, wparam, lparam),
            }
        }
    }
}

unsafe fn tray_menu(hwnd: HWND) {
    match tray::menu(hwnd) {
        Some(Command::Open) => show_window(hwnd),
        Some(Command::Toggle) => toggle(),
        Some(Command::Center) => REQ_CENTER_ALL.store(true, Relaxed),
        Some(Command::OpenConfig) => {
            flush_config(hwnd);
            open(&config_path().to_string_lossy());
        }
        Some(Command::Reload) => reload(hwnd),
        Some(Command::OpenLog) => open(&log_path().to_string_lossy()),
        Some(Command::Exit) => {
            DestroyWindow(hwnd);
        }
        None => {}
    }
}

pub fn toggle() {
    let on = !ENABLED.load(Relaxed);
    if on {
        state::clear_accumulators();
    }
    ENABLED.store(on, Relaxed);
    let (center_on_disable, sound) = config::with(|c| (c.center_on_disable, c.sound));
    if !on && center_on_disable {
        REQ_CENTER_ALL.store(true, Relaxed);
    }
    if sound {
        std::thread::spawn(move || unsafe {
            Beep(if on { 880 } else { 440 }, 70);
        });
    }
    logln!("yoke {}", if on { "ON" } else { "off" });
}

unsafe fn tick(hwnd: HWND) {
    UI.with(|ui| {
        let foreground = GetForegroundWindow();
        if foreground != ui.last_foreground.get() {
            ui.last_foreground.set(foreground);
            let process = process_file_name(foreground);
            let is_sim = config::with(|c| {
                c.sim_processes.iter().any(|name| name.eq_ignore_ascii_case(&process))
            });
            if is_sim != ui.foreground_is_sim.get() {
                if is_sim {
                    logln!("simulator has focus ({process})");
                } else {
                    logln!("simulator lost focus");
                }
            }
            ui.foreground_is_sim.set(is_sim);
        }
        SIM_FOCUSED.store(ui.foreground_is_sim.get(), Relaxed);

        // The shortcuts are held only while the simulator has focus, so the
        // same key combinations keep working in every other program. They are
        // also released while the window records a new one.
        let want_hotkeys = state::gate_open() && !SUSPEND_HOTKEYS.load(Relaxed);
        if want_hotkeys != ui.hotkeys_registered.get() {
            ui.hotkeys_registered.set(want_hotkeys);
            if want_hotkeys {
                let failed = register_hotkeys(hwnd);
                logln!("keyboard shortcuts active");
                if !failed.is_empty() {
                    tray::notification(
                        hwnd,
                        &i18n::fill(i18n::t().note_shortcut_taken, &[("keys", &failed.join(", "))]),
                    );
                }
            } else {
                unregister_hotkeys(hwnd);
            }
        }

        let active = state::active();
        if active && !ui.was_active.get() && LOCK_CURSOR.load(Relaxed) {
            center_cursor(foreground);
        }
        ui.was_active.set(active);

        let tray_now = Some(tray::snapshot());
        if tray_now != ui.tray_shown.get() {
            ui.tray_shown.set(tray_now);
            tray::update(hwnd);
        }

        let indicator = ui.overlay.get();
        let visible = active && config::with(|c| c.overlay);
        if visible != ui.overlay_visible.get() {
            ui.overlay_visible.set(visible);
            if visible {
                overlay::place(indicator, foreground);
                overlay::render(indicator);
                ui.overlay_drawn.set(None);
                ShowWindow(indicator, SW_SHOWNOACTIVATE);
            } else {
                ShowWindow(indicator, SW_HIDE);
            }
        }
        if visible {
            let drawn = Some((
                POS_ROLL.load(Relaxed),
                POS_PITCH.load(Relaxed),
                POS_RUDDER.load(Relaxed),
                state::connected(),
            ));
            if drawn != ui.overlay_drawn.get() {
                ui.overlay_drawn.set(drawn);
                overlay::render(indicator);
            }
        }

        if ui.save_at.get().is_some_and(|at| Instant::now() >= at) {
            flush_config(hwnd);
        }
    });
    window::refresh(hwnd);
}

/// File name of the executable that owns `hwnd`, or an empty string.
unsafe fn process_file_name(hwnd: HWND) -> String {
    let mut process_id = 0u32;
    GetWindowThreadProcessId(hwnd, &mut process_id);
    if process_id == 0 {
        return String::new();
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, process_id);
    if process.is_null() {
        return String::new();
    }
    let mut buffer = [0u16; 1024];
    let mut length = buffer.len() as u32;
    let ok = QueryFullProcessImageNameW(process, 0, buffer.as_mut_ptr(), &mut length);
    CloseHandle(process);
    if ok == 0 {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buffer[..length as usize]);
    path.rsplit(['/', std::path::MAIN_SEPARATOR]).next().unwrap_or("").to_string()
}

/// Parks the cursor in the middle of the simulator window so that captured
/// movement has room in every direction.
unsafe fn center_cursor(window: HWND) {
    let mut rect: RECT = zeroed();
    if !window.is_null() && GetWindowRect(window, &mut rect) != 0 {
        SetCursorPos((rect.left + rect.right) / 2, (rect.top + rect.bottom) / 2);
    }
}

// --- shortcuts ---------------------------------------------------------------

/// Registers the keyboard shortcuts; returns the ones Windows refused.
unsafe fn register_hotkeys(hwnd: HWND) -> Vec<String> {
    unregister_hotkeys(hwnd);
    let (bindings, texts) = config::with(|c| {
        (c.bindings(), [c.toggle.clone(), c.center.clone(), c.center_rudder.clone()])
    });
    let all = [
        (HOTKEY_TOGGLE, bindings.toggle),
        (HOTKEY_CENTER, bindings.center),
        (HOTKEY_CENTER_RUDDER, bindings.center_rudder),
    ];
    let mut failed = Vec::new();
    for ((id, binding), text) in all.into_iter().zip(texts) {
        if let Binding::Key { mods, vk } = binding {
            if RegisterHotKey(hwnd, id, mods | MOD_NOREPEAT, vk) == 0 {
                logln!("shortcut {text} refused by Windows");
                failed.push(text);
            }
        }
    }
    failed
}

unsafe fn unregister_hotkeys(hwnd: HWND) {
    for id in [HOTKEY_TOGGLE, HOTKEY_CENTER, HOTKEY_CENTER_RUDDER] {
        UnregisterHotKey(hwnd, id);
    }
}

// --- configuration -------------------------------------------------------------

/// Makes `new` the live configuration and updates whatever depends on the
/// values that changed. With `persist`, the file is rewritten shortly after.
pub unsafe fn apply_config(hwnd: HWND, new: Config, persist: bool) {
    let old = config::with(|c| c.clone());
    if old == new {
        return;
    }
    config::install(new.clone());
    UI.with(|ui| {
        if (&old.toggle, &old.center, &old.center_rudder) != (&new.toggle, &new.center, &new.center_rudder) {
            // The next timer tick registers the new shortcuts.
            unregister_hotkeys(hwnd);
            ui.hotkeys_registered.set(false);
        }
        if old.sim_processes != new.sim_processes {
            ui.last_foreground.set(NO_WINDOW);
        }
        if (old.overlay, &old.overlay_anchor, old.overlay_scale)
            != (new.overlay, &new.overlay_anchor, new.overlay_scale)
        {
            // The next timer tick places and draws the indicator again.
            ui.overlay_visible.set(false);
            ShowWindow(ui.overlay.get(), SW_HIDE);
        }
        if persist {
            ui.save_at.set(Some(Instant::now() + SAVE_DELAY));
        }
    });
    if old.theme != new.theme {
        theme::apply(new.theme());
        style_title_bar(hwnd);
    }
    // The window repaints below; the tray tooltip follows on the next tick.
    i18n::set(new.lang());
    window::invalidate(hwnd);
}

/// Writes pending window changes to the settings file now.
pub unsafe fn flush_config(hwnd: HWND) {
    if UI.with(|ui| ui.save_at.take()).is_none() {
        return;
    }
    if let Err(error) = config::save(&config_path(), &config::with(|c| c.clone())) {
        logln!("{error}");
        tray::notification(hwnd, &i18n::fill(i18n::t().note_save_failed, &[("error", &error)]));
    }
}

/// Reads the settings file again, for changes made by hand.
unsafe fn reload(hwnd: HWND) {
    UI.with(|ui| ui.save_at.set(None));
    match config::load_or_create(&config_path()) {
        Ok(loaded) => {
            apply_config(hwnd, loaded, false);
            logln!("settings reloaded");
            tray::notification(hwnd, i18n::t().note_reloaded);
        }
        Err(error) => {
            message_box(
                null_mut(),
                &i18n::fill(
                    i18n::t().error_config_kept,
                    &[("file", config::FILE_NAME), ("error", &error)],
                ),
                MB_OK | MB_ICONWARNING,
            );
        }
    }
}

/// Opens a file or a web address with the program Windows associates with it.
pub unsafe fn open(target: &str) {
    ShellExecuteW(
        null_mut(),
        wide("open").as_ptr(),
        wide(target).as_ptr(),
        null(),
        null(),
        SW_SHOWNORMAL,
    );
}
