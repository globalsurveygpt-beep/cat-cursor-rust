//! Everything that makes one character look different from another, and the built-in ones.

use serde_json::{Map, Value};

use crate::lang::Languages;
use crate::maths::V4;
use crate::named::named;
use crate::rng::Rng;

// The order matters: the shader knows animals and patterns by number, and styles.json knows patterns by number.
named! { Animal { Cat = "cat", Fox = "fox", Bunny = "bunny", Bear = "bear", Dog = "dog", Picture = "picture" } }
named! {
    Pattern {
        Solid = "solid", Tabby = "tabby", Tuxedo = "tuxedo", Patches = "patches", Points = "points", Spots = "spots",
        Suit = "suit", Hood = "hood",
    }
}
named! { Accessory { None = "none", Collar = "collar", Bow = "bow", Santa = "santa", Cape = "cape" } }
named! {
    /// What a superhero leaves behind.
    Power {
        None = "none", Lightning = "lightning", Fire = "fire", Ice = "ice", Quake = "quake", Shadow = "shadow",
        Stars = "stars",
    }
}

impl Animal {
    /// What it says. Saved in English, translated when shown.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Cat => "MEOW!",
            Self::Fox => "YIP!",
            Self::Bunny => "SQUEAK!",
            Self::Bear => "ROAR!",
            Self::Dog => "WOOF!",
            Self::Picture => "HEY!",
        }
    }
}

/// The words that are translated, with the name of their text. Anything else was typed by somebody.
const WORDS: [(&str, &str); 13] = [
    ("MEOW!", "word.meow"),
    ("YIP!", "word.yip"),
    ("SQUEAK!", "word.squeak"),
    ("ROAR!", "word.roar"),
    ("WOOF!", "word.woof"),
    ("HEY!", "word.hey"),
    ("RIBBIT!", "word.ribbit"),
    ("ZAP!", "word.zap"),
    ("FWOOSH!", "word.fwoosh"),
    ("BRRR!", "word.brrr"),
    ("BOOM!", "word.boom"),
    ("POOF!", "word.poof"),
    ("TA-DA!", "word.tada"),
];

/// Colours are "RRGGBB".
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub id: String,
    pub name: String,
    pub animal: Animal,
    pub pattern: Pattern,
    pub fur: String,
    pub fur2: String,
    pub eye: String,
    pub pupil: String,
    pub pupil_size: f32,
    pub eye_size: f32,
    pub outline: String,
    pub outline_width: f32,
    pub inner: String,
    pub nose: bool,
    pub accent: String,
    pub accessory: Accessory,
    pub accessory_color: String,
    pub chub: f32,
    pub head: f32,
    pub ears: f32,
    pub tail: f32,
    pub fluff: f32,
    pub word: String,
    pub emoji: String,
    pub image_file: Option<String>,
    pub hero: Power,
}

impl Default for Style {
    /// Midnight, the first built-in style.
    fn default() -> Self {
        Self {
            id: "midnight".into(),
            name: "Midnight".into(),
            animal: Animal::Cat,
            pattern: Pattern::Solid,
            fur: "050505".into(),
            fur2: "2A2A2A".into(),
            eye: "E5B437".into(),
            pupil: "050505".into(),
            pupil_size: 0.68,
            eye_size: 1.0,
            outline: "FAFAF7".into(),
            outline_width: 1.0,
            inner: "161616".into(),
            nose: false,
            accent: "E5B437".into(),
            accessory: Accessory::None,
            accessory_color: "D8392F".into(),
            chub: 1.0,
            head: 1.0,
            ears: 1.0,
            tail: 1.0,
            fluff: 1.0,
            word: "MEOW!".into(),
            emoji: "🐸".into(),
            image_file: None,
            hero: Power::None,
        }
    }
}

macro_rules! style {
    ($id:literal, $name:literal $(, $field:ident = $value:expr)* $(,)?) => {
        Style { id: $id.into(), name: $name.into(), $($field: $value.into(),)* ..Style::default() }
    };
}

