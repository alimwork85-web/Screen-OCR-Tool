// قراءة النص بمحرك Windows.Media.Ocr، وترتيب الكلمات بخوارزمية Bidi-Run، وتنظيف النص كما في v2 (clean_text)

use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
use windows::{
    Globalization::Language,
    Graphics::Imaging::{BitmapAlphaMode, BitmapPixelFormat, SoftwareBitmap},
    Media::Ocr::OcrEngine,
    Storage::Streams::DataWriter,
    Win32::System::Threading::CREATE_NO_WINDOW,
    core::{Error, HSTRING, Result},
};

/// نسخة Tesseract العامة في Program Files؛ نسخة المستخدم تُجرَّب قبلها.
const SYSTEM_TESSERACT: &str = r"C:\Program Files\Tesseract-OCR\tesseract.exe";
/// يمنع تصادم ملفات BMP المؤقتة بين قراءتين متوازيتين.
static TEMP_FILE: AtomicU64 = AtomicU64::new(0);

pub fn has_arabic(text: &str) -> bool {
    text.chars().any(|c| ('\u{0600}'..='\u{06FF}').contains(&c))
}

/// Bidi-Run: كلمات السطر (نص، x) بترتيب منطقي.
/// السطر العربي يُرتَّب حسب x تنازليًا (من اليمين)، ثم يعود كل مقطع متتالٍ من الكلمات اللاتينية والأرقام
/// إلى ترتيبه من اليسار لليمين. السطر بلا عربية يُرتَّب حسب x تصاعديًا.
/// حد معروف: «45 SAR» و«SAR 45» تظهران بالشكل نفسه في السطر العربي، فلا يُعرف الأصل من الصورة.
pub fn bidi_run(words: &[(String, f32)]) -> String {
    let mut sorted: Vec<&(String, f32)> = words.iter().collect();
    if !words.iter().any(|(text, _)| has_arabic(text)) {
        sorted.sort_by(|a, b| a.1.total_cmp(&b.1));
        return sorted
            .iter()
            .map(|(text, _)| text.as_str())
            .collect::<Vec<_>>()
            .join(" ");
    }
    sorted.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (mut ordered, mut run): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    for (text, _) in sorted {
        if has_arabic(text) {
            ordered.extend(run.drain(..).rev());
            ordered.push(text);
        } else {
            run.push(text);
        }
    }
    ordered.extend(run.drain(..).rev());
    ordered.join(" ")
}

/// في النص العربي قد يخرج القوس مقلوبًا: ')476 ميغابايت)' ← '(476 ميغابايت)' (نقل fix_brackets من v2).
fn fix_brackets(line: &str) -> String {
    let mut line: Vec<char> = line.chars().collect();
    for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
        let count = |l: &[char], ch: char| l.iter().filter(|&&c| c == ch).count();
        if count(&line, open) == count(&line, close) {
            continue;
        }
        let original = line.clone();
        let mut depth = 0;
        for i in 0..line.len() {
            if original[i] == open {
                depth += 1;
            } else if original[i] == close {
                if depth > 0 {
                    depth -= 1;
                } else if original[i + 1..].contains(&close) {
                    line[i] = open;
                    depth += 1;
                }
            }
        }
        // '(خصم 15(' ← '(خصم 15)'
        if let Some(j) = line.iter().rposition(|&c| c == open)
            && count(&line, open) > count(&line, close)
            && j > 0
            && !line[j..].contains(&close)
        {
            line[j] = close;
        }
    }
    line.into_iter().collect()
}

