"""يصدّر أيقونات قائمة الشريط من ui_icons إلى v3/core/icons/ كأقنعة شفافية بالأبيض.

النواة تلوّنها وقت التشغيل، فيكفي قناع واحد لكل مقاس (16/20/24/32 = DPI 100/125/150/200%).
التشغيل من مجلد المشروع: py -3.14 v3/core/tools/export_menu_icons.py
"""
import os
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__)))))
sys.path.insert(0, ROOT)
import ui_icons

# أيقونتا النافذة والخروج معرّفتان في ocr_tool.py لا في ui_icons؛ نسخة منهما هنا كي لا نستورد الواجهة كلها
ui_icons.ICONS.setdefault("window", [("rect", 3, 5, 18, 14, 2.5), ("line", 3, 9.5, 21, 9.5)])
ui_icons.ICONS.setdefault("exit", [("poly", [(10, 4), (6, 4), (4, 6), (4, 18), (6, 20), (10, 20)]),
                                   ("poly", [(15, 8), (19, 12), (15, 16)]), ("line", 19, 12, 9, 12)])

OUT = os.path.join(ROOT, "v3", "core", "icons")
os.makedirs(OUT, exist_ok=True)
for name in ("capture", "clock", "copy", "window", "exit"):
    for size in (16, 20, 24, 32):
        ui_icons.render(name, size, "#FFFFFF").save(os.path.join(OUT, f"{name}_{size}.png"))
print("ok", OUT)
