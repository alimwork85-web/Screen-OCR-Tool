// طبقة التحديد المجمّدة: نافذة لكل شاشة تعرض الصورة الملتقطة ثابتة، وفوقها طبقة تعتيم فيها ثقب التحديد.
// الرسم بـ Direct2D على أسطح DirectComposition؛ التعتيم التدريجي حركة يشغّلها المركِّب نفسه بتردد الشاشة (60/120).
// كل الإحداثيات بكسلات فعلية للشاشة الافتراضية (Per-Monitor DPI v2)، فالسحب واحد عبر الشاشات مهما اختلف DPI.

use std::{
    cell::RefCell,
    time::{Duration, Instant},
};
use windows::{
    Foundation::Numerics::{Matrix3x2, Vector2},
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            DirectComposition::*,
            DirectWrite::*,
            Dxgi::{Common::*, IDXGIDevice, IDXGIDevice3},
            Gdi::*,
        },
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{BOOL, Interface, PCWSTR, Result, w},
};

use crate::capture::Frame;

pub enum Outcome {
    Selected(RECT),
    Translate(RECT),
    Cancelled,
}

const FADE_SECONDS: f64 = 0.18;
// الخروج بعد التحديد: يمر الخط الضوئي ثم يخفت كل شيء؛ وعند الإلغاء خفوت سريع فقط
const SWEEP_SECONDS: f64 = 0.28;
const EXIT_DELAY: f64 = 0.22;
const EXIT_FADE: f64 = 0.18;
const CANCEL_FADE: f64 = 0.12;
const TIMER_EXIT: usize = 1;
const DIM: f32 = 0.5; // كما في v2
const ACCENT: D2D1_COLOR_F = rgb(0xE5, 0x35, 0x2B, 1.0);
const INK: D2D1_COLOR_F = rgb(0x0A, 0x0A, 0x0A, 1.0);
const WHITE: D2D1_COLOR_F = rgb(0xFF, 0xFF, 0xFF, 1.0);
const MAGNIFIER_SOURCE: i32 = 31; // بكسلات حول المؤشر، فردي حتى يكون للمركز بكسل واحد
const MAGNIFIER_ZOOM: f32 = 4.0;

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

/// منحنيا الحركة: معاملات t وt² وt³ للتقدم من 0 إلى 1.
pub(crate) const EASE_OUT: [f32; 3] = [3.0, -3.0, 1.0];
pub(crate) const EASE_IN_OUT: [f32; 3] = [0.0, 3.0, -2.0];

/// حركة قيمة واحدة يشغّلها المركِّب وحده؛ تبقى عند البداية حتى ينقضي التأخير.
pub(crate) fn curve(
    dcomp: &IDCompositionDesktopDevice,
    (from, to): (f32, f32),
    delay: f64,
    seconds: f64,
    [a, b, c]: [f32; 3],
) -> Result<IDCompositionAnimation> {
    let (d, t) = (to - from, seconds as f32);
    unsafe {
        let animation = dcomp.CreateAnimation()?;
        if delay > 0.0 {
            animation.AddCubic(0.0, from, 0.0, 0.0, 0.0)?;
        }
        animation.AddCubic(delay, from, a * d / t, b * d / (t * t), c * d / (t * t * t))?;
        animation.End(delay + seconds, to)?;
        Ok(animation)
    }
}

struct Screen {
    hwnd: HWND,
    rect: RECT, // حدود الشاشة بإحداثيات الشاشة الافتراضية
    scale: f32, // DPI الشاشة ÷ 96، لمقاسات الإطار والنصوص
    primary: bool,
    bitmap: ID2D1Bitmap1, // جزء هذه الشاشة من الصورة المجمّدة، للعدسة
    dim: IDCompositionSurface,
    target: IDCompositionTarget,
    visuals: [IDCompositionVisual2; 3], // الجذر، الصورة المجمّدة، التعتيم
}

struct Overlay {
    frame: Frame,
    screens: Vec<Screen>,
    dcomp: IDCompositionDesktopDevice,
    dwrite: IDWriteFactory,
    english: bool,
    start: Option<POINT>,
    cursor: POINT,
    magnifier: bool,
    previous: HWND, // النافذة النشطة قبل الطبقة، ليعود إليها التركيز لحظة الإفلات
    on_done: fn(Frame, Outcome),
}

