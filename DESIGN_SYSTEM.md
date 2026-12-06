# DuckYoke Design System

DuckYoke is a mouse yoke for Microsoft Flight Simulator, by David William.
This document describes the design system as it is implemented in the
application: the tokens, the components and the rules for using them.

The application is a native Windows program written in Rust on the Win32 API.
There is no web view and no UI framework. Every surface is drawn by the
application from the tokens in [`src/theme.rs`](src/theme.rs).

## 1. Principles

- **A cockpit instrument, not a dashboard.** The window is compact and fixed in
  size. Connectivity and yoke state are visible at all times in the header.
- **Windows 11 Fluent in structure, DuckYoke in colour.** Native title bar,
  native menus, native dialogs. Navy surfaces, cyan for interaction, orange
  only as a reference mark.
- **State is never colour alone.** Every state is also a word, and markers
  change shape as well as colour.
- **Telemetry is exact.** Control positions are drawn as they are, with no
  smoothing and no animation.
- **Borders before shadows.** Surfaces are separated by one-pixel borders.
  Nothing has a drop shadow.

## 2. Where things live

| File | Role |
|---|---|
| [`src/theme.rs`](src/theme.rs) | All tokens: colours, spacing, radii, sizes, motion, type scale, icon glyphs, theme selection |
| [`src/gfx.rs`](src/gfx.rs) | Drawing layer: anti-aliased shapes (GDI+), text (GDI), DPI scaling, pixel snapping |
| [`src/widgets.rs`](src/widgets.rs) | Components: one function per component, one call per state |
| [`src/viz.rs`](src/viz.rs) | Flight-control visualization, shared by the window and the indicator |
| [`src/window.rs`](src/window.rs) | The window: layout, interaction state, keyboard and mouse input |
| [`src/overlay.rs`](src/overlay.rs) | The on-screen indicator shown over the simulator |
| [`src/tray.rs`](src/tray.rs) | Tray icon, tooltip, notifications and menu |
| [`assets/`](assets) | Brand icons (`.ico`), the resource script and the application manifest |

**Rule:** components and screens take every colour, size, radius, duration and
font from `theme.rs`. No colour literal exists outside that file. Layout
positions specific to one screen are named constants at the top of that
screen's module, built from the spacing scale where a scale value applies.

## 3. Colour

### 3.1 Brand palette

`theme::brand`. Components do not use these directly; they use the semantic
tokens below.

| Name | Value |
|---|---|
| Midnight Navy | `#0F3251` |
| Flight Cyan | `#1FC6E4` |
| Sky Cyan | `#26DAF3` |
| Deep Cyan | `#00ABC9` |
| Duck Orange | `#FF9002` |
| Deep Orange | `#E96B00` |
| Cloud White | `#FAFBFD` |
| Dark Surface | `#10263A` |
| Light Surface | `#F1F6FA` |
| Inactive Gray | `#8A96A3` |

### 3.2 Semantic tokens

`theme::Palette`, with one instance per theme: `theme::DARK` and
`theme::LIGHT`. `theme::current()` returns the active one.

| Token | Use | Dark | Light |
|---|---|---|---|
| `background` | Page, insets, input wells | `#10263A` | `#F1F6FA` |
| `surface` | Panels | `#142D43` | `#FFFFFF` |
| `surface_elevated` | Controls on a panel, key caps | `#19364D` | `#FFFFFF` |
| `surface_hover` | Hover fill | `#203D55` | `#E8F0F6` |
| `border` | One-pixel borders, rules | `#29455D` | `#D6E0E9` |
| `foreground` | Primary text | `#FAFBFD` | `#0F3251` |
| `secondary_foreground` | Secondary text | `#A4B5C5` | `#52687B` |
| `muted_foreground` | Captions, units, placeholders | `#8A96A3` | `#5E6E84` |
| `primary` | Interactive accent | `#1FC6E4` | `#007A96` |
| `primary_hover` | Accent, hover | `#26DAF3` | `#006B85` |
| `primary_pressed` | Accent, pressed | `#00ABC9` | `#005C73` |
| `primary_foreground` | Text on `primary` | `#10263A` | `#FFFFFF` |
| `secondary` | Brand accent, reference marks only | `#FF9002` | `#E96B00` |
| `success` | Connected | `#22C55E` | `#15803D` |
| `warning` | Paused, input not reaching the simulator | `#F59E0B` | `#B45309` |
| `destructive` | Errors, destructive actions | `#F87171` | `#B91C1C` |
| `info` | Informational | `#38BDF8` | `#0369A1` |
| `disabled` | Disabled controls, inactive markers | `#8A96A3` | `#8A96A3` |
| `ring` | Keyboard focus ring | `#26DAF3` | `#007A96` |

