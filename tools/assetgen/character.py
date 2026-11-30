"""Горожанин: плащ, шляпа, зонт (или без). Скелет, веса, анимации.

blender -b -P character.py -- <assets_dir>
Экспорт: models/citizen_umbrella.glb, models/citizen_coat.glb
Анимации: walk (1 с), idle (2 с), stumble (1.1 с). Персонаж смотрит в -Y.
"""
import bpy, bmesh, math, sys, os
from mathutils import Vector, Matrix, Euler

argv = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
ASSETS = os.path.abspath(argv[0] if argv else "assets")
OUT = os.path.join(ASSETS, "models")
os.makedirs(OUT, exist_ok=True)
FPS = 30

# точки скелета (метры), персонаж смотрит в -Y
J = {
    "pelvis": (0, 0, 0.98), "spine": (0, 0.0, 1.16), "chest": (0, 0.01, 1.36), "neck": (0, 0.0, 1.53),
    "head": (0, -0.01, 1.62), "head_top": (0, -0.01, 1.86),
    "shoulder.L": (0.19, 0.0, 1.46), "elbow.L": (0.25, 0.02, 1.18), "wrist.L": (0.27, 0.0, 0.93), "hand.L": (0.275, -0.01, 0.84),
    "hip.L": (0.1, 0.0, 0.95), "knee.L": (0.11, -0.02, 0.52), "ankle.L": (0.11, 0.02, 0.09), "toe.L": (0.11, -0.13, 0.03),
}
for k in list(J):
    if k.endswith(".L"):
        x, y, z = J[k]
        J[k[:-2] + ".R"] = (-x, y, z)

R = {"pelvis": 0.16, "spine": 0.14, "chest": 0.17, "neck": 0.055, "head": 0.06, "head_top": 0.04,
     "shoulder": 0.065, "elbow": 0.05, "wrist": 0.038, "hand": 0.042,
     "hip": 0.095, "knee": 0.062, "ankle": 0.048, "toe": 0.04}

EDGES = [("pelvis", "spine"), ("spine", "chest"), ("chest", "neck"), ("neck", "head"),
         ("chest", "shoulder.L"), ("shoulder.L", "elbow.L"), ("elbow.L", "wrist.L"), ("wrist.L", "hand.L"),
         ("chest", "shoulder.R"), ("shoulder.R", "elbow.R"), ("elbow.R", "wrist.R"), ("wrist.R", "hand.R"),
         ("pelvis", "hip.L"), ("hip.L", "knee.L"), ("knee.L", "ankle.L"), ("ankle.L", "toe.L"),
         ("pelvis", "hip.R"), ("hip.R", "knee.R"), ("knee.R", "ankle.R"), ("ankle.R", "toe.R")]

BONES = [  # имя, голова, хвост, родитель
    ("hips", "pelvis", "spine", None), ("spine", "spine", "chest", "hips"), ("chest", "chest", "neck", "spine"),
    ("neck", "neck", "head", "chest"), ("head", "head", "head_top", "neck"),
]
for s in ("L", "R"):
    BONES += [(f"upper_arm.{s}", f"shoulder.{s}", f"elbow.{s}", "chest"), (f"forearm.{s}", f"elbow.{s}", f"wrist.{s}", f"upper_arm.{s}"),
              (f"hand.{s}", f"wrist.{s}", f"hand.{s}", f"forearm.{s}"),
              (f"thigh.{s}", f"hip.{s}", f"knee.{s}", "hips"), (f"shin.{s}", f"knee.{s}", f"ankle.{s}", f"thigh.{s}"),
              (f"foot.{s}", f"ankle.{s}", f"toe.{s}", f"shin.{s}")]


def new_mat(name, color):
    m = bpy.data.materials.get(name) or bpy.data.materials.new(name)
    m.use_nodes = True
    m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (*color, 1)
    return m


def hold_pose(pb):
    # плечо чуть вперёд, локоть согнут ~90°: кисть перед грудью
    pb["upper_arm.R"].rotation_euler = (math.radians(20), 0, math.radians(-10))
    pb["forearm.R"].rotation_euler = (math.radians(-90), 0, 0)
    pb["hand.R"].rotation_euler = (math.radians(10), 0, 0)


def rig_pose_hold(rig):
    for pb in rig.pose.bones:
        pb.rotation_mode = "XYZ"
        pb.rotation_euler = (0, 0, 0)
    hold_pose(rig.pose.bones)


