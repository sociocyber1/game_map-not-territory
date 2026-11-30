//! Загрузка glTF (.glb) — своя, чтобы сохранить имена объектов,
//! материалов, вторую UV (лайтмапу), скелеты и анимации.

use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct MeshData {
    pub node: String,
    pub material: String,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub tangents: Vec<[f32; 4]>,
    pub uv0: Vec<[f32; 2]>,
    pub uv1: Option<Vec<[f32; 2]>>,
    pub indices: Vec<u32>,
    pub joints: Option<Vec<[u16; 4]>>,
    pub weights: Option<Vec<[f32; 4]>>,
}

#[derive(Clone, Debug)]
pub struct NodeData {
    pub name: String,
    pub parent: Option<usize>,
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
    pub extras: serde_json::Value,
}

impl NodeData {
    pub fn local(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

#[derive(Clone, Debug)]
pub enum Channel {
    Translation(Vec<Vec3>),
    Rotation(Vec<Quat>),
    Scale(Vec<Vec3>),
}

#[derive(Clone, Debug)]
pub struct Track {
    pub node: usize,
    pub times: Vec<f32>,
    pub values: Channel,
}

#[derive(Clone, Debug)]
pub struct Animation {
    pub name: String,
    pub duration: f32,
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, Default)]
pub struct Skin {
    pub joints: Vec<usize>,
    pub inverse_bind: Vec<Mat4>,
}

#[derive(Clone, Debug, Default)]
pub struct Model {
    pub nodes: Vec<NodeData>,
    /// Меши в локальных координатах своего узла; `node_index` — чей.
    pub meshes: Vec<(usize, MeshData)>,
    pub skin: Option<Skin>,
    pub animations: Vec<Animation>,
}

impl Model {
    pub fn global(&self, i: usize) -> Mat4 {
        let n = &self.nodes[i];
        match n.parent {
            Some(p) => self.global(p) * n.local(),
            None => n.local(),
        }
    }
}

pub fn load_glb(path: &str) -> Result<Model, String> {
    let (doc, buffers, _) = gltf::import(path).map_err(|e| format!("{path}: {e}"))?;
    let mut model = Model::default();
    let mut parent: HashMap<usize, usize> = HashMap::new();
    for n in doc.nodes() {
        for c in n.children() {
            parent.insert(c.index(), n.index());
        }
    }
    for n in doc.nodes() {
        let (t, r, s) = n.transform().decomposed();
        let extras = n
            .extras()
            .as_ref()
            .and_then(|raw| serde_json::from_str(raw.get()).ok())
            .unwrap_or(serde_json::Value::Null);
        model.nodes.push(NodeData {
            name: n.name().unwrap_or("").to_string(),
            parent: parent.get(&n.index()).copied(),
            translation: Vec3::from(t),
            rotation: Quat::from_array(r),
            scale: Vec3::from(s),
            extras,
        });
        if let Some(mesh) = n.mesh() {
            for prim in mesh.primitives() {
                let r = prim.reader(|b| Some(&buffers[b.index()]));
                let mut md = MeshData {
                    node: n.name().unwrap_or("").to_string(),
                    material: prim.material().name().unwrap_or("default").to_string(),
                    ..Default::default()
                };
                md.positions = r.read_positions().map(|i| i.collect()).unwrap_or_default();
                md.normals = r.read_normals().map(|i| i.collect()).unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; md.positions.len()]);
                md.tangents = r.read_tangents().map(|i| i.collect()).unwrap_or_else(|| vec![[1.0, 0.0, 0.0, 1.0]; md.positions.len()]);
                md.uv0 = r.read_tex_coords(0).map(|i| i.into_f32().collect()).unwrap_or_else(|| vec![[0.0, 0.0]; md.positions.len()]);
                md.uv1 = r.read_tex_coords(1).map(|i| i.into_f32().collect());
                md.indices = r
                    .read_indices()
                    .map(|i| i.into_u32().collect())
                    .unwrap_or_else(|| (0..md.positions.len() as u32).collect());
                md.joints = r.read_joints(0).map(|i| i.into_u16().collect());
                md.weights = r.read_weights(0).map(|i| i.into_f32().collect());
                model.meshes.push((n.index(), md));
            }
        }
        if let Some(skin) = n.skin() {
            if model.skin.is_none() {
                let r = skin.reader(|b| Some(&buffers[b.index()]));
                model.skin = Some(Skin {
                    joints: skin.joints().map(|j| j.index()).collect(),
                    inverse_bind: r
                        .read_inverse_bind_matrices()
                        .map(|i| i.map(|m| Mat4::from_cols_array_2d(&m)).collect())
                        .unwrap_or_default(),
                });
            }
        }
    }
    for a in doc.animations() {
        let mut anim = Animation { name: a.name().unwrap_or("").to_string(), duration: 0.0, tracks: vec![] };
        for ch in a.channels() {
            let r = ch.reader(|b| Some(&buffers[b.index()]));
            let times: Vec<f32> = match r.read_inputs() {
                Some(i) => i.collect(),
                None => continue,
            };
            anim.duration = anim.duration.max(*times.last().unwrap_or(&0.0));
            use gltf::animation::util::ReadOutputs;
            let values = match r.read_outputs() {
                Some(ReadOutputs::Translations(v)) => Channel::Translation(v.map(Vec3::from).collect()),
                Some(ReadOutputs::Rotations(v)) => Channel::Rotation(v.into_f32().map(Quat::from_array).collect()),
                Some(ReadOutputs::Scales(v)) => Channel::Scale(v.map(Vec3::from).collect()),
                _ => continue,
            };
            anim.tracks.push(Track { node: ch.target().node().index(), times, values });
        }
        model.animations.push(anim);
    }
    Ok(model)
}

