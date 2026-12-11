// ترجمة نص OCR كما في v2: Google أولًا، ثم نموذج Ollama محلي عند تعذّر الاتصال.
// الشبكة معزولة في دوال خاصة، والمنطق القابل للاختبار (اللغة، الترميز، الفك، اختيار النموذج) نقي.

use std::{
    ffi::c_void,
    ptr,
    sync::Mutex,
    time::{Duration, Instant},
};
use windows::{
    Win32::Networking::WinHttp::*,
    core::{PCWSTR, w},
};

const GOOGLE_HOST: &str = "translate.googleapis.com";
const GOOGLE_PATH: &str = "/translate_a/single?client=gtx&sl=auto&tl=";
const GOOGLE_TIMEOUT: i32 = 8;
const OLLAMA_TIMEOUT: Duration = Duration::from_secs(90);
const TAGS_TIMEOUT: Duration = Duration::from_secs(2);
const CACHE_TTL: Duration = Duration::from_secs(60);

// الأدق أولًا في التجربة، ويُستخدم أول نموذج مثبّت منها (نفس ترتيب v2)
const OLLAMA_MODELS: [&str; 5] = [
    "gemma3:4b",
    "kaelri/hy-mt2",
    "gemma4:e4b",
    "llama3.1:8b",
    "qwen3:8b",
];

/// أسماء النماذج المثبتة كما قرأها /api/tags آخر مرة، مع وقت القراءة.
static OLLAMA_TAGS_CACHE: Mutex<Option<(Instant, Vec<String>)>> = Mutex::new(None);

/// مقبض WinHTTP يُغلق تلقائيًا عند الخروج من الدالة بأي مسار.
struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(handle: *mut c_void, name: &str) -> Result<Self, String> {
        if handle.is_null() {
            Err(format!("WinHTTP {name}"))
        } else {
            Ok(Self(handle))
        }
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}

/// اللغة الهدف كما في v2: العربي يُترجم إلى الإنجليزية، وغيره إلى العربية.
pub fn target_lang(text: &str) -> &'static str {
    let arabic = text
        .chars()
        .filter(|letter| ('\u{0600}'..='\u{06FF}').contains(letter))
        .count();
    let latin = text
        .chars()
        .filter(|letter| letter.is_ascii_alphabetic())
        .count();
    if arabic > 0 && arabic >= latin {
        "en"
    } else {
        "ar"
    }
}

/// Google أولًا؛ نجاحه يعيد النص والمصدر، وفشله يترك الفرصة لـ Ollama.
pub fn translate(text: &str, en: bool) -> Result<(String, String, &'static str), String> {
    let target = target_lang(text);
    if let Some(translated) = google_translate(text, target) {
        return Ok((translated, "Google".to_string(), target));
    }
    let Some(model) = ollama_model() else {
        return Err(if en {
            "Translation failed: no internet connection and Ollama is unavailable".to_string()
        } else {
            "تعذّرت الترجمة: لا اتصال بالإنترنت، وOllama غير متاح".to_string()
        });
    };
    if let Some(translated) = ollama_translate(text, target, &model) {
        return Ok((translated, format!("Ollama · {model}"), target));
    }
    Err(if en {
        format!("Translation failed: no internet connection and Ollama ({model}) did not respond")
    } else {
        format!("تعذّرت الترجمة: لا اتصال بالإنترنت، ولم يرد Ollama ({model})")
    })
}

/// رابط بحث Google: المسافات والأسطر تُختصر، والحد 500 حرف كما في v2 حتى لا يطول الرابط.
pub fn search_url(text: &str) -> Option<String> {
    let query = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if query.is_empty() {
        return None;
    }
    let query: String = query.chars().take(500).collect();
    Some(format!(
        "https://www.google.com/search?q={}",
        encode_component(&query)
    ))
}

/// طلب Google: النص في الجسم لا في الرابط حتى لا تطول العناوين أو تنكسر الأسطر.
fn google_translate(text: &str, target: &str) -> Option<String> {
    let body = format!("q={}", encode_component(text));
    let path = format!("{GOOGLE_PATH}{target}&dt=t");
    let response = winhttp_post(GOOGLE_HOST, &path, &body, GOOGLE_TIMEOUT).ok()?;
    parse_google(&response)
}

