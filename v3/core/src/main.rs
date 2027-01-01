// نواة OCR Tool v3 الدائمة: نسخة واحدة، أيقونة الشريط وقائمتها، إشعارات، اختصارات عامة، ومحرك Windows OCR.
// النسخة التجريبية تفتح نافذة أوامر للسجل؛ نسخة الإصدار بلا نافذة.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

// قبل الوحدات حتى تراه كلها
macro_rules! log {
    ($($arg:tt)*) => { if cfg!(debug_assertions) { eprintln!($($arg)*) } };
}

mod ai;
mod autostart;
mod capture;
mod clipboard;
mod hotkey;
mod icons;
mod link;
mod ocr;
mod overlay;
mod pill;
mod translate;
mod window;

use std::{
    cell::{Cell, RefCell},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering},
    },
    time::Instant,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Dwm::DwmFlush,
            Gdi::{
                DeleteObject, EnumDisplayMonitors, GetMonitorInfoW, HBITMAP, HDC, HMONITOR,
                MONITORINFO,
            },
        },
        System::{
            Com::*, DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW,
            SystemInformation::GetLocalTime, Threading::*,
        },
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{BOOL, PCWSTR, Result, w},
};

// أسماء خاصة بـ v3 حتى لا تتعارض مع v2.4.1 أثناء التطوير؛ تُوحَّد عند الإصدار إن تقرر أن تحل محلها
const MUTEX_NAME: PCWSTR = w!("alimwork85.ScreenOCRTool.v3.instance");
const SHOW_EVENT_NAME: PCWSTR = w!("alimwork85.ScreenOCRTool.v3.show");

const WM_TRAY: u32 = WM_APP + 1;
const WM_OCR_DONE: u32 = WM_APP + 2; // lparam: Box<OcrDone> من خيط القراءة
const WM_PILL_DONE: u32 = WM_APP + 4; // lparam: Box<PillDone> من خيط ترجمة البطاقة
const WM_CLIPBOARD_DONE: u32 = WM_APP + 5; // lparam: Box<ClipboardDone> من خيط صورة الحافظة
const MIN_SELECTION: i32 = 20; // كما في v2
const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY; // غير معرّف في windows-rs
const TRAY_ID: u32 = 1;
const HK_CAPTURE: i32 = 1;
const HK_LAST_REGION: i32 = 2;
const HK_ESC: i32 = 3;
const TIMER_HOTKEY_WAIT: usize = 1; // فحص بقاء النافذة أثناء انتظار اختصار جديد
const ID_CAPTURE: u32 = 10;
const ID_LAST_REGION: u32 = 11;
const ID_CLIPBOARD: u32 = 12;
const ID_OPEN: u32 = 13;
const ID_EXIT: u32 = 14;

/// نتيجة الترجمة: النص والمصدر واللغة الهدف، أو رسالة الفشل الجاهزة للعرض.
type TranslationOutcome = std::result::Result<(String, String, &'static str), String>;

/// نتيجة صورة الحافظة: عرض وارتفاع وبكسلات BGRA، أو لا صورة، أو رسالة فشل.
type ClipboardDone = std::result::Result<Option<(u32, u32, Vec<u8>)>, String>;

/// نتيجة جاهزة للنقل إلى خيط الواجهة: نص أو خطأ، وهل نموذج الرؤية متاح، وأصل القراءة، والترجمة إن طُلبت.
struct OcrDone {
    result: std::result::Result<String, String>,
    table: Option<String>,
    ai: bool,
    source: Option<&'static str>,
    translation: Option<TranslationOutcome>,
    /// ترتيب بدء القراءة؛ ترجمة Alt أو القراءة الدقيقة قد تصل بعد نتيجة أحدث.
    read: u64,
}

/// نتيجة ترجمة البطاقة؛ النسخ في خيط الواجهة بعد التأكد أن نصها ما زال الأحدث.
struct PillDone {
    text: String,
    outcome: TranslationOutcome,
    ai: bool,
    /// رقم آخر نتيجة؛ ترجمة نتيجة سبقتها نتيجة أحدث لا تلمس البطاقة الحالية.
    serial: u64,
}

static UI_EN: AtomicBool = AtomicBool::new(false);
static TASKBAR_CREATED: AtomicU32 = AtomicU32::new(0);
// يتغير مع كل نتيجة؛ يحمي البطاقة من ترجمة قديمة وصلت متأخرة.
static RESULT_SERIAL: AtomicU64 = AtomicU64::new(0);
// رقم آخر قراءة بدأت؛ وSHOWN_READ رقم أحدث قراءة عُرضت نتيجتها
static LAST_READ: AtomicU64 = AtomicU64::new(0);
// آخر قص في الذاكرة فقط؛ القراءة الدقيقة تعيد الصورة نفسها بلا تحديد جديد
#[allow(clippy::type_complexity)] // الشكل المطلوب: عرض، ارتفاع، وبكسلات مشتركة بين خيطين
static LAST_CROP: Mutex<Option<(u32, u32, Arc<Vec<u8>>)>> = Mutex::new(None);
static AI_BUSY: AtomicBool = AtomicBool::new(false);
thread_local! {
    static TRAY_ICON: Cell<HICON> = Cell::new(HICON::default());
    static MAIN_HWND: Cell<HWND> = Cell::new(HWND::default());
    // عملية النافذة: نافذة استقبالها، ونافذتها الظاهرة، ووقت تشغيلها إن لم تعلن عن نفسها بعد
    static UI_PIPE: Cell<HWND> = Cell::new(HWND::default());
    static UI_MAIN: Cell<HWND> = Cell::new(HWND::default());
    static UI_SPAWNED: Cell<Option<Instant>> = const { Cell::new(None) };
    static UI_WAS_VISIBLE: Cell<bool> = const { Cell::new(false) };
    // موضع آخر تحديد وآخر حدث نتيجة: البطاقة تقع قربه، وزر الفتح يعيد عرض النتيجة.
    static LAST_ANCHOR: Cell<Option<RECT>> = const { Cell::new(None) };
    static SHOWN_READ: Cell<u64> = const { Cell::new(0) };
    static LAST_RESULT: RefCell<Option<serde_json::Value>> = const { RefCell::new(None) };
}

fn ui_en() -> bool {
    UI_EN.load(Ordering::Relaxed)
}

/// نص الواجهة باللغة المختارة (ar افتراضيًا، كما في v2).
fn l(ar: &'static str, en: &'static str) -> &'static str {
    if ui_en() { en } else { ar }
}

/// ينسخ نصًا إلى حقل UTF-16 ثابت الطول مع قصّه وإنهائه بصفر.
fn copy_wide(dst: &mut [u16], text: &str) {
    let wide: Vec<u16> = text.encode_utf16().take(dst.len() - 1).collect();
    dst[..wide.len()].copy_from_slice(&wide);
    dst[wide.len()] = 0;
}

