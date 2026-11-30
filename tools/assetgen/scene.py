"""Сцена 1.1 «Доброе утро, Слой» — геометрия, UV, запекание света, экспорт.

blender -b -P scene.py -- <assets_dir> [--no-bake] [--samples N]

Координаты Blender: x — восток, y — север, z — вверх. Пол квартиры z=0,
квартира на третьем этаже (улица z=-7). Окно комнаты смотрит на север.
Экспорт glTF переводит в Y-up: (x, y, z) -> (x, z, -y).
"""
import bpy, bmesh, math, random, sys, os, json
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
ASSETS = os.path.abspath(argv[0] if argv else "assets")
BAKE = "--no-bake" not in argv
SAMPLES = int(argv[argv.index("--samples") + 1]) if "--samples" in argv else 96
# разрешение лайтмапы интерьера (улица — вдвое меньше); 1024 печётся ~12 мин на 2 ядрах
LM_RES = int(argv[argv.index("--lm-res") + 1]) if "--lm-res" in argv else 1024
OUT_MODELS = os.path.join(ASSETS, "models")
OUT_LM = os.path.join(ASSETS, "lightmaps")
os.makedirs(OUT_MODELS, exist_ok=True)
os.makedirs(OUT_LM, exist_ok=True)
random.seed(1933)

bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

# ------------------------------------------------------------------
# Материалы: имя = набор текстур в игре; цвет — только для запекания
# (отражённый свет), tile — метров на один повтор текстуры (None — по размеру)
# ------------------------------------------------------------------
MATS = {
    "wallpaper": ((0.42, 0.38, 0.27), 1.0),
    "parquet": ((0.25, 0.13, 0.06), 2.0),
    "plaster": ((0.70, 0.68, 0.63), 2.0),
    "wood_dark": ((0.07, 0.035, 0.02), 1.0),
    "wood_light": ((0.36, 0.22, 0.11), 1.0),
    "fabric_plaid": ((0.15, 0.05, 0.05), None),
    "rug": ((0.20, 0.04, 0.05), None),
    "metal_white": ((0.65, 0.63, 0.58), 1.0),
    "metal_door": ((0.12, 0.07, 0.04), 1.0),
    "metal_dark": ((0.04, 0.04, 0.05), 1.0),
    "tiles": ((0.75, 0.76, 0.71), 0.9),
    "concrete": ((0.22, 0.22, 0.20), 2.0),
    "paint_wall": ((0.45, 0.50, 0.45), None),
    "asphalt": ((0.03, 0.03, 0.03), 6.0),
    "facade": ((0.22, 0.20, 0.18), None),
    "cork": ((0.33, 0.20, 0.10), 0.6),
    "books": ((0.12, 0.06, 0.05), None),
    "paper": ((0.80, 0.77, 0.66), None),
    "label": ((0.85, 0.80, 0.60), None),
    "curtain": ((0.08, 0.02, 0.02), None),
    "coat": ((0.05, 0.04, 0.03), 1.0),
    "lampshade": ((0.80, 0.60, 0.35), None),
    "bulb": ((1.0, 0.8, 0.5), None),
    "screen": ((0.0, 0.5, 0.6), None),
    "string_red": ((0.5, 0.02, 0.02), None),
    "black": ((0.01, 0.01, 0.01), None),
    "chrome": ((0.6, 0.6, 0.6), 1.0),
    "glass": ((0.8, 0.85, 0.9), None),
}
_mat_cache = {}


def mat(name):
    if name in _mat_cache:
        return _mat_cache[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    bsdf = m.node_tree.nodes["Principled BSDF"]
    c = MATS[name][0]
    bsdf.inputs["Base Color"].default_value = (*c, 1)
    bsdf.inputs["Roughness"].default_value = 0.7
    if name == "bulb":
        bsdf.inputs["Emission Color"].default_value = (1.0, 0.75, 0.45, 1)
        bsdf.inputs["Emission Strength"].default_value = 12.0
    if name == "screen":
        bsdf.inputs["Emission Color"].default_value = (0.0, 0.7, 0.86, 1)
        bsdf.inputs["Emission Strength"].default_value = 3.0
    _mat_cache[name] = m
    return m


COLL = {}


def coll(name):
    if name not in COLL:
        c = bpy.data.collections.new(name)
        scene.collection.children.link(c)
        COLL[name] = c
    return COLL[name]


COLLIDERS = []   # боксы для физики (в координатах игры)
MARKERS = {}     # именованные точки (в координатах игры)


def to_game(v):
    return [round(v[0], 4), round(v[2], 4), round(-v[1], 4)]


def finish(name, bm, material, group, uv="world", tile=None, collide=True, rot_z=0.0, loc=(0, 0, 0)):
    """bmesh -> объект; UV0 по миру/по размеру, UV1 (лайтмапа) позже."""
    m = mat(material)
    ngons = [f for f in bm.faces if len(f.verts) > 4]
    if ngons:
        bmesh.ops.triangulate(bm, faces=ngons)
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    me.materials.append(m)
    obj = bpy.data.objects.new(name, me)
    coll(group).objects.link(obj)
    obj.location = loc
    obj.rotation_euler = (0, 0, rot_z)
    bpy.context.view_layer.update()
    # UV0
    t = tile if tile is not None else MATS[material][1]
    uv_l = me.uv_layers.new(name="UVMap")
    mw = obj.matrix_world
    bbmin = Vector((min(v.co.x for v in me.vertices), min(v.co.y for v in me.vertices), min(v.co.z for v in me.vertices)))
    bbmax = Vector((max(v.co.x for v in me.vertices), max(v.co.y for v in me.vertices), max(v.co.z for v in me.vertices)))
    size = bbmax - bbmin
    for poly in me.polygons:
        n = poly.normal
        ax = max(range(3), key=lambda i: abs(n[i]))
        a, b = [(1, 2), (0, 2), (0, 1)][ax]
        for li in poly.loop_indices:
            vi = me.loops[li].vertex_index
            if uv == "world" and t:
                p = mw @ me.vertices[vi].co
                u, v = p[a] / t, p[b] / t
                if ax == 0 and n[0] < 0: u = -u
                if ax == 1 and n[1] > 0: u = -u
            else:
                p = me.vertices[vi].co
                u = (p[a] - bbmin[a]) / max(size[a], 1e-4)
                v = (p[b] - bbmin[b]) / max(size[b], 1e-4)
            uv_l.data[li].uv = (u, v)
    for p in me.polygons:
        p.use_smooth = False
    if collide and group in ("interior", "exterior"):
        # бокс по габаритам (с учётом поворота вокруг z)
        c = mw @ ((bbmin + bbmax) / 2)
        COLLIDERS.append({"name": name, "center": to_game(c),
                          "half": [round(size.x / 2, 4), round(size.z / 2, 4), round(size.y / 2, 4)],
                          "yaw": round(rot_z, 5)})
    return obj


def bm_box(sx, sy, sz, bevel=0.0, segments=1):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=(sx, sy, sz), verts=bm.verts)
    if bevel > 0:
        bmesh.ops.bevel(bm, geom=bm.edges[:], offset=bevel, segments=segments, affect="EDGES", profile=0.5)
    return bm


