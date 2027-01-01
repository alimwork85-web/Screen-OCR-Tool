// النافذة: نصوص بلغتين، والأحداث من النواة (core)، والسجل للقراءة فقط
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;
const $ = (id) => document.getElementById(id);

const TEXT = {
  capture: ["تحديد وقص الشاشة", "Select screen area"],
  shortcut: ["اختصار التحديد", "Capture shortcut"],
  change: ["تغيير", "Change"],
  pressNew: ["اضغط الاختصار الجديد الآن، أو Esc للإلغاء", "Press the new shortcut now, or Esc to cancel"],
  cancelled: ["أُلغي تغيير الاختصار", "Shortcut change cancelled"],
  modifier: ["لا يُقبل اختصار بلا مفتاح تعديل (Ctrl أو Alt أو Shift)", "Use a modifier key as well (Ctrl, Alt or Shift)"],
  reserved: ["Ctrl+Shift+Z محفوظ لقراءة آخر منطقة، اختر غيره", "Ctrl+Shift+Z is reserved for reading the last region, choose another"],
  taken: ["تعذّر تسجيل الاختصار الجديد، بقي القديم", "Could not register the new shortcut, the old one is kept"],
  hotkeyOk: ["صار الاختصار", "Shortcut is now"],
  unsupportedKey: ["هذا المفتاح غير مدعوم، استخدم حرفًا أو رقمًا أو F1-F24", "This key is not supported, use a letter, a digit or F1-F24"],
  cancel: ["للإلغاء", "to cancel"],
  other: ["English", "العربية"],
  clipboard: ["قراءة صورة من الحافظة", "Read image from clipboard"],
  result: ["النص المستخرج", "Extracted text"],
  history: ["آخر النتائج (اضغط على نتيجة لعرضها ونسخها)", "Recent results (click one to view and copy it)"],
  clearHistory: ["مسح السجل", "Clear history"],
  historyCleared: ["تم مسح السجل", "History cleared"],
  confirmClear: ["حذف كل النتائج المحفوظة في السجل ({n})؟\nلا يمكن التراجع عن ذلك.", "Delete all saved results in the history ({n})?\nThis cannot be undone."],
  yes: ["نعم", "Yes"],
  no: ["لا", "No"],
  ready: ["جاهز للاستخدام", "Ready"],
  busy: ["جاري قراءة النص", "Reading text"],
  done: ["تم استخراج النص والنسخ بنجاح", "Text extracted and copied"],
  none: ["لم يتم التعرف على أي نص", "No text recognized"],
  small: ["التحديد صغير جداً، حدّد مساحة أكبر", "Selection too small, select a larger area"],
  noRegion: ["لا توجد منطقة محفوظة تناسب الشاشات الحالية. حدّد منطقة أولاً", "No saved region fits the current screens. Select an area first"],
  noImage: ["لا توجد صورة في الحافظة. انسخ صورة أولاً", "No image on the clipboard. Copy an image first"],
  clipError: ["تعذّرت قراءة صورة الحافظة:", "Could not read the clipboard image:"],
  readError: ["تعذّرت قراءة النص:", "Could not read the text:"],
  copyError: ["تعذّر النسخ إلى الحافظة:", "Could not copy to the clipboard:"],
  copied: ["تم نسخ النص من السجل", "Text copied from the history"],
  selCopy: ["نسخ", "Copy"],
  selCopied: ["تم نسخ النص المحدد", "Selected text copied"],
  noCore: ["النواة لا تعمل، شغّل OCR Tool ثم أعد المحاولة", "The background app is not running. Start OCR Tool and try again"],
  langError: ["تعذّر حفظ اللغة:", "Could not save the language:"],
  empty: ["السجل فارغ", "History is empty"],
  historyError: ["تعذّرت قراءة السجل:", "Could not read the history:"],
  historySaveError: ["تعذّر حفظ السجل:", "Could not save the history:"],
  arabicMissing: ["قراءة العربية غير مثبتة في Windows، فالنص العربي لن يُقرأ.", "Arabic reading is not installed in Windows, so Arabic text will not be read."],
  arabicTesseract: ["قراءة العربية غير مثبتة في Windows؛ تُستخدم Tesseract بدلًا منها.", "Arabic reading is not installed in Windows; Tesseract is used instead."],
  installArabic: ["تثبيت قراءة العربية", "Install Arabic reading"],
  installError: ["تعذّر بدء التثبيت:", "Could not start the installation:"],
  installCancelled: ["أُلغي التثبيت قبل أن يبدأ", "Installation was cancelled before it started"],
  aiRead: ["قراءة دقيقة (AI)", "Accurate read (AI)"],
  aiBusy: ["جاري القراءة الدقيقة", "Reading accurately"],
  aiDone: ["تمت القراءة الدقيقة والنسخ", "Accurate read done and copied"],
  aiError: ["تعذّرت القراءة الدقيقة:", "Accurate read failed:"],
  translating: ["جاري الترجمة", "Translating"],
  translated: ["تُرجم النص ونُسخت الترجمة", "Translated and copied"],
  search: ["بحث", "Search"],
  copyTable: ["نسخ كجدول", "Copy as table"],
  tableCopied: ["تم النسخ كجدول", "Copied as table"],
  noTextCopy: ["لا يوجد نص للنسخ", "No text to copy"],
  translate: ["ترجمة", "Translate"],
  translationLabel: ["الترجمة", "Translation"],
  noTextTranslate: ["لا يوجد نص للترجمة", "No text to translate"],
  noTextSearch: ["لا يوجد نص للبحث", "No text to search"],
  searchOpened: ["فُتح البحث في المتصفح", "Search opened in the browser"],
  searchError: ["تعذّر فتح المتصفح:", "Could not open the browser:"],
  translatedCopied: ["تمت الترجمة ونُسخت إلى الحافظة", "Translated and copied to the clipboard"],
  autostart: ["التشغيل مع Windows", "Start with Windows"],
  lastRegion: ["قراءة آخر منطقة", "Read last region"],
  autostartOn: ["سيعمل مع Windows عند تسجيل الدخول", "Will start with Windows at sign-in"],
  autostartOff: ["لن يعمل مع Windows عند تسجيل الدخول", "Will not start with Windows at sign-in"],
  autostartError: ["تعذّر تعديل إعداد التشغيل مع Windows", "Could not change the Start with Windows setting"],
};
let en = false, history = [], status = ["ready", "info", ""], arabicOcr = true, hasTesseract = false, translationBusy = false;
// جدول TSV المستخرج من إحداثيات آخر قراءة؛ يُصفَّر عند تعديل النص أو اختيار نتيجة من السجل
let currentTable = null;
// مصدر آخر ترجمة معروضة؛ يعاد وسم العنوان عند تبديل اللغة
let translationSource = "";
// انتظار الاختصار الجديد: تُعلَّق اختصارات النواة حتى ينتهي الانتظار
let capturingHotkey = false;
// يزيد كلما تغيّر النص المعروض أو بدأت قراءة جديدة؛ ترجمة بدأت قبله تُهمل عند وصولها
let textSerial = 0;
const t = (key) => TEXT[key][en ? 1 : 0];
const EASE = "cubic-bezier(.23, 1, .32, 1)";