fn tray_data(hwnd: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ID,
        ..Default::default()
    }
}

/// يضيف أيقونة الشريط؛ يُستدعى أيضًا عند إعادة تشغيل Explorer (TaskbarCreated).
fn tray_add(hwnd: HWND) {
    unsafe {
        let size = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForWindow(hwnd)) as u32;
        let icon = icons::app_icon(size).unwrap_or_default();
        let old = TRAY_ICON.replace(icon);
        if !old.is_invalid() {
            let _ = DestroyIcon(old);
        }
        let mut data = tray_data(hwnd);
        data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = WM_TRAY;
        data.hIcon = icon;
        let tip = format!(
            "{} {}",
            l("أداة OCR", "OCR Tool"),
            env!("CARGO_PKG_VERSION")
        );
        copy_wide(&mut data.szTip, &tip);
        if !Shell_NotifyIconW(NIM_ADD, &data).as_bool() {
            log!("tray: NIM_ADD failed");
        }
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
    }
}

/// إشعار Windows الأصلي من أيقونة الشريط (يظهر كإشعار Toast في Windows 10/11).
fn notify(hwnd: HWND, message: &str) {
    let mut data = tray_data(hwnd);
    data.uFlags = NIF_INFO;
    data.dwInfoFlags = NIIF_USER | NIIF_RESPECT_QUIET_TIME; // NIIF_USER: أيقونة التطبيق في الإشعار
    copy_wide(&mut data.szInfoTitle, "OCR");
    copy_wide(&mut data.szInfo, message);
    unsafe {
        if !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
            log!("notify: failed");
        }
    }
}

fn append_item(menu: HMENU, id: u32, text: &str, bitmap: HBITMAP) {
    let mut wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    let info = MENUITEMINFOW {
        cbSize: size_of::<MENUITEMINFOW>() as u32,
        fMask: MIIM_ID | MIIM_STRING | MIIM_BITMAP,
        wID: id,
        dwTypeData: windows::core::PWSTR(wide.as_mut_ptr()),
        hbmpItem: bitmap,
        ..Default::default()
    };
    unsafe {
        let _ = InsertMenuItemW(menu, u32::MAX, true, &info);
    }
}

/// قائمة الشريط: الإجراءات باختصاراتها أولًا (بعد \t يعرضها Windows في الطرف)، ثم النافذة والخروج.
fn show_menu(hwnd: HWND) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else { return };
        let dpi = GetDpiForWindow(hwnd);
        let items = [
            (
                ID_CAPTURE,
                format!(
                    "{}\t{}",
                    l("التقاط نص من الشاشة", "Capture text from screen"),
                    hotkey::pretty(&hotkey::current())
                ),
                "capture",
            ),
            (
                ID_LAST_REGION,
                format!("{}\tCtrl+Shift+Z", l("قراءة آخر منطقة", "Read last region")),
                "clock",
            ),
            (
                ID_CLIPBOARD,
                l("قراءة صورة من الحافظة", "Read image from clipboard").to_string(),
                "copy",
            ),
            (
                ID_OPEN,
                l("فتح النافذة", "Open window").to_string(),
                "window",
            ),
            (ID_EXIT, l("خروج", "Exit").to_string(), "exit"),
        ];
        let mut bitmaps = Vec::new();
        for (index, (id, text, icon)) in items.iter().enumerate() {
            if index == 3 {
                let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            }
            let bitmap = icons::menu_bitmap(icon, dpi).unwrap_or_default(); // بلا أيقونة إن فشل الفك
            append_item(menu, *id, text, bitmap);
            bitmaps.push(bitmap);
        }
        let _ = SetMenuDefaultItem(menu, ID_OPEN, 0);

        let mut point = POINT::default();
        let _ = GetCursorPos(&mut point);
        // شرط Windows لإغلاق القائمة عند النقر خارجها
        let _ = SetForegroundWindow(hwnd);
        let mut flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        flags |= if ui_en() {
            TPM_LEFTALIGN
        } else {
            TPM_LAYOUTRTL | TPM_RIGHTALIGN
        };
        let command = TrackPopupMenuEx(menu, flags.0, point.x, point.y, hwnd, None).0 as u32;
        let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
        let _ = DestroyMenu(menu);
        for bitmap in bitmaps {
            let _ = DeleteObject(bitmap.into());
        }
        run_command(hwnd, command);
    }
}

fn run_command(hwnd: HWND, command: u32) {
    match command {
        ID_CAPTURE => start_capture(),
        ID_LAST_REGION => capture_last_region(),
        ID_CLIPBOARD => ocr_from_clipboard(),
        ID_OPEN => show_window(),
        ID_EXIT => unsafe {
            post_ui(link::TO_UI_QUIT);
            let _ = DestroyWindow(hwnd);
        },
        _ => {}
    }
}

fn main_hwnd() -> HWND {
    MAIN_HWND.get()
}

/// الالتقاط أولًا ثم الطبقة: الصورة تُجمَّد لحظة الضغط فلا تختفي القوائم المنبثقة قبل التحديد.
fn start_capture() {
    if overlay::is_open() {
        return;
    }
    let started = Instant::now();
    clear_own_layers();
    hide_ui_for_capture();
    let frame = match capture::virtual_screen() {
        Ok(frame) => frame,
        Err(error) => {
            return notify(
                main_hwnd(),
                &format!(
                    "{} {error}",
                    l("فشل التقاط الشاشة:", "Could not capture the screen:")
                ),
            );
        }
    };
    let captured = started.elapsed();
    let english = ui_en();
    match overlay::open(frame, english, on_selection) {
        Ok(()) => set_esc_hotkey(main_hwnd(), true),
        Err(error) => notify(
            main_hwnd(),
            &format!(
                "{} {error}",
                l(
                    "تعذّر فتح طبقة التحديد:",
                    "Could not open the selection layer:"
                )
            ),
        ),
    }
    log!(
        "capture {:.1} ms, overlay ready {:.1} ms",
        captured.as_secs_f64() * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0
    );
}

/// يزيل البطاقة والطبقة الخارجة قبل الالتقاط؛ الانتظار إطارًا يضمن أن DWM رسم الشاشة بدونهما.
fn clear_own_layers() {
    let (pill, layer) = (pill::close(), overlay::dismiss());
    if pill || layer {
        unsafe {
            let _ = DwmFlush();
        }
    }
}

/// يخفي النافذة قبل التقاط الصورة ويعيد ظهورها بعد التحديد، كما في v2.
fn hide_ui_for_capture() {
    let was_visible = ui_visible();
    UI_WAS_VISIBLE.set(was_visible);
    if was_visible {
        unsafe {
            let _ = SendMessageTimeoutW(
                UI_PIPE.get(),
                link::WM_TO_UI,
                WPARAM(link::TO_UI_HIDE),
                LPARAM(0),
                SMTO_ABORTIFHUNG,
                500,
                None,
            );
            let _ = DwmFlush(); // ينتظر إطارًا يرسمه DWM بلا النافذة
        }
    }
}

