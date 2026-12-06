//! Design tokens. Every colour, size and duration used by the UI comes from
//! this module; see DESIGN_SYSTEM.md for the rules on how to use them.
//!
//! The scales are a catalogue: a token may exist before a screen needs it.
#![allow(dead_code)]

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn hex(rgb: u32) -> Color {
        Color { r: (rgb >> 16) as u8, g: (rgb >> 8) as u8, b: rgb as u8, a: 255 }
    }

    pub const fn alpha(self, a: u8) -> Color {
        Color { a, ..self }
    }

    /// GDI `COLORREF` (0x00BBGGRR).
    pub const fn colorref(self) -> u32 {
        self.r as u32 | (self.g as u32) << 8 | (self.b as u32) << 16
    }

    /// GDI+ ARGB.
    pub const fn argb(self) -> u32 {
        (self.a as u32) << 24 | (self.r as u32) << 16 | (self.g as u32) << 8 | self.b as u32
    }

    /// `t = 0` is `self`, `t = 1` is `other`.
    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let channel = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * t).round() as u8;
        Color {
            r: channel(self.r, other.r),
            g: channel(self.g, other.g),
            b: channel(self.b, other.b),
            a: 255,
        }
    }
}

/// Brand colours. Components use the semantic [`Palette`], not these.
pub mod brand {
    use super::Color;

    pub const MIDNIGHT_NAVY: Color = Color::hex(0x0F3251);
    pub const FLIGHT_CYAN: Color = Color::hex(0x1FC6E4);
    pub const SKY_CYAN: Color = Color::hex(0x26DAF3);
    pub const DEEP_CYAN: Color = Color::hex(0x00ABC9);
    pub const DUCK_ORANGE: Color = Color::hex(0xFF9002);
    pub const DEEP_ORANGE: Color = Color::hex(0xE96B00);
    pub const CLOUD_WHITE: Color = Color::hex(0xFAFBFD);
    pub const DARK_SURFACE: Color = Color::hex(0x10263A);
    pub const LIGHT_SURFACE: Color = Color::hex(0xF1F6FA);
    pub const INACTIVE_GRAY: Color = Color::hex(0x8A96A3);
}

/// Semantic colours of one theme.
pub struct Palette {
    pub background: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_hover: Color,
    pub border: Color,
    /// Primary text.
    pub foreground: Color,
    /// Secondary text.
    pub secondary_foreground: Color,
    /// Muted text: captions, units, placeholders. Not for text on
    /// `surface_elevated`, where it misses WCAG AA in the dark theme.
    pub muted_foreground: Color,
    /// Interactive accent (cyan family).
    pub primary: Color,
    pub primary_hover: Color,
    pub primary_pressed: Color,
    /// Text and icons on top of `primary`.
    pub primary_foreground: Color,
    /// Brand accent (orange). Reference markers only, never interaction.
    pub secondary: Color,
    pub success: Color,
    pub warning: Color,
    pub destructive: Color,
    pub info: Color,
    pub disabled: Color,
    /// Keyboard focus ring.
    pub ring: Color,
}

pub static DARK: Palette = Palette {
    background: brand::DARK_SURFACE,
    surface: Color::hex(0x142D43),
    surface_elevated: Color::hex(0x19364D),
    surface_hover: Color::hex(0x203D55),
    border: Color::hex(0x29455D),
    foreground: brand::CLOUD_WHITE,
    secondary_foreground: Color::hex(0xA4B5C5),
    muted_foreground: brand::INACTIVE_GRAY,
    primary: brand::FLIGHT_CYAN,
    primary_hover: brand::SKY_CYAN,
    primary_pressed: brand::DEEP_CYAN,
    primary_foreground: brand::DARK_SURFACE,
    secondary: brand::DUCK_ORANGE,
    success: Color::hex(0x22C55E),
    warning: Color::hex(0xF59E0B),
    // The guideline's error red (#EF4444) reaches only 4.1:1 on the dark
    // surfaces; this lighter step of the same red keeps destructive labels
    // above WCAG AA.
    destructive: Color::hex(0xF87171),
    info: Color::hex(0x38BDF8),
    disabled: brand::INACTIVE_GRAY,
    ring: brand::SKY_CYAN,
};

