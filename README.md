<p align="center">
  <img src="assets/logo.svg" width="128" alt="DuckYoke logo">
</p>

<h1 align="center">DuckYoke</h1>

<p align="center">
  A mouse yoke for Microsoft Flight Simulator 2024 and 2020.<br>
  The mouse moves the yoke. The wheel moves the rudder. Both at the same time.
</p>

<p align="center">
  <a href="https://github.com/sluucke/duckyoke/stargazers"><img src="https://img.shields.io/github/stars/sluucke/duckyoke?style=social" alt="Star DuckYoke on GitHub"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-blue" alt="MIT license"></a>
</p>

![DuckYoke window, dark theme](docs/screenshot-dark.png)

## What it does

Flight Simulator X had a mouse yoke: you moved the mouse and the yoke moved
with it. Flight Simulator 2024 does not. DuckYoke brings it back and adds the
rudder:

- **Mouse = yoke.** Left and right move the ailerons, forward and back move
  the elevator.
- **Wheel = rudder, at the same time.** There is no mode to switch. The rudder
  stays where the wheel left it; the middle button centers it.
- **The wheel does not zoom** the simulator view while the yoke is on.
- **One shortcut** turns the yoke on and off (`Ctrl+Shift+Y` by default), so
  the mouse goes back to clicking cockpit switches when you need it.
- **Shortcuts only work while the simulator has focus**, so they never take
  keys from other programs.
- **On-screen indicator** shows yoke and rudder position while the yoke is on.
- **Five languages:** English, Português (Brasil), Español, Français, Deutsch.
- **Dark and light themes**, following Windows by default.

DuckYoke is one small `.exe`. It has no installer and no dependencies, and it
does not need `SimConnect.dll`: it speaks the SimConnect protocol directly to
the simulator on the same computer. It does not change any simulator file.

> **Status: early.** The connection, the axis events and the mouse capture are
> tested against a stand-in simulator ([`examples/fake_sim.rs`](examples/fake_sim.rs)).
> Testing inside Flight Simulator 2024 itself is still in progress. If
> something does not work for you, please [open an issue](https://github.com/sluucke/duckyoke/issues)
> and attach `duckyoke.log`.

## Download

Get `DuckYoke.exe` from the [latest release](https://github.com/sluucke/duckyoke/releases/latest).
There is nothing to install: put the file in a folder of its own and run it.

The exe is not code-signed, so Windows SmartScreen may warn the first time
you run it ("More info" > "Run anyway"). Each release lists the SHA-256 of
the file. You can also [build it yourself](#build).

## Use

1. Start `DuckYoke.exe`. It stays in the system tray.
2. Start the simulator and load a flight. DuckYoke connects by itself and
   shows **Connected**.
3. With the simulator window in front, press `Ctrl+Shift+Y`.
4. Fly. Press `Ctrl+Shift+Y` again to get the mouse back.

| Default | Action |
|---|---|
| `Ctrl+Shift+Y` | Turn the yoke on / off |
| `Ctrl+Shift+C` | Center yoke and rudder |
| Middle mouse button | Center the rudder only |
| Mouse wheel | Rudder, 4 % of the travel per notch |

Everything is adjustable in the window: mouse travel, sensitivity per axis,
axis inversion, rudder step, shortcuts (keyboard or mouse side buttons),
cursor lock, language, theme, tray icon and the on-screen indicator.

![DuckYoke appearance settings, light theme](docs/screenshot-light.png)

Settings are saved to `duckyoke.toml` next to the exe. The file is commented
and can be edited by hand; use tray menu > Settings > Reload from file
afterwards.

Closing the window does not exit: DuckYoke keeps running in the tray. Exit is
in the tray menu.

Synthetic mouse input (Parsec, Steam Remote Play, AutoHotkey) is ignored by
default. Turn on "Accept synthetic mouse input" under Behavior if you need it.

## Build

Requirements: Windows 10 or 11 and [Rust](https://rustup.rs) (stable, MSVC
toolchain).

```
cargo build --release
```

The result is `target\release\duckyoke.exe`.

```
cargo test
cargo run --example fake_sim
```

`fake_sim` listens on the simulator's SimConnect pipe and prints the axis
events it receives, so DuckYoke can be tried without the simulator running.

## How it works

- A low-level mouse hook (`WH_MOUSE_LL`) reads mouse movement and the wheel
  while the yoke is on. Movement becomes aileron and elevator position, wheel
  notches become rudder position. The wheel message is not passed on, which
  is why the view does not zoom.
- A worker thread sends `AXIS_AILERONS_SET`, `AXIS_ELEVATOR_SET` and
  `AXIS_RUDDER_SET` to the simulator over its local SimConnect named pipe.
- The window is drawn by the application itself with GDI+ on the Win32 API:
  no web view and no UI framework. [DESIGN_SYSTEM.md](DESIGN_SYSTEM.md)
  describes the tokens, the components and the rules.

| File | Role |
|---|---|
| [`src/hook.rs`](src/hook.rs) | Mouse hook |
| [`src/axes.rs`](src/axes.rs) | Mouse movement to axis positions |
| [`src/simconnect.rs`](src/simconnect.rs) | SimConnect wire protocol |
| [`src/worker.rs`](src/worker.rs) | Connection and sending |
| [`src/window.rs`](src/window.rs), [`src/widgets.rs`](src/widgets.rs), [`src/theme.rs`](src/theme.rs) | Interface |
| [`src/i18n.rs`](src/i18n.rs) | Translations |
| [`src/config.rs`](src/config.rs) | Settings file |

## Translations

All interface text is in [`src/i18n.rs`](src/i18n.rs), one block per
language. To fix a translation, edit the text there. To add a language, add a
variant to `Lang` and one `Text` block; the compiler reports any entry that
is missing.

## Star

If DuckYoke is useful to you, [give it a star](https://github.com/sluucke/duckyoke).
The window has a button for it too.

## License

[MIT](LICENSE) © 2026 David William

DuckYoke is not affiliated with Microsoft or Asobo Studio. Microsoft Flight
Simulator is a trademark of Microsoft Corporation.