/// نهاية التحديد: القراءة في خيط منفصل لأن انتظار WinRT يعطّل حلقة الرسائل.
fn on_selection(frame: capture::Frame, outcome: overlay::Outcome) {
    set_esc_hotkey(main_hwnd(), false);
    if UI_WAS_VISIBLE.get() {
        show_window();
    }
    let (rect, translating) = match outcome {
        overlay::Outcome::Selected(rect) => (rect, false),
        overlay::Outcome::Translate(rect) => (rect, true),
        overlay::Outcome::Cancelled => return,
    };
    // نحفظه قبل أي عودة مبكرة، فيبقى آخر تحديد معروف مرساةً للبطاقة.
    LAST_ANCHOR.set(Some(rect));
    if rect.right - rect.left <= MIN_SELECTION || rect.bottom - rect.top <= MIN_SELECTION {
        send_ui_event(&serde_json::json!({ "kind": "small" }));
        if ui_visible() {
            return;
        }
        return notify(
            main_hwnd(),
            l(
                "التحديد صغير جداً، حدّد مساحة أكبر",
                "Selection too small, select a larger area",
            ),
        );
    }
    // نحدّث آخر منطقة بعد تجاوز الحد الأدنى، فلا يضيع آخر تحديد صالح بتحديد صغير.
    if let Err(error) = link::write_setting(
        "last_region",
        serde_json::json!([rect.left, rect.top, rect.right, rect.bottom]),
    ) {
        log!("last_region: {error}"); // فشل الحفظ لا يمنع القراءة
    }
    send_ui_event(&serde_json::json!({ "kind": "busy" }));
    let (w, h, pixels) = frame.crop(rect);
    drop(frame); // الصورة الكاملة لم تعد لازمة أثناء القراءة
    read_pixels(w, h, pixels, translating);
}

/// قراءة القص في خيط منفصل لأن انتظار WinRT يعطّل حلقة الرسائل، ثم النتيجة إلى خيط الواجهة.
fn read_pixels(w: u32, h: u32, pixels: Vec<u8>, translating: bool) {
    let hwnd = main_hwnd().0 as isize; // HWND لا يُنقل بين الخيوط، فنمرر قيمته
    let english = ui_en(); // نقرأ اللغة قبل الخيط كما تُقرأ بقية إعداداته
    let read = LAST_READ.fetch_add(1, Ordering::SeqCst) + 1;
    std::thread::spawn(move || {
        let pixels = Arc::new(pixels);
        *LAST_CROP.lock().unwrap_or_else(|error| error.into_inner()) =
            Some((w, h, Arc::clone(&pixels)));
        let started = Instant::now();
        let (result, table) = match ocr::recognize_detailed(pixels.as_slice(), w, h) {
            Ok(recognized) => (Ok(recognized.text), recognized.table),
            Err(error) => (Err(error.to_string()), None),
        };
        // الترجمة تحتاج نصًا فعليًا، فلا ننتظر الشبكة إن فشلت القراءة أو جاءت فارغة
        let translation = match (&result, translating) {
            (Ok(text), true) if !text.trim().is_empty() => {
                // إن بدأت قراءة أحدث فالحالة لها، وإلا بقيت النافذة على «جاري الترجمة»
                if LAST_READ.load(Ordering::SeqCst) == read {
                    send_ui_event(&serde_json::json!({ "kind": "busy", "translate": true }));
                }
                Some(translate::translate(text, english))
            }
            _ => None,
        };
        let ai = ai::vision_model().is_some();
        log!(
            "ocr {w}x{h} {:.1} ms, ai {ai}: {result:?}, translation: {translation:?}",
            started.elapsed().as_secs_f64() * 1000.0
        );
        let payload = Box::into_raw(Box::new(OcrDone {
            result,
            table,
            ai,
            source: None,
            translation,
            read,
        })) as isize;
        unsafe {
            if PostMessageW(
                Some(HWND(hwnd as _)),
                WM_OCR_DONE,
                WPARAM(0),
                LPARAM(payload),
            )
            .is_err()
            {
                drop(Box::from_raw(payload as *mut OcrDone));
            }
        }
    });
}

/// صيغة v2 الزمنية: isoformat(timespec="seconds") بلا منطقة زمنية.
fn format_stamp(time: SYSTEMTIME) -> String {
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond
    )
}

/// وقت الحفظ المحلي كما يكتبه v2 (وليس UTC).
fn local_stamp() -> String {
    format_stamp(unsafe { GetLocalTime() })
}

