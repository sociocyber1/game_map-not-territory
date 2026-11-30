//! Дождь и гроза: капли-штрихи, брызги, молнии с громом.

use glam::Vec3;
use raylib::ffi;

pub struct Drop {
    p: Vec3,
    v: f32,
    len: f32,
}

pub struct Splash {
    p: Vec3,
    t: f32,
}

pub struct Bolt {
    pub pts: Vec<Vec3>,
    pub t: f32,
}

pub struct Weather {
    drops: Vec<Drop>,
    near: Vec<Drop>,
    splashes: Vec<Splash>,
    pub flash: f32,
    flash_seq: Vec<(f32, f32)>, // (время от начала удара, яркость)
    strike_t: f32,
    pub next_strike: f32,
    pub thunder_in: Option<(f32, f32)>, // через сколько секунд гром, его громкость
    pub bolt: Option<Bolt>,
    pub strikes: u32,
    rng: u64,
    pub lamps: Vec<Vec3>,
    ground_y: f32,
    pub density: f32,
}

impl Weather {
    pub fn new(lamps: Vec<Vec3>, ground_y: f32, density: f32) -> Weather {
        let mut w = Weather {
            drops: vec![],
            near: vec![],
            splashes: vec![],
            flash: 0.0,
            flash_seq: vec![],
            strike_t: 0.0,
            next_strike: 5.0,
            thunder_in: None,
            bolt: None,
            strikes: 0,
            rng: 0x9E3779B97F4A7C15,
            lamps,
            ground_y,
            density,
        };
        let n = (2400.0 * density) as usize;
        for _ in 0..n {
            let d = w.spawn_far(true);
            w.drops.push(d);
        }
        for _ in 0..(140.0 * density) as usize {
            let d = w.spawn_near(true);
            w.near.push(d);
        }
        w
    }

