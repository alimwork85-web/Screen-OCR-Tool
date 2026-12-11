// النافذة الرئيسية (وضع --window): عملية منفصلة تشغّلها النواة عند فتحها أول مرة.
// X يخفيها، وبعد 60 ثانية مخفية تخرج العملية فيُحرَّر WebView2 كله وتبقى النواة وحدها.

use crate::{autostart, hotkey, link, ocr, translate};
use serde_json::json;
use std::{
    sync::{
        OnceLock,
        atomic::{AtomicU64, Ordering},
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute},
        System::{DataExchange::COPYDATASTRUCT, LibraryLoader::GetModuleHandleW},
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};

const IDLE_EXIT: Duration = Duration::from_secs(60);

static APP: OnceLock<AppHandle> = OnceLock::new();
/// يزيد مع كل إظهار أو إخفاء؛ مؤقت الخروج يعمل فقط إن لم يتغير منذ بدأ.
static VISIBILITY: AtomicU64 = AtomicU64::new(0);

fn title(en: bool) -> String {
    let version = env!("CARGO_PKG_VERSION");
    if en {
        format!("Advanced OCR Text Reader - {version}")
    } else {
        format!("أداة قراءة النصوص OCR المتقدمة - {version}")
    }
}

fn main_window() -> Option<WebviewWindow> {
    APP.get()?.get_webview_window("main")
}

/// شريط العنوان وحدّه بألوان الثيم بدل لون تمييز Windows، كما في v2 (set_titlebar_dark)؛ Windows 11 فقط.
fn paint_titlebar(window: &WebviewWindow, theme: tauri::Theme) {
    let Some(hwnd) = hwnd_of(window) else { return };
    // COLORREF ترتيبه 0x00BBGGRR: الحد، الشريط، نصه (border, bg, ink في THEMES)
    let colors: [u32; 3] = if theme == tauri::Theme::Dark {
        [0x2A2A2A, 0x0B0B0B, 0xF5F5F5]
    } else {
        [0xDDE1E1, 0xF3F5F5, 0x0A0A0A]
    };
    for (attribute, color) in [34, 35, 36].into_iter().zip(colors) {
        unsafe {
            let _ = DwmSetWindowAttribute(
                hwnd,
                windows::Win32::Graphics::Dwm::DWMWINDOWATTRIBUTE(attribute),
                &color as *const u32 as _,
                size_of::<u32>() as u32,
            );
        }
    }
}

fn hwnd_of(window: &WebviewWindow) -> Option<HWND> {
    window.hwnd().ok().map(|hwnd| HWND(hwnd.0 as _))
}

fn show(window: &WebviewWindow) {
    VISIBILITY.fetch_add(1, Ordering::SeqCst);
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
}

