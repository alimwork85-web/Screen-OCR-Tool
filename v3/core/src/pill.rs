// بطاقة النتيجة العائمة: تظهر قرب المنطقة الملتقطة حين تكون النافذة مخفية، وتؤكد النسخ
// وتتيح الترجمة أو فتح النافذة، ثم تختفي وحدها. الرسم كالطبقة: Direct2D على سطح DirectComposition.

use std::cell::RefCell;
use windows::{
    Foundation::Numerics::{Matrix3x2, Vector2},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            DirectComposition::*,
            DirectWrite::*,
            Dxgi::Common::*,
            Gdi::*,
        },
        System::{LibraryLoader::GetModuleHandleW, Registry::*},
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Error, PCWSTR, Result, w},
};

use crate::overlay::{self, Devices};

/// WM_MOUSELEAVE غير معرّف في وحدة الرسائل التي نستوردها، وقيمته ثابتة في Windows.
const WM_MOUSELEAVE: u32 = 0x02A3;

const FADE_IN: f64 = 0.12;
const FADE_OUT: f64 = 0.18;
const STAY_MS: u32 = 4_000;
const LEAVE_MS: u32 = 2_000;
const TIMER_STAY: usize = 1;
const TIMER_FADE: usize = 2;
const MAX_STATUS: usize = 60;

// كل المقاسات عند 96 DPI ثم تُضرب في DPI الشاشة؛ الأرقام نفسها كما في المواصفة.
const GAP: f32 = 12.0;
const RADIUS: f32 = 10.0;
const PAD_X: f32 = 14.0;
const PAD_Y: f32 = 10.0;
const STATUS_SIZE: f32 = 14.0;
const BUTTON_SIZE: f32 = 13.0;
const BUTTON_PAD_X: f32 = 10.0;
const BUTTON_PAD_Y: f32 = 5.0;
const BUTTON_GAP: f32 = 8.0;
const BORDER: f32 = 1.0;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillKind {
    Ok,
    Error,
}

#[derive(Clone, Copy, Default)]
pub struct PillActions {
    pub translate: bool,
    pub open: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillButton {
    Translate,
    Open,
}

const fn rgb(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

fn rect_f(left: f32, top: f32, right: f32, bottom: f32) -> D2D_RECT_F {
    D2D_RECT_F {
        left,
        top,
        right,
        bottom,
    }
}

#[derive(Clone, Copy)]
struct Theme {
    surface: D2D1_COLOR_F,
    border: D2D1_COLOR_F,
    ink: D2D1_COLOR_F,
    muted: D2D1_COLOR_F,
    ok: D2D1_COLOR_F,
    error: D2D1_COLOR_F,
    hover: D2D1_COLOR_F,
}

const LIGHT: Theme = Theme {
    surface: rgb(0xFF, 0xFF, 0xFF, 1.0),
    border: rgb(0xE1, 0xE1, 0xDD, 1.0),
    ink: rgb(0x0A, 0x0A, 0x0A, 1.0),
    muted: rgb(0x6B, 0x6B, 0x68, 1.0),
    ok: rgb(0x1B, 0x7A, 0x4B, 1.0),
    error: rgb(0xC0, 0x39, 0x2B, 1.0),
    hover: rgb(0xFD, 0xEC, 0xEA, 1.0),
};

const DARK: Theme = Theme {
    surface: rgb(0x14, 0x14, 0x14, 1.0),
    border: rgb(0x2A, 0x2A, 0x2A, 1.0),
    ink: rgb(0xF5, 0xF5, 0xF5, 1.0),
    muted: rgb(0x9A, 0x9A, 0x9A, 1.0),
    ok: rgb(0x5F, 0xBF, 0x8A, 1.0),
    error: rgb(0xF0, 0x77, 0x6A, 1.0),
    hover: rgb(0x2A, 0x15, 0x12, 1.0),
};

/// ألوان v2 من ثيم Windows: 0 في AppsUseLightTheme يعني داكنًا.
fn theme() -> Theme {
    let mut light = 1u32;
    let mut size = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&mut light as *mut u32).cast()),
            Some(&mut size as *mut u32),
        )
    };
    if status == ERROR_SUCCESS && light == 0 {
        DARK
    } else {
        LIGHT
    }
}

struct Label {
    layout: IDWriteTextLayout,
    width: f32,
    height: f32,
}

