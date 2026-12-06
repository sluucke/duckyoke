//! The DuckYoke window: live flight-control state on the left, settings on
//! the right. Everything is drawn with the design tokens; see DESIGN_SYSTEM.md.
//!
//! The layout is fixed, in logical pixels, and the window is not resizable.
//! Each paint rebuilds the list of interactive components, and input is
//! resolved against the list of the last paint.

use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::{size_of, zeroed};
use std::ptr::null;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Instant;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT,
};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::app;
use crate::bind::{self, Binding, MouseButton, MOD_ALT, MOD_CONTROL, MOD_SHIFT, MOD_WIN};
use crate::config::{self, Anchor, Config, TrayStyle};
use crate::gfx::{Align, Canvas, Rect};
use crate::i18n::{self, Lang, Text};
use crate::state::{self, Link, ENABLED, POS_PITCH, POS_ROLL, POS_RUDDER, POS_SCALE};
use crate::state::{REQ_CENTER_ALL, REQ_CENTER_RUDDER, SUSPEND_HOTKEYS};
use crate::theme::{self, icon, motion, radius, space, TextStyle, ThemePreference};
use crate::tray;
use crate::viz::{self, Marker};
use crate::widgets::{self, ButtonVariant, Interaction, Tone};

/// Client size in logical pixels.
pub const WIDTH: f32 = 800.0;
pub const HEIGHT: f32 = 560.0;

const WM_MOUSELEAVE: u32 = 0x02A3;
pub const TIMER_ANIMATION: usize = 2;
const ANIMATION_FRAME_MS: u32 = 16;

// --- layout ------------------------------------------------------------------

const HEADER_HEIGHT: f32 = 64.0;
const BODY_TOP: f32 = HEADER_HEIGHT + space::LG;
const BODY_HEIGHT: f32 = 432.0;
const CONTROLS_PANEL: Rect = Rect::new(space::LG, BODY_TOP, 272.0, BODY_HEIGHT);
const SETTINGS_PANEL: Rect = Rect::new(304.0, BODY_TOP, 480.0, BODY_HEIGHT);
const FOOTER_TOP: f32 = 522.0;
const FOOTER_CONTROL: f32 = 28.0;

/// Settings rows, inside the settings panel.
const ROW_LEFT: f32 = SETTINGS_PANEL.x + space::LG;
const ROW_WIDTH: f32 = SETTINGS_PANEL.w - 2.0 * space::LG;
const ROW_RIGHT: f32 = ROW_LEFT + ROW_WIDTH;
const ROW_HEIGHT: f32 = 40.0;
const ROWS_TOP: f32 = BODY_TOP + space::MD + 32.0 + space::MD;
const CONTROL_HEIGHT: f32 = 32.0;

fn row_y(index: usize) -> f32 {
    ROWS_TOP + index as f32 * ROW_HEIGHT
}

/// A control of `width` at the right end of the row that starts at `y`.
fn row_control(y: f32, width: f32, height: f32) -> Rect {
    Rect::new(ROW_RIGHT - width, y + (ROW_HEIGHT - height) / 2.0, width, height)
}

const PAGE_COUNT: usize = 4;

// --- components ----------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Id {
    Power,
    CenterAll,
    CenterRudder,
    Tabs,
    RangePx,
    RollSensitivity,
    PitchSensitivity,
    RudderStep,
    InvertRoll,
    InvertPitch,
    InvertRudder,
    KeyToggle,
    KeyCenter,
    KeyCenterRudder,
    LockCursor,
    CenterOnDisable,
    OnlyWhenSimFocused,
    AcceptInjected,
    Sound,
    StartMinimized,
    Language,
    Theme,
    TrayIcon,
    Overlay,
    OverlayAnchor,
    OverlayScale,
    Star,
    OpenConfig,
    OpenLog,
    Reset,
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Button,
    Toggle,
    Slider { track: Rect },
    Segmented { count: usize, selected: usize, edges: [f32; widgets::MAX_SEGMENTS + 1] },
    Select,
    Shortcut,
}

/// An interactive component as laid out by the last paint.
#[derive(Clone, Copy, Debug)]
struct Widget {
    id: Id,
    /// Area that reacts to the pointer.
    hit: Rect,
    kind: Kind,
}

struct ToggleSpec {
    id: Id,
    label: fn(&Text) -> &'static str,
    get: fn(&Config) -> bool,
    set: fn(&mut Config, bool),
}

struct SliderSpec {
    id: Id,
    label: fn(&Text) -> &'static str,
    min: f64,
    max: f64,
    step: f64,
    get: fn(&Config) -> f64,
    set: fn(&mut Config, f64),
    format: fn(f64) -> String,
}

impl SliderSpec {
    /// Nearest value the slider can produce.
    fn snap(&self, value: f64) -> f64 {
        let stepped = (value / self.step).round() * self.step;
        (stepped.clamp(self.min, self.max) * 1e6).round() / 1e6
    }

