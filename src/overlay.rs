//! On-screen indicator: a small click-through window over the simulator that
//! shows yoke and rudder position while the yoke is on.
//!
//! It always uses the dark palette. It sits on top of the simulator's image,
//! where a light panel would glare in a dark cockpit.

use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering::Relaxed;

use windows_sys::Win32::Foundation::{HINSTANCE, HWND, POINT, SIZE};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::config::{self, Anchor};
use crate::gfx::{Canvas, Rect};
use crate::state::{self, POS_PITCH, POS_ROLL, POS_RUDDER, POS_SCALE};
use crate::theme::{radius, size, space, DARK};
use crate::viz::{self, Marker};

pub const CLASS: &str = "DuckYokeIndicator";

// Layout, in logical pixels.
const PADDING: f32 = 10.0;
const YOKE_SIDE: f32 = 120.0;
const RUDDER_HEIGHT: f32 = 14.0;
const WIDTH: f32 = YOKE_SIDE + 2.0 * PADDING;
const HEIGHT: f32 = PADDING + YOKE_SIDE + space::SM + RUDDER_HEIGHT + PADDING;
/// Distance from the screen edge.
const SCREEN_MARGIN: f32 = 48.0;
const OPACITY: u8 = 235;

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn scale() -> f32 {
    unsafe { GetDpiForSystem() as f32 / 96.0 * config::with(|c| c.overlay_scale) as f32 }
}

fn pixel_size(scale: f32) -> (i32, i32) {
    ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32)
}

pub unsafe fn create(instance: HINSTANCE) -> HWND {
    CreateWindowExW(
        WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
        wide(CLASS).as_ptr(),
        wide("").as_ptr(),
        WS_POPUP,
        0,
        0,
        10,
        10,
        null_mut(),
        null_mut(),
        instance,
        null(),
    )
}

/// Sizes the indicator and moves it to its anchor on the monitor of `near`.
pub unsafe fn place(overlay: HWND, near: HWND) {
    let monitor = MonitorFromWindow(near, MONITOR_DEFAULTTOPRIMARY);
    let mut info: MONITORINFO = zeroed();
    info.cbSize = size_of::<MONITORINFO>() as u32;
    if GetMonitorInfoW(monitor, &mut info) == 0 {
        return;
    }
    let area = info.rcMonitor;
    let scale = scale();
    let (width, height) = pixel_size(scale);
    let margin = (SCREEN_MARGIN * scale).round() as i32;
    let left = area.left + margin;
    let center = (area.left + area.right - width) / 2;
    let right = area.right - margin - width;
    let top = area.top + margin;
    let bottom = area.bottom - margin - height;
    let (x, y) = match config::with(|c| c.anchor()) {
        Anchor::TopLeft => (left, top),
        Anchor::TopCenter => (center, top),
        Anchor::TopRight => (right, top),
        Anchor::BottomLeft => (left, bottom),
        Anchor::BottomCenter => (center, bottom),
        Anchor::BottomRight => (right, bottom),
    };
    SetWindowPos(overlay, HWND_TOPMOST, x, y, width, height, SWP_NOACTIVATE);
}

/// Draws the current control positions and hands the image to the window.
pub unsafe fn render(overlay: HWND) {
    let scale = scale();
    let (width, height) = pixel_size(scale);

    let mut info: BITMAPINFO = zeroed();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    let mut pixels: *mut c_void = null_mut();
    let bitmap = CreateDIBSection(null_mut(), &info, DIB_RGB_COLORS, &mut pixels, null_mut(), 0);
    if bitmap.is_null() || pixels.is_null() {
        return;
    }

    {
        let canvas = Canvas::on_pixels(pixels as *mut u8, width, height, scale);
        draw(&canvas);
    }

    let dc = CreateCompatibleDC(null_mut());
    let old_bitmap = SelectObject(dc, bitmap);
    let blend = BLENDFUNCTION {
        BlendOp: AC_SRC_OVER as u8,
        BlendFlags: 0,
        SourceConstantAlpha: 255,
        AlphaFormat: AC_SRC_ALPHA as u8,
    };
    UpdateLayeredWindow(
        overlay,
        null_mut(),
        null(),
        &SIZE { cx: width, cy: height },
        dc,
        &POINT { x: 0, y: 0 },
        0,
        &blend,
        ULW_ALPHA,
    );
    SelectObject(dc, old_bitmap);
    DeleteDC(dc);
    DeleteObject(bitmap);
}

fn draw(c: &Canvas) {
    let palette = &DARK;
    let style = viz::Style::new(palette);
    // Solid cyan: the mouse is flying the aircraft. Hollow amber: the yoke is
    // on but there is no simulator link to receive it.
    let marker = if state::connected() { Marker::Live } else { Marker::Held };
    let position = |axis: &std::sync::atomic::AtomicI32| (axis.load(Relaxed) as f64 / POS_SCALE) as f32;

    c.clear(palette.background.alpha(0));
    let frame = Rect::new(0.0, 0.0, WIDTH, HEIGHT);
    c.fill_round(frame, radius::CONTAINER, palette.surface.alpha(OPACITY));
    c.stroke_round(frame, radius::CONTAINER, palette.border, size::BORDER);

    viz::yoke(
        c,
        Rect::new(PADDING, PADDING, YOKE_SIDE, YOKE_SIDE),
        position(&POS_ROLL),
        position(&POS_PITCH),
        marker,
        &style,
    );
    viz::rudder(
        c,
        Rect::new(PADDING, PADDING + YOKE_SIDE + space::SM, YOKE_SIDE, RUDDER_HEIGHT),
        position(&POS_RUDDER),
        marker,
        &style,
    );
}