/// نتيجة القراءة في خيط الواجهة: نسخ، ثم إلى النافذة إن كانت مفتوحة، وإشعار إن كانت مخفية (v2: update_gui).
fn on_ocr_done(done: OcrDone) {
    let OcrDone {
        result,
        table,
        ai,
        source,
        translation,
        read,
    } = done;
    if read < SHOWN_READ.get() {
        // سبقتها نتيجة أحدث: لا تُعرض ولا تُنسخ فوقها، ونصها يُحفظ في السجل فلا يضيع
        let mut event = serde_json::json!({ "kind": "late", "source": source });
        if let Ok(text) = result
            && !text.trim().is_empty()
        {
            let stamp = local_stamp();
            match link::add_history(&stamp, &text) {
                Ok(true) => event["historyItem"] = serde_json::json!([stamp, text]),
                Ok(false) => {}
                Err(error) => log!("history: {error}"),
            }
        }
        send_ui_event(&event); // حتى بلا نص: زر القراءة الدقيقة ينتظرها ليعود
        return;
    }
    SHOWN_READ.set(read);
    RESULT_SERIAL.fetch_add(1, Ordering::SeqCst);
    let (mut event, message) = match result {
        Ok(text) if text.trim().is_empty() => (
            serde_json::json!({ "kind": "result", "text": "" }),
            l("لم يتم التعرف على أي نص", "No text recognized").to_string(),
        ),
        Ok(text) => match translation {
            Some(Ok((translated, translation_source, _target))) => {
                match copy_to_clipboard(&translated) {
                    Ok(()) => (
                        serde_json::json!({
                            "kind": "result",
                            "text": text,
                            "translation": translated,
                            "translationSource": translation_source,
                            "copied": true,
                        }),
                        l(
                            "تم نسخ الترجمة إلى الحافظة",
                            "Translation copied to the clipboard",
                        )
                        .to_string(),
                    ),
                    Err(error) => (
                        serde_json::json!({
                            "kind": "result",
                            "text": text,
                            "translation": translated,
                            "translationSource": translation_source,
                            "copyError": error.to_string(),
                        }),
                        format!(
                            "{} {error}",
                            l(
                                "تعذّر النسخ إلى الحافظة:",
                                "Could not copy to the clipboard:"
                            )
                        ),
                    ),
                }
            }
            // فشل الترجمة لا يضيع النص: ننسخ الأصل ونرسل سبب الفشل للواجهة
            Some(Err(error)) => match copy_to_clipboard(&text) {
                Ok(()) => {
                    let message = error.clone();
                    (
                        serde_json::json!({
                            "kind": "result",
                            "text": text,
                            "translationError": error,
                            "copied": true,
                        }),
                        message,
                    )
                }
                Err(copy_error) => (
                    serde_json::json!({
                        "kind": "result",
                        "text": text,
                        "translationError": error,
                        "copyError": copy_error.to_string(),
                    }),
                    format!(
                        "{} {copy_error}",
                        l(
                            "تعذّر النسخ إلى الحافظة:",
                            "Could not copy to the clipboard:"
                        )
                    ),
                ),
            },
            None => match copy_to_clipboard(&text) {
                Ok(()) => (
                    serde_json::json!({ "kind": "result", "text": text, "copied": true }),
                    l("تم نسخ النص إلى الحافظة", "Text copied to the clipboard").to_string(),
                ),
                Err(error) => (
                    serde_json::json!({ "kind": "result", "text": text, "copyError": error.to_string() }),
                    format!(
                        "{} {error}",
                        l(
                            "تعذّر النسخ إلى الحافظة:",
                            "Could not copy to the clipboard:"
                        )
                    ),
                ),
            },
        },
        Err(error) => (
            serde_json::json!({ "kind": "result", "text": "", "error": error }),
            format!(
                "{} {error}",
                l("تعذّرت قراءة النص:", "Could not read the text:")
            ),
        ),
    };
    // الواجهة تعرض زر القراءة الدقيقة فقط إن كان النموذج البصري متاحًا مع صورة محفوظة
    event["ai"] = serde_json::json!(ai);
    if let Some(table) = table {
        event["table"] = serde_json::json!(table);
    }
    if let Some(source) = source {
        event["source"] = serde_json::json!(source);
    }
    // السجل يحفظ النص الأصلي لا الترجمة؛ فشل الحفظ لا يمنع عرض النتيجة ونسخها (كما في v2)
    if let Some(text) = event["text"]
        .as_str()
        .filter(|text| !text.trim().is_empty())
        .map(str::to_string)
    {
        let stamp = local_stamp();
        match link::add_history(&stamp, &text) {
            Ok(true) => event["historyItem"] = serde_json::json!([stamp, text]),
            Ok(false) => {}
            Err(error) => {
                log!("history: {error}");
                event["historyError"] = serde_json::json!(error.to_string());
            }
        }
    }
    LAST_RESULT.with(|slot| *slot.borrow_mut() = Some(event.clone()));
    send_ui_event(&event);
    if !ui_visible() {
        match LAST_ANCHOR.get() {
            Some(anchor) => {
                let (status, kind, actions) = pill_status(&event, &message);
                pill::show(anchor, ui_en(), &status, kind, actions, on_pill_click);
            }
            // نتيجة بلا تحديد معروف تبقى إشعارًا، فلا نخمّن موضعًا للبطاقة.
            None => notify(main_hwnd(), &message),
        }
    }
}

/// حالة البطاقة كما في المواصفة: نجاحات قصيرة، وأخطاء بنص الإشعار نفسه مقصوصًا.
fn pill_status(
    event: &serde_json::Value,
    message: &str,
) -> (String, pill::PillKind, pill::PillActions) {
    let text = event["text"].as_str().unwrap_or_default().trim();
    let translated = event.get("translation").is_some();
    let failed = event.get("error").is_some()
        || event.get("copyError").is_some()
        || event.get("translationError").is_some();
    let (status, kind) = if failed {
        (pill::truncate_status(message, 60), pill::PillKind::Error)
    } else if text.is_empty() {
        (
            l("لم يتم التعرف على أي نص", "No text recognized").to_string(),
            pill::PillKind::Error,
        )
    } else if translated {
        (
            l("تُرجم ونُسخ", "Translated and copied").to_string(),
            pill::PillKind::Ok,
        )
    } else {
        (l("تم النسخ", "Copied").to_string(), pill::PillKind::Ok)
    };
    // لا معنى لإعادة ترجمة ترجمة، ولا لزر ترجمة بلا نص.
    let actions = pill::PillActions {
        table: event.get("table").and_then(|v| v.as_str()).is_some(),
        translate: !text.is_empty() && !translated,
        open: true,
    };
    (status, kind, actions)
}

/// نقر البطاقة: نسخ كجدول، أو الترجمة في خيط، والفتح يغلقها ثم يعرض نافذة النتيجة الأخيرة.
fn on_pill_click(button: pill::PillButton) {
    match button {
        pill::PillButton::Table => copy_table_from_pill(),
        pill::PillButton::Translate => translate_from_pill(),
        pill::PillButton::Open => {
            pill::dismiss();
            show_window();
        }
    }
}

/// ينسخ الجدول المستخرج إلى الحافظة ويحدّث البطاقة في مكانها.
fn copy_table_from_pill() {
    let Some((table, translated)) = LAST_RESULT.with(|slot| {
        let slot = slot.borrow();
        let event = slot.as_ref()?;
        let table = event.get("table")?.as_str()?.to_string();
        Some((table, event.get("translation").is_some()))
    }) else {
        return;
    };
    let (status, kind) = match copy_to_clipboard(&table) {
        Ok(()) => (
            l("نُسخ كجدول", "Copied as table").to_string(),
            pill::PillKind::Ok,
        ),
        Err(error) => (
            pill::truncate_status(
                &format!(
                    "{} {error}",
                    l(
                        "تعذّر النسخ إلى الحافظة:",
                        "Could not copy to the clipboard:"
                    )
                ),
                60,
            ),
            pill::PillKind::Error,
        ),
    };
    pill::update(
        &status,
        kind,
        pill::PillActions {
            table: false,
            translate: !translated,
            open: true,
        },
    );
}

/// نفس مسار Alt: ترجمة ثم نسخ، ثم تحديث البطاقة وإرسال الحدث للنافذة من خيط النواة.
fn translate_from_pill() {
    let Some((text, english, ai, serial)) = LAST_RESULT.with(|slot| {
        let slot = slot.borrow();
        let event = slot.as_ref()?;
        let text = event["text"].as_str()?.trim();
        if text.is_empty() || event.get("translation").is_some() {
            return None;
        }
        Some((
            text.to_string(),
            ui_en(),
            event["ai"].as_bool().unwrap_or(false),
            RESULT_SERIAL.load(Ordering::SeqCst),
        ))
    }) else {
        return;
    };
    let hwnd = main_hwnd().0 as isize;
    std::thread::spawn(move || {
        let outcome = translate::translate(&text, english);
        let payload = Box::into_raw(Box::new(PillDone {
            text,
            outcome,
            ai,
            serial,
        })) as isize;
        unsafe {
            if PostMessageW(
                Some(HWND(hwnd as _)),
                WM_PILL_DONE,
                WPARAM(0),
                LPARAM(payload),
            )
            .is_err()
            {
                drop(Box::from_raw(payload as *mut PillDone));
            }
        }
    });
}