    fn fraction(&self, value: f64) -> f32 {
        ((value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) as f32
    }
}

struct ShortcutSpec {
    id: Id,
    label: fn(&Text) -> &'static str,
    get: fn(&Config) -> &str,
    set: fn(&mut Config, String),
}

static AXIS_SLIDERS: [SliderSpec; 4] = [
    SliderSpec {
        id: Id::RangePx,
        label: |t| t.mouse_range,
        min: 100.0,
        max: 1500.0,
        step: 10.0,
        get: |c| c.range_px,
        set: |c, v| c.range_px = v,
        format: |v| format!("{v:.0} px"),
    },
    SliderSpec {
        id: Id::RollSensitivity,
        label: |t| t.roll_sensitivity,
        min: 0.1,
        max: 3.0,
        step: 0.05,
        get: |c| c.roll_sensitivity,
        set: |c, v| c.roll_sensitivity = v,
        format: |v| format!("{v:.2}×"),
    },
    SliderSpec {
        id: Id::PitchSensitivity,
        label: |t| t.pitch_sensitivity,
        min: 0.1,
        max: 3.0,
        step: 0.05,
        get: |c| c.pitch_sensitivity,
        set: |c, v| c.pitch_sensitivity = v,
        format: |v| format!("{v:.2}×"),
    },
    SliderSpec {
        id: Id::RudderStep,
        label: |t| t.rudder_per_notch,
        min: 0.005,
        max: 0.2,
        step: 0.005,
        get: |c| c.rudder_step,
        set: |c, v| c.rudder_step = v,
        format: |v| format!("{:.1} %", v * 100.0),
    },
];

static OVERLAY_SCALE: SliderSpec = SliderSpec {
    id: Id::OverlayScale,
    label: |t| t.overlay_size,
    min: 0.5,
    max: 2.5,
    step: 0.1,
    get: |c| c.overlay_scale,
    set: |c, v| c.overlay_scale = v,
    format: |v| format!("{v:.1}×"),
};

static AXIS_TOGGLES: [ToggleSpec; 3] = [
    ToggleSpec {
        id: Id::InvertRoll,
        label: |t| t.invert_roll,
        get: |c| c.invert_roll,
        set: |c, v| c.invert_roll = v,
    },
    ToggleSpec {
        id: Id::InvertPitch,
        label: |t| t.invert_pitch,
        get: |c| c.invert_pitch,
        set: |c, v| c.invert_pitch = v,
    },
    ToggleSpec {
        id: Id::InvertRudder,
        label: |t| t.invert_rudder,
        get: |c| c.invert_rudder,
        set: |c, v| c.invert_rudder = v,
    },
];

static BEHAVIOR_TOGGLES: [ToggleSpec; 6] = [
    ToggleSpec {
        id: Id::LockCursor,
        label: |t| t.lock_cursor,
        get: |c| c.lock_cursor,
        set: |c, v| c.lock_cursor = v,
    },
    ToggleSpec {
        id: Id::CenterOnDisable,
        label: |t| t.center_on_disable,
        get: |c| c.center_on_disable,
        set: |c, v| c.center_on_disable = v,
    },
    ToggleSpec {
        id: Id::OnlyWhenSimFocused,
        label: |t| t.only_when_focused,
        get: |c| c.only_when_sim_focused,
        set: |c, v| c.only_when_sim_focused = v,
    },
    ToggleSpec {
        id: Id::AcceptInjected,
        label: |t| t.accept_injected,
        get: |c| c.accept_injected_input,
        set: |c, v| c.accept_injected_input = v,
    },
    ToggleSpec {
        id: Id::Sound,
        label: |t| t.sound,
        get: |c| c.sound,
        set: |c, v| c.sound = v,
    },
    ToggleSpec {
        id: Id::StartMinimized,
        label: |t| t.start_minimized,
        get: |c| c.start_minimized,
        set: |c, v| c.start_minimized = v,
    },
];

static OVERLAY_TOGGLE: ToggleSpec = ToggleSpec {
    id: Id::Overlay,
    label: |t| t.overlay,
    get: |c| c.overlay,
    set: |c, v| c.overlay = v,
};

static SHORTCUTS: [ShortcutSpec; 3] = [
    ShortcutSpec {
        id: Id::KeyToggle,
        label: |t| t.key_toggle,
        get: |c| &c.toggle,
        set: |c, v| c.toggle = v,
    },
    ShortcutSpec {
        id: Id::KeyCenter,
        label: |t| t.key_center,
        get: |c| &c.center,
        set: |c, v| c.center = v,
    },
    ShortcutSpec {
        id: Id::KeyCenterRudder,
        label: |t| t.key_center_rudder,
        get: |c| &c.center_rudder,
        set: |c, v| c.center_rudder = v,
    },
];

fn toggle_spec(id: Id) -> Option<&'static ToggleSpec> {
    AXIS_TOGGLES
        .iter()
        .chain(&BEHAVIOR_TOGGLES)
        .chain(std::iter::once(&OVERLAY_TOGGLE))
        .find(|spec| spec.id == id)
}

fn slider_spec(id: Id) -> Option<&'static SliderSpec> {
    AXIS_SLIDERS.iter().chain(std::iter::once(&OVERLAY_SCALE)).find(|spec| spec.id == id)
}

fn anchor_label(anchor: Anchor) -> &'static str {
    let index = Anchor::ALL.iter().position(|a| *a == anchor).unwrap_or(0);
    i18n::t().anchors[index]
}

type Edit = Box<dyn FnOnce(&mut Config)>;

/// What an input asks for. It runs after the view is released, because
/// several of these open menus or dialogs that pump messages.
#[derive(Default)]
enum Action {
    #[default]
    None,
    Power,
    CenterAll,
    CenterRudder,
    Star,
    OpenConfig,
    OpenLog,
    Reset,
    Edit(Edit),
    /// Open the option list of a select, below `Rect`.
    Menu(Id, Rect),
}

#[derive(Default)]
struct Outcome {
    action: Action,
    redraw: bool,
    /// Take (`true`) or release (`false`) the mouse capture.
    capture: Option<bool>,
}

impl Outcome {
    fn redraw() -> Outcome {
        Outcome { redraw: true, ..Outcome::default() }
    }
}

// --- state ---------------------------------------------------------------------

/// Simulator-side state shown by the window.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Live {
    roll: i32,
    pitch: i32,
    rudder: i32,
    link: Link,
    enabled: bool,
    gate: bool,
}

impl Live {
    fn read() -> Live {
        Live {
            roll: POS_ROLL.load(Relaxed),
            pitch: POS_PITCH.load(Relaxed),
            rudder: POS_RUDDER.load(Relaxed),
            link: state::link(),
            enabled: ENABLED.load(Relaxed),
            gate: state::gate_open(),
        }
    }
}

struct Animation {
    from: f32,
    to: f32,
    start: Instant,
}