/// تخطيط سطر واحد بعرضه الطبيعي، فيبدأ النص من الطرف الصحيح في كل اتجاه.
fn label(
    dwrite: &IDWriteFactory,
    text: &str,
    size: f32,
    weight: DWRITE_FONT_WEIGHT,
    rtl: bool,
) -> Result<Label> {
    unsafe {
        let format = dwrite.CreateTextFormat(
            w!("Segoe UI"),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-us"),
        )?;
        if rtl {
            format.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = dwrite.CreateTextLayout(&wide, &format, 4096.0, 4096.0)?;
        let mut metrics = DWRITE_TEXT_METRICS::default();
        layout.GetMetrics(&mut metrics)?;
        layout.SetMaxWidth(metrics.width)?;
        Ok(Label {
            layout,
            width: metrics.width,
            height: metrics.height,
        })
    }
}

struct Button {
    kind: PillButton,
    label: Label,
    rect: D2D_RECT_F,
}

struct Layout {
    width: f32,
    height: f32,
    status: Label,
    status_at: (f32, f32),
    buttons: Vec<Button>,
}

/// يقصّ نص الحالة إلى سطر واحد قصير؛ رسائل الخطأ قد تكون طويلة أو متعددة الأسطر.
pub(crate) fn truncate_status(text: &str, limit: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let limit = limit.max(1);
    if one_line.chars().count() <= limit {
        return one_line;
    }
    let mut short: String = one_line.chars().take(limit - 1).collect();
    short.push('…');
    short
}

/// موضع البطاقة: تحت التحديد ووسطه، وإلا فوقه، ثم داخل مساحة عمل الشاشة دائمًا.
fn place(anchor: RECT, width: i32, height: i32, work: RECT, gap: i32) -> RECT {
    let centered = anchor.left + (anchor.right - anchor.left - width) / 2;
    let max_left = (work.right - width).max(work.left);
    let left = centered.clamp(work.left, max_left);
    let mut top = anchor.bottom + gap;
    if top + height > work.bottom {
        top = anchor.top - gap - height;
    }
    let max_top = (work.bottom - height).max(work.top);
    let top = top.clamp(work.top, max_top);
    RECT {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// مقاس وموضع البطاقة من نصوصها؛ يُعاد الحساب عند update لأن عدد الأزرار أو عرض النص يتغير.
fn layout(
    dwrite: &IDWriteFactory,
    english: bool,
    status: &str,
    actions: PillActions,
    scale: f32,
) -> Result<Layout> {
    let s = scale;
    let status = label(
        dwrite,
        status,
        STATUS_SIZE * s,
        DWRITE_FONT_WEIGHT_NORMAL,
        !english,
    )?;
    let mut labels = Vec::new();
    for (kind, text) in [
        (PillButton::Translate, "Translate"),
        (PillButton::Open, "Open"),
    ] {
        let shown = match (kind, english) {
            (PillButton::Translate, true) => text,
            (PillButton::Translate, false) => "ترجمة",
            (PillButton::Open, true) => text,
            (PillButton::Open, false) => "فتح",
        };
        let enabled = match kind {
            PillButton::Translate => actions.translate,
            PillButton::Open => actions.open,
        };
        if enabled {
            labels.push((
                kind,
                label(
                    dwrite,
                    shown,
                    BUTTON_SIZE * s,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    !english,
                )?,
            ));
        }
    }

    let button_width = |button: &Label| button.width + 2.0 * BUTTON_PAD_X * s;
    let button_height = |button: &Label| button.height + 2.0 * BUTTON_PAD_Y * s;
    let content_height = labels.iter().fold(status.height, |height, (_, text)| {
        height.max(button_height(text))
    });
    let height = content_height + 2.0 * PAD_Y * s;

    let buttons_width: f32 = labels.iter().map(|(_, text)| button_width(text)).sum();
    let gap = GAP * s;
    let buttons_gap = BUTTON_GAP * s * labels.len().saturating_sub(1) as f32;
    let width = 2.0 * PAD_X * s
        + status.width
        + if labels.is_empty() {
            0.0
        } else {
            gap + buttons_width + buttons_gap
        };

    let status_x = if english {
        PAD_X * s
    } else {
        width - PAD_X * s - status.width
    };
    let mut buttons = Vec::with_capacity(labels.len());
    // العربية تُعكس الصف كله: الحالة في اليمين والأزرار إلى يسارها.
    let mut cursor = if english {
        status_x + status.width + gap
    } else {
        status_x - gap
    };
    for (kind, text) in labels {
        let (w, h) = (button_width(&text), button_height(&text));
        let left = if english { cursor } else { cursor - w };
        let top = (height - h) / 2.0;
        buttons.push(Button {
            kind,
            label: text,
            rect: rect_f(left, top, left + w, top + h),
        });
        cursor = if english {
            left + w + BUTTON_GAP * s
        } else {
            left - BUTTON_GAP * s
        };
    }

    Ok(Layout {
        width,
        height,
        status_at: (status_x, (height - status.height) / 2.0),
        status,
        buttons,
    })
}

struct Pill {
    hwnd: HWND,
    devices: Devices,
    target: IDCompositionTarget,
    root: IDCompositionVisual2,
    visual: IDCompositionVisual2,
    effect: IDCompositionEffectGroup,
    surface: IDCompositionSurface,
    anchor: RECT,
    work: RECT,
    scale: f32,
    english: bool,
    kind: PillKind,
    layout: Layout,
    on_click: fn(PillButton),
    hovered: Option<PillButton>,
    tracking: bool,
    fading: bool,
}

thread_local! {
    static PILL: RefCell<Option<Pill>> = const { RefCell::new(None) };
}

fn with_pill(f: impl FnOnce(&mut Pill)) {
    PILL.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut()
            && let Some(pill) = slot.as_mut()
        {
            f(pill);
        }
    });
}

fn on_click() -> Option<fn(PillButton)> {
    PILL.with(|cell| {
        cell.try_borrow()
            .ok()
            .and_then(|slot| slot.as_ref().map(|p| p.on_click))
    })
}

/// يعرض البطاقة أو يستبدل الحالية؛ الأخطاء تُسجّل فقط فلا تُعطّل تأكيد النسخ.
pub fn show(
    anchor: RECT,
    english: bool,
    status: &str,
    kind: PillKind,
    actions: PillActions,
    on_click: fn(PillButton),
) {
    close();
    if let Err(error) = create(anchor, english, status, kind, actions, on_click) {
        log!("pill: {error}");
    }
}

/// يغيّر نص البطاقة في مكانها ويعيد مؤقت الأربع ثواني؛ لا يفعل شيئًا إن كانت أُغلقت.
pub fn update(status: &str, kind: PillKind, actions: PillActions) {
    with_pill(|pill| {
        if let Err(error) = pill.update(status, kind, actions) {
            log!("pill update: {error}");
        }
    });
}

/// مكوّنات شجرة المرئيات قبل تجميعها في البطاقة؛ فشل أي منها لا يترك نافذة معلّقة.
struct Parts {
    surface: IDCompositionSurface,
    root: IDCompositionVisual2,
    visual: IDCompositionVisual2,
    effect: IDCompositionEffectGroup,
    target: IDCompositionTarget,
}

fn setup(devices: &Devices, hwnd: HWND, width: i32, height: i32) -> Result<Parts> {
    unsafe {
        let surface = devices.dcomp.CreateSurface(
            width as u32,
            height as u32,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        let root = devices.dcomp.CreateVisual()?;
        let visual = devices.dcomp.CreateVisual()?;
        visual.SetContent(&surface)?;
        root.AddVisual(&visual, false, None)?;
        // الشفافية على مجموعة تأثير كما في الطبقة: Visual2 نفسه لا يملك خاصية opacity.
        let effect = devices.dcomp.CreateEffectGroup()?;
        visual.SetEffect(&effect)?;
        let target = devices.dcomp.CreateTargetForHwnd(hwnd, true)?;
        target.SetRoot(&root)?;
        Ok(Parts {
            surface,
            root,
            visual,
            effect,
            target,
        })
    }
}

fn create(
    anchor: RECT,
    english: bool,
    status: &str,
    kind: PillKind,
    actions: PillActions,
    on_click: fn(PillButton),
) -> Result<()> {
    let devices = overlay::devices()?;
    let (work, scale) = monitor(anchor)?;
    let status = truncate_status(status, MAX_STATUS);
    let layout = layout(&devices.dwrite, english, &status, actions, scale)?;
    let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
    let gap = (GAP * scale).round() as i32;
    let rect = place(anchor, width, height, work, gap);

    let class = register_class();
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            class,
            w!("OCR"),
            WS_POPUP,
            rect.left,
            rect.top,
            width,
            height,
            None,
            None,
            None,
            None,
        )?
    };

    let parts = setup(&devices, hwnd, width, height).inspect_err(|_| unsafe {
        // فشل الإعداد بعد إنشاء النافذة: لا نتركها بلا تفكيك.
        let _ = DestroyWindow(hwnd);
    })?;

    let pill = Pill {
        hwnd,
        devices,
        target: parts.target,
        root: parts.root,
        visual: parts.visual,
        effect: parts.effect,
        surface: parts.surface,
        anchor,
        work,
        scale,
        english,
        kind,
        layout,
        on_click,
        hovered: None,
        tracking: false,
        fading: false,
    };
    let result = pill.draw().and_then(|()| pill.fade_in());
    if let Err(error) = result {
        teardown(pill);
        return Err(error);
    }
    PILL.with(|cell| *cell.borrow_mut() = Some(pill));
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        SetTimer(Some(hwnd), TIMER_STAY, STAY_MS, None);
    }
    Ok(())
}

