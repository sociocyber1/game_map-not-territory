//! Скелетная анимация на процессоре: выборка ключей, матрицы суставов,
//! скиннинг вершин. Дёшево: персонажей мало, вершин немного.

use crate::assets::{sample_track, Channel, MeshData, Model};
use crate::gfx;
use glam::{Mat4, Quat, Vec3};
use raylib::ffi;

pub struct SkinnedModel {
    pub model: Model,
    pub parts: Vec<(MeshData, ffi::Mesh, String)>, // исходные данные, GPU-меш, материал
}

impl SkinnedModel {
    pub fn new(model: Model) -> SkinnedModel {
        let parts = model
            .meshes
            .iter()
            .map(|(_, md)| (md.clone(), gfx::upload(md, true), md.material.clone()))
            .collect();
        SkinnedModel { model, parts }
    }

    pub fn anim_index(&self, name: &str) -> usize {
        self.model.animations.iter().position(|a| a.name == name).unwrap_or(0)
    }

    pub fn duration(&self, anim: usize) -> f32 {
        self.model.animations.get(anim).map(|a| a.duration).unwrap_or(1.0)
    }

    /// Локальные TRS узлов для момента `t` анимации `anim`.
    fn pose(&self, anim: usize, t: f32) -> Vec<(Vec3, Quat, Vec3)> {
        let mut p: Vec<(Vec3, Quat, Vec3)> =
            self.model.nodes.iter().map(|n| (n.translation, n.rotation, n.scale)).collect();
        if let Some(a) = self.model.animations.get(anim) {
            for tr in &a.tracks {
                let (i, j, k) = sample_track(tr, t);
                match &tr.values {
                    Channel::Translation(v) => p[tr.node].0 = v[i].lerp(v[j], k),
                    Channel::Rotation(v) => p[tr.node].1 = v[i].slerp(v[j], k),
                    Channel::Scale(v) => p[tr.node].2 = v[i].lerp(v[j], k),
                }
            }
        }
        p
    }

    /// Обновить вершины во всех частях. `blend` — смесь двух анимаций.
    pub fn update(&mut self, a: (usize, f32), b: Option<(usize, f32, f32)>) {
        let Some(skin) = self.model.skin.clone() else { return };
        let mut local = self.pose(a.0, a.1);
        if let Some((bi, bt, w)) = b {
            let lb = self.pose(bi, bt);
            for (x, y) in local.iter_mut().zip(lb) {
                x.0 = x.0.lerp(y.0, w);
                x.1 = x.1.slerp(y.1, w);
                x.2 = x.2.lerp(y.2, w);
            }
        }
        let n = self.model.nodes.len();
        let mut global = vec![Mat4::IDENTITY; n];
        let mut done = vec![false; n];
        fn g(i: usize, m: &Model, l: &[(Vec3, Quat, Vec3)], out: &mut [Mat4], done: &mut [bool]) -> Mat4 {
            if done[i] {
                return out[i];
            }
            let lm = Mat4::from_scale_rotation_translation(l[i].2, l[i].1, l[i].0);
            let r = match m.nodes[i].parent {
                Some(p) => g(p, m, l, out, done) * lm,
                None => lm,
            };
            out[i] = r;
            done[i] = true;
            r
        }
        let joints: Vec<Mat4> = skin
            .joints
            .iter()
            .enumerate()
            .map(|(k, &j)| g(j, &self.model, &local, &mut global, &mut done) * skin.inverse_bind.get(k).copied().unwrap_or(Mat4::IDENTITY))
            .collect();
        for (md, mesh, _) in &mut self.parts {
            let (Some(js), Some(ws)) = (&md.joints, &md.weights) else { continue };
            let mut pos = Vec::with_capacity(md.positions.len() * 3);
            let mut nor = Vec::with_capacity(md.positions.len() * 3);
            for i in 0..md.positions.len() {
                let p = Vec3::from(md.positions[i]);
                let nn = Vec3::from(md.normals[i]);
                let mut sp = Vec3::ZERO;
                let mut sn = Vec3::ZERO;
                for k in 0..4 {
                    let w = ws[i][k];
                    if w <= 0.0 {
                        continue;
                    }
                    let m = joints[js[i][k] as usize];
                    sp += m.transform_point3(p) * w;
                    sn += m.transform_vector3(nn) * w;
                }
                pos.extend_from_slice(&sp.to_array());
                nor.extend_from_slice(&sn.normalize_or_zero().to_array());
            }
            unsafe {
                ffi::UpdateMeshBuffer(*mesh, 0, pos.as_ptr() as _, (pos.len() * 4) as i32, 0);
                ffi::UpdateMeshBuffer(*mesh, 2, nor.as_ptr() as _, (nor.len() * 4) as i32, 0);
            }
        }
    }
}