impl Animation {
    /// Ease-out interpolation.
    fn value(&self, now: Instant, duration_ms: f32) -> f32 {
        let t = (now.duration_since(self.start).as_secs_f32() * 1000.0 / duration_ms).clamp(0.0, 1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        self.from + (self.to - self.from) * eased
    }
}

/// Off-screen bitmap the window is drawn into, so it never flickers.
struct Buffer {
    dc: HDC,
    bitmap: HBITMAP,
    old_bitmap: HGDIOBJ,
    width: i32,
    height: i32,
}

struct View {
    page: usize,
    hover: Option<(Id, usize)>,
    pressed: Option<Id>,
    focus: Option<Id>,
    /// Focus was moved with the keyboard, so the focus ring is drawn.
    focus_visible: bool,
    dragging: Option<Id>,
    /// Shortcut field waiting for a new key.
    recording: Option<Id>,
    tracking_mouse: bool,
    widgets: Vec<Widget>,
    animations: HashMap<(Id, u8), Animation>,
    animating: bool,
    timer_running: bool,
    reduced_motion: bool,
    buffer: Option<Buffer>,
    shown: Option<Live>,
}

thread_local! {
    static VIEW: RefCell<View> = RefCell::new(View {
        page: 0,
        hover: None,
        pressed: None,
        focus: None,
        focus_visible: false,
        dragging: None,
        recording: None,
        tracking_mouse: false,
        widgets: Vec::new(),
        animations: HashMap::new(),
        animating: false,
        timer_running: false,
        reduced_motion: false,
        buffer: None,
        shown: None,
    });
}

const ANIMATE_HOVER: u8 = 0;
const ANIMATE_TOGGLE: u8 = 1;

impl View {
    /// Current value of an animated property that is heading for `target`.
    fn animate(&mut self, id: Id, property: u8, target: f32, duration_ms: f32) -> f32 {
        let now = Instant::now();
        let animation = self
            .animations
            .entry((id, property))
            .or_insert(Animation { from: target, to: target, start: now });
        if animation.to != target {
            *animation = Animation { from: animation.value(now, duration_ms), to: target, start: now };
        }
        if self.reduced_motion {
            animation.from = target;
            return target;
        }
        let value = animation.value(now, duration_ms);
        if value != target {
            self.animating = true;
        }
        value
    }

    fn interaction(&mut self, id: Id, enabled: bool) -> Interaction {
        let under_pointer = self.hover.map(|(hovered, _)| hovered) == Some(id);
        let hovered = enabled && under_pointer && self.pressed.is_none_or(|pressed| pressed == id);
        Interaction {
            hover: self.animate(id, ANIMATE_HOVER, if hovered { 1.0 } else { 0.0 }, motion::HOVER_MS),
            pressed: enabled && under_pointer && self.pressed == Some(id),
            focused: enabled && self.focus_visible && self.focus == Some(id),
            enabled,
        }
    }

    fn add(&mut self, id: Id, hit: Rect, kind: Kind) {
        self.widgets.push(Widget { id, hit, kind });
    }

    // --- drawing ---------------------------------------------------------------

    fn draw(&mut self, c: &Canvas, config: &Config, live: Live, app_icon: HICON) {
        self.widgets.clear();
        self.animating = false;
        c.fill_rect(Rect::new(0.0, 0.0, WIDTH, HEIGHT), theme::current().background);
        self.header(c, live, app_icon);
        self.controls(c, config, live);
        self.settings(c, config);
        self.footer(c);
    }

    fn button(
        &mut self,
        c: &Canvas,
        id: Id,
        r: Rect,
        label: &str,
        glyph: Option<char>,
        variant: ButtonVariant,
    ) {
        let it = self.interaction(id, true);
        widgets::button(c, r, label, glyph, variant, &it);
        self.add(id, r, Kind::Button);
    }

    fn header(&mut self, c: &Canvas, live: Live, app_icon: HICON) {
        let p = theme::current();
        let t = i18n::t();
        c.icon(app_icon, space::LG, space::LG, 32.0);
        c.text(
            Rect::new(58.0, 12.0, 240.0, 24.0),
            "DuckYoke",
            TextStyle::SectionTitle,
            p.foreground,
            Align::Left,
        );
        c.text(
            Rect::new(58.0, 35.0, 260.0, 16.0),
            t.tagline,
            TextStyle::Caption,
            p.muted_foreground,
            Align::Left,
        );

        let (label, tone, solid) = match live.link {
            Link::Connected => (t.link_connected, Tone::Success, true),
            Link::Connecting => (t.link_connecting, Tone::Accent, false),
            Link::Disconnected => (t.link_disconnected, Tone::Neutral, false),
            Link::Error => (t.link_error, Tone::Error, true),
        };
        widgets::status(c, Rect::new(356.0, 12.0, 148.0, 40.0), t.simulator, label, tone, solid);

        let (label, tone, solid) = match (live.enabled, live.gate) {
            (false, _) => (t.yoke_off, Tone::Neutral, false),
            (true, true) => (t.yoke_on, Tone::Accent, true),
            (true, false) => (t.yoke_paused, Tone::Warning, false),
        };
        widgets::status(c, Rect::new(512.0, 12.0, 124.0, 40.0), t.yoke, label, tone, solid);

        // Turning the yoke on is the main action; turning it off is not.
        let (label, variant) = if live.enabled {
            (t.turn_off, ButtonVariant::Secondary)
        } else {
            (t.turn_on, ButtonVariant::Primary)
        };
        let power = Rect::new(WIDTH - space::LG - 136.0, space::LG, 136.0, CONTROL_HEIGHT);
        self.button(c, Id::Power, power, label, Some(icon::POWER), variant);

        c.fill_rect(Rect::new(0.0, HEADER_HEIGHT - 1.0, WIDTH, 1.0), p.border);
    }

