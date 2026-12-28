//! The big preview: a cat that runs on the spot, and can be turned.

use std::sync::Arc;

use cat_art::canvas::{Canvas, blank};
use cat_art::effects::{self, Extras};
use cat_art::{sticker, still};
use cat_core::maths::{P2, wrap_angle};
use cat_core::pose::{Act, Animator};
use cat_core::powers::{HeroFrame, Powers, Spark};
use cat_core::rig::{CANVAS, RigFrame};
use cat_core::style::{Animal, Power, Style};
use cat_core::toys::Plaything;
use egui::{Color32, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, pos2, vec2};

use crate::model::seed;
use crate::pics::texture;

/// What the graphics card has to draw at the place of a paint callback. The rest of the window goes around it.
pub struct Scene {
    pub rig: RigFrame,
    /// In points from the lower left corner, y up. They go behind the cat.
    pub sparks: Vec<Spark>,
    /// Points per unit of the cat.
    pub k: f32,
}

pub struct Stage {
    pub anim: Animator,
    pub act: Act,
    pub bones: bool,
    cue: Option<Act>,
    powers: Powers,
    extras: Option<TextureHandle>,
}

/// The part of the canvas that is seen, in points.
pub const VIEW: egui::Vec2 = vec2(436.0, 326.0);

impl Default for Stage {
    fn default() -> Self {
        let (anim, powers) = (Animator::new(seed()), Powers::new(seed()));
        Self { anim, act: Act::Idle, bones: false, cue: None, powers, extras: None }
    }
}

impl Stage {
    pub(crate) fn start_over(&mut self) {
        self.extras = None;
    }

    pub fn play(&mut self, a: Act, toy: Plaything) {
        (self.act, self.cue) = (a, Some(a));
        if a == Act::Play {
            self.anim.toys = toy;
        }
        self.anim.play(a, true);
    }

    fn step(&mut self, dt: f64, s: &Style, k: f64) {
        let (a, act) = (&mut self.anim, self.act);
        a.gait = if act == Act::Run { 2.7 } else { 1.5 };
        a.step(dt as f32);
        if act.duration().is_some() && a.finished() {
            self.act = Act::Idle;
            a.play(Act::Idle, true);
        }
        let (sin, cos) = f64::from(a.heading).sin_cos();
        let (feet, fast) = (P2::new(120.0 * k, 58.0 * k), if a.act == Act::Run { 420.0 } else { 0.0 });
        let hero = HeroFrame {
            power: if s.animal == Animal::Picture { Power::None } else { s.hero },
            feet,
            k,
            act: a.act,
            cue: self.cue.take(),
            paw: P2::new(feet.x + cos * 33.0 * k, feet.y + sin * 14.0 * k),
            drift: P2::new(-cos * fast * k, -sin * fast * 0.42 * k),
            quiet: false,
        };
        self.powers.step(dt, s, &hero);
    }

    /// Shows the cat, with its feet at the bottom of the rectangle.
    pub fn show(&mut self, ui: &mut Ui, view: Rect, s: &Style, x: &Extras<'_>) {
        let r = ui
            .interact(view, ui.scope_id().with("stage"), Sense::drag())
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
        self.anim.heading = wrap_angle(self.anim.heading + r.drag_delta().x * 0.014);
        let k = view.width() / CANVAS.x;
        self.step(f64::from(ui.input(|i| i.stable_dt)).clamp(0.001, 0.05), s, f64::from(k));

        // What it says may reach above the preview.
        let painter = ui.painter_at(Rect::from_min_max(view.min - vec2(0.0, 57.0), view.max));
        let shade = Rect::from_min_size(view.min + vec2(68.0, 174.0), vec2(300.0, 126.0));
        painter.add(egui::epaint::EllipseShape::filled(
            shade.center(),
            shade.size() / 2.0,
            Color32::from_black_alpha(14),
        ));

        let (rig, picture) = (still::rig(&self.anim, s), s.animal == Animal::Picture);
        let whole = Rect::from_min_size(view.min - vec2(0.0, 57.0), vec2(CANVAS.x, CANVAS.y) * k);
        let x = Extras { bones: self.bones && !picture, ..*x };
        let ppp = ui.pixels_per_point();
        let more = (picture || x.bones || effects::active(&self.anim)).then(|| {
            // Everything that isn't made of bones is drawn by the processor.
            let mut p = blank((whole.width() * ppp).ceil() as u32, (whole.height() * ppp).ceil() as u32);
            let mut c = Canvas::world(p.as_mut(), k * ppp, 0.0, 0.0);
            if picture && !effects::behind(&self.anim) {
                c.apart(|c| sticker::draw(c, &self.anim, s));
            }
            effects::draw(&mut c, &self.anim, &rig, s, &x);
            if picture && effects::behind(&self.anim) {
                c.apart(|c| sticker::draw(c, &self.anim, s));
            }
            texture(&p)
        });
        let sheet = more.map(|image| match &mut self.extras {
            Some(t) => {
                t.set(image, TextureOptions::LINEAR);
                t.id()
            }
            none => none.insert(ui.ctx().load_texture("extras", image, TextureOptions::LINEAR)).id(),
        });
        let extras = |on: bool| {
            if let Some(t) = sheet.filter(|_| on) {
                painter.image(t, whole, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
            }
        };
        let behind = effects::behind(&self.anim);
        extras(behind);
        if !picture {
            let scene = Scene { rig, sparks: self.powers.sparks(s, f64::from(k)), k };
            painter.add(egui::PaintCallback { rect: whole, callback: Arc::new(scene) });
        }
        extras(!behind);
        ui.ctx().request_repaint();
    }
}