/// طبقة انتهى تحديدها وما زالت تخفت: لا تستقبل نقرًا ولا تركيزًا، ويهدمها مؤقت واحد.
struct Leaving {
    screens: Vec<Screen>,
    lights: Vec<IDCompositionVisual2>,
    dcomp: IDCompositionDesktopDevice,
    card_at: Instant,
}

thread_local! {
    static OVERLAY: RefCell<Option<Overlay>> = const { RefCell::new(None) };
    static LEAVING: RefCell<Option<Leaving>> = const { RefCell::new(None) };
}

pub fn is_open() -> bool {
    OVERLAY.with(|cell| cell.try_borrow().map_or(true, |o| o.is_some()))
}

fn with_overlay(f: impl FnOnce(&mut Overlay)) {
    OVERLAY.with(|cell| {
        if let Ok(mut slot) = cell.try_borrow_mut()
            && let Some(overlay) = slot.as_mut()
        {
            f(overlay);
        }
    });
}

/// ينهي التحديد مرة واحدة: تبدأ حركة الخروج في المركِّب، ثم تُستدعى on_done فورًا دون انتظارها.
pub fn finish(outcome: Outcome) {
    let Some(overlay) =
        OVERLAY.with(|cell| cell.try_borrow_mut().ok().and_then(|mut slot| slot.take()))
    else {
        return;
    };
    dismiss();
    let Overlay {
        frame,
        on_done,
        screens,
        dcomp,
        previous,
        ..
    } = overlay;
    // التحديد الأصغر من أن يُقرأ يُعامل كالإلغاء: لا خط ضوئي يوحي بأن القراءة بدأت
    let swept = match outcome {
        Outcome::Selected(r) | Outcome::Translate(r)
            if r.right - r.left > crate::MIN_SELECTION
                && r.bottom - r.top > crate::MIN_SELECTION =>
        {
            Some(r)
        }
        _ => None,
    };
    unsafe {
        let _ = ReleaseCapture(); // Esc أثناء السحب: الفأرة لم تعد لهذه الطبقة
        for screen in &screens {
            // النقر يعبر إلى ما تحت الطبقة أثناء خفوتها
            let style = GetWindowLongPtrW(screen.hwnd, GWL_EXSTYLE);
            let through = (WS_EX_LAYERED | WS_EX_TRANSPARENT).0 as isize;
            SetWindowLongPtrW(screen.hwnd, GWL_EXSTYLE, style | through);
        }
        if IsWindowVisible(previous).as_bool() {
            let _ = SetForegroundWindow(previous);
        }
    }
    let (delay, fade) = match swept {
        Some(_) => (EXIT_DELAY, EXIT_FADE),
        None => (0.0, CANCEL_FADE),
    };
    let mut lights = Vec::new();
    let animated = leave(&dcomp, &screens, swept, delay, fade, &mut lights);
    if let Err(error) = &animated {
        log!("overlay exit: {error}");
    }
    let timer = screens.first().map_or(0, |screen| unsafe {
        // المؤقت حدّ بقاء الطبقة أيضًا: لا ينتظر القراءة طالت أو قصرت
        let ms = ((delay + fade) * 1000.0) as u32 + 20;
        SetTimer(Some(screen.hwnd), TIMER_EXIT, ms, None)
    });
    LEAVING.with(|cell| {
        *cell.borrow_mut() = Some(Leaving {
            screens,
            lights,
            dcomp,
            card_at: Instant::now() + Duration::from_secs_f64(delay),
        });
    });
    if animated.is_err() || timer == 0 {
        dismiss();
    }
    on_done(frame, outcome);
}

/// كم يبقى حتى تصل حركة الخروج إلى لحظة خروج البطاقة من مكان التحديد (بالمللي ثانية).
pub fn card_delay() -> u32 {
    LEAVING.with(|cell| {
        cell.borrow().as_ref().map_or(0, |leaving| {
            leaving
                .card_at
                .saturating_duration_since(Instant::now())
                .as_millis() as u32
        })
    })
}

