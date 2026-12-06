//! Settings file next to the executable. The window edits it; it can also be
//! edited by hand and reloaded from the tray menu.

use std::path::Path;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{LazyLock, RwLock};

use serde::Deserialize;

use crate::axes::Tuning;
use crate::bind::{self, Binding};
use crate::i18n::Lang;
use crate::state;
use crate::theme::ThemePreference;

pub const FILE_NAME: &str = "duckyoke.toml";
/// Name used before the product was called DuckYoke; read once to migrate.
const LEGACY_FILE_NAME: &str = "duckduck-yoke.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    BottomRight,
}

impl Anchor {
    pub const ALL: [Anchor; 6] = [
        Anchor::TopLeft,
        Anchor::TopCenter,
        Anchor::TopRight,
        Anchor::BottomLeft,
        Anchor::BottomCenter,
        Anchor::BottomRight,
    ];

    fn parse(text: &str) -> Option<Anchor> {
        let text = text.trim();
        Anchor::ALL.into_iter().find(|anchor| anchor.as_str().eq_ignore_ascii_case(text))
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Anchor::TopLeft => "top-left",
            Anchor::TopCenter => "top-center",
            Anchor::TopRight => "top-right",
            Anchor::BottomLeft => "bottom-left",
            Anchor::BottomCenter => "bottom-center",
            Anchor::BottomRight => "bottom-right",
        }
    }
}

/// Which tray icon shows while the yoke is off and the simulator is connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrayStyle {
    /// Single-colour duck that matches the taskbar: white on dark, navy on light.
    Auto,
    /// Full-colour duck.
    Color,
}

impl TrayStyle {
    pub const ALL: [TrayStyle; 2] = [TrayStyle::Auto, TrayStyle::Color];

    fn parse(text: &str) -> Option<TrayStyle> {
        let text = text.trim();
        TrayStyle::ALL.into_iter().find(|style| style.as_str().eq_ignore_ascii_case(text))
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            TrayStyle::Auto => "auto",
            TrayStyle::Color => "color",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    pub toggle: String,
    pub center: String,
    pub center_rudder: String,
    pub range_px: f64,
    pub roll_sensitivity: f64,
    pub pitch_sensitivity: f64,
    pub invert_roll: bool,
    pub invert_pitch: bool,
    pub rudder_step: f64,
    pub invert_rudder: bool,
    pub lock_cursor: bool,
    pub center_on_disable: bool,
    pub only_when_sim_focused: bool,
    pub sim_processes: Vec<String>,
    pub accept_injected_input: bool,
    pub sound: bool,
    pub start_minimized: bool,
    pub language: String,
    pub theme: String,
    pub tray_icon: String,
    pub overlay: bool,
    pub overlay_anchor: String,
    pub overlay_scale: f64,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            toggle: "Ctrl+Shift+Y".into(),
            center: "Ctrl+Shift+C".into(),
            center_rudder: "MouseMiddle".into(),
            range_px: 500.0,
            roll_sensitivity: 1.0,
            pitch_sensitivity: 1.0,
            invert_roll: false,
            invert_pitch: false,
            rudder_step: 0.04,
            invert_rudder: false,
            lock_cursor: true,
            center_on_disable: false,
            only_when_sim_focused: true,
            sim_processes: vec!["FlightSimulator2024.exe".into(), "FlightSimulator.exe".into()],
            accept_injected_input: false,
            sound: true,
            start_minimized: false,
            language: "en".into(),
            theme: "system".into(),
            tray_icon: "auto".into(),
            overlay: true,
            overlay_anchor: "bottom-center".into(),
            overlay_scale: 1.0,
        }
    }
}

pub struct Bindings {
    pub toggle: Binding,
    pub center: Binding,
    pub center_rudder: Binding,
}

/// A TOML basic string.
fn quote(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        match character {
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),
            c if c.is_control() => quoted.push_str(&format!("\\u{:04X}", c as u32)),
            c => quoted.push(c),
        }
    }
    quoted.push('"');
    quoted
}

