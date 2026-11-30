//! Работа с GPU через raylib: меши, текстуры, шейдеры, материалы.

use crate::assets::MeshData;
use glam::{Mat4, Vec3};
use raylib::ffi;
use std::collections::HashMap;
use std::ffi::CString;

pub fn cstr(s: &str) -> CString {
    CString::new(s).unwrap()
}

pub fn v3(v: Vec3) -> ffi::Vector3 {
    ffi::Vector3 { x: v.x, y: v.y, z: v.z }
}

pub fn mat(m: Mat4) -> ffi::Matrix {
    let c = m.to_cols_array();
    // raylib Matrix хранит поля по строкам: m0 m4 m8 m12 — первая строка
    ffi::Matrix {
        m0: c[0], m4: c[4], m8: c[8], m12: c[12],
        m1: c[1], m5: c[5], m9: c[9], m13: c[13],
        m2: c[2], m6: c[6], m10: c[10], m14: c[14],
        m3: c[3], m7: c[7], m11: c[11], m15: c[15],
    }
}

unsafe fn alloc<T: Copy>(data: &[T]) -> *mut T {
    let bytes = std::mem::size_of_val(data);
    let p = unsafe { ffi::MemAlloc(bytes as u32) } as *mut T;
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), p, data.len()) };
    p
}

/// Загрузить меш в GPU. `dynamic` — для персонажей (вершины меняются каждый кадр).
pub fn upload(md: &MeshData, dynamic: bool) -> ffi::Mesh {
    assert!(md.positions.len() <= 65535, "меш {} больше 65535 вершин", md.node);
    let mut m: ffi::Mesh = unsafe { std::mem::zeroed() };
    m.vertexCount = md.positions.len() as i32;
    m.triangleCount = (md.indices.len() / 3) as i32;
    let pos: Vec<f32> = md.positions.iter().flatten().copied().collect();
    let nor: Vec<f32> = md.normals.iter().flatten().copied().collect();
    let tan: Vec<f32> = md.tangents.iter().flatten().copied().collect();
    let uv0: Vec<f32> = md.uv0.iter().flatten().copied().collect();
    let idx: Vec<u16> = md.indices.iter().map(|&i| i as u16).collect();
    unsafe {
        m.vertices = alloc(&pos);
        m.normals = alloc(&nor);
        m.tangents = alloc(&tan);
        m.texcoords = alloc(&uv0);
        if let Some(uv1) = &md.uv1 {
            let u: Vec<f32> = uv1.iter().flatten().copied().collect();
            m.texcoords2 = alloc(&u);
        }
        m.indices = alloc(&idx);
        ffi::UploadMesh(&mut m, dynamic);
    }
    m
}

pub struct Tex {
    pub t: ffi::Texture2D,
}

pub fn load_texture(path: &str, mips: bool, repeat: bool) -> Option<ffi::Texture2D> {
    if !std::path::Path::new(path).exists() {
        return None;
    }
    unsafe {
        let mut t = ffi::LoadTexture(cstr(path).as_ptr());
        if t.id == 0 {
            return None;
        }
        if mips {
            ffi::GenTextureMipmaps(&mut t);
            ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_TRILINEAR as i32);
        } else {
            ffi::SetTextureFilter(t, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
        }
        let wrap = if repeat { ffi::TextureWrap::TEXTURE_WRAP_REPEAT } else { ffi::TextureWrap::TEXTURE_WRAP_CLAMP };
        ffi::SetTextureWrap(t, wrap as i32);
        Some(t)
    }
}

/// Шейдер с подстановкой `#include "common.glsl"` и кешем локаций юниформов.
pub struct Prog {
    pub sh: ffi::Shader,
    locs: std::cell::RefCell<HashMap<&'static str, i32>>,
}

impl Prog {
    pub fn load(dir: &str, vs: &str, fs: &str) -> Prog {
        let read = |f: &str| {
            let s = std::fs::read_to_string(format!("{dir}/{f}")).unwrap_or_else(|e| panic!("шейдер {f}: {e}"));
            let common = std::fs::read_to_string(format!("{dir}/common.glsl")).unwrap_or_default();
            s.replace("#include \"common.glsl\"", &common)
        };
        let v = cstr(&read(vs));
        let f = cstr(&read(fs));
        let sh = unsafe { ffi::LoadShaderFromMemory(v.as_ptr(), f.as_ptr()) };
        unsafe {
            // лайтмапа — в слот OCCLUSION (4), панорама — в слот HEIGHT (6)
            let locs = std::slice::from_raw_parts_mut(sh.locs, 32);
            locs[ffi::ShaderLocationIndex::SHADER_LOC_MAP_OCCLUSION as usize] = ffi::GetShaderLocation(sh, cstr("lightmap").as_ptr());
            locs[ffi::ShaderLocationIndex::SHADER_LOC_MAP_HEIGHT as usize] = ffi::GetShaderLocation(sh, cstr("envMap").as_ptr());
            locs[ffi::ShaderLocationIndex::SHADER_LOC_MATRIX_MODEL as usize] = ffi::GetShaderLocation(sh, cstr("matModel").as_ptr());
            locs[ffi::ShaderLocationIndex::SHADER_LOC_MATRIX_NORMAL as usize] = ffi::GetShaderLocation(sh, cstr("matNormal").as_ptr());
        }
        Prog { sh, locs: Default::default() }
    }

