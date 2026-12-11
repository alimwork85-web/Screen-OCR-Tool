// صورة من الحافظة: ملفات Explorer ثم PNG ثم DIB، تُفكّ بـ WIC إلى BGRA جاهزة لمحرك OCR.

use std::{ptr, time::Duration};
use windows::{
    Win32::{
        Foundation::{GENERIC_READ, HANDLE, HGLOBAL},
        Graphics::{
            Gdi::BI_BITFIELDS,
            Imaging::{
                CLSID_WICImagingFactory, GUID_WICPixelFormat32bppBGRA, IWICBitmapDecoder,
                IWICBitmapSource, IWICImagingFactory, WICConvertBitmapSource,
                WICDecodeMetadataCacheOnDemand,
            },
        },
        System::{
            Com::{CLSCTX_INPROC_SERVER, CoCreateInstance},
            DataExchange::{
                CloseClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
            },
            Memory::{GlobalLock, GlobalSize, GlobalUnlock},
            Ole::{CF_DIB, CF_HDROP},
        },
        UI::Shell::{DragQueryFileW, HDROP, SHCreateMemStream},
    },
    core::{PCWSTR, w},
};

const BMP_FILE_HEADER: usize = 14;
const BMP_INFO_HEADER: usize = 40;

/// صورة من الحافظة ببكسلات BGRA وشفافية 255؛ `None` يعني أنه لا صورة منسوخة.
/// الرسائل بلغة الواجهة لأنها تظهر للمستخدم بعد «تعذّرت قراءة صورة الحافظة:».
pub fn read_image(english: bool) -> Result<Option<(u32, u32, Vec<u8>)>, String> {
    let message = |ar: &str, en: &str| if english { en } else { ar }.to_string();
    let data = unsafe { take_clipboard_data() }.map_err(|_| {
        message(
            "الحافظة مشغولة ببرنامج آخر، أعد المحاولة",
            "The clipboard is busy in another program, try again",
        )
    })?;
    // نفكّ بعد إغلاق الحافظة كي لا نعطّل البرامج الأخرى أثناء عمل WIC
    decode(data).map_err(|problem| match problem {
        DecodeError::Factory => message(
            "مكوّن قراءة الصور في Windows غير متاح",
            "The Windows image component is unavailable",
        ),
        DecodeError::Unsupported => message(
            "صيغة الصورة غير مدعومة",
            "The image format is not supported",
        ),
    })
}

/// سبب فشل الفك؛ النص يُختار في read_image حسب لغة الواجهة.
#[derive(Debug, PartialEq)]
enum DecodeError {
    Factory,
    Unsupported,
}

/// كل صيغ الحافظة المرشّحة، منسوخة إلى الذاكرة قبل الإغلاق.
#[derive(Default)]
struct ClipboardData {
    paths: Vec<Vec<u16>>,
    png: Option<Vec<u8>>,
    dib: Option<Vec<u8>>,
}

/// يغلق الحافظة دائمًا حتى عند العودة المبكرة أو الذعر.
struct ClipboardGuard;

impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

unsafe fn take_clipboard_data() -> Result<ClipboardData, String> {
    unsafe {
        // برنامج آخر قد يفتح الحافظة لحظتها، فنعيد المحاولة كما في copy_to_clipboard
        let mut opened = OpenClipboard(None);
        for _ in 0..10 {
            if opened.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
            opened = OpenClipboard(None);
        }
        opened.map_err(|error| error.to_string())?;
        let _guard = ClipboardGuard;

        let png_format = RegisterClipboardFormatW(w!("PNG"));
        Ok(ClipboardData {
            paths: GetClipboardData(CF_HDROP.0 as u32)
                .ok()
                .map(clipboard_paths)
                .unwrap_or_default(),
            png: if png_format == 0 {
                None
            } else {
                GetClipboardData(png_format)
                    .ok()
                    .and_then(|handle| clipboard_bytes(handle))
            },
            dib: GetClipboardData(CF_DIB.0 as u32)
                .ok()
                .and_then(|handle| clipboard_bytes(handle)),
        })
    }
}

/// مسارات CF_HDROP كما نسخها Explorer (UTF-16 بلا صفر النهاية).
fn clipboard_paths(handle: HANDLE) -> Vec<Vec<u16>> {
    let drop = HDROP(handle.0);
    let count = unsafe { DragQueryFileW(drop, u32::MAX, None) };
    let mut paths = Vec::new();
    for index in 0..count {
        let length = unsafe { DragQueryFileW(drop, index, None) };
        if length == 0 {
            continue;
        }
        let mut path = vec![0u16; length as usize + 1];
        let written = unsafe { DragQueryFileW(drop, index, Some(&mut path)) };
        if written == 0 {
            continue;
        }
        path.truncate(written as usize);
        paths.push(path);
    }
    paths
}

unsafe fn clipboard_bytes(handle: HANDLE) -> Option<Vec<u8>> {
    unsafe {
        let memory = HGLOBAL(handle.0);
        let size = GlobalSize(memory);
        if size == 0 {
            return None;
        }
        let data = GlobalLock(memory) as *const u8;
        if data.is_null() {
            return None;
        }
        let bytes = std::slice::from_raw_parts(data, size).to_vec();
        let _ = GlobalUnlock(memory);
        Some(bytes)
    }
}