impl Config {
    pub fn parse(text: &str) -> Result<Config, String> {
        // Notepad may save the file with a byte-order mark.
        let text = text.trim_start_matches('\u{feff}');
        let config: Config = toml::from_str(text).map_err(|e| e.to_string())?;
        config.validate()?;
        Ok(config)
    }

    fn validate(&self) -> Result<(), String> {
        bind::parse(&self.toggle)?;
        bind::parse(&self.center)?;
        bind::parse(&self.center_rudder)?;
        let positive = [
            ("range_px", self.range_px),
            ("roll_sensitivity", self.roll_sensitivity),
            ("pitch_sensitivity", self.pitch_sensitivity),
            ("rudder_step", self.rudder_step),
            ("overlay_scale", self.overlay_scale),
        ];
        for (name, value) in positive {
            if !(value.is_finite() && value > 0.0) {
                return Err(format!("{name} must be greater than zero (value: {value})"));
            }
        }
        if Anchor::parse(&self.overlay_anchor).is_none() {
            return Err(format!("invalid overlay_anchor: \"{}\"", self.overlay_anchor));
        }
        if ThemePreference::parse(&self.theme).is_none() {
            return Err(format!("invalid theme: \"{}\" (use system, dark or light)", self.theme));
        }
        if TrayStyle::parse(&self.tray_icon).is_none() {
            return Err(format!("invalid tray_icon: \"{}\" (use auto or color)", self.tray_icon));
        }
        if Lang::parse(&self.language).is_none() {
            let codes: Vec<&str> = Lang::ALL.iter().map(|lang| lang.code()).collect();
            return Err(format!("invalid language: \"{}\" (use {})", self.language, codes.join(", ")));
        }
        Ok(())
    }

    /// The settings file for this configuration, comments included. The
    /// window rewrites the whole file on every change, so comments added by
    /// hand do not survive.
    pub fn to_toml(&self) -> String {
        let processes: Vec<String> = self.sim_processes.iter().map(|name| quote(name)).collect();
        let languages: Vec<&str> = Lang::ALL.iter().map(|lang| lang.code()).collect();
        let language_comment = languages.join(", ");
        let entries: [(&str, &str, String, &str); 27] = [
            ("# DuckYoke - mouse yoke for Microsoft Flight Simulator 2024 / 2020", "", String::new(), ""),
            ("#", "", String::new(), ""),
            ("# The DuckYoke window writes this file. To edit it by hand: save, then use", "", String::new(), ""),
            ("# tray menu > Settings > \"Reload from file\".", "", String::new(), ""),
            ("\n# --- Shortcuts -------------------------------------------------------------\n# Keyboard: \"Ctrl+Shift+Y\", \"F8\", \"Alt+F1\", \"Numpad5\" ...\n# Mouse:    \"MouseMiddle\", \"Mouse4\", \"Mouse5\" (side buttons)\n# An empty text (\"\") turns the shortcut off.", "toggle", quote(&self.toggle), "turns the mouse yoke on / off"),
            ("", "center", quote(&self.center), "centers yoke and rudder"),
            ("", "center_rudder", quote(&self.center_rudder), "centers the rudder only (a mouse button works only while the yoke is on)"),
            ("\n# --- Yoke (mouse movement) --------------------------------------------------", "range_px", format!("{:?}", self.range_px), "mouse pixels from center to full deflection"),
            ("", "roll_sensitivity", format!("{:?}", self.roll_sensitivity), "aileron multiplier (left / right)"),
            ("", "pitch_sensitivity", format!("{:?}", self.pitch_sensitivity), "elevator multiplier (push / pull)"),
            ("", "invert_roll", self.invert_roll.to_string(), ""),
            ("", "invert_pitch", self.invert_pitch.to_string(), "false: mouse back = pull the yoke (nose up)"),
            ("\n# --- Rudder (mouse wheel) ---------------------------------------------------", "rudder_step", format!("{:?}", self.rudder_step), "share of the travel per wheel notch (0.04 = 25 notches to full deflection)"),
            ("", "invert_rudder", self.invert_rudder.to_string(), "false: wheel back (towards you) = right rudder"),
            ("\n# --- Behavior ---------------------------------------------------------------", "lock_cursor", self.lock_cursor.to_string(), "holds the cursor in place while the yoke is on"),
            ("", "center_on_disable", self.center_on_disable.to_string(), "true: centers yoke and rudder when the yoke is turned off"),
            ("", "only_when_sim_focused", self.only_when_sim_focused.to_string(), "captures the mouse only while the simulator window has focus"),
            ("", "sim_processes", format!("[{}]", processes.join(", ")), ""),
            ("", "accept_injected_input", self.accept_injected_input.to_string(), "true: accepts synthetic mouse input (Parsec, Steam Remote Play, AutoHotkey...)"),
            ("", "sound", self.sound.to_string(), "beep when turning on / off"),
            ("", "start_minimized", self.start_minimized.to_string(), "true: starts in the tray, without opening the window"),
            ("\n# --- Appearance -------------------------------------------------------------", "language", quote(&self.language), &language_comment),
            ("", "theme", quote(&self.theme), "system (follows Windows), dark or light"),
            ("", "tray_icon", quote(&self.tray_icon), "auto (single-color duck that matches the taskbar) or color"),
            ("\n# --- On-screen indicator ----------------------------------------------------", "overlay", self.overlay.to_string(), "shows yoke and rudder position while the yoke is on"),
            ("", "overlay_anchor", quote(&self.overlay_anchor), "top-left, top-center, top-right, bottom-left, bottom-center, bottom-right"),
            ("", "overlay_scale", format!("{:?}", self.overlay_scale), ""),
        ];

        let mut text = String::new();
        for (heading, key, value, comment) in entries {
            if !heading.is_empty() {
                text.push_str(heading);
                text.push('\n');
            }
            if key.is_empty() {
                continue;
            }
            let assignment = format!("{key} = {value}");
            if comment.is_empty() {
                text.push_str(&assignment);
            } else {
                text.push_str(&format!("{assignment:<32} # {comment}"));
            }
            text.push('\n');
        }
        text
    }

