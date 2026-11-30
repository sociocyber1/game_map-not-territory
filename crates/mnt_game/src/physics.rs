//! Физика: Rapier. Статика из раскладки, динамические предметы, дверь,
//! игрок как кинематический контроллер персонажа.

use crate::layout::Layout;
use glam::{Quat, Vec3};
use rapier3d::control::{CharacterAutostep, CharacterLength, KinematicCharacterController};
use rapier3d::prelude::*;
use std::collections::{HashMap, HashSet};

pub struct Physics {
    pub world: PhysicsWorld,
    /// Стекло: прозрачно для луча Деструктора, но не пускает игрока.
    pub glass: HashSet<ColliderHandle>,
    /// Имя коллайдера из раскладки -> handle (для ярлыков на статике).
    pub named: HashMap<String, ColliderHandle>,
    pub controller: KinematicCharacterController,
    pub player_shape: SharedShape,
}

pub const PLAYER_RADIUS: f32 = 0.28;
pub const PLAYER_HALF: f32 = 0.6; // половина цилиндрической части капсулы

impl Physics {
    pub fn new(layout: &Layout) -> Physics {
        let mut world = PhysicsWorld::new();
        world.gravity = Vec3::new(0.0, -9.81, 0.0);
        let mut glass = HashSet::new();
        let mut named = HashMap::new();
        for c in &layout.colliders {
            let col = ColliderBuilder::cuboid(c.half[0].max(0.005), c.half[1].max(0.005), c.half[2].max(0.005))
                .translation(Vec3::from(c.center))
                .rotation(Vec3::new(0.0, c.yaw, 0.0))
                .friction(0.7)
                .build();
            let h = world.insert_collider(col, None);
            named.insert(c.name.clone(), h);
            if c.name.starts_with("GLASS_") {
                glass.insert(h);
            }
        }
        let mut controller = KinematicCharacterController::default();
        controller.up = Vec3::Y;
        controller.offset = CharacterLength::Absolute(0.02);
        controller.autostep = Some(CharacterAutostep {
            max_height: CharacterLength::Absolute(0.25),
            min_width: CharacterLength::Absolute(0.15),
            include_dynamic_bodies: false,
        });
        controller.snap_to_ground = Some(CharacterLength::Absolute(0.2));
        controller.max_slope_climb_angle = 50f32.to_radians();
        Physics { world, glass, named, controller, player_shape: SharedShape::capsule_y(PLAYER_HALF, PLAYER_RADIUS) }
    }

    pub fn step(&mut self, dt: f32) {
        self.world.integration_parameters.dt = dt.clamp(1.0 / 240.0, 1.0 / 30.0);
        self.world.step();
    }

    pub fn add_dynamic(&mut self, pos: Vec3, rot: Quat, half: Vec3, mass: f32) -> (RigidBodyHandle, ColliderHandle) {
        let rb = RigidBodyBuilder::dynamic()
            .pose(Pose::from_parts(pos, rot))
            .linear_damping(0.3)
            .angular_damping(0.6)
            .ccd_enabled(true)
            .build();
        let h = self.world.insert_body(rb);
        let vol = (half.x * half.y * half.z * 8.0).max(1e-4);
        let col = ColliderBuilder::cuboid(half.x, half.y, half.z).density(mass / vol).friction(0.8).restitution(0.1).build();
        let ch = self.world.insert_collider(col, Some(h));
        (h, ch)
    }

    pub fn add_kinematic_box(&mut self, pos: Vec3, half: Vec3, offset: Vec3) -> (RigidBodyHandle, ColliderHandle) {
        let rb = RigidBodyBuilder::kinematic_position_based().translation(pos).build();
        let h = self.world.insert_body(rb);
        let col = ColliderBuilder::cuboid(half.x, half.y, half.z).translation(offset).build();
        let ch = self.world.insert_collider(col, Some(h));
        (h, ch)
    }

    pub fn add_sensor(&mut self, pos: Vec3, half: Vec3) -> ColliderHandle {
        let col = ColliderBuilder::cuboid(half.x, half.y, half.z).translation(pos).sensor(true).build();
        self.world.insert_collider(col, None)
    }

    /// Луч, проходящий сквозь стекло (и всё, что передано в `skip`).
    pub fn ray(&self, origin: Vec3, dir: Vec3, max: f32, skip: Option<ColliderHandle>, solid_only: bool) -> Option<(ColliderHandle, f32)> {
        let glass = &self.glass;
        let pred = |h: ColliderHandle, _c: &Collider| !glass.contains(&h) && Some(h) != skip;
        let mut filter = QueryFilter::default().predicate(&pred);
        if solid_only {
            filter = filter.exclude_sensors();
        }
        let ray = Ray::new(origin, dir.normalize());
        self.world.cast_ray(&ray, max, true, filter)
    }

    /// Шаг игрока: желаемое смещение -> фактическое (стены, ступени, пол).
    pub fn move_player(&self, pos: Vec3, desired: Vec3, dt: f32) -> (Vec3, bool) {
        let q = self.world.query_pipeline_with_filter(QueryFilter::default().exclude_sensors());
        let mv = self.controller.move_shape(dt, &q, self.player_shape.as_ref(), &Pose::from_translation(pos), desired, |_| {});
        (mv.translation, mv.grounded)
    }

    pub fn body_pose(&self, h: RigidBodyHandle) -> (Vec3, Quat) {
        let b = &self.world.bodies[h];
        (b.translation(), *b.rotation())
    }
}