function setStatus(key, kind, extra = "") {
  status = [key, kind, extra];
  // key = null يعني أن extra نص خطأ جاهز، لا مفتاح ترجمة
  $("status").textContent = key ? (extra ? `${t(key)} ${extra}` : t(key)) : extra;
  $("status").dataset.kind = kind;
  $("status").dataset.key = key || "";
}

function stamp(iso) {
  const d = new Date(iso);
  if (isNaN(d)) return iso;
  const pad = (n) => String(n).padStart(2, "0");
  const time = `${pad(d.getHours())}:${pad(d.getMinutes())}`;
  return d.toDateString() === new Date().toDateString() ? time : `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())} ${time}`;
}

// الشريط يظهر فقط إن غابت قراءة العربية، ونصّه يتبع وجود Tesseract
function updateArabic() {
  $("arabic-bar").hidden = arabicOcr;
  $("arabic-text").textContent = t(hasTesseract ? "arabicTesseract" : "arabicMissing");
}

// آخر نتيجة تُعاد عند فتح النافذة؛ لا نضيفها مرتين (الوقت والنص معًا)
function isNewestHistoryItem(item) {
  return history.length > 0 && history[0][0] === item[0] && history[0][1] === item[1];
}

function render() {
  document.documentElement.lang = en ? "en" : "ar";
  document.documentElement.dir = en ? "ltr" : "rtl";
  document.querySelectorAll("[data-t]").forEach((el) => (el.textContent = t(el.dataset.t)));
  $("app-title").textContent = "OCR Tool";
  if (!$("translation-box").hidden) $("translation-label").textContent = `${t("translationLabel")} (${translationSource})`;
  setStatus(...status);
  updateArabic();
  const list = $("history-list");
  // الفهارس تتغير بعد إضافة نتيجة، فلا يبقى اختيار قديم على نتيجة أخرى
  list.querySelectorAll("[aria-current]").forEach((b) => b.removeAttribute("aria-current"));
  list.replaceChildren(...history.map(([iso, text], i) => {
    const li = document.createElement("li");
    const b = document.createElement("button");
    b.type = "button";
    b.dataset.index = i;
    const time = document.createElement("time");
    time.textContent = stamp(iso);
    const preview = document.createElement("span");
    preview.className = "preview";
    preview.textContent = text.split(/\s+/).join(" ");
    b.append(time, preview);
    li.append(b);
    return li;
  }));
  if (!$("history-empty").dataset.error) $("history-empty").textContent = t("empty");
  $("history-empty").hidden = history.length > 0 && !$("history-empty").dataset.error;
}