/// يهدم الطبقة الخارجة إن وُجدت، ويخبر هل كان على الشاشة ما يُهدم.
pub fn dismiss() -> bool {
    let Some(leaving) = LEAVING.with(|cell| cell.borrow_mut().take()) else {
        return false;
    };
    let Leaving {
        screens,
        lights,
        dcomp,
        ..
    } = leaving;
    unsafe {
        // تفكيك شجرة المرئيات صراحة: بدونه يبقى جهاز DComp وأسطحه حيّة (~45 MB تتراكم مع كل التقاط)
        for light in &lights {
            let _ = light.SetContent(None);
        }
        for screen in &screens {
            let _ = screen.target.SetRoot(None);
            let [root, frozen, dim] = &screen.visuals;
            let _ = root.RemoveAllVisuals();
            let _ = root.SetEffect(None);
            let _ = frozen.SetContent(None);
            let _ = dim.SetContent(None);
            let _ = dim.SetEffect(None);
        }
        let _ = dcomp.Commit();
        for screen in &screens {
            let _ = DestroyWindow(screen.hwnd);
        }
    }
    drop((screens, lights, dcomp));
    trim();
    true
}

/// حركة الخروج كلها في المركِّب: خط ضوئي ينزل على المنطقة، ثم تخفت الصورة المجمّدة وتعتيمها معًا.
fn leave(
    dcomp: &IDCompositionDesktopDevice,
    screens: &[Screen],
    swept: Option<RECT>,
    delay: f64,
    fade: f64,
    lights: &mut Vec<IDCompositionVisual2>,
) -> Result<()> {
    unsafe {
        for screen in screens {
            let root = &screen.visuals[0];
            if let Some(selected) = swept {
                let mut area = RECT::default();
                // التحديد قد يعبر الشاشات: لكل شاشة جزؤها، والخط على ارتفاع واحد فيها كلها
                if IntersectRect(&mut area, &selected, &screen.rect).as_bool() {
                    let light = light(dcomp, screen, selected, area)?;
                    root.AddVisual(&light.0, false, None)?;
                    lights.push(light.1);
                }
            }
            let effect = dcomp.CreateEffectGroup()?;
            effect.SetOpacity(&curve(dcomp, (1.0, 0.0), delay, fade, EASE_OUT)?)?;
            root.SetEffect(&effect)?;
        }
        dcomp.Commit()
    }
}

/// الخط الضوئي وذيله المتلاشي فوقه، مقصوصين على جزء التحديد في هذه الشاشة: (الحاوية، المرئي ذو السطح).
fn light(
    dcomp: &IDCompositionDesktopDevice,
    screen: &Screen,
    selected: RECT,
    area: RECT,
) -> Result<(IDCompositionVisual2, IDCompositionVisual2)> {
    let s = screen.scale;
    let (w, h) = (area.right - area.left, area.bottom - area.top);
    let full = (selected.bottom - selected.top) as f32;
    let trail = (90.0 * s).min(full * 0.6);
    let (line, glow) = (2.5 * s, 10.0 * s);
    let band = trail + line + glow;
    unsafe {
        let surface = dcomp.CreateSurface(
            w as u32,
            band.ceil() as u32,
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_ALPHA_MODE_PREMULTIPLIED,
        )?;
        let mut at = POINT::default();
        let dc: ID2D1DeviceContext = surface.BeginDraw(None, &mut at)?;
        dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
        dc.Clear(Some(&D2D1_COLOR_F::default()));
        let drawn = (|| -> Result<()> {
            for (top, bottom, start, end) in
                [(0.0, trail, 0.0, 0.42), (trail + line, band, 0.42, 0.0)]
            {
                let stops = [(0.0, start), (1.0, end)].map(|(position, a)| D2D1_GRADIENT_STOP {
                    position,
                    color: D2D1_COLOR_F { a, ..ACCENT },
                });
                let stops = (*dc).CreateGradientStopCollection(
                    &stops,
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let brush = dc.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: Vector2 { x: 0.0, y: top },
                        endPoint: Vector2 { x: 0.0, y: bottom },
                    },
                    None,
                    &stops,
                )?;
                dc.FillRectangle(&rect_f(0.0, top, w as f32, bottom), &brush);
            }
            dc.FillRectangle(
                &rect_f(0.0, trail, w as f32, trail + line),
                &dc.CreateSolidColorBrush(&ACCENT, None)?,
            );
            Ok(())
        })();
        surface.EndDraw()?;
        drawn?;

        let clip = dcomp.CreateVisual()?;
        clip.SetOffsetX2((area.left - screen.rect.left) as f32)?;
        clip.SetOffsetY2((area.top - screen.rect.top) as f32)?;
        clip.SetClip2(&rect_f(0.0, 0.0, w as f32, h as f32))?;
        let light = dcomp.CreateVisual()?;
        light.SetContent(&surface)?;
        // من خط على الحافة العليا إلى خروج الذيل كله من الحافة السفلى
        let shift = (selected.top - area.top) as f32;
        light.SetOffsetY(&curve(
            dcomp,
            (shift - trail, shift + full),
            0.0,
            SWEEP_SECONDS,
            EASE_IN_OUT,
        )?)?;
        clip.AddVisual(&light, false, None)?;
        Ok((clip, light))
    }
}

