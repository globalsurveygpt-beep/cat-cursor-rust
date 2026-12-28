//! What the cat on the screen does. This part is the same everywhere: each system only brings the mouse and the windows.

use cat_art::canvas::{self, Canvas};
use cat_art::effects::{self, Extras};
use cat_art::{Pixmap, sheets, sticker, still};
use cat_core::follower::{Follower, MouseSample};
use cat_core::maths::V2;
use cat_core::pose::Act;
use cat_core::powers::{Powers, Spark};
use cat_core::rig::{CANVAS, ORIGIN, RigFrame};
use cat_core::style::Animal;
use cat_gpu::{Area, View};

use crate::model::{Wish, seed};

pub struct Cat {
    pub wish: Wish,
    pub follower: Follower,
    powers: Powers,
    /// From 0 to 1. It steps aside while somebody types.
    pub fade: f64,
    pub typing: bool,
    moving: bool,
    /// The extras are drawn here, and then handed to the graphics card.
    page: Option<Pixmap>,
}

/// How often it is worth drawing the cat anew.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pace {
    Asleep,
    Quiet,
    Lively,
}

/// Things about the computer that the mouse doesn't tell.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    /// Something covers the whole screen, such as a game.
    pub away: bool,
    /// Clicks in the current program can't be seen by us.
    pub deaf: bool,
}

/// Where the cat's picture is.
pub struct Place {
    /// The upper left corner, in pixels, y down. The follower's 0 is 0 here too.
    pub left: i32,
    pub top: i32,
    pub view: View,
}

/// Everything that one picture of the cat is made of.
pub struct Picture<'a> {
    /// Missing if the character is a picture or an emoji.
    pub rig: Option<&'a RigFrame>,
    /// Drawn on the processor: the extras, or a whole picture character.
    pub extras: Option<&'a Pixmap>,
    pub extras_behind: bool,
}

impl Cat {
    pub fn new(wish: Wish) -> Self {
        let (follower, powers) = (Follower::new(seed()), Powers::new(seed()));
        Self { wish, follower, powers, fade: 1.0, typing: false, moving: false, page: None }
    }
    pub fn wish(&mut self, w: Wish) {
        if w.style.id != self.wish.style.id || w.style.hero != self.wish.style.hero {
            self.powers.clear();
        }
        self.wish = w;
    }
    /// The world has changed its size. Points are the same on every screen of a Mac.
    #[cfg(windows)]
    pub fn forget_trail(&mut self) {
        self.powers.clear();
    }

    /// Returns the move that has just begun, if it comes with a sound.
    pub fn step(&mut self, dt: f64, mouse: &MouseSample, around: Around) -> Option<Act> {
        let (f, set) = (&mut self.follower, &self.wish.set);
        if mouse.typed && !around.deaf && set.hide_typing && f.idle > 0.3 {
            self.typing = true;
        }
        let was = f.pos;
        (f.size, f.allow_sleep, f.toy) = (set.size / 100.0, set.naps, set.toy);
        f.step(dt, mouse);
        self.moving = f.pos.distance(was) >= 0.05;
        if f.idle < 0.05 || around.deaf || f.calm > 30.0 && f.anim.act == Act::Play {
            // Long over: come back and play.
            self.typing = false;
        }
        let hidden = self.typing || around.away;
        self.fade += (if hidden { 0.0 } else { 1.0 } - self.fade) * (1.0 - (-10.0 * dt).exp());
        self.powers.step(dt, &self.wish.style, &sheets::hero_frame(f, &self.wish.style, f.size, self.fade < 0.5));
        f.cue
    }
    /// Napping costs next to nothing: the fewer things happen, the longer the next picture may wait.
    pub fn pace(&self) -> Pace {
        let (f, act) = (&self.follower, self.follower.anim.act);
        if act == Act::Sleep && f.idle > 45.0 || self.fade < 0.01 {
            Pace::Asleep
        } else if f.idle > 1.5 && !self.moving && act != Act::Play && self.powers.is_empty() {
            Pace::Quiet
        } else {
            Pace::Lively
        }
    }

    /// What a hero leaves behind.
    pub fn trail(&self) -> Vec<Spark> {
        self.powers.sparks(&self.wish.style, self.follower.size)
    }
    /// `s`: pixels per unit on this screen.
    pub fn place(&self, s: f64) -> Place {
        let (f, z) = (&self.follower, s * self.follower.size * self.follower.shrink);
        let (x, y) = (f.pos.x * s - f64::from(ORIGIN.x) * z, -f.pos.y * s + f64::from(ORIGIN.y) * z);
        let (left, bottom) = (x.floor(), y.ceil());
        // The picture keeps its size while the cat makes itself small.
        let room = |n: f32| (f64::from(n) * s * f.size.max(z / s)).ceil() as i32 + 2;
        let (w, h) = (room(CANVAS.x), room(CANVAS.y));
        let at = V2::new(((left - x) / z) as f32, ((y - bottom) / z) as f32);
        Place {
            left: left as i32,
            top: bottom as i32 - h,
            view: View { area: Area::new(0, 0, w, h), scale: z as f32, at },
        }
    }
    pub fn rig(&self) -> RigFrame {
        still::rig(&self.follower.anim, &self.wish.style)
    }
    pub fn picture<'a>(&'a mut self, rig: &'a RigFrame, view: &View) -> Picture<'a> {
        let (wish, a) = (&self.wish, &self.follower.anim);
        let (style, picture, behind) = (&wish.style, wish.style.animal == Animal::Picture, effects::behind(a));
        let extras = picture || effects::active(a);
        if extras {
            let (w, h) = (view.area.w as u32, view.area.h as u32);
            if self.page.as_ref().is_none_or(|p| (p.width(), p.height()) != (w, h)) {
                self.page = Some(canvas::blank(w, h));
            }
            if let Some(page) = &mut self.page {
                page.fill(canvas::NOTHING);
                let mut c = Canvas::world(page.as_mut(), view.scale, view.at.x, view.at.y);
                let x = Extras { says: &wish.says, code: &wish.code, look: wish.set.look, bones: false };
                let draw_extras = |c: &mut Canvas<'_>| effects::draw(c, a, rig, style, &x);
                if picture && behind {
                    draw_extras(&mut c);
                }
                if picture {
                    sticker::draw(&mut c, a, style);
                }
                if !(picture && behind) {
                    draw_extras(&mut c);
                }
            }
        }
        let extras = self.page.as_ref().filter(|_| extras);
        Picture { rig: (!picture).then_some(rig), extras, extras_behind: behind }
    }
}