    /// Shortcuts of a config that already passed [`Config::parse`].
    pub fn bindings(&self) -> Bindings {
        let get = |text: &str| bind::parse(text).unwrap_or(Binding::None);
        Bindings {
            toggle: get(&self.toggle),
            center: get(&self.center),
            center_rudder: get(&self.center_rudder),
        }
    }

    pub fn anchor(&self) -> Anchor {
        Anchor::parse(&self.overlay_anchor).unwrap_or(Anchor::BottomCenter)
    }

    pub fn lang(&self) -> Lang {
        Lang::parse(&self.language).unwrap_or(Lang::En)
    }

    pub fn theme(&self) -> ThemePreference {
        ThemePreference::parse(&self.theme).unwrap_or(ThemePreference::System)
    }

    pub fn tray_style(&self) -> TrayStyle {
        TrayStyle::parse(&self.tray_icon).unwrap_or(TrayStyle::Auto)
    }

    pub fn tuning(&self) -> Tuning {
        Tuning {
            range_px: self.range_px,
            roll_sensitivity: self.roll_sensitivity,
            pitch_sensitivity: self.pitch_sensitivity,
            rudder_step: self.rudder_step,
            invert_roll: self.invert_roll,
            invert_pitch: self.invert_pitch,
            invert_rudder: self.invert_rudder,
        }
    }
}

/// Reads the settings file. A missing file is created: from the file of the
/// product's previous name when there is one, otherwise with the defaults.
pub fn load_or_create(path: &Path) -> Result<Config, String> {
    if !path.exists() {
        let legacy = path.with_file_name(LEGACY_FILE_NAME);
        let migrated = std::fs::read_to_string(legacy).ok().and_then(|text| Config::parse(&text).ok());
        save(path, &migrated.unwrap_or_default())?;
    }
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("could not read {}: {e}", path.display()))?;
    Config::parse(&text)
}

