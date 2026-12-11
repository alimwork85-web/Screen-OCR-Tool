// التقاط فوري لكل الشاشات في الذاكرة لحظة الضغط: القوائم المنبثقة والترجمات تُحفظ قبل أن تختفي

use std::{ffi::c_void, ptr};
use windows::Win32::{
    Foundation::RECT,
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN,
        SM_YVIRTUALSCREEN,
    },
};
use windows::core::{Error, Result};

/// صورة الشاشة الافتراضية (كل الشاشات) ببكسلات BGRA، وأصلها (x, y) قد يكون سالبًا.
pub struct Frame {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

impl Frame {
    /// يقص مستطيلًا بإحداثيات الشاشة (بعد قصّه على حدود الصورة)، والشفافية 255 كما يتوقع محرك OCR.
    pub fn crop(&self, rect: RECT) -> (u32, u32, Vec<u8>) {
        let left = (rect.left - self.x).clamp(0, self.width);
        let right = (rect.right - self.x).clamp(0, self.width);
        let top = (rect.top - self.y).clamp(0, self.height);
        let bottom = (rect.bottom - self.y).clamp(0, self.height);
        let (w, h) = ((right - left) as usize, (bottom - top) as usize);
        let mut out = Vec::with_capacity(w * h * 4);
        for row in top as usize..bottom as usize {
            let start = (row * self.width as usize + left as usize) * 4;
            out.extend_from_slice(&self.pixels[start..start + w * 4]);
        }
        // BitBlt يترك قناة الشفافية صفرًا؛ صفر مع Premultiplied يعني صورة سوداء
        for px in out.as_chunks_mut::<4>().0 {
            px[3] = 255;
        }
        (w as u32, h as u32, out)
    }
}

/// BitBlt من شاشة سطح المكتب: الأسرع لصورة واحدة (Desktop Duplication يحتاج إطارًا جديدًا ووقت تهيئة أطول).
pub fn virtual_screen() -> Result<Frame> {
    unsafe {
        let (x, y) = (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
        );
        let (width, height) = (
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        );
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut bits: *mut c_void = ptr::null_mut();
        let result = CreateDIBSection(Some(memory), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            .and_then(|bitmap| {
                let old = SelectObject(memory, bitmap.into());
                // CAPTUREBLT: يشمل النوافذ الطبقية مثل القوائم المنبثقة والتلميحات
                let copied = BitBlt(
                    memory,
                    0,
                    0,
                    width,
                    height,
                    Some(screen),
                    x,
                    y,
                    SRCCOPY | CAPTUREBLT,
                );
                let pixels =
                    std::slice::from_raw_parts(bits as *const u8, (width * height * 4) as usize)
                        .to_vec();
                SelectObject(memory, old);
                let _ = DeleteObject(bitmap.into());
                copied.map(|_| pixels).map_err(|_| Error::from_thread())
            });
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        Ok(Frame {
            x,
            y,
            width,
            height,
            pixels: result?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crop_handles_negative_origin_and_clamps() {
        // شاشتان: اليسرى تبدأ عند x = -2، والصورة 4×2، وكل بكسل قيمته رقم عموده
        let mut pixels = Vec::new();
        for _row in 0..2 {
            for col in 0..4u8 {
                pixels.extend_from_slice(&[col, col, col, 0]);
            }
        }
        let frame = Frame {
            x: -2,
            y: 0,
            width: 4,
            height: 2,
            pixels,
        };
        let (w, h, out) = frame.crop(RECT {
            left: -1,
            top: 0,
            right: 1,
            bottom: 5,
        });
        assert_eq!((w, h), (2, 2));
        assert_eq!(
            out,
            [1, 1, 1, 255, 2, 2, 2, 255, 1, 1, 1, 255, 2, 2, 2, 255]
        );
        assert_eq!(
            frame
                .crop(RECT {
                    left: 10,
                    top: 0,
                    right: 20,
                    bottom: 1
                })
                .0,
            0
        );
    }
}
