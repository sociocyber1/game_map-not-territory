//! Интерфейс поверх кадра: прицел, кольцо расхождения, полоса Peel,
//! стикеры-ярлыки, субтитры, титры, отладка. Шрифт — Montserrat.

use crate::gfx::cstr;
use crate::story::Voice;
use raylib::ffi::{self, Color, Font, Vector2};

pub struct Hud {
    pub regular: Font,
    pub bold: Font,
}

pub const ACCENT: Color = Color { r: 0, g: 180, b: 220, a: 255 };

fn codepoints() -> Vec<i32> {
    let mut v: Vec<i32> = (32..127).collect();
    v.extend(0x400..0x460);
    v.extend([0xAB, 0xBB, 0x2014, 0x2013, 0x2026, 0x2116, 0xB0, 0xD7, 0x2022, 0xB7, 0xB2, 0x2192]);
    v
}

impl Hud {
    pub fn new(dir: &str) -> Hud {
        let cps = codepoints();
        unsafe {
            let load = |f: &str, size: i32| {
                let font = ffi::LoadFontEx(cstr(&format!("{dir}/{f}")).as_ptr(), size, cps.as_ptr(), cps.len() as i32);
                ffi::SetTextureFilter(font.texture, ffi::TextureFilter::TEXTURE_FILTER_BILINEAR as i32);
                font
            };
            Hud { regular: load("Montserrat-Regular.ttf", 40), bold: load("Montserrat-Bold.ttf", 40) }
        }
    }

    pub fn text(&self, bold: bool, s: &str, x: f32, y: f32, size: f32, spacing: f32, c: Color) {
        let f = if bold { self.bold } else { self.regular };
        unsafe { ffi::DrawTextEx(f, cstr(s).as_ptr(), Vector2 { x, y }, size, spacing, c) }
    }

    pub fn measure(&self, bold: bool, s: &str, size: f32, spacing: f32) -> f32 {
        let f = if bold { self.bold } else { self.regular };
        unsafe { ffi::MeasureTextEx(f, cstr(s).as_ptr(), size, spacing).x }
    }

    pub fn text_centered(&self, bold: bool, s: &str, cx: f32, y: f32, size: f32, spacing: f32, c: Color) {
        let w = self.measure(bold, s, size, spacing);
        self.text(bold, s, cx - w / 2.0, y, size, spacing, c);
    }

    pub fn crosshair(&self, w: f32, h: f32, aimed: bool, holding: bool) {
        let c = if aimed { ACCENT } else if holding { Color { r: 255, g: 210, b: 140, a: 230 } } else { Color { r: 255, g: 255, b: 255, a: 200 } };
        unsafe { ffi::DrawCircleV(Vector2 { x: w / 2.0, y: h / 2.0 }, 2.5, c) };
    }

    pub fn ring(&self, w: f32, h: f32, scan: f32, divergence: f32) {
        if scan < 0.05 {
            return;
        }
        let a = (scan * 255.0) as u8;
        let c = Color { a, ..ACCENT };
        unsafe {
            ffi::DrawRing(Vector2 { x: w / 2.0, y: h / 2.0 }, 22.0, 24.0, -90.0, -90.0 + 360.0 * divergence, 48, c);
            ffi::DrawRing(Vector2 { x: w / 2.0, y: h / 2.0 }, 22.0, 24.0, 0.0, 360.0, 48, Color { r: 255, g: 255, b: 255, a: (scan * 40.0) as u8 });
        }
        self.text_centered(true, &format!("{:.0}%", divergence * 100.0), w / 2.0, h / 2.0 + 30.0, 16.0, 1.0, c);
    }

    pub fn peel_bar(&self, w: f32, h: f32, p: f32) {
        let bw = 120.0;
        let x = w / 2.0 - bw / 2.0;
        let y = h / 2.0 + 56.0;
        unsafe {
            ffi::DrawRectangleV(Vector2 { x, y }, Vector2 { x: bw, y: 5.0 }, Color { r: 255, g: 255, b: 255, a: 50 });
            ffi::DrawRectangleV(Vector2 { x, y }, Vector2 { x: bw * p, y: 5.0 }, ACCENT);
        }
    }

    /// Бумажный стикер, наклеенный поверх мира (см. FX_label_sticker в чертеже).
    pub fn sticker(&self, text: &str, x: f32, y: f32, alpha: f32, tilt: f32, peel: f32) {
        let size = 17.0;
        let tw = self.measure(true, text, size, 1.0);
        let pad = 9.0;
        let a = (alpha * 255.0) as u8;
        unsafe {
            let rec = ffi::Rectangle { x, y, width: tw + pad * 2.0, height: size + pad };
            ffi::DrawRectanglePro(ffi::Rectangle { x: x + 3.0, y: y + 3.0, ..rec }, Vector2 { x: rec.width / 2.0, y: rec.height / 2.0 }, tilt, Color { r: 0, g: 0, b: 0, a: a / 3 });
            ffi::DrawRectanglePro(rec, Vector2 { x: rec.width / 2.0, y: rec.height / 2.0 }, tilt, Color { r: 244, g: 236, b: 205, a });
            if peel > 0.0 {
                // угол отклеивается
                let pw = rec.width * peel;
                ffi::DrawRectanglePro(ffi::Rectangle { x: x + rec.width / 2.0 - pw / 2.0, y, width: pw, height: rec.height }, Vector2 { x: pw / 2.0, y: rec.height / 2.0 }, tilt + 6.0 * peel, Color { r: 200, g: 190, b: 160, a });
            }
        }
        self.text(true, text, x - tw / 2.0, y - size / 2.0 - 1.0, size, 1.0, Color { r: 122, g: 36, b: 28, a });
    }

    pub fn subtitle(&self, w: f32, h: f32, who: &str, text: &str, voice: Voice) {
        let size = 24.0;
        let line = if who.is_empty() { text.to_string() } else { format!("{who}:  {text}") };
        let tw = self.measure(false, &line, size, 1.0);
        let x = w / 2.0 - tw / 2.0;
        let y = h - 90.0;
        unsafe {
            ffi::DrawRectangleRounded(ffi::Rectangle { x: x - 16.0, y: y - 8.0, width: tw + 32.0, height: size + 16.0 }, 0.25, 6, Color { r: 0, g: 0, b: 0, a: 150 });
        }
        let c = match voice {
            Voice::Radio => Color { r: 160, g: 220, b: 255, a: 255 },
            Voice::Mercer => Color { r: 255, g: 242, b: 220, a: 255 },
            Voice::System => Color { r: 220, g: 190, b: 120, a: 255 },
        };
        self.text(false, &line, x, y, size, 1.0, c);
    }

    /// Титр в фирменном стиле SocioCyberneering: Montserrat, широкая разрядка.
    pub fn title_card(&self, w: f32, h: f32, alpha: f32) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0) as u8;
        let white = Color { r: 235, g: 235, b: 235, a };
        self.text_centered(false, "S o c i o C y b e r n e e r i n g   I n c .", w / 2.0, h * 0.36, 18.0, 6.0, Color { r: 180, g: 180, b: 180, a });
        self.text_centered(true, "THE MAP IS NOT THE TERRITORY", w / 2.0, h * 0.44, 46.0, 8.0, white);
        self.text_centered(false, "Сцена 1.1 · «Доброе утро, Слой» · альфа", w / 2.0, h * 0.53, 20.0, 2.0, Color { r: 200, g: 170, b: 90, a });
    }
}