    pub fn from_raw(sh: ffi::Shader) -> Prog {
        Prog { sh, locs: Default::default() }
    }

    fn loc(&self, name: &'static str) -> i32 {
        *self
            .locs
            .borrow_mut()
            .entry(name)
            .or_insert_with(|| unsafe { ffi::GetShaderLocation(self.sh, cstr(name).as_ptr()) })
    }

    pub fn f(&self, name: &'static str, v: f32) {
        unsafe { ffi::SetShaderValue(self.sh, self.loc(name), &v as *const f32 as _, ffi::ShaderUniformDataType::SHADER_UNIFORM_FLOAT as i32) }
    }
    pub fn i(&self, name: &'static str, v: i32) {
        unsafe { ffi::SetShaderValue(self.sh, self.loc(name), &v as *const i32 as _, ffi::ShaderUniformDataType::SHADER_UNIFORM_INT as i32) }
    }
    pub fn v2(&self, name: &'static str, v: [f32; 2]) {
        unsafe { ffi::SetShaderValue(self.sh, self.loc(name), v.as_ptr() as _, ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC2 as i32) }
    }
    pub fn v3(&self, name: &'static str, v: Vec3) {
        let a = v.to_array();
        unsafe { ffi::SetShaderValue(self.sh, self.loc(name), a.as_ptr() as _, ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC3 as i32) }
    }
    pub fn v4(&self, name: &'static str, v: [f32; 4]) {
        unsafe { ffi::SetShaderValue(self.sh, self.loc(name), v.as_ptr() as _, ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32) }
    }
    pub fn v4arr(&self, name: &'static str, v: &[[f32; 4]]) {
        if v.is_empty() {
            return;
        }
        unsafe {
            ffi::SetShaderValueV(self.sh, self.loc(name), v.as_ptr() as _, ffi::ShaderUniformDataType::SHADER_UNIFORM_VEC4 as i32, v.len() as i32)
        }
    }
}

/// Параметры поверхности, которые не лежат в текстурах.
#[derive(Clone, Copy, Debug)]
pub struct Surface {
    pub tex: Option<&'static str>,
    pub tint: [f32; 3],
    pub gloss: f32,
    pub spec: f32,
    pub emissive: [f32; 3],
    pub facade: f32,
    pub wet: f32,
}

impl Surface {
    const fn new(tex: Option<&'static str>, tint: [f32; 3], gloss: f32, spec: f32) -> Self {
        Surface { tex, tint, gloss, spec, emissive: [0.0; 3], facade: 0.0, wet: 0.0 }
    }
}

/// Таблица материалов: имя из Blender -> как рисовать.
pub fn surface(name: &str) -> Surface {
    let base = name.split('.').next().unwrap_or(name);
    match base {
        "wallpaper" => Surface::new(Some("wallpaper"), [1.0; 3], 1.0, 0.25),
        "parquet" => Surface::new(Some("parquet"), [1.0; 3], 1.2, 1.0),
        "plaster" => Surface::new(Some("plaster"), [1.0; 3], 1.0, 0.1),
        "wood_dark" => Surface::new(Some("wood_dark"), [1.0; 3], 1.6, 0.8),
        "wood_light" => Surface::new(Some("wood_light"), [1.0; 3], 1.4, 0.6),
        "fabric_plaid" => Surface::new(Some("fabric_plaid"), [1.0; 3], 0.5, 0.05),
        "rug" => Surface::new(Some("rug"), [1.0; 3], 0.5, 0.05),
        "metal_white" => Surface::new(Some("metal_white"), [1.0; 3], 1.4, 0.9),
        "metal_door" => Surface::new(Some("metal_door"), [1.0; 3], 1.2, 0.7),
        "metal_dark" => Surface::new(Some("metal_dark"), [1.0; 3], 1.3, 1.1),
        "tiles" => Surface::new(Some("tiles"), [1.0; 3], 1.1, 1.2),
        "concrete" => Surface::new(Some("concrete"), [1.0; 3], 1.0, 0.2),
        "paint_wall" => Surface::new(Some("paint_wall"), [1.0; 3], 1.0, 0.4),
        "asphalt" => Surface { wet: 1.0, ..Surface::new(Some("asphalt"), [1.0; 3], 1.0, 1.6) },
        "facade" => Surface { facade: 2.2, ..Surface::new(Some("facade"), [1.0; 3], 0.0, 0.1) },
        "cork" => Surface::new(Some("cork"), [1.0; 3], 1.0, 0.1),
        "books" => Surface::new(Some("books"), [1.0; 3], 1.0, 0.3),
        "paper" => Surface::new(Some("paper"), [1.0; 3], 1.0, 0.1),
        "label" => Surface::new(Some("label"), [1.0; 3], 1.0, 0.1),
        "curtain" => Surface::new(Some("curtain"), [1.0; 3], 1.0, 0.15),
        "coat" => Surface::new(Some("coat"), [1.0; 3], 1.2, 0.3),
        "skin" => Surface::new(Some("skin"), [1.0; 3], 1.0, 0.2),
        "trousers" => Surface::new(Some("coat"), [0.45, 0.45, 0.5], 1.0, 0.2),
        "lampshade" => Surface { emissive: [0.08, 0.05, 0.02], ..Surface::new(None, [0.86, 0.66, 0.42], 0.3, 0.2) },
        "bulb" => Surface { emissive: [4.0, 2.9, 1.7], ..Surface::new(None, [1.0, 0.9, 0.7], 0.8, 0.5) },
        "screen" => Surface { emissive: [0.0, 1.4, 1.8], ..Surface::new(None, [0.0, 0.3, 0.4], 1.0, 1.0) },
        "string_red" => Surface::new(None, [0.6, 0.04, 0.04], 0.4, 0.2),
        "black" => Surface::new(None, [0.05, 0.05, 0.05], 0.9, 0.6),
        "chrome" => Surface::new(None, [0.75, 0.75, 0.78], 1.9, 2.2),
        "accent" => Surface::new(None, [0.85, 0.42, 0.08], 0.7, 0.4),
        "lens" => Surface { emissive: [0.0, 1.2, 1.6], ..Surface::new(None, [0.0, 0.3, 0.4], 1.0, 2.0) },
        _ => Surface::new(None, [0.6, 0.6, 0.6], 0.6, 0.3),
    }
}