fn hide(window: &WebviewWindow) {
    let generation = VISIBILITY.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = window.hide();
    // قد يُنفَّذ الإخفاء لاحقًا في حلقة الأحداث، والنواة تلتقط الشاشة فور عودة الرسالة
    if let Some(hwnd) = hwnd_of(window) {
        unsafe {
            if IsWindowVisible(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    std::thread::spawn(move || {
        std::thread::sleep(IDLE_EXIT);
        if VISIBILITY.load(Ordering::SeqCst) == generation
            && let Some(app) = APP.get()
        {
            app.exit(0);
        }
    });
}

/// أمر إلى النواة؛ الخطأ رمز تترجمه الواجهة.
fn post_core(command: usize, value: isize) -> Result<(), String> {
    unsafe {
        let core = FindWindowW(link::CORE_CLASS, None).map_err(|_| "core".to_string())?;
        PostMessageW(Some(core), link::WM_FROM_UI, WPARAM(command), LPARAM(value))
            .map_err(|_| "core".to_string())
    }
}

#[tauri::command]
fn boot() -> serde_json::Value {
    let (history, history_error) = match link::read_history() {
        Ok(items) => (items, None),
        Err(error) => (Vec::new(), Some(error.to_string())),
    };
    json!({
        "en": link::ui_is_english(),
        "hotkey": hotkey::pretty(&hotkey::current()),
        "history": history,
        "historyError": history_error,
        "arabicOcr": ocr::arabic_available(),
        "tesseract": ocr::tesseract_path().is_some(),
        "autostart": autostart::enabled(),
    })
}

/// عدد نتائج السجل من الملف الآن: ربما تغيّر بعد آخر عرض، والتأكيد يذكر العدد.
#[tauri::command]
fn history_count() -> Result<usize, String> {
    link::read_history()
        .map(|items| items.len())
        .map_err(|error| error.to_string())
}

/// يمسح السجل بعد تأكيد نعم/لا في الواجهة نفسها (app.js).
#[tauri::command]
fn clear_history() -> Result<(), String> {
    link::clear_history()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// حالة الخيار عند فتح النافذة، من الإعداد المشترك مع v2.
#[tauri::command]
fn autostart_get() -> bool {
    autostart::enabled()
}

/// تغيير الخيار من الواجهة؛ الفشل يعيد المربع لحاله في app.js.
#[tauri::command]
fn autostart_set(on: bool) -> Result<(), String> {
    autostart::set(on)
}

/// تعليق الاختصارات العامة أثناء انتظار التركيبة الجديدة في الواجهة.
#[tauri::command]
fn hotkey_pause() -> Result<(), String> {
    post_core(link::UI_HOTKEY_PAUSE, 0)
}

/// إعادة الاختصارين القديمين عند الإلغاء أو فقدان التركيز.
#[tauri::command]
fn hotkey_cancel() -> Result<(), String> {
    post_core(link::UI_HOTKEY_CANCEL, 0)
}

/// التركيبة الجديدة من الواجهة: mods في النصف الأعلى وvk في الأسفل كما يتفق مع النواة.
#[tauri::command]
fn hotkey_set(mods: u32, vk: u32) -> Result<(), String> {
    post_core(
        link::UI_HOTKEY_SET,
        (((mods & 0xF) << 16) | (vk & 0xFFFF)) as isize,
    )
}

/// حالة قراءة العربية بعد عودة التركيز للنافذة، فتُخفى شريط التوجيه إن ثُبّتت.
#[tauri::command]
fn arabic_status() -> serde_json::Value {
    json!({
        "arabicOcr": ocr::arabic_available(),
        "tesseract": ocr::tesseract_path().is_some(),
    })
}

/// يفتح PowerShell مرفوعًا ليثبّت حزمة OCR العربية، ونافذته ظاهرة ليرى المستخدم التقدم.
#[tauri::command]
fn install_arabic() -> Result<(), String> {
    let parameters = concat!(
        r#"-NoProfile -Command "Add-WindowsCapability -Online -Name 'Language.OCR~~~ar-SA~0.0.1.0'; "#,
        r#"Read-Host 'Done. Press Enter'""#
    );
    let parameters: Vec<u16> = parameters.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("runas"),
            w!("powershell.exe"),
            PCWSTR(parameters.as_ptr()),
            None,
            SW_SHOWNORMAL,
        )
    };
    // ShellExecuteW يعيد قيمة ≤ 32 عند الفشل، ومنها إلغاء UAC
    let code = result.0 as usize;
    // 5 (SE_ERR_ACCESSDENIED): رفض المستخدم نافذة UAC، فرسالته غير رسالة الفشل
    if code == 5 {
        return Err("cancelled".into());
    }
    if code <= 32 {
        return Err(format!("ShellExecuteW ({code})"));
    }
    Ok(())
}

/// الصفحة تطلب الإظهار بعد أول رسم، فلا تومض نافذة فارغة. بعد الإظهار تطلب النواة
/// آخر نتيجة، فتظهر النتيجة في نافذة شُغّلت للتو (الصفحة سجّلت listen قبل ready).
#[tauri::command]
fn ready(window: WebviewWindow) {
    show(&window);
    let _ = post_core(link::UI_READY, 0);
}

#[tauri::command]
fn capture() -> Result<(), String> {
    post_core(link::UI_CAPTURE, 0)
}

/// صورة من الحافظة: النواة تفكّها ثم تسلك مسار القص نفسه (نسخ، ترجمة، بطاقة).
#[tauri::command]
fn clipboard_read() -> Result<(), String> {
    post_core(link::UI_CLIPBOARD, 0)
}

/// القراءة الدقيقة لآخر صورة محفوظة في النواة؛ الزر يظهر فقط إن كان النموذج متاحًا.
#[tauri::command]
fn ai_read() -> Result<(), String> {
    post_core(link::UI_AI_READ, 0)
}

/// ترجمة نص النافذة في خيط عامل: الشبكة تحجب، فلا نجمّد حلقة أحداث Tauri.
#[tauri::command]
async fn translate_text(text: String, en: bool) -> Result<serde_json::Value, String> {
    let result = tauri::async_runtime::spawn_blocking(move || translate::translate(&text, en))
        .await
        .map_err(|error| error.to_string())?;
    let (translation, source, target) = result?;
    Ok(json!({
        "translation": translation,
        "source": source,
        "target": target,
    }))
}

/// فتح بحث Google في المتصفح الافتراضي؛ قيمة ShellExecuteW ≤ 32 تعني فشل الفتح.
#[tauri::command]
fn search(text: String) -> Result<(), String> {
    let url = translate::search_url(&text).ok_or_else(|| "empty".to_string())?;
    let url: Vec<u16> = url.encode_utf16().chain([0]).collect();
    let result = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(url.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    let code = result.0 as usize;
    if code <= 32 {
        return Err(code.to_string());
    }
    Ok(())
}

#[tauri::command]
fn set_language(window: WebviewWindow, en: bool) -> Result<(), String> {
    link::write_setting("ui", if en { "en" } else { "ar" }).map_err(|error| error.to_string())?;
    let _ = window.set_title(&title(en));
    // النواة تعيد قراءة اللغة لقوائمها وإشعاراتها؛ غيابها لا يمنع تغيير النافذة
    let _ = post_core(link::UI_SETTINGS, 0);
    Ok(())
}

extern "system" fn pipe_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        link::WM_TO_UI => {
            match (wparam.0, main_window()) {
                (link::TO_UI_SHOW, Some(window)) => show(&window),
                (link::TO_UI_HIDE, Some(window)) => hide(&window),
                (link::TO_UI_QUIT, _) => {
                    if let Some(app) = APP.get() {
                        app.exit(0);
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_COPYDATA => {
            let data = unsafe { &*(lparam.0 as *const COPYDATASTRUCT) };
            if data.dwData != link::COPYDATA_EVENT {
                return LRESULT(0);
            }
            let bytes = unsafe {
                std::slice::from_raw_parts(data.lpData as *const u8, data.cbData as usize)
            };
            if let (Ok(event), Some(app)) = (
                serde_json::from_slice::<serde_json::Value>(bytes),
                APP.get(),
            ) {
                let _ = app.emit_to("main", "core", event);
            }
            LRESULT(1)
        }
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

/// نافذة رسائل تستقبل أوامر النواة؛ تُنشأ في خيط Tauri الرئيسي فتعالجها حلقة أحداثه.
fn create_pipe() -> windows::core::Result<HWND> {
    unsafe {
        let instance = GetModuleHandleW(None)?.into();
        let class = WNDCLASSW {
            lpfnWndProc: Some(pipe_proc),
            hInstance: instance,
            lpszClassName: link::PIPE_CLASS,
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(
            Default::default(),
            link::PIPE_CLASS,
            None,
            WINDOW_STYLE::default(),
            0,
            0,
            0,
            0,
            Some(HWND_MESSAGE),
            None,
            Some(instance),
            None,
        )
    }
}

pub fn run() {
    let result = tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            boot,
            history_count,
            clear_history,
            ready,
            capture,
            clipboard_read,
            ai_read,
            hotkey_pause,
            hotkey_cancel,
            hotkey_set,
            translate_text,
            search,
            set_language,
            arabic_status,
            install_arabic,
            autostart_get,
            autostart_set
        ])
        .setup(|app| {
            let _ = APP.set(app.handle().clone());
            let window =
                WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                    .title(title(link::ui_is_english()))
                    .inner_size(850.0, 600.0)
                    .min_inner_size(560.0, 440.0)
                    .visible(false)
                    .build()?;
            let window_for_events = window.clone();
            window.on_window_event(move |event| match event {
                tauri::WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    hide(&window_for_events);
                }
                tauri::WindowEvent::ThemeChanged(theme) => {
                    paint_titlebar(&window_for_events, *theme)
                }
                _ => {}
            });
            if let Ok(theme) = window.theme() {
                paint_titlebar(&window, theme);
            }
            if let Some(hwnd) = hwnd_of(&window) {
                unsafe {
                    // بلا حركة إخفاء: النواة تلتقط الشاشة بعد الإخفاء مباشرة
                    let off: i32 = 1; // BOOL
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_TRANSITIONS_FORCEDISABLED,
                        &off as *const i32 as _,
                        size_of::<i32>() as u32,
                    );
                }
                let _ = post_core(link::UI_MAIN, hwnd.0 as isize);
            }
            let pipe = create_pipe()?;
            let _ = post_core(link::UI_HELLO, pipe.0 as isize);
            Ok(())
        })
        .run(tauri::generate_context!());
    if let Err(error) = result {
        log!("window: {error}");
    }
}