/// The semantic colours are darker here so that state text keeps WCAG AA
/// contrast on white.
pub static LIGHT: Palette = Palette {
    background: brand::LIGHT_SURFACE,
    surface: Color::hex(0xFFFFFF),
    surface_elevated: Color::hex(0xFFFFFF),
    surface_hover: Color::hex(0xE8F0F6),
    border: Color::hex(0xD6E0E9),
    foreground: brand::MIDNIGHT_NAVY,
    secondary_foreground: Color::hex(0x52687B),
    // The guideline's muted grey (#64748B) reaches only 4.4:1 on the light
    // page background; this slightly darker step keeps captions above AA.
    muted_foreground: Color::hex(0x5E6E84),
    primary: Color::hex(0x007A96),
    primary_hover: Color::hex(0x006B85),
    primary_pressed: Color::hex(0x005C73),
    primary_foreground: Color::hex(0xFFFFFF),
    secondary: brand::DEEP_ORANGE,
    success: Color::hex(0x15803D),
    warning: Color::hex(0xB45309),
    destructive: Color::hex(0xB91C1C),
    info: Color::hex(0x0369A1),
    disabled: brand::INACTIVE_GRAY,
    ring: Color::hex(0x007A96),
};

/// Spacing scale, 4px base.
pub mod space {
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
    pub const XXXL: f32 = 48.0;
}

pub mod radius {
    /// Small controls: shortcut keys, slider tracks.
    pub const SMALL: f32 = 4.0;
    /// Buttons and inputs.
    pub const CONTROL: f32 = 6.0;
    /// Panels.
    pub const CONTAINER: f32 = 8.0;
    pub const DIALOG: f32 = 12.0;
    /// Toggles and round indicators.
    pub const FULL: f32 = 999.0;
}

pub mod size {
    /// Borders are one pixel and subtle.
    pub const BORDER: f32 = 1.0;
    pub const CONTROL_HEIGHT: f32 = 32.0;
    pub const CONTROL_HEIGHT_COMPACT: f32 = 28.0;
    pub const ROW_HEIGHT: f32 = 32.0;
    pub const FOCUS_RING: f32 = 2.0;
    pub const FOCUS_OFFSET: f32 = 2.0;
}

/// Durations in milliseconds; easing is always ease-out.
pub mod motion {
    pub const HOVER_MS: f32 = 100.0;
    pub const STANDARD_MS: f32 = 150.0;
    pub const PANEL_MS: f32 = 200.0;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Family {
    /// Segoe UI Variable Text, falling back to Segoe UI.
    Ui,
    /// Segoe UI Variable Display, for 20px and above.
    Display,
    /// Cascadia Mono, falling back to Consolas. Telemetry and key names.
    Mono,
    /// Segoe Fluent Icons, falling back to Segoe MDL2 Assets.
    Icon,
}

/// Type scale. Sizes are logical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TextStyle {
    Display,
    PageTitle,
    SectionTitle,
    ComponentTitle,
    Body,
    BodyStrong,
    Secondary,
    Caption,
    CaptionStrong,
    Telemetry,
    TelemetryLarge,
    /// Key names inside a shortcut indicator.
    Key,
    IconSmall,
    Icon,
    IconLarge,
}

impl TextStyle {
    /// Family, size and weight.
    pub const fn spec(self) -> (Family, f32, i32) {
        match self {
            TextStyle::Display => (Family::Display, 28.0, 600),
            TextStyle::PageTitle => (Family::Display, 22.0, 600),
            TextStyle::SectionTitle => (Family::Ui, 16.0, 600),
            TextStyle::ComponentTitle => (Family::Ui, 14.0, 500),
            TextStyle::Body => (Family::Ui, 13.0, 400),
            TextStyle::BodyStrong => (Family::Ui, 13.0, 600),
            TextStyle::Secondary => (Family::Ui, 12.0, 400),
            TextStyle::Caption => (Family::Ui, 11.0, 400),
            TextStyle::CaptionStrong => (Family::Ui, 11.0, 600),
            TextStyle::Telemetry => (Family::Mono, 13.0, 500),
            TextStyle::TelemetryLarge => (Family::Mono, 18.0, 500),
            TextStyle::Key => (Family::Mono, 12.0, 500),
            TextStyle::IconSmall => (Family::Icon, 12.0, 400),
            TextStyle::Icon => (Family::Icon, 16.0, 400),
            TextStyle::IconLarge => (Family::Icon, 20.0, 400),
        }
    }
}

/// Icon glyphs, shared by Segoe Fluent Icons and Segoe MDL2 Assets.
pub mod icon {
    pub const POWER: char = '\u{E7E8}';
    pub const PLANE: char = '\u{E709}';
    pub const MOUSE: char = '\u{E962}';
    pub const KEYBOARD: char = '\u{E765}';
    pub const SETTINGS: char = '\u{E713}';
    pub const RESET: char = '\u{E777}';
    pub const SLIDERS: char = '\u{E9E9}';
    pub const CHEVRON_DOWN: char = '\u{E70D}';
    pub const TARGET: char = '\u{E1D2}';
    pub const STAR: char = '\u{E734}';
    pub const CONTROLS: char = '\u{E7FC}';
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemePreference {
    System,
    Dark,
    Light,
}

impl ThemePreference {
    pub const ALL: [ThemePreference; 3] =
        [ThemePreference::System, ThemePreference::Dark, ThemePreference::Light];

