//! What the cat must do, whatever the numbers are. These are the old apps' own checks, with a scripted mouse.

use std::collections::HashSet;
use std::f64::consts::PI;

use cat_core::follower::{Follower, MouseSample};
use cat_core::maths::{cos, sin, wrap_angle};
use cat_core::pose::Act;
use cat_core::rig::project_ground;
use cat_core::toys::Plaything;

const FRAME: f64 = 1.0 / 60.0;

fn at(x: f64, y: f64) -> MouseSample {
    MouseSample::at(x, y)
}
fn still() -> MouseSample {
    at(500.0, 500.0)
}
/// Plays a script that knows the seconds and the frame, and returns every move that was seen.
fn go(secs: f64, f: &mut Follower, script: impl Fn(f64, u32) -> MouseSample) -> HashSet<Act> {
    (0..(secs * 60.0) as u32)
        .map(|i| {
            f.step(FRAME, &script(f64::from(i) * FRAME, i));
            f.anim.act
        })
        .collect()
}
fn rest(secs: f64, f: &mut Follower) -> HashSet<Act> {
    go(secs, f, |_, _| still())
}
/// A cat that has been standing at (500, 500) for a moment.
fn fresh() -> Follower {
    let mut f = Follower::new(1);
    f.size = 0.72;
    f.jump(still().p);
    rest(1.5, &mut f);
    f
}
fn with(toy: Plaything) -> Follower {
    let mut f = fresh();
    f.toy = toy;
    f
}
/// Every sound that is played.
fn cues(secs: f64, script: impl Fn(f64, u32) -> MouseSample) -> Vec<Act> {
    let mut f = fresh();
    let mut l = vec![];
    for i in 0..(secs * 60.0) as u32 {
        f.step(FRAME, &script(f64::from(i) * FRAME, i));
        l.extend(f.cue);
    }
    l
}
fn shake(t: f64, wide: f64, fast: f64) -> MouseSample {
    at(500.0 + wide * (t * 2.0 * PI * fast).sin(), 500.0)
}

#[test]
fn rests_with_its_paws_on_the_pointer() {
    let f = fresh();
    assert_eq!(f.anim.act, Act::Idle);
    let paw = project_ground(cos(f.anim.heading) * 33.0, sin(f.anim.heading) * 33.0);
    let (x, y) = (f.pos.x + f64::from(paw.x) * 0.72 - 500.0, f.pos.y + f64::from(paw.y) * 0.72 - 501.0);
    assert!(x.hypot(y) < 2.0, "{x} {y}");
}

#[test]
fn runs_after_the_pointer_and_catches_up() {
    for (x, y) in [(900.0, 500.0), (100.0, 500.0), (500.0, 900.0), (500.0, 100.0)] {
        let mut f = fresh();
        assert!(go(0.6, &mut f, |_, _| at(x, y)).contains(&Act::Run));
        assert!(f.gap < 45.0, "{x} {y}: {}", f.gap);
    }
    assert!(go(1.0, &mut fresh(), |t, _| at(500.0 + 90.0 * t, 500.0)).contains(&Act::Walk));
}

#[test]
fn faces_where_it_goes_and_then_turns_back() {
    for a in [0.0, PI, PI / 2.0, -PI / 2.0] {
        for v in [60.0, 150.0, 400.0] {
            let mut f = fresh();
            go(1.0, &mut f, |t, _| at(500.0 + a.cos() * v * t, 500.0 + a.sin() * v * t));
            assert!(wrap_angle(f.anim.heading - a as f32).abs() < 0.3, "{a} at {v}: {}", f.anim.heading);
        }
    }
    let mut f = fresh();
    go(2.1, &mut f, |_, _| at(900.0, 500.0));
    assert!(wrap_angle(f.anim.heading + 0.8).abs() < 0.1, "{}", f.anim.heading);
}

#[test]
fn the_body_holds_together() {
    // Frantic use: the springs must never fly apart.
    let mut f = fresh();
    for i in 0..1200u32 {
        let t = f64::from(i) * FRAME;
        let mut m = at(500.0 + 380.0 * (t * 3.1).sin() * (t * 1.7).cos(), 500.0 + 300.0 * (t * 2.3).sin());
        m.left_clicks = u32::from(i.is_multiple_of(47));
        m.scroll = if i % 200 < 30 { 6.0 } else { 0.0 };
        f.step(FRAME, &m);
        let p = &f.anim.pose;
        for joint in [p.head, p.hip, p.chest, p.fl] {
            assert!(joint.length() < 95.0, "frame {i}: {joint:?}");
        }
    }
    // Two frames a second.
    let mut f = fresh();
    for _ in 0..40 {
        f.step(0.5, &MouseSample { left_clicks: 1, ..at(900.0, 500.0) });
    }
    assert!(f.anim.pose.head.length() < 95.0);
}

