//! DuckYoke: mouse yoke for Microsoft Flight Simulator.
//!
//! Mouse movement drives ailerons and elevator, the wheel drives the rudder,
//! and all three move at the same time. Three threads share atomics:
//! the UI (window, tray, shortcuts, indicator), the mouse hook, and the
//! simulator link.
//!
//! The UI is drawn from the design tokens in `theme`; DESIGN_SYSTEM.md
//! documents them.

#![windows_subsystem = "windows"]

mod app;
mod axes;
mod bind;
mod config;
mod gfx;
mod hook;
mod i18n;
mod log;
mod overlay;
mod simconnect;
mod state;
mod theme;
mod tray;
mod viz;
mod widgets;
mod window;
mod worker;

fn main() {
    app::run();
}