/// تفكيك شجرة المرئيات صراحة كما في الطبقة، ثم إعادة ذاكرة التعريف للاستخدام القادم.
fn teardown(pill: Pill) {
    unsafe {
        let _ = KillTimer(Some(pill.hwnd), TIMER_STAY);
        let _ = KillTimer(Some(pill.hwnd), TIMER_FADE);
        let _ = pill.target.SetRoot(None);
        let _ = pill.root.RemoveAllVisuals();
        let _ = pill.visual.SetContent(None);
        let _ = pill.visual.SetEffect(None);
        let _ = pill.devices.dcomp.Commit();
        let _ = DestroyWindow(pill.hwnd);
    }
    drop(pill);
    overlay::trim();
}

/// إغلاق البطاقة إن كانت ظاهرة.
pub fn close() {
    let Some(pill) = PILL.with(|cell| cell.try_borrow_mut().ok().and_then(|mut slot| slot.take()))
    else {
        return;
    };
    teardown(pill);
}

impl Pill {
    fn fade_in(&self) -> Result<()> {
        let t = FADE_IN as f32;
        unsafe {
            let fade = self.devices.dcomp.CreateAnimation()?;
            // تباطؤ في النهاية: 1 - (1 - t/T)^3 كما في الطبقة
            fade.AddCubic(0.0, 0.0, 3.0 / t, -3.0 / (t * t), 1.0 / (t * t * t))?;
            fade.End(FADE_IN, 1.0)?;
            self.effect.SetOpacity(&fade)?;
            self.devices.dcomp.Commit()?;
        }
        Ok(())
    }

