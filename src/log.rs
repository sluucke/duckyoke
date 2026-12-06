//! Minimal timestamped log file, rewritten on every start.

use std::fs::File;
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

use windows_sys::Win32::System::SystemInformation::GetLocalTime;

static FILE: Mutex<Option<File>> = Mutex::new(None);

pub fn init(path: &Path) {
    if let Ok(mut guard) = FILE.lock() {
        *guard = File::create(path).ok();
    }
}

pub fn write(message: &str) {
    let Ok(mut guard) = FILE.lock() else { return };
    let Some(file) = guard.as_mut() else { return };
    let mut t = unsafe { std::mem::zeroed() };
    unsafe { GetLocalTime(&mut t) };
    let _ = writeln!(
        file,
        "{:02}:{:02}:{:02}.{:03} {}",
        t.wHour, t.wMinute, t.wSecond, t.wMilliseconds, message
    );
}

#[macro_export]
macro_rules! logln {
    ($($arg:tt)*) => {
        $crate::log::write(&format!($($arg)*))
    };
}
