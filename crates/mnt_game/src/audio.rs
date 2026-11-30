//! Звук: петли дождя и комнаты, гром, шаги, звуки Деструктора.

use crate::gfx::cstr;
use raylib::ffi;
use std::collections::HashMap;

pub struct Audio {
    pub ok: bool,
    sounds: HashMap<&'static str, ffi::Sound>,
    loops: Vec<(&'static str, ffi::Music)>,
}

const SOUNDS: &[&str] = &[
    "thunder_0", "thunder_1", "thunder_2", "step_0", "step_1", "step_2", "step_3", "peel", "peel_charge",
    "scan_on", "scan_off", "radio", "door_creak", "grab", "impact", "sting",
];
const LOOPS: &[&str] = &["rain_inside", "rain_outside", "room_tone"];

impl Audio {
    pub fn new(dir: &str, enabled: bool) -> Audio {
        let mut a = Audio { ok: false, sounds: HashMap::new(), loops: vec![] };
        if !enabled {
            return a;
        }
        unsafe {
            ffi::InitAudioDevice();
            a.ok = ffi::IsAudioDeviceReady();
            if !a.ok {
                return a;
            }
            for s in SOUNDS {
                let snd = ffi::LoadSound(cstr(&format!("{dir}/{s}.wav")).as_ptr());
                a.sounds.insert(s, snd);
            }
            for l in LOOPS {
                let mut m = ffi::LoadMusicStream(cstr(&format!("{dir}/{l}.wav")).as_ptr());
                m.looping = true;
                ffi::PlayMusicStream(m);
                ffi::SetMusicVolume(m, 0.0);
                a.loops.push((l, m));
            }
        }
        a
    }

    pub fn update(&mut self) {
        if !self.ok {
            return;
        }
        for (_, m) in &self.loops {
            unsafe { ffi::UpdateMusicStream(*m) };
        }
    }

    pub fn set_loop(&self, name: &str, vol: f32) {
        if let Some((_, m)) = self.loops.iter().find(|(n, _)| *n == name) {
            unsafe { ffi::SetMusicVolume(*m, vol.clamp(0.0, 1.0)) };
        }
    }

    pub fn play(&self, name: &str, vol: f32, pitch: f32, pan: f32) {
        if let Some(s) = self.sounds.get(name) {
            unsafe {
                ffi::SetSoundVolume(*s, vol.clamp(0.0, 1.0));
                ffi::SetSoundPitch(*s, pitch);
                ffi::SetSoundPan(*s, pan.clamp(0.0, 1.0));
                ffi::PlaySound(*s);
            }
        }
    }

    pub fn stop(&self, name: &str) {
        if let Some(s) = self.sounds.get(name) {
            unsafe { ffi::StopSound(*s) };
        }
    }

    pub fn playing(&self, name: &str) -> bool {
        self.sounds.get(name).is_some_and(|s| unsafe { ffi::IsSoundPlaying(*s) })
    }
}