/// ترجمة البطاقة في خيط الواجهة: نسخ، ثم حدث النافذة، ثم تحديث البطاقة في مكانها.
fn on_pill_done(done: PillDone) {
    let PillDone {
        text,
        outcome,
        ai,
        serial,
    } = done;
    if serial != RESULT_SERIAL.load(Ordering::SeqCst) {
        // سبقتها نتيجة أحدث: لا تُنسخ فوق نصها ولا تظهر مكانها.
        return;
    }
    let (mut event, status, kind, actions) = match outcome {
        Ok((translated, source, _target)) => match copy_to_clipboard(&translated) {
            Ok(()) => (
                serde_json::json!({
                    "kind": "result",
                    "text": text,
                    "translation": translated,
                    "translationSource": source,
                    "copied": true,
                }),
                l("تُرجم ونُسخ", "Translated and copied").to_string(),
                pill::PillKind::Ok,
                pill::PillActions {
                    table: false,
                    translate: false,
                    open: true,
                },
            ),
            Err(error) => (
                serde_json::json!({
                    "kind": "result",
                    "text": text,
                    "translation": translated,
                    "translationSource": source,
                    "copyError": error.to_string(),
                }),
                pill::truncate_status(
                    &format!(
                        "{} {error}",
                        l(
                            "تعذّر النسخ إلى الحافظة:",
                            "Could not copy to the clipboard:"
                        )
                    ),
                    60,
                ),
                pill::PillKind::Error,
                pill::PillActions {
                    table: false,
                    translate: false,
                    open: true,
                },
            ),
        },
        // فشل الترجمة لا يضيع النص: ننسخ الأصل ونبقي زر الترجمة للمحاولة مجددًا.
        Err(error) => match copy_to_clipboard(&text) {
            Ok(()) => (
                serde_json::json!({
                    "kind": "result",
                    "text": text,
                    "translationError": error,
                    "copied": true,
                }),
                pill::truncate_status(&error, 60),
                pill::PillKind::Error,
                pill::PillActions {
                    table: false,
                    translate: true,
                    open: true,
                },
            ),
            Err(copy_error) => (
                serde_json::json!({
                    "kind": "result",
                    "text": text,
                    "translationError": error,
                    "copyError": copy_error.to_string(),
                }),
                pill::truncate_status(
                    &format!(
                        "{} {copy_error}",
                        l(
                            "تعذّر النسخ إلى الحافظة:",
                            "Could not copy to the clipboard:"
                        )
                    ),
                    60,
                ),
                pill::PillKind::Error,
                pill::PillActions {
                    table: false,
                    translate: true,
                    open: true,
                },
            ),
        },
    };
    event["ai"] = serde_json::json!(ai);
    LAST_RESULT.with(|slot| *slot.borrow_mut() = Some(event.clone()));
    send_ui_event(&event);
    // البطاقة قد تكون اختفت أثناء الترجمة؛ update يتجاهل ذلك بهدوء.
    pill::update(&status, kind, actions);
}

/// يعيد قراءة آخر قص في خيط منفصل؛ أول طلب يحمّل النموذج في الذاكرة فيستغرق ثواني.
fn start_ai_read() {
    if AI_BUSY.load(Ordering::SeqCst) {
        return;
    }
    let crop = LAST_CROP
        .lock()
        .unwrap_or_else(|error| error.into_inner())
        .clone();
    let Some((width, height, pixels)) = crop else {
        return;
    };
    if AI_BUSY.swap(true, Ordering::SeqCst) {
        return;
    }
    send_ui_event(&serde_json::json!({ "kind": "busy", "ai": true }));
    let read = LAST_READ.load(Ordering::SeqCst); // رقم القراءة التي تعيدها، لا وقت وصولها
    let hwnd = main_hwnd().0 as isize;
    std::thread::spawn(move || {
        unsafe {
            // WIC يحتاج COM في خيط القراءة، كما في خيط النواة الرئيسي
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let result = ai::vision_model()
            .ok_or_else(|| "no vision model".to_string())
            .and_then(|model| ai::read_image(&model, &pixels, width, height));
        log!("ai {width}x{height}: {result:?}");
        AI_BUSY.store(false, Ordering::SeqCst);
        let payload = Box::into_raw(Box::new(OcrDone {
            result,
            table: None,
            ai: true,
            source: Some("ai"),
            translation: None,
            read,
        })) as isize;
        unsafe {
            if PostMessageW(
                Some(HWND(hwnd as _)),
                WM_OCR_DONE,
                WPARAM(0),
                LPARAM(payload),
            )
            .is_err()
            {
                drop(Box::from_raw(payload as *mut OcrDone));
            }
        }
    });
}

fn copy_to_clipboard(text: &str) -> Result<()> {
    use windows::Win32::System::{DataExchange::*, Memory::*, Ole::CF_UNICODETEXT};
    let wide: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        // برنامج آخر قد يكون فاتحًا الحافظة لحظتها، فنعيد المحاولة قليلًا
        let mut opened = OpenClipboard(Some(main_hwnd()));
        for _ in 0..10 {
            if opened.is_ok() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
            opened = OpenClipboard(Some(main_hwnd()));
        }
        opened?;
        let result = (|| {
            EmptyClipboard()?;
            let memory = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2)?;
            let target = GlobalLock(memory) as *mut u16;
            std::ptr::copy_nonoverlapping(wide.as_ptr(), target, wide.len());
            let _ = GlobalUnlock(memory);
            // بعد النجاح تملك الحافظة الذاكرة، فلا تُحرَّر هنا
            if let Err(error) = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(memory.0))) {
                let _ = GlobalFree(Some(memory));
                return Err(error);
            }
            Ok(())
        })();
        let _ = CloseClipboard();
        result
    }
}