// النتيجة الجديدة وحدها تنزلق إلى أعلى السجل؛ render يعيد بناء القائمة لأسباب أخرى فلا يحرّكها
function slideInNewest() {
  const li = $("history-list").firstElementChild;
  li.animate([
    { height: "0", opacity: 0, transform: "translateY(-10px)", overflow: "hidden" },
    { height: `${li.offsetHeight}px`, opacity: 1, transform: "none", overflow: "hidden" },
  ], { duration: 260, easing: EASE });
}

// النتائج تخفت بعد حذفها من البيانات؛ القائمة لا تُنقر أثناء ذلك لأن فهارسها لم تعد صالحة
async function fadeOutHistory() {
  const list = $("history-list");
  list.inert = true;
  await Promise.all([...list.children].map((li) => {
    const height = `${li.offsetHeight}px`;
    return li.animate([
      { height, opacity: 1, overflow: "hidden" },
      { height, opacity: 0, overflow: "hidden", offset: .55 },
      { height: "0", opacity: 0, overflow: "hidden" },
    ], { duration: 300, easing: "ease-out", fill: "forwards" }).finished;
  }));
  list.inert = false;
}

// وميض خفيف عند دخول نص مستخرج
function flashText() {
  $("text").animate([
    { backgroundColor: "var(--select)", color: "transparent" },
    { color: "var(--ink)", offset: .4 },
    { backgroundColor: "var(--surface)", color: "var(--ink)" },
  ], { duration: 550, easing: "ease-out" });
}

// الترجمة الجارية تخص النص السابق: تُهمل نتيجتها ويعود زرها للنص الجديد
function dropPendingTranslation() {
  textSerial++;
  translationBusy = false;
  $("translate").disabled = false;
}

function setText(text) {
  dropPendingTranslation();
  $("text").value = text;
  $("text").dir = "auto";
}

async function copy(text) {
  try { await navigator.clipboard.writeText(text); return true; } catch { return false; }
}

