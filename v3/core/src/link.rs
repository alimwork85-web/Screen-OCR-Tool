// ما تتفق عليه النواة ونافذة Tauri: رسائل Win32 بين العمليتين، وملفات v2 في AppData.

use std::path::PathBuf;
use windows::Win32::UI::WindowsAndMessaging::WM_APP;
use windows::core::{PCWSTR, w};

/// وسيط سطر الأوامر الذي يشغّل النافذة بدل النواة (الملف التنفيذي نفسه).
pub const WINDOW_ARG: &str = "--window";

pub const CORE_CLASS: PCWSTR = w!("OcrToolV3Core");
/// نافذة مخفية في عملية الواجهة تستقبل رسائل النواة.
pub const PIPE_CLASS: PCWSTR = w!("OcrToolV3UiPipe");

/// من الواجهة إلى النواة: wparam أمر من UI_*، و lparam قيمته.
pub const WM_FROM_UI: u32 = WM_APP + 3;
pub const UI_HELLO: usize = 1; // lparam: نافذة الاستقبال
pub const UI_CAPTURE: usize = 2;
pub const UI_SETTINGS: usize = 3; // تغيّرت لغة الواجهة في settings.json
pub const UI_MAIN: usize = 4; // lparam: النافذة الظاهرة، لتعرف النواة هل هي ظاهرة
pub const UI_AI_READ: usize = 5; // أعد قراءة آخر قص بنموذج الرؤية المحلي
pub const UI_READY: usize = 6; // الصفحة سجّلت listen، فأعد آخر نتيجة إن وُجدت
pub const UI_CLIPBOARD: usize = 7; // اقرأ صورة الحافظة
pub const UI_HOTKEY_PAUSE: usize = 8; // علّق الاختصارين أثناء انتظار التركيبة الجديدة
pub const UI_HOTKEY_CANCEL: usize = 9; // أعد تسجيل الاختصارين بعد الإلغاء
pub const UI_HOTKEY_SET: usize = 10; // lparam: (mods << 16) | vk

/// من النواة إلى نافذة الاستقبال. الأحداث نفسها تصل بـ WM_COPYDATA نصًا بصيغة JSON.
pub const WM_TO_UI: u32 = WM_APP + 1;
pub const TO_UI_SHOW: usize = 1;
pub const TO_UI_HIDE: usize = 2; // قبل الالتقاط، حتى لا تظهر النافذة في الصورة
pub const TO_UI_QUIT: usize = 3;
pub const COPYDATA_EVENT: usize = 0x4F43; // dwData يميّز رسائلنا

fn data_dir() -> Option<PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| PathBuf::from(appdata).join("OCR_Tool"))
}

/// الملف التالف يُعزل باسم .broken (ويستبدل قديمًا) بدل الكتابة فوقه، كما في v2.
fn quarantine(name: &str) {
    let Some(dir) = data_dir() else {
        return;
    };
    let _ = std::fs::rename(dir.join(name), dir.join(format!("{name}.broken")));
}

fn read_json(name: &str) -> std::io::Result<Option<serde_json::Value>> {
    let Some(dir) = data_dir() else {
        return Ok(None);
    };
    let path = dir.join(name);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error), // ملف مقفول لا يُعاد تسميته ولا يُمسح
    };
    match serde_json::from_str(text.trim_start_matches('\u{FEFF}')) {
        Ok(value) => Ok(Some(value)),
        Err(_) => {
            // التالف يُعزل فلا يُكتب فوقه ولا يمنع التطبيق من المتابعة بالقيم الافتراضية
            let _ = std::fs::rename(&path, dir.join(format!("{name}.broken")));
            Ok(None)
        }
    }
}

/// كتابة v2: ملف مؤقت ثم استبدال، فلا يبقى ملف نصف مكتوب إن انقطع الحفظ.
fn write_json(name: &str, value: &serde_json::Value) -> std::io::Result<()> {
    let dir = data_dir().ok_or_else(|| std::io::Error::other("APPDATA"))?;
    std::fs::create_dir_all(&dir)?;
    let temp = dir.join(format!("{name}.tmp"));
    std::fs::write(&temp, serde_json::to_string(value)?)?;
    std::fs::rename(temp, dir.join(name))
}