// الإجراءان التاليان يُوصلان ببند تكافؤ v2.4.1
fn capture_last_region() {
    if overlay::is_open() {
        return;
    }
    let Some(region) = link::last_region().filter(|region| region_fits(*region, &monitor_rects()))
    else {
        send_ui_event(&serde_json::json!({ "kind": "noRegion" }));
        if !ui_visible() {
            notify(
                main_hwnd(),
                l(
                    "لا توجد منطقة محفوظة تناسب الشاشات الحالية. حدّد منطقة أولاً",
                    "No saved region fits the current screens. Select an area first",
                ),
            );
        }
        return;
    };
    // بلا طبقة تحديد: نلتقط المنطقة المحفوظة ونمرّرها لمسار التحديد نفسه.
    clear_own_layers();
    hide_ui_for_capture();
    let frame = match capture::virtual_screen() {
        Ok(frame) => frame,
        Err(error) => {
            if UI_WAS_VISIBLE.get() {
                show_window();
            }
            return notify(
                main_hwnd(),
                &format!(
                    "{} {error}",
                    l("فشل التقاط الشاشة:", "Could not capture the screen:")
                ),
            );
        }
    };
    on_selection(
        frame,
        overlay::Outcome::Selected(RECT {
            left: region[0],
            top: region[1],
            right: region[2],
            bottom: region[3],
        }),
    );
}
fn ocr_from_clipboard() {
    if overlay::is_open() {
        return;
    }
    // بطاقة النتيجة القديمة لا تخصّ صورة الحافظة، فلا تبقى فوقها
    pill::close();
    log!("action: clipboard");
    let hwnd = main_hwnd().0 as isize;
    let english = ui_en(); // رسائل الفشل بلغة الواجهة
    std::thread::spawn(move || {
        unsafe {
            // WIC يحتاج COM في خيط القراءة، وMTA مناسب لعمل قصير بلا نافذة
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let image = clipboard::read_image(english);
        let payload = Box::into_raw(Box::new(image)) as isize;
        unsafe {
            if PostMessageW(
                Some(HWND(hwnd as _)),
                WM_CLIPBOARD_DONE,
                WPARAM(0),
                LPARAM(payload),
            )
            .is_err()
            {
                drop(Box::from_raw(payload as *mut ClipboardDone));
            }
        }
    });
}

/// نتيجة صورة الحافظة في خيط الواجهة: لا صورة أو خطأ يظهران في الواجهة وإشعار،
/// والصورة تسلك مسار القص نفسه لتحصل على النسخ والترجمة والبطاقة.
fn on_clipboard_done(done: ClipboardDone) {
    match done {
        Ok(None) => {
            send_ui_event(&serde_json::json!({ "kind": "noImage" }));
            if !ui_visible() {
                notify(
                    main_hwnd(),
                    l("لا توجد صورة في الحافظة", "No image on the clipboard"),
                );
            }
        }
        Err(error) => {
            send_ui_event(&serde_json::json!({ "kind": "clipError", "error": error }));
            if !ui_visible() {
                notify(
                    main_hwnd(),
                    &format!(
                        "{} {error}",
                        l(
                            "تعذّرت قراءة صورة الحافظة:",
                            "Could not read the clipboard image:"
                        )
                    ),
                );
            }
        }
        Ok(Some((w, h, pixels))) => {
            // الصورة ليست على الشاشة، فالنتيجة إشعار إن كانت النافذة مخفية كما في v2
            LAST_ANCHOR.set(None);
            send_ui_event(&serde_json::json!({ "kind": "busy" }));
            read_pixels(w, h, pixels, false);
        }
    }
}

/// مستطيلات الشاشات الحالية (rcMonitor) لرفض منطقة شاشة فُصلت أو فجوة بين شاشتين.
fn monitor_rects() -> Vec<RECT> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        unsafe {
            if GetMonitorInfoW(monitor, &mut info).as_bool() {
                (*(data.0 as *mut Vec<RECT>)).push(info.rcMonitor);
            }
        }
        TRUE
    }
    let mut list = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(collect),
            LPARAM(&mut list as *mut _ as isize),
        );
    }
    list
}

/// هل تقع منطقة محفوظة على الشاشات الحالية؟ يرفض أركانًا خارجها أو مستطيلًا يعبر فجوة.
fn region_fits(region: [i32; 4], monitors: &[RECT]) -> bool {
    let [left, top, right, bottom] = region;
    if left >= right || top >= bottom {
        return false;
    }
    // نقسم المستطيل شرائح عمودية عند حواف الشاشات، وكل شريحة يجب أن تغطيها الشاشات كاملة،
    // فيُرفض ما يقع على شاشة فُصلت أو يعبر فجوة بين شاشتين.
    let mut edges = vec![left, right];
    for m in monitors {
        for x in [m.left, m.right] {
            if left < x && x < right {
                edges.push(x);
            }
        }
    }
    edges.sort_unstable();
    edges.dedup();
    for pair in edges.windows(2) {
        let (x0, x1) = (pair[0], pair[1]);
        let mut spans: Vec<(i32, i32)> = monitors
            .iter()
            .filter(|m| m.left <= x0 && x1 <= m.right)
            .map(|m| (m.top.max(top), m.bottom.min(bottom)))
            .filter(|(y0, y1)| y0 < y1)
            .collect();
        spans.sort_unstable();
        let mut covered = top;
        for (y0, y1) in spans {
            if y0 > covered {
                return false;
            }
            covered = covered.max(y1);
        }
        if covered < bottom {
            return false;
        }
    }
    true
}
fn ui_alive() -> bool {
    unsafe { IsWindow(Some(UI_PIPE.get())).as_bool() }
}

fn ui_visible() -> bool {
    ui_alive() && unsafe { IsWindowVisible(UI_MAIN.get()).as_bool() }
}

fn post_ui(command: usize) {
    if ui_alive() {
        unsafe {
            let _ = PostMessageW(
                Some(UI_PIPE.get()),
                link::WM_TO_UI,
                WPARAM(command),
                LPARAM(0),
            );
        }
    }
}

/// حدث للنافذة إن كانت عمليتها حية (WM_COPYDATA يُرسل ولا يُنشر، والمهلة تحمي من نافذة معلّقة).
fn send_ui_event(event: &serde_json::Value) {
    if !ui_alive() {
        return;
    }
    let bytes = event.to_string();
    let data = COPYDATASTRUCT {
        dwData: link::COPYDATA_EVENT,
        cbData: bytes.len() as u32,
        lpData: bytes.as_ptr() as _,
    };
    unsafe {
        let _ = SendMessageTimeoutW(
            UI_PIPE.get(),
            WM_COPYDATA,
            WPARAM(main_hwnd().0 as usize),
            LPARAM(&data as *const COPYDATASTRUCT as isize),
            SMTO_ABORTIFHUNG,
            1000,
            None,
        );
    }
}

/// النافذة تُشغَّل عند أول طلب فقط (WebView2 لا يُحمَّل مع النواة)، وبعدها يكفي إظهارها.
fn show_window() {
    if ui_alive() {
        return post_ui(link::TO_UI_SHOW);
    }
    // عملية شُغّلت ولم تعلن عن نفسها بعد: لا نشغّل ثانية
    if UI_SPAWNED
        .get()
        .is_some_and(|at| at.elapsed().as_secs() < 10)
    {
        return;
    }
    let spawned = std::env::current_exe().and_then(|exe| {
        std::process::Command::new(exe)
            .arg(link::WINDOW_ARG)
            .spawn()
    });
    match spawned {
        Ok(_) => UI_SPAWNED.set(Some(Instant::now())),
        Err(error) => notify(
            main_hwnd(),
            &format!(
                "{} {error}",
                l("تعذّر فتح النافذة:", "Could not open the window:")
            ),
        ),
    }
}

