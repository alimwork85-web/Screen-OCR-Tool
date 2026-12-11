// صور النواة: فك PNG عبر WIC (جزء من Windows، بلا مكتبة إضافية) وتحويلها إلى HBITMAP وHICON

use std::{ffi::c_void, ptr};
use windows::Win32::{
    Graphics::{Gdi::*, Imaging::*},
    System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
    UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO},
};
use windows::core::{Interface, Result};

/// يفك PNG إلى بكسلات PBGRA من 32 بت، ويصغّره إلى size×size إن طُلب ذلك.
pub fn decode_png(bytes: &[u8], size: Option<u32>) -> Result<(u32, u32, Vec<u8>)> {
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let stream = factory.CreateStream()?;
        stream.InitializeFromMemory(bytes)?;
        let decoder = factory.CreateDecoderFromStream(
            &stream,
            ptr::null(),
            WICDecodeMetadataCacheOnDemand,
        )?;
        let mut source: IWICBitmapSource = decoder.GetFrame(0)?.cast()?;
        if let Some(size) = size {
            let (mut w, mut h) = (0, 0);
            source.GetSize(&mut w, &mut h)?;
            if (w, h) != (size, size) {
                let scaler = factory.CreateBitmapScaler()?;
                scaler.Initialize(
                    &source,
                    size,
                    size,
                    WICBitmapInterpolationModeHighQualityCubic,
                )?;
                source = scaler.cast()?;
            }
        }
        let converted = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &source)?;
        let (mut w, mut h) = (0, 0);
        converted.GetSize(&mut w, &mut h)?;
        let mut pixels = vec![0u8; (w * h * 4) as usize];
        converted.CopyPixels(ptr::null(), w * 4, &mut pixels)?;
        Ok((w, h, pixels))
    }
}

/// HBITMAP من 32 بت (من الأعلى للأسفل): قوائم Windows وCreateIconIndirect تقبلان هذا الشكل للشفافية.
fn dib(w: u32, h: u32, pixels: &[u8]) -> Result<HBITMAP> {
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bits: *mut c_void = ptr::null_mut();
    unsafe {
        let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
        ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast(), pixels.len());
        Ok(bitmap)
    }
}

// أقنعة أيقونات القائمة بالأبيض، صدّرها tools/export_menu_icons.py من ui_icons (المقاسات 16/20/24/32)
macro_rules! masks {
    ($($name:literal),*) => {
        &[$(($name, [
            include_bytes!(concat!("../icons/", $name, "_16.png")).as_slice(),
            include_bytes!(concat!("../icons/", $name, "_20.png")).as_slice(),
            include_bytes!(concat!("../icons/", $name, "_24.png")).as_slice(),
            include_bytes!(concat!("../icons/", $name, "_32.png")).as_slice(),
        ])),*]
    };
}
const MENU_ICONS: &[(&str, [&[u8]; 4])] = masks!("capture", "clock", "copy", "window", "exit");

/// أيقونة عنصر قائمة بحجم 16 منطقيًا عند dpi، ملوّنة بلون الحبر (القائمة فاتحة دائمًا).
pub fn menu_bitmap(name: &str, dpi: u32) -> Result<HBITMAP> {
    let size = (16 * dpi + 48) / 96;
    let masks = MENU_ICONS
        .iter()
        .find(|(n, _)| *n == name)
        .map(|(_, m)| m)
        .expect("menu icon");
    // أقرب قناع مرسوم بمقاس أكبر أو مساوٍ، حتى لا يُكبَّر قناع صغير
    let mask = [16, 20, 24, 32]
        .iter()
        .position(|&s| s >= size)
        .map_or(masks[3], |i| masks[i]);
    let (w, h, mut pixels) = decode_png(mask, Some(size))?;
    for px in pixels.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        let ink = (0x0A * a / 255) as u8; // #0A0A0A مضروبًا مسبقًا بالشفافية
        px[0] = ink;
        px[1] = ink;
        px[2] = ink;
    }
    dib(w, h, &pixels)
}

const APP_ICONS: [(u32, &[u8]); 4] = [
    (16, include_bytes!("../../../assets/app_icon_16.png")),
    (32, include_bytes!("../../../assets/app_icon_32.png")),
    (48, include_bytes!("../../../assets/app_icon_48.png")),
    (64, include_bytes!("../../../assets/app_icon_64.png")),
];

/// أيقونة التطبيق بمقاس size من أقرب PNG أكبر أو مساوٍ له.
pub fn app_icon(size: u32) -> Result<HICON> {
    let png = APP_ICONS
        .iter()
        .find(|(s, _)| *s >= size)
        .unwrap_or(&APP_ICONS[3])
        .1;
    let (w, h, pixels) = decode_png(png, Some(size))?;
    unsafe {
        let color = dib(w, h, &pixels)?;
        let mask = CreateBitmap(w as i32, h as i32, 1, 1, None); // قناع فارغ: الشفافية من قناة ألفا
        let icon = CreateIconIndirect(&ICONINFO {
            fIcon: true.into(),
            hbmColor: color,
            hbmMask: mask,
            ..Default::default()
        });
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }
}