    fn controls(&mut self, c: &Canvas, config: &Config, live: Live) {
        let p = theme::current();
        let t = i18n::t();
        let panel = CONTROLS_PANEL;
        c.panel(panel, radius::CONTAINER, p.surface, Some(p.border));
        let left = panel.x + space::LG;
        let width = panel.w - 2.0 * space::LG;
        widgets::section_header(
            c,
            Rect::new(left, panel.y + space::MD, width, 24.0),
            icon::CONTROLS,
            t.controls,
        );

        let connected = live.link == Link::Connected;
        let marker = match (live.enabled, live.gate && connected) {
            (false, _) => Marker::Off,
            (true, true) => Marker::Live,
            (true, false) => Marker::Held,
        };
        let style = viz::Style::new(p);
        let axis = |value: i32| (value as f64 / POS_SCALE) as f32;
        let (roll, pitch, rudder) = (axis(live.roll), axis(live.pitch), axis(live.rudder));
        let side = 200.0;
        let viz_left = panel.center_x() - side / 2.0;
        viz::yoke(c, Rect::new(viz_left, 124.0, side, side), roll, pitch, marker, &style);
        viz::rudder(c, Rect::new(viz_left, 334.0, side, 16.0), rudder, marker, &style);

        let rows = [
            (t.aileron, roll, t.left, t.right),
            (t.elevator, pitch, t.push, t.pull),
            (t.rudder, rudder, t.left, t.right),
        ];
        for (index, (label, value, negative, positive)) in rows.into_iter().enumerate() {
            let direction = if value < 0.0 {
                negative
            } else if value > 0.0 {
                positive
            } else {
                t.centered
            };
            let percent = value * 100.0;
            let text = if value == 0.0 { "0.0 %".to_string() } else { format!("{percent:+.1} %") };
            let row = Rect::new(left, 362.0 + index as f32 * 20.0, width, 20.0);
            widgets::telemetry(c, row, label, direction, &text);
        }

        let hint = match (live.enabled, live.gate, connected) {
            (false, _, _) if config.toggle.is_empty() => t.hint_off.to_string(),
            (false, _, _) if config.only_when_sim_focused => {
                i18n::fill(t.hint_off_key_focus, &[("key", &config.toggle)])
            }
            (false, _, _) => i18n::fill(t.hint_off_key, &[("key", &config.toggle)]),
            (true, false, _) => t.hint_paused.to_string(),
            (true, true, false) => t.hint_no_link.to_string(),
            (true, true, true) => t.hint_live.to_string(),
        };
        c.paragraph(Rect::new(left, 428.0, width, 32.0), &hint, TextStyle::Caption, p.muted_foreground);

        let button_width = (width - space::SM) / 2.0;
        let y = panel.bottom() - space::MD - CONTROL_HEIGHT;
        self.button(
            c,
            Id::CenterAll,
            Rect::new(left, y, button_width, CONTROL_HEIGHT),
            t.center_all,
            None,
            ButtonVariant::Secondary,
        );
        self.button(
            c,
            Id::CenterRudder,
            Rect::new(left + button_width + space::SM, y, button_width, CONTROL_HEIGHT),
            t.center_rudder,
            None,
            ButtonVariant::Secondary,
        );
    }

    fn settings(&mut self, c: &Canvas, config: &Config) {
        let p = theme::current();
        c.panel(SETTINGS_PANEL, radius::CONTAINER, p.surface, Some(p.border));
        let tabs = Rect::new(ROW_LEFT, BODY_TOP + space::MD, ROW_WIDTH, CONTROL_HEIGHT);
        let t = i18n::t();
        let pages = [t.page_axes, t.page_shortcuts, t.page_behavior, t.page_appearance];
        self.segmented(c, Id::Tabs, tabs, &pages, self.page, true);
        match self.page {
            0 => self.page_axes(c, config),
            1 => self.page_shortcuts(c, config),
            2 => self.page_behavior(c, config),
            _ => self.page_appearance(c, config),
        }
    }

    /// Settings row: a label on the left, and a rule under the row. `control`
    /// is the width the row's control takes on the right.
    fn row(&mut self, c: &Canvas, y: f32, label: &str, control: f32, enabled: bool) {
        let p = theme::current();
        let color = if enabled { p.foreground } else { p.disabled };
        let width = ROW_WIDTH - control - space::SM;
        c.text(Rect::new(ROW_LEFT, y, width, ROW_HEIGHT), label, TextStyle::Body, color, Align::Left);
        c.fill_rect(Rect::new(ROW_LEFT, y + ROW_HEIGHT - 1.0, ROW_WIDTH, 1.0), p.border);
    }

    fn toggle_row(&mut self, c: &Canvas, y: f32, spec: &ToggleSpec, config: &Config) {
        self.row(c, y, (spec.label)(i18n::t()), widgets::TOGGLE_WIDTH, true);
        let on = (spec.get)(config);
        let it = self.interaction(spec.id, true);
        let position =
            self.animate(spec.id, ANIMATE_TOGGLE, if on { 1.0 } else { 0.0 }, motion::STANDARD_MS);
        let r = row_control(y, widgets::TOGGLE_WIDTH, widgets::TOGGLE_HEIGHT);
        widgets::toggle(c, r, position, &it);
        // The whole row toggles, so the label is a target too.
        self.add(spec.id, Rect::new(ROW_LEFT, y, ROW_WIDTH, ROW_HEIGHT), Kind::Toggle);
    }

    fn slider_row(&mut self, c: &Canvas, y: f32, spec: &SliderSpec, config: &Config, enabled: bool) {
        let p = theme::current();
        self.row(c, y, (spec.label)(i18n::t()), 232.0, enabled);
        let value = (spec.get)(config);
        let it = self.interaction(spec.id, enabled);
        let track = Rect::new(
            ROW_RIGHT - 232.0,
            y + (ROW_HEIGHT - widgets::SLIDER_TRACK_HEIGHT) / 2.0,
            160.0,
            widgets::SLIDER_TRACK_HEIGHT,
        );
        widgets::slider(c, track, spec.fraction(value), &it);
        let color = if enabled { p.foreground } else { p.disabled };
        c.text(
            Rect::new(ROW_RIGHT - 64.0, y, 64.0, ROW_HEIGHT),
            &(spec.format)(value),
            TextStyle::Telemetry,
            color,
            Align::Right,
        );
        if enabled {
            let hit = Rect::new(track.x - 10.0, y + 4.0, track.w + 20.0, ROW_HEIGHT - 8.0);
            self.add(spec.id, hit, Kind::Slider { track });
        }
    }

    fn segmented(
        &mut self,
        c: &Canvas,
        id: Id,
        r: Rect,
        options: &[&str],
        selected: usize,
        enabled: bool,
    ) {
        let it = self.interaction(id, enabled);
        let hover = self.hover.filter(|(hovered, _)| *hovered == id).map(|(_, segment)| segment);
        let edges = widgets::segmented(c, r, options, selected, hover, &it);
        if enabled {
            self.add(id, r, Kind::Segmented { count: options.len(), selected, edges });
        }
    }