/// المستطيل المحدد بإحداثيات الشاشة الافتراضية، من نقطة البدء إلى المؤشر.
fn selection(start: POINT, end: POINT) -> RECT {
    RECT {
        left: start.x.min(end.x),
        top: start.y.min(end.y),
        right: start.x.max(end.x),
        bottom: start.y.max(end.y),
    }
}

fn monitors() -> Vec<HMONITOR> {
    unsafe extern "system" fn collect(
        monitor: HMONITOR,
        _: HDC,
        _: *mut RECT,
        data: LPARAM,
    ) -> BOOL {
        unsafe { (*(data.0 as *mut Vec<HMONITOR>)).push(monitor) };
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

/// أجهزة الرسم تُنشأ عند أول التقاط وتبقى، فلا يدفع ما بعده كلفة إنشائها؛ ذاكرتها تبقى محجوزة في التعريف على أي حال.
#[derive(Clone)]
pub(crate) struct Devices {
    pub(crate) d3d: ID3D11Device,
    pub(crate) context: ID2D1DeviceContext,
    pub(crate) dcomp: IDCompositionDesktopDevice,
    pub(crate) dwrite: IDWriteFactory,
}

thread_local! {
    static DEVICES: RefCell<Option<Devices>> = const { RefCell::new(None) };
}

pub(crate) fn devices() -> Result<Devices> {
    DEVICES.with(|cell| {
        let mut slot = cell.borrow_mut();
        // جهاز أزاله Windows (تحديث التعريف أو تبديل البطاقة) يُستبدل بجديد
        if let Some(cached) = slot.as_ref()
            && unsafe { cached.d3d.GetDeviceRemovedReason() }.is_ok()
        {
            return Ok(cached.clone());
        }
        unsafe {
            let d3d = d3d_device()?;
            let d2d_factory: ID2D1Factory1 =
                D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let d2d = d2d_factory.CreateDevice(&d3d.cast::<IDXGIDevice>()?)?;
            let created = Devices {
                context: d2d.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?,
                dcomp: DCompositionCreateDevice2(&d2d)?,
                dwrite: DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?,
                d3d,
            };
            *slot = Some(created.clone());
            Ok(created)
        }
    })
}

/// يعيد ذاكرة الأسطح التي يحتفظ بها التعريف للاستخدام القادم؛ النواة تبقى خاملة طويلًا بين الالتقاطات.
pub(crate) fn trim() {
    DEVICES.with(|cell| {
        if let Ok(slot) = cell.try_borrow()
            && let Some(devices) = slot.as_ref()
        {
            unsafe {
                if let Ok(context) = devices.d3d.GetImmediateContext() {
                    context.ClearState();
                    context.Flush();
                }
                if let Ok(dxgi) = devices.d3d.cast::<IDXGIDevice3>() {
                    dxgi.Trim();
                }
            }
        }
    });
}

fn d3d_device() -> Result<ID3D11Device> {
    let mut last = Err(windows::core::Error::empty());
    // WARP أولًا: جهاز كرت الشاشة يحمّل تعريفه فتبقى النواة نحو 47 MB بدل 9.5 MB بعد أول تحديد،
    // والرسم هنا بسيط (تعتيم وإطار). كرت الشاشة احتياط إن تعذّر WARP.
    for driver in [D3D_DRIVER_TYPE_WARP, D3D_DRIVER_TYPE_HARDWARE] {
        let mut device = None;
        let created = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        match (created, device) {
            (Ok(()), Some(device)) => return Ok(device),
            (Err(error), _) => last = Err(error),
            _ => {}
        }
    }
    last
}

fn register_class() -> PCWSTR {
    let name = w!("OcrToolV3Overlay");
    unsafe {
        let class = WNDCLASSW {
            lpfnWndProc: Some(overlay_proc),
            hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
            hCursor: LoadCursorW(None, IDC_CROSS).unwrap_or_default(),
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&class); // التسجيل الثاني يفشل بلا ضرر
    }
    name
}

/// يفتح الطبقة على كل الشاشات بالصورة المجمّدة؛ on_done تُستدعى مرة واحدة عند التحديد أو الإلغاء.
pub fn open(frame: Frame, english: bool, on_done: fn(Frame, Outcome)) -> Result<()> {
    unsafe {
        let Devices {
            context,
            dcomp,
            dwrite,
            ..
        } = devices()?;
        let class = register_class();

        let mut cursor = POINT::default();
        let _ = GetCursorPos(&mut cursor);
        let mut screens = Vec::new();
        for monitor in monitors() {
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(monitor, &mut info).as_bool() {
                continue;
            }
            let rect = info.rcMonitor;
            let (w, h) = (rect.right - rect.left, rect.bottom - rect.top);
            let (mut dpi, mut _dpi_y) = (96, 96);
            let _ = GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut _dpi_y);

            // جزء هذه الشاشة من الصورة: مؤشر إلى أول بكسل فيها، وطول السطر هو عرض الصورة كلها
            let offset =
                (((rect.top - frame.y) * frame.width + (rect.left - frame.x)) * 4) as usize;
            let bitmap = context.CreateBitmap(
                D2D_SIZE_U {
                    width: w as u32,
                    height: h as u32,
                },
                Some(frame.pixels[offset..].as_ptr().cast()),
                (frame.width * 4) as u32,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: D2D1_PIXEL_FORMAT {
                        format: DXGI_FORMAT_B8G8R8A8_UNORM,
                        alphaMode: D2D1_ALPHA_MODE_IGNORE,
                    },
                    dpiX: 96.0,
                    dpiY: 96.0,
                    ..Default::default()
                },
            )?;

            let hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOREDIRECTIONBITMAP,
                class,
                w!("OCR"),
                WS_POPUP,
                rect.left,
                rect.top,
                w,
                h,
                None,
                None,
                None,
                None,
            )?;

            // الصورة المجمّدة تُرسم مرة واحدة بمقاسها الفعلي (بكسل لبكسل)
            let frozen = dcomp.CreateSurface(
                w as u32,
                h as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_IGNORE,
            )?;
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = frozen.BeginDraw(None, &mut at)?;
            dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
            dc.DrawImage(
                &bitmap,
                None,
                None,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                D2D1_COMPOSITE_MODE_SOURCE_COPY,
            );
            frozen.EndDraw()?;

            let dim = dcomp.CreateSurface(
                w as u32,
                h as u32,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_ALPHA_MODE_PREMULTIPLIED,
            )?;
            let root = dcomp.CreateVisual()?;
            let frozen_visual = dcomp.CreateVisual()?;
            frozen_visual.SetContent(&frozen)?;
            let dim_visual = dcomp.CreateVisual()?;
            dim_visual.SetContent(&dim)?;
            let effect = dcomp.CreateEffectGroup()?;
            effect.SetOpacity(&curve(&dcomp, (0.0, 1.0), 0.0, FADE_SECONDS, EASE_OUT)?)?;
            dim_visual.SetEffect(&effect)?;
            // insertAbove=false مع مرجع فارغ يضع الطبقة فوق أخواتها؛ true يضعها تحتها كلها
            root.AddVisual(&frozen_visual, false, None)?;
            root.AddVisual(&dim_visual, false, None)?;
            let target = dcomp.CreateTargetForHwnd(hwnd, true)?;
            target.SetRoot(&root)?;

            screens.push(Screen {
                hwnd,
                rect,
                scale: dpi as f32 / 96.0,
                primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
                bitmap,
                dim,
                target,
                visuals: [root, frozen_visual, dim_visual],
            });
        }

        let overlay = Overlay {
            frame,
            screens,
            dcomp,
            dwrite,
            english,
            start: None,
            cursor,
            magnifier: false,
            previous: GetForegroundWindow(),
            on_done,
        };
        overlay.redraw();
        overlay.dcomp.Commit()?;
        let hwnds: Vec<HWND> = overlay.screens.iter().map(|s| s.hwnd).collect();
        let active = overlay
            .screens
            .iter()
            .find(|s| contains(s.rect, cursor))
            .or(overlay.screens.first())
            .map(|s| s.hwnd);
        OVERLAY.with(|cell| *cell.borrow_mut() = Some(overlay));
        for hwnd in hwnds {
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
        // الاختصار العام يمنح هذا البرنامج حق التقدّم، فتصل لوحة المفاتيح (Esc وM) إلى الطبقة
        if let Some(hwnd) = active {
            let _ = SetForegroundWindow(hwnd);
        }
        Ok(())
    }
}