def box(name, center, size, material, group="interior", bevel=0.0, uv="world", tile=None, collide=True, rot_z=0.0):
    bm = bm_box(*size, bevel=bevel, segments=1 if bevel < 0.02 else 2)
    return finish(name, bm, material, group, uv, tile, collide, rot_z, center)


def cyl(name, center, radius, depth, material, group="interior", seg=16, r2=None, collide=False, uv="world", tile=None, axis="z"):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=seg, radius1=radius, radius2=r2 if r2 is not None else radius, depth=depth)
    if axis == "x":
        bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=Matrix.Rotation(math.pi / 2, 3, "Y"))
    if axis == "y":
        bmesh.ops.rotate(bm, verts=bm.verts, cent=(0, 0, 0), matrix=Matrix.Rotation(math.pi / 2, 3, "X"))
    o = finish(name, bm, material, group, uv, tile, collide, 0.0, center)
    for p in o.data.polygons:
        p.use_smooth = True
    return o


def sphere(name, center, radius, material, group="interior", scale=(1, 1, 1)):
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=16, v_segments=10, radius=radius)
    bmesh.ops.scale(bm, vec=scale, verts=bm.verts)
    o = finish(name, bm, material, group, "fit", None, False, 0.0, center)
    for p in o.data.polygons:
        p.use_smooth = True
    return o


def marker(name, pos, **extra):
    MARKERS[name] = {"pos": to_game(Vector(pos)), **extra}


# ==================================================================
#  КВАРТИРА
# ==================================================================
H = 2.8      # высота потолка
T = 0.15     # толщина стен

# --- пол и потолок по зонам (чтобы лайтмапа делилась аккуратно)
box("ENV_floor_room", (2.5, 2.5, -0.05), (5.0, 5.0, 0.1), "parquet")
box("ENV_floor_kitchen", (6.5, 3.5, -0.05), (3.0, 3.0, 0.1), "tiles", tile=0.6)
box("ENV_floor_hall", (6.5, 1.0, -0.05), (3.0, 2.0, 0.1), "parquet")
box("ENV_ceiling", (4.0, 2.5, H + 0.05), (8.3, 5.3, 0.1), "plaster", collide=True)
rugo = box("PROP_rug", (2.6, 2.3, 0.006), (2.4, 1.7, 0.012), "rug", uv="fit", collide=False)

# --- наружные стены
def wall_with_window(prefix, x0, x1, y, wx0, wx1, sill=0.85, top=2.35, mat_in="wallpaper"):
    """Северная стена с проёмом окна."""
    box(f"{prefix}_a", ((x0 + wx0) / 2, y + T / 2, H / 2), (wx0 - x0, T, H), mat_in)
    box(f"{prefix}_b", ((wx1 + x1) / 2, y + T / 2, H / 2), (x1 - wx1, T, H), mat_in)
    box(f"{prefix}_c", ((wx0 + wx1) / 2, y + T / 2, sill / 2), (wx1 - wx0, T, sill), mat_in)
    box(f"{prefix}_d", ((wx0 + wx1) / 2, y + T / 2, (top + H) / 2), (wx1 - wx0, T, H - top), mat_in)
    # откосы
    box(f"{prefix}_reveal_l", (wx0 + 0.01, y + T / 2, (sill + top) / 2), (0.02, T, top - sill), "plaster", collide=False)
    box(f"{prefix}_reveal_r", (wx1 - 0.01, y + T / 2, (sill + top) / 2), (0.02, T, top - sill), "plaster", collide=False)
    # подоконник
    box(f"{prefix}_sill", ((wx0 + wx1) / 2, y - 0.06, sill + 0.02), (wx1 - wx0 + 0.16, 0.3, 0.04), "metal_white", bevel=0.008)


wall_with_window("ENV_wall_n_room", -T, 5.0, 5.0, 1.4, 3.6)
wall_with_window("ENV_wall_n_kit", 5.0, 8.0 + T, 5.0, 6.0, 7.1, sill=0.95, top=2.25, mat_in="wallpaper")
box("ENV_wall_s", (4.0, -T / 2, H / 2), (8.3, T, H), "wallpaper")
box("ENV_wall_w", (-T / 2, 2.5, H / 2), (T, 5.3, H), "wallpaper")
# восточная стена прихожей с входной дверью (y 0.55..1.45, высота 2.05)
box("ENV_wall_e_a", (8.0 + T / 2, 0.275 - T / 2 + 0.0, H / 2), (T, 0.55 + T, H), "wallpaper")
box("ENV_wall_e_b", (8.0 + T / 2, (1.45 + 5.15) / 2, H / 2), (T, 5.15 - 1.45, H), "wallpaper")
box("ENV_wall_e_c", (8.0 + T / 2, 1.0, (2.05 + H) / 2), (T, 0.9, H - 2.05), "wallpaper")

# --- внутренние стены: комната | прихожая+кухня (x=5), кухня | прихожая (y=2)
box("ENV_wall_x5_a", (5.0, 0.3, H / 2), (0.12, 0.6, H), "wallpaper")          # y 0..0.6
box("ENV_wall_x5_b", (5.0, 3.3, H / 2), (0.12, 3.4, H), "wallpaper")          # y 1.6..5
box("ENV_wall_x5_c", (5.0, 1.1, (2.05 + H) / 2), (0.12, 1.0, H - 2.05), "wallpaper")
box("ENV_wall_y2_a", (5.35, 2.0, H / 2), (0.7, 0.12, H), "wallpaper")          # x 5..5.7
box("ENV_wall_y2_b", (7.35, 2.0, H / 2), (1.3, 0.12, H), "wallpaper")          # x 6.7..8
box("ENV_wall_y2_c", (6.2, 2.0, (2.05 + H) / 2), (1.0, 0.12, H - 2.05), "wallpaper")