/// لغة الواجهة من settings.json المشترك مع v2 (العربية افتراضيًا).
pub fn ui_is_english() -> bool {
    read_json("settings.json")
        .ok()
        .flatten()
        .is_some_and(|settings| settings["ui"] == "en")
}

/// نص مفتاح من settings.json؛ الاختصار يخزّنه v2 نصًا لا JSON.
pub fn read_setting_str(key: &str) -> Option<String> {
    read_json("settings.json")
        .ok()
        .flatten()?
        .get(key)?
        .as_str()
        .map(str::to_string)
}

/// قيمة منطقية من settings.json؛ الغياب أو القيمة غير المنطقية تعني false.
pub fn read_setting_bool(key: &str) -> bool {
    read_json("settings.json")
        .ok()
        .flatten()
        .and_then(|settings| settings.get(key)?.as_bool())
        .unwrap_or(false)
}

/// يغيّر مفتاحًا واحدًا ويُبقي الباقي. الملف التالف يُعزل .broken ونبدأ من {}، كما في v2.
pub fn write_setting(key: &str, value: impl Into<serde_json::Value>) -> std::io::Result<()> {
    let settings = read_json("settings.json")?.unwrap_or_else(|| serde_json::json!({}));
    let mut settings = match settings {
        serde_json::Value::Object(_) => settings,
        // شكل غير كائن = تالف: يُبقى في .broken ولا يضيع، ونبدأ بإعدادات فارغة
        _ => {
            quarantine("settings.json");
            serde_json::json!({})
        }
    };
    let map = settings
        .as_object_mut()
        .expect("settings صار كائنًا في match أعلاه");
    map.insert(key.into(), value.into());
    write_json("settings.json", &settings)
}

/// منطقة آخر تحديد كما يخزّنها v2: [left, top, right, bottom] بإحداثيات الشاشة الافتراضية.
pub fn last_region() -> Option<[i32; 4]> {
    let settings = read_json("settings.json").ok().flatten()?;
    let items = settings.get("last_region")?.as_array()?;
    if items.len() != 4 {
        return None;
    }
    let mut region = [0; 4];
    for (slot, item) in region.iter_mut().zip(items) {
        *slot = i32::try_from(item.as_i64()?).ok()?;
    }
    Some(region)
}

/// السجل كما يكتبه v2: [[الوقت ISO, النص], ...] والأحدث أولًا.
pub fn read_history() -> std::io::Result<Vec<(String, String)>> {
    Ok(history_items()?.iter().filter_map(history_pair).collect())
}

/// عناصر الملف كما هي، فيُعاد حفظ ما لا يعرضه v3 دون أن يضيع.
fn history_items() -> std::io::Result<Vec<serde_json::Value>> {
    match read_json("history.json")? {
        None => Ok(Vec::new()),
        Some(serde_json::Value::Array(items)) => Ok(items),
        Some(_) => {
            // شكل غير قائمة = تالف: يُعزل .broken ونعود بقائمة فارغة كما في v2
            quarantine("history.json");
            Ok(Vec::new())
        }
    }
}

/// العنصر الذي يعرضه v2: [وقت, نص غير فارغ]؛ غيره يُتجاهل في العرض فقط.
fn history_pair(item: &serde_json::Value) -> Option<(String, String)> {
    let pair = item.as_array()?;
    if pair.len() != 2 {
        return None;
    }
    let stamp = pair[0].as_str()?;
    let text = pair[1].as_str()?;
    (!text.is_empty()).then(|| (stamp.to_string(), text.to_string()))
}

/// يضيف نتيجة جديدة في أول السجل، كما في v2، ويُبقي العناصر القديمة وصيغ أوقاتها.
pub fn add_history(stamp: &str, text: &str) -> std::io::Result<bool> {
    // الفراغ أو تكرار أحدث نتيجة لا يُسجَّل
    if text.trim().is_empty() {
        return Ok(false);
    }
    // نقرأ الملف من جديد: نافذة أخرى قد تكون غيّرته منذ آخر قراءة
    let mut items = history_items()?;
    if items
        .iter()
        .find_map(history_pair)
        .is_some_and(|(_, newest)| newest == text)
    {
        return Ok(false);
    }
    items.insert(0, serde_json::json!([stamp, text]));
    write_json("history.json", &serde_json::Value::Array(items))?;
    Ok(true)
}