fn contains(rect: RECT, point: POINT) -> bool {
    point.x >= rect.left && point.x < rect.right && point.y >= rect.top && point.y < rect.bottom
}

impl Overlay {
    fn redraw(&self) {
        for screen in &self.screens {
            if let Err(error) = self.draw(screen) {
                log!("overlay draw: {error}");
            }
        }
        unsafe {
            let _ = self.dcomp.Commit();
        }
    }

    fn text_layout(
        &self,
        text: &str,
        family: PCWSTR,
        size: f32,
        weight: DWRITE_FONT_WEIGHT,
        rtl: bool,
    ) -> Result<(IDWriteTextLayout, f32, f32)> {
        unsafe {
            let format = self.dwrite.CreateTextFormat(
                family,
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
            let layout = self
                .dwrite
                .CreateTextLayout(&wide, &format, 4096.0, 4096.0)?;
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            // التخطيط بعرض 4096: نضيّقه إلى عرض النص حتى يبدأ من الطرف الصحيح في الاتجاهين
            layout.SetMaxWidth(metrics.width)?;
            Ok((layout, metrics.width, metrics.height))
        }
    }

    /// حبة داكنة فيها نص، مركزها (cx, cy).
    #[allow(clippy::too_many_arguments)] // مقاسات الحبة كلها أرقام تُحسب عند الاستدعاء
    fn pill(
        &self,
        dc: &ID2D1DeviceContext,
        layout: &IDWriteTextLayout,
        w: f32,
        h: f32,
        cx: f32,
        cy: f32,
        pad: (f32, f32),
        radius: f32,
    ) -> Result<()> {
        unsafe {
            let box_rect = rect_f(
                cx - w / 2.0 - pad.0,
                cy - h / 2.0 - pad.1,
                cx + w / 2.0 + pad.0,
                cy + h / 2.0 + pad.1,
            );
            dc.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: box_rect,
                    radiusX: radius,
                    radiusY: radius,
                },
                &dc.CreateSolidColorBrush(&INK, None)?,
            );
            dc.DrawTextLayout(
                Vector2 {
                    x: cx - w / 2.0,
                    y: cy - h / 2.0,
                },
                layout,
                &dc.CreateSolidColorBrush(&WHITE, None)?,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
            );
            Ok(())
        }
    }

    fn draw(&self, screen: &Screen) -> Result<()> {
        unsafe {
            let mut at = POINT::default();
            let dc: ID2D1DeviceContext = screen.dim.BeginDraw(None, &mut at)?;
            dc.SetTransform(&Matrix3x2::translation(at.x as f32, at.y as f32));
            dc.Clear(Some(&D2D1_COLOR_F::default()));
            let (sw, sh) = (
                (screen.rect.right - screen.rect.left) as f32,
                (screen.rect.bottom - screen.rect.top) as f32,
            );
            let s = screen.scale;
            let dim = dc.CreateSolidColorBrush(&rgb(0, 0, 0, DIM), None)?;

            match self.start {
                None => {
                    dc.FillRectangle(&rect_f(0.0, 0.0, sw, sh), &dim);
                    // التلميح في أعلى الشاشة الرئيسية فقط، ويختفي عند بدء السحب (كما في v2)
                    if screen.primary {
                        let text = if self.english {
                            "Drag to select the area   ·   M  magnifier   ·   Alt  translate   ·   Esc  cancel"
                        } else {
                            "اسحب لتحديد المنطقة   ·   M  العدسة   ·   Alt  ترجمة   ·   Esc  للإلغاء"
                        };
                        let (layout, w, h) = self.text_layout(
                            text,
                            w!("Segoe UI"),
                            14.0 * 4.0 / 3.0 * s,
                            DWRITE_FONT_WEIGHT_NORMAL,
                            !self.english,
                        )?;
                        let pad = (16.0 * s, 8.0 * s);
                        self.pill(
                            &dc,
                            &layout,
                            w,
                            h,
                            sw / 2.0,
                            40.0 * s,
                            pad,
                            (h / 2.0 + pad.1).min(12.0 * s),
                        )?;
                    }
                }
                Some(start) => {
                    let r = selection(start, self.cursor);
                    let (x, y) = (screen.rect.left, screen.rect.top);
                    let (l, t, rr, b) = (
                        (r.left - x) as f32,
                        (r.top - y) as f32,
                        (r.right - x) as f32,
                        (r.bottom - y) as f32,
                    );
                    // التعتيم أربعة مستطيلات حول الثقب، فيبقى المحدد صافيًا كما هو على الشاشة
                    let (cl, cr) = (l.clamp(0.0, sw), rr.clamp(0.0, sw));
                    let (ct, cb) = (t.clamp(0.0, sh), b.clamp(0.0, sh));
                    for part in [
                        rect_f(0.0, 0.0, sw, ct),
                        rect_f(0.0, cb, sw, sh),
                        rect_f(0.0, ct, cl, cb),
                        rect_f(cr, ct, sw, cb),
                    ] {
                        if part.right > part.left && part.bottom > part.top {
                            dc.FillRectangle(&part, &dim);
                        }
                    }
                    let accent = dc.CreateSolidColorBrush(&ACCENT, None)?;
                    dc.DrawRectangle(&rect_f(l, t, rr, b), &accent, 2.0 * s, None);
                    let white = dc.CreateSolidColorBrush(&WHITE, None)?;
                    let hr = 4.0 * s;
                    for (cx, cy) in [(l, t), (rr, t), (l, b), (rr, b)] {
                        let handle = D2D1_ROUNDED_RECT {
                            rect: rect_f(cx - hr, cy - hr, cx + hr, cy + hr),
                            radiusX: 1.5 * s,
                            radiusY: 1.5 * s,
                        };
                        dc.FillRoundedRectangle(&handle, &white);
                        dc.DrawRoundedRectangle(&handle, &accent, 1.5 * s, None);
                    }
                    // شارة المقاس فوق التحديد، أو تحته إن كان قريبًا من أعلى الشاشة
                    let label = format!("{} × {}", r.right - r.left, r.bottom - r.top);
                    let (layout, w, h) = self.text_layout(
                        &label,
                        w!("Consolas"),
                        11.0 * 4.0 / 3.0 * s,
                        DWRITE_FONT_WEIGHT_NORMAL,
                        false,
                    )?;
                    let cy = if t > 36.0 * s {
                        t - 16.0 * s
                    } else {
                        b + 16.0 * s
                    };
                    self.pill(
                        &dc,
                        &layout,
                        w,
                        h,
                        l + 8.0 * s + w / 2.0,
                        cy,
                        (6.0 * s, 3.0 * s),
                        4.0 * s,
                    )?;
                }
            }

            if self.magnifier && contains(screen.rect, self.cursor) {
                self.draw_magnifier(&dc, screen, sw, sh)?;
            }
            screen.dim.EndDraw()
        }
    }

    /// عدسة مكبّرة بجانب المؤشر بتكبير 4× بلا تنعيم، حتى تُرى حدود البكسلات عند البدء الدقيق.
    fn draw_magnifier(
        &self,
        dc: &ID2D1DeviceContext,
        screen: &Screen,
        sw: f32,
        sh: f32,
    ) -> Result<()> {
        let s = screen.scale;
        let (mx, my) = (
            (self.cursor.x - screen.rect.left) as f32,
            (self.cursor.y - screen.rect.top) as f32,
        );
        let half = (MAGNIFIER_SOURCE / 2) as f32;
        let size = MAGNIFIER_SOURCE as f32 * MAGNIFIER_ZOOM * s;
        let gap = 24.0 * s;
        // تنقلب العدسة إلى الجهة الأخرى من المؤشر قرب حواف الشاشة
        let left = if mx + gap + size > sw {
            mx - gap - size
        } else {
            mx + gap
        };
        let top = if my + gap + size > sh {
            my - gap - size
        } else {
            my + gap
        };
        let dest = rect_f(left, top, left + size, top + size);
        let source = rect_f(mx - half, my - half, mx + half + 1.0, my + half + 1.0);
        unsafe {
            dc.FillRectangle(&dest, &dc.CreateSolidColorBrush(&INK, None)?);
            dc.DrawBitmap(
                &screen.bitmap,
                Some(&dest),
                1.0,
                D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
                Some(&source),
                None,
            );
            let cell = size / MAGNIFIER_SOURCE as f32;
            let (cx, cy) = (left + half * cell, top + half * cell);
            let accent = dc.CreateSolidColorBrush(&ACCENT, None)?;
            dc.DrawRectangle(
                &rect_f(cx, cy, cx + cell, cy + cell),
                &accent,
                1.0 * s,
                None,
            );
            dc.DrawRectangle(
                &dest,
                &dc.CreateSolidColorBrush(&WHITE, None)?,
                2.0 * s,
                None,
            );
        }
        Ok(())
    }
}

