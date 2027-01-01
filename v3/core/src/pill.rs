// بطاقة النتيجة العائمة: تظهر قرب المنطقة الملتقطة حين تكون النافذة مخفية، وتؤكد النسخ
// وتتيح الترجمة أو فتح النافذة، ثم تختفي وحدها. الرسم كالطبقة: Direct2D على سطح DirectComposition.

use std::{cell::RefCell, time::Instant};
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

use crate::overlay::{self, Devices, EASE_OUT, curve};

/// WM_MOUSELEAVE غير معرّف في وحدة الرسائل التي نستوردها، وقيمته ثابتة في Windows.
const WM_MOUSELEAVE: u32 = 0x02A3;

const FADE_IN: f64 = 0.16;
const FADE_OUT: f64 = 0.18;
const SLIDE: f64 = 0.28; // انزلاق الدخول وتغيّر الحجم والموضع عند update
const CHECK_DELAY: f64 = 0.14;
const CHECK_DRAW: f64 = 0.24;
const STAY_MS: u32 = 4_000;
const LEAVE_MS: u32 = 2_000;
const TIMER_STAY: usize = 1;
const TIMER_FADE: usize = 2;
const TIMER_ENTER: usize = 3;
const TIMER_SETTLE: usize = 4;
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
const CHECK: f32 = 14.0;
const CHECK_GAP: f32 = 7.0;
const SLIDE_FROM: f32 = 22.0; // مسافة الدخول من جهة التحديد
const MARGIN: f32 = 40.0; // هامش النافذة الشفاف فوق البطاقة وتحتها، يتسع للانزلاق

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillKind {
    Ok,
    Error,
}

