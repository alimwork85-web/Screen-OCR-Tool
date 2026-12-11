// صيغة اختصار الالتقاط كما يخزّنها v2: "ctrl+shift+x". التحليل والكتابة هنا بلا Win32،
// فيبقى الاختصار قابلًا للاختبار، والتسجيل الفعلي في main.rs.

use crate::link;

/// بتات Win32 نفسها (MOD_ALT..MOD_WIN) لأن lparam يتبادلها مع الواجهة كما هي.
pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;

pub const DEFAULT: &str = "ctrl+shift+x";
pub const LAST_REGION: &str = "ctrl+shift+z";

const ALL_MODS: u32 = MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_WIN;
const VK_F1: u32 = 0x70;

/// يحلّل نص الإعداد إلى بتات تعديل ورمز مفتاح؛ None لأي جزء غير معروف.
pub fn parse(text: &str) -> Option<(u32, u32)> {
    let mut mods = 0u32;
    let mut key = None;
    for part in text.trim().split('+') {
        let part = part.trim().to_ascii_lowercase();
        let bit = match part.as_str() {
            "ctrl" | "control" => MOD_CONTROL,
            "alt" => MOD_ALT,
            "shift" => MOD_SHIFT,
            "windows" | "win" => MOD_WIN,
            _ => 0,
        };
        if bit != 0 {
            // التكرار لا يضيف معنى، ورفضه يجعل إعادة الصياغة لا تُضيّع أجزاءً.
            if mods & bit != 0 {
                return None;
            }
            mods |= bit;
        } else {
            // مفتاح واحد فقط؛ أي مفتاح ثانٍ تركيبة غير مفهومة.
            if key.is_some() {
                return None;
            }
            key = Some(key_vk(&part)?);
        }
    }
    // بلا مفتاح تعديل يُكتب الاختصار حرفًا عاديًا في أثناء الكتابة، فلا يُقبل.
    if mods == 0 {
        return None;
    }
    Some((mods, key?))
}

/// يبني الصيغة القانونية بترتيب ctrl+alt+shift+windows ثم المفتاح؛ None لما لا يُسجَّل.
pub fn format(mods: u32, vk: u32) -> Option<String> {
    if mods == 0 || mods & !ALL_MODS != 0 {
        return None;
    }
    let mut parts = Vec::with_capacity(5);
    for (bit, name) in [
        (MOD_CONTROL, "ctrl"),
        (MOD_ALT, "alt"),
        (MOD_SHIFT, "shift"),
        (MOD_WIN, "windows"),
    ] {
        if mods & bit != 0 {
            parts.push(name.to_string());
        }
    }
    parts.push(key_name(vk)?);
    Some(parts.join("+"))
}

/// شكل العرض: "ctrl+shift+f5" ← "Ctrl+Shift+F5" (كما في pretty_hotkey في v2).
pub fn pretty(text: &str) -> String {
    text.split('+')
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut word = first.to_uppercase().collect::<String>();
                    word.push_str(&chars.as_str().to_ascii_lowercase());
                    word
                }
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// اختصار الإعدادات إن صحّ، وإلا الافتراضي، فلا يبقى التطبيق بلا اختصار.
pub fn current() -> String {
    let saved = link::read_setting_str("hotkey").unwrap_or_default();
    let text = saved.trim().to_ascii_lowercase();
    if parse(&text).is_some() {
        text
    } else {
        DEFAULT.to_string()
    }
}

/// رمز المفتاح من الجزء النصي: حرف أو رقم واحد أو f1-f24.
fn key_vk(part: &str) -> Option<u32> {
    let bytes = part.as_bytes();
    if bytes.len() == 1 {
        let byte = bytes[0];
        if byte.is_ascii_lowercase() {
            return Some(u32::from(byte - b'a' + b'A'));
        }
        if byte.is_ascii_digit() {
            return Some(u32::from(byte));
        }
        return None;
    }
    let number = part.strip_prefix('f')?.parse::<u32>().ok()?;
    (1..=24).contains(&number).then_some(VK_F1 + number - 1)
}

/// اسم المفتاح من رمزه؛ None لما لا يدعمه v2 (حروف وأرقام وF1-F24 فقط).
fn key_name(vk: u32) -> Option<String> {
    match vk {
        0x41..=0x5A => Some(char::from(b'a' + (vk as u8 - b'A')).to_string()),
        0x30..=0x39 => Some(char::from(vk as u8).to_string()),
        0x70..=0x87 => Some(format!("f{}", vk - VK_F1 + 1)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_and_format_round_trip() {
        for text in [
            "ctrl+shift+x",
            "alt+a",
            "shift+0",
            "ctrl+alt+shift+windows+f24",
        ] {
            let (mods, vk) = parse(text).unwrap();
            assert_eq!(format(mods, vk).as_deref(), Some(text));
        }
        // الترتيب القانوني لا يتبع ترتيب الكتابة
        assert_eq!(
            parse("shift+ctrl+alt+windows+a"),
            Some((MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_WIN, u32::from(b'A')))
        );
        assert_eq!(
            format(MOD_ALT | MOD_CONTROL | MOD_SHIFT | MOD_WIN, u32::from(b'A')).as_deref(),
            Some("ctrl+alt+shift+windows+a")
        );
    }

    #[test]
    fn all_supported_keys_round_trip() {
        for vk in (0x41_u32..=0x5A).chain(0x30..=0x39).chain(VK_F1..=0x87) {
            let text = format(MOD_CONTROL, vk).unwrap();
            assert_eq!(parse(&text), Some((MOD_CONTROL, vk)));
        }
    }

    #[test]
    fn arabic_letter_is_rejected() {
        // v2 كان قد يحفظ حرفًا عربيًا من تخطيط عربي؛ لا يصلح رمزًا لـ RegisterHotKey.
        assert_eq!(parse("ctrl+shift+ن"), None);
        assert_eq!(format(MOD_CONTROL, 'ن' as u32), None);
    }

    #[test]
    fn combo_without_modifier_is_rejected() {
        assert_eq!(parse("x"), None);
        assert_eq!(parse("f5"), None);
        assert_eq!(parse(""), None);
        assert_eq!(format(0, u32::from(b'X')), None);
    }

    #[test]
    fn aliases_are_accepted() {
        assert_eq!(parse("win+shift+x"), parse("windows+shift+x"));
        assert_eq!(parse("control+a"), parse("ctrl+a"));
        assert_eq!(parse("CTRL+SHIFT+X"), parse("ctrl+shift+x"));
        assert_eq!(
            format(MOD_WIN, u32::from(b'X')).as_deref(),
            Some("windows+x")
        );
    }

    #[test]
    fn function_keys_use_their_vk_codes() {
        assert_eq!(parse("ctrl+f1"), Some((MOD_CONTROL, 0x70)));
        assert_eq!(parse("ctrl+f24"), Some((MOD_CONTROL, 0x87)));
        assert_eq!(parse("ctrl+f0"), None);
        assert_eq!(parse("ctrl+f25"), None);
    }

    #[test]
    fn duplicate_parts_are_rejected() {
        assert_eq!(parse("ctrl+ctrl+a"), None);
        assert_eq!(parse("ctrl+a+b"), None);
    }

    #[test]
    fn pretty_capitalises_parts() {
        assert_eq!(pretty("ctrl+shift+f5"), "Ctrl+Shift+F5");
        assert_eq!(pretty("win+alt+a"), "Win+Alt+A");
    }
}