    pub fn parse(text: &str) -> Option<ThemePreference> {
        Some(match text.trim().to_ascii_lowercase().as_str() {
            "system" => ThemePreference::System,
            "dark" => ThemePreference::Dark,
            "light" => ThemePreference::Light,
            _ => return None,
        })
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            ThemePreference::System => "system",
            ThemePreference::Dark => "dark",
            ThemePreference::Light => "light",
        }
    }
}

const PERSONALIZE: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";

/// Reads a "uses light theme" flag; Windows defaults to light when it is absent.
fn uses_light_theme(value: &str) -> bool {
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let mut data = 1u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            wide(PERSONALIZE).as_ptr(),
            wide(value).as_ptr(),
            RRF_RT_REG_DWORD,
            null_mut(),
            &mut data as *mut u32 as *mut _,
            &mut size,
        )
    };
    status != 0 || data != 0
}

/// Windows' app theme is dark.
pub fn system_apps_dark() -> bool {
    !uses_light_theme("AppsUseLightTheme")
}

static DARK_ACTIVE: AtomicBool = AtomicBool::new(true);
static TASKBAR_DARK: AtomicBool = AtomicBool::new(true);

/// Resolves the user's preference against Windows' settings and makes the
/// result the theme every window paints with. Call again when Windows
/// reports a settings change.
pub fn apply(preference: ThemePreference) {
    let dark = match preference {
        ThemePreference::System => system_apps_dark(),
        ThemePreference::Dark => true,
        ThemePreference::Light => false,
    };
    DARK_ACTIVE.store(dark, Relaxed);
    TASKBAR_DARK.store(!uses_light_theme("SystemUsesLightTheme"), Relaxed);
}

/// The taskbar is dark, so a single-colour tray icon must be light.
pub fn taskbar_dark() -> bool {
    TASKBAR_DARK.load(Relaxed)
}

pub fn is_dark() -> bool {
    DARK_ACTIVE.load(Relaxed)
}

pub fn current() -> &'static Palette {
    if is_dark() {
        &DARK
    } else {
        &LIGHT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colour_conversions() {
        let c = Color::hex(0x1FC6E4);
        assert_eq!((c.r, c.g, c.b, c.a), (0x1F, 0xC6, 0xE4, 255));
        assert_eq!(c.colorref(), 0x00E4C61F);
        assert_eq!(c.argb(), 0xFF1FC6E4);
        assert_eq!(c.alpha(0x40).argb(), 0x401FC6E4);
    }

    #[test]
    fn mix_interpolates() {
        let black = Color::hex(0x000000);
        let white = Color::hex(0xFFFFFF);
        assert_eq!(black.mix(white, 0.0), black);
        assert_eq!(black.mix(white, 1.0), white);
        assert_eq!(black.mix(white, 0.5), Color::hex(0x808080));
    }

    #[test]
    fn theme_preference_round_trips() {
        for preference in ThemePreference::ALL {
            assert_eq!(ThemePreference::parse(preference.as_str()), Some(preference));
        }
        assert_eq!(ThemePreference::parse("Dark "), Some(ThemePreference::Dark));
        assert_eq!(ThemePreference::parse("sepia"), None);
    }

    /// WCAG relative luminance contrast ratio.
    fn contrast(a: Color, b: Color) -> f64 {
        let luminance = |c: Color| {
            let channel = |v: u8| {
                let v = v as f64 / 255.0;
                if v <= 0.03928 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(c.r) + 0.7152 * channel(c.g) + 0.0722 * channel(c.b)
        };
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn text_colours_meet_wcag_aa() {
        for (name, p) in [("dark", &DARK), ("light", &LIGHT)] {
            for (index, surface) in [p.background, p.surface, p.surface_elevated].into_iter().enumerate() {
                for (role, colour) in [
                    ("foreground", p.foreground),
                    ("secondary", p.secondary_foreground),
                    ("muted", p.muted_foreground),
                    ("primary", p.primary),
                    ("success", p.success),
                    ("warning", p.warning),
                    ("destructive", p.destructive),
                ] {
                    // Muted text is for captions on the page and on panels.
                    // It is not used on elevated surfaces, where the
                    // guideline's grey falls to 4.2:1 in the dark theme.
                    if role == "muted" && index == 2 {
                        continue;
                    }
                    let ratio = contrast(colour, surface);
                    assert!(ratio >= 4.5, "{name}: {role} on {surface:?} is {ratio:.2}");
                }
            }
            let on_primary = contrast(p.primary_foreground, p.primary);
            assert!(on_primary >= 4.5, "{name}: primary foreground is {on_primary:.2}");
        }
    }
}