// تحويل نص عام إلى جدول TSV (للسجل أو النص المعدّل أو القراءة بلا إحداثيات)
function textToTable(text) {
  const lines = text.replace(/\r\n?/g, "\n").split("\n").map((l) => l.trim()).filter(Boolean);
  if (!lines.length) return "";
  if (lines.some((l) => l.includes("\t"))) return lines.join("\n");
  if (lines.filter((l) => l.includes("|")).length >= 2) {
    return lines
      .filter((l) => !/^[\s|:-]+$/.test(l))
      .map((l) => l.replace(/^\||\|$/g, "").split("|").map((c) => c.trim()).join("\t"))
      .join("\n");
  }
  if (lines.filter((l) => /\s{2,}/.test(l)).length >= 2) {
    return lines.map((l) => l.split(/\s{2,}/).join("\t")).join("\n");
  }
  return lines.map((l) => l.split(/\s+/).join("\t")).join("\n");
}

// الترجمة تظهر في عمودها بعد أول ترجمة، والعنوان يذكر مصدرها
function showTranslation(text, source) {
  translationSource = source || "";
  $("translation-box").hidden = false;
  $("translation").value = text;
  $("translation").dir = "auto";
  $("translation-label").textContent = `${t("translationLabel")} (${translationSource})`;
}

function hideTranslation() {
  // النص يبقى في العمود حتى ينغلق (style.css)، وshowTranslation يستبدله دائمًا
  $("translation-box").hidden = true;
}

async function translateText(text) {
  const query = text.trim();
  if (!query) return setStatus("noTextTranslate", "warn");
  if (translationBusy) return;
  translationBusy = true;
  const serial = textSerial;
  $("translate").disabled = true;
  setStatus("translating", "busy");
  try {
    const data = await invoke("translate_text", { text: query, en });
    if (serial !== textSerial) return;
    showTranslation(data.translation, data.source);
    if (await copy(data.translation)) setStatus("translatedCopied", "ok");
    else setStatus("copyError", "error");
  } catch (e) {
    if (serial === textSerial) setStatus(null, "error", String(e));
  } finally {
    // إن تغيّر النص فالزر أُعيد معه، وقد تكون ترجمة أحدث جارية الآن
    if (serial === textSerial) {
      translationBusy = false;
      $("translate").disabled = false;
    }
  }
}

async function searchText(text) {
  const query = text.split(/\s+/).join(" ").trim();
  if (!query) return setStatus("noTextSearch", "warn");
  try {
    await invoke("search", { text: query });
    setStatus("searchOpened", "ok");
  } catch (e) {
    setStatus("searchError", "error", String(e));
  }
}

// نافذة التظليل: تعمل على الجزء المحدد في النص الأصلي فقط
function selectedText() {
  const box = $("text");
  return box.value.slice(box.selectionStart, box.selectionEnd);
}

function hideSelMenu() {
  $("sel-menu").hidden = true;
}

function showSelMenu(x, y) {
  if (!selectedText().trim()) return hideSelMenu();
  const menu = $("sel-menu");
  menu.hidden = false;
  // القياس بعد الإظهار، لأن المخفي عرضه صفر
  const w = menu.offsetWidth, h = menu.offsetHeight;
  const left = Math.max(0, Math.min(x - w / 2, window.innerWidth - w));
  let top = y + 16;
  // لا مساحة تحته: يظهر فوق المؤشر بدل أن يخرج عن النافذة
  if (top + h > window.innerHeight) top = y - h - 16;
  top = Math.max(0, Math.min(top, window.innerHeight - h));
  menu.style.left = `${left}px`;
  menu.style.top = `${top}px`;
}

// المفتاح من موضعه الفيزيائي (e.code) لا من الحرف المكتوب، فيعمل مع أي تخطيط كيبورد
function physicalKey(code) {
  if (/^Key[A-Z]$/.test(code)) return code.charCodeAt(3);
  if (/^Digit[0-9]$/.test(code)) return code.charCodeAt(5);
  const fn = /^F([1-9]|1[0-9]|2[0-4])$/.exec(code);
  return fn ? 111 + Number(fn[1]) : 0;
}