# --- плинтусы и наличники
def baseboard(name, a, b):
    a, b = Vector(a), Vector(b)
    d = b - a
    ln = d.length
    ang = math.atan2(d.y, d.x)
    box(name, ((a.x + b.x) / 2, (a.y + b.y) / 2, 0.05), (ln, 0.02, 0.1), "wood_dark", collide=False, rot_z=ang)

baseboard("ENV_bb_1", (0.0, 0.01), (4.94, 0.01))
baseboard("ENV_bb_2", (0.01, 0.0), (0.01, 4.99))
baseboard("ENV_bb_3", (0.0, 4.99), (1.4, 4.99))
baseboard("ENV_bb_4", (3.6, 4.99), (4.94, 4.99))
baseboard("ENV_bb_5", (4.93, 1.6), (4.93, 4.99))
baseboard("ENV_bb_6", (5.07, 0.01), (7.99, 0.01))
baseboard("ENV_bb_7", (7.99, 1.45), (7.99, 1.94))
for i, (y0, y1) in enumerate([(0.6, 1.6)]):
    box(f"ENV_casing_room_{i}a", (4.93, y0 - 0.04, 1.05), (0.03, 0.08, 2.1), "wood_dark", collide=False)
    box(f"ENV_casing_room_{i}b", (4.93, y1 + 0.04, 1.05), (0.03, 0.08, 2.1), "wood_dark", collide=False)
    box(f"ENV_casing_room_{i}c", (4.93, (y0 + y1) / 2, 2.09), (0.03, y1 - y0 + 0.16, 0.08), "wood_dark", collide=False)
box("ENV_casing_door_a", (7.93, 0.51, 1.04), (0.03, 0.08, 2.08), "wood_dark", collide=False)
box("ENV_casing_door_b", (7.93, 1.49, 1.04), (0.03, 0.08, 2.08), "wood_dark", collide=False)
box("ENV_casing_door_c", (7.93, 1.0, 2.09), (0.03, 1.06, 0.08), "wood_dark", collide=False)

# --- окна: рамы (деревянные, крашеные), стекло отдельно
def window_frame(prefix, x0, x1, y, sill, top, panes=3):
    w = x1 - x0
    box(f"{prefix}_frame_b", ((x0 + x1) / 2, y + 0.08, sill + 0.03), (w, 0.08, 0.06), "metal_white", bevel=0.006, collide=False)
    box(f"{prefix}_frame_t", ((x0 + x1) / 2, y + 0.08, top - 0.03), (w, 0.08, 0.06), "metal_white", bevel=0.006, collide=False)
    box(f"{prefix}_frame_l", (x0 + 0.03, y + 0.08, (sill + top) / 2), (0.06, 0.08, top - sill), "metal_white", bevel=0.006, collide=False)
    box(f"{prefix}_frame_r", (x1 - 0.03, y + 0.08, (sill + top) / 2), (0.06, 0.08, top - sill), "metal_white", bevel=0.006, collide=False)
    for i in range(1, panes):
        x = x0 + w * i / panes
        box(f"{prefix}_mullion_{i}", (x, y + 0.08, (sill + top) / 2), (0.06, 0.09, top - sill), "metal_white", bevel=0.006, collide=False)
    fr = sill + (top - sill) * 0.72
    box(f"{prefix}_transom", ((x0 + x1) / 2, y + 0.08, fr), (w, 0.09, 0.05), "metal_white", bevel=0.006, collide=False)
    # ручки
    for i in range(panes):
        x = x0 + w * (i + 0.5) / panes + 0.18
        box(f"{prefix}_handle_{i}", (x, y + 0.03, sill + 0.55), (0.02, 0.04, 0.12), "chrome", collide=False)
    # стекло (отдельная коллекция: прозрачный шейдер с каплями)
    g = box(f"GLASS_{prefix}", ((x0 + x1) / 2, y + 0.09, (sill + top) / 2), (w - 0.06, 0.006, top - sill - 0.06), "glass", group="glass", uv="fit", collide=False)
    # коллайдер стекла, чтобы не выпасть
    COLLIDERS.append({"name": g.name, "center": to_game(Vector(((x0 + x1) / 2, y + 0.09, (sill + top) / 2))),
                      "half": [w / 2, (top - sill) / 2, 0.05], "yaw": 0.0})
    return g

window_frame("WIN_room", 1.4, 3.6, 5.0, 0.85, 2.35, panes=3)
window_frame("WIN_kitchen", 6.0, 7.1, 5.0, 0.95, 2.25, panes=2)
marker("window_room", (2.5, 5.08, 1.6), size=[2.2, 1.5])
marker("window_kitchen", (6.55, 5.08, 1.6), size=[1.1, 1.3])

# --- батарея под окном (чугунная, рёбрами)
for i in range(12):
    box(f"ENV_radiator_{i:02d}", (1.95 + i * 0.1, 4.87, 0.45), (0.07, 0.09, 0.56), "metal_white", bevel=0.012, collide=False)
box("ENV_radiator_pipe", (2.5, 4.92, 0.12), (1.6, 0.03, 0.03), "metal_white", collide=False)