fn decode(data: ClipboardData) -> Result<Option<(u32, u32, Vec<u8>)>, DecodeError> {
    unsafe {
        // الخيط المستدعي يهيّئ COM قبل read_image
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|_| DecodeError::Factory)?;
        // ملفات Explorer: نتخطى غير الصور حتى نجد صورة يفكّها WIC
        for path in &data.paths {
            if let Ok(image) = decode_file(&factory, path) {
                return Ok(Some(image));
            }
        }
        let mut present = false;
        if let Some(png) = &data.png {
            present = true;
            if let Ok(image) = decode_memory(&factory, png) {
                return Ok(Some(image));
            }
        }
        if let Some(dib) = &data.dib {
            present = true;
            if let Some(bmp) = bmp_from_dib(dib)
                && let Ok(image) = decode_memory(&factory, &bmp)
            {
                return Ok(Some(image));
            }
        }
        // صيغة صورة موجودة لكنها تالفة: هذا خطأ لا "لا صورة"
        if present {
            return Err(DecodeError::Unsupported);
        }
        Ok(None)
    }
}

unsafe fn decode_file(
    factory: &IWICImagingFactory,
    path: &[u16],
) -> Result<(u32, u32, Vec<u8>), String> {
    let mut wide = path.to_vec();
    wide.push(0);
    unsafe {
        let decoder = factory
            .CreateDecoderFromFilename(
                PCWSTR(wide.as_ptr()),
                None,
                GENERIC_READ,
                WICDecodeMetadataCacheOnDemand,
            )
            .map_err(|error| format!("WIC file: {error}"))?;
        decoded_frame(&decoder)
    }
}

unsafe fn decode_memory(
    factory: &IWICImagingFactory,
    bytes: &[u8],
) -> Result<(u32, u32, Vec<u8>), String> {
    unsafe {
        let stream = SHCreateMemStream(Some(bytes)).ok_or_else(|| "WIC stream".to_string())?;
        let decoder = factory
            .CreateDecoderFromStream(&stream, ptr::null(), WICDecodeMetadataCacheOnDemand)
            .map_err(|error| format!("WIC stream: {error}"))?;
        decoded_frame(&decoder)
    }
}

unsafe fn decoded_frame(decoder: &IWICBitmapDecoder) -> Result<(u32, u32, Vec<u8>), String> {
    unsafe {
        let frame = decoder
            .GetFrame(0)
            .map_err(|error| format!("WIC frame: {error}"))?;
        let source: IWICBitmapSource =
            WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGRA, &frame)
                .map_err(|error| format!("WIC convert: {error}"))?;
        let (mut width, mut height) = (0u32, 0u32);
        source
            .GetSize(&mut width, &mut height)
            .map_err(|error| format!("WIC size: {error}"))?;
        if width == 0 || height == 0 {
            return Err("empty image".to_string());
        }
        let stride = width
            .checked_mul(4)
            .ok_or_else(|| "invalid image size".to_string())?;
        let length = (stride as usize)
            .checked_mul(height as usize)
            .ok_or_else(|| "invalid image size".to_string())?;
        let mut pixels = vec![0u8; length];
        source
            .CopyPixels(ptr::null(), stride, &mut pixels)
            .map_err(|error| format!("WIC pixels: {error}"))?;
        // OCR يعتبر الشفافية 0 سوداء؛ نثبّتها 255 كما يفعل v2 بعد convert("RGB")
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel[3] = 255;
        }
        Ok((width, height, pixels))
    }
}

