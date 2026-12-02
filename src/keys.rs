//! Nombres cortos para las teclas de Windows (códigos de tecla "VK").
//! Las letras y números usan su código, así que Ctrl+V da "V" igual que "v".

#[cfg_attr(not(windows), allow(dead_code))]
pub fn vk_name(vk: u32) -> String {
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).unwrap_or('?').to_string(),
        0x60..=0x69 => format!("NUM {}", vk - 0x60),
        0x70..=0x87 => format!("F{}", vk - 0x6F),
        0x08 => "BACKSPACE".into(),
        0x09 => "TAB".into(),
        0x0D => "ENTER".into(),
        0x10 | 0xA0 | 0xA1 => "SHIFT".into(),
        0x11 | 0xA2 | 0xA3 => "CTRL".into(),
        0x12 | 0xA4 | 0xA5 => "ALT".into(),
        0x14 => "CAPS".into(),
        0x1B => "ESC".into(),
        0x20 => "SPACE".into(),
        0x21 => "PGUP".into(),
        0x22 => "PGDN".into(),
        0x23 => "END".into(),
        0x24 => "HOME".into(),
        0x25 => "←".into(),
        0x26 => "↑".into(),
        0x27 => "→".into(),
        0x28 => "↓".into(),
        0x2D => "INS".into(),
        0x2E => "DEL".into(),
        0x5B | 0x5C => "WIN".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        _ => format!("KEY {vk:02X}"),
    }
}

#[cfg(test)]
mod tests {
    use super::vk_name;

    #[test]
    fn letters_and_digits() {
        assert_eq!(vk_name(0x56), "V");
        assert_eq!(vk_name(0x31), "1");
    }

    #[test]
    fn modifiers_share_one_name() {
        assert_eq!(vk_name(0xA0), "SHIFT");
        assert_eq!(vk_name(0x10), "SHIFT");
        assert_eq!(vk_name(0xA3), "CTRL");
    }

    #[test]
    fn numpad_and_function_keys() {
        assert_eq!(vk_name(0x61), "NUM 1");
        assert_eq!(vk_name(0x70), "F1");
    }

    #[test]
    fn unknown_key_falls_back_to_code() {
        assert_eq!(vk_name(0xFF), "KEY FF");
    }
}