    fn fade_out(&self) -> Result<()> {
        let t = FADE_OUT as f32;
        unsafe {
            let fade = self.devices.dcomp.CreateAnimation()?;
            fade.AddCubic(0.0, 1.0, -3.0 / t, 3.0 / (t * t), -1.0 / (t * t * t))?;
            fade.End(FADE_OUT, 0.0)?;
            self.effect.SetOpacity(&fade)?;
            self.devices.dcomp.Commit()?;
        }
        Ok(())
    }

    fn update(&mut self, status: &str, kind: PillKind, actions: PillActions) -> Result<()> {
        let status = truncate_status(status, MAX_STATUS);
        let layout = layout(
            &self.devices.dwrite,
            self.english,
            &status,
            actions,
            self.scale,
        )?;
        let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
        let old = unsafe {
            let mut rect = RECT::default();
            let _ = GetWindowRect(self.hwnd, &mut rect);
            rect
        };
        let resized = (old.right - old.left) != width || (old.bottom - old.top) != height;
        self.layout = layout;
        self.kind = kind;
        self.hovered = None;
        if resized {
            let surface = unsafe {
                let surface = self.devices.dcomp.CreateSurface(
                    width as u32,
                    height as u32,
                    DXGI_FORMAT_B8G8R8A8_UNORM,
                    DXGI_ALPHA_MODE_PREMULTIPLIED,
                )?;
                self.visual.SetContent(&surface)?;
                surface
            };
            self.surface = surface;
            let gap = (GAP * self.scale).round() as i32;
            let rect = place(self.anchor, width, height, self.work, gap);
            unsafe {
                let _ = SetWindowPos(
                    self.hwnd,
                    None,
                    rect.left,
                    rect.top,
                    width,
                    height,
                    SWP_NOACTIVATE | SWP_NOZORDER,
                );
            }
        }
        // إن جاء التحديث أثناء التلاشي نُعيد الظهور بدل أن يختفي تحت النص الجديد.
        unsafe {
            if self.fading {
                let _ = self.effect.SetOpacity2(1.0);
            }
        }
        self.fading = false;
        self.redraw();
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_FADE);
            SetTimer(Some(self.hwnd), TIMER_STAY, STAY_MS, None);
        }
        Ok(())
    }

    fn redraw(&self) {
        let result = self
            .draw()
            .and_then(|()| unsafe { self.devices.dcomp.Commit() });
        if let Err(error) = result {
            log!("pill draw: {error}");
        }
    }

    fn draw(&self) -> Result<()> {
        unsafe {
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = self.surface.BeginDraw(None, &mut at)?;
            let result = self.draw_card(&dc, at);
            let ended = self.surface.EndDraw();
            result.and(ended)
        }
    }

    fn draw_card(&self, dc: &ID2D1DeviceContext, at: POINT) -> Result<()> {
        unsafe {
            dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
            dc.Clear(Some(&D2D1_COLOR_F::default()));
            let theme = theme();
            let s = self.scale;
            let (width, height) = (self.layout.width, self.layout.height);
            let card = rect_f(
                BORDER * s / 2.0,
                BORDER * s / 2.0,
                width - BORDER * s / 2.0,
                height - BORDER * s / 2.0,
            );
            let rounded = D2D1_ROUNDED_RECT {
                rect: card,
                radiusX: RADIUS * s,
                radiusY: RADIUS * s,
            };
            dc.FillRoundedRectangle(&rounded, &dc.CreateSolidColorBrush(&theme.surface, None)?);
            dc.DrawRoundedRectangle(
                &rounded,
                &dc.CreateSolidColorBrush(&theme.border, None)?,
                BORDER * s,
                None,
            );

            let status = match self.kind {
                PillKind::Ok => theme.ok,
                PillKind::Error => theme.error,
            };
            dc.DrawTextLayout(
                Vector2 {
                    x: self.layout.status_at.0,
                    y: self.layout.status_at.1,
                },
                &self.layout.status.layout,
                &dc.CreateSolidColorBrush(&status, None)?,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            for button in &self.layout.buttons {
                let hovered = self.hovered == Some(button.kind);
                let rounded = D2D1_ROUNDED_RECT {
                    rect: button.rect,
                    radiusX: 6.0 * s,
                    radiusY: 6.0 * s,
                };
                if hovered {
                    dc.FillRoundedRectangle(
                        &rounded,
                        &dc.CreateSolidColorBrush(&theme.hover, None)?,
                    );
                }
                dc.DrawRoundedRectangle(
                    &rounded,
                    &dc.CreateSolidColorBrush(&theme.border, None)?,
                    BORDER * s,
                    None,
                );
                let ink = if hovered { theme.ink } else { theme.muted };
                dc.DrawTextLayout(
                    Vector2 {
                        x: button.rect.left + BUTTON_PAD_X * s,
                        y: button.rect.top + BUTTON_PAD_Y * s,
                    },
                    &button.label.layout,
                    &dc.CreateSolidColorBrush(&ink, None)?,
                    D2D1_DRAW_TEXT_OPTIONS_NONE,
                );
            }
            Ok(())
        }
    }

    fn pause(&mut self) {
        if !self.fading {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_STAY);
            }
        }
    }

    fn leave(&mut self) {
        self.tracking = false;
        let changed = self.hovered.take().is_some();
        if changed {
            self.redraw();
        }
        if !self.fading {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_STAY);
                SetTimer(Some(self.hwnd), TIMER_STAY, LEAVE_MS, None);
            }
        }
    }
}

