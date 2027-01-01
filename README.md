<div align="center">

<img src="docs/banner.svg" alt="OCR Tool" width="100%">

![version](https://img.shields.io/badge/version-3.2.0-E5352B)
![platform](https://img.shields.io/badge/platform-Windows%2011-0F0F0F)
![rust](https://img.shields.io/badge/Rust-Tauri%202-B7410E)
![ocr](https://img.shields.io/badge/OCR-Windows%20OCR-0F0F0F)
![languages](https://img.shields.io/badge/languages-Arabic%20%7C%20English-0F0F0F)
![translate](https://img.shields.io/badge/translate-Google%20%7C%20Ollama-6B4FBB)
![developer](https://img.shields.io/badge/developer-Ali%20Alhumedi-0F0F0F)

**[English](#-english) · [العربية](#-العربية)**

### ⬇️ [تنزيل البرنامج (ملف EXE) · Download the app](https://github.com/alimwork85-web/Screen-OCR-Tool/releases/latest)

</div>

---

# 🇬🇧 English

<h2><img src="docs/headings/h2-about-en.svg" alt="About" width="100%"></h2>

**OCR Tool** is a small Windows app that turns any text you see on screen into copyable text. Press `Ctrl+Shift+X`, drag over the area, and the text (Arabic and English) is extracted and copied to your clipboard, ready to paste.

Handy for text inside images, scanned PDFs, videos, apps that don't let you select text, or screenshots.

Version 3 is a rewrite in Rust: one EXE file with no folder to unpack. Recognition runs **locally on your machine** with the OCR engine built into Windows. Text goes online only when you press **Translate** (to Google); without a connection it is translated locally with [Ollama](https://ollama.com) if installed.

<h2><img src="docs/headings/h2-shots-en.svg" alt="Screenshots" width="100%"></h2>

<p align="center"><img src="docs/demo.gif" alt="Selecting text in an image, pasting it, then translating it" width="80%"></p>

<p align="center"><a href="https://github.com/alimwork85-web/Screen-OCR-Tool/releases/download/v3.1.0/ocr-tool.mp4">Watch the 30-second video</a></p>

<p align="center">
  <img src="docs/screenshots/v3-en-light.png" alt="English UI - light theme" width="48%">
  <img src="docs/screenshots/v3-en-dark.png" alt="English UI - dark theme" width="48%">
</p>

<h2><img src="docs/headings/h2-features-en.svg" alt="Features" width="100%"></h2>

| Feature | Details |
|---|---|
| ⚡ **Global hotkey** | `Ctrl+Shift+X` works from any app and can be changed with the **Change** button beside it; `Esc` cancels |
| 🖥️ **All monitors** | The selection overlay covers every connected display, including ones placed left of or above the primary |
| 📋 **Auto copy** | Extracted text goes to the clipboard as soon as it is ready |
| 🏷️ **Result card** | When the window is closed, a small card appears by the selected area to confirm the copy, with buttons to translate or open the window, then hides by itself |
| 🔤 **Mixed Arabic and English** | Each line keeps the right word order when it mixes Arabic with English words or numbers |
| 🌐 **Translate** | The **Translate** button translates the text (Arabic to English, anything else to Arabic) with Google, or locally with Ollama when offline. The translation appears beside the text and is copied |
| 🔎 **Search** | The **Search** button opens a Google search for the extracted text in your browser |
| ✨ **Selection menu** | Highlight part of the text and three buttons appear: Copy, Translate, Search, acting on the highlighted part only |
| 🤖 **Accurate read (AI)** | Optional: re-reads the last image with a local Ollama vision model, when one is installed |
| 🖼️ **Read from clipboard** | Read the text of a copied image (or an image file copied in Explorer) from a button in the window or the tray menu |
| 🔁 **Read last region** | `Ctrl+Shift+Z` or **Read last region** in the tray menu reads the last selected area again, and it is kept after a restart |
| 🕘 **Results history** | Every result is saved on your machine (`%APPDATA%\OCR_Tool\history.json`); click one to view and copy it again. Nothing is removed until you press **Clear history** and confirm |
| 🔔 **Runs in the background** | Lives in the notification area. The window opens from the tray icon or by running the EXE again, and closing it (X) only hides it |
| 🚀 **Start with Windows** | A checkbox in the window starts the app after you sign in to Windows |
| 🌗 **Light and dark theme** | Follows the Windows setting |
| ⬆️ **Upgrades from 2.4.1** | Reads and writes the same `settings.json` and `history.json`, so nothing is lost. Saves are atomic, and a damaged file is set aside as `.broken` instead of being overwritten |
| 🎨 **Arabic-first UI** | Arabic or English interface, right-to-left layout, the bundled Tajawal font, and Western digits (0-9) |

<h2><img src="docs/headings/h2-how-en.svg" alt="How it works" width="100%"></h2>

```mermaid
flowchart LR
    A["Ctrl+Shift+X<br/>or tray icon"] --> B["Selection overlay<br/>on all monitors"]
    B --> C["Drag to select<br/>a region"]
    C --> D["Windows OCR<br/>on your PC"]
    D --> E["Clipboard<br/>+ history + result card"]
```

The background part (tray, hotkeys, overlay, OCR) is plain Win32 and does not load a browser engine. The window is a separate WebView2 process that starts when you open it and exits 60 seconds after you close it.

<h2><img src="docs/headings/h2-usage-en.svg" alt="Usage" width="100%"></h2>

1. Run `OCR-Tool-3.2.0-windows.exe`. It settles in the notification area (you may need the `^` arrow to see hidden icons).
2. Press `Ctrl+Shift+X` from any app.
3. Drag to select the area containing the text. Press `Esc` to cancel.
4. Paste (`Ctrl+V`) anywhere. The text is on your clipboard.
5. To open the window (history, translation, settings): click the tray icon, choose **Open window** from its menu, or run the EXE again.
6. To quit completely: tray icon menu, then **Exit**.

<h2><img src="docs/headings/h2-requirements-en.svg" alt="Requirements" width="100%"></h2>

- **Windows 11** (tested on Windows 11 Pro). The window uses WebView2, which ships with Windows 11.
- **Arabic reading** needs the Windows Arabic OCR language pack. If it is missing, the window shows a bar with an **Install Arabic reading** button (it asks for administrator approval). If [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) is installed in `C:\Program Files\Tesseract-OCR`, it is used for Arabic until then.
- **Optional:** [Ollama](https://ollama.com) for offline translation (e.g. `ollama pull gemma3:4b`) and a vision model (e.g. `qwen2.5vl`) for the accurate read.

<h2><img src="docs/headings/h2-running-en.svg" alt="Running" width="100%"></h2>

<h3><img src="docs/headings/h3-prebuilt-en.svg" alt="Option 1: the prebuilt app" width="100%"></h3>

Download `OCR-Tool-3.2.0-windows.exe` from the [releases page](https://github.com/alimwork85-web/Screen-OCR-Tool/releases/latest), put it in any folder, and run it. Nothing to install or unpack.

<h3><img src="docs/headings/h3-build-en.svg" alt="Build the EXE yourself" width="100%"></h3>

Needs [Rust](https://rustup.rs) (stable, MSVC toolchain):

```bash
cd v3/core
cargo build --release
```

Output: `v3/core/target/release/ocr_core.exe`.

**Run the tests:**

```bash
cd v3/core
cargo test
```

<h2><img src="docs/headings/h2-layout-en.svg" alt="Project layout" width="100%"></h2>

```
v3/core/src/main.rs        background core: tray, hotkeys, capture flow, history
v3/core/src/overlay.rs     selection overlay (Direct2D + DirectComposition, per monitor)
v3/core/src/pill.rs        floating result card
v3/core/src/ocr.rs         Windows OCR, line ordering for mixed Arabic/English, table extraction, Tesseract fallback
v3/core/src/translate.rs   translation: Google first, then local Ollama
v3/core/src/ai.rs          accurate read with a local Ollama vision model
v3/core/src/window.rs      the window process (Tauri 2 + WebView2)
v3/core/ui/                the window's page (HTML, CSS, JS) and the Tajawal font
```

<h2><img src="docs/headings/h2-trouble-en.svg" alt="Troubleshooting" width="100%"></h2>

| Problem | Fix |
|---|---|
| No window after launch | Expected. Look for the icon in the notification area (the `^` arrow), or run the EXE again |
| Hotkey does not respond | Another app may hold the same shortcut; change it with the **Change** button. It may not work over windows running as Administrator |
| Arabic text is not read | Install Arabic reading from the bar in the window, then try again |
| Windows or antivirus warns on launch | The file is not code-signed, so SmartScreen may warn ("More info", then "Run anyway"). You can verify it by comparing the SHA-256 hash on the release page, or build it yourself |
| Translation does not work | It needs an internet connection, or Ollama running with a model. The first local translation can take a while as the model loads |

<h2><img src="docs/headings/h2-limits-en.svg" alt="Known limitations" width="100%"></h2>

- Windows only, tested on Windows 11 with one monitor at 150% scaling. Multi-monitor handling is covered by unit tests, not yet by a real multi-monitor setup.
- Arabic accuracy depends on image quality and font, and on the Windows OCR engine.
- The selection overlay is drawn by the CPU (WARP) instead of the graphics card, to keep the graphics driver out of memory; while dragging, the background process used 20 to 28% of one CPU core on a 1920×1200 screen. Larger screens have not been measured.
- Google translation sends the text online, and only when you press Translate.

**Measured** (release build, Windows 11 Pro, 1920×1200 at 150%):

| What | Result |
|---|---|
| EXE size | 3,592,192 bytes (3.43 MiB) |
| Start until the background part is ready | 41.2 ms (median of 5 runs) |
| Background process, idle | 2.8 MB private memory (17.0 MB working set) |
| Background process, after 3 reads | 10.0 MB private memory (44.0 MB working set) |
| Window open | window process 6.6 MB private + WebView2 processes |
| 70 s after closing the window | the window process and WebView2 have exited |

<h2><img src="docs/headings/h2-new-en.svg" alt="What's new" width="100%"></h2>

## What's new in 3.2.0

- **Copy text as table:** Windows OCR now detects multi-column tables from word positions (respecting Arabic RTL column order and empty cells) and formats them as tab-separated values ready to paste into Excel, Word, or Sheets. A **Table** button appears on the floating result card when a table is detected, and a **Copy as table** button is always available in the window.
- **Cleaner repository & licenses:** removed the unused 72 MB `vendor/tesseract/` binaries and archived v2.4.1 Python code to git tag `v2.4.1`, with `THIRD_PARTY_LICENSES.txt` updated to reflect v3 components.

## What's new in 3.1.0

- **Motion from selection to result:** the selected area leads into the result card or the window, and the card, window, history and menus open and close smoothly.
- **Late translations are ignored:** a translation that arrives after a newer capture no longer replaces the newer text or the clipboard; it is kept in the history.
- **Accurate read (AI):** the same fix, so a slow read no longer replaces a newer result.

## What's new in 3.0.0

- **Rewritten in Rust:** one EXE of about 3.4 MiB instead of a folder with Python and Tesseract; the background part starts in about 42 ms.
- **Windows OCR:** reading uses the engine built into Windows, with correct word order in lines that mix Arabic and English.
- **Result card** by the selected area when the window is closed, with Translate and Open window buttons.
- **Accurate read (AI)** with a local Ollama vision model (optional).
- **Clear history** asks for confirmation inside the window; a damaged settings or history file is set aside as `.broken`.
- Settings and history from 2.4.1 carry over as they are.

<p align="center"><img src="https://raw.githubusercontent.com/alimwork85-web/Screen-OCR-Tool/main/docs/perf-v3.svg" alt="Download size: 70.9 MB in 2.4.1 vs 3.6 MB in 3.0.0" width="80%"></p>

## What's new in 2.4.1

- **3D app icon:** the large icon sizes (256 and up, as seen in Explorer and on the desktop at large sizes) are now a 3D render of the same icon; small sizes stay flat so they stay sharp.
- **New social preview:** the repository preview image shows the 3D icon and the current version.

## What's new in 2.4.0

- **Rounded look:** buttons, shortcut chips, the reading-language switch and the text and history boxes now have rounded corners.
- **Clear selection:** while you drag, the selected area shows at full brightness and everything around it is dimmed.
- **Bigger text boxes:** the extracted text and the translation get about twice the height; the history shows 2 rows and scrolls for the rest.
- **Title bar:** follows the light or dark theme instead of the Windows accent colour (Windows 11).
- **Arabic word order:** labels that mix Arabic with Latin words, such as *Start with Windows* in Arabic, and history rows now read in the right order.
- **Checkbox:** *Start with Windows* uses a themed checkbox at the start of the line.

## What's new in 2.3.2

- **Tray menu icons:** every item in the notification-area menu now has an icon (capture, last region, clipboard, window, exit), next to its shortcut.

## What's new in 2.3.1

- **Bottom row:** *Start with Windows* now sits below the history, with a *Read last region* hint (`Ctrl+Shift+Z`) at the other end.
- **README:** a new banner, icon section headings and screenshots of the current interface.
- **Chart and social preview:** the performance chart and the repository preview use the new colours.

## What's new in 2.3.0

- **New look:** an ink-and-paper palette in light and dark themes, with one red signal for captured text and violet only for translations.
- **New app icon:** a selection frame with the captured line in red.
- **Result card:** a titled header with a status chip, and the Translate and Search buttons beside it.
- **Reading language:** a segmented selector instead of radio dots.
- **History:** a two-column table (time and text) with a tinted selected row; clicking the selected row copies it again.
- **Selection screen:** a red frame with corner handles, a live size badge and a hint bar.
- **Tray menu:** the actions first with their shortcuts, then Open window and Exit.

## What's new in 2.2.0

- **Start with Windows:** a checkbox adds the app to startup and fixes its path by itself if you move the folder.
- **Changeable capture hotkey:** a Change button beside the shortcut, with no-modifier combinations rejected and `Ctrl+Shift+Z` kept for the last region.
- **Read the last region:** `Ctrl+Shift+Z` or "Read last region" in the tray menu re-reads the last selection without dragging, and it survives restarts.
- **Bundled Tesseract engine:** the app works right after unzipping with no Tesseract install, with the Apache-2.0 notice inside the build.
- **Cleaner UI:** a dedicated icon for the reading-language row and another for the UI-language button, Arabic text aligned right automatically, and scrollbars that follow the dark theme.

## What's new in 2.1.0

- **Translate:** a Translate button using Google, switching automatically to Ollama on your PC when offline. The translation appears beside the text and is copied.
- **Search:** a Search button opens a Google search in your browser.
- **Selection menu:** highlight a word or part of the text to get Copy, Translate and Search for that part only.
- **Read an image from the clipboard:** from a button in the window or the tray menu.
- **History is saved:** it stays after closing until you clear it with the Clear history button.
- **Remembers your settings:** the reading language, plus arrows to collapse the shortcuts row and the language row.
- **Faster:** the two reads (prepared and original image) run in parallel, cutting reading time from 1.07 s to 0.63 s (about 40% faster) with the same result.
- **Single instance:** launching the app again shows the running copy.
- **Startup check:** a clear message when the Arabic or English language pack is missing from the bundled Tesseract.
- Automated tests (pytest) for the OCR pipeline.

<p align="center"><img src="https://raw.githubusercontent.com/alimwork85-web/Screen-OCR-Tool/main/docs/perf.svg" alt="Reading time: 1.07 s in 2.0.3 vs 0.63 s in 2.1.0" width="80%"></p>

## What's new in 2.0.3

- More accurate reading of text that mixes Arabic, English and numbers: the image is prepared before reading (dark text on a light background even in dark themes, and a suitable size for small and large text), and the more confident of the prepared and original image is picked automatically. In our tests character errors dropped from 17.5% to 10.3%, and reading is faster.
- Removes the invisible direction marks that were copied along with English words and confused pasting.
- Fixes mirrored brackets in Arabic text, e.g. `)476 MB)` → `(476 MB)`.

## What's new in 2.0.2

- The app now ships as a zipped folder instead of a single EXE. The single file unpacked itself into Temp on every launch and left a copy behind (about 65 MB) whenever it was killed or Windows shut down, piling up to gigabytes over time. The new build runs in place, leaves nothing behind, and starts faster.
- If you use a shortcut or start it with Windows, point it to `ocr_tool.exe` inside the new folder. You can delete old `_MEI` folders from `%TEMP%` while the app is closed.

## What's new in 2.0.1

- Fixed the taskbar button icon (it showed a blank page instead of the app icon).
- New `--show` launch option to start with the window visible (example: `ocr_tool.exe --show`).

## What's new in 2.0.0

- Runs from the notification area and starts hidden.
- Multi-monitor and display-scaling support.
- Reading-language choice and a recent-results history.
- New design: light and dark themes, icons, the Tajawal font, and a new app icon.
- Better recognition: downscaling large text and a retry mode.
- Fixes: window restored after a failed capture, no double overlays, UI no longer freezes while reading, error messages are not copied to the clipboard, and `Esc` works from any app.

<h2><img src="docs/headings/h2-credits-en.svg" alt="Credits" width="100%"></h2>

[Tauri](https://tauri.app) · [windows-rs](https://github.com/microsoft/windows-rs) · [serde_json](https://github.com/serde-rs/json) · Windows OCR (`Windows.Media.Ocr`) · [Tajawal](https://fonts.google.com/specimen/Tajawal) font under the SIL Open Font License (`v3/core/ui/fonts/OFL-Tajawal.txt`) · `THIRD_PARTY_LICENSES.txt`. Version 2.4.1 (Python) is archived at git tag `v2.4.1`.

<h2><img src="docs/headings/h2-license-en.svg" alt="License" width="100%"></h2>

Developed and published by **Ali Alhumedi**. © 2026 Ali Alhumedi.

[MIT](LICENSE). Free to use, modify and share, keeping the license notice. The Tajawal font has its own license (OFL).

**Tags:** #OCR #ArabicOCR #WindowsOCR #Rust #Tauri #Windows #ScreenshotToText #TextExtraction #Productivity #DarkMode #RTL #Translation #Ollama

---

# 🇸🇦 العربية

<h2><img src="docs/headings/h2-about-ar.svg" alt="نبذة عن البرنامج" width="100%"></h2>

**أداة قراءة النصوص من الشاشة (OCR Tool)** برنامج صغير لنظام Windows يحوّل أي نص تراه على الشاشة إلى نص قابل للنسخ. ضغطة واحدة على `Ctrl+Shift+X`، تحدّد المنطقة بالفأرة، فيُستخرج النص (عربي وإنجليزي) ويُنسخ إلى الحافظة مباشرة، جاهزاً للصق.

مفيد لنسخ نص من صورة، أو ملف PDF ممسوح ضوئياً، أو فيديو، أو برنامج لا يسمح بتحديد النص، أو لقطة شاشة.

الإصدار 3 مكتوب من جديد بلغة Rust: ملف EXE واحد بلا مجلد يُفك ضغطه. القراءة تتم **محلياً على جهازك** بمحرك OCR المدمج في Windows. لا يُرسل النص إلى الإنترنت إلا عند ضغطك زر **ترجمة** (إلى Google)، وإن لم يتوفر الاتصال يُترجم محلياً عبر [Ollama](https://ollama.com) إن كان مثبّتاً.

<h2><img src="docs/headings/h2-shots-ar.svg" alt="لقطات الواجهة" width="100%"></h2>

<p align="center"><img src="docs/demo.gif" alt="تحديد نص في صورة ولصقه ثم ترجمته" width="80%"></p>

<p align="center"><a href="https://github.com/alimwork85-web/Screen-OCR-Tool/releases/download/v3.1.0/ocr-tool.mp4">شاهد الفيديو (30 ثانية)</a></p>

<p align="center">
  <img src="docs/screenshots/v3-ar-light.png" alt="الواجهة العربية - الثيم الفاتح" width="48%">
  <img src="docs/screenshots/v3-ar-dark.png" alt="الواجهة العربية - الثيم الداكن" width="48%">
</p>

<h2><img src="docs/headings/h2-features-ar.svg" alt="المميزات" width="100%"></h2>

| الميزة | التفاصيل |
|---|---|
| ⚡ **اختصار عام** | `Ctrl+Shift+X` يعمل من أي برنامج، ويمكن تغييره بزر **تغيير** بجانبه، و`Esc` يلغي |
| 🖥️ **كل الشاشات** | طبقة التحديد تغطي كل الشاشات المتصلة، ومنها ما يقع يسار الشاشة الرئيسية أو فوقها |
| 📋 **نسخ تلقائي** | النص المستخرج يُنسخ إلى الحافظة فور جاهزيته |
| 🏷️ **بطاقة النتيجة** | حين تكون النافذة مغلقة تظهر بطاقة صغيرة قرب المنطقة المحددة تؤكد النسخ، فيها زرّا الترجمة وفتح النافذة، ثم تختفي وحدها |
| 🔤 **عربي وإنجليزي في سطر واحد** | كل سطر يحافظ على ترتيب كلماته الصحيح حين يخلط العربية بكلمات أو أرقام إنجليزية |
| 🌐 **ترجمة** | زر **ترجمة** يترجم النص (العربي إلى الإنجليزية، وغيره إلى العربية) عبر Google، أو محلياً عبر Ollama دون اتصال. تظهر الترجمة بجانب النص وتُنسخ |
| 🔎 **بحث** | زر **بحث** يفتح بحث Google عن النص المستخرج في المتصفح |
| ✨ **قائمة التحديد** | ظلّل جزءاً من النص فتظهر ثلاثة أزرار: نسخ، ترجمة، بحث، تعمل على الجزء المظلل فقط |
| 🤖 **قراءة دقيقة (AI)** | اختيارية: تعيد قراءة آخر صورة بنموذج رؤية محلي في Ollama إن كان مثبتاً |
| 🖼️ **قراءة من الحافظة** | قراءة نص صورة منسوخة (أو ملف صورة منسوخ من المستكشف) من زر في النافذة أو من قائمة الأيقونة |
| 🔁 **قراءة آخر منطقة** | `Ctrl+Shift+Z` أو **قراءة آخر منطقة** في قائمة الأيقونة يقرأ آخر منطقة محددة من جديد، وتبقى محفوظة بعد إعادة التشغيل |
| 🕘 **سجل النتائج** | كل نتيجة تُحفظ على جهازك (`%APPDATA%\OCR_Tool\history.json`)، اضغط على أي نتيجة لعرضها ونسخها. لا يُحذف شيء حتى تضغط **مسح السجل** وتؤكد |
| 🔔 **يعمل في الخلفية** | يبقى في منطقة الإشعارات. النافذة تُفتح من الأيقونة أو بتشغيل الملف مرة ثانية، وزر الإغلاق (X) يخفيها فقط |
| 🚀 **التشغيل مع Windows** | مربع اختيار في النافذة يشغّل البرنامج بعد تسجيل الدخول إلى Windows |
| 🌗 **ثيم فاتح وداكن** | يتبع إعداد Windows |
| ⬆️ **ترقية من 2.4.1** | يقرأ ويكتب ملفي `settings.json` و`history.json` نفسيهما، فلا يضيع شيء. الحفظ ذري، والملف التالف يُعزل باسم `.broken` بدل الكتابة فوقه |
| 🎨 **واجهة عربية أولاً** | واجهة عربية أو إنجليزية، واتجاه من اليمين لليسار، وخط Tajawal مرفق، وأرقام غربية (0-9) |

<h2><img src="docs/headings/h2-how-ar.svg" alt="كيف يعمل" width="100%"></h2>

```mermaid
flowchart RL
    A["Ctrl+Shift+X<br/>أو أيقونة الإشعارات"] --> B["طبقة التحديد<br/>على كل الشاشات"]
    B --> C["سحب لتحديد<br/>المنطقة"]
    C --> D["Windows OCR<br/>على جهازك"]
    D --> E["الحافظة<br/>+ السجل + بطاقة النتيجة"]
```

الجزء الذي يعمل في الخلفية (الأيقونة والاختصارات وطبقة التحديد والقراءة) مكتوب بـ Win32 مباشرة ولا يحمّل محرك متصفح. أما النافذة فعملية WebView2 منفصلة تبدأ عند فتحها وتنتهي بعد 60 ثانية من إغلاقها.

<h2><img src="docs/headings/h2-usage-ar.svg" alt="طريقة الاستخدام" width="100%"></h2>

1. شغّل `OCR-Tool-3.2.0-windows.exe`. يستقر في منطقة الإشعارات (قد تحتاج السهم `^` لرؤية الأيقونات المخفية).
2. اضغط `Ctrl+Shift+X` من أي برنامج.
3. حدّد بالسحب المنطقة التي فيها النص. `Esc` يلغي.
4. الصق (`Ctrl+V`) في أي مكان. النص في الحافظة.
5. لفتح النافذة (السجل والترجمة والإعدادات): اضغط أيقونة الإشعارات، أو اختر **فتح النافذة** من قائمتها، أو شغّل الملف مرة ثانية.
6. للخروج نهائياً: قائمة الأيقونة ثم **خروج**.

<h2><img src="docs/headings/h2-requirements-ar.svg" alt="المتطلبات" width="100%"></h2>

- **Windows 11** (جُرّب على Windows 11 Pro). النافذة تستخدم WebView2 الموجود أصلاً في Windows 11.
- **قراءة العربية** تحتاج حزمة OCR العربية في Windows. إن غابت يظهر في النافذة شريط فيه زر **تثبيت قراءة العربية** (يطلب موافقة المسؤول). وإن كان [Tesseract](https://github.com/UB-Mannheim/tesseract/wiki) مثبتاً في `C:\Program Files\Tesseract-OCR` فيُستخدم للعربية حتى تُثبَّت الحزمة.
- **اختياري:** [Ollama](https://ollama.com) للترجمة دون اتصال (مثل `ollama pull gemma3:4b`)، ونموذج رؤية (مثل `qwen2.5vl`) للقراءة الدقيقة.

<h2><img src="docs/headings/h2-running-ar.svg" alt="التشغيل" width="100%"></h2>

<h3><img src="docs/headings/h3-prebuilt-ar.svg" alt="الخيار 1: البرنامج الجاهز" width="100%"></h3>

نزّل `OCR-Tool-3.2.0-windows.exe` من [صفحة الإصدارات](https://github.com/alimwork85-web/Screen-OCR-Tool/releases/latest)، ضعه في أي مجلد وشغّله. لا شيء يُثبَّت أو يُفك ضغطه.

<h3><img src="docs/headings/h3-build-ar.svg" alt="بناء ملف EXE بنفسك" width="100%"></h3>

يحتاج [Rust](https://rustup.rs) (الإصدار المستقر مع أدوات MSVC):

```bash
cd v3/core
cargo build --release
```

الناتج: `v3/core/target/release/ocr_core.exe`.

**تشغيل الاختبارات:**

```bash
cd v3/core
cargo test
```

<h2><img src="docs/headings/h2-layout-ar.svg" alt="بنية المشروع" width="100%"></h2>

```
v3/core/src/main.rs        الجزء الخلفي: الأيقونة والاختصارات ومسار الالتقاط والسجل
v3/core/src/overlay.rs     طبقة التحديد (Direct2D + DirectComposition لكل شاشة)
v3/core/src/pill.rs        بطاقة النتيجة العائمة
v3/core/src/ocr.rs         Windows OCR وترتيب الأسطر المختلطة واستخراج الجداول وبديل Tesseract
v3/core/src/translate.rs   الترجمة: Google أولاً ثم Ollama محلياً
v3/core/src/ai.rs          القراءة الدقيقة بنموذج رؤية محلي في Ollama
v3/core/src/window.rs      عملية النافذة (Tauri 2 + WebView2)
v3/core/ui/                صفحة النافذة (HTML وCSS وJS) وخط Tajawal
```

<h2><img src="docs/headings/h2-trouble-ar.svg" alt="استكشاف الأخطاء" width="100%"></h2>

| المشكلة | الحل |
|---|---|
| لا تظهر نافذة بعد التشغيل | طبيعي. ابحث عن الأيقونة في منطقة الإشعارات (السهم `^`)، أو شغّل الملف مرة ثانية |
| الاختصار لا يستجيب | ربما يحجزه برنامج آخر، فغيّره بزر **تغيير**. وقد لا يعمل فوق نوافذ تعمل بصلاحيات المسؤول |
| النص العربي لا يُقرأ | ثبّت قراءة العربية من الشريط في النافذة ثم أعد المحاولة |
| تحذير من Windows أو مضاد الفيروسات | الملف غير موقّع رقمياً فقد يحذّر SmartScreen («مزيد من المعلومات» ثم «تشغيل على أي حال»). يمكنك التحقق بمقارنة بصمة SHA-256 في صفحة الإصدار، أو بنائه بنفسك |
| الترجمة لا تعمل | تحتاج اتصالاً بالإنترنت، أو Ollama يعمل مع نموذج. أول ترجمة محلية قد تتأخر حتى يُحمَّل النموذج |

<h2><img src="docs/headings/h2-limits-ar.svg" alt="حدود معروفة" width="100%"></h2>

- Windows فقط، وجُرّب على Windows 11 بشاشة واحدة بمقياس 150%. التعامل مع الشاشات المتعددة مغطّى باختبارات الوحدات، ولم يُجرَّب بعد على شاشات متعددة حقيقية.
- دقة العربية تتأثر بجودة الصورة والخط، وبمحرك Windows OCR.
- طبقة التحديد يرسمها المعالج (WARP) لا كرت الشاشة، حتى لا يبقى تعريف كرت الشاشة في الذاكرة. أثناء السحب استهلك الجزء الخلفي 20 إلى 28% من نواة معالج واحدة على شاشة 1920×1200، ولم تُقس الشاشات الأكبر.
- ترجمة Google ترسل النص إلى الإنترنت، وعند ضغط زر الترجمة فقط.

**القياسات** (نسخة release، Windows 11 Pro، شاشة 1920×1200 بمقياس 150%):

| القياس | النتيجة |
|---|---|
| حجم ملف EXE | 3,592,192 بايت (3.43 MiB) |
| من التشغيل حتى جاهزية الجزء الخلفي | 41.2 ms (الوسيط من 5 مرات) |
| الجزء الخلفي خاملاً | 2.8 MB ذاكرة خاصة (17.0 MB working set) |
| الجزء الخلفي بعد 3 قراءات | 10.0 MB ذاكرة خاصة (44.0 MB working set) |
| النافذة مفتوحة | عملية النافذة 6.6 MB ذاكرة خاصة، إضافة إلى عمليات WebView2 |
| بعد 70 ثانية من إغلاق النافذة | انتهت عملية النافذة وعمليات WebView2 |

<h2><img src="docs/headings/h2-new-ar.svg" alt="ما الجديد" width="100%"></h2>

## ما الجديد في الإصدار 3.2.0

- **نسخ النص كجدول:** يكتشف محرك القراءة الجداول متعددة الأعمدة من إحداثيات الكلمات (مع احترام اتجاه العربية وحفظ الخلايا الفارغة) وينسخها بصيغة جاهزة للصق مباشرة كجدول في Excel وWord. يظهر زر **جدول** على البطاقة العائمة عند رصد جدول، ويتوفر زر **نسخ كجدول** دائمًا في النافذة.
- **تنظيف المستودع والتراخيص:** إزالة ملفات `vendor/tesseract/` غير المستخدمة (~72 MB) وأرشفة كود الإصدار 2.4.1 على الوسم `v2.4.1`، وتحديث `THIRD_PARTY_LICENSES.txt` لمكونات الإصدار 3.

## ما الجديد في الإصدار 3.1.0

- **حركة من التحديد إلى النتيجة:** المنطقة المحددة تقود العين إلى البطاقة أو النافذة، والبطاقة والنافذة والسجل والقوائم تظهر وتختفي بسلاسة.
- **الترجمة المتأخرة لا تستبدل الأحدث:** إذا وصلت ترجمة بعد التقاط جديد، لم تعد تستبدل النص الأحدث ولا الحافظة، وتُحفظ في السجل.
- **قراءة دقيقة (AI):** الإصلاح نفسه، فالقراءة البطيئة لم تعد تستبدل نتيجة أحدث.

## ما الجديد في الإصدار 3.0.0

- **مكتوب من جديد بـ Rust:** ملف EXE واحد بنحو 3.4 MiB بدل مجلد فيه Python وTesseract، والجزء الخلفي يبدأ في نحو 42 ms.
- **Windows OCR:** القراءة بالمحرك المدمج في Windows، مع ترتيب صحيح للكلمات في الأسطر التي تخلط العربية والإنجليزية.
- **بطاقة النتيجة** قرب المنطقة المحددة حين تكون النافذة مغلقة، فيها زرّا الترجمة وفتح النافذة.
- **قراءة دقيقة (AI)** بنموذج رؤية محلي في Ollama (اختيارية).
- **مسح السجل** يطلب التأكيد داخل النافذة، والملف التالف من الإعدادات أو السجل يُعزل باسم `.broken`.
- الإعدادات والسجل من 2.4.1 تنتقل كما هي.

<p align="center"><img src="https://raw.githubusercontent.com/alimwork85-web/Screen-OCR-Tool/main/docs/perf-v3.svg" alt="حجم التنزيل: 70.9 MB في 2.4.1 مقابل 3.6 MB في 3.0.0" width="80%"></p>

## ما الجديد في الإصدار 2.4.1

- **أيقونة مجسّمة:** مقاسات الأيقونة الكبيرة (256 فما فوق، كما تظهر في المستكشف وسطح المكتب بالأحجام الكبيرة) صارت رسمًا ثلاثي الأبعاد للأيقونة نفسها، والمقاسات الصغيرة بقيت مسطحة لتبقى واضحة.
- **صورة معاينة جديدة:** صورة معاينة المستودع تعرض الأيقونة المجسّمة ورقم الإصدار الحالي.

## ما الجديد في الإصدار 2.4.0

- **زوايا مستديرة:** الأزرار وشرائح الاختصارات وشريط لغة القراءة ومربعا النص والسجل صارت بزوايا مستديرة.
- **تحديد صافٍ:** أثناء السحب تظهر المنطقة المحددة بوضوحها الكامل وما حولها معتم.
- **مربعات نص أكبر:** مربعا النص المستخرج والترجمة بضعف الارتفاع تقريبًا؛ والسجل يعرض صفّين ويُمرَّر للباقي.
- **شريط العنوان:** يتبع الثيم الفاتح أو الداكن بدل لون تمييز Windows (على Windows 11).
- **ترتيب الكلمات:** العناوين التي تخلط العربية بكلمات لاتينية مثل «التشغيل مع Windows»، وصفوف السجل، صارت تُقرأ بترتيبها الصحيح.
- **مربع الاختيار:** «التشغيل مع Windows» بمربع اختيار بألوان الثيم في بداية السطر.

## ما الجديد في الإصدار 2.3.2

- **أيقونات قائمة الإشعارات:** لكل عنصر في قائمة منطقة الإشعارات أيقونة (التقاط، آخر منطقة، الحافظة، النافذة، خروج) بجانب اختصاره.

## ما الجديد في الإصدار 2.3.1

- **الصف السفلي:** صار «التشغيل مع Windows» تحت السجل، وفي الطرف المقابل تلميح «قراءة آخر منطقة» (`Ctrl+Shift+Z`).
- **README:** شعار جديد وعناوين أقسام بأيقونات ولقطات للواجهة الحالية.
- **الرسم والمعاينة:** رسم الأداء وصورة معاينة المستودع بالألوان الجديدة.

## ما الجديد في الإصدار 2.3.0

- **شكل جديد:** لوحة ألوان بالأسود والورقي في الثيمين الفاتح والداكن، بإشارة حمراء واحدة للنص الملتقَط وبنفسجي للترجمة فقط.
- **أيقونة جديدة للتطبيق:** إطار تحديد وسطر الالتقاط بالأحمر.
- **بطاقة النتيجة:** رأس بعنوان وشارة حالة، وبجانبه زرّا الترجمة والبحث.
- **لغة القراءة:** شريط اختيار مقسّم بدل الدوائر الصغيرة.
- **السجل:** جدول بعمودين (الوقت والنص) وتظليل للصف المختار؛ والضغط على الصف المختار ينسخه من جديد.
- **شاشة التحديد:** إطار أحمر بمقابض في الزوايا وشارة مقاس مباشرة وشريط تلميح.
- **قائمة الإشعارات:** الإجراءات أولاً باختصاراتها، ثم فتح النافذة والخروج.

## ما الجديد في الإصدار 2.2.0

- **التشغيل مع Windows:** مربع اختيار يضيف البرنامج إلى بدء التشغيل، ويصحّح المسار وحده إن نقلت مجلد البرنامج.
- **اختصار الالتقاط قابل للتغيير:** زر «تغيير» بجانب الاختصار، ورفض أي اختصار بلا مفتاح تعديل، وحماية `Ctrl+Shift+Z`.
- **قراءة آخر منطقة:** `Ctrl+Shift+Z` أو عنصر «قراءة آخر منطقة» في قائمة الأيقونة يعيد قراءة آخر تحديد بلا سحب، ويبقى بعد إعادة التشغيل.
- **محرك Tesseract مرفق:** يعمل البرنامج فور فك الضغط دون تثبيت Tesseract، مع ترخيص Apache-2.0 داخل البناء.
- **واجهة أنظف:** أيقونة خاصة لسطر لغة القراءة وأخرى لزر لغة الواجهة، ومحاذاة النص العربي لليمين تلقائياً، وأشرطة تمرير تتبع الثيم الداكن.

## ما الجديد في الإصدار 2.1.0

- **ترجمة:** زر «ترجمة» عبر Google، ويتحول تلقائياً إلى Ollama على جهازك إن انقطع الإنترنت. تظهر الترجمة بجانب النص وتُنسخ.
- **بحث:** زر «بحث» يفتح بحث Google في المتصفح.
- **قائمة التظليل:** ظلّل كلمة أو جزءاً من النص فتظهر: نسخ، ترجمة، بحث، للجزء المظلَّل فقط.
- **قراءة صورة من الحافظة:** من زر في النافذة أو من قائمة الشريط.
- **السجل محفوظ:** يبقى بعد إغلاق البرنامج حتى تمسحه بزر «مسح السجل».
- **يتذكر إعداداتك:** لغة القراءة، وأسهم لطيّ سطر الاختصارات وسطر اللغة.
- **أسرع:** القراءتان (الصورة المهيّأة والأصلية) تعملان معاً، فانخفض زمن القراءة من 1.07 إلى 0.63 ثانية (أسرع بنحو 40%) بالنتيجة نفسها.
- **نسخة واحدة:** تشغيل البرنامج مرة ثانية يُظهر النسخة المفتوحة.
- **فحص عند البدء:** رسالة واضحة إن كانت حزمة اللغة العربية أو الإنجليزية ناقصة من Tesseract المرفق.
- اختبارات تلقائية (pytest) لمسار القراءة.

<p align="center"><img src="https://raw.githubusercontent.com/alimwork85-web/Screen-OCR-Tool/main/docs/perf.svg" alt="زمن القراءة: 1.07 ث في 2.0.3 مقابل 0.63 ث في 2.1.0" width="80%"></p>

## ما الجديد في الإصدار 2.0.3

- قراءة أدق للنصوص التي تخلط العربية بالإنجليزية والأرقام: تُهيّأ الصورة قبل القراءة (نص داكن على خلفية فاتحة حتى في الثيم الداكن، وحجم مناسب للحروف الصغيرة والكبيرة)، ويُختار تلقائياً الأوثق بين الصورة المهيّأة والأصلية. في اختباراتنا انخفضت الأخطاء من 17.5% إلى 10.3% من الأحرف، وصارت القراءة أسرع.
- إزالة علامات الاتجاه غير المرئية التي كانت تُنسخ مع النص الإنجليزي وتربك اللصق.
- تصحيح الأقواس المقلوبة في النص العربي، مثل `)476 ميغابايت)` ← `(476 ميغابايت)`.

## ما الجديد في الإصدار 2.0.2

- يأتي البرنامج مجلدًا مضغوطًا (zip) بدل ملف EXE واحد. كان الملف الواحد يُفك في مجلد Temp عند كل تشغيل، ويترك نسخة منه (نحو 65 ميغابايت) كلما أُغلق قسرًا أو أُطفئ الجهاز، فتتراكم مع الوقت إلى غيغابايتات. النسخة الجديدة تعمل من مكانها ولا تترك شيئًا، وتبدأ أسرع.
- إن كنت تستخدم اختصارًا أو التشغيل مع Windows، فوجّهه إلى `ocr_tool.exe` داخل المجلد الجديد. ويمكنك حذف مجلدات `_MEI` القديمة من `%TEMP%` والبرنامج مغلق.

## ما الجديد في الإصدار 2.0.1

- إصلاح أيقونة زر التطبيق في شريط المهام (كانت تظهر ورقة فارغة بدل أيقونة البرنامج).
- خيار تشغيل `--show` لبدء البرنامج بنافذة ظاهرة (مثال: `ocr_tool.exe --show`).

## ما الجديد في الإصدار 2.0.0

- العمل من منطقة الإشعارات، والبدء مخفياً.
- دعم الشاشات المتعددة وتكبير الشاشة.
- اختيار لغة القراءة وسجل آخر النتائج.
- تصميم جديد: ثيم فاتح وداكن، أيقونات، خط Tajawal، وأيقونة جديدة للتطبيق.
- تحسين القراءة: تصغير النص الكبير وإعادة المحاولة.
- إصلاحات: عودة النافذة بعد فشل الالتقاط، منع فتح طبقتي تحديد، عدم تجمّد الواجهة أثناء القراءة، عدم نسخ رسائل الخطأ إلى الحافظة، وعمل `Esc` من أي برنامج.

<h2><img src="docs/headings/h2-credits-ar.svg" alt="الشكر والمصادر" width="100%"></h2>

[Tauri](https://tauri.app) · [windows-rs](https://github.com/microsoft/windows-rs) · [serde_json](https://github.com/serde-rs/json) · Windows OCR (`Windows.Media.Ocr`) · خط [Tajawal](https://fonts.google.com/specimen/Tajawal) برخصة SIL Open Font License (`v3/core/ui/fonts/OFL-Tajawal.txt`) · `THIRD_PARTY_LICENSES.txt`. الإصدار 2.4.1 (Python) محفوظ على الوسم `v2.4.1`.

<h2><img src="docs/headings/h2-license-ar.svg" alt="الترخيص" width="100%"></h2>

المطوّر والناشر: **Ali Alhumedi**. © 2026 Ali Alhumedi.

[MIT](LICENSE). مسموح استخدامه وتعديله ومشاركته مع الإبقاء على إشعار الترخيص. الخط Tajawal له ترخيصه الخاص (OFL).

**الوسوم:** #التعرف_الضوئي_على_الحروف #استخراج_النص #قراءة_النصوص #عربي #راست #ويندوز #أدوات #OCR #ArabicOCR #WindowsOCR #Rust #ترجمة #Ollama