    fn page_axes(&mut self, c: &Canvas, config: &Config) {
        for (index, spec) in AXIS_SLIDERS.iter().enumerate() {
            self.slider_row(c, row_y(index), spec, config, true);
        }
        for (index, spec) in AXIS_TOGGLES.iter().enumerate() {
            self.toggle_row(c, row_y(AXIS_SLIDERS.len() + index), spec, config);
        }
    }

    fn page_shortcuts(&mut self, c: &Canvas, config: &Config) {
        let p = theme::current();
        for (index, spec) in SHORTCUTS.iter().enumerate() {
            let y = row_y(index);
            self.row(c, y, (spec.label)(i18n::t()), 200.0, true);
            let it = self.interaction(spec.id, true);
            let r = row_control(y, 200.0, CONTROL_HEIGHT);
            widgets::shortcut(c, r, (spec.get)(config), self.recording == Some(spec.id), &it);
            self.add(spec.id, r, Kind::Shortcut);
        }
        let t = i18n::t();
        let scope =
            if config.only_when_sim_focused { t.shortcut_scope_focused } else { t.shortcut_scope_global };
        let help = format!("{}\n\n{scope}", t.shortcut_help);
        c.paragraph(
            Rect::new(ROW_LEFT, row_y(SHORTCUTS.len()) + space::MD, ROW_WIDTH, 120.0),
            &help,
            TextStyle::Secondary,
            p.secondary_foreground,
        );
    }

    fn page_behavior(&mut self, c: &Canvas, config: &Config) {
        let p = theme::current();
        for (index, spec) in BEHAVIOR_TOGGLES.iter().enumerate() {
            self.toggle_row(c, row_y(index), spec, config);
        }
        let y = row_y(BEHAVIOR_TOGGLES.len()) + space::MD;
        c.text(
            Rect::new(ROW_LEFT, y, ROW_WIDTH, 16.0),
            i18n::t().sim_processes_caption,
            TextStyle::Caption,
            p.muted_foreground,
            Align::Left,
        );
        c.text(
            Rect::new(ROW_LEFT, y + 18.0, ROW_WIDTH, 20.0),
            &config.sim_processes.join("   "),
            TextStyle::Key,
            p.secondary_foreground,
            Align::Left,
        );
    }

    fn page_appearance(&mut self, c: &Canvas, config: &Config) {
        let t = i18n::t();

        let y = row_y(0);
        self.row(c, y, t.language, 200.0, true);
        let it = self.interaction(Id::Language, true);
        let r = row_control(y, 200.0, CONTROL_HEIGHT);
        widgets::select(c, r, config.lang().name(), &it);
        self.add(Id::Language, r, Kind::Select);

        let y = row_y(1);
        self.row(c, y, t.theme, 264.0, true);
        let theme_index =
            ThemePreference::ALL.iter().position(|t| *t == config.theme()).unwrap_or(0);
        self.segmented(
            c,
            Id::Theme,
            row_control(y, 264.0, CONTROL_HEIGHT),
            &[t.theme_system, t.theme_dark, t.theme_light],
            theme_index,
            true,
        );

        let y = row_y(2);
        self.row(c, y, t.tray_icon, 264.0, true);
        let style_index =
            TrayStyle::ALL.iter().position(|s| *s == config.tray_style()).unwrap_or(0);
        self.segmented(
            c,
            Id::TrayIcon,
            row_control(y, 264.0, CONTROL_HEIGHT),
            &[t.tray_mono, t.tray_color],
            style_index,
            true,
        );

        self.toggle_row(c, row_y(3), &OVERLAY_TOGGLE, config);

        // Position and size only matter while the indicator is on.
        let y = row_y(4);
        self.row(c, y, t.overlay_position, 200.0, config.overlay);
        let it = self.interaction(Id::OverlayAnchor, config.overlay);
        let r = row_control(y, 200.0, CONTROL_HEIGHT);
        widgets::select(c, r, anchor_label(config.anchor()), &it);
        if config.overlay {
            self.add(Id::OverlayAnchor, r, Kind::Select);
        }

        self.slider_row(c, row_y(5), &OVERLAY_SCALE, config, config.overlay);
    }

    fn footer(&mut self, c: &Canvas) {
        let p = theme::current();
        let t = i18n::t();
        // Sized by their labels, which change with the language. Laid out
        // right to left; registered left to right for the Tab order.
        let buttons = [
            (Id::Reset, t.restore_defaults, None, ButtonVariant::Destructive),
            (Id::OpenLog, t.open_log, None, ButtonVariant::Ghost),
            (Id::OpenConfig, t.settings_file, None, ButtonVariant::Ghost),
            (Id::Star, t.star, Some(icon::STAR), ButtonVariant::Ghost),
        ];
        let mut right = WIDTH - space::LG;
        let mut placed = Vec::new();
        for (id, label, glyph, variant) in buttons {
            let icon_width = if glyph.is_some() { 16.0 + space::SM } else { 0.0 };
            let width = (c.text_width(label, TextStyle::Body) + icon_width + 2.0 * space::MD).ceil();
            right -= width;
            placed.push((id, Rect::new(right, FOOTER_TOP, width, FOOTER_CONTROL), label, glyph, variant));
            right -= space::SM;
        }
        c.text(
            Rect::new(space::LG, FOOTER_TOP, right - space::LG, FOOTER_CONTROL),
            concat!("DuckYoke ", env!("CARGO_PKG_VERSION"), " · © David William"),
            TextStyle::Caption,
            p.muted_foreground,
            Align::Left,
        );
        for (id, r, label, glyph, variant) in placed.into_iter().rev() {
            self.button(c, id, r, label, glyph, variant);
        }
    }

    // --- input -----------------------------------------------------------------

    fn hit(&self, x: f32, y: f32) -> Option<(Widget, usize)> {
        let widget = self.widgets.iter().rev().find(|widget| widget.hit.contains(x, y))?;
        let segment = match widget.kind {
            Kind::Segmented { count, edges, .. } => {
                (0..count).find(|index| x < edges[index + 1]).unwrap_or(count - 1)
            }
            _ => 0,
        };
        Some((*widget, segment))
    }

    fn widget(&self, id: Id) -> Option<Widget> {
        self.widgets.iter().find(|widget| widget.id == id).copied()
    }

    fn stop_recording(&mut self) {
        self.recording = None;
        SUSPEND_HOTKEYS.store(false, Relaxed);
    }

