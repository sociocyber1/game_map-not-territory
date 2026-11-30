//! Сюжет сцены 1.1: ярлыки Сигнета, реплики, флаги, триггеры.

use std::collections::{HashSet, VecDeque};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    NonExistent,
    UndefinedObject,
    FalseWall,
    Heavy,
}

impl Tag {
    pub fn sticker(self) -> &'static str {
        match self {
            Tag::NonExistent => "[ НЕ СУЩЕСТВУЕТ ]",
            Tag::UndefinedObject => "[ UNDEFINED OBJECT ]",
            Tag::FalseWall => "[ СТЕНА ]",
            Tag::Heavy => "[ ТЯЖЁЛОЕ ]",
        }
    }
    pub fn parse(s: &str) -> Option<Tag> {
        match s {
            "NonExistent" => Some(Tag::NonExistent),
            "UndefinedObject" => Some(Tag::UndefinedObject),
            "FalseWall" => Some(Tag::FalseWall),
            "Heavy" => Some(Tag::Heavy),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Voice {
    Mercer,
    Radio,
    System,
}

pub struct Line {
    pub who: &'static str,
    pub voice: Voice,
    pub text: &'static str,
    pub secs: f32,
}

macro_rules! l {
    ($who:expr, $voice:ident, $text:expr, $secs:expr) => {
        Line { who: $who, voice: Voice::$voice, text: $text, secs: $secs }
    };
}

pub fn node(name: &str) -> &'static [Line] {

    match name {
        "wake" => &[
            l!("Мерсер", Mercer, "Гроза. Хоть что-то настоящее.", 3.2),
        ],
        "irina_intro" => &[
            l!("Ирина", Radio, "Алекс. Они переиндексировали твой район ночью.", 4.0),
            l!("Ирина", Radio, "Выход на лестницу теперь «не существует».", 3.6),
            l!("Ирина", Radio, "Физически — он там. Сними ярлык и выбирайся.", 4.0),
        ],
        "scan_first" => &[
            l!("Мерсер", Mercer, "Вот и первый слой. Смотрим глубже.", 3.2),
            l!("Мерсер", Mercer, "Ты видишь это?", 2.2),
            l!("Мерсер", Mercer, "Слои. Между словом и тем, что оно означает.", 3.6),
            l!("Мерсер", Mercer, "Вопрос: сколько таких слоёв — у тебя? Не у меня. У тебя.", 4.6),
            l!("Мерсер", Mercer, "Я — персонаж в игре. Мои слои — это код. А твои?", 4.6),
        ],
        "street" => &[
            l!("Мерсер", Mercer, "Они обходят то, чего нет. И врезаются в то, что есть.", 4.2),
        ],
        "sd" => &[
            l!("Мерсер", Mercer, "Вчера тебя здесь не было.", 2.8),
            l!("Мерсер", Mercer, "Ладно. Разберёмся.", 2.2),
        ],
        "crate" => &[
            l!("Мерсер", Mercer, "«Тяжёлое». Килограмма четыре.", 3.0),
            l!("Мерсер", Mercer, "Это слово. Не вещь.", 2.6),
        ],
        "hint" => &[l!("Ирина", Radio, "Алекс. Дверь.", 2.2)],
        "door" => &[
            l!("Мерсер", Mercer, "Уходи.", 1.6),
            l!("Ирина", Radio, "Ты справился. Теперь вниз, к каналу.", 3.4),
        ],
        "end" => &[l!("", System, "Конец сцены 1.1 — дальше 1.1A «Лестница». Спасибо, что играете в альфу.", 7.0)],
        _ => &[],
    }
}

pub struct Dialogue {
    queue: VecDeque<&'static Line>,
    pub current: Option<&'static Line>,
    timer: f32,
    gap: f32,
    pub started_radio: bool,
}

impl Dialogue {
    pub fn new() -> Self {
        Dialogue { queue: VecDeque::new(), current: None, timer: 0.0, gap: 0.0, started_radio: false }
    }
    pub fn say(&mut self, name: &str) {
        self.queue.extend(node(name).iter());
    }
    pub fn busy(&self) -> bool {
        self.current.is_some() || !self.queue.is_empty()
    }
    /// Возвращает реплику, которая только что началась.
    pub fn update(&mut self, dt: f32) -> Option<&'static Line> {
        if self.current.is_some() {
            self.timer -= dt;
            if self.timer <= 0.0 {
                self.current = None;
                self.gap = 0.4;
            }
            return None;
        }
        if self.gap > 0.0 {
            self.gap -= dt;
            return None;
        }
        let l = self.queue.pop_front()?;
        self.current = Some(l);
        self.timer = l.secs;
        Some(l)
    }
}

#[derive(Default)]
pub struct Flags(pub HashSet<&'static str>);

impl Flags {
    pub fn raise(&mut self, f: &'static str) -> bool {
        self.0.insert(f)
    }
    pub fn has(&self, f: &str) -> bool {
        self.0.contains(f)
    }
}