/// يسجّل الاختصارين الدائمين؛ إن كان أحدهما محجوزًا لبرنامج آخر يُبلَّغ المستخدم بدل الفشل الصامت.
fn register_hotkeys(hwnd: HWND) {
    let current = hotkey::current();
    // current يعيد تركيبة صالحة دائمًا؛ الاحتياط يحمي إن تغيّرت الثوابت لاحقًا.
    let (capture_mods, capture_vk) =
        hotkey::parse(&current).unwrap_or((hotkey::MOD_CONTROL | hotkey::MOD_SHIFT, 'X' as u32));
    let (last_mods, last_vk) = hotkey::parse(hotkey::LAST_REGION)
        .unwrap_or((hotkey::MOD_CONTROL | hotkey::MOD_SHIFT, 'Z' as u32));
    let mut taken = Vec::new();
    for (id, mods, key, name) in [
        (
            HK_CAPTURE,
            capture_mods,
            capture_vk,
            hotkey::pretty(&current),
        ),
        (
            HK_LAST_REGION,
            last_mods,
            last_vk,
            hotkey::pretty(hotkey::LAST_REGION),
        ),
    ] {
        if unsafe { RegisterHotKey(Some(hwnd), id, HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT, key) }
            .is_err()
        {
            taken.push(name);
        }
    }
    if !taken.is_empty() {
        let names = taken.join(" , ");
        notify(
            hwnd,
            &format!(
                "{} {names}",
                l(
                    "الاختصار محجوز لبرنامج آخر:",
                    "Shortcut is used by another program:"
                )
            ),
        );
    }
}

/// يسجّل اختصار الالتقاط وحده؛ true إن نجح، ويُستخدم عند التبديل أثناء التشغيل.
fn register_capture(mods: u32, vk: u32) -> bool {
    unsafe {
        RegisterHotKey(
            Some(main_hwnd()),
            HK_CAPTURE,
            HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT,
            vk,
        )
    }
    .is_ok()
}

/// يعيد تسجيل آخر منطقة بعد أي تغيير، كما في v2 حيث يُسجَّل دائمًا آخرًا.
fn register_last_region() {
    let (mods, vk) = hotkey::parse(hotkey::LAST_REGION)
        .unwrap_or((hotkey::MOD_CONTROL | hotkey::MOD_SHIFT, 'Z' as u32));
    unsafe {
        let _ = RegisterHotKey(
            Some(main_hwnd()),
            HK_LAST_REGION,
            HOT_KEY_MODIFIERS(mods) | MOD_NOREPEAT,
            vk,
        );
    }
}

/// تعليق مؤقت أثناء انتظار التركيبة الجديدة، وإلا فتح الاختصار القديم طبقة التحديد.
fn pause_hotkeys() {
    unsafe {
        let _ = UnregisterHotKey(Some(main_hwnd()), HK_CAPTURE);
        let _ = UnregisterHotKey(Some(main_hwnd()), HK_LAST_REGION);
        // إن أُغلقت النافذة أو انتهت عمليتها قبل الرد لا يصل إلغاء، فنفحص كل ثانية
        SetTimer(Some(main_hwnd()), TIMER_HOTKEY_WAIT, 1000, None);
    }
}

/// نهاية الانتظار (تثبيت أو إلغاء أو نافذة غابت): يتوقف الفحص الدوري.
fn stop_hotkey_wait() {
    unsafe {
        let _ = KillTimer(Some(main_hwnd()), TIMER_HOTKEY_WAIT);
    }
}

/// يثبّت التركيبة من الواجهة (lparam: mods << 16 | vk) ويعيد القديمة عند الرفض أو الفشل.
fn set_hotkey(lparam: usize) {
    stop_hotkey_wait();
    let value = lparam as u32;
    let mods = (value >> 16) & 0xF; // بلا MOD_NOREPEAT: يُضاف عند التسجيل فقط
    let vk = value & 0xFFFF;
    let old = hotkey::current();
    let canonical = hotkey::format(mods, vk);
    let reserved = hotkey::parse(hotkey::LAST_REGION)
        .is_some_and(|(last_mods, last_vk)| last_mods == mods && last_vk == vk);
    let result = if canonical.is_none() {
        "modifier"
    } else if reserved {
        "reserved"
    } else if register_capture(mods, vk) {
        "ok"
    } else {
        "taken"
    };
    if result == "ok" {
        if let Some(text) = &canonical
            && let Err(error) = link::write_setting("hotkey", text.as_str())
        {
            log!("hotkey: {error}"); // التركيبة تعمل الآن، والحفظ الفاشل لا يلغيها
        }
    } else if let Some((old_mods, old_vk)) = hotkey::parse(&old) {
        // بلا إعادة تسجيل يبقى الاختصار معلّقًا بعد رفض الجديدة.
        let _ = register_capture(old_mods, old_vk);
    }
    register_last_region();
    let combo = match (&canonical, result) {
        (Some(text), "ok") => hotkey::pretty(text),
        _ => hotkey::pretty(&old),
    };
    send_ui_event(&serde_json::json!({
        "kind": "hotkey",
        "combo": combo,
        "result": result,
    }));
}

/// Esc عام مؤقت أثناء التحديد فقط، حتى لا نحجزه عن بقية البرامج.
fn set_esc_hotkey(hwnd: HWND, on: bool) {
    unsafe {
        if on {
            let _ = RegisterHotKey(Some(hwnd), HK_ESC, MOD_NOREPEAT, VK_ESCAPE.0 as u32);
        } else {
            let _ = UnregisterHotKey(Some(hwnd), HK_ESC);
        }
    }
}