### 3.3 Departures from the guideline values

The guideline asks for WCAG AA and allows theme-specific variants where
contrast requires them. A unit test (`text_colours_meet_wcag_aa` in
`theme.rs`) measures every text colour against every surface it is used on and
fails below 4.5:1. Three guideline values did not pass and were
replaced by the nearest step of the same hue that does:

| Token | Guideline | Implemented | Reason |
|---|---|---|---|
| `destructive`, dark | `#EF4444` | `#F87171` | 4.1:1 or less on the dark surfaces |
| `destructive`, light | `#EF4444` | `#B91C1C` | 3.5:1 on the light page |
| `muted_foreground`, light | `#64748B` | `#5E6E84` | 4.4:1 on the light page |

The light theme also uses darker `success`, `warning` and `info` than the
dark theme, for the same reason.

One limit remains: `muted_foreground` on `surface_elevated` is 4.2:1 in the
dark theme. Muted text is therefore used on `background` and `surface` only.

### 3.4 Colour rules

- **Cyan means interactive or live.** Primary buttons, selected segments, on
  toggles, slider fill, the focus ring, the live position marker.
- **Orange is a reference mark.** It marks the neutral position in the
  flight-control visualization. It is never used for a control or a state.
- **Green, amber and red are states only**, never decoration.
- **Gray means off or unavailable.**
- Hover and pressed colours are computed from the tokens
  (`Color::mix`, or the token at reduced opacity), not chosen by hand.

## 4. Themes

Three preferences: **System**, **Dark**, **Light**. System follows the Windows
app mode (`AppsUseLightTheme`) and changes live when Windows changes.

- The preference is stored in the settings file as `theme = "system" | "dark" | "light"`.
- It is set in the window under Appearance > Theme.
- `theme::apply(preference)` resolves it. Every surface reads `theme::current()`
  when it paints, so a theme change is a repaint.
- The native title bar follows the theme: dark-mode flag on Windows 10, plus
  caption, text and border colours from the palette on Windows 11.
- **The on-screen indicator always uses the dark palette.** It sits on the
  simulator's image, where a light panel would glare in a dark cockpit.

## 5. Typography

| Family token | Face | Fallback | Use |
|---|---|---|---|
| `Family::Ui` | Segoe UI Variable Text | Segoe UI | Interface text |
| `Family::Display` | Segoe UI Variable Display | Segoe UI | 20px and above |
| `Family::Mono` | Cascadia Mono | Consolas | Telemetry, values, key names |
| `Family::Icon` | Segoe Fluent Icons | Segoe MDL2 Assets | Icons |

The fallback is chosen once at start-up, when the preferred face is not
installed.

`theme::TextStyle` is the type scale. Sizes are logical pixels.

| Style | Size / weight | Use |
|---|---|---|
| `Display` | 28 / 600 | Reserved |
| `PageTitle` | 22 / 600 | Reserved |
| `SectionTitle` | 16 / 600 | Product name in the header |
| `ComponentTitle` | 14 / 500 | Section headers |
| `Body` | 13 / 400 | Labels, buttons, options |
| `BodyStrong` | 13 / 600 | Primary button, selected segment, state words |
| `Secondary` | 12 / 400 | Help text, telemetry labels |
| `Caption` | 11 / 400 | Captions, hints, footer |
| `CaptionStrong` | 11 / 600 | Reserved |
| `Telemetry` | 13 / 500 mono | Axis values, slider values |
| `TelemetryLarge` | 18 / 500 mono | Reserved |
| `Key` | 12 / 500 mono | Key caps, process names |
| `IconSmall` / `Icon` / `IconLarge` | 12 / 16 / 20 | Icon glyphs |

Rules:

- Numbers that change are set in the mono family, so digits do not shift
  sideways as values change.
- Text is sentence case. No all-caps labels.
- One line of text is ellipsized when it does not fit. It is never clipped
  mid-glyph.

## 6. Spacing, shape and size

**Spacing** (`theme::space`), on a 4px base:

| `XS` | `SM` | `MD` | `LG` | `XL` | `XXL` | `XXXL` |
|---|---|---|---|---|---|---|
| 4 | 8 | 12 | 16 | 24 | 32 | 48 |

**Radius** (`theme::radius`):