/// Объединить меши статической геометрии по материалам (с переводом в мир).
/// Возвращает пачки ≤ 60000 вершин (индексы raylib — u16).
pub fn batch_static(model: &Model) -> Vec<MeshData> {
    let mut by_mat: Vec<(String, Vec<MeshData>)> = vec![];
    for (ni, m) in &model.meshes {
        let g = model.global(*ni);
        let nm = Mat4::from_mat3(glam::Mat3::from_mat4(g).inverse().transpose());
        let mut w = m.clone();
        for p in &mut w.positions {
            *p = g.transform_point3(Vec3::from(*p)).to_array();
        }
        for n in &mut w.normals {
            *n = nm.transform_vector3(Vec3::from(*n)).normalize_or_zero().to_array();
        }
        for t in &mut w.tangents {
            let v = g.transform_vector3(Vec3::new(t[0], t[1], t[2])).normalize_or_zero();
            *t = [v.x, v.y, v.z, t[3]];
        }
        match by_mat.iter_mut().find(|(k, _)| *k == m.material) {
            Some((_, v)) => v.push(w),
            None => by_mat.push((m.material.clone(), vec![w])),
        }
    }
    let mut out = vec![];
    for (mat, parts) in by_mat {
        let mut cur = MeshData { node: format!("batch_{mat}"), material: mat.clone(), uv1: Some(vec![]), ..Default::default() };
        for p in parts {
            if cur.positions.len() + p.positions.len() > 60000 {
                out.push(std::mem::take(&mut cur));
                cur = MeshData { node: format!("batch_{mat}"), material: mat.clone(), uv1: Some(vec![]), ..Default::default() };
            }
            let base = cur.positions.len() as u32;
            cur.positions.extend(&p.positions);
            cur.normals.extend(&p.normals);
            cur.tangents.extend(&p.tangents);
            cur.uv0.extend(&p.uv0);
            let uv1 = p.uv1.clone().unwrap_or_else(|| vec![[0.0, 0.0]; p.positions.len()]);
            cur.uv1.as_mut().unwrap().extend(uv1);
            cur.indices.extend(p.indices.iter().map(|i| i + base));
        }
        if !cur.positions.is_empty() {
            out.push(cur);
        }
    }
    out
}

/// Разложение (ключевые кадры через равные промежутки после принудительной выборки).
pub fn sample_track(track: &Track, t: f32) -> (usize, usize, f32) {
    let ts = &track.times;
    if ts.len() < 2 || t <= ts[0] {
        return (0, 0, 0.0);
    }
    if t >= *ts.last().unwrap() {
        let l = ts.len() - 1;
        return (l, l, 0.0);
    }
    let i = ts.partition_point(|x| *x <= t).saturating_sub(1);
    let j = (i + 1).min(ts.len() - 1);
    let k = (t - ts[i]) / (ts[j] - ts[i]).max(1e-6);
    (i, j, k)
}