/// يحذف علامات الاتجاه، ويصلح الأقواس، ويضغط المسافات في كل سطر.
pub fn clean_text(text: &str) -> String {
    let is_mark = |c: char| matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}');
    let text: String = text.chars().filter(|&c| !is_mark(c)).collect();
    text.split('\n')
        .map(|line| {
            fix_brackets(line)
                .split([' ', '\t'])
                .filter(|w| !w.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// للتجربة فقط: OCR_TOOL_NO_AR=1 في نسخة التطوير يحاكي غياب حزمة العربية.
fn no_arabic_env() -> bool {
    cfg!(debug_assertions) && std::env::var("OCR_TOOL_NO_AR").is_ok_and(|value| value == "1")
}

/// هل حزمة OCR العربية مثبتة في Windows؟ النافذة والنواة تسألان هذا قبل عرض التوجيه.
pub fn arabic_available() -> bool {
    if no_arabic_env() {
        return false;
    }
    Language::CreateLanguage(&HSTRING::from("ar-SA"))
        .and_then(|language| OcrEngine::IsLanguageSupported(&language))
        .unwrap_or(false)
}

/// Tesseract لا يُنزَّل مع التطبيق: نقبل نسخة موجودة فقط، وبشرط وجود tessdata\ara.traineddata.
fn tesseract_ready(exe: &Path) -> bool {
    exe.is_file()
        && exe
            .with_file_name("tessdata")
            .join("ara.traineddata")
            .is_file()
}

/// يفصل جذر AppData ومسار نسخة Program Files حتى يُختبر الترتيب دون لمس مسارات الجهاز.
fn tesseract_in(appdata: Option<&Path>, system_exe: &Path) -> Option<PathBuf> {
    let user_exe = appdata.map(|root| {
        root.join("OCR_Tool")
            .join("tesseract")
            .join("tesseract.exe")
    });
    user_exe
        .into_iter()
        .chain([system_exe.to_path_buf()])
        .find(|exe| tesseract_ready(exe))
}

/// أول Tesseract صالح على القرص: نسخة المستخدم ثم نسخة التثبيت العام، أو None.
pub fn tesseract_path() -> Option<PathBuf> {
    tesseract_in(
        std::env::var_os("APPDATA").map(PathBuf::from).as_deref(),
        Path::new(SYSTEM_TESSERACT),
    )
}

/// يقرأ الصورة بلغة tag، أو None إن لم تكن حزمة اللغة مثبّتة.
fn read_with(bitmap: &SoftwareBitmap, tag: &str) -> Result<Option<String>> {
    // متغير التجربة يجعل مسار ar-SA يتصرف كأن الحزمة غائبة
    if tag == "ar-SA" && no_arabic_env() {
        return Ok(None);
    }
    let language = Language::CreateLanguage(&HSTRING::from(tag))?;
    if !OcrEngine::IsLanguageSupported(&language)? {
        return Ok(None);
    }
    let result = OcrEngine::TryCreateFromLanguage(&language)?
        .RecognizeAsync(bitmap)?
        .join()?;
    let mut lines = Vec::new();
    for line in result.Lines()? {
        let mut words = Vec::new();
        for word in line.Words()? {
            words.push((word.Text()?.to_string_lossy(), word.BoundingRect()?.X));
        }
        lines.push(bidi_run(&words));
    }
    Ok(Some(lines.join("\n")))
}

/// يبني BMP 24-بت من BGRA؛ Tesseract لا يقرأ BGRA من الذاكرة، و BMP يرتّب الصفوف من الأسفل للأعلى.
fn bgra_to_bmp(bgra: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || w > i32::MAX as usize || h > i32::MAX as usize {
        return None;
    }
    if bgra.len() < w.checked_mul(h)?.checked_mul(4)? {
        return None;
    }
    let row = w * 3;
    let stride = (row + 3) & !3; // BMP يُكمّل كل صف إلى مضاعف 4
    let image = stride * h;
    let mut bmp = Vec::with_capacity(54 + image);
    bmp.extend_from_slice(b"BM");
    bmp.extend_from_slice(&((54 + image) as u32).to_le_bytes());
    bmp.extend_from_slice(&0u32.to_le_bytes()); // محجوز
    bmp.extend_from_slice(&54u32.to_le_bytes()); // بداية البكسلات
    bmp.extend_from_slice(&40u32.to_le_bytes()); // حجم BITMAPINFOHEADER
    bmp.extend_from_slice(&(width as i32).to_le_bytes());
    bmp.extend_from_slice(&(height as i32).to_le_bytes()); // موجب: من الأسفل للأعلى
    bmp.extend_from_slice(&1u16.to_le_bytes()); // planes
    bmp.extend_from_slice(&24u16.to_le_bytes()); // بت لكل بكسل
    bmp.extend_from_slice(&0u32.to_le_bytes()); // BI_RGB بلا ضغط
    bmp.extend_from_slice(&(image as u32).to_le_bytes());
    bmp.extend_from_slice(&[0u8; 16]); // الدقة والألوان غير مستخدمة
    for y in (0..h).rev() {
        let start = y * w * 4;
        for x in 0..w {
            let pixel = start + x * 4;
            bmp.extend_from_slice(&bgra[pixel..pixel + 3]); // BGRA ← BGR
        }
        bmp.resize(bmp.len() + (stride - row), 0);
    }
    Some(bmp)
}

/// يشغّل Tesseract على ملف BMP مؤقت ويحذفه دائمًا؛ الخطأ يعني العودة إلى Windows OCR.
fn tesseract_read(
    exe: &Path,
    bgra: &[u8],
    width: u32,
    height: u32,
) -> std::result::Result<String, String> {
    let bmp =
        bgra_to_bmp(bgra, width, height).ok_or_else(|| "invalid image for BMP".to_string())?;
    let id = TEMP_FILE.fetch_add(1, Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!("ocr_tool_{}_{id}.bmp", std::process::id()));
    let result = (|| {
        std::fs::write(&path, bmp).map_err(|error| error.to_string())?;
        let output = std::process::Command::new(exe)
            .arg(&path)
            .arg("stdout")
            .args(["-l", "ara+eng", "--psm", "6"])
            .creation_flags(CREATE_NO_WINDOW.0) // بلا نافذة سوداء تظهر للمستخدم
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!("tesseract exited with {}", output.status));
        }
        let text = String::from_utf8(output.stdout).map_err(|error| error.to_string())?;
        // stdout على Windows ينتهي أسطرًا بـ \r\n، وهو ما لا يعالجه clean_text
        Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
    })();
    let _ = std::fs::remove_file(&path);
    result
}

/// يقرأ صورة BGRA (مضروبة مسبقًا) ويعيد نصًا نظيفًا.
/// ar-SA أولًا لأنه وحده يقرأ السطر المختلط؛ وإن لم يظهر حرف عربي نعيد القراءة بـ en-US لأنه أدق في الإنجليزي.
/// لا تُستدعى من خيط الواجهة: الانتظار (join) يعطّل حلقة الرسائل.
pub fn recognize(bgra: &[u8], width: u32, height: u32) -> Result<String> {
    if width.max(height) > OcrEngine::MaxImageDimension()? {
        return Err(Error::new(
            windows::Win32::Foundation::E_INVALIDARG,
            "image too large for Windows OCR",
        ));
    }
    let writer = DataWriter::new()?;
    writer.WriteBytes(bgra)?;
    let bitmap = SoftwareBitmap::CreateCopyWithAlphaFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Bgra8,
        width as i32,
        height as i32,
        BitmapAlphaMode::Premultiplied,
    )?;
    // حزمة العربية غائبة: Tesseract الموجود مسبقًا بديلها، وإن فشل نكمل بـ en-US
    if !arabic_available()
        && let Some(exe) = tesseract_path()
    {
        match tesseract_read(&exe, bgra, width, height) {
            Ok(text) => return Ok(clean_text(&text)),
            Err(error) => log!("tesseract: {error}"),
        }
    }
    let arabic = read_with(&bitmap, "ar-SA")?;
    if arabic.as_deref().is_none_or(|text| !has_arabic(text))
        && let Some(english) = read_with(&bitmap, "en-US")?.filter(|text| !text.trim().is_empty())
    {
        return Ok(clean_text(&english));
    }
    match arabic {
        Some(text) => Ok(clean_text(&text)),
        // مسار إنقاذ غياب ar-SA وen-US معًا يأتي في بند مستقل
        None => Err(Error::new(
            windows::Win32::Foundation::E_FAIL,
            "no Windows OCR language installed",
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(list: &[(&str, f32)]) -> Vec<(String, f32)> {
        list.iter().map(|(t, x)| (t.to_string(), *x)).collect()
    }

    #[test]
    fn bidi_run_orders_mixed_arabic_line() {
        // كما تعرضه الشاشة: «الاسم:» يمينًا ثم «Ali Alhumedi» على يساره
        let line = words(&[("Ali", 10.0), ("Alhumedi", 60.0), ("الاسم:", 200.0)]);
        assert_eq!(bidi_run(&line), "الاسم: Ali Alhumedi");
        let line = words(&[
            ("الفأرة", 0.0),
            ("اسحب", 80.0),
            ("ثم", 150.0),
            ("Ctrl+Shift+X", 190.0),
            ("اضغط", 400.0),
        ]);
        assert_eq!(bidi_run(&line), "اضغط Ctrl+Shift+X ثم اسحب الفأرة");
        let line = words(&[
            ("24H2", 0.0),
            ("الإصدار", 60.0),
            ("إلى", 140.0),
            ("Windows", 180.0),
            ("11", 280.0),
            ("تحديث", 320.0),
            ("تم", 400.0),
        ]);
        assert_eq!(bidi_run(&line), "تم تحديث Windows 11 إلى الإصدار 24H2");
    }

    #[test]
    fn bidi_run_handles_line_edges() {
        // عربية فقط: من اليمين لليسار
        let line = words(&[("العالم", 0.0), ("مرحبا", 90.0)]);
        assert_eq!(bidi_run(&line), "مرحبا العالم");
        // المقطع اللاتيني في أول السطر العربي (أقصى اليمين) يبقى بترتيبه
        let line = words(&[("جديد", 0.0), ("OCR", 100.0), ("Tool", 160.0)]);
        assert_eq!(bidi_run(&line), "OCR Tool جديد");
        // كلمة واحدة تبقى كما هي
        assert_eq!(bidi_run(&words(&[("نص", 5.0)])), "نص");
    }

    #[test]
    fn bidi_run_keeps_latin_line_left_to_right() {
        let line = words(&[
            ("total:", 90.0),
            ("Invoice", 0.0),
            ("SAR", 300.0),
            ("1,250.00", 160.0),
        ]);
        assert_eq!(bidi_run(&line), "Invoice total: 1,250.00 SAR");
        assert_eq!(bidi_run(&[]), "");
    }

    #[test]
    fn clean_text_matches_v2() {
        assert_eq!(clean_text(")476 ميغابايت)"), "(476 ميغابايت)");
        assert_eq!(clean_text("(خصم 15("), "(خصم 15)");
        assert_eq!(clean_text("\u{200F}  a \t  b \n\n c  "), "a b\n\nc");
        assert_eq!(clean_text("(ok) [x]"), "(ok) [x]");
    }

    #[test]
    fn bmp_writer_has_header_padding_and_bottom_up_rows() {
        // 3×2: كل صف 9 بايت فيُكمَّل إلى 12
        let pixels = [
            // الصف العلوي: أحمر، أخضر، أزرق (BGRA)
            0, 0, 255, 255, 0, 255, 0, 255, 255, 0, 0, 255,
            // الصف السفلي: أبيض، رمادي، أسود
            255, 255, 255, 255, 128, 128, 128, 255, 0, 0, 0, 255,
        ];
        let bmp = bgra_to_bmp(&pixels, 3, 2).unwrap();
        assert_eq!(&bmp[0..2], b"BM");
        assert_eq!(
            u32::from_le_bytes(bmp[2..6].try_into().unwrap()) as usize,
            bmp.len()
        );
        assert_eq!(u32::from_le_bytes(bmp[10..14].try_into().unwrap()), 54);
        assert_eq!(u32::from_le_bytes(bmp[14..18].try_into().unwrap()), 40);
        assert_eq!(i32::from_le_bytes(bmp[18..22].try_into().unwrap()), 3);
        assert_eq!(i32::from_le_bytes(bmp[22..26].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(bmp[28..30].try_into().unwrap()), 24);
        assert_eq!(bmp.len(), 54 + 12 * 2);
        // الصف السفلي أولًا، ثم حشو 3 بايت
        assert_eq!(&bmp[54..57], &[255, 255, 255]);
        assert_eq!(&bmp[57..60], &[128, 128, 128]);
        assert_eq!(&bmp[60..63], &[0, 0, 0]);
        assert_eq!(&bmp[63..66], &[0, 0, 0]);
        // ثم الصف العلوي: أحمر، أخضر، أزرق بترتيب BMP
        assert_eq!(&bmp[66..69], &[0, 0, 255]);
        assert_eq!(&bmp[69..72], &[0, 255, 0]);
        assert_eq!(&bmp[72..75], &[255, 0, 0]);
        assert_eq!(&bmp[75..78], &[0, 0, 0]);
        assert!(bgra_to_bmp(&pixels, 3, 3).is_none());
    }

    // الدالة الداخلية بجذور مؤقتة: tesseract_path نفسها تقرأ APPDATA و Program Files الحقيقيين
    #[test]
    fn tesseract_path_prefers_user_copy_then_system() {
        let root = std::env::temp_dir().join(format!("ocr_tesseract_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let appdata = root.join("appdata");
        let system = root.join("program").join("tesseract.exe");
        let make = |exe: &Path| {
            let tessdata = exe.with_file_name("tessdata");
            std::fs::create_dir_all(&tessdata).unwrap();
            std::fs::write(exe, b"").unwrap();
            std::fs::write(tessdata.join("ara.traineddata"), b"").unwrap();
        };
        let user = appdata
            .join("OCR_Tool")
            .join("tesseract")
            .join("tesseract.exe");
        make(&user);
        make(&system);
        assert_eq!(
            tesseract_in(Some(&appdata), &system).as_deref(),
            Some(user.as_path())
        );
        // نسخة المستخدم ناقصة اللغة ← نسخة Program Files
        std::fs::remove_file(user.with_file_name("tessdata").join("ara.traineddata")).unwrap();
        assert_eq!(
            tesseract_in(Some(&appdata), &system).as_deref(),
            Some(system.as_path())
        );
        // لا نسخة صالحة ← None
        std::fs::remove_file(system.with_file_name("tessdata").join("ara.traineddata")).unwrap();
        assert!(tesseract_in(Some(&appdata), &system).is_none());
        std::fs::remove_dir_all(&root).unwrap();
    }

    // معيار البند 1 على عيّنات المشروع؛ OCR_BENCH_DIR يقيس مجلدًا آخر بالصيغة نفسها (صورة png مع txt) دون حد للنجاح
    #[test]
    fn bench_samples() {
        unsafe {
            windows::Win32::System::Com::CoInitializeEx(
                None,
                windows::Win32::System::Com::COINIT_MULTITHREADED,
            )
            .ok()
            .unwrap()
        };
        let default = concat!(env!("CARGO_MANIFEST_DIR"), "/../../tools/bench_samples");
        let dir: String = std::env::var("OCR_BENCH_DIR").unwrap_or(default.into());
        let normalize = |s: &str| {
            clean_text(s)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .collect::<Vec<_>>()
        };
        let cer = |truth: &str, hyp: &str| {
            let (a, b) = (normalize(truth), normalize(hyp));
            let mut prev: Vec<usize> = (0..=b.len()).collect();
            for (i, ca) in a.iter().enumerate() {
                let mut cur = vec![i + 1];
                for (j, cb) in b.iter().enumerate() {
                    cur.push(
                        (prev[j + 1] + 1)
                            .min(cur[j] + 1)
                            .min(prev[j] + (ca != cb) as usize),
                    );
                }
                prev = cur;
            }
            prev[b.len()] as f64 / a.len().max(1) as f64
        };
        let mut names: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| {
                let name = e.unwrap().file_name().into_string().unwrap();
                name.strip_suffix(".png").map(str::to_string)
            })
            .collect();
        names.sort();
        for name in names {
            let truth = std::fs::read_to_string(format!("{dir}/{name}.txt")).unwrap();
            let (w, h, pixels) = crate::icons::decode_png(
                &std::fs::read(format!("{dir}/{name}.png")).unwrap(),
                None,
            )
            .unwrap();
            let start = std::time::Instant::now();
            let text = recognize(&pixels, w, h).unwrap();
            let ms = start.elapsed().as_secs_f64() * 1000.0;
            let score = cer(&truth, &text);
            println!("{name:12} CER {score:.3} {ms:6.1} ms  {text:?}");
            // العيّنتان mixed_1/2 في المشروع مرسومتان من اليسار لليمين (ليستا شكل شاشة حقيقية)، فلا تُحاسبان
            if dir == default && !name.starts_with("mixed_") {
                assert!(score <= 0.12, "{name}: CER {score:.3}");
            }
        }
    }
}
