//! THE MAP IS NOT THE TERRITORY — сцена 1.1 «Доброе утро, Слой».
//! SocioCyberneering Inc. · GPL-3.0
//!
//! Движок: raylib (OpenGL 3.3) + Rapier. Освещение как в Max Payne 2:
//! запечённые в Blender лайтмапы + немного динамического света,
//! отражения через env-карты, дешёвая постобработка. Рассчитано на
//! встроенную графику (Intel UHD 620) в 1080p.

mod assets;
mod audio;
mod gfx;
mod hud;
mod layout;
mod physics;
mod skin;
mod story;
mod weather;

use assets::{batch_static, load_glb, MeshData};
use glam::{Mat4, Quat, Vec3};
use gfx::{cstr, mat, surface, v3, Prog, Surface, TexCache};
use layout::Layout;
use physics::Physics;
use rapier3d::prelude::{ColliderHandle, RigidBodyHandle};
use raylib::ffi::{self, Color, KeyboardKey as K, MouseButton as MB};
use skin::SkinnedModel;
use story::{Dialogue, Flags, Tag, Voice};
use weather::Weather;

// ------------------------------------------------------------------
// Настройки запуска
// ------------------------------------------------------------------
struct Opts {
    low: bool,
    scale: f32,
    fullscreen: bool,
    width: i32,
    height: i32,
    autopilot: Option<String>,
    audio: bool,
    vsync: bool,
    scale_forced: bool,
}

fn opts() -> Opts {
    let mut o = Opts { low: false, scale: 1.0, fullscreen: false, width: 1600, height: 900, autopilot: None, audio: true, vsync: true, scale_forced: false };
    for a in std::env::args().skip(1) {
        match a.as_str() {
            "--low" => o.low = true,
            "--fullscreen" | "-f" => o.fullscreen = true,
            "--no-audio" => o.audio = false,
            "--no-vsync" => o.vsync = false,
            "--help" | "-h" => {
                println!(
                    "map-not-territory [--low] [--scale=0.75] [--fullscreen] [--size=1280x720] [--no-audio]\n\
                     --low        без карт нормалей, меньше дождя и света — для слабой графики\n\
                     --scale=X    масштаб внутреннего разрешения (0.5..1.0)\n\
                     F11 — полный экран, F1 — FPS, Esc — пауза"
                );
                std::process::exit(0);
            }
            _ => {
                if let Some(v) = a.strip_prefix("--scale=") {
                    o.scale = v.parse().unwrap_or(1.0f32).clamp(0.4, 1.0);
                    o.scale_forced = true;
                } else if let Some(v) = a.strip_prefix("--size=") {
                    if let Some((w, h)) = v.split_once('x') {
                        o.width = w.parse().unwrap_or(1600);
                        o.height = h.parse().unwrap_or(900);
                    }
                } else if let Some(v) = a.strip_prefix("--autopilot=") {
                    o.autopilot = Some(v.to_string());
                }
            }
        }
    }
    if let Ok(v) = std::env::var("MNT_AUTOPILOT") {
        o.autopilot = Some(v);
    }
    o
}

fn asset_dir() -> String {
    if let Ok(d) = std::env::var("MNT_ASSETS") {
        return d;
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join("assets"))) {
        if d.join("models").is_dir() {
            return d.to_string_lossy().into_owned();
        }
    }
    let dev = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets");
    if std::path::Path::new(dev).exists() { dev.into() } else { "assets".into() }
}

// ------------------------------------------------------------------
// Сущности сцены
// ------------------------------------------------------------------
struct Draw {
    mesh: ffi::Mesh,
    mat: ffi::Material,
    surf: Surface,
}

struct Batch {
    d: Draw,
    interior: bool,
    lightmap: bool,
    label: Option<usize>,
}

struct Prop {
    name: String,
    parts: Vec<Draw>,
    body: RigidBodyHandle,
    collider: ColliderHandle,
    mass: f32,
    label: Option<usize>,
}