/// يطابق v2: يجمع أول عنصر نصي من كل مقطع، ويتجاهل المقاطع الفارغة أو null.
fn parse_google(body: &str) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(body).ok()?;
    let segments = value.get(0)?.as_array()?;
    let mut out = String::new();
    for segment in segments {
        if let Some(text) = segment
            .as_array()
            .and_then(|parts| parts.first())
            .and_then(serde_json::Value::as_str)
        {
            out.push_str(text);
        }
    }
    let out = out.trim();
    (!out.is_empty()).then(|| out.to_string())
}

/// الترميز المطابق لـ urllib.parse.urlencode في v2: المسافة +، والباقي %XX بحروف كبيرة.
fn encode_component(text: &str) -> String {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push('%');
                out.push(HEX[(byte >> 4) as usize] as char);
                out.push(HEX[(byte & 0x0F) as usize] as char);
            }
        }
    }
    out
}

/// أسماء النماذج من /api/tags مع كاش 60 ثانية كما في v2، والفشل يعني قائمة فارغة.
fn installed_models() -> Vec<String> {
    let mut cache = OLLAMA_TAGS_CACHE
        .lock()
        .unwrap_or_else(|error| error.into_inner());
    if let Some((at, names)) = cache.as_ref()
        && at.elapsed() < CACHE_TTL
    {
        return names.clone();
    }
    let names = crate::ai::request("GET", "/api/tags", None, TAGS_TIMEOUT)
        .ok()
        .map(|response| parse_tags(&response.body))
        .unwrap_or_default();
    *cache = Some((Instant::now(), names.clone()));
    names
}