/// Кеш текстур материалов (альбедо + нормали).
pub struct TexCache {
    pub dir: String,
    pub map: HashMap<String, (ffi::Texture2D, Option<ffi::Texture2D>)>,
    pub white: ffi::Texture2D,
    pub flat_normal: ffi::Texture2D,
}

impl TexCache {
    pub fn new(dir: &str) -> Self {
        let (white, flat_normal) = unsafe {
            let w = ffi::GenImageColor(4, 4, ffi::Color { r: 255, g: 255, b: 255, a: 128 });
            let n = ffi::GenImageColor(4, 4, ffi::Color { r: 128, g: 128, b: 255, a: 255 });
            (ffi::LoadTextureFromImage(w), ffi::LoadTextureFromImage(n))
        };
        TexCache { dir: dir.to_string(), map: HashMap::new(), white, flat_normal }
    }

    pub fn get(&mut self, name: &str) -> (ffi::Texture2D, Option<ffi::Texture2D>) {
        if let Some(t) = self.map.get(name) {
            return *t;
        }
        let a = load_texture(&format!("{}/{name}_albedo.png", self.dir), true, true).unwrap_or(self.white);
        let n = load_texture(&format!("{}/{name}_normal.png", self.dir), true, true);
        self.map.insert(name.to_string(), (a, n));
        (a, n)
    }
}

/// Материал raylib: шейдер + текстуры по слотам.
pub fn make_material(shader: &Prog, albedo: ffi::Texture2D, normal: ffi::Texture2D, lightmap: ffi::Texture2D, env: ffi::Texture2D) -> ffi::Material {
    make_material_tinted(shader, albedo, normal, lightmap, env, [1.0; 3])
}

/// Материал с оттенком: raylib передаёт maps[0].color в шейдер как colDiffuse.
pub fn make_material_tinted(shader: &Prog, albedo: ffi::Texture2D, normal: ffi::Texture2D, lightmap: ffi::Texture2D, env: ffi::Texture2D, tint: [f32; 3]) -> ffi::Material {
    unsafe {
        let mut m = ffi::LoadMaterialDefault();
        m.shader = shader.sh;
        let maps = std::slice::from_raw_parts_mut(m.maps, 12);
        let c = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        maps[0].color = ffi::Color { r: c(tint[0]), g: c(tint[1]), b: c(tint[2]), a: 255 };
        maps[0].texture = albedo;
        maps[2].texture = normal;
        maps[4].texture = lightmap;
        maps[6].texture = env;
        m
    }
}

unsafe extern "C" {
    // GLFW собран внутрь raylib; через него берём функции GL, которых нет в rlgl
    fn glfwGetProcAddress(procname: *const std::ffi::c_char) -> *const std::ffi::c_void;
}

/// Очистить только буфер глубины (для оружия в руке: не влезает в стены).
pub fn clear_depth() {
    use std::sync::OnceLock;
    static GL_CLEAR: OnceLock<usize> = OnceLock::new();
    let p = *GL_CLEAR.get_or_init(|| unsafe { glfwGetProcAddress(c"glClear".as_ptr()) as usize });
    if p != 0 {
        unsafe {
            ffi::rlDrawRenderBatchActive();
            let f: extern "C" fn(u32) = std::mem::transmute(p);
            f(0x0000_0100); // GL_DEPTH_BUFFER_BIT
        }
    }
}
