//! Still pictures of a character: the gallery, badges and icons.

use cat_core::lang::Platform;
use cat_core::library::Look;
use cat_core::maths::frac;
use cat_core::pose::{Act, Animator, Pose};
use cat_core::rig::{CANVAS, RigFrame, Scene, build};
use cat_core::style::{Animal, Style};
use tiny_skia::{Pixmap, PixmapMut};

use crate::canvas::{Canvas, Ink, Shape, blank, shrunk};
use crate::effects::{self, Extras};
use crate::{cat, sticker};

/// The bones of a cat as it stands right now.
pub fn rig(a: &Animator, s: &Style) -> RigFrame {
    let spinner = if a.act == Act::Loading { frac(a.time * 1.1) } else { -1.0 };
    let scene =
        Scene { heading: a.heading + a.spin(), eyes: a.eyes(), spinner, time: a.time, shadow: 1.0, wind: a.wind };
    build(&a.pose, s, &scene)
}

/// Draws a live cat, with all of its extras, over the picture. (ox, oy) is the canvas point at the bottom left corner.
pub fn live(to: &mut PixmapMut<'_>, a: &Animator, s: &Style, scale: f32, (ox, oy): (f32, f32), x: &Extras<'_>) {
    let (f, picture, (w, h)) = (rig(a, s), s.animal == Animal::Picture, (to.width(), to.height()));
    let x = Extras { bones: x.bones && !picture, ..*x };
    let c = &mut Canvas::world(PixmapMut::from_bytes(to.data_mut(), w, h).expect("the same size"), scale, ox, oy);
    let behind = effects::behind(a);
    if behind {
        effects::draw(c, a, &f, s, &x);
    }
    if picture {
        sticker::draw(c, a, s);
    } else {
        cat::draw(&mut c.pixels(), &f, scale, ox, oy);
    }
    if !behind {
        effects::draw(c, a, &f, s, &x);
    }
}

/// How a still is taken.
#[derive(Clone, Copy, Debug)]
pub struct Shot<'a> {
    pub act: Act,
    pub t: f32,
    pub heading: f32,
    /// Pixels per unit.
    pub scale: f32,
    /// Left, bottom, width and height, in canvas units.
    pub crop: [f32; 4],
    pub shadow: f32,
    pub extras: Extras<'a>,
    pub tweak: Option<fn(&mut Pose)>,
}

impl Default for Shot<'_> {
    fn default() -> Self {
        Self {
            act: Act::Idle,
            t: 0.0,
            heading: -2.3,
            scale: 2.0,
            crop: [0.0, 0.0, CANVAS.x, CANVAS.y],
            shadow: 1.0,
            extras: Extras::default(),
            tweak: None,
        }
    }
}

impl Shot<'_> {
    pub fn take(&self, s: &Style) -> Pixmap {
        let [x, y, w, h] = self.crop;
        let mut out = blank((w * self.scale + 1e-3) as u32, (h * self.scale + 1e-3) as u32);
        if s.animal == Animal::Picture {
            let img = sticker::image(s, (120.0 * self.scale) as u32);
            let mut c = Canvas::world(out.as_mut(), self.scale, x, y);
            c.picture(img.as_ref().as_ref(), 60.0, 46.0, 120.0, 120.0);
            return out;
        }
        let mut a = Animator::new(1);
        a.heading = self.heading;
        match self.act {
            Act::Walk => a.gait = 1.6,
            Act::Run => a.gait = 2.6,
            _ => {}
        }
        a.play(self.act, false);
        a.seek(self.t);
        let mut pose = a.pose;
        if let Some(tweak) = self.tweak {
            tweak(&mut pose);
        }
        let spinner = if self.act == Act::Loading { frac(self.t) } else { -1.0 };
        let heading = self.heading + a.spin();
        let scene = Scene { heading, eyes: a.eyes(), spinner, time: self.t, shadow: self.shadow, wind: a.wind };
        let f = build(&pose, s, &scene);
        cat::draw(&mut out.as_mut(), &f, self.scale, x, y);
        effects::draw(&mut Canvas::world(out.as_mut(), self.scale, x, y), &a, &f, s, &self.extras);
        out
    }
}

/// A square picture for the gallery and the tiles.
pub fn thumb(s: &Style, px: u32) -> Pixmap {
    let picture = s.animal == Animal::Picture;
    let crop = if picture { [52.0, 40.0, 136.0, 136.0] } else { [52.0, 38.0, 142.0, 142.0] };
    Shot { heading: -2.2, scale: px as f32 / crop[2], crop, ..Shot::default() }.take(s)
}