| Token | Value | Use |
|---|---|---|
| `SMALL` | 4 | Key caps, segments, the rudder bar |
| `CONTROL` | 6 | Buttons, selects, fields |
| `CONTAINER` | 8 | Panels, the indicator |
| `DIALOG` | 12 | Reserved |
| `FULL` | 999 | Toggles, slider tracks, dots |

**Size** (`theme::size`): borders are 1px. Controls are 32px tall, 28px in the
footer. Settings rows are 40px. The focus ring is 2px wide, 2px away from the
component.

All values are logical pixels. `gfx::Canvas` multiplies by the monitor's DPI
scale and snaps rectangle edges to device pixels, so borders stay one sharp
pixel at 125%, 150% and 200%. The window is per-monitor DPI aware and resizes
itself when moved to a monitor with a different scale.

## 7. Motion

`theme::motion`. Easing is always ease-out.

| Token | Duration | Use |
|---|---|---|
| `HOVER_MS` | 100 | Hover fills and colour changes |
| `STANDARD_MS` | 150 | Toggle knob |
| `PANEL_MS` | 200 | Reserved |

- With Windows' "Animation effects" turned off, every transition is instant.
- Telemetry is never animated: the marker is drawn where the control is.
- The animation timer runs only while something is moving.

## 8. Icons

The guideline names Lucide, or the existing icon library when it offers an
equivalent visual language. DuckYoke uses **Segoe Fluent Icons**, the icon
font that ships with Windows 11 (Segoe MDL2 Assets on Windows 10, same code
points). It matches the Fluent structure of the window and adds no dependency.

Glyphs are named in `theme::icon`. Sizes are 12, 16 and 20.

| Concept | Token | Code point | Used for |
|---|---|---|---|
| Power | `POWER` | `E7E8` | Turn the yoke on / off |
| Flight controls | `CONTROLS` | `E7FC` | "Controles" section header |
| Chevron | `CHEVRON_DOWN` | `E70D` | Select |
| Plane | `PLANE` | `E709` | Reserved |
| Mouse | `MOUSE` | `E962` | Reserved |
| Keyboard | `KEYBOARD` | `E765` | Reserved |
| Sliders | `SLIDERS` | `E9E9` | Reserved |
| Settings | `SETTINGS` | `E713` | Reserved |
| Reset | `RESET` | `E777` | Reserved |
| Target | `TARGET` | `E1D2` | Reserved |

Rules: an icon always has a text label next to it. There are no icon-only
buttons, so no control depends on a tooltip to be understood.

## 9. Brand assets

The mascot is used exactly as provided in `duckyoke-icons/duckyoke/`. It is
never redrawn, recoloured or cropped. The `.ico` files are copied to
[`assets/`](assets) and compiled into the executable by
[`assets/duckyoke.rc`](assets/duckyoke.rc).

| Resource id | File | Used for |
|---|---|---|
| 1 | `icon-original.ico` | Executable, title bar, taskbar, header, notifications |
| 2 | `tray-color.ico` | Tray, idle, "Colorido" style |
| 3 | `tray-dark-theme.ico` | Tray, idle, dark taskbar (white duck) |
| 4 | `tray-light-theme.ico` | Tray, idle, light taskbar (navy duck) |
| 5 | `tray-inactive.ico` | Tray, no simulator (gray duck) |
| 6 | `tray-yoke.ico` | Tray, yoke on (duck holding the yoke) |

Each icon is loaded at the pixel size it is shown at, so Windows picks the
matching frame instead of scaling another one.

## 10. Components

Each component is one function in `widgets.rs`. The window passes it an
`Interaction { hover, pressed, focused, enabled }`.

States shared by all interactive components:

| State | Treatment |
|---|---|
| Default | As listed per component |
| Hover | Fill or border moves towards its hover token over 100ms |
| Pressed | Pressed token, no animation |
| Focus-visible | 2px `ring` outline, 2px outside the component. Shown only when focus was moved with the keyboard |
| Disabled | `disabled` text, no fill accent, not focusable, no hover |

### Buttons — `widgets::button`

| Variant | Use | Default | Hover | Pressed |
|---|---|---|---|---|
| `Primary` | The one main action of a surface | `primary` fill, `primary_foreground` text | `primary_hover` | `primary_pressed` |
| `Secondary` | Ordinary actions | `surface_elevated` fill, border | `surface_hover` | `background` |
| `Ghost` | Low-emphasis actions | No fill, `secondary_foreground` text | `surface_hover` fill, `foreground` text | `border` fill |
| `Destructive` | Actions that discard something | Border, `destructive` text | Red tint, red border | Stronger tint |

