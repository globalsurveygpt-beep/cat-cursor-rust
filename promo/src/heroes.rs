//! The superhero film. Each scene is played by the app's own characters and powers, in a world of points, y up, with
//! the rooftop at 0.

use std::f64::consts::{PI, TAU};
use std::sync::Arc;

use cat_art::canvas::{Canvas, Ink, Shape};
use cat_art::effects::{self, Extras};
use cat_art::{Pixmap, cat, spark};
use cat_core::follower::{Follower, MouseSample};
use cat_core::lang::{Languages, Platform};
use cat_core::maths::P2;
use cat_core::pose::Act;
use cat_core::powers::{HeroFrame, Powers};
use cat_core::rig::{ORIGIN, Scene as Pose, build};
use cat_core::style::Style;
use tiny_skia::{BlendMode, Transform};

use crate::city::{City, Colours, Dice};
use crate::film::{FPS, Film};
use crate::paint::*;
use crate::words::{Font, line};

const W: f64 = 1080.0;
const H: f64 = 1920.0;
/// How long each scene is.
pub const LONG: [f64; 8] = [1.8, 2.3, 2.3, 2.3, 2.3, 2.3, 2.3, 4.9];

struct Look {
    name: &'static str,
    line: &'static str,
    colours: Colours,
}
const fn look(name: &'static str, line: &'static str, sky: [&'static str; 3], glow: &'static str) -> Look {
    Look { name, line, colours: Colours { sky, glow } }
}
const LOOKS: [Look; 8] = [
    look("", "", ["070718", "1B1B52", "5B3A8E"], "FFE9A8"),
    look("VOLTPAW", "Faster than your Wi-Fi", ["0B0930", "35249A", "24B4EC"], "27C4F5"),
    look("EMBERFOX", "Burns through your to-do list", ["17060F", "8A1C2C", "FF8A2A"], "FF7A1A"),
    look("FROSTBUN", "Keeps your laptop cool", ["061736", "1D5CA6", "A9E2FB"], "8FDCFF"),
    look("BOULDOR", "Clicks that hit hard", ["0E1A15", "35614A", "EDB04C"], "F0B24A"),
    look("DUSKCLAW", "Works the night shift", ["050410", "27175A", "7E52E8"], "8B5CF0"),
    look("NOVAHOUND", "Makes every click shine", ["1A0A3C", "A9327F", "FFC046"], "FFC933"),
    look("", "", ["0B0A2C", "64298C", "FF8C55"], "FFD27A"),
];

/// Shoots a little beyond 1 and comes back.
fn out_back(x: f64) -> f64 {
    let t = x.clamp(0.0, 1.0) - 1.0;
    1.0 + 2.4 * t * t * t + 1.4 * t * t
}

// ---- the players

type Path = Box<dyn Fn(f64) -> P2>;
#[derive(Clone, Copy, PartialEq)]
enum Tap {
    Left,
    Right,
    Other,
}

struct Hero {
    s: Style,
    f: Follower,
    p: Powers,
    path: Path,
    taps: Vec<(f64, Tap)>,
    /// When it says something.
    talk: Option<f64>,
    k: f64,
    pointer: P2,
    ground: f64,
}

impl Hero {
    fn new(id: &str, k: f64, path: impl Fn(f64) -> P2 + 'static) -> Self {
        let (mut f, p, next) = (Follower::new(5), path(0.0), path(0.05));
        (f.size, f.allow_sleep) = (k, false);
        f.jump(P2::new(p.x - 30.0, p.y));
        if (next.x - p.x).abs() > 1.0 {
            // Already running when the scene opens.
            f.anim.heading = if next.x > p.x { 0.0 } else { cat_core::maths::PI };
            f.anim.play(Act::Run, false);
            f.anim.seek(0.1);
        }
        let (s, path) = (style(id), Box::new(path));
        Self { s, f, p: Powers::new(9), path, taps: Vec::new(), talk: None, k, pointer: p, ground: 0.0 }
    }
    fn taps(mut self, taps: &[(f64, Tap)]) -> Self {
        self.taps = taps.iter().rev().copied().collect();
        self
    }
    fn step(&mut self, t: f64, dt: f64) {
        self.pointer = (self.path)(t);
        let mut m = MouseSample { p: self.pointer, ..MouseSample::default() };
        if let Some((_, tap)) = self.taps.pop_if(|(at, _)| t >= *at) {
            match tap {
                Tap::Left => m.left_clicks = 1,
                Tap::Right => m.right_clicks = 1,
                Tap::Other => m.other_clicks = 1,
            }
        }
        if self.talk.take_if(|at| t >= *at).is_some() {
            m.volume = Some(0.75);
        }
        self.f.step(dt, &m);
        let (feet, h, k) = (self.f.pos, f64::from(self.f.anim.heading), self.k);
        let paw = P2::new(feet.x + h.cos() * 33.0 * k, feet.y + h.sin() * 14.0 * k);
        let frame = HeroFrame {
            power: self.s.hero,
            feet,
            k: k * 1.12,
            act: self.f.anim.act,
            cue: self.f.cue,
            paw,
            drift: P2::default(),
            quiet: false,
        };
        self.p.step(dt, &self.s, &frame);
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Cam {
    x: f64,
    y: f64,
    z: f64,
}
const fn cam(x: f64, y: f64, z: f64) -> Cam {
    Cam { x, y, z }
}

struct Story {
    heroes: Vec<Hero>,
    /// When something hits the roof, and how hard.
    hits: Vec<(f64, f64)>,
    /// Slow motion.
    slow: (f64, f64),
    cam: fn(f64) -> Cam,
    streaks: fn(f64) -> f64,
    title_at: f64,
}

impl Story {
    fn new(scene: usize) -> Self {
        let empty = Self {
            heroes: Vec::new(),
            hits: Vec::new(),
            slow: (9.0, 9.0),
            cam: |t| cam(40.0 * t, 260.0 - 120.0 * ease((t - 0.1) / 1.7), 3.4),
            streaks: |_| 0.0,
            title_at: 0.75,
        };
        match scene {
            // Voltpaw never stops.
            1 => Self {
                heroes: vec![Hero::new("voltpaw", 1.0, |t| {
                    let leap = 70.0 * ((t - 0.95) / 0.5 * PI).sin();
                    P2::new(-200.0 + 440.0 * t, if t > 0.95 && t < 1.45 { leap } else { 0.0 })
                })],
                cam: |t| {
                    let (behind, away) = (175.0 * (1.0 - ease(t / 0.55)), 150.0 * ease((t - 1.75) / 0.4));
                    let x = 440.0 * t - 262.0 + behind - away;
                    cam(x, 98.0 + 14.0 * ease((t - 0.7) / 0.4), 4.0 + 0.6 * ease(t / 0.8))
                },
                streaks: |_| 1.0,
                slow: (0.85, 1.35),
                title_at: 0.8,
                ..empty
            },
            // Emberfox comes in from the right and sets off the fireworks.
            2 => Self {
                heroes: vec![Hero::new("emberfox", 1.0, |t| P2::new(330.0 - 350.0 * ease(t / 0.85), 0.0)).taps(&[
                    (1.0, Tap::Other),
                    (1.35, Tap::Left),
                    (1.62, Tap::Other),
                ])],
                cam: |t| cam(140.0 - 118.0 * ease(t / 0.8), 96.0, 4.2 + 0.7 * ease((t - 0.7) / 1.4)),
                hits: vec![(1.05, 14.0), (1.4, 8.0), (1.67, 18.0)],
                streaks: |t| 1.0 - ease((t - 0.6) / 0.3),
                slow: (1.05, 1.3),
                title_at: 0.95,
            },
            // Frostbun hops.
            3 => Self {
                heroes: vec![
                    Hero::new("frostbun", 1.0, |t| {
                        let hop = (t / 0.5 * PI).sin().abs() * 84.0;
                        if t < 1.5 { P2::new(-190.0 + 150.0 * t, hop) } else { P2::new(35.0, 0.0) }
                    })
                    .taps(&[(0.5, Tap::Left), (1.0, Tap::Right), (1.5, Tap::Other)]),
                ],
                cam: |t| cam(-120.0 + 135.0 * ease(t / 1.6), 108.0, 4.3 + 0.5 * ease(t - 1.2)),
                hits: vec![(0.52, 7.0), (1.02, 7.0), (1.52, 15.0)],
                slow: (1.55, 1.8),
                title_at: 0.8,
                ..empty
            },
            // Bouldor drops from the sky.
            4 => Self {
                heroes: vec![
                    Hero::new("bouldor", 1.12, |t| {
                        let (u, jump) = (t / 0.27, 80.0 * ((t - 0.75) / 0.35 * PI).sin());
                        let y = match t {
                            ..0.27 => 420.0 * (1.0 - u * u),
                            0.75..1.1 => jump,
                            _ => 0.0,
                        };
                        P2::new(0.0, y)
                    })
                    .taps(&[(0.43, Tap::Other), (1.3, Tap::Other)]),
                ],
                cam: |t| cam(-22.0, 104.0, 4.0 + 0.7 * ease((t - 0.35) / 1.6)),
                hits: vec![(0.46, 34.0), (1.33, 40.0)],
                slow: (1.35, 1.65),
                title_at: 0.55,
                ..empty
            },
            // Duskclaw is everywhere at once.
            5 => Self {
                heroes: vec![Hero::new("duskclaw", 1.0, dusk).taps(&[(1.42, Tap::Left), (1.72, Tap::Other)])],
                cam: |t| cam(14.0 * ease((t - 0.8) / 0.6), 106.0, 3.9 + 0.9 * ease((t - 0.9) / 1.2)),
                hits: vec![(1.77, 12.0)],
                slow: (0.7, 0.95),
                title_at: 1.0,
                ..empty
            },
            // Novahound flies a loop and lands with a bow.
            6 => {
                let mut nova = Hero::new("novahound", 1.0, |t| {
                    if t >= 1.1 {
                        return P2::new(20.0, 0.0);
                    }
                    let (a, e) = (-PI / 2.0 + t / 1.1 * TAU, 1.0 - ease(t / 0.35));
                    P2::new(86.0 * a.cos() + 20.0 - 200.0 * e, 78.0 + 78.0 * a.sin())
                })
                .taps(&[(1.25, Tap::Other)]);
                nova.talk = Some(1.62);
                Self {
                    heroes: vec![nova],
                    cam: |t| cam(4.0, 112.0, 3.7 + 0.9 * ease((t - 0.9) / 1.1)),
                    hits: vec![(1.3, 13.0)],
                    slow: (1.28, 1.5),
                    title_at: 0.5,
                    ..empty
                }
            }
            // Together.
            7 => {
                let spots = [
                    ("bouldor", -70.0, 46.0, -0.2),
                    ("duskclaw", 2.0, 54.0, 0.12),
                    ("frostbun", 72.0, 46.0, -0.1),
                    ("emberfox", -92.0, -8.0, 0.25),
                    ("voltpaw", 0.0, -18.0, 0.5),
                    ("novahound", 92.0, -8.0, 0.05),
                ];
                let hero = |(i, (id, x, y, from)): (usize, (&str, f64, f64, f64))| {
                    let path = move |t: f64| {
                        let (side, u) = (if i % 2 == 0 { -1.0 } else { 1.0 }, ease((t - from) / 0.95));
                        let high = 46.0 * (PI * u).sin() * if i % 3 == 1 { 1.0 } else { 0.3 };
                        P2::new(x - side * 22.0 + side * 330.0 * (1.0 - u), y + high)
                    };
                    let h = Hero::new(id, if i < 3 { 0.86 } else { 0.96 }, path);
                    Hero { ground: y, ..h.taps(&[(2.25 + (i % 3) as f64 * 0.05, Tap::Other)]) }
                };
                Self {
                    heroes: spots.into_iter().enumerate().map(hero).collect(),
                    cam: |t| cam(0.0, 118.0, 3.0 + 0.36 * ease((t - 0.3) / 2.0) + 0.02 * t),
                    hits: vec![(2.32, 24.0)],
                    ..empty
                }
            }
            _ => empty,
        }
    }
}

fn dusk(t: f64) -> P2 {
    const Q: [(f64, f64, f64); 7] = [
        (0.0, -230.0, 10.0),
        (0.32, 60.0, 0.0),
        (0.48, 60.0, 0.0),
        (0.72, -75.0, 96.0),
        (0.86, -70.0, 90.0),
        (1.15, 48.0, 0.0),
        (9.0, 48.0, 0.0),
    ];
    let Some((a, b)) = Q.iter().zip(&Q[1..]).find(|(_, b)| t < b.0) else { return P2::default() };
    let u = ease((t - a.0) / (b.0 - a.0));
    P2::new(mix(a.1, b.1, u), mix(a.2, b.2, u))
}

// ---- drawing

fn whole() -> Shape {
    area(0.0, 0.0, W, H, 0.0)
}

/// How words are written.
struct Words {
    size: f64,
    fill: Ink,
    edge: Ink,
    wide: f64,
    font: Font,
    slant: f64,
    alpha: f64,
    /// Longer words become smaller.
    max: f64,
}
impl Default for Words {
    fn default() -> Self {
        let (fill, edge) = (Ink::WHITE, Ink::BLACK);
        Self { size: 100.0, fill, edge, wide: 16.0, font: Font::Black, slant: 0.0, alpha: 1.0, max: 980.0 }
    }
}
impl Words {
    fn write(&self, c: &mut Canvas<'_>, s: &str, x: f64, y: f64) {
        let l = line(s, self.font);
        let (Some(b), long) = (l.shape.bounds(), f64::from(l.width) * self.size) else { return };
        let size = self.size * (self.max / long.max(1.0)).min(1.0);
        if size < 1.0 || self.alpha <= 0.0 {
            return;
        }
        let (k, wide) = (size as f32, self.wide as f32);
        let middle = Transform::from_translate(-(b.left() + b.right()) / 2.0, -(b.top() + b.bottom()) / 2.0);
        let slant = Transform::from_row(k, 0.0, self.slant as f32 * k, k, x as f32, y as f32);
        let shape = l.shape.changed(middle.post_concat(slant));
        c.layer(self.alpha as f32, |c| {
            c.apart(|c| {
                c.shift(wide * 0.5, -wide * 0.62);
                c.line(&shape, grey(0.04, 1.0), wide * 2.0);
            });
            c.line(&shape, self.edge, wide * 1.5);
            c.fill(&shape, self.fill);
        });
    }
}

pub struct Heroes {
    scene: usize,
    city: Arc<City>,
    story: Story,
    /// The time in the story, which slow motion holds back.
    sim: f64,
    view: Cam,
    shake: P2,
}

/// The backgrounds of a scene.
pub fn city(scene: usize) -> Arc<City> {
    let moon = if scene == 0 { P2::new(800.0, 1090.0) } else { P2::new(720.0, 1230.0) };
    Arc::new(City::new(LOOKS[scene].colours, moon))
}

impl Heroes {
    pub fn new(scene: usize, city: Arc<City>) -> Self {
        Self { scene, city, story: Story::new(scene), sim: 0.0, view: Cam::default(), shake: P2::default() }
    }
    fn look(&self) -> Colours {
        LOOKS[self.scene].colours
    }
    /// From the world to the picture.
    fn seen(&self, p: P2) -> P2 {
        let v = self.view;
        P2::new((p.x - v.x) * v.z + 540.0 + self.shake.x, (p.y - v.y) * v.z + 960.0 + self.shake.y)
    }

    /// Part of the background, which moves by only `f` of what the camera does.
    fn strip(&self, c: &mut Canvas<'_>, p: &Pixmap, f: f64, y: f64) {
        let (w, h) = (f64::from(p.width()), p.height() as f32);
        let mut x = -(self.view.x * self.view.z * f).rem_euclid(w);
        while x < W + 100.0 {
            let (px, py) = at(x.round() + self.shake.x * f, y + self.shake.y * f);
            c.picture(p.as_ref(), px, py, w as f32, h);
            x += w;
        }
    }

    /// The call: a paw in the clouds.
    fn call(&self, c: &mut Canvas<'_>, t: f64) {
        let on = ease((t - 0.45) / 0.18) * (0.88 + 0.12 * (t * 40.0).sin());
        let (p, from) = (P2::new(370.0, 1540.0), (860.0, 520.0));
        let beam = poly(&[from, (p.x - 175.0, p.y - 95.0), (p.x + 160.0, p.y + 130.0)]);
        let light = [(0.0, hex("FFF3C2", 0.9 * on * 0.5)), (1.0, hex("FFF3C2", 0.12 * on * 0.5))];
        along(c, &beam, from, (p.x, p.y), &light);
        glow(c, p, 330.0, Ink::hex("FFF0B8"), 0.55 * on, 0.82);
        c.apart(|c| {
            c.fade(on as f32);
            let (x, y) = at(p.x, p.y);
            c.shift(x, y);
            c.fill(&Shape::oval(0.0, 0.0, 185.0, 152.0), hex("FFF6D5", 0.95));
            let dark = Ink::hex("2A2360");
            c.fill(&Shape::oval(0.0, -48.0, 66.0, 52.0), dark);
            for (x, y, r) in [(-94.0, 12.0, 31.0), (-36.0, 62.0, 34.0), (36.0, 62.0, 34.0), (94.0, 12.0, 31.0)] {
                c.fill(&Shape::oval(x, y, r * 0.84, r), dark);
            }
        });
    }

    fn rooftop(&self, c: &mut Canvas<'_>) {
        let (l, z, y0) = (self.look(), self.view.z, self.seen(P2::default()).y);
        let ([a, b, d], x0) = (l.sky, self.view.x * z);
        let (top, edge) = (y0 + if self.scene == 7 { 84.0 } else { 46.0 } * z, y0 - 40.0 * z);
        let roof = area(0.0, edge, W, top - edge, 0.0);
        along(c, &roof, (0.0, edge), (0.0, top), &[(0.0, blend(b, d, 0.42)), (1.0, blend(a, b, 0.8))]);
        c.inside(&roof, |c| {
            // The seams stand wider apart towards the viewer.
            let step = 74.0 * z;
            let mut x = 540.0 - x0 % step - step * 9.0;
            while x < 540.0 + step * 9.0 {
                let ends = [at(540.0 + (x - 540.0) * 0.86, top), at(540.0 + (x - 540.0) * 1.16, edge)];
                c.line(&Shape::lines(&ends), Ink::BLACK.fade(0.16), 4.0);
                x += step;
            }
        });
        let below = (edge - 9.0 * z).max(0.0);
        c.fill(&area(0.0, edge - 9.0 * z, W, 9.0 * z, 0.0), blend(b, d, 0.72));
        c.fill(&area(0.0, edge - 1.2 * z, W, 1.6 * z, 0.0), hex(l.glow, 0.75));
        let wall = area(0.0, 0.0, W, below, 0.0);
        along(c, &wall, (0.0, 0.0), (0.0, edge.max(1.0)), &[(0.0, Ink::hex(a)), (1.0, blend(a, b, 0.3))]);
        c.inside(&wall, |c| {
            let wide = 40.0 * z;
            let (mut x, mut n) = (-(x0 % wide) - wide, (x0 / wide).trunc() as i64 - 1);
            while x < W + wide {
                for j in 0..4 {
                    let ink = match ((n * 7919 + j * 104_729) % 10).abs() {
                        0..2 => hex(l.glow, 0.75),
                        2..5 => hex("FFD98A", 0.75),
                        _ => Ink::BLACK.fade(0.28),
                    };
                    c.fill(&area(x, edge - 36.0 * z - j as f64 * 38.0 * z, 19.0 * z, 24.0 * z, 0.0), ink);
                }
                x += wide;
                n += 1;
            }
        });
    }

    fn hero(&self, c: &mut Canvas<'_>, h: &Hero, words: &Languages) {
        let (a, pos, z) = (&h.f.anim, h.f.pos, self.view.z * h.k);
        let (high, feet) = ((pos.y - h.ground).max(0.0), self.seen(pos));
        let (accent, g) = (Ink::hex(&h.s.accent), self.seen(P2::new(pos.x, h.ground)));
        if high > 3.0 {
            let (w, (x, y)) = (60.0 * z * (1.0 - high / 200.0).max(0.3), at(g.x, g.y));
            let ink = Ink::BLACK.fade((0.3 * (1.0 - high / 150.0).max(0.0)) as f32);
            c.fill(&Shape::oval(x, y, w as f32 / 2.0, w as f32 * 0.13), ink);
        }
        let strong = if self.scene == 7 { 0.22 } else { 0.42 };
        glow(c, P2::new(feet.x, feet.y + 34.0 * z), 120.0 * z, accent, strong, 1.0);
        glow(c, g, 95.0 * z, accent, 0.3, 0.35);
        let pose = Pose {
            heading: a.heading + a.spin(),
            eyes: a.eyes(),
            spinner: -1.0,
            time: a.time,
            shadow: ((1.0 - high / 14.0).max(0.0) * 1.6) as f32,
            wind: a.wind,
        };
        let f = build(&a.pose, &h.s, &pose);
        let (x, y) = (f64::from(ORIGIN.x) - feet.x / z, f64::from(ORIGIN.y) - feet.y / z);
        cat::draw(&mut c.pixels(), &f, z as f32, x as f32, y as f32);
        if matches!(a.act, Act::Meow | Act::Purr) {
            let x2 = Extras { says: h.s.says(words), ..Extras::default() };
            effects::draw(&mut Canvas::world(c.pixels(), z as f32, x as f32, y as f32), a, &f, &h.s, &x2);
        }
    }

    fn titles(&self, c: &mut Canvas<'_>, t: f64) {
        const SLOPE: f32 = 0.055;
        let at_title = t - self.story.title_at;
        match self.scene {
            0 if t > 0.75 => {
                let w = Words {
                    size: 128.0 * out_back((t - 0.75) / 0.3),
                    edge: Ink::hex("2A2360"),
                    slant: 0.12,
                    ..Words::default()
                };
                w.write(c, "YOUR CURSOR", 540.0, 940.0);
                Words { fill: Ink::hex("FFD34D"), ..w }.write(c, "NEEDS A HERO", 540.0, 800.0);
            }
            1..7 if at_title > 0.0 => {
                let (l, s) = (&LOOKS[self.scene], &self.story.heroes[0].s);
                let (k, a) = (1.0 + 1.1 * (1.0 - ease(at_title / 0.16)), ease(at_title / 0.1));
                let w = 1300.0 * ease(at_title / 0.2);
                c.apart(|c| {
                    c.shift(540.0, 1590.0);
                    c.turn(SLOPE);
                    let (l2, r) = (-w / 2.0, w / 2.0);
                    let band = poly(&[(l2 - 40.0, -96.0), (r, -122.0), (r + 40.0, 104.0), (l2, 122.0)]);
                    c.fill(&band, Ink::hex(&s.accessory_color).fade(a as f32));
                    let name = Words {
                        size: 176.0 * k,
                        edge: between(Ink::hex(&s.fur2), Ink::BLACK, 0.25),
                        wide: 17.0,
                        slant: 0.16,
                        alpha: a,
                        max: 930.0 * k,
                        ..Words::default()
                    };
                    name.write(c, l.name, at_title * 8.0 - 8.0, 0.0);
                });
                let u = ease((at_title - 0.18) / 0.2);
                let small = Words {
                    size: 58.0,
                    edge: grey(0.05, 1.0),
                    wide: 8.0,
                    font: Font::Bold,
                    alpha: u,
                    max: 960.0,
                    ..Words::default()
                };
                small.write(c, l.line, 540.0, 1412.0 - 26.0 * (1.0 - u));
            }
            7 if t > 2.3 => {
                let (u, purple) = (t - 2.3, Ink::hex("2B145C"));
                let (k, v, w) = (out_back(u / 0.32), ease((u - 0.35) / 0.25), ease((u - 0.85) / 0.25));
                let name = Words {
                    size: 168.0 * k,
                    fill: Ink::hex("FFD34D"),
                    edge: purple,
                    wide: 19.0,
                    slant: 0.12,
                    max: 960.0 * k,
                    ..Words::default()
                };
                name.write(c, "CAT CURSOR", 540.0, 1660.0);
                let second = Words { size: 104.0, edge: purple, wide: 13.0, slant: 0.12, alpha: v, ..Words::default() };
                second.write(c, "SUPERHEROES", 540.0, 1500.0 - 20.0 * (1.0 - v));
                let (edge, font) = (Ink::hex("1A0E3C"), Font::Bold);
                let third = Words { size: 52.0, edge, wide: 8.0, font, alpha: w, ..Words::default() };
                third.write(c, "Coming soon, free for Mac", 540.0, 1385.0 - 16.0 * (1.0 - w));
            }
            _ => {}
        }
    }

    /// As in a comic: a slanted sheet in the colour of the next hero sweeps across.
    fn cuts(&self, c: &mut Canvas<'_>, t: f64) {
        const EDGE: f64 = 0.13;
        let long = LONG[self.scene];
        let sweep = |c: &mut Canvas<'_>, k: f64, ink: &str| {
            let x = -500.0 + 2100.0 * k;
            let slanted = |a: f64, b: f64| poly(&[(a, -20.0), (b, -20.0), (b + 420.0, 1940.0), (a + 420.0, 1940.0)]);
            c.fill(&slanted(x - 1500.0, x - 160.0), Ink::hex(ink));
            c.fill(&slanted(x - 160.0, x - 125.0), Ink::WHITE);
        };
        if self.scene < 7 && t > long - EDGE {
            sweep(c, (t - long + EDGE) / EDGE * 0.72, LOOKS[self.scene + 1].colours.glow);
        }
        if self.scene > 0 && t < EDGE {
            sweep(c, 0.72 + t / EDGE * 0.95, self.look().glow);
        }
        if self.scene == 0 && t < 0.3 {
            c.fill(&whole(), Ink::BLACK.fade(1.0 - ease(t / 0.3) as f32));
        }
        if self.scene == 7 && t > long - 0.4 {
            c.fill(&whole(), Ink::BLACK.fade(ease((t - long + 0.4) / 0.38) as f32));
        }
    }
}

fn arrow(c: &mut Canvas<'_>, tip: P2, k: f64) {
    let q = [(0.0, 0.0), (0.0, -17.0), (4.0, -13.4), (6.8, -19.6), (9.6, -18.4), (6.8, -12.4), (12.2, -12.2)];
    let shape = poly(&q.map(|(x, y)| (tip.x + x * k, tip.y + y * k)));
    c.shadowed(12.0, 6.0, Ink::BLACK.fade(0.5), |c| {
        c.line(&shape, Ink::WHITE, (k * 2.4) as f32);
        c.fill(&shape, Ink::BLACK);
    });
}

impl Film for Heroes {
    fn size(&self) -> (u32, u32) {
        (W as u32, H as u32)
    }

    fn step(&mut self, n: usize) {
        let (t, slow) = (n as f64 / FPS, self.story.slow);
        let dt = if t > slow.0 && t < slow.1 { 0.28 } else { 1.0 } / FPS / 2.0;
        for _ in 0..2 {
            self.sim += dt;
            for h in &mut self.story.heroes {
                h.step(self.sim, dt);
            }
        }
    }

    fn draw(&mut self, n: usize, to: &mut Pixmap) {
        let (t, sim, l) = (n as f64 / FPS, self.sim, self.look());
        self.view = (self.story.cam)(sim);
        self.shake = P2::default();
        let mut flash = 0.0f64;
        for (at, power) in &self.story.hits {
            let u = sim - at;
            if u > 0.0 && u < 0.45 {
                let k = power * (-u * 8.0).exp();
                self.shake.x += k * (u * 95.0).sin();
                self.shake.y += k * (u * 81.0).cos() * 1.3;
                flash = flash.max((-u * 16.0).exp() * (power / 30.0).min(1.0));
            }
        }
        let (city, z) = (&self.city, self.view.z);
        let c = &mut Canvas::world(to.as_mut(), 1.0, 0.0, 0.0);
        c.picture(city.sky.as_ref(), 0.0, 0.0, W as f32, H as f32);
        if self.scene == 0 {
            self.call(c, t);
        }
        c.apart(|c| {
            c.shift(t as f32 * -22.0, 0.0);
            self.strip(c, &city.cloud, 0.03, 1120.0);
            self.strip(c, &city.cloud, 0.05, 860.0);
        });
        let (base, haze) = (self.seen(P2::default()).y, Ink::hex(l.sky[2]));
        self.strip(c, &city.rows[0], 0.10, base * 0.35 + 90.0);
        glow(c, P2::new(540.0, base + 300.0), 900.0, haze, 0.28, 0.35);
        self.strip(c, &city.rows[1], 0.22, base * 0.55 - 120.0);
        glow(c, P2::new(540.0, base + 190.0), 900.0, haze, 0.2, 0.22);
        self.strip(c, &city.rows[2], 0.42, base * 0.85 - 160.0);
        let streaks = (self.story.streaks)(sim);
        if streaks > 0.02 {
            let mut d = Dice(n as u64 / 2 + 99);
            for _ in 0..26 {
                let (y, w, x) = (d.roll(base - 60.0, 1500.0), d.roll(180.0, 620.0), d.roll(-300.0, 1080.0));
                let ink = Ink::WHITE.fade((d.roll(0.05, 0.28) * streaks) as f32);
                c.fill(&area(x, y, w, d.roll(2.0, 6.0), 0.0), ink);
            }
        }
        self.rooftop(c);
        let sparks: Vec<_> = self.story.heroes.iter().flat_map(|h| h.p.sparks(&h.s, h.k * 1.12)).collect();
        if !sparks.is_empty() {
            let x = self.view.x - (540.0 + self.shake.x) / z;
            let y = self.view.y - (960.0 + self.shake.y) / z;
            c.shadowed(40.0, 0.0, hex(l.glow, 0.8), |c| {
                spark::draw(&mut c.pixels(), &sparks, z as f32, x as f32, y as f32);
            });
        }
        let words = Languages::new(Platform::Mac);
        self.story.heroes.iter().for_each(|h| self.hero(c, h, &words));
        if let (1..7, Some(h)) = (self.scene, self.story.heroes.first()) {
            arrow(c, self.seen(P2::new(h.pointer.x, h.pointer.y + 4.0)), 3.6);
        }
        if flash > 0.01 {
            c.fill(&whole(), Ink::WHITE.fade((0.55 * flash) as f32));
        }
        // Darker corners.
        let dark = [(0.55, Ink::BLACK.fade(0.0)), (1.0, Ink::BLACK.fade(0.42))];
        around(c, &whole(), P2::new(540.0, 900.0), 1200.0, &dark, BlendMode::SourceOver);
        self.titles(c, t);
        self.cuts(c, t);
    }
}
