//! Flight-control visualization, shared by the window and the on-screen
//! indicator: a marker in a square for the yoke and a marker on a bar for the
//! rudder. Positions are drawn exactly as given, with no smoothing.

use crate::gfx::{Canvas, Rect};
use crate::theme::{radius, size, Color, Palette};

/// How the position marker is drawn. Shape changes with state, so the state
/// never depends on colour alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Marker {
    /// The mouse is driving the simulator: solid, accent colour.
    Live,
    /// The yoke is on but its input is not reaching the simulator: hollow,
    /// warning colour.
    Held,
    /// The yoke is off: hollow, inactive colour.
    Off,
}

pub struct Style {
    panel: Color,
    border: Color,
    guide: Color,
    /// Neutral-position reference marks.
    reference: Color,
    live: Color,
    held: Color,
    off: Color,
}

impl Style {
    pub fn new(palette: &Palette) -> Style {
        Style {
            panel: palette.background,
            border: palette.border,
            guide: palette.border,
            reference: palette.secondary,
            live: palette.primary,
            held: palette.warning,
            off: palette.disabled,
        }
    }

    fn marker(&self, marker: Marker) -> Color {
        match marker {
            Marker::Live => self.live,
            Marker::Held => self.held,
            Marker::Off => self.off,
        }
    }
}

/// Distance from the panel edge to the travel limit.
const TRAVEL_MARGIN: f32 = 12.0;

/// Yoke position in a square: `roll` moves the marker right, `pitch` (pull)
/// moves it down, the same way the mouse moves. Both are -1 to 1.
pub fn yoke(c: &Canvas, r: Rect, roll: f32, pitch: f32, marker: Marker, style: &Style) {
    c.panel(r, radius::CONTAINER, style.panel, Some(style.border));

    // The inner outline is the travel limit: the marker's centre touches it
    // at full deflection.
    let bounds = r.inset(TRAVEL_MARGIN);
    c.stroke_round(bounds, radius::SMALL, style.guide, size::BORDER);
    let (cx, cy) = (bounds.center_x(), bounds.center_y());
    c.fill_rect(Rect::new(cx - 0.5, bounds.y, 1.0, bounds.h), style.guide);
    c.fill_rect(Rect::new(bounds.x, cy - 0.5, bounds.w, 1.0), style.guide);

    // Half-deflection ticks.
    for half in [-0.5, 0.5] {
        let x = cx + half * bounds.w / 2.0;
        let y = cy + half * bounds.h / 2.0;
        c.fill_rect(Rect::new(x - 0.5, cy - 3.0, 1.0, 6.0), style.guide);
        c.fill_rect(Rect::new(cx - 3.0, y - 0.5, 6.0, 1.0), style.guide);
    }

    // Neutral position.
    c.stroke_circle(cx, cy, 4.5, style.reference, 1.5);

    let x = cx + roll.clamp(-1.0, 1.0) * bounds.w / 2.0;
    let y = cy + pitch.clamp(-1.0, 1.0) * bounds.h / 2.0;
    let color = style.marker(marker);
    // A ring of panel colour keeps the marker readable over the guide lines.
    c.fill_circle(x, y, 8.5, style.panel);
    match marker {
        Marker::Live => c.fill_circle(x, y, 6.5, color),
        Marker::Held | Marker::Off => c.stroke_circle(x, y, 6.5, color, 2.0),
    }
}

/// Rudder position on a horizontal bar: positive is right. -1 to 1.
pub fn rudder(c: &Canvas, r: Rect, rudder: f32, marker: Marker, style: &Style) {
    c.panel(r, radius::SMALL, style.panel, Some(style.border));

    let thumb_width = 8.0;
    let travel = (r.w - 2.0 * TRAVEL_MARGIN) / 2.0;
    let cx = r.center_x();
    let x = cx + rudder.clamp(-1.0, 1.0) * travel;
    let color = style.marker(marker);

    // Deflection from neutral.
    if marker == Marker::Live {
        let (left, right) = if x < cx { (x, cx) } else { (cx, x) };
        c.fill_rect(
            Rect::new(left, r.y + 3.0, right - left, r.h - 6.0),
            style.panel.mix(color, 0.35),
        );
    }

    // Travel limits and neutral position.
    for limit in [cx - travel, cx + travel] {
        c.fill_rect(Rect::new(limit - 0.5, r.y + 3.0, 1.0, r.h - 6.0), style.guide);
    }
    c.fill_rect(Rect::new(cx - 1.0, r.y + 2.0, 2.0, r.h - 4.0), style.reference);

    let thumb = Rect::new(x - thumb_width / 2.0, r.y + 2.0, thumb_width, r.h - 4.0);
    match marker {
        Marker::Live => c.fill_round(thumb, 2.0, color),
        Marker::Held | Marker::Off => {
            c.fill_round(thumb, 2.0, style.panel);
            c.stroke_round(thumb, 2.0, color, 2.0);
        }
    }
}
