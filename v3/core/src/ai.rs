// قراءة دقيقة للصورة نفسها بنموذج رؤية محلي عبر Ollama، بلا مكتبات إضافية: HTTP بسيط، PNG عبر WIC، وbase64

use std::{
    io::{Read, Write},
    net::{SocketAddr, TcpStream},
    ptr,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Graphics::Imaging::*,
        System::Com::{
            CLSCTX_INPROC_SERVER, CoCreateInstance, STATFLAG_DEFAULT, STATSTG, STREAM_SEEK_SET,
            StructuredStorage::IPropertyBag2,
        },
        UI::Shell::SHCreateMemStream,
    },
    core::Interface,
};

const HOST: &str = "127.0.0.1:11434";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
const DETECT_TIMEOUT: Duration = Duration::from_secs(2);
const READ_TIMEOUT: Duration = Duration::from_secs(120);
const CACHE_TTL: Duration = Duration::from_secs(60);
const PROMPT: &str = "Transcribe all the text in this image exactly as written, in its original language (Arabic or English). Keep the line breaks. Do not translate, explain or add anything.";

/// جواب Ollama المخزّن 60 ثانية: (وقت الفحص، النموذج أو None) كما يفعل v2 مع installed_models.
static MODEL_CACHE: Mutex<Option<(Instant, Option<String>)>> = Mutex::new(None);

pub(crate) struct HttpResponse {
    status: u16,
    pub(crate) body: String,
}

/// أول نموذج بصري مثبت بالترتيب المطلوب، أو None إن لم يكن Ollama يعمل.
pub fn vision_model() -> Option<String> {
    let mut cache = MODEL_CACHE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((at, model)) = cache.as_ref()
        && at.elapsed() < CACHE_TTL
    {
        return model.clone();
    }
    let model = detect_model();
    *cache = Some((Instant::now(), model.clone()));
    model
}

/// يقرأ الصورة المحفوظة ويعيد نصها نظيفًا كما في Windows OCR.
pub fn read_image(model: &str, bgra: &[u8], width: u32, height: u32) -> Result<String, String> {
    let png = encode_png(bgra, width, height)?;
    let body = serde_json::json!({
        "model": model,
        "stream": false,
        "think": false,
        "options": { "temperature": 0 },
        "messages": [{
            "role": "user",
            "content": PROMPT,
            "images": [base64_encode(&png)],
        }],
    })
    .to_string();
    let response = request("POST", "/api/chat", Some(&body), READ_TIMEOUT)?;
    let answer: serde_json::Value = serde_json::from_str(&response.body)
        .map_err(|error| format!("invalid chat response: {error}"))?;
    let content = answer["message"]["content"]
        .as_str()
        .ok_or_else(|| "no message content".to_string())?;
    Ok(crate::ocr::clean_text(content))
}

/// فحص كامل: المثبت من /api/tags، ثم /api/show لكل مرشح بالترتيب حتى أول نموذج بصري.
fn detect_model() -> Option<String> {
    let tags = request("GET", "/api/tags", None, DETECT_TIMEOUT).ok()?;
    let installed = installed_models(&tags.body);
    let mut probed = Vec::new();
    for name in candidate_order(&installed) {
        // نفحص بالترتيب ونتوقف عند أول بصري، فلا نرسل show لكل النماذج المثبتة
        probed.push((name.clone(), capabilities(&name)));
        if let Some(model) = choose_model(&probed) {
            return Some(model);
        }
    }
    None
}

/// ترتيب المرشحين: المفضلان، ثم qwen2.5vl، ثم بقية المثبتة بترتيب Ollama.
fn candidate_order(installed: &[String]) -> Vec<String> {
    let preferred = ["gemma4:e4b", "gemma3:4b"];
    let mut order: Vec<String> = preferred
        .iter()
        .filter(|name| installed.iter().any(|model| model == *name))
        .map(|name| name.to_string())
        .collect();
    for name in installed
        .iter()
        .filter(|name| name.starts_with("qwen2.5vl"))
    {
        if !order.contains(name) {
            order.push(name.clone());
        }
    }
    for name in installed {
        if !order.contains(name) {
            order.push(name.clone());
        }
    }
    order
}