fn monitor(anchor: RECT) -> Result<(RECT, f32)> {
    unsafe {
        let monitor = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut info).as_bool() {
            return Err(Error::empty());
        }
        let (mut dpi, mut _dpi_y) = (96u32, 96u32);
        let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut _dpi_y);
        Ok((info.rcWork, dpi as f32 / 96.0))
    }
}

fn register_class() -> PCWSTR {
    let name = w!("OcrToolV3Pill");
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(pill_proc),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&class); // التسجيل الثاني يفشل بلا ضرر
    }
    name
}

fn client_point(lparam: LPARAM) -> POINT {
    POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    }
}

fn point_in(rect: D2D_RECT_F, point: POINT) -> bool {
    let (x, y) = (point.x as f32, point.y as f32);
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

extern "system" fn pill_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        // النقر لا يسحب التركيز من برنامج المستخدم.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let point = client_point(lparam);
            with_pill(|pill| {
                pill.pause();
                if !pill.tracking {
                    pill.tracking = true;
                    let mut track = TRACKMOUSEEVENT {
                        cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    unsafe {
                        let _ = TrackMouseEvent(&mut track);
                    }
                }
                let hovered = pill
                    .layout
                    .buttons
                    .iter()
                    .find(|button| point_in(button.rect, point))
                    .map(|button| button.kind);
                if hovered != pill.hovered {
                    pill.hovered = hovered;
                    pill.redraw();
                }
            });
            LRESULT(0)
        }
        WM_MOUSELEAVE => {
            with_pill(|pill| pill.leave());
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let point = client_point(lparam);
            let mut clicked = None;
            with_pill(|pill| {
                clicked = pill
                    .layout
                    .buttons
                    .iter()
                    .find(|button| point_in(button.rect, point))
                    .map(|button| button.kind);
            });
            if let Some(button) = clicked
                && let Some(callback) = on_click()
            {
                callback(button);
            }
            LRESULT(0)
        }
        WM_TIMER => {
            match wparam.0 {
                TIMER_STAY => {
                    let mut fade = false;
                    with_pill(|pill| {
                        if pill.tracking {
                            // الفأرة داخل البطاقة: المؤقت توقّف فعليًا، فلا نُخفي ما يقرؤه المستخدم.
                            unsafe {
                                SetTimer(Some(hwnd), TIMER_STAY, LEAVE_MS, None);
                            }
                        } else if !pill.fading {
                            pill.fading = true;
                            if let Err(error) = pill.fade_out() {
                                log!("pill fade: {error}");
                            }
                            fade = true;
                        }
                    });
                    if fade
                        && unsafe {
                            SetTimer(Some(hwnd), TIMER_FADE, (FADE_OUT * 1000.0) as u32, None)
                        } == 0
                    {
                        // بلا مؤقت إغلاق تبقى البطاقة شفافة تمامًا، فنغلقها فورًا.
                        close();
                    }
                }
                TIMER_FADE => close(),
                _ => {}
            }
            LRESULT(0)
        }
        // البطاقة تُحسب لشاشة واحدة عند ظهورها، فلا نأخذ مقاسًا جديدًا من Windows.
        WM_DPICHANGED => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work() -> RECT {
        RECT {
            left: -1920,
            top: -40,
            right: 0,
            bottom: 1040,
        }
    }

    #[test]
    fn placement_centers_below_selection() {
        let anchor = RECT {
            left: -1000,
            top: 100,
            right: -800,
            bottom: 300,
        };
        let card = place(anchor, 300, 64, work(), 12);
        assert_eq!((card.left, card.top), (-1050, 312));
        assert_eq!((card.right, card.bottom), (-750, 376));
    }

    #[test]
    fn placement_flips_above_near_bottom() {
        let anchor = RECT {
            left: -400,
            top: 900,
            right: -200,
            bottom: 1000,
        };
        let card = place(anchor, 300, 64, work(), 12);
        assert_eq!(card.top, 900 - 12 - 64);
        assert_eq!(card.bottom, 900 - 12);
    }

    #[test]
    fn placement_clamps_inside_negative_origin_work_area() {
        // يسار: التحديد عند حد الشاشة اليسرى أصلها سالب
        let left = place(
            RECT {
                left: -1920,
                top: 100,
                right: -1900,
                bottom: 120,
            },
            300,
            64,
            work(),
            12,
        );
        assert_eq!(left.left, -1920);
        // يمين: البطاقة لا تتجاوز الحافة اليمنى
        let right = place(
            RECT {
                left: -60,
                top: 100,
                right: 0,
                bottom: 120,
            },
            300,
            64,
            work(),
            12,
        );
        assert_eq!(right.right, 0);
        // أعلى: لا موضع تحت التحديد ولا فوقه داخل المساحة، فتُثبَّت على الحافة
        let short = RECT {
            left: -1920,
            top: -40,
            right: 0,
            bottom: 150,
        };
        let top = place(
            RECT {
                left: -400,
                top: 10,
                right: -200,
                bottom: 100,
            },
            300,
            64,
            short,
            12,
        );
        assert_eq!(top.top, -40);
    }

    #[test]
    fn status_truncation_keeps_one_short_line() {
        let long = "x".repeat(100);
        let short = truncate_status(&long, MAX_STATUS);
        assert_eq!(short.chars().count(), MAX_STATUS);
        assert!(short.ends_with('…'));
        assert_eq!(truncate_status("  Copied \n", MAX_STATUS), "Copied");
        assert_eq!(truncate_status("تم النسخ", MAX_STATUS), "تم النسخ");
        assert_eq!(truncate_status("abcd", 3), "ab…");
        assert_eq!(truncate_status("abc", 3), "abc");
    }
}