- One primary button per surface. In the header, "Turn yoke on" is primary
  and "Turn yoke off" is secondary: turning the yoke on is the main action,
  turning it off is not.
- A button is as wide as its label needs, so that a translation never gets
  cut. The footer buttons are measured and laid out from the right edge.
- A button may carry a 16px icon before its label.
- A destructive action also asks for confirmation in a native dialog.
- Icon-only buttons are not used.

### Toggle — `widgets::toggle`

40 × 20. Off: `surface_elevated` track with a `muted_foreground` border and
knob. On: `primary` track, `primary_foreground` knob. The knob travels in
150ms. In a settings row the whole row is the target, label included.

### Slider — `widgets::slider`

4px track, filled with `primary` up to the value; 18px thumb with an accent
dot that grows on hover. The value is shown to the right in mono type, with
its unit. Arrow keys step, Home and End jump to the limits.

### Segmented control — `widgets::segmented`

For two to four mutually exclusive options, and for the page tabs. The
selected segment has its own fill and border, `BodyStrong` text and a cyan
underline. Segments share the width equally; when a label would not fit its
share, widths follow the labels. One Tab stop; arrow keys move the selection.

### Select — `widgets::select`

For more than four options. Shows the current value and a chevron. The option
list is a native popup menu with a check mark on the current value.

### Shortcut indicator — `widgets::shortcut`, `widgets::keycap`

A shortcut is shown as key caps: one mono-type cap per key. The same
component records a new shortcut: click it, then press the combination. While
recording, the border turns cyan and the text reads "Press the shortcut…".
Esc cancels, Backspace clears. An unset shortcut reads "None".

### Status indicator — `widgets::status`

A caption, then a dot and the state in words. Solid dots mark states where
something is happening; hollow dots mark idle states.

### Section header — `widgets::section_header`

A 16px icon and a `ComponentTitle`. One per panel.

### Settings row — `View::row` in `window.rs`

40px. Label on the left in `Body`, one control on the right, a one-pixel rule
underneath. A row whose control is disabled shows its label in `disabled`.

### Telemetry display — `widgets::telemetry`

Label, direction in words, and the exact value in mono type with its sign and
unit: `Leme   direita   +12.0 %`.

### Not built

These components from the guideline have no use in the application yet, so
they were not built. When one is needed, add it to `widgets.rs` on the same
pattern, and document it here.

| Component | Used instead today |
|---|---|
| Checkbox | Toggle. Every boolean setting applies at once |
| Radio group | Segmented control |
| Numeric input | Slider with a mono value |
| Tooltip | Not needed: no icon-only controls |
| Badge | Status indicator |
| Dropdown menu, dialog | Native Windows menu and message box |
| Toast | Native tray notification |

## 11. Flight-control visualization

`viz::yoke` and `viz::rudder`. The same drawing is used in the window and in
the indicator.

- **Yoke:** a square. Roll moves the marker right, pulling moves it down, the
  same way the mouse moves. The inner outline is the travel limit: the
  marker's centre touches it at full deflection. Ticks mark half deflection.
- **Rudder:** a horizontal bar. The live marker has a tinted bar from neutral
  to its position.
- **Neutral position** is marked in orange (`secondary`): a ring in the square,
  a tick on the bar. This is the only use of orange in the interface.
- **Values** are listed under the visualization, with direction in words.

The marker has three forms:

| Marker | Form | Meaning |
|---|---|---|
| `Live` | Solid, cyan | The mouse is driving the simulator |
| `Held` | Hollow, amber | The yoke is on but its input is not reaching the simulator |
| `Off` | Hollow, gray | The yoke is off |

Positions are drawn exactly as the application holds them. No easing, no
averaging, no interpolation between frames.

## 12. States

### Simulator link

| State | Word | Dot | Meaning |
|---|---|---|---|
| Connected | Connected | Solid, green | SimConnect session open |
| Connecting | Connecting… | Hollow, cyan | An endpoint answered; handshake running |
| Disconnected | Disconnected | Hollow, gray | No simulator found |
| Error | Connection error | Solid, red | An endpoint answered and refused the session |

### Yoke

| State | Word | Dot | Meaning |
|---|---|---|---|
| Enabled | On | Solid, cyan | The mouse is captured |
| Paused | Paused | Hollow, amber | On, but the simulator is not focused |
| Disabled | Off | Hollow, gray | Off |