function stopHotkeyCapture() {
  capturingHotkey = false;
  $("hotkey-change").removeAttribute("aria-pressed");
}

// نلغي دائمًا عند فشل التسجيل أو الإلغاء، فلا تبقى اختصارات النواة معلّقة
function cancelHotkey() {
  invoke("hotkey_cancel").catch(() => {});
}

$("hotkey-change").addEventListener("click", async () => {
  if (capturingHotkey) return;
  try {
    await invoke("hotkey_pause");
  } catch {
    return setStatus("noCore", "error");
  }
  capturingHotkey = true;
  $("hotkey-change").setAttribute("aria-pressed", "true");
  setStatus("pressNew", "info");
});

// أثناء الانتظار فقط: نمنع كل ضغطة من الوصول للصفحة، وEsc يلغي
window.addEventListener("keydown", (e) => {
  if (!capturingHotkey) return;
  e.preventDefault();
  e.stopPropagation();
  if (["Control", "Shift", "Alt", "Meta"].includes(e.key)) return;
  if (e.key === "Escape") {
    stopHotkeyCapture();
    cancelHotkey();
    return setStatus("cancelled", "info");
  }
  const vk = physicalKey(e.code);
  if (!vk) return setStatus("unsupportedKey", "warn");
  const mods = (e.ctrlKey ? 2 : 0) | (e.altKey ? 1 : 0) | (e.shiftKey ? 4 : 0) | (e.metaKey ? 8 : 0);
  if (!mods) {
    stopHotkeyCapture();
    cancelHotkey();
    return setStatus("modifier", "warn");
  }
  stopHotkeyCapture();
  invoke("hotkey_set", { mods, vk }).catch(() => {
    cancelHotkey();
    setStatus("noCore", "error");
  });
}, { capture: true });

// فقدان التركيز يمنع قراءة التركيبة، فنلغي كي لا تبقى الاختصارات معلّقة
window.addEventListener("blur", () => {
  if (!capturingHotkey) return;
  stopHotkeyCapture();
  cancelHotkey();
  setStatus("cancelled", "info");
});

$("capture").addEventListener("click", async () => {
  try { await invoke("capture"); } catch { setStatus("noCore", "error"); }
});

// فشل الكتابة في السجل أو الإعداد يعيد المربع لحاله، فلا يظهر وعد لم يتحقق
$("autostart").addEventListener("change", async (e) => {
  const on = e.target.checked;
  try {
    await invoke("autostart_set", { on });
    setStatus(on ? "autostartOn" : "autostartOff", "ok");
  } catch {
    e.target.checked = !on;
    setStatus("autostartError", "warn");
  }
});

$("clipboard").addEventListener("click", async () => {
  try { await invoke("clipboard_read"); } catch { setStatus("noCore", "error"); }
});

$("ai-read").addEventListener("click", async () => {
  try { await invoke("ai_read"); } catch { setStatus("noCore", "error"); }
});

$("translate").addEventListener("click", () => translateText($("text").value));

$("copy-table").addEventListener("click", async () => {
  const raw = $("text").value.trim();
  if (!raw) return setStatus("noTextCopy", "warn");
  const tsv = currentTable || textToTable(raw);
  if (await copy(tsv)) setStatus("tableCopied", "ok");
  else setStatus("copyError", "error");
});

$("text").addEventListener("input", () => { currentTable = null; });

$("search").addEventListener("click", () => searchText($("text").value));

$("arabic-install").addEventListener("click", async () => {
  try {
    await invoke("install_arabic");
  } catch (e) {
    if (e === "cancelled") setStatus("installCancelled", "warn");
    else setStatus("installError", "error", String(e));
  }
});

