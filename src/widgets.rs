//! Component drawing. Each function paints one component in one state; the
//! window decides layout and tracks interaction. Colours, sizes and type all
//! come from the theme tokens.

use crate::gfx::{Align, Canvas, Rect};
use crate::i18n;
use crate::theme::{self, icon, radius, size, space, Color, TextStyle};

/// Interaction state of one component.
#[derive(Clone, Copy, Debug)]
pub struct Interaction {
    /// 0 to 1, animated towards 1 while the pointer is over the component.
    pub hover: f32,
    pub pressed: bool,
    /// Keyboard focus that should be visible.
    pub focused: bool,
    pub enabled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonVariant {
    /// The one main action of a surface.
    Primary,
    /// Ordinary actions.
    Secondary,
    /// Low-emphasis actions, such as footer links.
    Ghost,
    /// Actions that discard something.
    Destructive,
}

fn alpha(color: Color, opacity: f32) -> Color {
    color.alpha((opacity.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Focus ring: two pixels wide, two pixels away from the component.
pub fn focus_ring(c: &Canvas, r: Rect, corner: f32) {
    let reach = size::FOCUS_OFFSET + size::FOCUS_RING;
    c.stroke_round(r.outset(reach), corner + reach, theme::current().ring, size::FOCUS_RING);
}

pub fn button(
    c: &Canvas,
    r: Rect,
    label: &str,
    glyph: Option<char>,
    variant: ButtonVariant,
    it: &Interaction,
) {
    let p = theme::current();
    let (fill, border, text) = if !it.enabled {
        match variant {
            ButtonVariant::Primary => (Some(p.surface_hover), None, p.disabled),
            ButtonVariant::Ghost => (None, None, p.disabled),
            _ => (None, Some(p.border), p.disabled),
        }
    } else {
        match variant {
            ButtonVariant::Primary => {
                let fill =
                    if it.pressed { p.primary_pressed } else { p.primary.mix(p.primary_hover, it.hover) };
                (Some(fill), None, p.primary_foreground)
            }
            ButtonVariant::Secondary => {
                let fill = if it.pressed {
                    p.background
                } else {
                    p.surface_elevated.mix(p.surface_hover, it.hover)
                };
                (Some(fill), Some(p.border), p.foreground)
            }
            ButtonVariant::Ghost => {
                let fill = if it.pressed { p.border } else { alpha(p.surface_hover, it.hover) };
                (Some(fill), None, p.secondary_foreground.mix(p.foreground, it.hover))
            }
            ButtonVariant::Destructive => {
                let opacity = if it.pressed { 0.24 } else { 0.14 * it.hover };
                (
                    Some(alpha(p.destructive, opacity)),
                    Some(p.border.mix(p.destructive, it.hover)),
                    p.destructive,
                )
            }
        }
    };

    if let Some(fill) = fill {
        c.fill_round(r, radius::CONTROL, fill);
    }
    if let Some(border) = border {
        c.stroke_round(r, radius::CONTROL, border, size::BORDER);
    }

    let style = if variant == ButtonVariant::Primary { TextStyle::BodyStrong } else { TextStyle::Body };
    match glyph {
        Some(glyph) => {
            let icon_size = 16.0;
            let content = icon_size + space::SM + c.text_width(label, style);
            let x = r.center_x() - content / 2.0;
            c.glyph(Rect::new(x, r.y, icon_size, r.h), glyph, TextStyle::Icon, text);
            let label_x = x + icon_size + space::SM;
            c.text(Rect::new(label_x, r.y, r.right() - label_x, r.h), label, style, text, Align::Left);
        }
        None => c.text(r, label, style, text, Align::Center),
    }
    if it.focused {
        focus_ring(c, r, radius::CONTROL);
    }
}

pub const TOGGLE_WIDTH: f32 = 40.0;
pub const TOGGLE_HEIGHT: f32 = 20.0;

/// `position` is 0 for off and 1 for on; values in between are the knob
/// travelling.
pub fn toggle(c: &Canvas, r: Rect, position: f32, it: &Interaction) {
    let p = theme::current();
    let (track, border, knob) = if !it.enabled {
        (p.surface, p.border, p.disabled)
    } else {
        let on = if it.pressed { p.primary_pressed } else { p.primary.mix(p.primary_hover, it.hover) };
        (
            p.surface_elevated.mix(on, position),
            p.muted_foreground.mix(on, position),
            p.muted_foreground.mix(p.foreground, it.hover).mix(p.primary_foreground, position),
        )
    };
    c.panel(r, radius::FULL, track, Some(border));
    let knob_radius = if it.pressed { 5.0 } else { 6.0 + it.hover };
    let inset = r.h / 2.0;
    let x = r.x + inset + position * (r.w - 2.0 * inset);
    c.fill_circle(x, r.center_y(), knob_radius, knob);
    if it.focused {
        focus_ring(c, r, radius::FULL);
    }
}

pub const SLIDER_TRACK_HEIGHT: f32 = 4.0;
const SLIDER_THUMB_RADIUS: f32 = 9.0;

/// `fraction` is the value's position along `track`, 0 to 1.
pub fn slider(c: &Canvas, track: Rect, fraction: f32, it: &Interaction) {
    let p = theme::current();
    let fraction = fraction.clamp(0.0, 1.0);
    let accent = if !it.enabled {
        p.disabled
    } else if it.pressed {
        p.primary_pressed
    } else {
        p.primary.mix(p.primary_hover, it.hover)
    };
    c.fill_round(track, radius::FULL, p.border.mix(p.muted_foreground, 0.4));
    c.fill_round(Rect::new(track.x, track.y, track.w * fraction, track.h), radius::FULL, accent);

    let (x, y) = (track.x + track.w * fraction, track.center_y());
    c.fill_circle(x, y, SLIDER_THUMB_RADIUS, p.surface_elevated);
    c.stroke_circle(x, y, SLIDER_THUMB_RADIUS, p.border.mix(p.muted_foreground, 0.4), size::BORDER);
    let dot = if !it.enabled {
        4.5
    } else if it.pressed {
        4.0
    } else {
        4.5 + 1.5 * it.hover
    };
    c.fill_circle(x, y, dot, accent);
    if it.focused {
        let reach = size::FOCUS_OFFSET + size::FOCUS_RING;
        c.stroke_circle(x, y, SLIDER_THUMB_RADIUS + reach, p.ring, size::FOCUS_RING);
    }
}

pub const MAX_SEGMENTS: usize = 6;

/// Left edge of every segment, then the right edge of the last one. Segments
/// share the width equally; if a label would not fit its share, the widths
/// follow the labels instead.
pub fn segment_edges(c: &Canvas, r: Rect, options: &[&str]) -> [f32; MAX_SEGMENTS + 1] {
    let count = options.len().min(MAX_SEGMENTS);
    let mut needed = [0.0f32; MAX_SEGMENTS];
    for (width, option) in needed.iter_mut().zip(options) {
        *width = c.text_width(option, TextStyle::BodyStrong) + 2.0 * space::MD + 2.0 * SEGMENT_INSET;
    }
    let equal = r.w / count as f32;
    let total: f32 = needed[..count].iter().sum();
    let fits = needed[..count].iter().all(|width| *width <= equal);

    let mut edges = [r.right(); MAX_SEGMENTS + 1];
    let mut x = r.x;
    for index in 0..count {
        edges[index] = x;
        x += if fits { equal } else { needed[index] * r.w / total };
    }
    edges
}

const SEGMENT_INSET: f32 = 3.0;

/// A set of mutually exclusive options, also used for the page tabs. The
/// selected option has its own fill, a heavier weight and an accent underline.
/// Returns the segment edges, for hit testing.
pub fn segmented(
    c: &Canvas,
    r: Rect,
    options: &[&str],
    selected: usize,
    hover: Option<usize>,
    it: &Interaction,
) -> [f32; MAX_SEGMENTS + 1] {
    let p = theme::current();
    c.panel(r, radius::CONTROL, p.background, Some(p.border));
    let edges = segment_edges(c, r, options);
    for (index, option) in options.iter().enumerate().take(MAX_SEGMENTS) {
        let segment =
            Rect::new(edges[index], r.y, edges[index + 1] - edges[index], r.h).inset(SEGMENT_INSET);
        if index == selected {
            c.panel(segment, radius::SMALL, p.surface_elevated, Some(p.border));
            let accent = if it.enabled { p.primary } else { p.disabled };
            c.fill_round(
                Rect::new(segment.center_x() - 8.0, segment.bottom() - 3.0, 16.0, 2.0),
                radius::FULL,
                accent,
            );
            let color = if it.enabled { p.foreground } else { p.disabled };
            c.text(segment, option, TextStyle::BodyStrong, color, Align::Center);
        } else {
            let hovered = it.enabled && hover == Some(index);
            if hovered {
                c.fill_round(segment, radius::SMALL, alpha(p.surface_hover, 0.7));
            }
            let color = if !it.enabled {
                p.disabled
            } else if hovered {
                p.foreground
            } else {
                p.secondary_foreground
            };
            c.text(segment, option, TextStyle::Body, color, Align::Center);
        }
    }
    if it.focused {
        focus_ring(c, r, radius::CONTROL);
    }
    edges
}

/// A closed select: current value and a chevron. The list itself is a native
/// popup menu.
pub fn select(c: &Canvas, r: Rect, value: &str, it: &Interaction) {
    let p = theme::current();
    let (fill, text) = if !it.enabled {
        (p.surface, p.disabled)
    } else if it.pressed {
        (p.background, p.foreground)
    } else {
        (p.surface_elevated.mix(p.surface_hover, it.hover), p.foreground)
    };
    c.panel(r, radius::CONTROL, fill, Some(p.border));
    let chevron = Rect::new(r.right() - space::MD - 12.0, r.y, 12.0, r.h);
    c.text(
        Rect::new(r.x + space::MD, r.y, chevron.x - space::SM - r.x - space::MD, r.h),
        value,
        TextStyle::Body,
        text,
        Align::Left,
    );
    let chevron_color = if it.enabled { p.secondary_foreground } else { p.disabled };
    c.glyph(chevron, icon::CHEVRON_DOWN, TextStyle::IconSmall, chevron_color);
    if it.focused {
        focus_ring(c, r, radius::CONTROL);
    }
}

/// One key of a shortcut. Returns the width it used.
pub fn keycap(c: &Canvas, x: f32, y: f32, height: f32, key: &str) -> f32 {
    let p = theme::current();
    let width = (c.text_width(key, TextStyle::Key) + space::MD).max(height);
    let r = Rect::new(x, y, width, height);
    c.panel(r, radius::SMALL, p.surface_elevated, Some(p.border));
    c.text(r, key, TextStyle::Key, p.foreground, Align::Center);
    width
}

/// Shortcut indicator that doubles as the field that records a new shortcut.
pub fn shortcut(c: &Canvas, r: Rect, binding: &str, recording: bool, it: &Interaction) {
    let p = theme::current();
    let border = if recording { p.primary } else { p.border.mix(p.muted_foreground, it.hover) };
    c.panel(r, radius::CONTROL, p.background, Some(border));
    let text = Rect::new(r.x + space::MD, r.y, r.w - 2.0 * space::MD, r.h);
    if recording {
        c.text(text, i18n::t().press_shortcut, TextStyle::Secondary, p.primary, Align::Left);
    } else if binding.is_empty() {
        c.text(text, i18n::t().no_shortcut, TextStyle::Secondary, p.muted_foreground, Align::Left);
    } else {
        let mut x = r.x + space::XS;
        for key in binding.split('+') {
            x += keycap(c, x, r.y + space::XS, r.h - 2.0 * space::XS, key) + space::XS;
        }
    }
    if it.focused {
        focus_ring(c, r, radius::CONTROL);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Success,
    Accent,
    Warning,
    Error,
    Neutral,
}

/// Status indicator: a caption, then a dot and the state in words. The state
/// is always written out; the dot only reinforces it. `solid` dots mark states
/// where something is happening, hollow ones mark idle states.
pub fn status(c: &Canvas, r: Rect, caption: &str, label: &str, tone: Tone, solid: bool) {
    let p = theme::current();
    let color = match tone {
        Tone::Success => p.success,
        Tone::Accent => p.primary,
        Tone::Warning => p.warning,
        Tone::Error => p.destructive,
        Tone::Neutral => p.muted_foreground,
    };
    c.text(Rect::new(r.x, r.y, r.w, 16.0), caption, TextStyle::Caption, p.muted_foreground, Align::Left);
    let line = Rect::new(r.x, r.y + 18.0, r.w, 20.0);
    let (x, y) = (line.x + 5.0, line.center_y());
    if solid {
        c.fill_circle(x, y, 4.5, color);
    } else {
        c.stroke_circle(x, y, 4.5, color, 1.5);
    }
    c.text(
        Rect::new(line.x + 16.0, line.y, line.w - 16.0, line.h),
        label,
        TextStyle::BodyStrong,
        p.foreground,
        Align::Left,
    );
}

/// Section header: an icon and a title.
pub fn section_header(c: &Canvas, r: Rect, glyph: char, title: &str) {
    let p = theme::current();
    c.glyph(Rect::new(r.x, r.y, 16.0, r.h), glyph, TextStyle::Icon, p.secondary_foreground);
    let x = r.x + 16.0 + space::SM;
    c.text(
        Rect::new(x, r.y, r.right() - x, r.h),
        title,
        TextStyle::ComponentTitle,
        p.foreground,
        Align::Left,
    );
}

/// Telemetry display: a label, the state in words and the exact value in
/// tabular figures.
pub fn telemetry(c: &Canvas, r: Rect, label: &str, direction: &str, value: &str) {
    let p = theme::current();
    c.text(Rect::new(r.x, r.y, 80.0, r.h), label, TextStyle::Secondary, p.secondary_foreground, Align::Left);
    c.text(
        Rect::new(r.x + 80.0, r.y, r.w - 170.0, r.h),
        direction,
        TextStyle::Caption,
        p.muted_foreground,
        Align::Left,
    );
    c.text(Rect::new(r.right() - 90.0, r.y, 90.0, r.h), value, TextStyle::Telemetry, p.foreground, Align::Right);
}
