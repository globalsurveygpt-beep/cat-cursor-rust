//! Compares the Rust code with what the old C# and Swift apps computed, number by number.
//! The numbers were made by running those apps' own code. It is still in the history, and so is `tools/golden`, which
//! did the same steps in the same order.

use std::f64::consts::PI;

use cat_core::follower::{Follower, MouseSample};
use cat_core::maths::{P2, V2, V4, frac};
use cat_core::pose::{Act, Animator};
use cat_core::powers::{HeroFrame, Powers};
use cat_core::rig::{RigFrame, Scene, build};
use cat_core::style::{Power, builtins};
use cat_core::toys::Plaything;

/// The most a number may differ. Swift rounds a little differently, up to 0.00003.
const CLOSE: f32 = 1e-4;

struct Golden {
    name: &'static str,
    old: Vec<f32>,
    at: usize,
    /// The largest difference so far, relative to the size of the number.
    worst: (f32, String),
}

impl Golden {
    fn open(name: &'static str) -> Self {
        let file = std::fs::read(format!("{}/tests/golden/{name}.bin", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let old = file.as_chunks().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        Self { name, old, at: 0, worst: (0.0, String::new()) }
    }
    fn is(&mut self, what: impl std::fmt::Display, new: &[f32]) {
        for (i, x) in new.iter().enumerate() {
            let old = *self.old.get(self.at).unwrap_or_else(|| panic!("{}: too many numbers at {what}", self.name));
            let off = (x - old).abs() / old.abs().max(1.0);
            if off > self.worst.0 || off.is_nan() {
                self.worst = (off, format!("{what} [{i}]: was {old}, is {x}"));
            }
            assert!(off < CLOSE, "{} {}", self.name, self.worst.1);
            self.at += 1;
        }
    }
    fn v4(&mut self, what: &str, v: V4) {
        self.is(what, &[v.x, v.y, v.z, v.w]);
    }
    fn v2(&mut self, what: &str, v: V2) {
        self.is(what, &[v.x, v.y]);
    }
    fn end(self) {
        assert_eq!(self.at, self.old.len(), "{}: numbers are missing", self.name);
        println!("{}: {} numbers, worst difference {:e} at {}", self.name, self.at, self.worst.0, self.worst.1);
    }

    fn bones(&mut self, what: &str, f: &RigFrame) {
        self.is(what, &[f.prims.len() as f32]);
        for (i, p) in f.prims.iter().enumerate() {
            for v in [p.a, p.b, p.shadow, p.up, p.info] {
                self.v4(&format!("{what} bone {i}"), v);
            }
        }
        let u = f.u;
        for v in [u.view, u.head_c, u.head_f, u.head_l, u.head_u, u.fur, u.fur2, u.eye, u.pupil, u.outline, u.line] {
            self.v4(what, v);
        }
        for v in [u.inner, u.acc, u.p1, u.p2, u.p3] {
            self.v4(what, v);
        }
        for v in [f.head, f.ear_top, f.paw] {
            self.v2(what, v);
        }
        for b in &f.bones {
            self.v2(what, *b.last().unwrap());
        }
    }
}

/// A still picture of a move.
fn still(act: Act, t: f32, heading: f32) -> Animator {
    let mut a = Animator::new(1);
    a.heading = heading;
    a.play(act, false);
    a.seek(t);
    a
}

#[test]
fn poses() {
    let mut g = Golden::open("poses");
    for act in Act::ALL {
        for heading in [-2.3, -0.8, 0.9] {
            for t in [0.05, 0.2, 0.5, 1.0, 2.3] {
                let a = still(*act, t, heading);
                let what = format!("{act:?} at {t}, heading {heading}");
                g.is(&what, &a.pose.values());
                g.is(&what, &[a.eyes() as i32 as f32, a.spin()]);
            }
        }
    }
    g.end();
}

#[test]
fn toys() {
    let mut g = Golden::open("toys");
    for toy in Plaything::REAL {
        for i in 0..40 {
            let t = i as f32 * 0.37;
            let mut a = Animator::new(1);
            a.toys = toy;
            a.play(Act::Play, false);
            a.seek(t);
            let (what, s) = (format!("{toy:?} at {t}"), toy.at(t));
            g.is(&what, &a.pose.values());
            let yes = |b: bool| if b { 1.0 } else { 0.0 };
            g.is(&what, &[s.p.x, s.p.y, s.p.z, s.turn, yes(s.back), yes(toy.happy(t))]);
        }
    }
    g.end();
}

#[test]
fn bones() {
    let mut g = Golden::open("bones");
    for (k, s) in builtins().iter().take(12).flat_map(|s| [s, s]).enumerate() {
        let (act, t) = (Act::ALL[k * 5 % Act::ALL.len()], 0.3 + k as f32 * 0.11);
        let a = still(act, t, k as f32 * 0.7 - 3.0);
        let scene = Scene {
            heading: a.heading + a.spin(),
            eyes: a.eyes(),
            spinner: if act == Act::Loading { frac(t * 1.1) } else { -1.0 },
            time: t,
            shadow: 0.8,
            wind: 0.0,
        };
        g.bones(&format!("{} {act:?}", s.id), &build(&a.pose, s, &scene));
    }
    g.end();
}

fn script(i: u32) -> MouseSample {
    let t = f64::from(i) / 60.0;
    let mut m = MouseSample::at(500.0, 500.0);
    let once = |at: u32| u32::from(i == at);
    if t < 6.0 {
        m.p.x += 380.0 * (t * 3.1).sin() * (t * 1.7).cos();
        m.p.y += 300.0 * (t * 2.3).sin();
        m.left_clicks = u32::from(i.is_multiple_of(47));
        m.scroll = if i % 200 < 30 { 6.0 } else { 0.0 };
    } else if t < 8.0 {
        m.p.x += 35.0 * (t * 2.0 * PI * 3.0).sin();
    } else if t < 12.0 {
    } else if t < 14.0 {
        m.p.x += 150.0 * (t * 2.0 * PI * 4.0).sin();
    } else if t < 18.0 {
        let q = (t - 14.0) * 2.2;
        m.p = P2::new(500.0 + 400.0 * q.sin(), 900.0 - 400.0 * q.cos());
    } else if t < 20.0 {
        m.p.x += 100.0 * (t - 18.0);
        m.left = true;
        m.left_clicks = once(1080);
    } else if t < 22.0 {
        m.right_clicks = once(1230);
        m.other_clicks = once(1280);
    } else if t < 24.0 {
        m.volume = (i == 1332 || i == 1350).then_some(0.8);
    } else if t < 26.0 {
        m.busy = true;
    } else if t < 28.0 {
        m.small = true;
        m.p.x += 90.0 * (t - 26.0);
    } else if t < 130.0 {
        m.typed = i == 2000;
    } else {
        m.p.x += 200.0 * (t - 130.0);
    }
    m
}

/// More than two minutes with the cat: every reaction, play, a nap, and waking up.
#[test]
fn follower() {
    let mut g = Golden::open("follower");
    let mut f = Follower::new(42);
    f.size = 0.72;
    f.toy = Plaything::Any;
    f.jump(P2::new(500.0, 500.0));
    let (mut cues, mut seen) = (0.0, std::collections::HashSet::new());
    for i in 0..133 * 60 {
        f.step(1.0 / 60.0, &script(i));
        seen.insert(f.anim.act);
        if let Some(c) = f.cue {
            cues = cues * 20.0 + (c as i32 + 1) as f32;
        }
        if i % 10 != 9 {
            continue;
        }
        let (a, p) = (&f.anim, &f.anim.pose);
        let what = format!("frame {i} ({:?})", a.act);
        g.is(
            format!("{what}: move, toy, eyes, sounds"),
            &[a.act as i32 as f32, a.toy as i32 as f32, a.eyes() as i32 as f32, cues],
        );
        cues = 0.0;
        let place = [f.pos.x as f32, f.pos.y as f32, a.heading, a.t, f.shrink as f32, a.push, a.turn_rate, a.gait];
        g.is(&what, &place);
        g.is(&what, &[a.toy_show, f.gap as f32, f.calm as f32]);
        g.is(&what, &[p.head.x, p.head.y, p.head.z, p.tail_curl, p.squash, p.eye_open]);
    }
    let never: Vec<_> = Act::ALL.iter().filter(|a| !seen.contains(a)).collect();
    assert!(never.is_empty(), "the script never leads to {never:?}");
    g.end();
}

#[test]
fn heroes() {
    let mut g = Golden::open("heroes");
    for (i, s) in builtins().iter().filter(|s| s.hero != Power::None).enumerate() {
        for (j, act) in [Act::Run, Act::Drag, Act::Fall, Act::Idle].into_iter().enumerate() {
            let mut a = Animator::new(1);
            a.heading = i as f32 * 0.9 - 2.5;
            a.play(act, false);
            for _ in 0..12 + 11 * j {
                a.step(1.0 / 60.0);
            }
            let what = format!("{} {act:?}", s.id);
            g.is(&what, &[a.wind]);
            let (heading, eyes) = (a.heading + a.spin(), a.eyes());
            let scene = Scene { heading, eyes, time: a.time, wind: a.wind, ..Scene::default() };
            g.bones(&what, &build(&a.pose, s, &scene));
        }
    }
    g.end();
}

#[test]
fn powers() {
    let mut g = Golden::open("powers");
    for s in builtins().iter().filter(|s| s.hero != Power::None) {
        let mut p = Powers::new(7);
        for i in 0..240 {
            let t = f64::from(i) / 60.0;
            let (act, x) = if t < 1.0 {
                (Act::Run, 600.0 * t)
            } else if t < 2.5 {
                (Act::Idle, 600.0)
            } else if t < 3.0 {
                (Act::Walk, 600.0 + 200.0 * (t - 2.5))
            } else {
                (Act::Sit, 700.0)
            };
            let feet = P2::new(x, 300.0 + 80.0 * (t * 5.0).sin());
            let h = HeroFrame {
                power: s.hero,
                feet,
                k: 0.72,
                act,
                cue: match i {
                    70 => Some(Act::LeftPaw),
                    90 => Some(Act::BothPaws),
                    110 => Some(Act::Meow),
                    _ => None,
                },
                paw: P2::new(feet.x + 20.0, feet.y + 5.0),
                drift: P2::new(if i < 30 { -40.0 } else { 0.0 }, 0.0),
                quiet: t > 3.6,
            };
            p.step(1.0 / 60.0, s, &h);
            if i % 4 != 3 {
                continue;
            }
            let (sparks, mut sum) = (p.sparks(s, h.k), [0f64; 12]);
            for q in &sparks {
                let all = [q.ab, q.color, q.shape].map(|v| [v.x, v.y, v.z, v.w]);
                sum.iter_mut().zip(all.as_flattened()).for_each(|(to, x)| *to += f64::from(*x));
            }
            let what = format!("{} frame {i}", s.id);
            g.is(&what, &[sparks.len() as f32]);
            g.is(&what, &sum.map(|x| x as f32));
        }
    }
    g.end();
}