// بعد نافذة التثبيت أو UAC: نعيد الفحص ونخفي الشريط إن صارت العربية متاحة
window.addEventListener("focus", async () => {
  try {
    const data = await invoke("arabic_status");
    arabicOcr = data.arabicOcr;
    hasTesseract = data.tesseract;
    updateArabic();
  } catch { /* النواة قد تكون أغلقت النافذة */ }
});

$("ui-lang").addEventListener("click", async () => {
  try {
    await invoke("set_language", { en: !en });
    en = !en;
    render();
  } catch (e) { setStatus("langError", "error", String(e)); }
});

// المسح بعد تأكيد نعم/لا داخل النافذة، والتركيز على «لا»؛ Esc والفارغ لا يغيّران شيئًا
$("history-clear").addEventListener("click", async () => {
  try {
    const count = await invoke("history_count");
    if (count === 0) return setStatus("empty", "info");
    const dialog = $("confirm-clear");
    $("confirm-text").textContent = t("confirmClear").replace("{n}", String(count));
    dialog.returnValue = "";
    dialog.showModal();
    await new Promise((resolve) => dialog.addEventListener("close", resolve, { once: true }));
    if (dialog.returnValue !== "yes") return;
    await invoke("clear_history");
    history = [];
    setStatus("historyCleared", "ok");
    await fadeOutHistory();
    render();
  } catch (e) {
    setStatus(null, "error", String(e));
  }
});

$("history-list").addEventListener("click", async (e) => {
  const b = e.target.closest("button");
  if (!b) return;
  document.querySelectorAll("#history-list button").forEach((x) => x.removeAttribute("aria-current"));
  b.setAttribute("aria-current", "true");
  const text = history[b.dataset.index][1];
  currentTable = null;
  setText(text);
  hideTranslation();
  if (await copy(text)) setStatus("copied", "ok");
  else setStatus("copyError", "error");
});

// الأسهم وHome/End تتنقل بين نتائج السجل
$("history-list").addEventListener("keydown", (e) => {
  const items = [...document.querySelectorAll("#history-list button")];
  const i = items.indexOf(document.activeElement);
  const next = { ArrowDown: i + 1, ArrowUp: i - 1, Home: 0, End: items.length - 1 }[e.key];
  if (i < 0 || next === undefined || !items[next]) return;
  e.preventDefault();
  items[next].focus();
});

// التظليل يكتمل بعد إفلات الزر (سحب أو نقر مزدوج) فنفحصه بعد لحظة كما في v2
$("text").addEventListener("mouseup", (e) => setTimeout(() => showSelMenu(e.clientX, e.clientY), 10));
$("text").addEventListener("mousedown", hideSelMenu);
$("text").addEventListener("keydown", (e) => { if (!e.target.closest("#sel-menu")) hideSelMenu(); });
$("text").addEventListener("scroll", hideSelMenu);
window.addEventListener("resize", hideSelMenu);
window.addEventListener("blur", hideSelMenu);

// منع الافتراضي في الزر يحفظ تظليل النص أثناء النقر، والنقر خارج النافذة يخفيها
$("sel-menu").addEventListener("mousedown", (e) => e.preventDefault());
document.addEventListener("mousedown", (e) => {
  if (!$("sel-menu").hidden && !e.target.closest("#sel-menu")) hideSelMenu();
});

$("sel-menu").addEventListener("click", async (e) => {
  const btn = e.target.closest("button[data-action]");
  if (!btn) return;
  // يقرأ التظليل قبل الإخفاء، فالإخفاء قد يزيل التركيز
  const text = selectedText().trim();
  hideSelMenu();
  if (!text) return;
  if (btn.dataset.action === "copy") {
    if (await copy(text)) setStatus("selCopied", "ok");
    else setStatus("copyError", "error");
  } else if (btn.dataset.action === "translate") {
    translateText(text);
  } else {
    searchText(text);
  }
});