/// The characters that come with the app.
#[rustfmt::skip]
pub fn builtins() -> Vec<Style> {
    use {Accessory::*, Animal::*, Pattern::*};
    vec![
        Style::default(),
        style!("marmalade", "Marmalade", pattern = Tabby, fur = "F08C2E", fur2 = "B9531A", eye = "FFFFFF", pupil = "1A1210", pupil_size = 0.84f32, inner = "F6B07A"),
        style!("tuxedo", "Tuxedo", pattern = Tuxedo, fur = "17181C", fur2 = "FBFAF6", eye = "8CCB5E", pupil = "0B0B0B", pupil_size = 0.7f32, outline = "D9DCE3", inner = "E9A7A7", nose = true, accessory = Bow),
        style!("calico", "Calico", pattern = Patches, fur = "FBF5EA", fur2 = "E58A3A", eye = "5B9E6B", pupil = "171310", pupil_size = 0.74f32, outline = "C9BBA6", inner = "F2B6AC", nose = true),
        style!("siamese", "Siamese", pattern = Points, fur = "EFE2CC", fur2 = "4A382F", eye = "6FB6E8", pupil = "14202B", pupil_size = 0.62f32, inner = "6B5145"),
        style!("smoke", "Smoke", pattern = Tabby, fur = "8E97A3", fur2 = "59626F", eye = "F2D24B", pupil = "15181C", pupil_size = 0.66f32, inner = "C8A3A6", nose = true, accessory = Collar, chub = 1.1f32),
        style!("fox", "Fox", animal = Fox, pattern = Tuxedo, fur = "E2642B", fur2 = "FFF6EA", eye = "2A1712", pupil = "1A0E0A", pupil_size = 0.9f32, eye_size = 0.85f32, inner = "3A2019", nose = true, ears = 1.05f32, tail = 1.05f32, fluff = 2.6f32, word = "YIP!"),
        style!("bunny", "Bunny", animal = Bunny, fur = "FFF9F3", fur2 = "F3DCD3", eye = "3A2B2B", pupil = "241919", pupil_size = 0.9f32, outline = "D9C6BF", inner = "F6B8BE", nose = true, accent = "F08CA0", word = "SQUEAK!"),
        style!("bear", "Bear", animal = Bear, fur = "8A5A3A", fur2 = "D9B48C", eye = "20130C", pupil = "160C07", pupil_size = 0.9f32, eye_size = 0.8f32, inner = "D9B48C", nose = true, chub = 1.18f32, word = "ROAR!"),
        style!("puppy", "Puppy", animal = Dog, pattern = Patches, fur = "FFF4E2", fur2 = "A86A3D", eye = "2A1B12", pupil = "1B110B", pupil_size = 0.9f32, outline = "CDB79C", inner = "A86A3D", nose = true, accessory = Collar, accessory_color = "3E8EDE", word = "WOOF!"),
        style!("santa", "Santa Paws", accessory = Santa),
        style!("frog", "Emoji", animal = Picture, word = "RIBBIT!"),
        // Heroes: fur2 is the suit, accessory_color the cape and boots, accent the power.
        style!("voltpaw", "Voltpaw", pattern = Hood, fur = "FFD9A0", fur2 = "4B2A9B", eye = "FFFFFF", pupil = "1B1036", pupil_size = 0.72f32, inner = "FFC83D", nose = true, accent = "27C4F5", accessory = Cape, accessory_color = "FFC21F", word = "ZAP!", hero = Power::Lightning),
        style!("emberfox", "Emberfox", animal = Fox, pattern = Suit, fur = "E2642B", fur2 = "2C2A33", eye = "FFFFFF", pupil = "1A0E0A", pupil_size = 0.75f32, eye_size = 0.95f32, inner = "3A2019", nose = true, accent = "FF7A1A", accessory = Cape, accessory_color = "E8352B", ears = 1.05f32, tail = 1.05f32, fluff = 2.6f32, word = "FWOOSH!", hero = Power::Fire),
        style!("frostbun", "Frostbun", animal = Bunny, pattern = Suit, fur = "FFFFFF", fur2 = "3D8FD1", eye = "FFFFFF", pupil = "123A5E", pupil_size = 0.78f32, outline = "D3E6F2", inner = "A9DCF5", nose = true, accent = "5BC4F0", accessory = Cape, accessory_color = "BFEAFB", word = "BRRR!", hero = Power::Ice),
        style!("bouldor", "Bouldor", animal = Bear, pattern = Suit, fur = "A8704A", fur2 = "1F8A63", eye = "FFFFFF", pupil = "160C07", pupil_size = 0.75f32, eye_size = 0.9f32, inner = "D9B48C", nose = true, accent = "E0A03A", accessory = Cape, accessory_color = "E8702A", chub = 1.24f32, word = "BOOM!", hero = Power::Quake),
        style!("duskclaw", "Duskclaw", pattern = Hood, fur = "8D8797", fur2 = "1E1B2B", eye = "7CF0B4", pupil = "10131A", pupil_size = 0.5f32, inner = "4A3F6B", accent = "7A4FE0", accessory = Cape, accessory_color = "5038B0", word = "POOF!", hero = Power::Shadow),
        style!("novahound", "Novahound", animal = Dog, pattern = Suit, fur = "FFF4E2", fur2 = "0F8B8D", eye = "FFFFFF", pupil = "1B110B", pupil_size = 0.78f32, outline = "CDB79C", inner = "A86A3D", nose = true, accent = "FFC933", accessory = Cape, accessory_color = "F0569A", word = "TA-DA!", hero = Power::Stars),
    ]
}

