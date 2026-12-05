# يبني أيقونة التطبيق (نفس هندسة tools/make_assets.py) مجسّمة، ويرسمها PNG بخلفية شفافة.
# التشغيل: blender.exe -b --factory-startup -P assets/blender/icon.py -- [--out ملف] [--size 1024] [--tilt]
# بلا --tilt: كاميرا عمودية من فوق تطابق التصميم المسطح (للأيقونة). مع --tilt: منظور مائل (لصورة المعاينة).
# الناتج طبقة وسيطة لا تُحفظ في git؛ بعدها tools/make_assets.py أو compose.py.
import argparse, math, os, sys
import bpy, bmesh

HERE = os.path.dirname(os.path.abspath(__file__))
INK, TILE, PAPER, WHITE, RED = "#0F0F0F", "#161616", "#F5F5F2", "#FFFFFF", "#E5352B"
M = 1024
S = 4 / M  # البلاطة 4 وحدات في Blender
# من tools/make_assets.py بوحدات 1024 (المحور y للأسفل كما في الصورة)
BRACKETS = [
    [(250, 400), (250, 250), (400, 250)],
    [(624, 250), (774, 250), (774, 400)],
    [(774, 624), (774, 774), (624, 774)],
    [(400, 774), (250, 774), (250, 624)],
]
HILITE = (330, 358, 694, 470, 26)
LINES = [(634, 414, 234, WHITE), (634, 552, 178, PAPER), (634, 640, 114, PAPER)]
STROKE_BRACKET, STROKE_LINE, RADIUS = 64, 44, 230


def lin(hex_):
    c = [int(hex_[i:i + 2], 16) / 255 for i in (1, 3, 5)]
    return (*[x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c], 1.0)


def material(name, hex_, rough, emit=0.0, spec=0.2):
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    p = m.node_tree.nodes["Principled BSDF"]
    p.inputs["Base Color"].default_value = lin(hex_)
    p.inputs["Roughness"].default_value = rough
    p.inputs["Specular IOR Level"].default_value = spec
    if emit:  # الشريط الأحمر يضيء كليزر المسح
        p.inputs["Emission Color"].default_value = lin(hex_)
        p.inputs["Emission Strength"].default_value = emit
    return m


def to_b(x, y):
    return ((x - M / 2) * S, (M / 2 - y) * S)


def arc(cx, cy, r, a0, sweep, steps=12):
    return [(cx + r * math.cos(a0 + sweep * i / steps), cy + r * math.sin(a0 + sweep * i / steps)) for i in range(steps + 1)]


def stroke_outline(pts, w):
    """محيط خط بعرض w بأطراف مستديرة وزاوية مستديرة (مثل joint/ellipse في make_assets)."""
    h = w / 2
    unit = lambda a, b: ((b[0] - a[0]) / math.dist(a, b), (b[1] - a[1]) / math.dist(a, b))
    ds = [unit(pts[i], pts[i + 1]) for i in range(len(pts) - 1)]
    ns = [(-dy, dx) for dx, dy in ds]
    ang = lambda v: math.atan2(v[1], v[0])
    out = []
    # الجهة +n من البداية إلى النهاية
    p0, p1 = pts[0], pts[-1]
    out.append((p0[0] + ns[0][0] * h, p0[1] + ns[0][1] * h))
    if len(pts) == 3:
        c, (n1, n2) = pts[1], ns
        turn = ds[0][0] * ds[1][1] - ds[0][1] * ds[1][0]
        if turn < 0:  # الجهة +n هي الخارجية: قوس
            out += arc(c[0], c[1], h, ang(n1), -math.pi / 2)
        else:
            out.append((c[0] + h * (n1[0] + n2[0]), c[1] + h * (n1[1] + n2[1])))
    n = ns[-1]
    out += arc(p1[0], p1[1], h, ang(n), -math.pi, 16)  # طرف النهاية
    if len(pts) == 3:
        c, (n1, n2) = pts[1], ns
        if turn < 0:
            out.append((c[0] - h * (n1[0] + n2[0]), c[1] - h * (n1[1] + n2[1])))
        else:
            out += arc(c[0], c[1], h, ang((-n2[0], -n2[1])), -math.pi / 2)
    out += arc(p0[0], p0[1], h, ang((-ns[0][0], -ns[0][1])), -math.pi, 16)[:-1]  # طرف البداية (آخر نقطة هي الأولى)
    return out