/// نقطة الرسالة بإحداثيات الشاشة الافتراضية (قد تقع خارج النافذة أثناء السحب لأن الفأرة محجوزة لها).
fn message_point(hwnd: HWND, lparam: LPARAM) -> POINT {
    let mut point = POINT {
        x: (lparam.0 & 0xFFFF) as i16 as i32,
        y: ((lparam.0 >> 16) & 0xFFFF) as i16 as i32,
    };
    unsafe {
        let _ = ClientToScreen(hwnd, &mut point);
    }
    point
}

extern "system" fn overlay_proc(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        WM_LBUTTONDOWN => {
            let point = message_point(hwnd, lparam);
            unsafe { SetCapture(hwnd) };
            with_overlay(|o| {
                o.start = Some(point);
                o.cursor = point;
                o.redraw();
            });
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let point = message_point(hwnd, lparam);
            with_overlay(|o| {
                if o.cursor != point && (o.start.is_some() || o.magnifier) {
                    o.cursor = point;
                    o.redraw();
                }
                o.cursor = point;
            });
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let point = message_point(hwnd, lparam);
            unsafe {
                let _ = ReleaseCapture();
            }
            let alt = unsafe { GetKeyState(VK_MENU.0 as i32) < 0 };
            let mut start = None;
            with_overlay(|o| start = o.start);
            finish(match start {
                Some(start) if alt => Outcome::Translate(selection(start, point)),
                Some(start) => Outcome::Selected(selection(start, point)),
                None => Outcome::Cancelled,
            });
            LRESULT(0)
        }
        // Alt يفتح قائمة النظام افتراضيًا فيصدر صفيرًا؛ نستهلك رسائله ونبقي Alt+F4 كـ Esc
        WM_SYSKEYDOWN => {
            if VIRTUAL_KEY(wparam.0 as u16) == VK_F4 {
                finish(Outcome::Cancelled);
            }
            LRESULT(0)
        }
        WM_SYSKEYUP | WM_SYSCHAR => LRESULT(0),
        WM_KEYDOWN => {
            match VIRTUAL_KEY(wparam.0 as u16) {
                VK_ESCAPE => finish(Outcome::Cancelled),
                VK_M => with_overlay(|o| {
                    o.magnifier = !o.magnifier;
                    o.redraw();
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER if wparam.0 == TIMER_EXIT => {
            dismiss();
            LRESULT(0)
        }
        // نبقي كل نافذة على مقاس شاشتها، فلا نقبل المقاس الذي يقترحه Windows عند تغيّر DPI
        WM_DPICHANGED => LRESULT(0),
        _ => unsafe { DefWindowProcW(hwnd, message, wparam, lparam) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn selection_normalizes_any_drag_direction_across_negative_monitors() {
        // سحب من شاشة يمنى إلى شاشة يسرى أصلها سالب، ومن الأسفل إلى الأعلى
        let r = selection(POINT { x: 300, y: 500 }, POINT { x: -1200, y: -40 });
        assert_eq!((r.left, r.top, r.right, r.bottom), (-1200, -40, 300, 500));
        assert!(contains(
            RECT {
                left: -1920,
                top: -40,
                right: 0,
                bottom: 1040
            },
            POINT { x: -1, y: 0 }
        ));
        assert!(!contains(
            RECT {
                left: -1920,
                top: -40,
                right: 0,
                bottom: 1040
            },
            POINT { x: 0, y: 0 }
        ));
    }
}