pub fn save(path: &Path, config: &Config) -> Result<(), String> {
    std::fs::write(path, config.to_toml())
        .map_err(|e| format!("could not write {}: {e}", path.display()))
}

static CURRENT: LazyLock<RwLock<Config>> = LazyLock::new(|| RwLock::new(Config::default()));

pub fn with<R>(f: impl FnOnce(&Config) -> R) -> R {
    f(&CURRENT.read().expect("config lock"))
}

/// Makes `config` the live one and refreshes the values the hook mirrors.
pub fn install(config: Config) {
    let bindings = config.bindings();
    state::REQUIRE_FOCUS.store(config.only_when_sim_focused, Relaxed);
    state::LOCK_CURSOR.store(config.lock_cursor, Relaxed);
    state::ACCEPT_INJECTED.store(config.accept_injected_input, Relaxed);
    state::BTN_TOGGLE.store(bindings.toggle.mouse_code(), Relaxed);
    state::BTN_CENTER.store(bindings.center.mouse_code(), Relaxed);
    state::BTN_CENTER_RUDDER.store(bindings.center_rudder.mouse_code(), Relaxed);
    *CURRENT.write().expect("config lock") = config;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bind::MouseButton;

    #[test]
    fn written_file_reads_back() {
        assert_eq!(Config::parse(&Config::default().to_toml()), Ok(Config::default()));

        let edited = Config {
            toggle: "Mouse4".into(),
            center: String::new(),
            range_px: 720.0,
            rudder_step: 0.065,
            invert_pitch: true,
            sim_processes: vec!["C:\\Sims\\My \"Sim\".exe".into()],
            language: "pt-BR".into(),
            theme: "light".into(),
            tray_icon: "color".into(),
            overlay_anchor: "top-right".into(),
            overlay_scale: 1.5,
            start_minimized: true,
            ..Config::default()
        };
        assert_eq!(Config::parse(&edited.to_toml()), Ok(edited));
    }

    #[test]
    fn missing_keys_fall_back_to_defaults() {
        let config = Config::parse("rudder_step = 0.1\ninvert_pitch = true").unwrap();
        assert_eq!(config.rudder_step, 0.1);
        assert!(config.invert_pitch);
        assert_eq!(config.range_px, 500.0);
        assert_eq!(config.toggle, "Ctrl+Shift+Y");
        assert_eq!(config.theme(), ThemePreference::System);
        // English is the default language.
        assert_eq!(config.lang(), Lang::En);
    }

    #[test]
    fn byte_order_mark_is_ignored() {
        assert!(Config::parse("\u{feff}sound = false").is_ok());
    }

    #[test]
    fn rejects_bad_values() {
        assert!(Config::parse("range_px = 0").is_err());
        assert!(Config::parse("rudder_step = -0.1").is_err());
        assert!(Config::parse("toggle = \"Ctrl+Banana\"").is_err());
        assert!(Config::parse("overlay_anchor = \"middle\"").is_err());
        assert!(Config::parse("theme = \"sepia\"").is_err());
        assert!(Config::parse("tray_icon = \"neon\"").is_err());
        assert!(Config::parse("language = \"klingon\"").is_err());
        assert!(Config::parse("unknown_key = 1").is_err());
        assert!(Config::parse("range_px = \"wide\"").is_err());
    }

    #[test]
    fn default_bindings_resolve() {
        let b = Config::default().bindings();
        assert!(matches!(b.toggle, Binding::Key { .. }));
        assert!(matches!(b.center, Binding::Key { .. }));
        assert_eq!(b.center_rudder, Binding::Mouse(MouseButton::Middle));
    }

    #[test]
    fn enumerated_values_round_trip() {
        for anchor in Anchor::ALL {
            assert_eq!(Anchor::parse(anchor.as_str()), Some(anchor));
        }
        for style in TrayStyle::ALL {
            assert_eq!(TrayStyle::parse(style.as_str()), Some(style));
        }
    }
}
