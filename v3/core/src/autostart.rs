// «التشغيل مع Windows» كما في v2: قيمة في Run تحت HKCU، والإعداد نفسه في settings.json.

use windows::{
    Win32::{
        Foundation::{ERROR_FILE_NOT_FOUND, WIN32_ERROR},
        System::Registry::{
            HKEY, HKEY_CURRENT_USER, KEY_QUERY_VALUE, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE,
            REG_SZ, REG_VALUE_TYPE, RegCloseKey, RegCreateKeyExW, RegDeleteValueW, RegOpenKeyExW,
            RegQueryValueExW, RegSetValueExW,
        },
    },
    core::{PCWSTR, w},
};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: &str = "OCR_Tool";

/// اسم القيمة بصيغة Win32 (UTF-16 منتهٍ بصفر) من المصدر النصي الوحيد.
fn value_name() -> Vec<u16> {
    RUN_VALUE.encode_utf16().chain([0]).collect()
}

/// يغلق المفتاح عند الخروج من النطاق حتى لا يتسرّب عند أي عودة مبكرة.
struct KeyGuard(HKEY);

impl Drop for KeyGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}

fn error_text(status: WIN32_ERROR) -> String {
    format!("registry {}", status.0)
}

/// مسار EXE الحالي بين علامتي تنصيص كما يتوقعه مفتاح Run.
fn command() -> Option<String> {
    std::env::current_exe()
        .ok()
        .map(|exe| format!("\"{}\"", exe.display()))
}

fn read_value(subkey: PCWSTR) -> Option<String> {
    let mut key = HKEY::default();
    let status =
        unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey, None, KEY_QUERY_VALUE, &mut key) };
    if status.is_err() {
        return None;
    }
    let _key = KeyGuard(key);
    let name = value_name();
    let mut kind = REG_VALUE_TYPE::default();
    let mut size = 0u32;
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            None,
            Some(&mut size),
        )
    };
    if status.is_err() || kind != REG_SZ {
        return None;
    }
    let mut bytes = vec![0u8; size as usize];
    let status = unsafe {
        RegQueryValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            Some(&mut kind),
            Some(bytes.as_mut_ptr()),
            Some(&mut size),
        )
    };
    if status.is_err() || kind != REG_SZ {
        return None;
    }
    let used = (size as usize).min(bytes.len());
    let units: Vec<u16> = bytes[..used]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|unit| *unit != 0)
        .collect();
    Some(String::from_utf16_lossy(&units))
}

fn write_value(subkey: PCWSTR, data: &str) -> Result<(), String> {
    let mut key = HKEY::default();
    let status = unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            subkey,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        )
    };
    if status.is_err() {
        return Err(error_text(status));
    }
    let _key = KeyGuard(key);
    let name = value_name();
    let bytes: Vec<u8> = data
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    let status = unsafe {
        RegSetValueExW(
            key,
            PCWSTR(name.as_ptr()),
            None,
            REG_SZ,
            Some(bytes.as_slice()),
        )
    };
    if status.is_err() {
        return Err(error_text(status));
    }
    Ok(())
}

fn delete_value(subkey: PCWSTR) -> Result<(), String> {
    let mut key = HKEY::default();
    let status = unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, subkey, None, KEY_SET_VALUE, &mut key) };
    // مفتاح Run نفسه قد لا يوجد بعد، وغيابه يعني ألا قيمة لحذفها.
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if status.is_err() {
        return Err(error_text(status));
    }
    let _key = KeyGuard(key);
    let name = value_name();
    let status = unsafe { RegDeleteValueW(key, PCWSTR(name.as_ptr())) };
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(());
    }
    if status.is_err() {
        return Err(error_text(status));
    }
    Ok(())
}

/// يكتب القيمة أو يحذفها، ثم يحفظ الإعداد المشترك مع v2.
pub fn set(on: bool) -> Result<(), String> {
    if on {
        let command = command().ok_or_else(|| "current_exe".to_string())?;
        write_value(RUN_KEY, &command)?;
    } else {
        delete_value(RUN_KEY)?;
    }
    crate::link::write_setting("autostart", on).map_err(|error| error.to_string())
}

pub fn enabled() -> bool {
    crate::link::read_setting_bool("autostart")
}

/// المستخدم قد ينقل مجلد البرنامج، فيُصحح المسار المسجَّل عند كل بدء.
pub fn sync() {
    if !enabled() {
        return;
    }
    let Some(command) = command() else { return };
    if read_value(RUN_KEY).as_deref() == Some(command.as_str()) {
        return;
    }
    if let Err(error) = set(true) {
        log!("autostart: {error}");
        // فشل التسجيل يطفئ الإعداد، فلا تبقى الواجهة تعده بتشغيل لن يحدث.
        if let Err(error) = crate::link::write_setting("autostart", false) {
            log!("autostart setting: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::ERROR_ACCESS_DENIED;
    use windows::Win32::System::Registry::RegDeleteTreeW;

    /// مفتاح اختبار مؤقت تحت HKCU، يُحذف بشجرة كاملة عند نهاية الاختبار أو عند الذعر.
    struct TestKey(Vec<u16>);

    impl TestKey {
        fn new(name: &str) -> Self {
            Self(name.encode_utf16().chain([0]).collect())
        }

        fn path(&self) -> PCWSTR {
            PCWSTR(self.0.as_ptr())
        }
    }

    impl Drop for TestKey {
        fn drop(&mut self) {
            unsafe {
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, self.path());
            }
        }
    }

    #[test]
    fn registry_round_trip_and_delete() {
        let key = TestKey::new(&format!("Software\\OCR_Tool_test_{}", std::process::id()));
        let subkey = key.path();

        // بعض بيئات الاختبار تعمل بمستوى تكامل منخفض فيُرفض HKCU كله؛ لا نفشل على قيد بيئي.
        if let Err(error) = delete_value(subkey) {
            if error == error_text(ERROR_ACCESS_DENIED) {
                eprintln!("autostart: registry test skipped, HKCU is denied here");
                return;
            }
            panic!("delete_value: {error}");
        }
        // لا قيمة ولا حتى مفتاح: الحذف نجاح، والقراءة لا تجد شيئًا.
        assert!(read_value(subkey).is_none());

        let command = "\"C:\\Program Files\\OCR_Tool\\ocr_core.exe\"";
        if let Err(error) = write_value(subkey, command) {
            if error == error_text(ERROR_ACCESS_DENIED) {
                eprintln!("autostart: registry test skipped, HKCU is denied here");
                return;
            }
            panic!("write_value: {error}");
        }
        assert_eq!(read_value(subkey).as_deref(), Some(command));

        // مسار فيه حروف عربية يبقى كما هو عبر UTF-16.
        let arabic = "\"C:\\مستودع\\OCR_Tool\\ocr_core.exe\"";
        write_value(subkey, arabic).unwrap();
        assert_eq!(read_value(subkey).as_deref(), Some(arabic));

        delete_value(subkey).unwrap();
        assert!(read_value(subkey).is_none());
        assert!(delete_value(subkey).is_ok());
    }
}