def rounded_rect(l, t, r, b, rad):
    pts = []
    for cx, cy, a in ((r - rad, t + rad, -90), (r - rad, b - rad, 0), (l + rad, b - rad, 90), (l + rad, t + rad, 180)):
        pts += arc(cx, cy, rad, math.radians(a), math.pi / 2, 16)
    return pts


def solid(name, outline, z, depth, mat, bevel):
    """مضلع مسطح بوحدات 1024 عند الارتفاع z، يُسمَّك للأسفل بمقدار depth مع حواف مشطوفة."""
    bm = bmesh.new()
    f = bm.faces.new([bm.verts.new((*to_b(x, y), z)) for x, y in outline])
    bm.normal_update()
    if f.normal.z < 0:  # قلب y يعكس الاتجاه، والتسميك يعتمد على اتجاه الوجه
        f.normal_flip()
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    ob = bpy.data.objects.new(name, me)
    bpy.context.collection.objects.link(ob)
    ob.data.materials.append(mat)
    so = ob.modifiers.new("solid", "SOLIDIFY")
    so.thickness, so.offset = depth, -1
    bev = ob.modifiers.new("bevel", "BEVEL")
    bev.width, bev.segments, bev.limit_method = bevel, 4, "ANGLE"
    return ob


def build():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    solid("tile", rounded_rect(0, 0, M, M, RADIUS), 0.0, 0.4, material("tile", TILE, 0.5, spec=0.06), 0.08)
    paper = material("paper", PAPER, 0.4)
    for i, pts in enumerate(BRACKETS):  # أقواس التصوير مرفوعة فوق البلاطة
        solid(f"bracket{i}", stroke_outline(pts, STROKE_BRACKET), 0.16, 0.2, paper, 0.035)
    l, t, r, b, rad = HILITE
    solid("hilite", rounded_rect(l, t, r, b, rad), 0.09, 0.12, material("red", RED, 0.3, emit=0.5), 0.03)
    for i, (right, y, length, color) in enumerate(LINES):
        z = 0.15 if i == 0 else 0.08  # السطر الأول فوق الشريط الأحمر
        mat = material(f"line{i}", color, 0.4)
        solid(f"line{i}", stroke_outline([(right - length, y), (right, y)], STROKE_LINE), z, 0.1, mat, 0.025)


def render(out, size, tilt=False):
    scene = bpy.context.scene
    cam_data = bpy.data.cameras.new("cam")
    cam = bpy.data.objects.new("cam", cam_data)
    if tilt:  # منظور خفيف من أسفل اليسار حتى يظهر سُمك القطع
        cam_data.lens = 85
        cam.location = (-1.4, -4.4, 12.5)
        aim = cam.constraints.new("TRACK_TO")  # الكاميرا تنظر إلى مركز البلاطة
        aim.target = bpy.data.objects["tile"]
    else:
        cam_data.type, cam_data.ortho_scale = "ORTHO", 4.0
        cam.location = (0, 0, 10)
    scene.collection.objects.link(cam)
    scene.camera = cam

    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle = 2.6, math.radians(12)
    sun_ob = bpy.data.objects.new("sun", sun)
    sun_ob.rotation_euler = (math.radians(32), 0, math.radians(-135))  # من أعلى اليسار
    scene.collection.objects.link(sun_ob)
    world = bpy.data.worlds.new("world")
    world.use_nodes = True
    bg = world.node_tree.nodes["Background"]
    bg.inputs["Color"].default_value = (1, 1, 1, 1)
    bg.inputs["Strength"].default_value = 0.3
    scene.world = world

    engines = bpy.types.RenderSettings.bl_rna.properties["engine"].enum_items.keys()
    scene.render.engine = next(e for e in engines if "EEVEE" in e)
    r = scene.render
    r.resolution_x = r.resolution_y = size
    r.film_transparent = True
    r.image_settings.file_format = "PNG"
    r.image_settings.color_mode = "RGBA"
    scene.view_settings.view_transform = "Standard"  # AgX يبهت الألوان
    r.filepath = os.path.abspath(out)
    bpy.ops.render.render(write_still=True)
    print("RENDERED", r.engine, r.filepath)


if __name__ == "__main__":
    argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    ap = argparse.ArgumentParser()
    ap.add_argument("--out", default=os.path.join(HERE, "icon-layer.png"))
    ap.add_argument("--size", type=int, default=1024)
    ap.add_argument("--tilt", action="store_true")
    args = ap.parse_args(argv)
    build()
    render(args.out, args.size, args.tilt)