fn parse_tags(body: &str) -> Vec<String> {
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

/// أول نموذج مفضّل مثبّت بقواعد v2: الاسم نفسه أو يبدأ بالمفضّل ثم ":".
fn ollama_model() -> Option<String> {
    choose_ollama_model(&installed_models())
}

fn choose_ollama_model(names: &[String]) -> Option<String> {
    for preferred in OLLAMA_MODELS {
        for name in names {
            if name == preferred
                || name
                    .strip_prefix(preferred)
                    .is_some_and(|rest| rest.starts_with(':'))
            {
                return Some(name.clone());
            }
        }
    }
    None
}

fn ollama_translate(text: &str, target: &str, model: &str) -> Option<String> {
    let language = match target {
        "ar" => "Arabic",
        "en" => "English",
        _ => return None,
    };
    let prompt = format!(
        "Translate the following text into {language}, without additional explanation. \
         Keep numbers, names and line breaks as they are.\n\n{text}"
    );
    let mut body = serde_json::json!({
        "model": model,
        "stream": false,
        "options": { "temperature": 0.2 },
        "messages": [{ "role": "user", "content": prompt }],
    });
    // qwen3 يضيع الوقت في التفكير إن لم يُوقَف صراحة، كما في v2
    if model.starts_with("qwen3") {
        body["think"] = serde_json::json!(false);
    }
    let body = body.to_string();
    let response = crate::ai::request("POST", "/api/chat", Some(&body), OLLAMA_TIMEOUT).ok()?;
    let answer: serde_json::Value = serde_json::from_str(&response.body).ok()?;
    let out = answer["message"]["content"].as_str()?.trim();
    (!out.is_empty()).then(|| out.to_string())
}

/// POST عبر WinHTTP؛ timeout واحد لكل مراحل الطلب كما يفعل urlopen في v2 تقريبًا.
fn winhttp_post(host: &str, path: &str, body: &str, timeout: i32) -> Result<String, String> {
    let host_wide: Vec<u16> = host.encode_utf16().chain([0]).collect();
    let path_wide: Vec<u16> = path.encode_utf16().chain([0]).collect();
    let headers: Vec<u16> = concat!(
        "User-Agent: Mozilla/5.0\r\n",
        "Content-Type: application/x-www-form-urlencoded;charset=utf-8\r\n"
    )
    .encode_utf16()
    .collect();

    unsafe {
        let session = HttpHandle::new(
            WinHttpOpen(
                w!("OCR Tool"),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ),
            "session",
        )?;
        WinHttpSetTimeouts(session.0, timeout, timeout, timeout, timeout)
            .map_err(|error| error.to_string())?;

        let connect = HttpHandle::new(
            WinHttpConnect(session.0, PCWSTR(host_wide.as_ptr()), 443, 0),
            "connect",
        )?;
        let request = HttpHandle::new(
            WinHttpOpenRequest(
                connect.0,
                w!("POST"),
                PCWSTR(path_wide.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            ),
            "request",
        )?;
        WinHttpSendRequest(
            request.0,
            Some(&headers),
            Some(body.as_ptr().cast()),
            body.len() as u32,
            body.len() as u32,
            0,
        )
        .map_err(|error| error.to_string())?;
        WinHttpReceiveResponse(request.0, ptr::null_mut()).map_err(|error| error.to_string())?;

        let mut status = 0u32;
        let mut status_len = size_of::<u32>() as u32;
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut status as *mut u32).cast()),
            &mut status_len,
            ptr::null_mut(),
        )
        .map_err(|error| error.to_string())?;
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }

        let mut raw = Vec::new();
        loop {
            let mut available = 0u32;
            WinHttpQueryDataAvailable(request.0, &mut available)
                .map_err(|error| error.to_string())?;
            if available == 0 {
                break;
            }
            let start = raw.len();
            raw.resize(start + available as usize, 0);
            let mut read = 0u32;
            WinHttpReadData(
                request.0,
                raw[start..].as_mut_ptr().cast(),
                available,
                &mut read,
            )
            .map_err(|error| error.to_string())?;
            raw.truncate(start + read as usize);
            if read == 0 {
                break;
            }
        }
        Ok(String::from_utf8_lossy(&raw).into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_language_matches_v2_counts() {
        assert_eq!(target_lang("مرحبا بالعالم"), "en");
        assert_eq!(target_lang("Hello world"), "ar");
        // العربية تساوي اللاتينية أو تزيد عليها فتُترجم إلى الإنجليزية
        assert_eq!(target_lang("مرحبا hello"), "en");
        assert_eq!(target_lang("مرحبا hello world"), "ar");
        assert_eq!(target_lang("12345"), "ar");
        assert_eq!(target_lang(""), "ar");
    }

    #[test]
    fn percent_encoding_matches_urlencode() {
        assert_eq!(
            encode_component("مرحبا بالعالم &=+"),
            "%D9%85%D8%B1%D8%AD%D8%A8%D8%A7+%D8%A8%D8%A7%D9%84%D8%B9%D8%A7%D9%84%D9%85+%26%3D%2B"
        );
        assert_eq!(encode_component("a b&c=d+e"), "a+b%26c%3Dd%2Be");
    }

    #[test]
    fn parses_google_segments_and_ignores_nulls() {
        let body = r#"[[["مرحبا","hello",null,null,10],null,[" بالعالم","world",null,null,10],[null,"bad"]],null,"en"]"#;
        assert_eq!(parse_google(body).as_deref(), Some("مرحبا بالعالم"));
        assert_eq!(parse_google(r#"[[[null,"x"]],null,"en"]"#), None);
        assert_eq!(parse_google("not json"), None);
    }

    #[test]
    fn chooses_ollama_model_in_v2_order() {
        let names = vec![
            "qwen3:8b:latest".to_string(),
            "llama3.1:8b".to_string(),
            "gemma3:4b:latest".to_string(),
            "kaelri/hy-mt2".to_string(),
        ];
        assert_eq!(
            choose_ollama_model(&names).as_deref(),
            Some("gemma3:4b:latest")
        );

        let names = vec![
            "other:1b".to_string(),
            "qwen3:8b".to_string(),
            "kaelri/hy-mt2:q4".to_string(),
        ];
        assert_eq!(
            choose_ollama_model(&names).as_deref(),
            Some("kaelri/hy-mt2:q4")
        );

        assert_eq!(choose_ollama_model(&["other:1b".to_string()]), None);
        assert_eq!(choose_ollama_model(&[]), None);
    }

    #[test]
    fn search_url_collapses_whitespace_and_cuts_to_500_chars() {
        assert_eq!(
            search_url("مرحبا\nبالعالم").as_deref(),
            Some(
                "https://www.google.com/search?q=%D9%85%D8%B1%D8%AD%D8%A8%D8%A7+%D8%A8%D8%A7%D9%84%D8%B9%D8%A7%D9%84%D9%85"
            )
        );
        assert_eq!(search_url("  \n\t "), None);
        assert_eq!(search_url(""), None);

        // 600 حرف عربي تُقص إلى 500 قبل الترميز، وكل حرف يرمز بـ 3 بايتات
        let query = search_url(&"ا".repeat(600)).unwrap();
        let encoded = query
            .strip_prefix("https://www.google.com/search?q=")
            .unwrap();
        assert_eq!(encoded.matches("%D8%A7").count(), 500);
    }
}