# --- шторы (ткань волнами) и карниз
def curtain(name, x0, x1, y):
    bm = bmesh.new()
    nx, nz = 24, 10
    w, h = x1 - x0, 2.55
    verts = []
    for j in range(nz + 1):
        row = []
        for i in range(nx + 1):
            u = i / nx
            z = 2.6 - h * j / nz
            yy = y - 0.18 - 0.05 * math.sin(u * math.pi * 7) - 0.01 * (j / nz)
            row.append(bm.verts.new((x0 + w * u, yy, z)))
        verts.append(row)
    for j in range(nz):
        for i in range(nx):
            bm.faces.new((verts[j][i], verts[j][i + 1], verts[j + 1][i + 1], verts[j + 1][i]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    # толщина, чтобы свет не протекал
    bmesh.ops.solidify(bm, geom=bm.faces[:], thickness=0.01)
    o = finish(name, bm, "curtain", "interior", "fit", None, False)
    for p in o.data.polygons:
        p.use_smooth = True
    return o

curtain("ENV_curtain_l", 0.9, 1.6, 5.0)
curtain("ENV_curtain_r", 3.4, 4.1, 5.0)
cyl("ENV_curtain_rod", (2.5, 4.8, 2.65), 0.012, 3.4, "chrome", axis="x")

# --- кровать
box("PROP_bed_frame", (0.62, 4.0, 0.2), (1.0, 2.0, 0.4), "wood_dark", bevel=0.02)
box("PROP_bed_headboard", (0.62, 4.97, 0.55), (1.0, 0.06, 1.1), "wood_dark", bevel=0.015)
box("PROP_bed_mattress", (0.62, 4.0, 0.47), (0.94, 1.94, 0.16), "fabric_plaid", bevel=0.05, uv="fit")
box("PROP_bed_blanket", (0.63, 3.7, 0.57), (0.98, 1.3, 0.05), "fabric_plaid", bevel=0.025, uv="world", tile=0.8)
sphere("PROP_bed_pillow", (0.62, 4.68, 0.63), 0.3, "paper", scale=(1.2, 0.6, 0.25))

# --- стол, лампа, Карманный С.Д.
box("PROP_desk_top", (4.2, 4.55, 0.74), (1.3, 0.7, 0.04), "wood_dark", bevel=0.01)
for i, (dx, dy) in enumerate([(-0.6, -0.3), (0.6, -0.3), (-0.6, 0.3), (0.6, 0.3)]):
    box(f"PROP_desk_leg_{i}", (4.2 + dx, 4.55 + dy, 0.36), (0.05, 0.05, 0.72), "wood_dark", collide=False)
box("PROP_desk_drawer", (4.55, 4.55, 0.6), (0.5, 0.64, 0.2), "wood_dark", bevel=0.008)
cyl("PROP_desklamp_base", (4.65, 4.75, 0.775), 0.08, 0.03, "metal_dark")
cyl("PROP_desklamp_arm", (4.65, 4.75, 1.0), 0.01, 0.45, "metal_dark")
cyl("PROP_desklamp_shade", (4.55, 4.7, 1.2), 0.11, 0.16, "metal_dark", r2=0.04)
sphere("PROP_desklamp_bulb", (4.55, 4.7, 1.14), 0.035, "bulb")
marker("light_desk", (4.55, 4.7, 1.12), color=[1.0, 0.78, 0.55], lumens=500, kind="spot")
box("PROP_paper_stack", (3.85, 4.5, 0.77), (0.3, 0.22, 0.02), "paper", uv="fit", collide=False)
box("PROP_paper_loose", (4.15, 4.35, 0.762), (0.21, 0.29, 0.002), "paper", uv="fit", collide=False, rot_z=0.3)
marker("pocket_sd", (4.25, 4.55, 0.78))

# --- пробковая доска с карточками и нитями
box("PROP_board_cork", (2.4, 0.03, 1.6), (1.6, 0.04, 1.0), "cork", bevel=0.01)
box("PROP_board_frame", (2.4, 0.015, 1.6), (1.66, 0.02, 1.06), "wood_dark", collide=False)
pins = []
for i in range(9):
    x = 1.75 + (i % 3) * 0.45 + random.uniform(-0.08, 0.08)
    z = 1.85 - (i // 3) * 0.28 + random.uniform(-0.04, 0.04)
    box(f"PROP_board_card_{i}", (x, 0.055, z), (0.16 if i % 2 else 0.12, 0.004, 0.11), "paper", uv="fit", collide=False, rot_z=0)
    pins.append(Vector((x, 0.06, z + 0.04)))
for i, (a, b) in enumerate([(0, 4), (4, 8), (1, 4), (2, 4), (3, 7), (5, 7), (6, 4)]):
    pa, pb = pins[a], pins[b]
    d = pb - pa
    o = cyl(f"PROP_board_string_{i}", (pa + pb) / 2, 0.0025, d.length, "string_red", seg=6)
    o.rotation_mode = "QUATERNION"
    o.rotation_quaternion = Vector((0, 0, 1)).rotation_difference(d.normalized())

# --- книжный шкаф и книги
box("PROP_shelf_body_l", (0.2, 1.4, 1.0), (0.36, 0.03, 2.0), "wood_dark")
box("PROP_shelf_body_r", (0.2, 2.6, 1.0), (0.36, 0.03, 2.0), "wood_dark")
box("PROP_shelf_back", (0.03, 2.0, 1.0), (0.02, 1.2, 2.0), "wood_dark", collide=False)
box("PROP_shelf_top", (0.2, 2.0, 1.99), (0.38, 1.24, 0.03), "wood_dark")
shelves = [0.06, 0.48, 0.9, 1.32, 1.7]
for i, z in enumerate(shelves):
    box(f"PROP_shelf_{i}", (0.2, 2.0, z), (0.34, 1.18, 0.025), "wood_dark", collide=False)
bi = 0
for z in shelves[:-1]:
    y = 1.43
    while y < 2.55:
        w = random.uniform(0.025, 0.06)
        h = random.uniform(0.2, 0.34)
        if random.random() < 0.07:
            y += 0.08; continue
        box(f"PROP_book_{bi:03d}", (0.22, y + w / 2, z + 0.0125 + h / 2), (random.uniform(0.15, 0.22), w, h), "books",
            uv="fit", collide=False, rot_z=random.uniform(-0.03, 0.03))
        y += w + 0.003
        bi += 1

# --- шкаф платяной
box("PROP_wardrobe", (4.2, 0.33, 1.05), (1.2, 0.6, 2.1), "wood_dark", bevel=0.012)
box("PROP_wardrobe_line", (4.2, 0.632, 1.05), (0.01, 0.01, 1.9), "black", collide=False)
for i, x in enumerate([4.12, 4.28]):
    box(f"PROP_wardrobe_knob_{i}", (x, 0.645, 1.1), (0.02, 0.025, 0.06), "chrome", collide=False)

# --- люстра (абажур) — выключена утром
cyl("PROP_pendant_cord", (2.5, 2.5, 2.55), 0.006, 0.5, "black")
cyl("PROP_pendant_shade", (2.5, 2.5, 2.22), 0.32, 0.22, "lampshade", r2=0.12, seg=24)
marker("light_pendant", (2.5, 2.5, 2.15), color=[1.0, 0.75, 0.5], lumens=900, kind="point")

# --- кухня
box("PROP_kit_counter", (7.7, 2.95, 0.43), (0.6, 1.7, 0.86), "wood_light", bevel=0.01)
box("PROP_kit_worktop", (7.68, 2.95, 0.88), (0.66, 1.74, 0.04), "metal_dark", bevel=0.005)
box("PROP_kit_stove", (7.68, 3.5, 0.905), (0.5, 0.5, 0.01), "metal_dark", collide=False)
for i, (dx, dy) in enumerate([(-0.12, -0.12), (0.12, -0.12), (-0.12, 0.12), (0.12, 0.12)]):
    cyl(f"PROP_kit_burner_{i}", (7.68 + dx, 3.5 + dy, 0.915), 0.07, 0.01, "black")
box("PROP_kit_sink", (7.68, 2.5, 0.89), (0.45, 0.4, 0.02), "chrome", collide=False)
cyl("PROP_kit_tap", (7.92, 2.5, 1.0), 0.012, 0.22, "chrome")
box("PROP_kit_upper", (7.82, 2.95, 1.85), (0.35, 1.7, 0.7), "wood_light", bevel=0.01)
box("ENV_kit_backsplash", (7.99, 2.95, 1.23), (0.01, 1.7, 0.66), "tiles", collide=False, tile=0.6)
marker("light_kitchen", (7.6, 2.95, 1.45), color=[1.0, 0.8, 0.6], lumens=350, kind="point")
# холодильник «ЗИЛ»
box("PROP_fridge", (7.62, 4.55, 0.8), (0.7, 0.66, 1.6), "metal_white", bevel=0.06)
box("PROP_fridge_handle", (7.26, 4.4, 1.15), (0.03, 0.05, 0.25), "chrome", collide=False)
# стол и табуреты
box("PROP_kit_table", (6.5, 4.4, 0.73), (1.0, 0.7, 0.04), "wood_light", bevel=0.008)
for i, (dx, dy) in enumerate([(-0.45, -0.3), (0.45, -0.3), (-0.45, 0.3), (0.45, 0.3)]):
    box(f"PROP_kit_table_leg_{i}", (6.5 + dx, 4.4 + dy, 0.355), (0.04, 0.04, 0.71), "wood_light", collide=False)
box("PROP_kit_cloth", (6.5, 4.4, 0.753), (0.7, 0.5, 0.004), "fabric_plaid", collide=False, uv="fit")

# --- прихожая
box("PROP_hall_shoe", (5.6, 0.2, 0.2), (0.9, 0.32, 0.4), "wood_dark", bevel=0.01)
box("PROP_hall_mirror", (5.04, 1.85, 1.5), (0.02, 0.03, 0.03), "chrome", collide=False)
cyl("PROP_coatrack_pole", (7.75, 1.85, 0.9), 0.025, 1.8, "wood_dark")
cyl("PROP_coatrack_base", (7.75, 1.85, 0.03), 0.22, 0.04, "wood_dark")
box("PROP_coat_hanging", (7.75, 1.72, 1.15), (0.45, 0.16, 0.9), "coat", bevel=0.06, collide=False)
cyl("PROP_hat_hanging", (7.75, 1.95, 1.75), 0.15, 0.04, "coat")
cyl("PROP_hat_crown", (7.75, 1.95, 1.82), 0.1, 0.11, "coat", r2=0.085)
marker("light_hall", (6.5, 1.0, 2.6), color=[1.0, 0.72, 0.45], lumens=250, kind="point")
cyl("PROP_hall_bulb_socket", (6.5, 1.0, 2.72), 0.04, 0.1, "black")
sphere("PROP_hall_bulb", (6.5, 1.0, 2.63), 0.04, "bulb")

# --- входная дверь: носитель ярлыка [НЕ СУЩЕСТВУЕТ] (динамическая — открывается)
door = box("DOOR_entrance", (8.0 + T / 2, 1.0, 1.025), (0.05, 0.88, 2.05), "metal_door", group="dynamic", bevel=0.01, collide=False)
box("DOOR_entrance_handle", (7.95, 1.32, 1.0), (0.04, 0.12, 0.03), "chrome", group="dynamic", collide=False)
box("DOOR_entrance_lock", (7.97, 1.32, 1.08), (0.02, 0.05, 0.07), "chrome", group="dynamic", collide=False)
cyl("DOOR_entrance_peephole", (7.97, 1.0, 1.5), 0.012, 0.03, "chrome", group="dynamic", axis="x")
marker("door_hinge", (8.0 + T / 2, 0.56, 1.025))

# ==================================================================
#  ЛЕСТНИЧНАЯ КЛЕТКА
# ==================================================================
box("ENV_stair_floor", (9.3, 1.0, -0.05), (2.4, 3.0, 0.1), "concrete")
box("ENV_stair_ceiling", (9.3, 1.0, H + 0.05), (2.4, 3.0, 0.1), "plaster")
box("ENV_stair_wall_e", (10.5 + T / 2, 1.0, H / 2), (T, 3.0, H), "paint_wall", uv="fit")
box("ENV_stair_wall_n", (9.3, 2.5 + T / 2, H / 2), (2.4 + T, T, H), "paint_wall", uv="fit")
box("ENV_stair_wall_s", (9.3, -0.5 - T / 2, H / 2), (2.4 + T, T, H), "paint_wall", uv="fit")
box("ENV_stair_rail", (9.9, 1.0, 0.9), (0.04, 2.4, 0.04), "metal_dark", collide=False)
marker("light_stair", (9.3, 1.0, 2.6), color=[1.0, 0.55, 0.3], lumens=180, kind="point")
cyl("ENV_stair_bulb", (9.3, 1.0, 2.68), 0.05, 0.12, "bulb")

# ==================================================================
#  УЛИЦА (окно комнаты на 2-м этаже)
# ==================================================================
# Широкий тротуар-бульвар под окном: из окна (подоконник ограничивает
# взгляд вниз примерно 55°) видно всё, что дальше ~4 м от фасада.
Z0 = -4.2
# собственный фасад: ниже пола, выше потолка и по бокам от квартиры
FY = 5.0 + T + 0.1
box("EXT_facade_own_low", (4.0, FY, (Z0 + 0.0) / 2), (40.0, 0.2, -Z0), "facade", group="exterior", uv="world", tile=8.0, collide=False)
box("EXT_facade_own_high", (4.0, FY, H + 2.0), (40.0, 0.2, 4.0), "facade", group="exterior", uv="world", tile=8.0, collide=False)
box("EXT_facade_own_w", (-10.15, FY, H / 2), (20.0, 0.2, H), "facade", group="exterior", uv="world", tile=8.0, collide=False)
box("EXT_facade_own_e", (18.15, FY, H / 2), (20.0, 0.2, H), "facade", group="exterior", uv="world", tile=8.0, collide=False)
box("EXT_sidewalk_near", (4.0, 8.6, Z0 - 0.05), (60.0, 6.8, 0.3), "concrete", group="exterior", tile=1.5)
box("EXT_curb_near", (4.0, 12.05, Z0 + 0.02), (60.0, 0.2, 0.16), "concrete", group="exterior")
box("EXT_road", (4.0, 15.6, Z0 - 0.1), (60.0, 7.0, 0.2), "asphalt", group="exterior", tile=6.0)
box("EXT_curb_far", (4.0, 19.15, Z0 + 0.02), (60.0, 0.2, 0.16), "concrete", group="exterior")
box("EXT_sidewalk_far", (4.0, 20.6, Z0 - 0.05), (60.0, 2.8, 0.3), "concrete", group="exterior", tile=1.5)
box("EXT_building_far", (4.0, 22.5, Z0 + 12.0), (60.0, 1.0, 24.0), "facade", group="exterior", uv="world", tile=8.0)
box("EXT_building_far_roof", (4.0, 23.0, Z0 + 24.1), (60.0, 2.0, 0.2), "concrete", group="exterior")
LAMP_X = [-6.0, 6.0, 18.0]
LAMP_Y = 12.75
for i, x in enumerate(LAMP_X):
    cyl(f"EXT_lamp_pole_{i}", (x, 11.6, Z0 + 2.5), 0.06, 5.0, "metal_dark", group="exterior")
    box(f"EXT_lamp_arm_{i}", (x, 12.2, Z0 + 4.95), (0.06, 1.2, 0.06), "metal_dark", group="exterior", collide=False)
    box(f"EXT_lamp_head_{i}", (x, LAMP_Y, Z0 + 4.9), (0.25, 0.45, 0.1), "metal_dark", group="exterior", collide=False)
    box(f"EXT_lamp_glow_{i}", (x, LAMP_Y, Z0 + 4.84), (0.2, 0.38, 0.02), "bulb", group="exterior", collide=False)
    marker(f"light_street_{i}", (x, LAMP_Y, Z0 + 4.7), color=[1.0, 0.62, 0.32], lumens=6000, kind="point")
# машина «Волга» — коробочкой, у бордюра
box("EXT_car_body", (2.0, 13.3, Z0 + 0.55), (4.6, 1.8, 0.7), "metal_dark", group="exterior", bevel=0.12)
box("EXT_car_cabin", (1.8, 13.3, Z0 + 1.15), (2.4, 1.6, 0.55), "metal_dark", group="exterior", bevel=0.15)
for i, (dx, dy) in enumerate([(-1.4, -0.85), (1.4, -0.85), (-1.4, 0.85), (1.4, 0.85)]):
    cyl(f"EXT_car_wheel_{i}", (2.0 + dx, 13.3 + dy, Z0 + 0.32), 0.32, 0.22, "black", group="exterior", axis="y")
# тумба, которой «нет» по Сигнету, и урна
cyl("EXT_bollard", (-1.0, 10.6, Z0 + 0.5), 0.18, 1.0, "metal_dark", group="exterior", collide=True)
marker("bollard", (-1.0, 10.6, Z0 + 1.1))
marker("phantom", (9.0, 10.0, Z0 + 0.6))
cyl("EXT_bin", (11.0, 11.4, Z0 + 0.4), 0.22, 0.8, "metal_dark", group="exterior")
# пути прохожих (в координатах игры)
marker("street_y_near", (0, 10.0, Z0))
marker("street_y_far", (0, 20.5, Z0))
marker("street_z", (0, 0, Z0))

# точка старта и триггеры
marker("spawn", (1.25, 2.7, 0.0), yaw=0.0)
marker("exit_zone", (9.3, 1.0, 1.0), half=[0.9, 1.2, 1.2])

# ==================================================================
#  Динамические предметы (Grab): каждый — отдельный объект с центром
# ==================================================================
def prop(name, center, size, material, mass, uv="fit", bevel=0.004, tile=None, label=None):
    o = box(name, center, size, material, group="dynamic", bevel=bevel, uv=uv, tile=tile, collide=False)
    o["mass"] = mass
    if label:
        o["label"] = label
    return o

prop("GRAB_book_korzybski", (4.4, 4.35, 0.89), (0.17, 0.24, 0.05), "books", 1.1)
prop("GRAB_mug", (3.9, 4.3, 0.81), (0.08, 0.08, 0.1), "metal_white", 0.3)
prop("GRAB_kettle", (7.62, 3.38, 1.0), (0.2, 0.16, 0.18), "chrome", 1.2, bevel=0.04)
prop("GRAB_chair", (4.1, 4.0, 0.45), (0.42, 0.42, 0.9), "wood_dark", 6.0, uv="world", label="UndefinedObject")
prop("GRAB_crate", (5.6, 1.4, 0.25), (0.5, 0.5, 0.5), "wood_light", 4.0, uv="world", label="Heavy", bevel=0.01)
prop("GRAB_stool", (6.2, 3.8, 0.23), (0.34, 0.34, 0.46), "wood_light", 2.5, uv="world", label="UndefinedObject")
prop("POCKET_SD", (4.25, 4.55, 0.775), (0.14, 0.09, 0.025), "metal_dark", 0.3, bevel=0.006)
box("POCKET_SD_screen", (4.25, 4.55, 0.789), (0.1, 0.06, 0.002), "screen", group="dynamic", collide=False)

# ==================================================================
#  UV1 (лайтмапа) и запекание
# ==================================================================
def lightmap_uv(objs):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.data.uv_layers.new(name="Lightmap")
        o.data.uv_layers.active = o.data.uv_layers["Lightmap"]
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.0, area_weight=0.0, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(rotate=True, margin=0.004)
    bpy.ops.object.mode_set(mode="OBJECT")


def denoise(px):
    """Шумоподавление без OIDN: два прохода билатерального фильтра 5×5.
    Вес соседа — по расстоянию и по разнице яркости, так что тени и
    границы островов UV не размываются, а «зерно» от малого числа
    сэмплов уходит. Пустые тексели (вне островов) не участвуют."""
    import numpy as np
    out = px.copy()
    mask = (px.max(-1) > 1e-6).astype(np.float32)
    # «светлячки»: тексель ярче удвоенной медианы соседей приглушается до неё
    lum0 = out @ np.array([0.3, 0.59, 0.11], np.float32)
    nb = np.stack([np.roll(np.roll(lum0, dy, 0), dx, 1) for dy in (-1, 0, 1) for dx in (-1, 0, 1) if dy or dx])
    med = np.median(nb, axis=0)
    lim = med * 2.0 + 0.02
    k = np.where(lum0 > lim, lim / np.maximum(lum0, 1e-6), 1.0)
    out = out * k[..., None]
    for sigma_s, k in ((1.2, 2), (2.0, 2)):
        lum = out @ np.array([0.3, 0.59, 0.11], np.float32)
        acc = np.zeros_like(out)
        wsum = np.zeros(lum.shape, np.float32)
        for dy in range(-k, k + 1):
            for dx in range(-k, k + 1):
                sh = np.roll(np.roll(out, dy, 0), dx, 1)
                sl = np.roll(np.roll(lum, dy, 0), dx, 1)
                sm_ = np.roll(np.roll(mask, dy, 0), dx, 1)
                sr = 0.18 * lum + 0.01
                w = np.exp(-(dx * dx + dy * dy) / (2 * sigma_s ** 2)) * np.exp(-((sl - lum) ** 2) / (2 * sr ** 2)) * sm_
                acc += sh * w[..., None]
                wsum += w
        out = np.where(wsum[..., None] > 1e-6, acc / np.maximum(wsum, 1e-6)[..., None], out)
    return out


def bake(objs, name, res, samples):
    img = bpy.data.images.new(f"LM_{name}", res, res, float_buffer=True)
    for o in objs:
        for m in o.data.materials:
            nt = m.node_tree
            n = nt.nodes.get("LM_TARGET") or nt.nodes.new("ShaderNodeTexImage")
            n.name = "LM_TARGET"
            n.image = img
            uvn = nt.nodes.get("LM_UV") or nt.nodes.new("ShaderNodeUVMap")
            uvn.name = "LM_UV"; uvn.uv_map = "Lightmap"
            nt.links.new(uvn.outputs[0], n.inputs[0])
            nt.nodes.active = n
    # печём склеенную копию: одна синхронизация сцены и один проход Cycles
    # вместо 255 (по объекту на проход) — в разы быстрее
    bpy.ops.object.select_all(action="DESELECT")
    dups = []
    for o in objs:
        d = o.copy()
        d.data = o.data.copy()
        scene.collection.objects.link(d)
        # Cycles печёт в АКТИВНУЮ UV-развёртку — это должна быть Lightmap
        d.data.uv_layers.active = d.data.uv_layers["Lightmap"]
        dups.append(d)
        o.hide_render = True
    for d in dups:
        d.select_set(True)
    bpy.context.view_layer.objects.active = dups[0]
    bpy.ops.object.join()
    baked = bpy.context.view_layer.objects.active
    baked.hide_render = False
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = False
    # для рассеянного света хватает трёх отскоков; глянец и каустику не считаем
    scene.cycles.max_bounces = 4
    scene.cycles.diffuse_bounces = 3
    scene.cycles.glossy_bounces = 0
    scene.cycles.transmission_bounces = 0
    scene.cycles.transparent_max_bounces = 2
    scene.cycles.caustics_reflective = False
    scene.cycles.caustics_refractive = False
    scene.cycles.sample_clamp_indirect = 4.0
    scene.cycles.sample_clamp_direct = 12.0
    scene.render.bake.margin = 8
    scene.render.bake.use_pass_direct = True
    scene.render.bake.use_pass_indirect = True
    scene.render.bake.use_pass_color = False
    print(f"[bake] {name}: {len(objs)} объектов, {res}², {samples} сэмплов", flush=True)
    bpy.ops.object.bake(type="DIFFUSE", pass_filter={"DIRECT", "INDIRECT"}, margin=8, use_clear=True)
    bpy.data.objects.remove(baked, do_unlink=True)
    for o in objs:
        o.hide_render = False
    import numpy as np
    px = np.empty(res * res * 4, np.float32)
    img.pixels.foreach_get(px)
    px = px.reshape(res, res, 4)[..., :3].astype(np.float32)
    sm = denoise(px)
    # кодирование: L/4 в гамме 2.2 — диапазон 0..4 в 8 битах
    enc = np.clip(sm / 4.0, 0, 1) ** (1 / 2.2)
    out = bpy.data.images.new(f"LMOUT_{name}", res, res, alpha=False)
    rgba = np.concatenate([enc, np.ones((res, res, 1), np.float32)], -1)
    out.pixels.foreach_set(rgba.ravel())
    out.filepath_raw = os.path.join(OUT_LM, f"{name}.png")
    out.file_format = "PNG"
    out.save()
    print(f"[bake] {name} сохранён, среднее {float(sm.mean()):.3f}", flush=True)


def light(name, kind, pos, color, energy, size=0.1, rot=None, spot=None):
    ld = bpy.data.lights.new(name, kind)
    ld.color = color
    ld.energy = energy
    if kind in ("POINT", "SPOT"):
        ld.shadow_soft_size = size
    if kind == "AREA":
        ld.size = size
    if spot:
        ld.spot_size = spot
        ld.spot_blend = 0.6
    o = bpy.data.objects.new(name, ld)
    o.location = pos
    if rot:
        o.rotation_euler = rot
    coll("bake_lights").objects.link(o)
    return o


interior = list(coll("interior").objects)
exterior = list(coll("exterior").objects)
lightmap_uv(interior)
lightmap_uv(exterior)

# мир: грозовое утро
world = bpy.data.worlds.new("storm")
world.use_nodes = True
bg = world.node_tree.nodes["Background"]
bg.inputs["Color"].default_value = (0.32, 0.38, 0.48, 1)
bg.inputs["Strength"].default_value = 0.65
scene.world = world

# свет для запекания (в Ваттах Cycles)
light("bk_desk", "SPOT", (4.55, 4.7, 1.12), (1.0, 0.72, 0.45), 35, size=0.05, rot=(0, 0, 0), spot=math.radians(110))
light("bk_desk_fill", "POINT", (4.55, 4.7, 1.2), (1.0, 0.72, 0.45), 8, size=0.05)
light("bk_kitchen", "AREA", (7.65, 2.95, 1.48), (1.0, 0.78, 0.55), 18, size=0.5, rot=(math.pi, 0, 0))
light("bk_hall", "POINT", (6.5, 1.0, 2.6), (1.0, 0.68, 0.4), 25, size=0.05)
light("bk_stair", "POINT", (9.3, 1.0, 2.6), (1.0, 0.5, 0.25), 18, size=0.05)
# дневной свет в окна (порталы): холодный, мягкий
# отнесены от окна и увеличены, чтобы подоконник не выгорал
light("bk_win_room", "AREA", (2.5, 6.3, 1.7), (0.62, 0.72, 0.9), 50, size=3.0, rot=(math.radians(-90), 0, 0))
light("bk_win_kit", "AREA", (6.55, 6.3, 1.7), (0.62, 0.72, 0.9), 22, size=1.6, rot=(math.radians(-90), 0, 0))
# пасмурное утро: мягкая холодная подсветка комнаты (отражённый от неба свет)
light("bk_room_fill", "AREA", (2.5, 2.8, 2.7), (0.55, 0.62, 0.78), 14, size=3.5, rot=(0, 0, 0))
for i, x in enumerate(LAMP_X):
    light(f"bk_street_{i}", "POINT", (x, LAMP_Y, Z0 + 4.7), (1.0, 0.55, 0.25), 400, size=0.15)

# стекло и динамика не участвуют в запекании
for o in list(coll("glass").objects) + list(coll("dynamic").objects):
    o.hide_render = True

if BAKE:
    bake(interior, "interior", LM_RES, SAMPLES)
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.25
    bake(exterior, "exterior", LM_RES // 2, max(16, SAMPLES * 3 // 4))
    world.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.65

# ==================================================================
#  Экспорт
# ==================================================================
def export(objs, path):
    bpy.ops.object.select_all(action="DESELECT")
    for o in objs:
        o.hide_render = False
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True,
                              export_materials="EXPORT", export_tangents=True, export_yup=True,
                              export_extras=True, export_image_format="NONE")
    print("[export]", path, len(objs))


export(interior, os.path.join(OUT_MODELS, "interior.glb"))
export(exterior, os.path.join(OUT_MODELS, "exterior.glb"))
export(list(coll("glass").objects), os.path.join(OUT_MODELS, "glass.glb"))
export(list(coll("dynamic").objects), os.path.join(OUT_MODELS, "props.glb"))

with open(os.path.join(ASSETS, "scenes", "apartment_layout.json"), "w") as f:
    json.dump({"colliders": COLLIDERS, "markers": MARKERS}, f, ensure_ascii=False, indent=1)
print("[done] коллайдеров", len(COLLIDERS), "маркеров", len(MARKERS))

# панорама комнаты для отражений (env-map интерьера, как в Max Payne 2)
if BAKE or "--env" in argv:
    for o in list(coll("glass").objects):
        o.hide_render = True
    for o in list(coll("dynamic").objects):
        o.hide_render = False
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 24
    scene.cycles.use_denoising = False
    scene.render.resolution_x, scene.render.resolution_y = 512, 256
    scene.render.image_settings.file_format = "PNG"
    ed = bpy.data.cameras.new("envcam")
    ed.type = "PANO"
    ed.panorama_type = "EQUIRECTANGULAR"
    ec = bpy.data.objects.new("envcam", ed)
    scene.collection.objects.link(ec)
    ec.location = (2.5, 2.6, 1.3)
    ec.rotation_euler = (math.radians(90), 0, 0)   # центр панорамы — на окно (+Y)
    scene.camera = ec
    scene.cycles.samples = 96
    envpath = os.path.join(ASSETS, "textures", "env_interior.png")
    scene.render.filepath = envpath
    bpy.ops.render.render(write_still=True)
    import numpy as np
    ei = bpy.data.images.load(envpath)
    w, h = ei.size
    px = np.empty(w * h * 4, np.float32)
    ei.pixels.foreach_get(px)
    px = px.reshape(h, w, 4)
    lin = px[..., :3] ** 2.2
    den = denoise(lin) ** (1 / 2.2)
    px[..., :3] = np.clip(den, 0, 1)
    ei.pixels.foreach_set(px.ravel())
    ei.filepath_raw = envpath
    ei.file_format = "PNG"
    ei.save()
    print("[env] env_interior.png", flush=True)

if "--preview" in argv:
    for o in list(coll("glass").objects):
        o.hide_render = True
    for o in list(coll("dynamic").objects):
        o.hide_render = False
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = False
    scene.render.resolution_x, scene.render.resolution_y = 640, 360
    cam_d = bpy.data.cameras.new("cam"); cam_d.lens = 18
    cam = bpy.data.objects.new("cam", cam_d); scene.collection.objects.link(cam)
    scene.camera = cam
    views = {"wake": ((1.25, 2.4, 1.62), (2.5, 5.0, 1.4)),
             "desk": ((2.6, 2.6, 1.62), (4.3, 4.6, 0.9)),
             "hall": ((5.6, 1.0, 1.62), (8.0, 1.0, 1.1)),
             "street": ((2.5, 4.6, 1.62), (2.5, 14.0, -6.0)),
             "board": ((2.4, 3.0, 1.62), (2.4, 0.0, 1.5))}
    for k, (p, t) in views.items():
        cam.location = p
        d = Vector(t) - Vector(p)
        cam.rotation_euler = d.to_track_quat("-Z", "Y").to_euler()
        scene.render.filepath = f"/tmp/preview_{k}.png"
        bpy.ops.render.render(write_still=True)
        print("[preview]", k, flush=True)
