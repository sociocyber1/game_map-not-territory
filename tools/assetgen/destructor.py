"""Деструктор — прибор Мерсера (вид от первого лица).
blender -b -P destructor.py -- <assets_dir>
Ось прибора — Blender +Y (в игре -Z, «вперёд»), начало координат — у рукояти.
"""
import bpy, bmesh, math, sys, os
from mathutils import Vector, Matrix

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
ASSETS = os.path.abspath(argv[0] if argv else "assets")
bpy.ops.wm.read_factory_settings(use_empty=True)
scene = bpy.context.scene

MATS = {}
def mat(name, color, rough=0.5, metal=0.0, emit=None):
    if name in MATS:
        return MATS[name]
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    b = m.node_tree.nodes["Principled BSDF"]
    b.inputs["Base Color"].default_value = (*color, 1)
    b.inputs["Roughness"].default_value = rough
    b.inputs["Metallic"].default_value = metal
    if emit:
        b.inputs["Emission Color"].default_value = (*emit, 1)
        b.inputs["Emission Strength"].default_value = 2.0
    MATS[name] = m
    return m

def obj(name, bm, material, bevel=0.0, segs=2):
    me = bpy.data.meshes.new(name)
    bm.to_mesh(me)
    bm.free()
    o = bpy.data.objects.new(name, me)
    scene.collection.objects.link(o)
    me.materials.append(material)
    if bevel > 0:
        mod = o.modifiers.new("bevel", "BEVEL")
        mod.width = bevel
        mod.segments = segs
        mod.limit_method = "ANGLE"
    for p in me.polygons:
        p.use_smooth = True
    me.use_auto_smooth = True
    me.auto_smooth_angle = math.radians(40)
    wn = o.modifiers.new("wn", "WEIGHTED_NORMAL")
    wn.keep_sharp = True
    tri = o.modifiers.new("tri", "TRIANGULATE")
    return o

def box(name, center, size, material, bevel=0.004, rot=None):
    bm = bmesh.new()
    bmesh.ops.create_cube(bm, size=1.0)
    bmesh.ops.scale(bm, vec=Vector(size), verts=bm.verts)
    if rot:
        bmesh.ops.rotate(bm, cent=Vector((0, 0, 0)), matrix=Matrix.Rotation(rot[0], 3, rot[1]), verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    return obj(name, bm, material, bevel)

def cyl(name, center, r, depth, material, axis="Y", segs=24, bevel=0.0015, r2=None):
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=segs, radius1=r, radius2=r2 if r2 is not None else r, depth=depth)
    if axis == "Y":
        bmesh.ops.rotate(bm, cent=Vector((0, 0, 0)), matrix=Matrix.Rotation(math.radians(90), 3, "X"), verts=bm.verts)
    elif axis == "X":
        bmesh.ops.rotate(bm, cent=Vector((0, 0, 0)), matrix=Matrix.Rotation(math.radians(90), 3, "Y"), verts=bm.verts)
    bmesh.ops.translate(bm, vec=Vector(center), verts=bm.verts)
    return obj(name, bm, material, bevel, 1)

dark = mat("metal_dark", (0.06, 0.065, 0.07), 0.35, 0.8)
chrome = mat("chrome", (0.8, 0.8, 0.82), 0.15, 1.0)
rubber = mat("black", (0.02, 0.02, 0.02), 0.8)
screen = mat("screen", (0.0, 0.2, 0.25), 0.2, emit=(0.0, 0.8, 1.0))
lens = mat("lens", (0.0, 0.3, 0.4), 0.05, emit=(0.0, 0.9, 1.0))
accent = mat("accent", (0.85, 0.45, 0.08), 0.5)

# корпус: сужается к излучателю
box("body", (0, 0.06, 0.0), (0.052, 0.2, 0.05), dark, 0.008)
box("body_top", (0, 0.03, 0.03), (0.04, 0.12, 0.014), dark, 0.005)
box("rail_l", (-0.029, 0.07, 0.006), (0.006, 0.16, 0.012), chrome, 0.002)
box("rail_r", (0.029, 0.07, 0.006), (0.006, 0.16, 0.012), chrome, 0.002)
box("stripe", (0, 0.135, 0.0255), (0.053, 0.012, 0.002), accent, 0.0008)
# рукоять с наклоном
box("grip", (0, -0.01, -0.06), (0.034, 0.042, 0.1), rubber, 0.008, rot=(math.radians(-14), "X"))
box("trigger_guard", (0, 0.035, -0.035), (0.012, 0.04, 0.006), dark, 0.002)
box("trigger", (0, 0.03, -0.03), (0.008, 0.008, 0.02), chrome, 0.002, rot=(math.radians(20), "X"))
# излучатель
cyl("emitter", (0, 0.18, 0.0), 0.021, 0.05, chrome)
cyl("emitter_ring", (0, 0.2, 0.0), 0.026, 0.012, dark)
cyl("emitter_ring2", (0, 0.165, 0.0), 0.025, 0.008, dark)
cyl("lens", (0, 0.207, 0.0), 0.017, 0.004, lens, bevel=0.0)
# конденсатор сверху
cyl("capacitor", (0, 0.1, 0.035), 0.009, 0.07, chrome, segs=16)
cyl("cap_end", (0, 0.137, 0.035), 0.01, 0.006, accent, segs=16)
# экран на тыльной стороне
box("screen_frame", (0, -0.025, 0.031), (0.044, 0.05, 0.006), dark, 0.002, rot=(math.radians(18), "X"))
box("screen", (0, -0.025, 0.0345), (0.036, 0.04, 0.002), screen, 0.0, rot=(math.radians(18), "X"))

objs = [o for o in scene.objects if o.type == "MESH"]
bpy.ops.object.select_all(action="DESELECT")
for o in objs:
    o.select_set(True)
bpy.context.view_layer.objects.active = objs[0]
path = os.path.join(ASSETS, "models", "destructor.glb")
bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True, export_apply=True,
                          export_materials="EXPORT", export_yup=True, export_image_format="NONE", export_tangents=False)
print("[destructor]", path, sum(len(o.data.polygons) for o in objs))

if "--preview" in argv:
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 16
    scene.cycles.use_denoising = False
    scene.render.resolution_x, scene.render.resolution_y = 480, 320
    w = bpy.data.worlds.new("w"); scene.world = w; w.use_nodes = True
    w.node_tree.nodes["Background"].inputs["Strength"].default_value = 0.6
    ld = bpy.data.lights.new("k", "AREA"); ld.energy = 20; ld.size = 0.3
    lo = bpy.data.objects.new("k", ld); lo.location = (0.3, -0.2, 0.4); scene.collection.objects.link(lo)
    lo.rotation_euler = (Vector((0, 0.06, 0)) - lo.location).to_track_quat("-Z", "Y").to_euler()
    cd = bpy.data.cameras.new("c"); cd.lens = 50
    c = bpy.data.objects.new("c", cd); scene.collection.objects.link(c); scene.camera = c
    c.location = (0.35, -0.25, 0.2)
    c.rotation_euler = (Vector((0, 0.07, -0.01)) - c.location).to_track_quat("-Z", "Y").to_euler()
    scene.render.filepath = "/tmp/destructor.png"
    bpy.ops.render.render(write_still=True)
