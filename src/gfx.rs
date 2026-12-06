//! Drawing layer for every DuckYoke surface.
//!
//! Shapes are anti-aliased by the GDI+ flat API; text is drawn by GDI so that
//! it gets ClearType and the real Segoe UI Variable weights. Callers work in
//! logical pixels: the canvas multiplies by the DPI scale and snaps edges to
//! device pixels, so one-pixel borders stay sharp at any scale.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::ptr::null_mut;
use std::sync::OnceLock;

use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::{DrawIconEx, DI_NORMAL, HICON};

use crate::theme::{Color, Family, TextStyle};

type Handle = *mut c_void;

#[repr(C)]
struct StartupInput {
    version: u32,
    debug_callback: *const c_void,
    suppress_background_thread: i32,
    suppress_external_codecs: i32,
}

const SMOOTHING_ANTI_ALIAS: i32 = 4;
const PIXEL_OFFSET_HALF: i32 = 4;
const UNIT_PIXEL: i32 = 2;
const FLUSH_SYNC: i32 = 1;
const PIXEL_FORMAT_32BPP_PARGB: i32 = 0x000E_200B;

#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const StartupInput, output: *mut c_void) -> i32;
    fn GdipCreateFromHDC(dc: HDC, graphics: *mut Handle) -> i32;
    fn GdipDeleteGraphics(graphics: Handle) -> i32;
    fn GdipSetSmoothingMode(graphics: Handle, mode: i32) -> i32;
    fn GdipSetPixelOffsetMode(graphics: Handle, mode: i32) -> i32;
    fn GdipFlush(graphics: Handle, intention: i32) -> i32;
    fn GdipGraphicsClear(graphics: Handle, color: u32) -> i32;
    fn GdipCreateSolidFill(color: u32, brush: *mut Handle) -> i32;
    fn GdipDeleteBrush(brush: Handle) -> i32;
    fn GdipCreatePen1(color: u32, width: f32, unit: i32, pen: *mut Handle) -> i32;
    fn GdipDeletePen(pen: Handle) -> i32;
    fn GdipCreatePath(fill_mode: i32, path: *mut Handle) -> i32;
    fn GdipDeletePath(path: Handle) -> i32;
    fn GdipAddPathArc(path: Handle, x: f32, y: f32, w: f32, h: f32, start: f32, sweep: f32) -> i32;
    fn GdipAddPathRectangle(path: Handle, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipClosePathFigure(path: Handle) -> i32;
    fn GdipFillPath(graphics: Handle, brush: Handle, path: Handle) -> i32;
    fn GdipDrawPath(graphics: Handle, pen: Handle, path: Handle) -> i32;
    fn GdipFillRectangle(graphics: Handle, brush: Handle, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipFillEllipse(graphics: Handle, brush: Handle, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipDrawEllipse(graphics: Handle, pen: Handle, x: f32, y: f32, w: f32, h: f32) -> i32;
    fn GdipCreateBitmapFromScan0(
        width: i32,
        height: i32,
        stride: i32,
        format: i32,
        scan0: *mut u8,
        bitmap: *mut Handle,
    ) -> i32;
    fn GdipGetImageGraphicsContext(image: Handle, graphics: *mut Handle) -> i32;
    fn GdipDisposeImage(image: Handle) -> i32;
}

/// Starts GDI+. Call once, before the first [`Canvas`].
pub fn startup() {
    let input = StartupInput {
        version: 1,
        debug_callback: null_mut(),
        suppress_background_thread: 0,
        suppress_external_codecs: 0,
    };
    let mut token = 0usize;
    unsafe {
        GdiplusStartup(&mut token, &input, null_mut());
    }
}

/// A rectangle in logical pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect { x, y, w, h }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center_x(&self) -> f32 {
        self.x + self.w / 2.0
    }

    pub fn center_y(&self) -> f32 {
        self.y + self.h / 2.0
    }

    /// Shrinks every side by `d`.
    pub fn inset(self, d: f32) -> Rect {
        Rect::new(self.x + d, self.y + d, (self.w - 2.0 * d).max(0.0), (self.h - 2.0 * d).max(0.0))
    }

    /// Grows every side by `d`.
    pub fn outset(self, d: f32) -> Rect {
        self.inset(-d)
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

pub struct Canvas {
    /// Null for a canvas over raw pixels, which cannot draw text or icons.
    dc: HDC,
    graphics: Handle,
    image: Handle,
    scale: f32,
    old_font: HGDIOBJ,
}

impl Canvas {
    /// Draws into a device context.
    ///
    /// # Safety
    /// `dc` must stay valid for the life of the canvas.
    pub unsafe fn on_dc(dc: HDC, scale: f32) -> Canvas {
        let mut graphics = null_mut();
        GdipCreateFromHDC(dc, &mut graphics);
        let old_font = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
        SetBkMode(dc, TRANSPARENT as _);
        let canvas = Canvas { dc, graphics, image: null_mut(), scale, old_font };
        canvas.configure();
        canvas
    }

    /// Draws into a top-down 32-bit premultiplied-alpha pixel buffer, for
    /// per-pixel-alpha layered windows. Shapes only.
    ///
    /// # Safety
    /// `pixels` must point to `width * height` writable pixels that outlive
    /// the canvas.
    pub unsafe fn on_pixels(pixels: *mut u8, width: i32, height: i32, scale: f32) -> Canvas {
        let mut image = null_mut();
        GdipCreateBitmapFromScan0(width, height, width * 4, PIXEL_FORMAT_32BPP_PARGB, pixels, &mut image);
        let mut graphics = null_mut();
        GdipGetImageGraphicsContext(image, &mut graphics);
        let canvas = Canvas { dc: null_mut(), graphics, image, scale, old_font: null_mut() };
        canvas.configure();
        canvas
    }

    fn configure(&self) {
        unsafe {
            GdipSetSmoothingMode(self.graphics, SMOOTHING_ANTI_ALIAS);
            // Integer coordinates then fall on pixel edges, so snapped shapes
            // have hard edges and only curves are anti-aliased.
            GdipSetPixelOffsetMode(self.graphics, PIXEL_OFFSET_HALF);
        }
    }

    /// Logical pixels to device pixels, snapped to the pixel grid.
    fn px(&self, v: f32) -> f32 {
        (v * self.scale).round()
    }

    /// Device rectangle with both edges snapped.
    fn device(&self, r: Rect) -> (f32, f32, f32, f32) {
        let (x, y) = (self.px(r.x), self.px(r.y));
        (x, y, self.px(r.right()) - x, self.px(r.bottom()) - y)
    }

    /// A stroke width in device pixels, never thinner than one.
    fn stroke(&self, width: f32) -> f32 {
        (width * self.scale).round().max(1.0)
    }

    fn fill(&self, color: Color, draw: impl FnOnce(Handle)) {
        unsafe {
            let mut brush = null_mut();
            GdipCreateSolidFill(color.argb(), &mut brush);
            draw(brush);
            GdipDeleteBrush(brush);
        }
    }

    fn pen(&self, color: Color, width: f32, draw: impl FnOnce(Handle)) {
        unsafe {
            let mut pen = null_mut();
            GdipCreatePen1(color.argb(), width, UNIT_PIXEL, &mut pen);
            draw(pen);
            GdipDeletePen(pen);
        }
    }

    /// Fills the whole surface, replacing alpha as well.
    pub fn clear(&self, color: Color) {
        unsafe {
            GdipGraphicsClear(self.graphics, color.argb());
        }
    }

    pub fn fill_rect(&self, r: Rect, color: Color) {
        let (x, y, w, h) = self.device(r);
        self.fill(color, |brush| unsafe {
            GdipFillRectangle(self.graphics, brush, x, y, w, h);
        });
    }

    pub fn fill_round(&self, r: Rect, radius: f32, color: Color) {
        let (x, y, w, h) = self.device(r);
        self.fill(color, |brush| unsafe {
            let path = rounded_path(x, y, w, h, radius * self.scale);
            GdipFillPath(self.graphics, brush, path);
            GdipDeletePath(path);
        });
    }

    /// Outlines `r`; the stroke lies entirely inside the rectangle.
    pub fn stroke_round(&self, r: Rect, radius: f32, color: Color, width: f32) {
        let (x, y, w, h) = self.device(r);
        let stroke = self.stroke(width);
        let half = stroke / 2.0;
        self.pen(color, stroke, |pen| unsafe {
            let path = rounded_path(
                x + half,
                y + half,
                w - stroke,
                h - stroke,
                (radius * self.scale - half).max(0.0),
            );
            GdipDrawPath(self.graphics, pen, path);
            GdipDeletePath(path);
        });
    }

    /// A filled shape with an optional one-pixel border.
    pub fn panel(&self, r: Rect, radius: f32, fill: Color, border: Option<Color>) {
        self.fill_round(r, radius, fill);
        if let Some(border) = border {
            self.stroke_round(r, radius, border, crate::theme::size::BORDER);
        }
    }

    pub fn fill_circle(&self, cx: f32, cy: f32, radius: f32, color: Color) {
        let s = self.scale;
        self.fill(color, |brush| unsafe {
            GdipFillEllipse(
                self.graphics,
                brush,
                (cx - radius) * s,
                (cy - radius) * s,
                radius * 2.0 * s,
                radius * 2.0 * s,
            );
        });
    }

    /// Outlines a circle; the stroke lies inside `radius`.
    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, color: Color, width: f32) {
        let s = self.scale;
        let stroke = width * s;
        let r = radius * s - stroke / 2.0;
        self.pen(color, stroke, |pen| unsafe {
            GdipDrawEllipse(self.graphics, pen, cx * s - r, cy * s - r, r * 2.0, r * 2.0);
        });
    }

    /// One line of text, vertically centred in `r`, ellipsized if too long.
    pub fn text(&self, r: Rect, text: &str, style: TextStyle, color: Color, align: Align) {
        let align = match align {
            Align::Left => DT_LEFT,
            Align::Center => DT_CENTER,
            Align::Right => DT_RIGHT,
        };
        self.draw_text(r, text, style, color, align | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS);
    }

    /// Text wrapped at word boundaries, from the top of `r`.
    pub fn paragraph(&self, r: Rect, text: &str, style: TextStyle, color: Color) {
        self.draw_text(r, text, style, color, DT_LEFT | DT_WORDBREAK);
    }

    fn draw_text(&self, r: Rect, text: &str, style: TextStyle, color: Color, format: u32) {
        if self.dc.is_null() || text.is_empty() {
            return;
        }
        let mut rect = RECT {
            left: self.px(r.x) as i32,
            top: self.px(r.y) as i32,
            right: self.px(r.right()) as i32,
            bottom: self.px(r.bottom()) as i32,
        };
        let wide: Vec<u16> = text.encode_utf16().collect();
        unsafe {
            // GDI+ may still hold batched drawing for this device context.
            GdipFlush(self.graphics, FLUSH_SYNC);
            SelectObject(self.dc, font(style, self.scale));
            SetTextColor(self.dc, color.colorref());
            DrawTextW(self.dc, wide.as_ptr(), wide.len() as i32, &mut rect, format | DT_NOPREFIX);
        }
    }

    /// Width of one line of text, in logical pixels.
    pub fn text_width(&self, text: &str, style: TextStyle) -> f32 {
        if self.dc.is_null() || text.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let mut extent = windows_sys::Win32::Foundation::SIZE { cx: 0, cy: 0 };
        unsafe {
            SelectObject(self.dc, font(style, self.scale));
            GetTextExtentPoint32W(self.dc, wide.as_ptr(), wide.len() as i32, &mut extent);
        }
        extent.cx as f32 / self.scale
    }

    /// An icon glyph centred in `r`.
    pub fn glyph(&self, r: Rect, glyph: char, style: TextStyle, color: Color) {
        let mut buffer = [0u8; 4];
        self.text(r, glyph.encode_utf8(&mut buffer), style, color, Align::Center);
    }

    /// A brand icon, drawn at `size` logical pixels.
    pub fn icon(&self, icon: HICON, x: f32, y: f32, size: f32) {
        if self.dc.is_null() || icon.is_null() {
            return;
        }
        let side = self.px(size) as i32;
        unsafe {
            GdipFlush(self.graphics, FLUSH_SYNC);
            DrawIconEx(self.dc, self.px(x) as i32, self.px(y) as i32, icon, side, side, 0, null_mut(), DI_NORMAL);
        }
    }
}

impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            GdipFlush(self.graphics, FLUSH_SYNC);
            GdipDeleteGraphics(self.graphics);
            if !self.image.is_null() {
                GdipDisposeImage(self.image);
            }
            if !self.dc.is_null() {
                SelectObject(self.dc, self.old_font);
            }
        }
    }
}