#[derive(Clone, Copy, Default)]
pub struct PillActions {
    pub table: bool,
    pub translate: bool,
    pub open: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PillButton {
    Table,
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
    check: Option<(f32, f32)>,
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
    kind: PillKind,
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
        (PillButton::Table, "Table"),
        (PillButton::Translate, "Translate"),
        (PillButton::Open, "Open"),
    ] {
        let shown = match (kind, english) {
            (PillButton::Table, true) => text,
            (PillButton::Table, false) => "جدول",
            (PillButton::Translate, true) => text,
            (PillButton::Translate, false) => "ترجمة",
            (PillButton::Open, true) => text,
            (PillButton::Open, false) => "فتح",
        };
        let enabled = match kind {
            PillButton::Table => actions.table,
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
    // علامة الصح قبل النص في اتجاه القراءة، للنجاح فقط
    let check = kind == PillKind::Ok;
    let check_width = if check { (CHECK + CHECK_GAP) * s } else { 0.0 };
    let width = 2.0 * PAD_X * s
        + check_width
        + status.width
        + if labels.is_empty() {
            0.0
        } else {
            gap + buttons_width + buttons_gap
        };

    let status_x = if english {
        PAD_X * s + check_width
    } else {
        width - PAD_X * s - check_width - status.width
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
        check: check.then(|| {
            let x = if english {
                PAD_X * s
            } else {
                width - (PAD_X + CHECK) * s
            };
            (x, (height - CHECK * s) / 2.0)
        }),
        status,
        buttons,
    })
}

/// محتوى البطاقة (النص والأزرار) على سطح معتم بلون البطاقة، فيظهر الجديد فوق القديم بلا شفافية بينهما.
struct Face {
    surface: IDCompositionSurface,
    visual: IDCompositionVisual2,
    check: Option<IDCompositionVisual2>,
    shift: f32, // العربية: المحتوى محاذٍ لحافة السطح اليمنى حين يكون السطح أعرض من البطاقة
}

/// لوح البطاقة: حدّ ثم داخل مقصوصان بزوايا مدوّرة، والمركِّب يحرّك حوافهما فيتغير الحجم بلا إعادة رسم.
struct Plate {
    border: IDCompositionVisual2,
    fill: IDCompositionVisual2,
    inner: IDCompositionVisual2,
    content: IDCompositionVisual2,
}

struct Pill {
    hwnd: HWND,
    devices: Devices,
    target: IDCompositionTarget,
    root: IDCompositionVisual2,
    card: IDCompositionVisual2,
    effect: IDCompositionEffectGroup,
    plate: Plate,
    face: Face,
    theme: Theme,
    canvas: RECT, // النافذة كلها بإحداثيات الشاشة؛ البطاقة جزء منها والباقي شفاف يعبره النقر
    from: D2D_RECT_F, // البطاقة قبل آخر تغيّر وبعده، بإحداثيات النافذة
    to: D2D_RECT_F,
    moved: Instant,
    slide: f32, // إزاحة الدخول والخروج: سالبة إن كان التحديد فوق البطاقة
    anchor: RECT,
    work: RECT,
    scale: f32,
    english: bool,
    kind: PillKind,
    layout: Layout,
    on_click: fn(PillButton),
    hovered: Option<PillButton>,
    tracking: bool,
    fading: Option<Instant>,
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

/// تقدّم EASE_OUT بعد مضيّ وقت، لنعرف أين وصلت حركة يشغّلها المركِّب إن قوطعت.
fn progress(since: Instant, seconds: f64) -> f32 {
    let left = 1.0 - (since.elapsed().as_secs_f64() / seconds).min(1.0) as f32;
    1.0 - left * left * left
}

fn mix(from: D2D_RECT_F, to: D2D_RECT_F, p: f32) -> D2D_RECT_F {
    rect_f(
        from.left + (to.left - from.left) * p,
        from.top + (to.top - from.top) * p,
        from.right + (to.right - from.right) * p,
        from.bottom + (to.bottom - from.bottom) * p,
    )
}

/// البطاقة بإحداثيات النافذة، بمقاسها الكسري كما حُسب.
fn card_rect(rect: RECT, canvas: RECT, layout: &Layout) -> D2D_RECT_F {
    let (left, top) = (
        (rect.left - canvas.left) as f32,
        (rect.top - canvas.top) as f32,
    );
    rect_f(left, top, left + layout.width, top + layout.height)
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
    let layout = layout(&devices.dwrite, english, &status, kind, actions, scale)?;
    let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
    let gap = (GAP * scale).round() as i32;
    let rect = place(anchor, width, height, work, gap);
    // النافذة ثابتة بعرض مساحة العمل: لو تغيّر موضعها مع الحركة لقفزت البطاقة إطارًا بين DWM والمركِّب
    let margin = (MARGIN * scale) as i32;
    let canvas = RECT {
        left: work.left,
        top: rect.top - margin,
        right: work.right,
        bottom: rect.bottom + margin,
    };
    let slide = SLIDE_FROM * scale * if rect.bottom <= anchor.top { 1.0 } else { -1.0 };
    let theme = theme();
    let to = card_rect(rect, canvas, &layout);

    unsafe {
        let root = devices.dcomp.CreateVisual()?;
        let card = devices.dcomp.CreateVisual()?;
        // الشفافية على مجموعة تأثير كما في الطبقة: Visual2 نفسه لا يملك خاصية opacity.
        let effect = devices.dcomp.CreateEffectGroup()?;
        card.SetEffect(&effect)?;
        root.AddVisual(&card, false, None)?;
        let plate = Plate {
            border: devices.dcomp.CreateVisual()?,
            fill: devices.dcomp.CreateVisual()?,
            inner: devices.dcomp.CreateVisual()?,
            content: devices.dcomp.CreateVisual()?,
        };
        plate.border.AddVisual(&plate.fill, false, None)?;
        plate.inner.AddVisual(&plate.content, false, None)?;
        card.AddVisual(&plate.border, false, None)?;
        card.AddVisual(&plate.inner, false, None)?;
        for visual in [&plate.border, &plate.inner] {
            visual.SetBorderMode(DCOMPOSITION_BORDER_MODE_SOFT)?;
        }
        let face = face(&devices.dcomp, &layout, to, english, scale)?;
        plate.content.AddVisual(&face.visual, false, None)?;

        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP,
            register_class(),
            w!("OCR"),
            WS_POPUP,
            canvas.left,
            canvas.top,
            canvas.right - canvas.left,
            canvas.bottom - canvas.top,
            None,
            None,
            None,
            None,
        )?;
        let target = devices
            .dcomp
            .CreateTargetForHwnd(hwnd, true)
            .and_then(|target| target.SetRoot(&root).map(|()| target))
            .inspect_err(|_| {
                // فشل الإعداد بعد إنشاء النافذة: لا نتركها بلا تفكيك.
                let _ = DestroyWindow(hwnd);
            })?;
        let pill = Pill {
            hwnd,
            devices,
            target,
            root,
            card,
            effect,
            plate,
            face,
            theme,
            canvas,
            from: to,
            to,
            moved: Instant::now(),
            slide,
            anchor,
            work,
            scale,
            english,
            kind,
            layout,
            on_click,
            hovered: None,
            tracking: false,
            fading: None,
        };
        if let Err(error) = pill.draw().and_then(|()| pill.shape()) {
            teardown(pill);
            return Err(error);
        }
        PILL.with(|cell| *cell.borrow_mut() = Some(pill));
        // القراءة قد تسبق الخط الضوئي؛ البطاقة تخرج حين يصل آخر التحديد
        let delay = overlay::card_delay();
        if delay == 0 || SetTimer(Some(hwnd), TIMER_ENTER, delay, None) == 0 {
            with_pill(|pill| pill.enter());
        }
    }
    Ok(())
}

/// سطح المحتوى يغطي البطاقة قبل التغيّر وبعده، فلا يظهر المحتوى القديم من جانب الجديد أثناءه.
fn face(
    dcomp: &IDCompositionDesktopDevice,
    layout: &Layout,
    from: D2D_RECT_F,
    english: bool,
    scale: f32,
) -> Result<Face> {
    let width = layout.width.max(from.right - from.left).ceil();
    let height = layout.height.max(from.bottom - from.top).ceil();
    let shift = if english { 0.0 } else { width - layout.width };
    unsafe {
        let surface = dcomp.CreateSurface(
            width as u32,
            height as u32,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        let visual = dcomp.CreateVisual()?;
        visual.SetContent(&surface)?;
        // المحتوى معلّق بالحافة التي يبدأ منها النص: اليسرى بالإنجليزية واليمنى بالعربية
        visual.SetOffsetX2(if english { 0.0 } else { -width })?;
        let check = match layout.check {
            Some((x, y)) => {
                let check = dcomp.CreateVisual()?;
                check.SetOffsetX2(x + shift)?;
                check.SetOffsetY2(y)?;
                let side = CHECK * scale;
                let clip = dcomp.CreateRectangleClip()?;
                clip.SetTop2(0.0)?;
                clip.SetBottom2(side)?;
                clip.SetLeft2(0.0)?;
                clip.SetRight2(0.0)?;
                check.SetClip(&clip)?;
                visual.AddVisual(&check, false, None)?;
                Some(check)
            }
            None => None,
        };
        Ok(Face {
            surface,
            visual,
            check,
            shift,
        })
    }
}

/// تفكيك شجرة المرئيات صراحة كما في الطبقة، ثم إعادة ذاكرة التعريف للاستخدام القادم.
fn teardown(pill: Pill) {
    unsafe {
        let _ = KillTimer(Some(pill.hwnd), TIMER_STAY);
        let _ = KillTimer(Some(pill.hwnd), TIMER_FADE);
        let _ = KillTimer(Some(pill.hwnd), TIMER_ENTER);
        let _ = KillTimer(Some(pill.hwnd), TIMER_SETTLE);
        let _ = pill.target.SetRoot(None);
        let _ = pill.root.RemoveAllVisuals();
        let _ = pill.card.RemoveAllVisuals();
        let _ = pill.card.SetEffect(None);
        let _ = pill.plate.fill.SetContent(None);
        let _ = pill.plate.content.RemoveAllVisuals();
        let _ = pill.face.visual.SetContent(None);
        if let Some(check) = &pill.face.check {
            let _ = check.SetContent(None);
        }
        let _ = pill.devices.dcomp.Commit();
        let _ = DestroyWindow(pill.hwnd);
    }
    drop(pill);
    overlay::trim();
}

/// إغلاق فوري (قبل التقاط جديد)، ويخبر هل كانت بطاقة تُغلق.
pub fn close() -> bool {
    let Some(pill) = PILL.with(|cell| cell.try_borrow_mut().ok().and_then(|mut slot| slot.take()))
    else {
        return false;
    };
    teardown(pill);
    true
}

/// خروج بالحركة نفسها التي تنهي مدة البقاء.
pub fn dismiss() {
    let mut armed = true;
    with_pill(|pill| armed = pill.fade_out());
    if !armed {
        // بلا مؤقت إغلاق تبقى البطاقة شفافة تمامًا، فنغلقها فورًا.
        close();
    }
}

impl Pill {
    fn dcomp(&self) -> &IDCompositionDesktopDevice {
        &self.devices.dcomp
    }

    /// حدود النافذة الفعلية للرسم والنقر معًا: البطاقة وحدها، فيعبر النقر حولها.
    /// أثناء الحركة تتسع لمسارها كي لا يُقص طرفها، ثم يعيدها TIMER_SETTLE.
    fn bound(&self, moving: bool) {
        let (from, to) = (self.from, self.to);
        let mut area = to;
        if moving {
            area = rect_f(
                from.left.min(to.left),
                from.top.min(to.top) + self.slide.min(0.0),
                from.right.max(to.right),
                from.bottom.max(to.bottom) + self.slide.max(0.0),
            );
        }
        unsafe {
            let region = CreateRectRgn(
                area.left.floor() as i32,
                area.top.floor() as i32,
                area.right.ceil() as i32,
                area.bottom.ceil() as i32,
            );
            SetWindowRgn(self.hwnd, Some(region), false);
            if moving {
                let ms = (SLIDE * 1000.0) as u32 + 20;
                SetTimer(Some(self.hwnd), TIMER_SETTLE, ms, None);
            } else {
                let _ = KillTimer(Some(self.hwnd), TIMER_SETTLE);
            }
        }
    }

    /// يحرّك اللوح من from إلى to: الحدّ والداخل بزواياهما، والمحتوى مع حافته.
    fn shape(&self) -> Result<()> {
        let (from, to, dcomp) = (self.from, self.to, self.dcomp());
        let border = BORDER * self.scale;
        unsafe {
            let (left, top) = (from.left.min(to.left), from.top.min(to.top));
            let size = (
                (from.right.max(to.right) - left).ceil() as u32,
                (from.bottom.max(to.bottom) - top).ceil() as u32,
            );
            let surface = dcomp.CreateSurface(
                size.0,
                size.1,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut at)?;
            dc.Clear(Some(&self.theme.border));
            surface.EndDraw()?;
            self.plate.fill.SetContent(&surface)?;
            self.plate.fill.SetOffsetX2(left)?;
            self.plate.fill.SetOffsetY2(top)?;

            let run = |a: f32, b: f32| curve(dcomp, (a, b), 0.0, SLIDE, EASE_OUT);
            for (visual, inset) in [(&self.plate.border, 0.0), (&self.plate.inner, border)] {
                let clip = dcomp.CreateRectangleClip()?;
                clip.SetLeft(&run(from.left + inset, to.left + inset)?)?;
                clip.SetTop(&run(from.top + inset, to.top + inset)?)?;
                clip.SetRight(&run(from.right - inset, to.right - inset)?)?;
                clip.SetBottom(&run(from.bottom - inset, to.bottom - inset)?)?;
                let radius = RADIUS * self.scale - inset;
                clip.SetTopLeftRadiusX2(radius)?;
                clip.SetTopLeftRadiusY2(radius)?;
                clip.SetTopRightRadiusX2(radius)?;
                clip.SetTopRightRadiusY2(radius)?;
                clip.SetBottomLeftRadiusX2(radius)?;
                clip.SetBottomLeftRadiusY2(radius)?;
                clip.SetBottomRightRadiusX2(radius)?;
                clip.SetBottomRightRadiusY2(radius)?;
                visual.SetClip(&clip)?;
            }
            let (start, end) = if self.english {
                (from.left, to.left)
            } else {
                (from.right, to.right)
            };
            self.plate.content.SetOffsetX(&run(start, end)?)?;
            self.plate.content.SetOffsetY(&run(from.top, to.top)?)
        }
    }

    /// يرسم المركِّب علامة الصح بكشفها من اليسار إلى اليمين، وهو اتجاه كتابتها.
    fn draw_check(&self, delay: f64) -> Result<()> {
        let Some(check) = &self.face.check else {
            return Ok(());
        };
        let (dcomp, side) = (self.dcomp(), CHECK * self.scale);
        unsafe {
            let clip = dcomp.CreateRectangleClip()?;
            clip.SetTop2(0.0)?;
            clip.SetBottom2(side)?;
            clip.SetLeft2(0.0)?;
            clip.SetRight(&curve(dcomp, (0.0, side), delay, CHECK_DRAW, EASE_OUT)?)?;
            check.SetClip(&clip)
        }
    }

    /// تخرج البطاقة من جهة التحديد إلى موضعها، وتبدأ مدة بقائها.
    fn enter(&mut self) {
        self.bound(true);
        let result: Result<()> = (|| unsafe {
            let dcomp = self.dcomp();
            self.card
                .SetOffsetY(&curve(dcomp, (self.slide, 0.0), 0.0, SLIDE, EASE_OUT)?)?;
            self.effect
                .SetOpacity(&curve(dcomp, (0.0, 1.0), 0.0, FADE_IN, EASE_OUT)?)?;
            self.draw_check(CHECK_DELAY)?;
            dcomp.Commit()
        })();
        if let Err(error) = result {
            log!("pill enter: {error}");
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_ENTER);
            let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
            SetTimer(Some(self.hwnd), TIMER_STAY, STAY_MS, None);
        }
    }

    /// تعود نحو التحديد وهي تخفت؛ false إن تعذّر مؤقت الإغلاق.
    fn fade_out(&mut self) -> bool {
        if self.fading.is_some() {
            return true;
        }
        self.fading = Some(Instant::now());
        self.bound(true);
        let result: Result<()> = (|| unsafe {
            let dcomp = self.dcomp();
            self.effect
                .SetOpacity(&curve(dcomp, (1.0, 0.0), 0.0, FADE_OUT, EASE_OUT)?)?;
            let end = self.slide / 2.0;
            self.card
                .SetOffsetY(&curve(dcomp, (0.0, end), 0.0, FADE_OUT, EASE_OUT)?)?;
            dcomp.Commit()
        })();
        if let Err(error) = result {
            log!("pill fade: {error}");
        }
        unsafe {
            let _ = KillTimer(Some(self.hwnd), TIMER_STAY);
            SetTimer(
                Some(self.hwnd),
                TIMER_FADE,
                (FADE_OUT * 1000.0) as u32,
                None,
            ) != 0
        }
    }

    fn update(&mut self, status: &str, kind: PillKind, actions: PillActions) -> Result<()> {
        let status = truncate_status(status, MAX_STATUS);
        let layout = layout(
            &self.devices.dwrite,
            self.english,
            &status,
            kind,
            actions,
            self.scale,
        )?;
        let (width, height) = (layout.width.ceil() as i32, layout.height.ceil() as i32);
        let gap = (GAP * self.scale).round() as i32;
        let mut rect = place(self.anchor, width, height, self.work, gap);
        // النافذة لا تتحرك، فتبقى البطاقة في الجهة نفسها من التحديد
        rect.top = rect.top.clamp(
            self.canvas.top,
            (self.canvas.bottom - height).max(self.canvas.top),
        );
        // قد يصل التحديث أثناء تغيّر سابق، فنبدأ من حيث وصل لا من نهايته
        let from = mix(self.from, self.to, progress(self.moved, SLIDE));
        let face = face(self.dcomp(), &layout, from, self.english, self.scale)?;
        let old = std::mem::replace(&mut self.face, face);
        self.from = from;
        self.to = card_rect(rect, self.canvas, &layout);
        self.moved = Instant::now();
        self.layout = layout;
        self.kind = kind;
        self.hovered = None;
        self.theme = theme();
        self.draw()?;
        unsafe {
            let content = &self.plate.content;
            // يبقى القديم وحده تحت الجديد حتى يغطيه؛ ما قبله لم يعد يظهر
            content.RemoveAllVisuals()?;
            content.AddVisual(&old.visual, false, None)?;
            content.AddVisual(&self.face.visual, false, None)?;
            let dcomp = &self.devices.dcomp;
            let effect = dcomp.CreateEffectGroup()?;
            effect.SetOpacity(&curve(dcomp, (0.0, 1.0), 0.0, FADE_OUT, EASE_OUT)?)?;
            self.face.visual.SetEffect(&effect)?;
            self.bound(true);
            self.shape()?;
            self.draw_check(CHECK_DELAY)?;
            // إن جاء التحديث أثناء التلاشي نُعيد الظهور من حيث وصل بدل أن تختفي تحت النص الجديد.
            if let Some(since) = self.fading.take() {
                let p = progress(since, FADE_OUT);
                let _ = KillTimer(Some(self.hwnd), TIMER_FADE);
                self.effect
                    .SetOpacity(&curve(dcomp, (1.0 - p, 1.0), 0.0, FADE_IN, EASE_OUT)?)?;
                self.card.SetOffsetY(&curve(
                    dcomp,
                    (self.slide / 2.0 * p, 0.0),
                    0.0,
                    FADE_IN,
                    EASE_OUT,
                )?)?;
            }
            dcomp.Commit()?;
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
            let dc: ID2D1DeviceContext = self.face.surface.BeginDraw(None, &mut at)?;
            let result = self.draw_card(&dc, at);
            let ended = self.face.surface.EndDraw();
            result.and(ended)?;
            match &self.face.check {
                Some(check) => self.paint_check(check),
                None => Ok(()),
            }
        }
    }

    fn paint_check(&self, check: &IDCompositionVisual2) -> Result<()> {
        let side = CHECK * self.scale;
        unsafe {
            let surface = self.dcomp().CreateSurface(
                side.ceil() as u32,
                side.ceil() as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut at)?;
            let drawn = (|| -> Result<()> {
                dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
                dc.Clear(Some(&D2D1_COLOR_F::default()));
                let round = dc.GetFactory()?.CreateStrokeStyle(
                    &D2D1_STROKE_STYLE_PROPERTIES {
                        startCap: D2D1_CAP_STYLE_ROUND,
                        endCap: D2D1_CAP_STYLE_ROUND,
                        ..Default::default()
                    },
                    None,
                )?;
                let ink = dc.CreateSolidColorBrush(&self.theme.ok, None)?;
                let [a, b, c] = [(0.12, 0.54), (0.38, 0.8), (0.88, 0.22)].map(|(x, y)| Vector2 {
                    x: x * side,
                    y: y * side,
                });
                for (from, to) in [(a, b), (b, c)] {
                    dc.DrawLine(from, to, &ink, 1.8 * self.scale, &round);
                }
                Ok(())
            })();
            surface.EndDraw()?;
            drawn?;
            check.SetContent(&surface)
        }
    }

    fn draw_card(&self, dc: &ID2D1DeviceContext, at: POINT) -> Result<()> {
        unsafe {
            dc.SetTransform(&Matrix3x2::translation(
                at.x as f32 + self.face.shift,
                at.y as f32,
            ));
            let theme = self.theme;
            let s = self.scale;
            dc.Clear(Some(&theme.surface));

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

    /// نقطة الرسالة بإحداثيات البطاقة في موضعها النهائي، كما حُسبت مستطيلات الأزرار.
    fn card_point(&self, lparam: LPARAM) -> (f32, f32) {
        let x = (lparam.0 & 0xFFFF) as i16 as f32;
        let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
        (x - self.to.left, y - self.to.top)
    }

    fn pause(&mut self) {
        if self.fading.is_none() {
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
        if self.fading.is_none() {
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

fn point_in(rect: D2D_RECT_F, (x, y): (f32, f32)) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

extern "system" fn pill_proc(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match message {
        // النقر لا يسحب التركيز من برنامج المستخدم.
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            with_pill(|pill| {
                let point = pill.card_point(lparam);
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
            let mut clicked = None;
            with_pill(|pill| {
                let point = pill.card_point(lparam);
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
                TIMER_ENTER => with_pill(|pill| pill.enter()),
                TIMER_SETTLE => with_pill(|pill| pill.bound(false)),
                TIMER_STAY => {
                    let mut inside = false;
                    with_pill(|pill| inside = pill.tracking);
                    if inside {
                        // الفأرة داخل البطاقة: المؤقت توقّف فعليًا، فلا نُخفي ما يقرؤه المستخدم.
                        unsafe {
                            SetTimer(Some(hwnd), TIMER_STAY, LEAVE_MS, None);
                        }
                    } else {
                        dismiss();
                    }
                }
                TIMER_FADE => {
                    close();
                }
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
    fn interrupted_morph_resumes_from_where_it_is() {
        let (from, to) = (
            rect_f(0.0, 0.0, 100.0, 40.0),
            rect_f(-50.0, 0.0, 150.0, 40.0),
        );
        let done = Instant::now() - std::time::Duration::from_secs(1);
        let end = mix(from, to, progress(done, SLIDE));
        assert_eq!((end.left, end.right), (-50.0, 150.0));
        let half = mix(from, to, 0.5);
        assert_eq!((half.left, half.right), (-25.0, 125.0));
        assert!(progress(Instant::now(), SLIDE) < 0.2);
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