    fn slide_to(&self, id: Id, x: f32) -> Action {
        let (Some(widget), Some(spec)) = (self.widget(id), slider_spec(id)) else {
            return Action::None;
        };
        let Kind::Slider { track } = widget.kind else { return Action::None };
        let fraction = ((x - track.x) / track.w).clamp(0.0, 1.0) as f64;
        let value = spec.snap(spec.min + fraction * (spec.max - spec.min));
        let set = spec.set;
        Action::Edit(Box::new(move |config| set(config, value)))
    }

    fn mouse_move(&mut self, x: f32, y: f32) -> Outcome {
        if let Some(id) = self.dragging {
            return Outcome { action: self.slide_to(id, x), redraw: true, capture: None };
        }
        let hover = self.hit(x, y).map(|(widget, segment)| (widget.id, segment));
        if hover == self.hover {
            return Outcome::default();
        }
        self.hover = hover;
        Outcome::redraw()
    }

    fn mouse_down(&mut self, x: f32, y: f32) -> Outcome {
        let mut outcome = Outcome::redraw();
        self.focus_visible = false;
        let hit = self.hit(x, y);
        if self.recording.is_some() && hit.map(|(widget, _)| widget.id) != self.recording {
            self.stop_recording();
        }
        let Some((widget, segment)) = hit else { return outcome };
        self.hover = Some((widget.id, segment));
        self.pressed = Some(widget.id);
        self.focus = Some(widget.id);
        outcome.capture = Some(true);
        if let Kind::Slider { .. } = widget.kind {
            self.dragging = Some(widget.id);
            outcome.action = self.slide_to(widget.id, x);
        }
        outcome
    }

    fn mouse_up(&mut self, x: f32, y: f32) -> Outcome {
        let Some(pressed) = self.pressed.take() else { return Outcome::default() };
        self.dragging = None;
        let mut outcome = Outcome { redraw: true, capture: Some(false), ..Outcome::default() };
        if let Some((widget, segment)) = self.hit(x, y) {
            if widget.id == pressed {
                outcome.action = self.activate(widget, segment);
            }
        }
        outcome
    }

    /// A mouse button other than the left one, while a shortcut is recorded.
    fn mouse_button(&mut self, button: MouseButton) -> Outcome {
        match self.recording {
            Some(id) => self.record(id, bind::format(Binding::Mouse(button)).unwrap_or_default()),
            None => Outcome::default(),
        }
    }

    fn activate(&mut self, widget: Widget, segment: usize) -> Action {
        match widget.kind {
            Kind::Button => match widget.id {
                Id::Power => Action::Power,
                Id::CenterAll => Action::CenterAll,
                Id::CenterRudder => Action::CenterRudder,
                Id::Star => Action::Star,
                Id::OpenConfig => Action::OpenConfig,
                Id::OpenLog => Action::OpenLog,
                Id::Reset => Action::Reset,
                _ => Action::None,
            },
            Kind::Toggle => match toggle_spec(widget.id) {
                Some(spec) => {
                    let (get, set) = (spec.get, spec.set);
                    Action::Edit(Box::new(move |config| set(config, !get(config))))
                }
                None => Action::None,
            },
            Kind::Segmented { .. } => self.select_segment(widget.id, segment),
            Kind::Select => Action::Menu(widget.id, widget.hit),
            Kind::Shortcut => {
                if self.recording == Some(widget.id) {
                    self.stop_recording();
                } else {
                    self.recording = Some(widget.id);
                    SUSPEND_HOTKEYS.store(true, Relaxed);
                }
                Action::None
            }
            Kind::Slider { .. } => Action::None,
        }
    }

    fn select_segment(&mut self, id: Id, segment: usize) -> Action {
        match id {
            Id::Tabs => {
                self.page = segment.min(PAGE_COUNT - 1);
                self.stop_recording();
                Action::None
            }
            Id::Theme => match ThemePreference::ALL.get(segment) {
                Some(theme) => {
                    let value = theme.as_str();
                    Action::Edit(Box::new(move |config| config.theme = value.into()))
                }
                None => Action::None,
            },
            Id::TrayIcon => match TrayStyle::ALL.get(segment) {
                Some(style) => {
                    let value = style.as_str();
                    Action::Edit(Box::new(move |config| config.tray_icon = value.into()))
                }
                None => Action::None,
            },
            _ => Action::None,
        }
    }

    /// Stores a new shortcut. A shortcut belongs to one action only, so it is
    /// taken away from any other action that had it.
    fn record(&mut self, id: Id, text: String) -> Outcome {
        self.stop_recording();
        let mut outcome = Outcome::redraw();
        if SHORTCUTS.iter().any(|spec| spec.id == id) {
            outcome.action = Action::Edit(Box::new(move |config| {
                for spec in &SHORTCUTS {
                    if spec.id == id {
                        (spec.set)(config, text.clone());
                    } else if !text.is_empty() && (spec.get)(config).eq_ignore_ascii_case(&text) {
                        (spec.set)(config, String::new());
                    }
                }
            }));
        }
        outcome
    }

    fn record_key(&mut self, id: Id, vk: u32, mods: u32) -> Outcome {
        match vk {
            // A modifier alone is not a shortcut yet.
            0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 => Outcome::default(),
            0x1B if mods == 0 => {
                self.stop_recording();
                Outcome::redraw()
            }
            0x08 | 0x2E if mods == 0 => self.record(id, String::new()),
            _ => match bind::format(Binding::Key { mods, vk }) {
                Some(text) => self.record(id, text),
                // A key this program cannot name: keep waiting.
                None => Outcome::default(),
            },
        }
    }

    fn move_focus(&mut self, backwards: bool) {
        self.focus_visible = true;
        let count = self.widgets.len();
        if count == 0 {
            return;
        }
        let current = self.focus.and_then(|id| self.widgets.iter().position(|w| w.id == id));
        let next = match (current, backwards) {
            (Some(index), false) => (index + 1) % count,
            (Some(index), true) => (index + count - 1) % count,
            (None, false) => 0,
            (None, true) => count - 1,
        };
        self.focus = Some(self.widgets[next].id);
    }