#[test]
fn reacts_to_every_input() {
    let does = |secs, act, change: fn(u32, &mut MouseSample)| {
        let seen = go(secs, &mut fresh(), |_, i| {
            let mut m = still();
            change(i, &mut m);
            m
        });
        assert!(seen.contains(&act), "{act:?}: {seen:?}");
    };
    does(0.1, Act::LeftPaw, |i, m| m.left_clicks = u32::from(i == 2));
    does(0.1, Act::RightPaw, |i, m| m.right_clicks = u32::from(i == 2));
    does(0.1, Act::BothPaws, |i, m| m.other_clicks = u32::from(i == 2));
    does(0.1, Act::Meow, |i, m| m.volume = (i == 1).then_some(0.5));
    does(0.2, Act::Loading, |_, m| m.busy = true);

    let mut f = fresh();
    assert!(go(0.4, &mut f, |_, _| MouseSample { scroll: 4.0, ..still() }).contains(&Act::Roll));
    rest(1.0, &mut f);
    assert_eq!(f.anim.act, Act::Idle, "the roll ends");

    let mut f = fresh();
    let drag = |t: f64, i| MouseSample { left: true, left_clicks: u32::from(i == 0), ..at(500.0 + 100.0 * t, 500.0) };
    assert!(go(0.5, &mut f, drag).contains(&Act::Drag));
    go(1.0, &mut f, |_, _| at(550.0, 500.0));
    assert_eq!(f.anim.act, Act::Idle, "the drag ends");
}

#[test]
fn tells_petting_from_shaking() {
    let soft = go(1.6, &mut fresh(), |t, _| shake(t, 35.0, 3.0));
    assert!(soft.contains(&Act::Purr) && !soft.contains(&Act::Fall));
    let hard = go(1.6, &mut fresh(), |t, _| shake(t, 150.0, 4.0));
    assert!(hard.contains(&Act::Fall) && !hard.contains(&Act::Purr));
}

#[test]
fn glides_along_while_busy() {
    for (wide, fast, act) in [(150.0, 4.0, Act::Fall), (35.0, 3.0, Act::Purr)] {
        let mut f = fresh();
        for i in 0..200 {
            if f.anim.act == act {
                break;
            }
            f.step(FRAME, &shake(f64::from(i) * FRAME, wide, fast));
        }
        for i in 0..100 {
            let (q, was) = (f64::from(i) * FRAME * 2.2, f.pos);
            f.step(FRAME, &at(500.0 + 400.0 * q.sin(), 900.0 - 400.0 * q.cos()));
            assert_eq!(f.anim.act, act, "frame {i}");
            assert!(i <= 30 || f.gap < 260.0 && f.pos.distance(was) >= 2.0, "{act:?} frame {i}: {}", f.gap);
        }
    }
}

#[test]
fn naps_when_left_alone() {
    let mut f = fresh();
    assert!(rest(60.0, &mut f).contains(&Act::Sit));
    assert_eq!(f.anim.act, Act::Sleep);
    assert!(go(0.3, &mut f, |_, _| at(530.0, 500.0)).contains(&Act::Wake));
    let mut f = fresh();
    f.allow_sleep = false;
    assert!(!rest(60.0, &mut f).contains(&Act::Sleep));
}

#[test]
fn plays_when_left_alone() {
    let mut f = with(Plaything::Yarn);
    assert!(!rest(8.0, &mut f).contains(&Act::Play), "too soon");
    let seen = rest(40.0, &mut f);
    assert!(seen.contains(&Act::Play) && seen.contains(&Act::Sit) && !seen.contains(&Act::Sleep), "{seen:?}");
    rest(40.0, &mut f);
    assert_eq!(f.anim.act, Act::Sleep, "tired after playing");

    let typing = |_, i: u32| MouseSample { typed: i.is_multiple_of(60), ..still() };
    assert!(!go(60.0, &mut with(Plaything::Fish), typing).contains(&Act::Play));
    assert!(!rest(39.0, &mut with(Plaything::None)).contains(&Act::Play));
}

#[test]
fn drops_the_toy_when_the_mouse_moves() {
    for toy in Plaything::REAL {
        let mut f = with(toy);
        rest(18.0, &mut f);
        assert_eq!((f.anim.act, f.anim.toy), (Act::Play, toy));
        assert!(f.anim.toy_show > 0.95);
        go(0.1, &mut f, |_, _| at(560.0, 500.0));
        assert_ne!(f.anim.act, Act::Play);
        go(0.4, &mut f, |_, _| at(560.0, 500.0));
        assert!(f.anim.toy_show < 0.02);
    }
    let mut f = with(Plaything::Any);
    rest(18.0, &mut f);
    assert!(f.anim.act == Act::Play && Plaything::REAL.contains(&f.anim.toy));
}

#[test]
fn makes_one_sound_per_event() {
    assert_eq!(cues(1.0, |_, i| MouseSample { left_clicks: u32::from(i == 2), ..still() }), [Act::LeftPaw]);
    assert_eq!(cues(1.0, |_, _| MouseSample { scroll: 4.0, ..still() }), [Act::Roll]);
    assert_eq!(cues(1.0, |_, i| MouseSample { volume: (i == 1).then_some(0.5), ..still() }), [Act::Meow]);
    assert_eq!(cues(1.6, |t, _| shake(t, 150.0, 4.0)), [Act::Fall]);
    assert_eq!(cues(60.0, |t, _| at(500.0 + (300.0 * t).min(400.0), 500.0)), []);
}
