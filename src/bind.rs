//! Parses and formats shortcut strings such as `Ctrl+Shift+Y` or `Mouse4`.

pub const MOD_ALT: u32 = 0x1;
pub const MOD_CONTROL: u32 = 0x2;
pub const MOD_SHIFT: u32 = 0x4;
pub const MOD_WIN: u32 = 0x8;

/// Mouse buttons that may carry a shortcut. Left and right stay with the
/// simulator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Middle = 1,
    X1 = 2,
    X2 = 3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Binding {
    None,
    Key { mods: u32, vk: u32 },
    Mouse(MouseButton),
}

impl Binding {
    /// Code shared with the mouse hook; `0` means no mouse button.
    pub fn mouse_code(self) -> u32 {
        match self {
            Binding::Mouse(b) => b as u32,
            _ => 0,
        }
    }
}

pub fn parse(text: &str) -> Result<Binding, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Binding::None);
    }
    let parts: Vec<String> = text.split('+').map(|p| p.trim().to_ascii_lowercase()).collect();
    let (key, modifiers) = parts.split_last().expect("split always yields one part");
    if key.is_empty() {
        return Err(format!("shortcut \"{text}\" ends without a key"));
    }

    let mut mods = 0;
    for m in modifiers {
        mods |= match m.as_str() {
            "ctrl" | "control" => MOD_CONTROL,
            "shift" => MOD_SHIFT,
            "alt" => MOD_ALT,
            "win" => MOD_WIN,
            other => return Err(format!("unknown modifier \"{other}\" in \"{text}\"")),
        };
    }

    if let Some(button) = mouse_button(key) {
        if mods != 0 {
            return Err(format!("a mouse button cannot take a modifier: \"{text}\""));
        }
        return Ok(Binding::Mouse(button));
    }
    match virtual_key(key) {
        Some(vk) => Ok(Binding::Key { mods, vk }),
        None => Err(format!("unknown key \"{key}\" in \"{text}\"")),
    }
}

/// Text that [`parse`] turns back into `binding`, or `None` for a key that
/// has no name here.
pub fn format(binding: Binding) -> Option<String> {
    match binding {
        Binding::None => Some(String::new()),
        Binding::Mouse(MouseButton::Middle) => Some("MouseMiddle".into()),
        Binding::Mouse(MouseButton::X1) => Some("Mouse4".into()),
        Binding::Mouse(MouseButton::X2) => Some("Mouse5".into()),
        Binding::Key { mods, vk } => {
            let mut text = String::new();
            for (flag, name) in
                [(MOD_CONTROL, "Ctrl+"), (MOD_ALT, "Alt+"), (MOD_SHIFT, "Shift+"), (MOD_WIN, "Win+")]
            {
                if mods & flag != 0 {
                    text.push_str(name);
                }
            }
            text.push_str(&key_name(vk)?);
            Some(text)
        }
    }
}

fn key_name(vk: u32) -> Option<String> {
    Some(match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from(vk as u8).to_string(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("Numpad{}", vk - 0x60),
        _ => NAMED_KEYS.iter().find(|(_, code)| *code == vk)?.0.to_string(),
    })
}

/// Canonical names first: [`format`] uses the first name of each key.
const NAMED_KEYS: [(&str, u32); 24] = [
    ("Space", 0x20),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Esc", 0x1B),
    ("Backspace", 0x08),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Home", 0x24),
    ("End", 0x23),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Pause", 0x13),
    ("CapsLock", 0x14),
    ("ScrollLock", 0x91),
    ("Return", 0x0D),
    ("Escape", 0x1B),
    ("Ins", 0x2D),
    ("Del", 0x2E),
    ("PgUp", 0x21),
    ("PgDn", 0x22),
];

fn mouse_button(name: &str) -> Option<MouseButton> {
    match name {
        "mousemiddle" | "mouse3" | "mbutton" => Some(MouseButton::Middle),
        "mouse4" | "xbutton1" => Some(MouseButton::X1),
        "mouse5" | "xbutton2" => Some(MouseButton::X2),
        _ => None,
    }
}

fn virtual_key(name: &str) -> Option<u32> {
    let bytes = name.as_bytes();
    if bytes.len() == 1 && bytes[0].is_ascii_alphanumeric() {
        return Some(bytes[0].to_ascii_uppercase() as u32);
    }
    if let Some(n) = name.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        return (1..=24).contains(&n).then(|| 0x70 + n - 1);
    }
    if let Some(n) = name.strip_prefix("numpad").and_then(|n| n.parse::<u32>().ok()) {
        return (n <= 9).then(|| 0x60 + n);
    }
    NAMED_KEYS.iter().find(|(known, _)| known.eq_ignore_ascii_case(name)).map(|(_, vk)| *vk)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_string_disables_the_shortcut() {
        assert_eq!(parse(""), Ok(Binding::None));
        assert_eq!(parse("   "), Ok(Binding::None));
    }

    #[test]
    fn parses_keys_with_modifiers() {
        assert_eq!(
            parse("Ctrl+Shift+Y"),
            Ok(Binding::Key { mods: MOD_CONTROL | MOD_SHIFT, vk: 0x59 })
        );
        assert_eq!(parse(" alt + f1 "), Ok(Binding::Key { mods: MOD_ALT, vk: 0x70 }));
        assert_eq!(parse("F24"), Ok(Binding::Key { mods: 0, vk: 0x87 }));
        assert_eq!(parse("Win+Numpad5"), Ok(Binding::Key { mods: MOD_WIN, vk: 0x65 }));
        assert_eq!(parse("7"), Ok(Binding::Key { mods: 0, vk: 0x37 }));
    }

    #[test]
    fn parses_mouse_buttons() {
        assert_eq!(parse("MouseMiddle"), Ok(Binding::Mouse(MouseButton::Middle)));
        assert_eq!(parse("mouse4"), Ok(Binding::Mouse(MouseButton::X1)));
        assert_eq!(parse("Mouse5"), Ok(Binding::Mouse(MouseButton::X2)));
        assert_eq!(parse("Mouse5").unwrap().mouse_code(), 3);
        assert_eq!(parse("F8").unwrap().mouse_code(), 0);
    }

    #[test]
    fn format_round_trips() {
        for text in ["", "Ctrl+Shift+Y", "Alt+F1", "F24", "Win+Numpad5", "7", "Ctrl+Alt+Shift+PageDown"] {
            let binding = parse(text).unwrap();
            assert_eq!(format(binding).as_deref(), Some(text));
        }
        for text in ["MouseMiddle", "Mouse4", "Mouse5"] {
            assert_eq!(format(parse(text).unwrap()).as_deref(), Some(text));
        }
        // Aliases come back as the canonical name.
        assert_eq!(format(parse("control+escape").unwrap()).as_deref(), Some("Ctrl+Esc"));
        // Keys without a name cannot be bound.
        assert_eq!(format(Binding::Key { mods: 0, vk: 0xBA }), None);
    }

    #[test]
    fn rejects_what_it_cannot_bind() {
        assert!(parse("Ctrl+Mouse4").is_err());
        assert!(parse("Ctrl+").is_err());
        assert!(parse("Hyper+Y").is_err());
        assert!(parse("F25").is_err());
        assert!(parse("MouseLeft").is_err());
        assert!(parse("Banana").is_err());
    }
}