def build(variant):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    sc = bpy.context.scene
    sc.render.fps = FPS
    mats = {"coat": new_mat("coat", (0.08, 0.07, 0.05)), "skin": new_mat("skin", (0.6, 0.45, 0.36)),
            "black": new_mat("black", (0.01, 0.01, 0.01)), "trousers": new_mat("trousers", (0.03, 0.03, 0.035))}

    # ---------- тело: Skin-модификатор по точкам скелета ----------
    names = list(J.keys())
    me = bpy.data.meshes.new("body")
    me.from_pydata([J[n] for n in names], [(names.index(a), names.index(b)) for a, b in EDGES], [])
    body = bpy.data.objects.new("body", me)
    sc.collection.objects.link(body)
    skin = body.modifiers.new("skin", "SKIN")
    for i, n in enumerate(names):
        key = n.split(".")[0]
        r = R[key]
        body.data.skin_vertices[0].data[i].radius = (r, r * 0.85)
    body.data.skin_vertices[0].data[names.index("pelvis")].use_root = True
    sub = body.modifiers.new("sub", "SUBSURF"); sub.levels = 1; sub.render_levels = 1
    bpy.context.view_layer.objects.active = body
    body.select_set(True)
    bpy.ops.object.modifier_apply(modifier="skin")
    bpy.ops.object.modifier_apply(modifier="sub")

    # голова — отдельная сфера, лицо чуть вперёд
    bm = bmesh.new()
    bmesh.ops.create_uvsphere(bm, u_segments=14, v_segments=10, radius=1.0)
    bmesh.ops.scale(bm, vec=(0.095, 0.11, 0.12), verts=bm.verts)
    bmesh.ops.translate(bm, vec=(0, -0.015, 1.72), verts=bm.verts)
    # нос
    nose = [v for v in bm.verts if v.co.y < -0.11 and abs(v.co.x) < 0.03 and 1.69 < v.co.z < 1.74]
    for v in nose:
        v.co.y -= 0.02
    hm = bpy.data.meshes.new("head"); bm.to_mesh(hm); bm.free()
    head = bpy.data.objects.new("head", hm); sc.collection.objects.link(head)

    # полы плаща: конус от талии до колен поверх ног
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=False, segments=16, radius1=0.215, radius2=0.175, depth=0.5)
    bmesh.ops.translate(bm, vec=(0, 0.01, 0.78), verts=bm.verts)
    bmesh.ops.subdivide_edges(bm, edges=[e for e in bm.edges if abs(e.verts[0].co.z - e.verts[1].co.z) > 0.1], cuts=3)
    km = bpy.data.meshes.new("skirt"); bm.to_mesh(km); bm.free()
    skirt = bpy.data.objects.new("skirt", km); sc.collection.objects.link(skirt)
    sol = skirt.modifiers.new("sol", "SOLIDIFY"); sol.thickness = 0.015
    bpy.context.view_layer.objects.active = skirt
    bpy.ops.object.modifier_apply(modifier="sol")

    # воротник
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=False, segments=14, radius1=0.13, radius2=0.09, depth=0.1)
    bmesh.ops.translate(bm, vec=(0, 0.005, 1.55), verts=bm.verts)
    cm = bpy.data.meshes.new("collar"); bm.to_mesh(cm); bm.free()
    collar = bpy.data.objects.new("collar", cm); sc.collection.objects.link(collar)

    for o in (body, head, skirt, collar):
        o.data.materials.append(mats["coat"]); o.data.materials.append(mats["skin"])
        o.data.materials.append(mats["trousers"]); o.data.materials.append(mats["black"])
    # раскраска тела по высоте: ботинки, брюки, плащ, кисти
    for p in body.data.polygons:
        c = p.center
        if c.z < 0.12:
            p.material_index = 3
        elif c.z < 0.5:
            p.material_index = 2
        elif abs(c.x) > 0.22 and c.z < 0.95:
            p.material_index = 1
        else:
            p.material_index = 0
    for p in head.data.polygons:
        p.material_index = 1

    # ---------- скелет ----------
    arm_d = bpy.data.armatures.new("rig")
    rig = bpy.data.objects.new("rig", arm_d); sc.collection.objects.link(rig)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.mode_set(mode="EDIT")
    for name, h, t, parent in BONES:
        b = arm_d.edit_bones.new(name)
        b.head = J[h]; b.tail = J[t]
        if name.startswith("foot"):
            b.roll = 0
        if parent:
            b.parent = arm_d.edit_bones[parent]
            b.use_connect = False
    bpy.ops.object.mode_set(mode="OBJECT")

    # автоматические веса для тела; голова/воротник/плащ — вручную
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True); rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")

    def rigid(obj, bone):
        vg = obj.vertex_groups.new(name=bone)
        vg.add([v.index for v in obj.data.vertices], 1.0, "REPLACE")

    rigid(head, "head")
    rigid(collar, "neck")
    # полы плаща: вес по высоте между бёдрами и тазом (левая/правая половина)
    for s in ("L", "R"):
        skirt.vertex_groups.new(name=f"thigh.{s}")
    skirt.vertex_groups.new(name="hips")
    for v in skirt.data.vertices:
        t = max(0.0, min(1.0, (1.0 - v.co.z) / 0.55))  # 0 у талии .. 1 у подола
        side = "L" if v.co.x >= 0 else "R"
        w_side = min(1.0, abs(v.co.x) / 0.12)
        skirt.vertex_groups[f"thigh.{side}"].add([v.index], t * w_side * 0.8, "REPLACE")
        skirt.vertex_groups["hips"].add([v.index], 1.0 - t * w_side * 0.8, "REPLACE")

    extras = [head, collar, skirt]

    # шляпа-федора
    bm = bmesh.new()
    bmesh.ops.create_cone(bm, cap_ends=True, segments=20, radius1=0.17, radius2=0.17, depth=0.012)
    bmesh.ops.translate(bm, vec=(0, -0.015, 1.80), verts=bm.verts)
    crown = bmesh.ops.create_cone(bm, cap_ends=True, segments=16, radius1=0.1, radius2=0.085, depth=0.11)
    bmesh.ops.translate(bm, vec=(0, -0.015, 1.86), verts=crown["verts"])
    hatm = bpy.data.meshes.new("hat"); bm.to_mesh(hatm); bm.free()
    hat = bpy.data.objects.new("hat", hatm); sc.collection.objects.link(hat)
    hat.data.materials.append(mats["coat"]); hat.data.materials.append(mats["skin"])
    hat.data.materials.append(mats["trousers"]); hat.data.materials.append(mats["black"])
    for p in hat.data.polygons:
        p.material_index = 2
    rigid(hat, "head")
    extras.append(hat)

    if variant == "umbrella":
        # Зонт держится вертикально перед правым плечом. Рука в позе «держит»
        # приходит к трости; сам зонт привязан к груди, поэтому не болтается.
        rig_pose_hold(rig)
        bpy.context.view_layer.update()
        hand = rig.matrix_world @ rig.pose.bones["hand.R"].tail
        for pb in rig.pose.bones:
            pb.rotation_euler = (0, 0, 0)
        bpy.context.view_layer.update()
        bm = bmesh.new()
        bmesh.ops.create_cone(bm, cap_ends=True, segments=6, radius1=0.009, radius2=0.009, depth=1.0)
        bmesh.ops.translate(bm, vec=(hand.x, hand.y, hand.z + 0.45), verts=bm.verts)
        can = bmesh.ops.create_cone(bm, cap_ends=False, segments=8, radius1=0.56, radius2=0.02, depth=0.26)
        bmesh.ops.translate(bm, vec=(hand.x, hand.y, hand.z + 0.9), verts=can["verts"])
        um = bpy.data.meshes.new("umbrella"); bm.to_mesh(um); bm.free()
        umb = bpy.data.objects.new("umbrella", um); sc.collection.objects.link(umb)
        sol = umb.modifiers.new("sol", "SOLIDIFY"); sol.thickness = 0.01
        bpy.context.view_layer.objects.active = umb
        bpy.ops.object.modifier_apply(modifier="sol")
        umb.data.materials.append(mats["coat"]); umb.data.materials.append(mats["skin"])
        umb.data.materials.append(mats["trousers"]); umb.data.materials.append(mats["black"])
        for p in umb.data.polygons:
            p.material_index = 3
        rigid(umb, "chest")
        extras.append(umb)

    # слить всё в одно тело
    bpy.ops.object.select_all(action="DESELECT")
    for o in extras:
        o.select_set(True)
    body.select_set(True)
    bpy.context.view_layer.objects.active = body
    bpy.ops.object.join()
    for p in body.data.polygons:
        p.use_smooth = True
    # UV
    body.data.uv_layers.new(name="UVMap")
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(66), island_margin=0.01)
    bpy.ops.object.mode_set(mode="OBJECT")
    body.name = f"citizen_{variant}"

    # ---------- анимации ----------
    def pose_key(action_name, frames, fn):
        act = bpy.data.actions.new(action_name)
        rig.animation_data_create()
        rig.animation_data.action = act
        for pb in rig.pose.bones:
            pb.rotation_mode = "XYZ"
        for f in range(frames + 1):
            t = f / frames
            for pb in rig.pose.bones:
                pb.rotation_euler = (0, 0, 0)
                pb.location = (0, 0, 0)
            fn(t, rig.pose.bones)
            for pb in rig.pose.bones:
                pb.keyframe_insert("rotation_euler", frame=f + 1)
                if pb.name == "hips":
                    pb.keyframe_insert("location", frame=f + 1)
        track = rig.animation_data.nla_tracks.new()
        track.name = action_name
        track.strips.new(action_name, 1, act)
        rig.animation_data.action = None

    hold = variant == "umbrella"

    def umbrella_arm(pb):
        hold_pose(pb)

    def walk(t, pb):
        ph = t * 2 * math.pi
        s = math.sin(ph)
        pb["hips"].location = (0, abs(math.cos(ph)) * 0.025, 0)   # подпрыгивание (ось Y кости = вверх)
        pb["hips"].rotation_euler = (0, math.radians(4) * s, 0)
        pb["spine"].rotation_euler = (math.radians(4), math.radians(-3) * s, 0)
        pb["chest"].rotation_euler = (0, math.radians(-4) * s, 0)
        pb["thigh.L"].rotation_euler = (math.radians(26) * s, 0, 0)
        pb["thigh.R"].rotation_euler = (math.radians(-26) * s, 0, 0)
        pb["shin.L"].rotation_euler = (math.radians(-max(0, -math.sin(ph + 0.9)) * 45 - 5), 0, 0)
        pb["shin.R"].rotation_euler = (math.radians(-max(0, math.sin(ph + 0.9)) * 45 - 5), 0, 0)
        pb["foot.L"].rotation_euler = (math.radians(10 * math.cos(ph)), 0, 0)
        pb["foot.R"].rotation_euler = (math.radians(-10 * math.cos(ph)), 0, 0)
        pb["upper_arm.L"].rotation_euler = (math.radians(-18) * s, 0, math.radians(6))
        pb["forearm.L"].rotation_euler = (math.radians(-15 - 10 * max(0, -s)), 0, 0)
        if hold:
            umbrella_arm(pb)
        else:
            pb["upper_arm.R"].rotation_euler = (math.radians(18) * s, 0, math.radians(-6))
            pb["forearm.R"].rotation_euler = (math.radians(-15 - 10 * max(0, s)), 0, 0)
        pb["head"].rotation_euler = (math.radians(-6), 0, 0)

    def idle(t, pb):
        ph = t * 2 * math.pi
        pb["spine"].rotation_euler = (math.radians(1.5 * math.sin(ph)), 0, 0)
        pb["chest"].rotation_euler = (math.radians(1.2 * math.sin(ph + 0.5)), 0, 0)
        pb["head"].rotation_euler = (math.radians(-4 + 2 * math.sin(ph * 0.5)), math.radians(6 * math.sin(ph * 0.5)), 0)
        pb["upper_arm.L"].rotation_euler = (0, 0, math.radians(5))
        pb["forearm.L"].rotation_euler = (math.radians(-10), 0, 0)
        if hold:
            umbrella_arm(pb)
        else:
            pb["upper_arm.R"].rotation_euler = (0, 0, math.radians(-5))
            pb["forearm.R"].rotation_euler = (math.radians(-10), 0, 0)
        pb["thigh.L"].rotation_euler = (0, 0, math.radians(2))
        pb["thigh.R"].rotation_euler = (0, 0, math.radians(-2))

    def stumble(t, pb):
        # удар о «несуществующую» тумбу: корпус вперёд, шаг назад, восстановление
        k = math.sin(min(1.0, t * 1.6) * math.pi)
        pb["spine"].rotation_euler = (math.radians(22 * k), 0, 0)
        pb["chest"].rotation_euler = (math.radians(12 * k), 0, 0)
        pb["head"].rotation_euler = (math.radians(-18 * k), 0, 0)
        pb["thigh.L"].rotation_euler = (math.radians(-20 * k), 0, 0)
        pb["shin.L"].rotation_euler = (math.radians(-25 * k), 0, 0)
        pb["upper_arm.L"].rotation_euler = (math.radians(-50 * k), 0, math.radians(20 * k))
        pb["forearm.L"].rotation_euler = (math.radians(-40 * k), 0, 0)
        if hold:
            umbrella_arm(pb)
        else:
            pb["upper_arm.R"].rotation_euler = (math.radians(-50 * k), 0, math.radians(-20 * k))

    pose_key("walk", 30, walk)
    pose_key("idle", 60, idle)
    pose_key("stumble", 33, stumble)

    path = os.path.join(OUT, f"citizen_{variant}.glb")
    bpy.ops.object.select_all(action="SELECT")
    bpy.ops.export_scene.gltf(filepath=path, export_format="GLB", use_selection=True,
                              export_materials="EXPORT", export_image_format="NONE", export_yup=True,
                              export_skins=True, export_animations=True, export_animation_mode="NLA_TRACKS",
                              export_force_sampling=True, export_def_bones=False, export_tangents=False)
    print("[character]", path, len(body.data.polygons), "граней", flush=True)


build("umbrella")
build("coat")