/// Builds a rounded rectangle in device pixels. The caller deletes the path.
unsafe fn rounded_path(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Handle {
    let mut path = null_mut();
    GdipCreatePath(0, &mut path);
    let (w, h) = (w.max(0.0), h.max(0.0));
    let radius = radius.min(w / 2.0).min(h / 2.0);
    if radius < 0.75 {
        GdipAddPathRectangle(path, x, y, w, h);
    } else {
        let d = radius * 2.0;
        GdipAddPathArc(path, x, y, d, d, 180.0, 90.0);
        GdipAddPathArc(path, x + w - d, y, d, d, 270.0, 90.0);
        GdipAddPathArc(path, x + w - d, y + h - d, d, d, 0.0, 90.0);
        GdipAddPathArc(path, x, y + h - d, d, d, 90.0, 90.0);
        GdipClosePathFigure(path);
    }
    path
}

// --- fonts -------------------------------------------------------------------

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

unsafe fn create_font(face: &[u16], height: i32, weight: i32) -> HFONT {
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as _,
        OUT_DEFAULT_PRECIS as _,
        CLIP_DEFAULT_PRECIS as _,
        CLEARTYPE_QUALITY as _,
        DEFAULT_PITCH as _,
        face.as_ptr(),
    )
}

/// True when Windows resolves `face` to itself and not to a substitute.
fn face_installed(face: &str) -> bool {
    unsafe {
        let dc = CreateCompatibleDC(null_mut());
        let font = create_font(&wide(face), 16, 400);
        let old = SelectObject(dc, font);
        let mut actual = [0u16; 64];
        let length = GetTextFaceW(dc, actual.len() as i32, actual.as_mut_ptr());
        SelectObject(dc, old);
        DeleteObject(font);
        DeleteDC(dc);
        let actual = String::from_utf16_lossy(&actual[..(length.max(1) - 1) as usize]);
        actual.eq_ignore_ascii_case(face)
    }
}