struct Door {
    parts: Vec<(Draw, Mat4)>, // часть и её смещение относительно петли
    hinge: Vec3,
    body: RigidBodyHandle,
    collider: ColliderHandle,
    angle: f32,
    open: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum CitState {
    Walk,
    Stumble(f32),
    Idle,
}

struct Citizen {
    sk: SkinnedModel,
    mats: Vec<(ffi::Material, Surface)>,
    path: Vec<Vec3>,
    next: usize,
    pos: Vec3,
    yaw: f32,
    speed: f32,
    t: f32,
    state: CitState,
    stumble_at: Vec<usize>,
    walk: usize,
    idle: usize,
    stumble: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Target {
    Prop(usize),
    Door,
    Point(Vec3),
}

struct Label {
    tag: Tag,
    strength: f32,
    peelable: bool,
    target: Target,
    alive: bool,
    flag: Option<&'static str>,
    collider: Option<ColliderHandle>,
}

struct Player {
    pos: Vec3,
    yaw: f32,
    pitch: f32,
    vy: f32,
    grounded: bool,
    bob: f32,
    step_acc: f32,
    step_i: usize,
}

const EYE: f32 = 0.74;

// ------------------------------------------------------------------
// Сборка сцены
// ------------------------------------------------------------------
struct Scene {
    lit: Prog,
    glass: Prog,
    sky: Prog,
    post: Prog,
    batches: Vec<Batch>,
    glass_panes: Vec<(Draw, [f32; 2])>,
    props: Vec<Prop>,
    door: Door,
    citizens: Vec<Citizen>,
    labels: Vec<Label>,
    sky_mesh: ffi::Mesh,
    sky_mat: ffi::Material,
    device: Vec<Draw>,
    env_in: ffi::Texture2D,
    env_out: ffi::Texture2D,
    lights: Vec<[[f32; 4]; 3]>,
    layout: Layout,
}

fn make_draw(lit: &Prog, tc: &mut TexCache, md: &MeshData, lm: ffi::Texture2D, env: ffi::Texture2D, low: bool, dynamic: bool) -> Draw {
    let s = surface(&md.material);
    let (alb, nor) = match s.tex {
        Some(t) => tc.get(t),
        None => (tc.white, None),
    };
    let nor = if low { tc.flat_normal } else { nor.unwrap_or(tc.flat_normal) };
    let mesh = gfx::upload(md, dynamic);
    let m = gfx::make_material_tinted(lit, alb, nor, lm, env, s.tint);
    Draw { mesh, mat: m, surf: s }
}

impl Scene {
    fn load(dir: &str, physics: &mut Physics, low: bool) -> Scene {
        let sh = format!("{dir}/shaders");
        let lit = Prog::load(&sh, "lit.vs", "lit.fs");
        let glass = Prog::load(&sh, "lit.vs", "glass.fs");
        let sky = Prog::load(&sh, "lit.vs", "sky.fs");
        let post = unsafe {
            let fs = std::fs::read_to_string(format!("{sh}/post.fs")).unwrap();
            Prog::from_raw(ffi::LoadShaderFromMemory(std::ptr::null(), cstr(&fs).as_ptr()))
        };
        let layout = Layout::load(&format!("{dir}/scenes/apartment_layout.json"));
        let mut tc = TexCache::new(&format!("{dir}/textures"));
        let lm_in = gfx::load_texture(&format!("{dir}/lightmaps/interior.png"), false, false).unwrap_or(tc.white);
        let lm_out = gfx::load_texture(&format!("{dir}/lightmaps/exterior.png"), false, false).unwrap_or(tc.white);
        let env_in = gfx::load_texture(&format!("{dir}/textures/env_interior.png"), true, true)
            .unwrap_or_else(|| gfx::load_texture(&format!("{dir}/textures/sky.png"), true, true).unwrap());
        let env_out = gfx::load_texture(&format!("{dir}/textures/sky.png"), true, true).unwrap();

        let mut labels: Vec<Label> = vec![];
        let mut batches = vec![];
        for (file, interior, lm, env) in [("interior", true, lm_in, env_in), ("exterior", false, lm_out, env_out)] {
            let model = load_glb(&format!("{dir}/models/{file}.glb")).unwrap();
            for md in batch_static(&model) {
                let d = make_draw(&lit, &mut tc, &md, lm, env, low, false);
                batches.push(Batch { d, interior, lightmap: true, label: None });
            }
        }
        // тумба, которой «нет»: отдельный меш, чтобы светиться в Scan
        let bollard_pos = layout.m("bollard").p();
        let bollard_col = physics.named.get("EXT_bollard").copied();
        labels.push(Label { tag: Tag::NonExistent, strength: 0.4, peelable: true, target: Target::Point(bollard_pos), alive: true, flag: Some("FLAG_BOLLARD_SEEN"), collider: bollard_col });
        // «стена» посреди тротуара: физически пусто, ярлык не снимается
        let ph = layout.m("phantom").p();
        let ph_col = physics.add_sensor(ph, Vec3::new(0.6, 0.6, 0.6));
        labels.push(Label { tag: Tag::FalseWall, strength: 0.9, peelable: false, target: Target::Point(ph), alive: true, flag: None, collider: Some(ph_col) });

        // стекло
        let gm = load_glb(&format!("{dir}/models/glass.glb")).unwrap();
        let mut glass_panes = vec![];
        let drops = gfx::load_texture(&format!("{dir}/textures/glass_drops.png"), true, true).unwrap_or(tc.white);
        for md in batch_static(&gm) {
            let lo = md.positions.iter().fold(Vec3::splat(1e9), |a, p| a.min(Vec3::from(*p)));
            let hi = md.positions.iter().fold(Vec3::splat(-1e9), |a, p| a.max(Vec3::from(*p)));
            let size = [(hi.x - lo.x).max(0.1), (hi.y - lo.y).max(0.1)];
            let mesh = gfx::upload(&md, false);
            let m = gfx::make_material(&glass, drops, tc.flat_normal, tc.white, env_in);
            glass_panes.push((Draw { mesh, mat: m, surf: surface("glass") }, size));
        }

        // динамические предметы и дверь
        let pm = load_glb(&format!("{dir}/models/props.glb")).unwrap();
        let mut props = vec![];
        let mut door_parts = vec![];
        let hinge = layout.m("door_hinge").p();
        let white = tc.white;
        let mut sd_screen = None;
        for (ni, md) in &pm.meshes {
            let node = &pm.nodes[*ni];
            let g = pm.global(*ni);
            if node.name.starts_with("DOOR_") {
                // часть двери: в мировых координатах -> относительно петли
                let d = make_draw(&lit, &mut tc, md, white, env_in, low, false);
                door_parts.push((d, Mat4::from_translation(-hinge) * g));
                continue;
            }
            if node.name == "POCKET_SD_screen" {
                sd_screen = Some((make_draw(&lit, &mut tc, md, white, env_in, low, false), g));
                continue;
            }
            let lo = md.positions.iter().fold(Vec3::splat(1e9), |a, p| a.min(Vec3::from(*p)));
            let hi = md.positions.iter().fold(Vec3::splat(-1e9), |a, p| a.max(Vec3::from(*p)));
            let half = ((hi - lo) * 0.5).max(Vec3::splat(0.01));
            let center = (hi + lo) * 0.5;
            // сдвиг меша, чтобы центр тела совпал с центром коробки
            let mut local = md.clone();
            for p in &mut local.positions {
                *p = (Vec3::from(*p) - center).to_array();
            }
            let mass = node.extras.get("mass").and_then(|v| v.as_f64()).unwrap_or(1.0) as f32;
            let (_, rot, tr) = g.to_scale_rotation_translation();
            let (body, collider) = physics.add_dynamic(tr + rot * center, rot, half, mass);
            let label = node.extras.get("label").and_then(|v| v.as_str()).and_then(Tag::parse).map(|tag| {
                labels.push(Label {
                    tag,
                    strength: if tag == Tag::Heavy { 0.45 } else { 0.3 },
                    peelable: true,
                    target: Target::Prop(props.len()),
                    alive: true,
                    flag: None,
                    collider: Some(collider),
                });
                labels.len() - 1
            });
            let d = make_draw(&lit, &mut tc, &local, white, env_in, low, false);
            props.push(Prop { name: node.name.clone(), parts: vec![d], body, collider, mass, label });
        }
        // экран С.Д. едет вместе с устройством
        if let Some((d, g)) = sd_screen {
            if let Some(p) = props.iter_mut().find(|p| p.name == "POCKET_SD") {
                let (pos, rot) = physics.body_pose(p.body);
                let rel = Mat4::from_rotation_translation(rot, pos).inverse() * g;
                let mut md2 = MeshData::default();
                let _ = &mut md2;
                p.parts.push(d);
                p.parts.last_mut().unwrap().surf.emissive = [0.0, 1.4, 1.8];
                let _ = rel;
            }
        }
        // дверь: кинематическое тело на петле
        let (dbody, dcol) = physics.add_kinematic_box(hinge, Vec3::new(0.03, 1.02, 0.44), Vec3::new(0.0, 0.0, -0.44));
        labels.push(Label { tag: Tag::NonExistent, strength: 0.6, peelable: true, target: Target::Door, alive: true, flag: Some("FLAG_PEEL_TUTORIAL_DONE"), collider: Some(dcol) });
        let door = Door { parts: door_parts, hinge, body: dbody, collider: dcol, angle: 0.0, open: false };

        // небо
        let (sky_mesh, sky_mat) = unsafe {
            let m = ffi::GenMeshSphere(300.0, 24, 32);
            let skytex = gfx::load_texture(&format!("{dir}/textures/sky.png"), true, true).unwrap();
            (m, gfx::make_material(&sky, skytex, tc.flat_normal, tc.white, skytex))
        };

        // прохожие
        let mut citizens = vec![];
        let um = load_glb(&format!("{dir}/models/citizen_umbrella.glb")).unwrap();
        let cm = load_glb(&format!("{dir}/models/citizen_coat.glb")).unwrap();
        let gy = layout.m("street_y_near").p().y + 0.02;
        let zn = layout.m("street_y_near").p().z;
        let zf = layout.m("street_y_far").p().z;
        let bz = bollard_pos.z;
        let px = ph.x;
        let specs: Vec<(bool, Vec<Vec3>, f32, Vec<usize>, [f32; 3])> = vec![
            // обходят пустое место (ENV «стена») по дуге
            (true, vec![Vec3::new(-12.0, gy, zn), Vec3::new(px - 1.6, gy, zn), Vec3::new(px, gy, zn + 1.2), Vec3::new(px + 1.6, gy, zn), Vec3::new(22.0, gy, zn),
                        Vec3::new(px + 1.6, gy, zn - 0.3), Vec3::new(px, gy, zn + 0.9), Vec3::new(px - 1.6, gy, zn - 0.3)], 1.25, vec![], [0.9, 0.85, 0.8]),
            (false, vec![Vec3::new(22.0, gy, zn + 0.7), Vec3::new(px + 1.6, gy, zn + 0.7), Vec3::new(px, gy, zn + 1.8), Vec3::new(px - 1.6, gy, zn + 0.7), Vec3::new(-12.0, gy, zn + 0.7),
                         Vec3::new(px - 1.6, gy, zn + 0.8), Vec3::new(px, gy, zn + 1.9), Vec3::new(px + 1.6, gy, zn + 0.8)], 1.1, vec![], [0.7, 0.75, 0.8]),
            // врезаются в тумбу, которой «нет»
            (true, vec![Vec3::new(14.0, gy, bz), Vec3::new(bollard_pos.x + 0.55, gy, bz), Vec3::new(bollard_pos.x, gy, bz - 0.6), Vec3::new(bollard_pos.x - 0.6, gy, bz), Vec3::new(-12.0, gy, bz),
                        Vec3::new(bollard_pos.x - 0.55, gy, bz + 0.05), Vec3::new(bollard_pos.x, gy, bz - 0.55), Vec3::new(bollard_pos.x + 0.6, gy, bz + 0.05)], 1.2, vec![1, 5], [1.0, 0.95, 0.85]),
            (false, vec![Vec3::new(-12.0, gy, bz + 0.1), Vec3::new(bollard_pos.x - 0.55, gy, bz + 0.1), Vec3::new(bollard_pos.x, gy, bz + 0.7), Vec3::new(bollard_pos.x + 0.6, gy, bz + 0.1), Vec3::new(16.0, gy, bz + 0.1),
                         Vec3::new(bollard_pos.x + 0.55, gy, bz + 0.15), Vec3::new(bollard_pos.x, gy, bz + 0.75), Vec3::new(bollard_pos.x - 0.6, gy, bz + 0.15)], 1.0, vec![1, 5], [0.85, 0.8, 0.9]),
            // дальний тротуар
            (true, vec![Vec3::new(-14.0, gy, zf), Vec3::new(24.0, gy, zf)], 1.3, vec![], [0.8, 0.8, 0.85]),
            (false, vec![Vec3::new(24.0, gy, zf + 0.8), Vec3::new(-14.0, gy, zf + 0.8)], 1.15, vec![], [0.95, 0.9, 0.8]),
            // ждёт под фонарём, «пока откроется проход»
            (true, vec![Vec3::new(6.4, gy, zn - 1.2)], 0.0, vec![], [0.9, 0.9, 0.9]),
        ];
        for (k, (umb, path, speed, st, tint)) in specs.into_iter().enumerate() {
            let model = if umb { um.clone() } else { cm.clone() };
            let sk = SkinnedModel::new(model);
            let mats = sk
                .parts
                .iter()
                .map(|(_, _, mname)| {
                    let mut s = surface(mname);
                    if mname == "coat" {
                        s.tint = tint;
                    }
                    let (alb, _) = match s.tex { Some(t) => tc.get(t), None => (tc.white, None) };
                    (gfx::make_material_tinted(&lit, alb, tc.flat_normal, tc.white, env_out, s.tint), s)
                })
                .collect();
            let walk = sk.anim_index("walk");
            let idle = sk.anim_index("idle");
            let stumble = sk.anim_index("stumble");
            let start = path[0];
            let mut c = Citizen { sk, mats, path, next: 1, pos: start, yaw: 0.0, speed, t: k as f32 * 0.37, state: CitState::Walk, stumble_at: st, walk, idle, stumble };
            if c.path.len() < 2 {
                c.state = CitState::Idle;
                c.yaw = std::f32::consts::PI; // смотрит на дом
            }
            // разнести по маршруту, чтобы не шли строем
            if c.path.len() > 2 {
                c.next = 1 + k % (c.path.len() - 1);
                c.pos = c.path[c.next - 1];
            }
            citizens.push(c);
        }

        // Деструктор в руке (вид от первого лица): модель из Blender
        let device = {
            let dm = load_glb(&format!("{dir}/models/destructor.glb")).unwrap();
            let white = tc.white;
            batch_static(&dm).iter().map(|md| make_draw(&lit, &mut tc, md, white, env_in, true, false)).collect::<Vec<_>>()
        };

        // свет: позиции из раскладки (не запечённый — только улица и молния)
        let mut lights = vec![];
        let mut addl = |p: Vec3, r: f32, c: [f32; 3], k: f32, baked: bool, dir: [f32; 4]| {
            lights.push([[p.x, p.y, p.z, r], [c[0] * k, c[1] * k, c[2] * k, if baked { 1.0 } else { 0.0 }], dir]);
        };
        let m = |n: &str| layout.m(n).p();
        addl(m("light_desk"), 4.0, [1.0, 0.72, 0.45], 2.4, true, [0.0, -1.0, 0.0, 0.25]);
        addl(m("light_kitchen"), 4.0, [1.0, 0.78, 0.55], 1.6, true, [0.0, 0.0, 0.0, -2.0]);
        addl(m("light_hall"), 5.0, [1.0, 0.68, 0.4], 1.8, true, [0.0, 0.0, 0.0, -2.0]);
        addl(m("light_stair"), 5.0, [1.0, 0.5, 0.25], 1.4, true, [0.0, 0.0, 0.0, -2.0]);
        addl(Vec3::ZERO, 1.0, [0.55, 0.65, 0.85], 0.35, true, [0.0, -0.45, 0.9, -3.0]); // дневной свет из окна
        for i in 0..3 {
            addl(m(&format!("light_street_{i}")), 14.0, [1.0, 0.6, 0.3], 14.0, false, [0.0, 0.0, 0.0, -2.0]);
        }

        Scene { lit, glass, sky, post, batches, glass_panes, props, door, citizens, labels, sky_mesh, sky_mat, device, env_in, env_out, lights, layout }
    }
}

// ------------------------------------------------------------------
// Главный цикл
// ------------------------------------------------------------------
fn main() {
    let o = opts();
    let dir = asset_dir();
    let mut flags = ffi::ConfigFlags::FLAG_WINDOW_RESIZABLE as u32;
    if o.vsync {
        flags |= ffi::ConfigFlags::FLAG_VSYNC_HINT as u32;
    }
    unsafe {
        ffi::SetConfigFlags(flags);
    }
    let (_rl, _thread) = raylib::init().size(o.width, o.height).title("The Map Is Not The Territory").build();
    unsafe {
        ffi::SetTraceLogLevel(ffi::TraceLogLevel::LOG_WARNING as i32);
        ffi::SetExitKey(K::KEY_NULL as i32);
        if o.fullscreen {
            ffi::ToggleBorderlessWindowed();
        }
        if !o.vsync {
            ffi::SetTargetFPS(0);
        }
    }

    let layout = Layout::load(&format!("{dir}/scenes/apartment_layout.json"));
    let mut physics = Physics::new(&layout);
    let mut sc = Scene::load(&dir, &mut physics, o.low);
    let hud = hud::Hud::new(&format!("{dir}/fonts"));
    let mut audio = audio::Audio::new(&format!("{dir}/sounds"), o.audio && o.autopilot.is_none());
    let lamps: Vec<Vec3> = (0..3).map(|i| sc.layout.m(&format!("light_street_{i}")).p()).collect();
    let ground = sc.layout.m("street_y_near").p().y;
    let mut weather = Weather::new(lamps, ground, if o.low { 0.5 } else { 1.0 });
    weather.next_strike = 1e9; // первый удар — по режиссуре
    let mut dialogue = Dialogue::new();
    let mut story = Flags::default();

    let spawn = sc.layout.m("spawn");
    let mut pl = Player { pos: spawn.p() + Vec3::Y * 0.9, yaw: 0.0, pitch: -0.02, vy: 0.0, grounded: false, bob: 0.0, step_acc: 0.0, step_i: 0 };

    // внутренний кадр (масштаб разрешения) и мипы для свечения
    let mut rt_size = (0, 0);
    let mut rt: ffi::RenderTexture2D = unsafe { std::mem::zeroed() };

    let mut time = 0.0f32;
    let mut scale = if o.low && !o.scale_forced { 0.75 } else { o.scale };
    let mut ft_avg = 1.0f32 / 60.0;
    let mut slow_t = 0.0f32;
    let mut scan = 0.0f32;
    let mut scanning = false;
    let mut peel_t = 0.0f32;
    let mut peel_target: Option<usize> = None;
    let mut cooldown = 0.0f32;
    let mut holding: Option<usize> = None;
    let mut look_window = 0.0f32;
    let mut look_sd = 0.0f32;
    let mut fade = 0.0f32;
    let mut title = 4.5f32;
    let mut paused = false;
    let mut dev = false;
    let mut captured = false;
    let mut end_t: Option<f32> = None;
    let mut divergence = 0.0f32;
    let mut ap = o.autopilot.as_ref().map(|d| {
        std::fs::create_dir_all(d).ok();
        Autopilot::new(d.clone())
    });

    let mut profile = Profile::new(std::env::var("MNT_PROF").is_ok());
    while !unsafe { ffi::WindowShouldClose() } {
        let dt = unsafe { ffi::GetFrameTime() }.min(0.05);
        let mut prof = Prof::new();
        time += dt;
        let (sw, shh) = unsafe { (ffi::GetScreenWidth(), ffi::GetScreenHeight()) };
        // динамическое разрешение: если кадр стабильно дольше 20 мс,
        // внутреннее разрешение снижается ступенями до 55 % (интерфейс остаётся чётким)
        ft_avg += (dt - ft_avg) * 0.05;
        if !o.scale_forced && ap.is_none() && time > 4.0 {
            if ft_avg > 0.021 {
                slow_t += dt;
            } else {
                slow_t = 0.0;
            }
            if slow_t > 1.5 && scale > 0.56 {
                scale = (scale - 0.1).max(0.55);
                slow_t = 0.0;
                ft_avg = 1.0 / 60.0;
            }
        }
        let want = (((sw as f32) * scale) as i32, ((shh as f32) * scale) as i32);
        if want != rt_size {
            unsafe {
                if rt_size.0 > 0 {
                    ffi::UnloadRenderTexture(rt);
                }
                rt = make_target(want.0.max(16), want.1.max(16));
            }
            rt_size = want;
        }

        // ---------------- ввод ----------------
        let key = |k: K| unsafe { ffi::IsKeyDown(k as i32) };
        let pressed = |k: K| unsafe { ffi::IsKeyPressed(k as i32) };
        if pressed(K::KEY_F1) {
            dev = !dev;
        }
        if pressed(K::KEY_F11) {
            unsafe { ffi::ToggleBorderlessWindowed() };
        }
        if pressed(K::KEY_ESCAPE) {
            paused = !paused;
        }
        if paused && pressed(K::KEY_Q) {
            break;
        }
        let mut mouse_l = unsafe { ffi::IsMouseButtonDown(MB::MOUSE_BUTTON_LEFT as i32) };
        let mut mouse_l_pressed = unsafe { ffi::IsMouseButtonPressed(MB::MOUSE_BUTTON_LEFT as i32) };
        let mut mouse_r = unsafe { ffi::IsMouseButtonDown(MB::MOUSE_BUTTON_RIGHT as i32) };
        let mut e_pressed = pressed(K::KEY_E);
        let mut move_in = glam::Vec2::ZERO;
        if key(K::KEY_W) { move_in.y += 1.0; }
        if key(K::KEY_S) { move_in.y -= 1.0; }
        if key(K::KEY_D) { move_in.x += 1.0; }
        if key(K::KEY_A) { move_in.x -= 1.0; }
        let run = key(K::KEY_LEFT_SHIFT);

        if !paused && !captured && (mouse_l_pressed || ap.is_some()) && end_t.is_none() {
            if ap.is_none() {
                unsafe { ffi::DisableCursor() };
            }
            captured = true;
            mouse_l_pressed = false;
            mouse_l = false;
        }
        if paused && captured {
            unsafe { ffi::EnableCursor() };
            captured = false;
        }
        if captured && ap.is_none() {
            let md = unsafe { ffi::GetMouseDelta() };
            pl.yaw -= md.x * 0.0022;
            pl.pitch = (pl.pitch - md.y * 0.0022).clamp(-1.45, 1.45);
        }
        if let Some(a) = &mut ap {
            let cmd = a.step(time, &mut pl, &story);
            mouse_l = cmd.lmb;
            mouse_l_pressed = cmd.lmb_pressed;
            mouse_r = cmd.rmb;
            e_pressed = cmd.e;
            move_in = cmd.mv;
            if cmd.strike {
                weather.strike();
            }
            a.pending = cmd;
        }
        if paused {
            move_in = glam::Vec2::ZERO;
            mouse_l = false;
            mouse_r = false;
            e_pressed = false;
            mouse_l_pressed = false;
        }

        // ---------------- игрок ----------------
        let fwd = Vec3::new(-pl.yaw.sin(), 0.0, -pl.yaw.cos());
        let right = Vec3::new(-fwd.z, 0.0, fwd.x);
        let speed = if run { 4.6 } else { 2.9 };
        let wish = (fwd * move_in.y + right * move_in.x).normalize_or_zero() * speed;
        pl.vy = if pl.grounded { -1.0 } else { pl.vy - 9.81 * dt };
        if pl.grounded && pressed(K::KEY_SPACE) && !paused {
            pl.vy = 3.6;
        }
        let desired = Vec3::new(wish.x, pl.vy, wish.z) * dt;
        let (mv, grounded) = physics.move_player(pl.pos, desired, dt);
        pl.pos += mv;
        pl.grounded = grounded;
        let moving = wish.length() > 0.1 && pl.grounded;
        if moving {
            pl.bob += dt * speed * 2.2;
            pl.step_acc += dt * speed;
            if pl.step_acc > 0.72 {
                pl.step_acc = 0.0;
                pl.step_i = (pl.step_i + 1) % 4;
                audio.play(["step_0", "step_1", "step_2", "step_3"][pl.step_i], 0.35, 0.9 + (pl.step_i as f32) * 0.05, 0.5);
            }
        }
        let bob = if moving { (pl.bob).sin() * 0.025 } else { 0.0 };
        let eye = pl.pos + Vec3::Y * (EYE + bob);
        let look = Quat::from_euler(glam::EulerRot::YXZ, pl.yaw, pl.pitch, 0.0) * Vec3::NEG_Z;

        // ---------------- Деструктор ----------------
        cooldown = (cooldown - dt).max(0.0);
        let was_scanning = scanning;
        scanning = mouse_r && holding.is_none();
        if scanning != was_scanning {
            audio.play(if scanning { "scan_on" } else { "scan_off" }, 0.5, 1.0, 0.5);
            if scanning && story.raise("FLAG_SCAN_FIRST_USE") {
                dialogue.say("scan_first");
            }
        }
        scan += ((if scanning { 1.0 } else { 0.0 }) - scan) * (1.0 - (-10.0 * dt).exp());

        let hit = physics.ray(eye, look, 15.0, None, false);
        let aimed: Option<usize> = hit.and_then(|(h, _)| sc.labels.iter().position(|l| l.alive && l.peelable && l.collider == Some(h)));
        if mouse_l && holding.is_none() && cooldown <= 0.0 && aimed.is_some() {
            if peel_target != aimed {
                peel_target = aimed;
                peel_t = 0.0;
                audio.play("peel_charge", 0.35, 1.0, 0.5);
            }
            peel_t += dt;
            let l = &sc.labels[aimed.unwrap()];
            let need = 0.4 + l.strength * 1.2;
            if peel_t >= need {
                let li = aimed.unwrap();
                sc.labels[li].alive = false;
                audio.stop("peel_charge");
                audio.play("peel", 0.8, 1.0, 0.5);
                cooldown = 2.0;
                peel_target = None;
                peel_t = 0.0;
                if let Some(f) = sc.labels[li].flag {
                    story.raise(f);
                }
                if sc.labels[li].target == Target::Door {
                    sc.door.open = true;
                    audio.play("door_creak", 0.7, 1.0, 0.8);
                    dialogue.say("door");
                }
                if sc.labels[li].tag == Tag::NonExistent && matches!(sc.labels[li].target, Target::Point(_)) {
                    // тумбу снова видно: прохожие больше не спотыкаются
                    for c in &mut sc.citizens {
                        c.stumble_at.clear();
                    }
                }
            }
        } else {
            if peel_target.is_some() {
                audio.stop("peel_charge");
            }
            peel_target = None;
            peel_t = 0.0;
        }
        let peel_progress = peel_target.map(|li| (peel_t / (0.4 + sc.labels[li].strength * 1.2)).min(1.0));

        // Grab
        if e_pressed {
            if holding.is_some() {
                holding = None;
            } else if let Some((h, _)) = physics.ray(eye, look, 3.2, None, true) {
                if let Some(pi) = sc.props.iter().position(|p| p.collider == h) {
                    holding = Some(pi);
                    audio.play("grab", 0.6, 1.0, 0.5);
                    if sc.props[pi].name == "GRAB_crate" && story.raise("FLAG_CRATE_TRUTH") {
                        dialogue.say("crate");
                    }
                }
            }
        }
        if let Some(pi) = holding {
            let p = &sc.props[pi];
            let target = eye + look * 1.4 - Vec3::Y * 0.1;
            let b = &mut physics.world.bodies[p.body];
            let gain = 12.0 / (1.0 + p.mass / 12.0);
            let v = (target - b.translation()) * gain;
            if (target - b.translation()).length() > 2.5 {
                holding = None;
            } else {
                b.set_linvel(v, true);
                b.set_angvel(b.angvel() * 0.85, true);
                if mouse_l_pressed {
                    b.set_linvel(look * (14.0 / p.mass.max(1.0).sqrt()), true);
                    holding = None;
                    audio.play("impact", 0.4, 1.3, 0.5);
                }
            }
        }

        prof.mark(0);
        // ---------------- мир ----------------
        if !paused {
            physics.step(dt);
            weather.update(dt);
        }
        // дверь
        {
            let goal = if sc.door.open { 1.75 } else { 0.0 };
            sc.door.angle += (goal - sc.door.angle) * (1.0 - (-2.5 * dt).exp());
            let rot = Quat::from_rotation_y(sc.door.angle);
            let b = &mut physics.world.bodies[sc.door.body];
            b.set_next_kinematic_position(rapier3d::prelude::Pose::from_parts(sc.door.hinge, rot));
        }
        // прохожие
        for c in &mut sc.citizens {
            c.t += dt;
            match c.state {
                CitState::Idle => {}
                CitState::Stumble(rem) => {
                    let r = rem - dt;
                    c.state = if r <= 0.0 { CitState::Walk } else { CitState::Stumble(r) };
                }
                CitState::Walk => {
                    let target = c.path[c.next];
                    let to = target - c.pos;
                    let step = c.speed * dt;
                    if to.length() <= step {
                        c.pos = target;
                        if c.stumble_at.contains(&c.next) {
                            c.state = CitState::Stumble(1.1);
                            c.t = 0.0;
                        }
                        c.next = (c.next + 1) % c.path.len();
                    } else {
                        let d = to.normalize();
                        c.pos += d * step;
                        let y = d.x.atan2(d.z);
                        let mut dy = y - c.yaw;
                        while dy > std::f32::consts::PI { dy -= std::f32::consts::TAU; }
                        while dy < -std::f32::consts::PI { dy += std::f32::consts::TAU; }
                        c.yaw += dy * (1.0 - (-8.0 * dt).exp());
                    }
                }
            }
            let (ai, at) = match c.state {
                CitState::Walk => (c.walk, c.t % c.sk.duration(c.walk).max(0.01)),
                CitState::Stumble(_) => (c.stumble, c.t.min(c.sk.duration(c.stumble))),
                CitState::Idle => (c.idle, c.t % c.sk.duration(c.idle).max(0.01)),
            };
            c.sk.update((ai, at), None);
        }

        prof.mark(1);
        // ---------------- сюжет ----------------
        if time > 2.2 && !story.has("FLAG_FIRST_STRIKE") {
            story.raise("FLAG_FIRST_STRIKE");
            weather.strike();
        }
        if let Some((t, v)) = weather.thunder_in {
            let t2 = t - dt;
            if t2 <= 0.0 {
                let k = (weather.strikes % 3) as usize;
                audio.play(["thunder_0", "thunder_1", "thunder_2"][k], v, 1.0, 0.5);
                weather.thunder_in = None;
                if story.raise("FLAG_WAKE_LINE") {
                    dialogue.say("wake");
                }
            } else {
                weather.thunder_in = Some((t2, v));
            }
        }
        let win = sc.layout.m("window_room").p();
        let to_win = (win - eye).normalize();
        if look.dot(to_win) > 0.93 && (win - eye).length() < 6.5 {
            look_window += dt;
        } else {
            look_window = 0.0;
        }
        if look_window > 1.2 && story.raise("FLAG_WINDOW_SEEN") {
            dialogue.say("irina_intro");
        }
        if scanning && look_window > 0.6 && story.has("FLAG_SCAN_FIRST_USE") && story.raise("FLAG_STREET_SEEN") {
            dialogue.say("street");
        }
        let sd = sc.layout.m("pocket_sd").p();
        if look.dot((sd - eye).normalize()) > 0.95 && (sd - eye).length() < 2.3 {
            look_sd += dt;
        } else {
            look_sd = 0.0;
        }
        if look_sd > 0.8 && story.raise("FLAG_POCKET_SD_TAKEN") {
            dialogue.say("sd");
        }
        if time > 55.0 && !story.has("FLAG_PEEL_TUTORIAL_DONE") && story.raise("FLAG_HINT") {
            dialogue.say("hint");
        }
        let ex = sc.layout.m("exit_zone");
        let exh = Vec3::from(ex.half.unwrap_or([1.0; 3]));
        let d = (pl.pos - ex.p()).abs();
        if story.has("FLAG_PEEL_TUTORIAL_DONE") && d.x < exh.x && d.z < exh.z && end_t.is_none() {
            end_t = Some(0.0);
            dialogue.say("end");
            audio.play("sting", 0.7, 1.0, 0.5);
        }
        if let Some(l) = dialogue.update(dt) {
            if l.voice == Voice::Radio && !l.text.is_empty() {
                audio.play("radio", 0.4, 1.0, 0.5);
            }
        }
        if title > 0.0 {
            title -= dt;
        }
        fade = if let Some(t) = &mut end_t {
            *t += dt;
            (1.0 - (*t - 3.0) / 2.5).clamp(0.0, 1.0)
        } else {
            ((time - 0.3) / 2.5).clamp(0.0, 1.0)
        };

        // звук окружения: дождь громче у окна
        let wd = (win - eye).length();
        let near_win = (1.0 - (wd - 1.0) / 6.0).clamp(0.0, 1.0);
        audio.set_loop("rain_inside", (0.25 + near_win * 0.35 + weather.flash * 0.1) * fade.max(0.2));
        audio.set_loop("rain_outside", (pl.pos.x > 8.1) as i32 as f32 * 0.0 + near_win * 0.12);
        audio.set_loop("room_tone", 0.18 * fade.max(0.3));
        audio.update();

        // кольцо расхождения: доля помеченных среди видимых предметов в конусе
        {
            let mut tot = 0.0;
            let mut lab = 0.0;
            for l in &sc.labels {
                let p = label_pos(l, &sc, &physics);
                let to = p - eye;
                if to.length() < 25.0 && to.normalize().dot(look) > 0.86 {
                    tot += 1.0;
                    if l.alive { lab += 1.0; }
                }
            }
            for p in &sc.props {
                let (bp, _) = physics.body_pose(p.body);
                let to = bp - eye;
                if to.length() < 25.0 && to.normalize().dot(look) > 0.86 && p.label.is_none() {
                    tot += 1.0;
                }
            }
            let raw = if tot > 0.0 { lab / (tot + 2.0) } else { 0.0 };
            divergence += (raw - divergence) * 0.1;
        }

        prof.mark(2);
        // ---------------- кадр ----------------
        let cam = ffi::Camera3D { position: v3(eye), target: v3(eye + look), up: v3(Vec3::Y), fovy: 72.0, projection: ffi::CameraProjection::CAMERA_PERSPECTIVE as i32 };
        let exposure = 1.25;
        unsafe {
            ffi::BeginTextureMode(rt);
            ffi::ClearBackground(Color { r: 10, g: 12, b: 16, a: 255 });
            ffi::rlSetClipPlanes(0.03, 600.0);
            ffi::BeginMode3D(cam);

            // общие юниформы
            for p in [&sc.lit, &sc.glass, &sc.sky] {
                p.v3("viewPos", eye);
                p.f("time", time);
                p.f("flash", weather.flash);
                p.f("exposure", exposure);
                p.f("scanOn", scan);
            }
            let lit = &sc.lit;
            let n = sc.lights.len().min(10);
            lit.i("lightCount", n as i32);
            let lp: Vec<[f32; 4]> = sc.lights.iter().map(|l| l[0]).collect();
            let lc: Vec<[f32; 4]> = sc.lights.iter().map(|l| l[1]).collect();
            let ld: Vec<[f32; 4]> = sc.lights.iter().map(|l| l[2]).collect();
            lit.v4arr("lightPos", &lp);
            lit.v4arr("lightColor", &lc);
            lit.v4arr("lightDir", &ld);
            lit.v3("flashDir", Vec3::new(0.15, -0.5, 1.0).normalize());
            let wr = sc.layout.m("window_room");
            let wk = sc.layout.m("window_kitchen");
            let wrs = wr.size.unwrap_or([2.2, 1.5]);
            let wks = wk.size.unwrap_or([1.1, 1.3]);
            lit.v4("winRoom", [wr.pos[0] - wrs[0] / 2.0, wr.pos[0] + wrs[0] / 2.0, wr.pos[1] - wrs[1] / 2.0, wr.pos[1] + wrs[1] / 2.0]);
            lit.v4("winKitchen", [wk.pos[0] - wks[0] / 2.0, wk.pos[0] + wks[0] / 2.0, wk.pos[1] - wks[1] / 2.0, wk.pos[1] + wks[1] / 2.0]);
            lit.f("winPlaneZ", wr.pos[2]);
            lit.f("labeled", 0.0);

            // небо: без записи глубины, изнутри сферы
            ffi::rlDisableBackfaceCulling();
            ffi::rlDisableDepthMask();
            ffi::DrawMesh(sc.sky_mesh, sc.sky_mat, mat(Mat4::from_translation(eye)));
            ffi::rlEnableDepthMask();
            ffi::rlEnableBackfaceCulling();

            prof.mark(3);
            // статика
            for b in &sc.batches {
                set_surface(lit, &b.d.surf, b.lightmap, b.interior, o.low);
                ffi::DrawMesh(b.d.mesh, b.d.mat, mat(Mat4::IDENTITY));
            }
            // предметы
            for p in &sc.props {
                let (pos, rot) = physics.body_pose(p.body);
                let m = Mat4::from_rotation_translation(rot, pos);
                let labeled = p.label.is_some_and(|li| sc.labels[li].alive);
                for d in &p.parts {
                    set_surface(lit, &d.surf, false, true, o.low);
                    lit.f("labeled", labeled as i32 as f32);
                    lit.f("labelStrength", p.label.map(|li| sc.labels[li].strength).unwrap_or(0.0));
                    ffi::DrawMesh(d.mesh, d.mat, mat(m));
                }
            }
            lit.f("labeled", 0.0);
            // дверь
            let door_alive = sc.labels.iter().any(|l| l.target == Target::Door && l.alive);
            let dm = Mat4::from_rotation_translation(Quat::from_rotation_y(sc.door.angle), sc.door.hinge);
            for (d, rel) in &sc.door.parts {
                set_surface(lit, &d.surf, false, true, o.low);
                lit.f("labeled", door_alive as i32 as f32);
                lit.f("labelStrength", 0.6);
                ffi::DrawMesh(d.mesh, d.mat, mat(dm * *rel));
            }
            lit.f("labeled", 0.0);
            prof.mark(4);
            // прохожие
            for c in &sc.citizens {
                let m = Mat4::from_rotation_translation(Quat::from_rotation_y(c.yaw), c.pos);
                for (k, (_, mesh, _)) in c.sk.parts.iter().enumerate() {
                    let (mt, s) = &c.mats[k];
                    let mut s2 = *s;
                    s2.gloss *= 1.4; // мокрая ткань блестит
                    set_surface(lit, &s2, false, false, o.low);
                    ffi::DrawMesh(*mesh, *mt, mat(m));
                }
            }
            prof.mark(5);
            // дождь и молния
            weather.draw(eye);
            prof.mark(6);
            // стекло — прозрачное, после всего
            ffi::rlDisableBackfaceCulling();
            for (d, size) in &sc.glass_panes {
                sc.glass.v2("glassSize", *size);
                ffi::DrawMesh(d.mesh, d.mat, mat(Mat4::IDENTITY));
            }
            ffi::rlEnableBackfaceCulling();
            // Деструктор в руке
            {
                let sway = Vec3::new((pl.bob * 0.5).sin() * 0.006, (pl.bob).sin().abs() * 0.008, 0.0);
                let kick = peel_progress.unwrap_or(0.0) * 0.02;
                let base = Mat4::from_rotation_translation(Quat::from_euler(glam::EulerRot::YXZ, pl.yaw, pl.pitch, 0.0), eye)
                    * Mat4::from_translation(Vec3::new(0.13, -0.13, -0.2 + kick) + sway)
                    * Mat4::from_rotation_y(0.07)
                    * Mat4::from_rotation_x(0.03);
                gfx::clear_depth();
                ffi::rlSetClipPlanes(0.01, 600.0);
                for d in &sc.device {
                    let mut s = d.surf;
                    if s.emissive[2] > 0.5 {
                        // экран и линза дышат; в Scan и при Peel разгораются
                        let pulse = 0.75 + 0.25 * (time * 3.0).sin();
                        let a = 0.22 + scan * 0.9 + peel_progress.unwrap_or(0.0) * 2.0;
                        s.emissive = [0.0, 0.75 * a * pulse, 1.0 * a * pulse];
                    }
                    set_surface(lit, &s, false, true, o.low);
                    ffi::DrawMesh(d.mesh, d.mat, mat(base));
                }
            }
            prof.mark(7);
            ffi::EndMode3D();
            ffi::EndTextureMode();

            // свечение: мипы кадра
            ffi::GenTextureMipmaps(&mut rt.texture);
            ffi::SetTextureFilter(rt.texture, ffi::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);

            ffi::BeginDrawing();
            ffi::ClearBackground(Color { r: 0, g: 0, b: 0, a: 255 });
            let post = &sc.post;
            post.f("time", time);
            post.f("flash", weather.flash);
            post.f("vignette", 0.9);
            post.f("grain", if o.low { 0.025 } else { 0.04 });
            post.f("scanOn", scan);
            post.f("bloomOn", 1.0);
            post.f("fade", fade);
            post.v2("res", [sw as f32, shh as f32]);
            let nopost = std::env::var("MNT_NOPOST").is_ok();
            if !nopost { ffi::BeginShaderMode(post.sh); }
            ffi::DrawTexturePro(
                rt.texture,
                ffi::Rectangle { x: 0.0, y: 0.0, width: rt.texture.width as f32, height: -(rt.texture.height as f32) },
                ffi::Rectangle { x: 0.0, y: 0.0, width: sw as f32, height: shh as f32 },
                ffi::Vector2 { x: 0.0, y: 0.0 },
                0.0,
                Color { r: 255, g: 255, b: 255, a: 255 },
            );
            ffi::EndShaderMode();

            // ---------------- интерфейс ----------------
            let (w, h) = (sw as f32, shh as f32);
            if scan > 0.05 {
                for (li, l) in sc.labels.iter().enumerate() {
                    if !l.alive {
                        continue;
                    }
                    let p = label_pos(l, &sc, &physics) + Vec3::Y * 0.35;
                    let to = p - eye;
                    if to.length() > 26.0 || to.dot(look) <= 0.0 {
                        continue;
                    }
                    // виден, если луч не упирается в территорию раньше ярлыка
                    let seen = match physics.ray(eye, to, to.length(), None, false) {
                        None => true,
                        Some((hh, dd)) => Some(hh) == l.collider || dd > to.length() - 0.6,
                    };
                    if !seen {
                        continue;
                    }
                    let s = ffi::GetWorldToScreen(v3(p), cam);
                    let tilt = ((li * 7) % 9) as f32 - 4.0;
                    let pp = if peel_target == Some(li) { peel_progress.unwrap_or(0.0) } else { 0.0 };
                    hud.sticker(l.tag.sticker(), s.x, s.y, scan, tilt, pp);
                }
            }
            if title <= 0.0 || end_t.is_some() {
                hud.crosshair(w, h, aimed.is_some() && cooldown <= 0.0, holding.is_some());
                hud.ring(w, h, scan, divergence);
                if let Some(p) = peel_progress {
                    hud.peel_bar(w, h, p);
                }
            }
            if let Some(l) = dialogue.current {
                hud.subtitle(w, h, l.who, l.text, l.voice);
            }
            if title > 0.0 {
                let a = (title / 1.2).min(1.0) * ((4.5 - title) / 0.8).min(1.0);
                hud.title_card(w, h, a);
            }
            if !captured && end_t.is_none() && title <= 0.0 && !paused {
                hud.text_centered(false, "Кликните, чтобы играть", w / 2.0, h * 0.62, 22.0, 2.0, Color { r: 230, g: 230, b: 230, a: 200 });
            }
            if paused {
                ffi::DrawRectangle(0, 0, sw, shh, Color { r: 0, g: 0, b: 0, a: 160 });
                hud.text_centered(true, "ПАУЗА", w / 2.0, h * 0.38, 40.0, 6.0, Color { r: 235, g: 235, b: 235, a: 255 });
                let lines = [
                    "WASD — идти · Shift — быстрее · мышь — смотреть",
                    "ПКМ (держать) — Scan: увидеть ярлыки Сигнета",
                    "ЛКМ (держать) на ярлыке — Peel: снять ярлык",
                    "E — взять / отпустить предмет · ЛКМ с предметом — бросить",
                    "F11 — полный экран · F1 — FPS",
                    "Esc — продолжить · Q — выйти",
                ];
                for (i, s) in lines.iter().enumerate() {
                    hud.text_centered(false, s, w / 2.0, h * 0.48 + i as f32 * 30.0, 20.0, 1.0, Color { r: 210, g: 210, b: 210, a: 255 });
                }
            }
            if let Some(t) = end_t {
                if t > 5.5 {
                    hud.title_card(w, h, ((t - 5.5) / 1.5).min(1.0));
                    hud.text_centered(false, "Esc — меню · Q в меню — выйти", w / 2.0, h * 0.62, 18.0, 1.0, Color { r: 180, g: 180, b: 180, a: 200 });
                }
            }
            if dev {
                let fps = ffi::GetFPS();
                hud.text(false, &format!("{fps} FPS · {}×{} (масштаб {:.2}) · {:.1} мс · {}", rt_size.0, rt_size.1, scale, ft_avg * 1000.0, if o.low { "low" } else { "normal" }), 12.0, 10.0, 16.0, 1.0, Color { r: 255, g: 255, b: 255, a: 220 });
                hud.text(false, &format!("флаги: {}", story.0.len()), 12.0, 30.0, 16.0, 1.0, Color { r: 255, g: 200, b: 150, a: 220 });
            }
            prof.mark(8);
            ffi::EndDrawing();
            prof.mark(9);
            profile.add(&prof);
        }

        if let Some(a) = &mut ap {
            if let Some(name) = a.pending.shot.take() {
                let path = format!("{}/{name}.png", a.dir);
                unsafe {
                    let img = ffi::LoadImageFromScreen();
                    ffi::ExportImage(img, cstr(&path).as_ptr());
                    ffi::UnloadImage(img);
                }
                println!("скриншот {path} · {} FPS · флаги {:?}", unsafe { ffi::GetFPS() }, story.0);
            }
            if a.pending.exit {
                break;
            }
        }
    }
}

/// Свой FBO вместо LoadRenderTexture: в raylib 6.0 цветовая текстура без
/// данных не создаётся (FBO неполный, сцена чёрная). Глубина — текстурой.
fn make_target(w: i32, h: i32) -> ffi::RenderTexture2D {
    unsafe {
        let id = ffi::rlLoadFramebuffer();
        ffi::rlEnableFramebuffer(id);
        let fmt = ffi::PixelFormat::PIXELFORMAT_UNCOMPRESSED_R8G8B8A8 as i32;
        // raylib 6.0 с data = NULL вызывает glTexImage2D с ошибкой (GL_INVALID_ENUM),
        // поэтому отдаём нулевой буфер
        let zeros = vec![0u8; (w * h * 4) as usize];
        let col = ffi::rlLoadTexture(zeros.as_ptr() as *const _, w, h, fmt, 1);
        let depth = ffi::rlLoadTextureDepth(w, h, false);
        ffi::rlFramebufferAttach(id, col, ffi::rlFramebufferAttachType::RL_ATTACHMENT_COLOR_CHANNEL0 as i32, ffi::rlFramebufferAttachTextureType::RL_ATTACHMENT_TEXTURE2D as i32, 0);
        ffi::rlFramebufferAttach(id, depth, ffi::rlFramebufferAttachType::RL_ATTACHMENT_DEPTH as i32, ffi::rlFramebufferAttachTextureType::RL_ATTACHMENT_TEXTURE2D as i32, 0);
        if !ffi::rlFramebufferComplete(id) {
            eprintln!("map-not-territory: кадровый буфер {w}×{h} неполный");
        }
        ffi::rlDisableFramebuffer();
        let tex = ffi::Texture2D { id: col, width: w, height: h, mipmaps: 1, format: fmt };
        let dt = ffi::Texture2D { id: depth, width: w, height: h, mipmaps: 1, format: 19 };
        ffi::RenderTexture2D { id, texture: tex, depth: dt }
    }
}

/// Замер времени по участкам кадра (MNT_PROF=1 печатает раз в 2 с).
struct Prof {
    t0: std::time::Instant,
    ms: [f32; 10],
}
impl Prof {
    fn new() -> Self {
        Prof { t0: std::time::Instant::now(), ms: [0.0; 10] }
    }
    fn mark(&mut self, i: usize) {
        let now = std::time::Instant::now();
        self.ms[i] = (now - self.t0).as_secs_f32() * 1000.0;
        self.t0 = now;
    }
}
struct Profile {
    on: bool,
    acc: [f32; 10],
    n: u32,
    last: std::time::Instant,
}
impl Profile {
    fn new(on: bool) -> Self {
        Profile { on, acc: [0.0; 10], n: 0, last: std::time::Instant::now() }
    }
    fn add(&mut self, p: &Prof) {
        if !self.on {
            return;
        }
        for i in 0..10 {
            self.acc[i] += p.ms[i];
        }
        self.n += 1;
        if self.last.elapsed().as_secs_f32() > 2.0 {
            let n = self.n as f32;
            const NAMES: [&str; 10] = ["ввод", "мир", "сюжет", "юниф", "статика", "предм", "люди", "дождь", "стекло+рука", "пост+HUD"];
            let parts: Vec<String> = (0..10).map(|i| format!("{} {:.1}", NAMES[i], self.acc[i] / n)).collect();
            eprintln!("кадр {:.1} мс | {}", self.acc.iter().sum::<f32>() / n, parts.join(" · "));
            self.acc = [0.0; 10];
            self.n = 0;
            self.last = std::time::Instant::now();
        }
    }
}

fn label_pos(l: &Label, sc: &Scene, physics: &Physics) -> Vec3 {
    match l.target {
        Target::Prop(i) => physics.body_pose(sc.props[i].body).0,
        Target::Door => sc.door.hinge + Quat::from_rotation_y(sc.door.angle) * Vec3::new(0.0, 0.2, -0.44),
        Target::Point(p) => p,
    }
}

fn set_surface(p: &Prog, s: &Surface, lightmap: bool, interior: bool, low: bool) {
    p.i("useLightmap", lightmap as i32);
    p.i("useNormalMap", (!low && s.tex.is_some()) as i32);
    p.i("useTexture", s.tex.is_some() as i32);
    p.f("lmScale", if interior { 1.25 } else { 1.0 });
    p.v3("ambientColor", if interior { Vec3::new(0.16, 0.15, 0.15) } else { Vec3::new(0.05, 0.06, 0.08) });
    p.f("glossScale", s.gloss);
    p.f("specScale", s.spec);
    p.v3("emissive", Vec3::from(s.emissive));
    p.f("facadeGlow", s.facade);
    p.f("wet", s.wet);
    p.f("interior", interior as i32 as f32);
    p.v3("fogColor", Vec3::new(0.05, 0.06, 0.075));
    p.f("fogDensity", if interior { 0.0 } else { 0.022 });
}

// ------------------------------------------------------------------
// Автопилот: проходит сцену сам и снимает кадры (проверка без человека)
// ------------------------------------------------------------------
#[derive(Default, Clone)]
struct ApCmd {
    lmb: bool,
    lmb_pressed: bool,
    rmb: bool,
    e: bool,
    mv: glam::Vec2,
    shot: Option<String>,
    strike: bool,
    exit: bool,
}

struct Autopilot {
    dir: String,
    i: usize,
    pending: ApCmd,
    held: ApCmd,
}

enum Ap {
    Shot(&'static str),
    Tp(Vec3),
    Aim(Vec3),
    Lmb(bool),
    Rmb(bool),
    E,
    Strike,
    Exit,
}

impl Autopilot {
    fn new(dir: String) -> Self {
        Autopilot { dir, i: 0, pending: ApCmd::default(), held: ApCmd::default() }
    }
    fn script() -> Vec<(f32, Ap)> {
        use Ap::*;
        let win = Vec3::new(2.5, 1.5, -5.1);
        let street = Vec3::new(3.0, -4.2, -11.5);
        vec![
            (1.5, Shot("00_title")),
            (5.0, Shot("01_wake")),
            (5.2, Tp(Vec3::new(2.6, 0.9, -3.2))),
            (5.3, Aim(win)),
            (6.6, Shot("02_window")),
            (6.8, Tp(Vec3::new(2.5, 0.9, -4.55))),
            (6.9, Aim(street)),
            (7.6, Strike),
            (7.72, Shot("03_street_flash")),
            (9.5, Shot("04_street")),
            (9.6, Aim(Vec3::new(4.0, -4.2, -10.6))),
            (9.7, Rmb(true)),
            (10.5, Shot("05_street_scan")),
            (10.6, Rmb(false)),
            (10.7, Tp(Vec3::new(3.6, 0.9, -3.4))),
            (10.8, Aim(Vec3::new(4.5, 0.9, -4.7))),
            (12.0, Shot("06_desk")),
            (12.1, Tp(Vec3::new(3.4, 0.9, -2.0))),
            (12.2, Aim(Vec3::new(0.6, 1.2, -0.6))),
            (13.2, Shot("07_room")),
            (13.3, Tp(Vec3::new(5.4, 0.9, -1.4))),
            (13.4, Aim(Vec3::new(7.6, 1.0, -4.6))),
            (14.4, Shot("08_kitchen")),
            (14.5, Aim(Vec3::new(6.2, 0.4, -3.6))),
            (14.7, E),
            (15.0, Aim(Vec3::new(6.8, 1.3, -1.0))),
            (15.8, Shot("09_grab")),
            (15.9, E),
            (16.1, Tp(Vec3::new(6.4, 0.9, -1.0))),
            (16.2, Aim(Vec3::new(8.05, 1.25, -1.0))),
            (16.5, Rmb(true)),
            (17.4, Shot("10_door_scan")),
            (17.5, Rmb(false)),
            (17.6, Lmb(true)),
            (18.2, Shot("11_peeling")),
            (19.2, Lmb(false)),
            (21.0, Shot("12_door_open")),
            (21.1, Tp(Vec3::new(9.3, 0.9, -1.0))),
            (21.2, Aim(Vec3::new(10.2, 0.5, -1.0))),
            (23.5, Shot("13_stairwell")),
            (30.0, Shot("14_end_card")),
            (30.5, Exit),
        ]
    }
    fn step(&mut self, t: f32, pl: &mut Player, _flags: &Flags) -> ApCmd {
        let script = Self::script();
        let mut out = self.held.clone();
        out.e = false;
        out.lmb_pressed = false;
        out.shot = None;
        out.strike = false;
        while let Some((at, a)) = script.get(self.i) {
            if t < *at {
                break;
            }
            match a {
                Ap::Shot(n) => out.shot = Some(n.to_string()),
                Ap::Tp(p) => pl.pos = *p,
                Ap::Aim(p) => {
                    let d = *p - (pl.pos + Vec3::Y * EYE);
                    pl.yaw = (-d.x).atan2(-d.z);
                    pl.pitch = d.y.atan2(glam::Vec2::new(d.x, d.z).length());
                }
                Ap::Lmb(b) => {
                    self.held.lmb = *b;
                    out.lmb = *b;
                    out.lmb_pressed = *b;
                }
                Ap::Rmb(b) => {
                    self.held.rmb = *b;
                    out.rmb = *b;
                }
                Ap::E => out.e = true,
                Ap::Strike => out.strike = true,
                Ap::Exit => out.exit = true,
            }
            self.i += 1;
        }
        out
    }
}
