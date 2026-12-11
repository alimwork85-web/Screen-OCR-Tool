"""يضع طبقة Blender (layer.png) على لوحة 1280x640 ويضيف كل النصوص، فـ Blender لا يشكّل العربية.

التشغيل:  py -3.14 assets/blender/compose.py   (بعد scene.py؛ الإصدار من version في v3/core/Cargo.toml)
"""
import re
import unicodedata
from pathlib import Path

import arabic_reshaper
from bidi.algorithm import get_display
from fontTools.ttLib import TTFont
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent.parent
OUT = ROOT / "assets" / "social-preview.png"
W, H = 1280, 640
BG, RED, VIOLET = (0x0F, 0x0F, 0x0F), (0xE5, 0x35, 0x2B), (0x6B, 0x4F, 0xBB)
VERSION = re.search(r'(?m)^version = "([\d.]+)"', (ROOT / "v3" / "core" / "Cargo.toml").read_text(encoding="utf-8")).group(1)
BOLD, REGULAR = str(ROOT / "assets/fonts/Tajawal-Bold.ttf"), str(ROOT / "assets/fonts/Tajawal-Regular.ttf")


def ar(text, font):
    # shortcut: Pillow هنا بلا raqm، فالتشكيل بـ arabic_reshaper + bidi؛ يكفي لسطر قصير.
    # Tajawal بلا أشكال «منفصلة» (الشكل المنفصل فيه هو الحرف الأصلي)، فما غاب عن الخط يعود إلى حرفه الأصلي
    cmap = TTFont(font).getBestCmap()
    shaped = "".join(ch if ord(ch) in cmap else unicodedata.normalize("NFKC", ch) for ch in arabic_reshaper.reshape(text))
    return get_display(shaped)


canvas = Image.new("RGBA", (W, H), BG + (255,))
d = ImageDraw.Draw(canvas)
d.rectangle((0, 0, 895, 7), fill=RED)  # شريط علوي أحمر ثم بنفسجي كالصورة السابقة
d.rectangle((896, 0, W, 7), fill=VIOLET)

# الأيقونة: قص الهوامش الشفافة وملاءمتها في 400 بكسل على اليسار
layer = Image.open(HERE / "layer.png").convert("RGBA")
layer = layer.crop(layer.getbbox())
k = 370 / max(layer.size)
layer = layer.resize((round(layer.width * k), round(layer.height * k)), Image.LANCZOS)
x, y = 250 - layer.width // 2, 330 - layer.height // 2

# هالة رمادية خفيفة خلف البلاطة الداكنة حتى تنفصل عن الخلفية، ووهج أحمر من شريط المسح
alpha = layer.getchannel("A")
halo = Image.new("RGBA", (W, H), (0, 0, 0, 0))
halo.paste((90, 90, 96, 255), (x, y), alpha.point(lambda a: a * 0.55))
canvas.alpha_composite(halo.filter(ImageFilter.GaussianBlur(40)))
r, g, b, a = layer.split()
red = ImageChops.multiply(ImageChops.subtract(r, g).point(lambda v: 255 if v > 120 else 0), a)
glow = Image.new("RGBA", (W, H), (0, 0, 0, 0))
glow.paste(RED + (255,), (x, y), red)
glow = glow.filter(ImageFilter.GaussianBlur(22))
canvas.alpha_composite(layer, (x, y))
# الوهج بالدمج screen حتى يضيء ولا يُعتّم الخط الأبيض فوق الشريط
glow = Image.alpha_composite(Image.new("RGBA", (W, H), (0, 0, 0, 255)), glow).convert("RGB")
canvas = Image.merge("RGBA", (*ImageChops.screen(canvas.convert("RGB"), glow).split(), canvas.getchannel("A")))

tx = 480
d = ImageDraw.Draw(canvas)
d.text((tx, 150), "Screen OCR Tool", font=ImageFont.truetype(BOLD, 92), fill="#FFFFFF")
d.text((tx, 262), ar("أداة قراءة النصوص من الشاشة", REGULAR), font=ImageFont.truetype(REGULAR, 44), fill="#F5F5F2")
small = ImageFont.truetype(REGULAR, 31)
d.text((tx, 338), "Copy text from anywhere on your screen", font=small, fill="#C9C9C9")
d.text((tx, 388), "Arabic + English · Translate · Search", font=small, fill="#C9C9C9")

chip_font = ImageFont.truetype(BOLD, 26)
cx = tx
for text, filled in ((f"v{VERSION}", True), ("Windows", False), ("Free & open source", False)):
    w = d.textlength(text, font=chip_font) + 56
    box = (cx, 440, cx + w, 502)
    if filled:
        d.rounded_rectangle(box, 31, fill=RED)
    else:
        d.rounded_rectangle(box, 31, outline="#4A4A4A", width=2)
    d.text(((box[0] + box[2]) / 2, 472), text, font=chip_font, fill="#FFFFFF", anchor="mm")
    cx = box[2] + 16
d.text((tx, 545), "by Ali Alhumedi", font=ImageFont.truetype(REGULAR, 28), fill="#9A9A9A")

canvas.convert("RGB").save(OUT, optimize=True)
assert Image.open(OUT).size == (W, H)
print("saved", OUT, "version", VERSION)