    pub fn rnd(&mut self) -> f32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 7;
        self.rng ^= self.rng << 17;
        (self.rng >> 40) as f32 / (1u64 << 24) as f32
    }

    fn spawn_far(&mut self, anywhere: bool) -> Drop {
        let x = -14.0 + self.rnd() * 36.0;
        let z = -5.6 - self.rnd() * 16.5;
        let top = 6.0;
        let y = if anywhere { self.ground_y + self.rnd() * (top - self.ground_y) } else { top + self.rnd() * 2.0 };
        Drop { p: Vec3::new(x, y, z), v: 9.0 + self.rnd() * 3.0, len: 0.6 + self.rnd() * 0.5 }
    }

    /// Капли у самого окна — крупные, быстрые, видны в свете комнаты.
    fn spawn_near(&mut self, anywhere: bool) -> Drop {
        let x = -0.5 + self.rnd() * 9.0;
        let z = -5.35 - self.rnd() * 1.6;
        let y = if anywhere { -1.0 + self.rnd() * 5.0 } else { 4.0 + self.rnd() };
        Drop { p: Vec3::new(x, y, z), v: 10.0 + self.rnd() * 3.0, len: 0.8 + self.rnd() * 0.4 }
    }

    /// Ударить молнией сейчас (для режиссуры: первый удар, когда игрок смотрит в окно).
    pub fn strike(&mut self) {
        self.strike_t = 0.0;
        let a = 0.9 + self.rnd() * 0.5;
        self.flash_seq = vec![(0.0, a), (0.07, 0.15), (0.13, a * 1.1), (0.22, 0.35), (0.3, a * 0.7), (0.7, 0.0)];
        let x = -20.0 + self.rnd() * 40.0;
        let z = -60.0 - self.rnd() * 40.0;
        let mut pts = vec![Vec3::new(x, 40.0, z)];
        let mut p = pts[0];
        while p.y > -6.0 {
            p += Vec3::new((self.rnd() - 0.5) * 6.0, -3.0 - self.rnd() * 3.0, (self.rnd() - 0.5) * 2.0);
            pts.push(p);
        }
        self.bolt = Some(Bolt { pts, t: 0.0 });
        let dist = (Vec3::new(x, 0.0, z).length() / 30.0).clamp(0.4, 4.0);
        self.thunder_in = Some((0.4 + dist * 0.6, (1.3 - dist * 0.2).clamp(0.4, 1.0)));
        self.next_strike = 12.0 + self.rnd() * 14.0;
        self.strikes += 1;
    }

    pub fn update(&mut self, dt: f32) {
        // молния
        self.next_strike -= dt;
        if self.next_strike <= 0.0 {
            self.strike();
        }
        if !self.flash_seq.is_empty() {
            self.strike_t += dt;
            let s = &self.flash_seq;
            let mut f = 0.0;
            for w in s.windows(2) {
                if self.strike_t >= w[0].0 && self.strike_t < w[1].0 {
                    let k = (self.strike_t - w[0].0) / (w[1].0 - w[0].0);
                    f = w[0].1 + (w[1].1 - w[0].1) * k;
                }
            }
            self.flash = f;
            if self.strike_t > s.last().unwrap().0 {
                self.flash_seq.clear();
                self.flash = 0.0;
            }
        }
        if let Some(b) = &mut self.bolt {
            b.t += dt;
            if b.t > 0.35 {
                self.bolt = None;
            }
        }
        // капли
        let g = self.ground_y;
        for i in 0..self.drops.len() {
            self.drops[i].p.y -= self.drops[i].v * dt;
            self.drops[i].p.x -= 0.8 * dt; // ветер
            if self.drops[i].p.y < g {
                let p = self.drops[i].p;
                if self.splashes.len() < 300 && self.rnd() < 0.5 {
                    self.splashes.push(Splash { p: Vec3::new(p.x, g + 0.02, p.z), t: 0.0 });
                }
                self.drops[i] = self.spawn_far(false);
            }
        }
        for i in 0..self.near.len() {
            self.near[i].p.y -= self.near[i].v * dt;
            if self.near[i].p.y < -1.5 {
                self.near[i] = self.spawn_near(false);
            }
        }
        for s in &mut self.splashes {
            s.t += dt;
        }
        self.splashes.retain(|s| s.t < 0.18);
    }

    fn lit(&self, p: Vec3) -> f32 {
        let mut l = 0.18;
        for lp in &self.lamps {
            let d2 = (*lp - p).length_squared();
            l += 6.0 / (d2 + 4.0);
        }
        (l + self.flash * 0.8).min(1.4)
    }

    /// Нарисовать дождь (внутри BeginMode3D).
    pub fn draw(&self, eye: Vec3) {
        unsafe {
            ffi::rlSetBlendMode(ffi::BlendMode::BLEND_ALPHA as i32);
            ffi::rlDisableDepthMask();
            ffi::rlBegin(ffi::RL_LINES as i32);
            for d in self.drops.iter().chain(self.near.iter()) {
                let dist = (d.p - eye).length();
                let l = self.lit(d.p);
                // ближние капли тоньше и прозрачнее, иначе они «мылят» весь вид
                let near = (1.0 - (dist - 0.5) / 2.0).clamp(0.0, 1.0);
                // струи дождя: тонкие, полупрозрачные, холодного оттенка
                let a = ((1.0 - dist / 30.0).clamp(0.0, 1.0) * 85.0 * l * (1.0 - near * 0.6)).min(120.0) as u8;
                let c = (120.0 + 80.0 * l.min(1.0)) as u8;
                ffi::rlColor4ub((c as f32 * 0.9) as u8, (c as f32 * 0.95) as u8, c, a);
                ffi::rlVertex3f(d.p.x, d.p.y, d.p.z);
                ffi::rlColor4ub(c, c, c, 0);
                ffi::rlVertex3f(d.p.x + 0.08 * d.len, d.p.y + d.len, d.p.z);
            }
            // брызги: короткие «галочки»
            for s in &self.splashes {
                let k = s.t / 0.18;
                let r = 0.04 + k * 0.08;
                let a = ((1.0 - k) * 160.0 * self.lit(s.p)).min(220.0) as u8;
                ffi::rlColor4ub(200, 205, 215, a);
                ffi::rlVertex3f(s.p.x, s.p.y, s.p.z);
                ffi::rlVertex3f(s.p.x - r, s.p.y + r * 0.8, s.p.z);
                ffi::rlVertex3f(s.p.x, s.p.y, s.p.z);
                ffi::rlVertex3f(s.p.x + r, s.p.y + r * 0.8, s.p.z);
            }
            ffi::rlEnd();
            if let Some(b) = &self.bolt {
                let on = (b.t < 0.06) || (b.t > 0.12 && b.t < 0.22);
                if on {
                    ffi::rlDrawRenderBatchActive();
                    ffi::rlSetBlendMode(ffi::BlendMode::BLEND_ADDITIVE as i32);
                    ffi::rlBegin(ffi::RL_LINES as i32);
                    for w in b.pts.windows(2) {
                        for (off, al) in [(0.0f32, 255u8), (0.6, 90), (-0.6, 90)] {
                            ffi::rlColor4ub(210, 225, 255, al);
                            ffi::rlVertex3f(w[0].x + off, w[0].y, w[0].z);
                            ffi::rlVertex3f(w[1].x + off, w[1].y, w[1].z);
                        }
                    }
                    ffi::rlEnd();
                }
            }
            ffi::rlDrawRenderBatchActive();
            ffi::rlEnableDepthMask();
            ffi::rlSetBlendMode(ffi::BlendMode::BLEND_ALPHA as i32);
        }
    }
}