/// يبني ملف BMP كاملًا من DIB الحافظة: ترويسة الملف ثم DIB كما هو بلا إعادة ترتيب.
fn bmp_from_dib(dib: &[u8]) -> Option<Vec<u8>> {
    if dib.len() < BMP_INFO_HEADER {
        return None;
    }
    let header_size = u32::from_le_bytes(dib[0..4].try_into().ok()?) as usize;
    if header_size < BMP_INFO_HEADER || dib.len() < header_size {
        return None;
    }
    let bit_count = u16::from_le_bytes(dib[14..16].try_into().ok()?);
    let compression = u32::from_le_bytes(dib[16..20].try_into().ok()?);
    let colors_used = u32::from_le_bytes(dib[32..36].try_into().ok()?);
    // BITMAPINFOHEADER وحده يضع أقنعة BI_BITFIELDS بعد الترويسة (12 بايت)
    let masks = if compression == BI_BITFIELDS.0 && header_size == BMP_INFO_HEADER {
        12
    } else {
        0
    };
    // <= 8 بت لها جدول ألوان؛ biClrUsed = 0 يعني كل الألوان الممكنة
    let palette = if bit_count <= 8 {
        let colors = if colors_used != 0 {
            colors_used as usize
        } else {
            1usize << bit_count
        };
        colors.checked_mul(4)?
    } else {
        0
    };
    let data_offset = header_size.checked_add(masks)?.checked_add(palette)?;
    // البيانات نفسها يجب أن تتجاوز الترويسة والجدول، وإلا فالصورة ناقصة
    if dib.len() <= data_offset {
        return None;
    }
    let offset = BMP_FILE_HEADER.checked_add(data_offset)?;
    let total = BMP_FILE_HEADER.checked_add(dib.len())?;
    let mut bmp = Vec::with_capacity(total);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&u32::try_from(total).ok()?.to_le_bytes());
    bmp.extend_from_slice(&[0; 4]); // bfReserved1 و bfReserved2
    bmp.extend_from_slice(&u32::try_from(offset).ok()?.to_le_bytes());
    bmp.extend_from_slice(dib);
    Some(bmp)
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};

    fn info_header(
        width: i32,
        height: i32,
        bit_count: u16,
        compression: u32,
        colors_used: u32,
    ) -> Vec<u8> {
        let mut header = Vec::with_capacity(BMP_INFO_HEADER);
        header.extend_from_slice(&(BMP_INFO_HEADER as u32).to_le_bytes());
        header.extend_from_slice(&width.to_le_bytes());
        header.extend_from_slice(&height.to_le_bytes());
        header.extend_from_slice(&1u16.to_le_bytes());
        header.extend_from_slice(&bit_count.to_le_bytes());
        header.extend_from_slice(&compression.to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes()); // biSizeImage
        header.extend_from_slice(&0i32.to_le_bytes()); // biXPelsPerMeter
        header.extend_from_slice(&0i32.to_le_bytes()); // biYPelsPerMeter
        header.extend_from_slice(&colors_used.to_le_bytes());
        header.extend_from_slice(&0u32.to_le_bytes()); // biClrImportant
        header
    }

    #[test]
    fn bmp_from_dib_writes_file_header_and_palette_offset() {
        let mut dib = info_header(2, 2, 8, 0, 4);
        dib.extend_from_slice(&[1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0, 10, 11, 12, 0]);
        dib.extend_from_slice(&[0xAA; 16]);
        let bmp = bmp_from_dib(&dib).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(
            u32::from_le_bytes(bmp[2..6].try_into().unwrap()) as usize,
            bmp.len()
        );
        assert_eq!(
            u32::from_le_bytes(bmp[10..14].try_into().unwrap()) as usize,
            BMP_FILE_HEADER + BMP_INFO_HEADER + 16
        );
        assert_eq!(&bmp[BMP_FILE_HEADER..], &dib[..]);
    }

    #[test]
    fn bmp_from_dib_handles_bitfields_masks() {
        let mut dib = info_header(1, 1, 32, BI_BITFIELDS.0, 0);
        dib.extend_from_slice(&[0; 12]);
        dib.extend_from_slice(&[0; 4]);
        let bmp = bmp_from_dib(&dib).unwrap();
        assert_eq!(
            u32::from_le_bytes(bmp[10..14].try_into().unwrap()) as usize,
            BMP_FILE_HEADER + BMP_INFO_HEADER + 12
        );
    }

    #[test]
    fn bmp_from_dib_uses_full_color_table_when_unset() {
        let mut dib = info_header(1, 1, 4, 0, 0);
        dib.extend_from_slice(&[0; 16 * 4]);
        dib.extend_from_slice(&[0; 4]);
        let bmp = bmp_from_dib(&dib).unwrap();
        assert_eq!(
            u32::from_le_bytes(bmp[10..14].try_into().unwrap()) as usize,
            BMP_FILE_HEADER + BMP_INFO_HEADER + 16 * 4
        );
    }

    #[test]
    fn bmp_from_dib_rejects_short_or_inconsistent_input() {
        assert!(bmp_from_dib(&[]).is_none());
        assert!(bmp_from_dib(&[0; 20]).is_none());
        // ترويسة فقط بلا بكسلات
        assert!(bmp_from_dib(&info_header(1, 1, 32, 0, 0)).is_none());
        // biSize أكبر من البيانات الموجودة
        let mut dib = info_header(1, 1, 32, 0, 0);
        dib.extend_from_slice(&[0; 4]);
        dib[0..4].copy_from_slice(&100u32.to_le_bytes());
        assert!(bmp_from_dib(&dib).is_none());
    }

    #[test]
    fn decodes_a_tiny_bmp_built_from_dib() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        // 2×2 من أعلى لأسفل: أحمر، أخضر، أزرق، أبيض (BGRA) والشفافية صفر لتُثبَّت 255
        let mut pixels = Vec::new();
        for (b, g, r) in [(0u8, 0u8, 255u8), (0, 255, 0), (255, 0, 0), (255, 255, 255)] {
            pixels.extend_from_slice(&[b, g, r, 0]);
        }
        let mut dib = info_header(2, -2, 32, 0, 0);
        dib.extend_from_slice(&pixels);
        let bmp = bmp_from_dib(&dib).expect("bmp");
        let decoded = unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            decode_memory(&factory, &bmp).unwrap()
        };
        assert_eq!((decoded.0, decoded.1), (2, 2));
        assert_eq!(
            decoded.2,
            vec![
                0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255, 255, 255, 255, 255
            ]
        );
    }
}