The words in these tables are the English ones. Each language has its own
(section 15).

The guideline also lists a calibration state. DuckYoke has no calibration
feature, so that state does not exist.

## 13. Window

Fixed client size of 800 × 560 logical pixels, native title bar with native
minimize and close, not resizable.

- **Header (64px):** product icon and name, simulator status, yoke status,
  and the power button. Always visible.
- **Controls panel (left):** flight-control visualization, telemetry, a line
  that says in words what the yoke is doing, and the centre buttons.
- **Settings panel (right):** four pages behind a segmented control: Axes,
  Shortcuts, Behavior, Appearance. Settings apply as they change and are
  written to the settings file a moment later.
- **Footer:** version and copyright on the left. On the right, from low to
  high emphasis: "Star on GitHub" (ghost, star icon, opens the repository in
  the browser), settings file, log, restore defaults (destructive).

Closing the window hides it. DuckYoke keeps running in the tray, and the yoke
keeps working. Exit is in the tray menu.

## 14. System tray

| Condition | Icon |
|---|---|
| Yoke on | Duck holding the yoke |
| Yoke off, no simulator | Gray duck |
| Yoke off, simulator connected | Single-colour duck matching the taskbar, or the colour duck (Appearance > Tray icon) |

- Left click opens the window. Right click opens the menu.
- Menu: Open DuckYoke (default), Turn yoke on / off, Center yoke and rudder,
  a status line, Settings (file, reload, log), Exit.
- The tooltip gives yoke and simulator state in words.
- Notifications use the DuckYoke icon and are reserved for things the user
  must know: a refused shortcut, a settings file that could not be saved, and
  one reminder that closing the window does not exit.

## 15. Languages

The interface is available in English (the default), Português (Brasil),
Español, Français and Deutsch. The language is chosen under Appearance >
Language, stored as `language = "en" | "pt-BR" | "es" | "fr" | "de"`, and
applies at once, with no restart.

- Every text the user reads lives in [`src/i18n.rs`](src/i18n.rs): one
  `Text` value per language. `Text` is a struct, so a language with a missing
  entry does not compile.
- Code reads text through `i18n::t()` when it paints. A language change is a
  repaint, like a theme change.
- A text with a variable part carries a `{name}` placeholder, filled by
  `i18n::fill`. Never build a sentence by joining fragments: word order
  differs between languages.
- Layout must not depend on the length of a text. Buttons and tabs measure
  their labels; rows give the label the space left of the control. Check a
  new text in German and French, the longest ones.
- "Yoke" and "DuckYoke" are product terms and are not translated.
- Key names in shortcuts (`Ctrl+Shift+Y`, `MouseMiddle`) are not translated:
  they are also the settings-file syntax.
- The log, the comments in the settings file and the technical detail of an
  error are in English in every language, so that a log can be shared and
  searched.

**A new language:** add a variant to `Lang` (and to `Lang::ALL`, `code`,
`name`, `text`) and one `Text` value. Nothing else changes.

## 16. Accessibility

- **Contrast:** text meets WCAG AA in both themes, enforced by a unit test.
- **Keyboard:** Tab and Shift+Tab reach every control. Space or Enter
  activates. Arrow keys, Home and End adjust sliders and segmented controls.
- **Focus:** a visible ring appears when focus moves by keyboard.
- **Colour independence:** every state has a word; markers and dots change
  shape with state.
- **Motion:** follows the Windows animation setting.
- **Shortcuts and the simulator:** global shortcuts are registered only while
  the simulator has focus, so they never take keys from other programs. They
  are released while a new shortcut is being recorded.

**Known limit:** the window's controls are drawn by the application and are
not exposed to UI Automation, so screen readers cannot read them. The tray
menu, dialogs and notifications are native and are accessible. Every setting
is also editable in the settings file.

## 17. Adding to the system

**A new colour or size:** add it to `theme.rs`, give it a role, and add it to
the tables here. If it is a text colour, add it to the contrast test.

**A new setting:** add the field to `Config` and to `Config::to_toml` in
`config.rs`, add its label to `Text` in `i18n.rs` in every language, then add
one entry to the matching table in `window.rs`
(`ToggleSpec`, `SliderSpec` or `ShortcutSpec`). The row, its states, keyboard
handling and persistence come from the table.

**A new component:** write one function in `widgets.rs` that takes a
`Canvas`, a `Rect`, its content and an `Interaction`. Use tokens only. Draw
the focus ring with `widgets::focus_ring`. Document it in section 10.
