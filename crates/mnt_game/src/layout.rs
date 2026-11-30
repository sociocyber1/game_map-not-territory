//! Раскладка сцены, выгруженная из Blender: коллайдеры и именованные точки.

use glam::Vec3;
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize, Debug, Clone)]
pub struct ColliderDef {
    pub name: String,
    pub center: [f32; 3],
    pub half: [f32; 3],
    pub yaw: f32,
}

#[derive(Deserialize, Debug, Clone)]
pub struct Marker {
    pub pos: [f32; 3],
    #[serde(default)]
    pub color: Option<[f32; 3]>,
    #[serde(default)]
    pub lumens: Option<f32>,
    #[serde(default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub size: Option<[f32; 2]>,
    #[serde(default)]
    pub half: Option<[f32; 3]>,
    #[serde(default)]
    pub yaw: Option<f32>,
}

impl Marker {
    pub fn p(&self) -> Vec3 {
        Vec3::from(self.pos)
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct Layout {
    pub colliders: Vec<ColliderDef>,
    pub markers: HashMap<String, Marker>,
}

impl Layout {
    pub fn load(path: &str) -> Layout {
        let s = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
        serde_json::from_str(&s).unwrap_or_else(|e| panic!("{path}: {e}"))
    }
    pub fn m(&self, name: &str) -> &Marker {
        self.markers.get(name).unwrap_or_else(|| panic!("нет маркера {name}"))
    }
}