impl Style {
    /// What people read. A style is saved with its English words, and words somebody typed are never translated.
    pub fn title<'a>(&'a self, builtins: &[Style], lang: &'a Languages) -> &'a str {
        if builtins.iter().any(|b| b.id == self.id && b.name == self.name) {
            lang.get(&format!("style.{}", self.id)).unwrap_or(&self.name)
        } else {
            &self.name
        }
    }
    pub fn says<'a>(&'a self, lang: &'a Languages) -> &'a str {
        let known = WORDS.iter().find(|(word, _)| *word == self.word);
        known.and_then(|(_, key)| lang.get(key)).unwrap_or(&self.word)
    }

    /// The form both old apps read and wrote.
    pub fn to_json(&self) -> Value {
        let mut m = Map::new();
        let mut put = |k: &str, v: Value| m.insert(k.into(), v);
        put("id", self.id.as_str().into());
        put("name", self.name.as_str().into());
        put("animal", self.animal.name().into());
        put("pattern", (self.pattern as i32).into());
        put("fur", self.fur.as_str().into());
        put("fur2", self.fur2.as_str().into());
        put("eye", self.eye.as_str().into());
        put("pupil", self.pupil.as_str().into());
        put("pupilSize", self.pupil_size.into());
        put("eyeSize", self.eye_size.into());
        put("outline", self.outline.as_str().into());
        put("outlineWidth", self.outline_width.into());
        put("inner", self.inner.as_str().into());
        put("nose", self.nose.into());
        put("accent", self.accent.as_str().into());
        put("accessory", self.accessory.name().into());
        put("accessoryColor", self.accessory_color.as_str().into());
        put("chub", self.chub.into());
        put("head", self.head.into());
        put("ears", self.ears.into());
        put("tail", self.tail.into());
        put("fluff", self.fluff.into());
        put("word", self.word.as_str().into());
        put("emoji", self.emoji.as_str().into());
        if let Some(f) = &self.image_file {
            put("imageFile", f.as_str().into());
        }
        if self.hero != Power::None {
            put("hero", self.hero.name().into());
        }
        Value::Object(m)
    }

    /// Reads a saved style. What is missing or makes no sense keeps its usual value, so one bad entry,
    /// or one from a newer version, never costs anybody their other styles. `None` if it is no style at all.
    pub fn from_json(v: &Value, rng: &mut Rng) -> Option<Self> {
        let o = v.as_object()?;
        let mut s = Self { id: rng.uuid(), ..Self::default() };
        let text = |k: &str, to: &mut String| {
            if let Some(x) = o.get(k).and_then(Value::as_str) {
                *to = x.into();
            }
        };
        let number = |k: &str, to: &mut f32| {
            if let Some(x) = o.get(k).and_then(Value::as_f64).map(|x| x as f32).filter(|x| x.is_finite()) {
                *to = x;
            }
        };
        let name = |k: &str| o.get(k).and_then(Value::as_str);
        text("id", &mut s.id);
        text("name", &mut s.name);
        s.animal = name("animal").and_then(Animal::from_name).unwrap_or(s.animal);
        let pattern = o.get("pattern").and_then(Value::as_u64).and_then(|i| Pattern::ALL.get(i as usize));
        s.pattern = pattern.copied().unwrap_or(s.pattern);
        text("fur", &mut s.fur);
        text("fur2", &mut s.fur2);
        text("eye", &mut s.eye);
        text("pupil", &mut s.pupil);
        number("pupilSize", &mut s.pupil_size);
        number("eyeSize", &mut s.eye_size);
        text("outline", &mut s.outline);
        number("outlineWidth", &mut s.outline_width);
        text("inner", &mut s.inner);
        s.nose = o.get("nose").and_then(Value::as_bool).unwrap_or(s.nose);
        text("accent", &mut s.accent);
        s.accessory = name("accessory").and_then(Accessory::from_name).unwrap_or(s.accessory);
        text("accessoryColor", &mut s.accessory_color);
        number("chub", &mut s.chub);
        number("head", &mut s.head);
        number("ears", &mut s.ears);
        number("tail", &mut s.tail);
        number("fluff", &mut s.fluff);
        text("word", &mut s.word);
        text("emoji", &mut s.emoji);
        s.image_file = name("imageFile").map(Into::into);
        s.hero = name("hero").and_then(Power::from_name).unwrap_or(s.hero);
        Some(s)
    }

