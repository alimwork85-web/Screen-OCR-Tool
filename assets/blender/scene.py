# مشهد صورة المعاينة: نفس الأيقونة المجسّمة من icon.py بمنظور مائل، طبقة شفافة فقط.
# التشغيل: blender.exe -b --factory-startup -P assets/blender/scene.py
# يكتب layer.png بجانب هذا الملف (لا يُحفظ في git)؛ بعده: py -3.14 assets/blender/compose.py
import os, sys

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import icon  # noqa: E402

icon.build()
icon.render(os.path.join(HERE, "layer.png"), 900, tilt=True)