/// يختار أول نموذج قدراته "vision" من قائمة (اسم، قدرات)؛ دالة نقية تُختبر بلا شبكة.
fn choose_model(models: &[(String, Vec<String>)]) -> Option<String> {
    let has_vision = |name: &str| {
        models.iter().any(|(model, capabilities)| {
            model == name
                && capabilities
                    .iter()
                    .any(|capability| capability.eq_ignore_ascii_case("vision"))
        })
    };
    for name in ["gemma4:e4b", "gemma3:4b"] {
        if has_vision(name) {
            return Some(name.to_string());
        }
    }
    models
        .iter()
        .find(|(name, capabilities)| {
            name.starts_with("qwen2.5vl")
                && capabilities
                    .iter()
                    .any(|capability| capability.eq_ignore_ascii_case("vision"))
        })
        .or_else(|| {
            models.iter().find(|(_, capabilities)| {
                capabilities
                    .iter()
                    .any(|capability| capability.eq_ignore_ascii_case("vision"))
            })
        })
        .map(|(name, _)| name.clone())
}

fn installed_models(body: &str) -> Vec<String> {
    serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|value| value["models"].as_array().cloned())
        .map(|models| {
            models
                .iter()
                .filter_map(|model| {
                    model["name"]
                        .as_str()
                        .or_else(|| model["model"].as_str())
                        .map(str::to_string)
                })
                .collect()
        })
        .unwrap_or_default()
}