// Esc يعيد التركيز إلى النص، والأسهم تتبع اتجاه القراءة (يمين إلى يسار بالعربية)
$("sel-menu").addEventListener("keydown", (e) => {
  const items = [...$("sel-menu").querySelectorAll("button")];
  const i = items.indexOf(document.activeElement);
  if (e.key === "Escape") {
    e.preventDefault();
    hideSelMenu();
    $("text").focus();
    return;
  }
  const step = document.documentElement.dir === "rtl" ? -1 : 1;
  const next = { ArrowLeft: i - step, ArrowRight: i + step }[e.key];
  if (i < 0 || next === undefined || !items[next]) return;
  e.preventDefault();
  items[next].focus();
});

listen("core", ({ payload: e }) => {
  if (e.kind === "busy") {
    dropPendingTranslation();
    if (e.translate) return setStatus("translating", "busy");
    if (e.ai) {
      $("ai-read").disabled = true;
      return setStatus("aiBusy", "busy");
    }
    return setStatus("busy", "busy");
  }
  if (e.kind === "small") return setStatus("small", "warn");
  if (e.kind === "noRegion") return setStatus("noRegion", "warn");
  if (e.kind === "noImage") return setStatus("noImage", "warn");
  if (e.kind === "clipError") return setStatus("clipError", "error", e.error);
  if (e.kind === "hotkey") {
    $("hotkey").textContent = e.combo;
    if (e.result === "ok") return setStatus("hotkeyOk", "ok", e.combo);
    if (e.result === "reserved") return setStatus("reserved", "warn");
    if (e.result === "taken") return setStatus("taken", "warn");
    return setStatus("modifier", "warn");
  }
  // قراءة سبقتها نتيجة أحدث: نصها إلى السجل فقط
  if (e.kind === "late") {
    if (e.source === "ai") $("ai-read").disabled = false;
    if (!e.historyItem) return;
    history.unshift(e.historyItem);
    render();
    return slideInNewest();
  }
  if (e.kind !== "result") return;
  currentTable = e.table || null;
  setText(e.text || "");
  if (e.text) flashText();
  // نتيجة جديدة بلا ترجمة لا تُبقي ترجمة قديمة معروضة
  if (e.translation) showTranslation(e.translation, e.translationSource);
  else hideTranslation();
  $("ai-read").hidden = !e.ai;
  // السجل: الأحدث أولًا، وإعادة عرض آخر نتيجة عند فتح النافذة لا تكرّرها
  if (e.historyItem && !isNewestHistoryItem(e.historyItem)) {
    history.unshift(e.historyItem);
    delete $("history-empty").dataset.error;
    render();
    slideInNewest();
  }
  try {
    if (e.source === "ai") {
      $("ai-read").disabled = false;
      if (e.error) return setStatus("aiError", "error", e.error);
      if (!e.text) return setStatus("none", "warn");
      if (e.copyError) return setStatus("copyError", "warn", e.copyError);
      return setStatus("aiDone", "ok");
    }
    if (e.translation) {
      if (e.copyError) return setStatus("copyError", "warn", e.copyError);
      return setStatus("translated", "ok", `· ${e.translationSource}`);
    }
    if (e.translationError) return setStatus(null, "warn", e.translationError);
    if (e.error) setStatus("readError", "error", e.error);
    else if (!e.text) setStatus("none", "warn");
    else if (e.copyError) setStatus("copyError", "warn", e.copyError);
    else setStatus("done", "ok");
  } finally {
    // فشل حفظ السجل تحذير فقط، ولا يغطي خطأ النتيجة أو تحذيرها
    if (e.historyError && status[1] === "ok") setStatus("historySaveError", "warn", e.historyError);
  }
});

invoke("boot").then((data) => {
  en = data.en;
  history = data.history;
  arabicOcr = data.arabicOcr;
  hasTesseract = data.tesseract;
  $("hotkey").textContent = data.hotkey;
  $("autostart").checked = !!data.autostart;
  if (data.historyError) {
    $("history-empty").dataset.error = "1";
    $("history-empty").textContent = `${TEXT.historyError[en ? 1 : 0]} ${data.historyError}`;
  }
  render();
  requestAnimationFrame(() => invoke("ready"));
});