    /// A character nobody has seen before.
    pub fn surprise(rng: &mut Rng, lang: &Languages) -> Self {
        let names = lang.text("surprise.names");
        let names: Vec<_> = names.split([',', '，', '、']).map(str::trim).filter(|n| !n.is_empty()).collect();
        let name = if names.is_empty() { "Biscuit" } else { rng.pick(&names) };
        // Three times as many cats as anything else.
        use Animal::*;
        let animal = rng.pick(&[Cat, Cat, Cat, Fox, Bunny, Bear, Dog]);
        let (h, dark) = (rng.unit(), rng.coin());
        let eye = hsb(h + 0.5, 0.65, 0.95);
        let fur = {
            let s = rng.range(0.15, 0.7);
            hsb(h, s, if dark { rng.range(0.1, 0.35) } else { rng.range(0.75, 1.0) })
        };
        let fur2 = {
            let (h, s) = (h + rng.range(-0.08, 0.08), rng.range(0.2, 0.7));
            hsb(h, s, if dark { rng.range(0.6, 1.0) } else { rng.range(0.3, 0.6) })
        };
        let mut size = |a, b| rng.range(a, b) as f32;
        Self {
            pupil_size: size(0.6, 0.85),
            chub: size(0.88, 1.22),
            head: size(0.9, 1.15),
            ears: size(0.8, 1.25),
            tail: size(0.7, 1.2),
            fluff: if animal == Fox { 2.4 } else { size(0.9, 1.9) },
            id: rng.uuid(),
            name: name.into(),
            word: animal.word().into(),
            // Suits are for heroes.
            pattern: rng.pick(&Pattern::ALL[..6]),
            nose: rng.coin(),
            accessory: rng.pick(Accessory::ALL),
            accessory_color: hsb(h + 0.35, 0.75, 0.85),
            inner: hsb(0.98, 0.3, 0.92),
            pupil: "101010".into(),
            accent: eye.clone(),
            animal,
            fur,
            fur2,
            eye,
            ..Self::default()
        }
    }
}

/// Hue, saturation and brightness from 0 to 1. The hue wraps around.
pub fn hsb(h: f64, s: f64, b: f64) -> String {
    let h = (h - h.floor()) * 6.0;
    let part = |n: f64| {
        let k = (n + h) % 6.0;
        ((b - b * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0).round() as u8
    };
    format!("{:02X}{:02X}{:02X}", part(5.0), part(3.0), part(1.0))
}

/// Red, green and blue from "RRGGBB". Anything unreadable is black.
pub fn rgb(hex: &str) -> [u8; 3] {
    let v = u32::from_str_radix(hex, 16).unwrap_or(0);
    [(v >> 16) as u8, (v >> 8) as u8, v as u8]
}

/// The same from 0 to 1, for the shader.
pub fn rgba(hex: &str) -> V4 {
    let [r, g, b] = rgb(hex).map(|c| f32::from(c) / 255.0);
    V4::new(r, g, b, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lang::Platform;
    use serde_json::json;

    #[test]
    fn styles_survive_saving() {
        let (mut r, lang) = (Rng::new(5), Languages::new(Platform::Windows));
        let made: Vec<_> = (0..200).map(|_| Style::surprise(&mut r, &lang)).collect();
        for s in builtins().into_iter().chain(made) {
            let text = s.to_json().to_string();
            let back = Style::from_json(&serde_json::from_str(&text).unwrap(), &mut r).unwrap();
            assert_eq!(back, s, "{text}");
        }
    }

    #[test]
    fn opens_a_style_made_on_a_mac() {
        let v = json!({"id": "X", "name": "From a Mac", "animal": "fox", "pattern": 7, "accessory": "cape",
            "fluff": 2.4000000953674316, "nose": true, "emoji": "🐸", "hero": "fire"});
        let s = Style::from_json(&v, &mut Rng::new(1)).unwrap();
        assert_eq!(
            (s.animal, s.pattern, s.accessory, s.hero),
            (Animal::Fox, Pattern::Hood, Accessory::Cape, Power::Fire)
        );
        assert!(s.nose && s.fluff == 2.4 && s.id == "X");
    }

    /// The C# app forgot every style when one of them had an accessory it did not know.
    #[test]
    fn one_strange_value_does_not_spoil_a_style() {
        let v = json!({"id": "X", "name": "Later", "accessory": "jetpack", "pattern": 99, "chub": "wide", "fur": "112233", "tail": 1e300});
        let s = Style::from_json(&v, &mut Rng::new(1)).unwrap();
        assert_eq!(s, Style { id: "X".into(), name: "Later".into(), fur: "112233".into(), ..Style::default() });
        assert_eq!(Style::from_json(&json!([1]), &mut Rng::new(1)), None);
    }

    #[test]
    fn colours() {
        assert_eq!(
            [hsb(0.0, 1.0, 1.0), hsb(1.0 / 3.0, 1.0, 1.0), hsb(-1.0 / 3.0, 1.0, 1.0)],
            ["FF0000", "00FF00", "0000FF"]
        );
        assert_eq!(hsb(0.7, 0.0, 0.5), "808080");
        assert_eq!((rgb("E5B437"), rgb("nonsense")), ([0xE5, 0xB4, 0x37], [0, 0, 0]));
    }
}