fn capabilities(name: &str) -> Vec<String> {
    let body = serde_json::json!({ "model": name }).to_string();
    let Ok(response) = request("POST", "/api/show", Some(&body), DETECT_TIMEOUT) else {
        return Vec::new();
    };
    serde_json::from_str::<serde_json::Value>(&response.body)
        .ok()
        .and_then(|value| value["capabilities"].as_array().cloned())
        .map(|capabilities| {
            capabilities
                .iter()
                .filter_map(|capability| capability.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// طلب HTTP/1.0 وقراءة الجواب حتى إغلاق الاتصال (Ollama لا يستعمل chunked مع 1.0).
pub(crate) fn request(
    method: &str,
    path: &str,
    body: Option<&str>,
    timeout: Duration,
) -> Result<HttpResponse, String> {
    let address = SocketAddr::from(([127, 0, 0, 1], 11434));
    let mut stream =
        TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).map_err(|error| error.to_string())?;
    stream
        .set_read_timeout(Some(timeout))
        .map_err(|error| error.to_string())?;
    stream
        .set_write_timeout(Some(timeout))
        .map_err(|error| error.to_string())?;

    let mut head = format!("{method} {path} HTTP/1.0\r\nHost: {HOST}\r\nConnection: close\r\n");
    if let Some(body) = body {
        head.push_str("Content-Type: application/json\r\n");
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream
        .write_all(head.as_bytes())
        .map_err(|error| error.to_string())?;
    if let Some(body) = body {
        stream
            .write_all(body.as_bytes())
            .map_err(|error| error.to_string())?;
    }

    let mut raw = Vec::new();
    stream
        .read_to_end(&mut raw)
        .map_err(|error| error.to_string())?;
    let response = parse_response(&raw)?;
    if response.status != 200 {
        let text = response.body.trim();
        return Err(if text.is_empty() {
            format!("HTTP {}", response.status)
        } else {
            text.to_string()
        });
    }
    Ok(response)
}

/// يفصل سطر الحالة والترويسات عن الجسم؛ الجسم نص UTF-8 حتى إغلاق الاتصال.
fn parse_response(raw: &[u8]) -> Result<HttpResponse, String> {
    let split = raw
        .windows(4)
        .position(|window| window == b"\r\n\r\n")
        .ok_or_else(|| "invalid HTTP response".to_string())?;
    let head = std::str::from_utf8(&raw[..split]).map_err(|_| "invalid HTTP header".to_string())?;
    let status_line = head.lines().next().unwrap_or_default();
    if !status_line.starts_with("HTTP/") {
        return Err("invalid HTTP status line".to_string());
    }
    let status = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|code| code.parse::<u16>().ok())
        .ok_or_else(|| "invalid HTTP status".to_string())?;
    let body = String::from_utf8_lossy(&raw[split + 4..])
        .trim()
        .to_string();
    Ok(HttpResponse { status, body })
}

/// PNG من BGRA عبر WIC في نهر ذاكرة؛ نقرأه بعد Commit لنرسله base64.
fn encode_png(bgra: &[u8], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let expected = (width as usize)
        .checked_mul(height as usize)
        .and_then(|pixels| pixels.checked_mul(4))
        .ok_or_else(|| "invalid image size".to_string())?;
    if width == 0 || height == 0 || bgra.len() < expected {
        return Err("invalid image".to_string());
    }
    unsafe {
        let factory: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)
                .map_err(|error| format!("WIC factory: {error}"))?;
        let stream = SHCreateMemStream(None).ok_or_else(|| "WIC stream".to_string())?;
        let encoder = factory
            .CreateEncoder(&GUID_ContainerFormatPng, ptr::null())
            .map_err(|error| format!("PNG encoder: {error}"))?;
        encoder
            .Initialize(&stream, WICBitmapEncoderNoCache)
            .map_err(|error| format!("PNG stream: {error}"))?;
        let mut frame: Option<IWICBitmapFrameEncode> = None;
        let mut options: Option<IPropertyBag2> = None;
        encoder
            .CreateNewFrame(&mut frame, &mut options)
            .map_err(|error| format!("PNG frame: {error}"))?;
        let frame = frame.ok_or_else(|| "PNG frame".to_string())?;
        frame
            .Initialize(None::<&IPropertyBag2>)
            .map_err(|error| format!("PNG frame init: {error}"))?;
        frame
            .SetSize(width, height)
            .map_err(|error| format!("PNG size: {error}"))?;

        let bitmap = factory
            .CreateBitmapFromMemory(
                width,
                height,
                &GUID_WICPixelFormat32bppBGRA,
                width * 4,
                bgra,
            )
            .map_err(|error| format!("PNG bitmap: {error}"))?;
        let mut format = GUID_WICPixelFormat32bppBGRA;
        frame
            .SetPixelFormat(&mut format)
            .map_err(|error| format!("PNG format: {error}"))?;
        let source: IWICBitmapSource = if format == GUID_WICPixelFormat32bppBGRA {
            bitmap
                .cast()
                .map_err(|error| format!("PNG source: {error}"))?
        } else {
            WICConvertBitmapSource(&format, &bitmap)
                .map_err(|error| format!("PNG convert: {error}"))?
        };
        frame
            .WriteSource(&source, ptr::null())
            .map_err(|error| format!("PNG write: {error}"))?;
        frame
            .Commit()
            .map_err(|error| format!("PNG commit: {error}"))?;
        encoder
            .Commit()
            .map_err(|error| format!("PNG finish: {error}"))?;

        let mut stat = STATSTG::default();
        stream
            .Stat(&mut stat, STATFLAG_DEFAULT)
            .map_err(|error| format!("PNG stat: {error}"))?;
        stream
            .Seek(0, STREAM_SEEK_SET, None)
            .map_err(|error| format!("PNG seek: {error}"))?;
        let mut bytes = vec![0u8; stat.cbSize as usize];
        let mut read = 0u32;
        stream
            .Read(
                bytes.as_mut_ptr().cast(),
                bytes.len() as u32,
                Some(&mut read as *mut u32),
            )
            .ok()
            .map_err(|error| format!("PNG read: {error}"))?;
        bytes.truncate(read as usize);
        Ok(bytes)
    }
}

/// base64 قياسي (RFC 4648) بلا مكتبة: ثلاث بايتات إلى أربعة أحرف مع '=' للناقص.
fn base64_encode(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let bytes = [
            chunk[0],
            chunk.get(1).copied().unwrap_or_default(),
            chunk.get(2).copied().unwrap_or_default(),
        ];
        let value = ((bytes[0] as u32) << 16) | ((bytes[1] as u32) << 8) | bytes[2] as u32;
        out.push(TABLE[(value >> 18) as usize & 63] as char);
        out.push(TABLE[(value >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(value >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[value as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn models(list: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
        list.iter()
            .map(|(name, capabilities)| {
                (
                    name.to_string(),
                    capabilities.iter().map(|cap| cap.to_string()).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn base64_matches_rfc4648_vectors() {
        for (input, expected) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(base64_encode(input.as_bytes()), expected, "{input:?}");
        }
        assert_eq!(base64_encode(&[0, 255, 128]), "AP+A");
    }

    #[test]
    fn parses_status_line_headers_and_body() {
        let raw = b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: 7\r\n\r\n{\"a\":1}";
        let response = parse_response(raw).unwrap();
        assert_eq!(response.status, 200);
        assert_eq!(response.body, "{\"a\":1}");

        let raw = b"HTTP/1.1 404 Not Found\r\n\r\nmodel not found";
        let response = parse_response(raw).unwrap();
        assert_eq!(response.status, 404);
        assert_eq!(response.body, "model not found");

        assert!(parse_response(b"not http").is_err());
        assert!(parse_response(b"HTTP/1.1 OK\r\n\r\n").is_err());
    }

    #[test]
    fn chooses_vision_model_by_preferred_order() {
        let all = models(&[
            ("other:1", &["completion"]),
            ("visionary:7b", &["vision"]),
            ("qwen2.5vl:7b", &["completion", "vision"]),
            ("gemma3:4b", &["vision"]),
            ("gemma4:e4b", &["vision"]),
        ]);
        assert_eq!(choose_model(&all).as_deref(), Some("gemma4:e4b"));

        let no_gemma4: Vec<_> = all
            .iter()
            .filter(|(name, _)| name != "gemma4:e4b")
            .cloned()
            .collect();
        assert_eq!(choose_model(&no_gemma4).as_deref(), Some("gemma3:4b"));

        let no_gemma3: Vec<_> = no_gemma4
            .iter()
            .filter(|(name, _)| name != "gemma3:4b")
            .cloned()
            .collect();
        assert_eq!(choose_model(&no_gemma3).as_deref(), Some("qwen2.5vl:7b"));

        let qwen_plain = models(&[
            ("qwen2.5vl:3b", &["completion"]),
            ("visionary:7b", &["vision"]),
        ]);
        assert_eq!(choose_model(&qwen_plain).as_deref(), Some("visionary:7b"));

        let none = models(&[
            ("gemma4:e4b", &["completion"]),
            ("text:1b", &["completion"]),
        ]);
        assert_eq!(choose_model(&none), None);
        assert_eq!(choose_model(&[]), None);
    }

    #[test]
    fn orders_candidates_preferred_then_qwen_then_rest() {
        let installed = vec![
            "other:1".to_string(),
            "gemma3:4b".to_string(),
            "qwen2.5vl:3b".to_string(),
            "gemma4:e4b".to_string(),
        ];
        assert_eq!(
            candidate_order(&installed),
            vec![
                "gemma4:e4b".to_string(),
                "gemma3:4b".to_string(),
                "qwen2.5vl:3b".to_string(),
                "other:1".to_string(),
            ]
        );
    }
}