fn face(p: &mut Pose) {
    (p.head_pitch, p.head_roll, p.eye_open, p.ear_back) = (0.3, 0.1, 1.0, 0.0);
}
fn face_alone(p: &mut Pose) {
    face(p);
    (p.tail_side, p.tail_up) = (0.0, 0.0);
}
/// The upper part of the character on a square, seen from the front.
fn portrait(s: &Style, px: u32, side: f32, bottom: f32, heading: f32, tweak: fn(&mut Pose)) -> Pixmap {
    let crop = [120.0 - side / 2.0, bottom, side, side];
    let shot = Shot { act: Act::Sit, heading, crop, shadow: 0.0, tweak: Some(tweak), ..Shot::default() };
    // Drawn larger and made smaller again, because small icons need smoother edges than the shader gives.
    let k = if px < 64 { 3 } else { 1 };
    let big = Shot { scale: (px * k) as f32 / side, ..shot }.take(s);
    shrunk(big.as_ref(), px, px)
}

/// Just the head, for the corner of the taskbar and the menu bar.
pub fn head(s: &Style, px: u32) -> Pixmap {
    if s.animal == Animal::Picture {
        return shrunk(sticker::image(s, 360).as_ref().as_ref(), px, px);
    }
    portrait(s, px, if s.animal == Animal::Bunny { 106.0 } else { 78.0 }, 92.0, -1.75, face)
}

/// The head in a round badge. Its middle is the picture's middle, so text beside it lines up.
pub fn badge(s: &Style, px: u32, look: Look) -> Pixmap {
    let (mut out, r) = (blank(px, px), px as f32);
    let round = Shape::circle(r / 2.0, r / 2.0, r / 2.0);
    Canvas::new(out.as_mut()).fill(&round, Ink::hex(if look == Look::Yarn { "D9566D" } else { "F3CB57" }));
    if s.animal == Animal::Picture {
        sticker::put(out.as_mut(), s, r * 0.12, r * 0.12, r * 0.76);
        return out;
    }
    let (side, bottom) = if s.animal == Animal::Bunny { (124.0, 78.0) } else { (96.0, 74.0) };
    let cat = portrait(s, px, side, bottom, -1.75, face_alone);
    Canvas::new(out.as_mut()).inside(&round, |c| c.picture(cat.as_ref(), 0.0, 0.0, r, r));
    out
}

/// The app's icon. Icons on a Mac keep some space around them and have a shadow.
pub fn app_icon(s: &Style, px: u32, look: Look, platform: Platform) -> Pixmap {
    let (mut out, whole) = (blank(px, px), px as f32);
    let k = whole / 1024.0;
    let (m, r) = match platform {
        Platform::Mac => (100.0 * k, 186.0 * k),
        Platform::Windows => (whole * 0.02, whole * 0.96 * 0.225),
    };
    let w = whole - 2.0 * m;
    let shape = Shape::rounded(m, m, w, w, r);
    let mut c = Canvas::new(out.as_mut());
    if platform == Platform::Mac {
        for i in 0..12u8 {
            let grow = (f32::from(i) - 4.0) * 3.0 * k;
            let soft = Shape::rounded(m - grow, m - grow + 10.0 * k, w + 2.0 * grow, w + 2.0 * grow, r + grow);
            c.fill(&soft, Ink::BLACK.fade(0.035));
        }
    }
    let (top, low) = if look == Look::Yarn { ("DE5F76", "A92C46") } else { ("F3CB57", "DDA526") };
    c.blend(&shape, ((0.0, m), Ink::hex(top)), ((0.0, m + w), Ink::hex(low)));
    if s.animal == Animal::Picture {
        sticker::put(out.as_mut(), s, m + w * 0.13, m + w * 0.13, w * 0.74);
        return out;
    }
    let side = if s.animal == Animal::Bunny { 132.0 } else { 95.0 };
    let cat = portrait(s, w.round() as u32, side, 80.0, -1.85, face_alone);
    c.inside(&shape, |c| c.picture(cat.as_ref(), m, m, w, w));
    out
}

/// A Windows .ico file with the usual sizes.
pub fn ico(s: &Style, look: Look) -> Vec<u8> {
    let parts = [16u32, 20, 24, 32, 40, 48, 64, 128, 256].map(|n| {
        let big = app_icon(s, n * 4, look, Platform::Windows);
        (n, shrunk(big.as_ref(), n, n).encode_png().expect("writing to memory"))
    });
    let mut out: Vec<u8> = [0u16, 1, parts.len() as u16].iter().flat_map(|x| x.to_le_bytes()).collect();
    let mut at = out.len() + 16 * parts.len();
    for (n, png) in &parts {
        // 256 is written as 0.
        out.extend([*n as u8, *n as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((png.len() as u32).to_le_bytes());
        out.extend((at as u32).to_le_bytes());
        at += png.len();
    }
    parts.into_iter().for_each(|(_, png)| out.extend(png));
    out
}