/// Typeface for a family: the preferred face, or the fallback every supported
/// Windows version has.
fn face(family: Family) -> &'static [u16] {
    static FACES: OnceLock<[Vec<u16>; 4]> = OnceLock::new();
    let faces = FACES.get_or_init(|| {
        let pick = |preferred: &str, fallback: &str| {
            wide(if face_installed(preferred) { preferred } else { fallback })
        };
        [
            pick("Segoe UI Variable Text", "Segoe UI"),
            pick("Segoe UI Variable Display", "Segoe UI"),
            pick("Cascadia Mono", "Consolas"),
            pick("Segoe Fluent Icons", "Segoe MDL2 Assets"),
        ]
    });
    &faces[match family {
        Family::Ui => 0,
        Family::Display => 1,
        Family::Mono => 2,
        Family::Icon => 3,
    }]
}

thread_local! {
    static FONTS: RefCell<HashMap<(TextStyle, i32), HFONT>> = RefCell::new(HashMap::new());
}

fn font(style: TextStyle, scale: f32) -> HFONT {
    let (family, size, weight) = style.spec();
    let height = (size * scale).round() as i32;
    FONTS.with(|fonts| {
        *fonts
            .borrow_mut()
            .entry((style, height))
            .or_insert_with(|| unsafe { create_font(face(family), height, weight) })
    })
}

/// Frees the cached fonts, for when the DPI changes.
pub fn release_fonts() {
    FONTS.with(|fonts| {
        for (_, font) in fonts.borrow_mut().drain() {
            unsafe {
                DeleteObject(font);
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rect_geometry() {
        let r = Rect::new(10.0, 20.0, 100.0, 40.0);
        assert_eq!((r.right(), r.bottom()), (110.0, 60.0));
        assert_eq!((r.center_x(), r.center_y()), (60.0, 40.0));
        assert_eq!(r.inset(4.0), Rect::new(14.0, 24.0, 92.0, 32.0));
        assert_eq!(r.outset(2.0), Rect::new(8.0, 18.0, 104.0, 44.0));
        assert!(r.contains(10.0, 20.0));
        assert!(!r.contains(110.0, 20.0));
        assert!(!r.contains(9.9, 30.0));
    }
}