extern "system" fn window_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        // NOTIFYICON_VERSION_4: الحدث في الكلمة الدنيا من lparam
        WM_TRAY => {
            match lparam.0 as u32 & 0xFFFF {
                NIN_SELECT | NIN_KEYSELECT => show_window(),
                WM_CONTEXTMENU => show_menu(hwnd),
                _ => {}
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            match wparam.0 as i32 {
                HK_CAPTURE => start_capture(),
                HK_LAST_REGION => capture_last_region(),
                HK_ESC => overlay::finish(overlay::Outcome::Cancelled),
                _ => {}
            }
            LRESULT(0)
        }
        link::WM_FROM_UI => {
            match wparam.0 {
                link::UI_HELLO => {
                    UI_PIPE.set(HWND(lparam.0 as _));
                    UI_SPAWNED.set(None);
                }
                link::UI_MAIN => UI_MAIN.set(HWND(lparam.0 as _)),
                link::UI_CAPTURE => start_capture(),
                link::UI_AI_READ => start_ai_read(),
                link::UI_CLIPBOARD => ocr_from_clipboard(),
                link::UI_HOTKEY_PAUSE => pause_hotkeys(),
                link::UI_HOTKEY_CANCEL => {
                    stop_hotkey_wait();
                    register_hotkeys(hwnd);
                }
                link::UI_HOTKEY_SET => set_hotkey(lparam.0 as usize),
                link::UI_SETTINGS => UI_EN.store(link::ui_is_english(), Ordering::Relaxed),
                link::UI_READY => {
                    // الصفحة سجّلت listen؛ نعيد آخر نتيجة كي تظهر في نافذة شُغّلت للتو.
                    let event = LAST_RESULT.with(|slot| slot.borrow().clone());
                    if let Some(event) = event {
                        send_ui_event(&event);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_OCR_DONE => {
            on_ocr_done(*unsafe { Box::from_raw(lparam.0 as *mut OcrDone) });
            LRESULT(0)
        }
        WM_CLIPBOARD_DONE => {
            on_clipboard_done(*unsafe { Box::from_raw(lparam.0 as *mut ClipboardDone) });
            LRESULT(0)
        }
        WM_PILL_DONE => {
            on_pill_done(*unsafe { Box::from_raw(lparam.0 as *mut PillDone) });
            LRESULT(0)
        }
        // النافذة لم تعد ظاهرة أثناء انتظار اختصار جديد: نعيد الاختصارين ولا نتركهما معلّقين
        WM_TIMER if wparam.0 == TIMER_HOTKEY_WAIT => {
            if !ui_visible() {
                stop_hotkey_wait();
                register_hotkeys(hwnd);
            }
            LRESULT(0)
        }
        WM_DESTROY => unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &tray_data(hwnd));
            PostQuitMessage(0);
            LRESULT(0)
        },
        _ if message != 0 && message == TASKBAR_CREATED.load(Ordering::Relaxed) => {
            tray_add(hwnd);
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

fn main() -> Result<()> {
    if std::env::args().any(|arg| arg == link::WINDOW_ARG) {
        window::run();
        return Ok(());
    }
    let started = Instant::now();
    unsafe {
        // نسخة واحدة: التشغيل الثاني يطلب من الأولى إظهار نافذتها ثم يخرج
        let _mutex = CreateMutexW(None, false, MUTEX_NAME)?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            if let Ok(event) = OpenEventW(EVENT_MODIFY_STATE, false, SHOW_EVENT_NAME) {
                let _ = SetEvent(event);
            }
            return Ok(());
        }
        // بعد فحص النسخة الواحدة: المسار المسجَّل يُصحح إن نقل المستخدم المجلد.
        autostart::sync();
        let show_event = CreateEventW(None, false, false, SHOW_EVENT_NAME)?;

        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?; // WIC يحتاج COM في هذا الخيط
        UI_EN.store(link::ui_is_english(), Ordering::Relaxed);

        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: w!("OcrToolV3Core"),
            ..Default::default()
        };
        RegisterClassW(&class);
        // نافذة عادية مخفية لا HWND_MESSAGE: نوافذ الرسائل لا تستقبل البث TaskbarCreated
        let hwnd = CreateWindowExW(
            Default::default(),
            class.lpszClassName,
            w!("OCR Tool"),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance),
            None,
        )?;
        MAIN_HWND.set(hwnd);
        TASKBAR_CREATED.store(
            RegisterWindowMessageW(w!("TaskbarCreated")),
            Ordering::Relaxed,
        );

        tray_add(hwnd);
        // إشعار واحد عند بدء النواة: التثبيت من النافذة لا من هنا
        if !ocr::arabic_available() && ocr::tesseract_path().is_none() {
            notify(
                hwnd,
                l(
                    "قراءة العربية غير مثبتة في Windows. افتح النافذة لتثبيتها.",
                    "Arabic reading is not installed in Windows. Open the window to install it.",
                ),
            );
        }
        register_hotkeys(hwnd);
        log!(
            "ready in {:.1} ms",
            started.elapsed().as_secs_f64() * 1000.0
        );

        // حلقة الرسائل تنتظر الحدث أيضًا، فلا استطلاع دوري (v2 كان يفحص كل 300 ms)
        let mut msg = MSG::default();
        loop {
            if MsgWaitForMultipleObjects(Some(&[show_event]), false, INFINITE, QS_ALLINPUT)
                == WAIT_OBJECT_0
            {
                show_window();
            }
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return Ok(());
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT {
            left,
            top,
            right,
            bottom,
        }
    }

    #[test]
    fn region_fits_inside_one_monitor() {
        assert!(region_fits([100, 100, 500, 400], &[rect(0, 0, 1920, 1080)]));
    }

    #[test]
    fn region_fits_on_a_negative_origin_monitor() {
        assert!(region_fits(
            [-1500, 100, -200, 400],
            &[rect(-1920, 0, 0, 1080)]
        ));
    }

    #[test]
    fn region_fits_spanning_two_adjacent_monitors() {
        let monitors = [rect(-1920, 0, 0, 1080), rect(0, 0, 1920, 1080)];
        assert!(region_fits([-500, 100, 500, 400], &monitors));
    }

    #[test]
    fn region_fits_rejects_a_gap_between_monitors() {
        let monitors = [rect(0, 0, 800, 600), rect(1000, 0, 1800, 600)];
        // أركانها على الشاشتين لكن وسطها في الفجوة
        assert!(!region_fits([700, 100, 1100, 500], &monitors));
    }

    #[test]
    fn region_fits_rejects_a_removed_monitor() {
        let monitors = [rect(0, 0, 1920, 1080)];
        assert!(!region_fits([-1500, 100, -200, 400], &monitors));
        assert!(!region_fits([-1500, 100, 500, 400], &monitors));
    }

    #[test]
    fn region_fits_rejects_inverted_or_empty_rects() {
        let monitors = [rect(0, 0, 1920, 1080)];
        assert!(!region_fits([500, 100, 100, 400], &monitors));
        assert!(!region_fits([100, 500, 400, 100], &monitors));
        assert!(!region_fits([100, 100, 100, 400], &monitors));
    }

    #[test]
    fn format_stamp_pads_like_v2_isoformat() {
        let time = SYSTEMTIME {
            wYear: 2026,
            wMonth: 12,
            wDay: 11,
            wHour: 10,
            wMinute: 0,
            wSecond: 0,
            ..Default::default()
        };
        assert_eq!(format_stamp(time), "2026-12-11T10:00:00");
        let time = SYSTEMTIME {
            wYear: 2026,
            wMonth: 1,
            wDay: 2,
            wHour: 3,
            wMinute: 4,
            wSecond: 5,
            ..Default::default()
        };
        assert_eq!(format_stamp(time), "2026-01-02T03:04:05");
    }
}
