//! The colours of the two designs, and the kinds of text.

use cat_core::library::Look;
use cat_core::style::rgb;
use egui::{Color32, FontFamily, FontId};

/// Text on light ground.
pub const DARK: Color32 = Color32::from_rgb(0x11, 0x11, 0x11);
/// The ring around whatever the keyboard is on.
pub const RING: Color32 = Color32::from_rgb(0x1D, 0x1D, 0x1F);

pub fn hex(h: &str) -> Color32 {
    let [r, g, b] = rgb(h);
    Color32::from_rgb(r, g, b)
}
/// Black, but only so much of it.
pub fn shade(a: f32) -> Color32 {
    Color32::from_black_alpha((a * 255.0).round() as u8)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    Semi,
    Bold,
    /// For what the cat says.
    Black,
}

impl Weight {
    pub const ALL: [Self; 4] = [Self::Regular, Self::Semi, Self::Bold, Self::Black];
    pub const fn name(self) -> &'static str {
        match self {
            Self::Regular => "regular",
            Self::Semi => "semi",
            Self::Bold => "bold",
            Self::Black => "black",
        }
    }
    pub const fn wght(self) -> f32 {
        match self {
            Self::Regular => 400.0,
            Self::Semi => 600.0,
            Self::Bold => 700.0,
            Self::Black => 900.0,
        }
    }
}

/// How the settings look at the moment.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    pub look: Look,
    /// The language. Chinese and Japanese share characters but not shapes.
    pub code: String,
}

impl Skin {
    fn pick(&self, yarn: &str, parts: &str) -> Color32 {
        hex(if self.look == Look::Yarn { yarn } else { parts })
    }
    pub fn accent(&self) -> Color32 {
        hex(self.look.accent())
    }
    /// Behind the cards.
    pub fn page(&self) -> Color32 {
        self.pick("EDC5C3", "F1E0B2")
    }
    pub fn card(&self) -> Color32 {
        self.pick("FBF1E6", "FFFAEC")
    }
    /// On a card.
    pub fn tile(&self) -> Color32 {
        self.pick("FFFFFF", "F7EBC8")
    }
    /// Quiet text on the page.
    pub fn soft(&self) -> Color32 {
        self.pick("7B4349", "6E5A2B")
    }
    /// On top of the accent.
    pub fn ink(&self) -> Color32 {
        self.pick("FFFFFF", "111111")
    }
    pub fn font(&self, weight: Weight, size: f32) -> FontId {
        font(&self.code, weight, size)
    }
}

/// The fonts are named after a weight and a language. `fonts` knows what to do with that.
pub fn font(code: &str, weight: Weight, size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(format!("{} {code}", weight.name()).into()))
}