    /// Arrow keys, Home and End on the focused slider or segmented control.
    fn adjust(&mut self, vk: u32) -> Action {
        let Some(widget) = self.focus.and_then(|id| self.widget(id)) else { return Action::None };
        self.focus_visible = true;
        match widget.kind {
            Kind::Slider { .. } => {
                let Some(spec) = slider_spec(widget.id) else { return Action::None };
                Action::Edit(Box::new(move |config| {
                    let value = match vk {
                        0x24 => spec.min,
                        0x23 => spec.max,
                        0x25 | 0x28 => (spec.get)(config) - spec.step,
                        _ => (spec.get)(config) + spec.step,
                    };
                    (spec.set)(config, spec.snap(value));
                }))
            }
            Kind::Segmented { count, selected, .. } => {
                let target = match vk {
                    0x24 => 0,
                    0x23 => count - 1,
                    0x25 | 0x26 => selected.saturating_sub(1),
                    _ => (selected + 1).min(count - 1),
                };
                self.select_segment(widget.id, target)
            }
            _ => Action::None,
        }
    }

    /// `None` when the key is not for the window.
    fn key_down(&mut self, vk: u32, mods: u32) -> Option<Outcome> {
        if let Some(id) = self.recording {
            return Some(self.record_key(id, vk, mods));
        }
        let mut outcome = Outcome::redraw();
        match vk {
            0x09 => self.move_focus(mods & MOD_SHIFT != 0),
            0x20 | 0x0D => {
                let widget = self.focus.and_then(|id| self.widget(id))?;
                self.focus_visible = true;
                if !matches!(widget.kind, Kind::Segmented { .. }) {
                    outcome.action = self.activate(widget, 0);
                }
            }
            0x23..=0x28 => outcome.action = self.adjust(vk),
            _ => return None,
        }
        Some(outcome)
    }

    // --- buffer ----------------------------------------------------------------

    unsafe fn buffer(&mut self, window_dc: HDC, width: i32, height: i32) -> HDC {
        if let Some(buffer) = &self.buffer {
            if buffer.width == width && buffer.height == height {
                return buffer.dc;
            }
            SelectObject(buffer.dc, buffer.old_bitmap);
            DeleteObject(buffer.bitmap);
            DeleteDC(buffer.dc);
        }
        let dc = CreateCompatibleDC(window_dc);
        let bitmap = CreateCompatibleBitmap(window_dc, width, height);
        let old_bitmap = SelectObject(dc, bitmap);
        self.buffer = Some(Buffer { dc, bitmap, old_bitmap, width, height });
        dc
    }
}

// --- window procedure ------------------------------------------------------------

fn scale_of(hwnd: HWND) -> f32 {
    unsafe { GetDpiForWindow(hwnd).max(96) as f32 / 96.0 }
}

/// Client size in device pixels at `dpi`.
pub fn client_size(dpi: u32) -> (i32, i32) {
    let scale = dpi as f32 / 96.0;
    ((WIDTH * scale).round() as i32, (HEIGHT * scale).round() as i32)
}

pub unsafe fn invalidate(hwnd: HWND) {
    InvalidateRect(hwnd, null(), 0);
}

/// Repaints when the simulator-side state on screen is out of date. Called
/// from the UI timer.
pub unsafe fn refresh(hwnd: HWND) {
    if IsWindowVisible(hwnd) == 0 || IsIconic(hwnd) != 0 {
        return;
    }
    let stale = VIEW.with(|view| view.try_borrow().map(|view| view.shown != Some(Live::read())).unwrap_or(false));
    if stale {
        invalidate(hwnd);
    }
}

fn reduced_motion() -> bool {
    let mut animations: BOOL = 1;
    unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut animations as *mut BOOL as *mut _, 0);
    }
    animations == 0
}

unsafe fn paint(hwnd: HWND) {
    let mut paint: PAINTSTRUCT = zeroed();
    let window_dc = BeginPaint(hwnd, &mut paint);
    let mut client: RECT = zeroed();
    GetClientRect(hwnd, &mut client);
    let scale = scale_of(hwnd);
    let config = config::with(|c| c.clone());
    let live = Live::read();
    let app_icon = tray::load_icon(tray::ICON_APP, (32.0 * scale).round() as i32);

    let painted = VIEW.with(|view| {
        let Ok(mut view) = view.try_borrow_mut() else { return false };
        view.reduced_motion = reduced_motion();
        let dc = view.buffer(window_dc, client.right, client.bottom);
        {
            let canvas = Canvas::on_dc(dc, scale);
            view.draw(&canvas, &config, live, app_icon);
        }
        BitBlt(window_dc, 0, 0, client.right, client.bottom, dc, 0, 0, SRCCOPY);
        view.shown = Some(live);

        // The animation timer runs only while something is moving.
        if view.animating != view.timer_running {
            view.timer_running = view.animating;
            if view.animating {
                SetTimer(hwnd, TIMER_ANIMATION, ANIMATION_FRAME_MS, None);
            } else {
                KillTimer(hwnd, TIMER_ANIMATION);
            }
        }
        true
    });
    EndPaint(hwnd, &paint);
    if !painted {
        // The view was busy; paint again once it is free.
        invalidate(hwnd);
    }
}

fn modifiers() -> u32 {
    let down = |vk: i32| unsafe { GetKeyState(vk) } < 0;
    let mut mods = 0;
    if down(0x11) {
        mods |= MOD_CONTROL;
    }
    if down(0x12) {
        mods |= MOD_ALT;
    }
    if down(0x10) {
        mods |= MOD_SHIFT;
    }
    if down(0x5B) || down(0x5C) {
        mods |= MOD_WIN;
    }
    mods
}

/// Runs `input` on the view, then carries out what it asked for.
unsafe fn dispatch(hwnd: HWND, input: impl FnOnce(&mut View) -> Option<Outcome>) -> bool {
    let outcome = VIEW.with(|view| view.try_borrow_mut().ok().and_then(|mut view| input(&mut view)));
    let Some(outcome) = outcome else { return false };
    match outcome.capture {
        Some(true) => {
            SetCapture(hwnd);
        }
        Some(false) => {
            ReleaseCapture();
        }
        None => {}
    }
    let acted = !matches!(outcome.action, Action::None);
    perform(hwnd, outcome.action);
    if outcome.redraw || acted {
        invalidate(hwnd);
        // Paint now: input is resolved against what the last paint laid out.
        UpdateWindow(hwnd);
    }
    true
}