/// يمسح السجل كله ويعيد عدده، ويُبقي history.json قائمة فارغة كما في v2.
pub fn clear_history() -> std::io::Result<usize> {
    // نقرأ العدد من الملف الآن: ربما تغيّر بعد آخر عرض في الواجهة
    let removed = read_history()?.len();
    write_json("history.json", &serde_json::json!([]))?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;

    // اختبار واحد لأن APPDATA متغير عام للعملية، ولا يقرؤه اختبار غيره
    #[test]
    fn settings_and_history_follow_v2_files() {
        let root = std::env::temp_dir().join(format!("ocr_link_test_{}", std::process::id()));
        let dir = root.join("OCR_Tool");
        std::fs::create_dir_all(&dir).unwrap();
        unsafe { std::env::set_var("APPDATA", &root) };

        assert!(!ui_is_english());
        // BOM ومفاتيح v2 الأخرى تبقى بعد تغيير اللغة
        std::fs::write(
            dir.join("settings.json"),
            "\u{FEFF}{\"lang\":\"ara\",\"ui\":\"ar\"}",
        )
        .unwrap();
        write_setting("ui", "en").unwrap();
        assert!(ui_is_english());
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved["lang"], "ara");

        // الاختصار نص v2: القراءة تعيده، وcurrent ترجع للافتراضي إن تلف
        assert_eq!(read_setting_str("hotkey"), None);
        assert_eq!(crate::hotkey::current(), crate::hotkey::DEFAULT);
        write_setting("hotkey", "control+shift+f5").unwrap();
        assert_eq!(
            read_setting_str("hotkey").as_deref(),
            Some("control+shift+f5")
        );
        assert_eq!(crate::hotkey::current(), "control+shift+f5");
        write_setting("hotkey", "ctrl+shift+ن").unwrap();
        assert_eq!(crate::hotkey::current(), crate::hotkey::DEFAULT);
        write_setting("hotkey", "ctrl+shift+z").unwrap();
        assert_eq!(crate::hotkey::current(), "ctrl+shift+z");

        // منطقة آخر تحديد: قائمة من أربعة أعداد، وتبقى بقية المفاتيح
        assert_eq!(last_region(), None);
        write_setting("last_region", serde_json::json!([-1920, 40, 200, 500])).unwrap();
        assert_eq!(last_region(), Some([-1920, 40, 200, 500]));
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved["lang"], "ara");
        assert_eq!(saved["ui"], "en");

        // null يعني لا منطقة محفوظة، والقيم التالفة أو غير الأربعة تُرفض
        write_setting("last_region", serde_json::Value::Null).unwrap();
        assert_eq!(last_region(), None);
        write_setting("last_region", serde_json::json!([1, 2, 3])).unwrap();
        assert_eq!(last_region(), None);
        write_setting("last_region", serde_json::json!([1, 2, 3, "4"])).unwrap();
        assert_eq!(last_region(), None);
        write_setting("last_region", serde_json::json!([1.5, 2, 3, 4])).unwrap();
        assert_eq!(last_region(), None);

        // التالف يُعزل .broken ويكمل الحفظ بقيمة جديدة وحدها (كما في v2)
        std::fs::write(dir.join("settings.json"), "{broken").unwrap();
        write_setting("ui", "ar").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json.broken")).unwrap(),
            "{broken"
        );
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved, serde_json::json!({ "ui": "ar" }));
        assert!(!dir.join("settings.json.tmp").exists());

        // شكل غير كائن يُعامل تالفًا أيضًا: .broken ثم البدء من {}
        std::fs::write(dir.join("settings.json"), "[1,2]").unwrap();
        write_setting("lang", "eng").unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json.broken")).unwrap(),
            "[1,2]"
        );
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("settings.json")).unwrap())
                .unwrap();
        assert_eq!(saved, serde_json::json!({ "lang": "eng" }));

        // السجل: العناصر التالفة أو الفارغة تُسقط، وتبقى الصحيحة
        assert!(read_history().unwrap().is_empty());
        std::fs::write(
            dir.join("history.json"),
            r#"[["2026-12-10T19:37:00","نص"],["bad"],["2026-12-09T10:00:00",""],["2026-12-08T09:00:00","x","y"]]"#,
        )
        .unwrap();
        assert_eq!(
            read_history().unwrap(),
            vec![("2026-12-10T19:37:00".into(), "نص".into())]
        );

        // BOM يُقرأ، والتالف أو غير القائمة يُعزل .broken ويُكمل بقائمة فارغة
        std::fs::write(
            dir.join("history.json"),
            "\u{FEFF}[[\"2026-12-08T09:00:00\",\"بوم\"]]",
        )
        .unwrap();
        assert_eq!(
            read_history().unwrap(),
            vec![("2026-12-08T09:00:00".into(), "بوم".into())]
        );
        std::fs::write(dir.join("history.json"), "{broken").unwrap();
        assert!(read_history().unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join("history.json.broken")).unwrap(),
            "{broken"
        );
        std::fs::write(dir.join("history.json"), r#"{"stamp":"x"}"#).unwrap();
        assert!(read_history().unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join("history.json.broken")).unwrap(),
            r#"{"stamp":"x"}"#
        );

        // add_history: الأحدث أولًا، وتكرار الأحدث لا يُضاف، وتكرار نص قديم يُضاف
        std::fs::write(
            dir.join("history.json"),
            r#"[["2026-12-10T19:37:00","نص"],["2026-12-09T10:00:00","قديم"]]"#,
        )
        .unwrap();
        assert!(add_history("2026-12-11T10:00:00", "أحدث").unwrap());
        assert_eq!(
            read_history().unwrap(),
            vec![
                ("2026-12-11T10:00:00".into(), "أحدث".into()),
                ("2026-12-10T19:37:00".into(), "نص".into()),
                ("2026-12-09T10:00:00".into(), "قديم".into()),
            ]
        );
        assert!(!add_history("2026-12-12T10:00:00", "أحدث").unwrap());
        assert_eq!(read_history().unwrap().len(), 3);
        assert!(add_history("2026-12-12T10:00:00", "قديم").unwrap());
        let items = read_history().unwrap();
        assert_eq!(items.len(), 4);
        assert_eq!(items[0], ("2026-12-12T10:00:00".into(), "قديم".into()));
        assert_eq!(items[1], ("2026-12-11T10:00:00".into(), "أحدث".into()));
        assert_eq!(items[2], ("2026-12-10T19:37:00".into(), "نص".into()));
        assert_eq!(items[3], ("2026-12-09T10:00:00".into(), "قديم".into()));
        assert!(!add_history("2026-12-12T11:00:00", "   ").unwrap());
        assert_eq!(read_history().unwrap().len(), 4);

        // العربية تُكتب كما هي (ensure_ascii=False) وبلا ملف مؤقت
        let raw = std::fs::read_to_string(dir.join("history.json")).unwrap();
        assert!(raw.contains("أحدث"));
        assert!(!raw.contains("\\u"));
        assert!(!dir.join("history.json.tmp").exists());

        // مسح السجل: العدد من الملف، والملف []، ثم تقبل الإضافة من جديد
        assert_eq!(clear_history().unwrap(), 4);
        assert!(read_history().unwrap().is_empty());
        assert_eq!(
            std::fs::read_to_string(dir.join("history.json")).unwrap(),
            "[]"
        );
        assert_eq!(clear_history().unwrap(), 0);
        assert!(add_history("2026-12-13T10:00:00", "بعد المسح").unwrap());
        assert_eq!(
            read_history().unwrap(),
            vec![("2026-12-13T10:00:00".into(), "بعد المسح".into())]
        );
        assert!(!dir.join("history.json.tmp").exists());

        // العناصر التي لا يعرضها v3 تبقى في الملف كما هي بعد الإضافة،
        // والتكرار يُقارن بأحدث عنصر معروض لا بأول عنصر في الملف
        std::fs::write(
            dir.join("history.json"),
            r#"[["x",""],["2026-12-10T19:37:00","نص"],{"future":1},["a","b","c"]]"#,
        )
        .unwrap();
        assert!(!add_history("2026-12-14T10:00:00", "نص").unwrap());
        assert!(add_history("2026-12-14T10:00:00", "جديد").unwrap());
        let raw: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("history.json")).unwrap())
                .unwrap();
        assert_eq!(
            raw,
            serde_json::json!([
                ["2026-12-14T10:00:00", "جديد"],
                ["x", ""],
                ["2026-12-10T19:37:00", "نص"],
                {"future": 1},
                ["a", "b", "c"]
            ])
        );
        assert_eq!(read_history().unwrap().len(), 2);

        std::fs::remove_dir_all(root).unwrap();
    }
}