unsafe fn perform(hwnd: HWND, action: Action) {
    match action {
        Action::None => {}
        Action::Power => app::toggle(),
        Action::CenterAll => REQ_CENTER_ALL.store(true, Relaxed),
        Action::CenterRudder => REQ_CENTER_RUDDER.store(true, Relaxed),
        Action::Star => app::open(app::REPOSITORY_URL),
        Action::OpenConfig => {
            app::flush_config(hwnd);
            app::open(&app::config_path().to_string_lossy());
        }
        Action::OpenLog => app::open(&app::log_path().to_string_lossy()),
        Action::Reset => {
            let answer = app::message_box(
                hwnd,
                i18n::t().reset_confirm,
                MB_OKCANCEL | MB_ICONWARNING | MB_DEFBUTTON2,
            );
            if answer == IDOK {
                app::apply_config(hwnd, Config::default(), true);
            }
        }
        Action::Edit(edit) => {
            let mut config = config::with(|c| c.clone());
            edit(&mut config);
            app::apply_config(hwnd, config, true);
        }
        Action::Menu(id, r) => choose(hwnd, id, r),
    }
}

/// Opens the option list of a select as a native menu.
unsafe fn choose(hwnd: HWND, id: Id, r: Rect) {
    let (options, current): (Vec<&str>, Option<usize>) = match id {
        Id::OverlayAnchor => {
            let current = config::with(|c| c.anchor());
            (i18n::t().anchors.to_vec(), Anchor::ALL.iter().position(|a| *a == current))
        }
        Id::Language => {
            let current = config::with(|c| c.lang());
            (
                Lang::ALL.iter().map(|lang| lang.name()).collect(),
                Lang::ALL.iter().position(|l| *l == current),
            )
        }
        _ => return,
    };
    let menu = CreatePopupMenu();
    for (index, option) in options.iter().enumerate() {
        let checked = if current == Some(index) { MF_CHECKED } else { MF_UNCHECKED };
        let label: Vec<u16> = option.encode_utf16().chain(std::iter::once(0)).collect();
        AppendMenuW(menu, MF_STRING | checked, index + 1, label.as_ptr());
    }
    let scale = scale_of(hwnd);
    let mut origin = POINT {
        x: (r.x * scale).round() as i32,
        y: ((r.bottom() + space::XS) * scale).round() as i32,
    };
    ClientToScreen(hwnd, &mut origin);
    let chosen = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
        origin.x,
        origin.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    let Some(index) = (chosen as usize).checked_sub(1) else { return };
    let mut config = config::with(|c| c.clone());
    match id {
        Id::OverlayAnchor => {
            if let Some(anchor) = Anchor::ALL.get(index) {
                config.overlay_anchor = anchor.as_str().into();
            }
        }
        Id::Language => {
            if let Some(lang) = Lang::ALL.get(index) {
                config.language = lang.code().into();
            }
        }
        _ => {}
    }
    app::apply_config(hwnd, config, true);
}

/// Handles the messages of the window's content. `None` leaves the message
/// to the default window procedure.
pub unsafe fn handle(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
    let point = || {
        let scale = scale_of(hwnd);
        let x = (lparam & 0xFFFF) as i16 as f32;
        let y = ((lparam >> 16) & 0xFFFF) as i16 as f32;
        (x / scale, y / scale)
    };
    match message {
        WM_PAINT => {
            paint(hwnd);
            Some(0)
        }
        WM_ERASEBKGND => Some(1),
        WM_TIMER if wparam == TIMER_ANIMATION => {
            if IsWindowVisible(hwnd) != 0 {
                invalidate(hwnd);
            } else {
                // A hidden window never paints, so the paint that would stop
                // the timer never comes.
                KillTimer(hwnd, TIMER_ANIMATION);
                VIEW.with(|view| {
                    if let Ok(mut view) = view.try_borrow_mut() {
                        view.timer_running = false;
                    }
                });
            }
            Some(0)
        }
        WM_MOUSEMOVE => {
            let (x, y) = point();
            dispatch(hwnd, |view| {
                if !view.tracking_mouse {
                    view.tracking_mouse = true;
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    TrackMouseEvent(&mut track);
                }
                Some(view.mouse_move(x, y))
            });
            Some(0)
        }
        WM_MOUSELEAVE => {
            dispatch(hwnd, |view| {
                view.tracking_mouse = false;
                view.hover = None;
                Some(Outcome::redraw())
            });
            Some(0)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = point();
            dispatch(hwnd, |view| Some(view.mouse_down(x, y)));
            Some(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = point();
            dispatch(hwnd, |view| Some(view.mouse_up(x, y)));
            Some(0)
        }
        WM_MBUTTONDOWN => {
            dispatch(hwnd, |view| Some(view.mouse_button(MouseButton::Middle)));
            Some(0)
        }
        WM_XBUTTONDOWN => {
            let button = if (wparam >> 16) & 0xFFFF == 1 { MouseButton::X1 } else { MouseButton::X2 };
            dispatch(hwnd, |view| Some(view.mouse_button(button)));
            // An application that handles this message returns TRUE.
            Some(1)
        }
        WM_CAPTURECHANGED => {
            dispatch(hwnd, |view| {
                view.pressed = None;
                view.dragging = None;
                Some(Outcome::redraw())
            });
            Some(0)
        }
        WM_KILLFOCUS => {
            dispatch(hwnd, |view| {
                view.stop_recording();
                view.focus_visible = false;
                Some(Outcome::redraw())
            });
            Some(0)
        }
        WM_KEYDOWN => {
            let mods = modifiers();
            dispatch(hwnd, |view| view.key_down(wparam as u32, mods)).then_some(0)
        }
        // Alt combinations: taken only while a shortcut is being recorded, so
        // that Alt+F4 and the window menu keep working otherwise.
        WM_SYSKEYDOWN => {
            let mods = modifiers();
            dispatch(hwnd, |view| {
                let id = view.recording?;
                Some(view.record_key(id, wparam as u32, mods))
            })
            .then_some(0)
        }
        _ => None,
    }
}
