//! Decides what the cat does and where it stands.

use crate::maths::{P2, PI, clamp, cos, hypot, sin, wrap_angle};
use crate::pose::{Act, Animator};
use crate::rig::project_ground;
use crate::toys::Plaything;

/// One frame of mouse state. The app reads it from the system, the tests feed a script.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MouseSample {
    pub p: P2,
    /// Held down right now.
    pub left: bool,
    pub right: bool,
    pub other: bool,
    /// New presses since the last frame.
    pub left_clicks: u32,
    pub right_clicks: u32,
    pub other_clicks: u32,
    pub scroll: f64,
    /// Set when the volume just changed.
    pub volume: Option<f32>,
    pub busy: bool,
    /// A menu is open: be small.
    pub small: bool,
    pub typed: bool,
}

impl MouseSample {
    pub fn at(x: f64, y: f64) -> Self {
        Self { p: P2::new(x, y), ..Self::default() }
    }
}

/// Seconds without mouse or keyboard before play begins, and how long it goes on.
#[derive(Clone, Copy, Debug)]
struct Playtime {
    from: f64,
    long: f64,
}

#[derive(Clone, Debug)]
pub struct Follower {
    pub anim: Animator,
    /// The cat's feet.
    pub pos: P2,
    /// Points per rig unit.
    pub size: f64,
    pub allow_sleep: bool,
    /// What it plays with when nothing happens.
    pub toy: Plaything,
    /// 1 is full size. Less over open menus.
    pub shrink: f64,
    /// Seconds since the mouse did anything, and since the mouse or the keyboard did.
    pub idle: f64,
    pub calm: f64,
    /// How far the feet are from the pointer.
    pub gap: f64,
    /// Set for the one frame where a move with a sound begins.
    pub cue: Option<Act>,
    last: Option<P2>,
    /// Dragged behind the pointer like a leash, so the cat faces where it is going.
    trail: Option<P2>,
    down_at: Option<P2>,
    dragging: bool,
    velocity: f64,
    wanted: f32,
    scroll_idle: f64,
    /// Left-right reversals: when, and how fast the stroke before was.
    reversals: Vec<(f64, f64)>,
    dir_x: f64,
    run_x: f64,
    run_start: f64,
    clock: f64,
    cooldown: f64,
    next_stretch: f64,
    playtime: Playtime,
}

/// How far from the feet the paws reach.
const REACH: f32 = 33.0;

/// The share of a gap that closes in `dt` seconds.
fn ease(rate: f64, dt: f64) -> f64 {
    1.0 - (-rate * dt).exp()
}

impl Follower {
    pub fn new(seed: u64) -> Self {
        Self {
            anim: Animator::new(seed),
            pos: P2::new(400.0, 400.0),
            size: 1.0,
            allow_sleep: true,
            toy: Plaything::None,
            shrink: 1.0,
            idle: 0.0,
            calm: 0.0,
            gap: 0.0,
            cue: None,
            last: None,
            trail: None,
            down_at: None,
            dragging: false,
            velocity: 0.0,
            wanted: -2.3,
            scroll_idle: 9.0,
            reversals: Vec::new(),
            dir_x: 0.0,
            run_x: 0.0,
            run_start: 0.0,
            clock: 0.0,
            cooldown: 0.0,
            next_stretch: 14.0,
            playtime: Playtime { from: 12.0, long: 15.0 },
        }
    }

    /// Puts the cat somewhere at once, for example after moving to a screen with another zoom level.
    pub fn jump(&mut self, p: P2) {
        self.pos = p;
        self.last = Some(p);
        self.trail = None;
    }

    pub fn step(&mut self, dt: f64, m: &MouseSample) {
        self.clock += dt;
        self.cooldown -= dt;
        self.cue = None;
        let from = self.last.replace(m.p).unwrap_or(m.p);
        let dx = m.p.x - from.x;
        self.rest(dt, m, m.p.distance(from) > 0.5);
        self.shrink += ((if m.small { 0.62 } else { 1.0 }) - self.shrink) * ease(12.0, dt);
        let shake = self.shaken(dx, dt, m.left);
        let (unit, err) = self.follow(dt, m);
        self.choose(dt, m, shake, unit, err);

        let a = &mut self.anim;
        a.gait = if a.act == Act::Run { (unit / 120.0).clamp(2.0, 3.4) } else { (unit / 55.0).clamp(1.1, 2.6) } as f32;
        if m.scroll != 0.0 {
            let speed = clamp(m.scroll.abs() as f32 * 1.1 + 4.0, 4.0, 16.0);
            a.roll_speed = if m.scroll > 0.0 { -speed } else { speed };
        }
        a.step(dt as f32);
    }

    /// Keeps track of how long nothing has happened.
    fn rest(&mut self, dt: f64, m: &MouseSample, moved: bool) {
        let was = self.idle;
        let rng = &mut self.anim.rng;
        if moved || m.left_clicks + m.right_clicks + m.other_clicks > 0 || m.scroll != 0.0 {
            self.idle = 0.0;
        } else {
            self.idle += dt;
        }
        if self.idle < was {
            self.next_stretch = rng.range(12.0, 17.0);
        }
        if self.idle == 0.0 || m.typed {
            if self.calm > 0.0 {
                self.playtime = Playtime { from: rng.range(11.0, 14.0), long: rng.range(14.0, 20.0) };
            }
            self.calm = 0.0;
        } else {
            self.calm += dt;
        }
    }

    /// Several quick left-right reversals. Speed tells petting from shaking.
    fn shaken(&mut self, dx: f64, dt: f64, held: bool) -> Option<Act> {
        let clock = self.clock;
        if dx != 0.0 {
            if dx * self.dir_x < 0.0 {
                let (length, time) = (self.run_x.abs(), clock - self.run_start);
                if length > 14.0 && time < 0.6 {
                    self.reversals.push((clock, length / time.max(0.01)));
                }
                self.run_x = 0.0;
                self.run_start = clock;
            }
            if self.run_x == 0.0 {
                self.run_start = clock - dt;
            }
            self.run_x += dx;
            self.dir_x = dx;
        }
        self.reversals.retain(|(at, _)| clock - at <= 1.3);
        if self.reversals.len() < 5 || self.cooldown > 0.0 || held {
            return None;
        }
        let speed = self.reversals.iter().map(|r| r.1).sum::<f64>() / self.reversals.len() as f64;
        self.reversals.clear();
        self.cooldown = 3.0;
        Some(if speed > 1100.0 { Act::Fall } else { Act::Purr })
    }

    /// Turns and walks until the paws are just behind the pointer.
    /// Returns the speed in rig units per second, and how far there still was to go.
    fn follow(&mut self, dt: f64, m: &MouseSample) -> (f64, f64) {
        let k = self.size * self.shrink;
        let act = self.anim.act;
        self.gap = m.p.distance(self.pos);

        let tail = self.trail.unwrap_or(m.p);
        let (px, py) = (m.p.x - tail.x, m.p.y - tail.y);
        let (leash, reach) = (hypot(px, py), 12.0 * k);
        self.trail = Some(tail);
        if leash > reach {
            self.trail = Some(P2::new(m.p.x - px / leash * reach, m.p.y - py / leash * reach));
            self.wanted = (py / 0.62).atan2(px) as f32;
        } else if self.idle > 0.35 && !m.left && act != Act::Fall && act != Act::Purr {
            // Settle facing the viewer, so the body never hides what the pointer is on for long.
            self.wanted = if cos(self.wanted) <= 0.0 { -2.35 } else { -0.8 };
        }

        let locked = matches!(act, Act::Fall | Act::Purr) && !self.anim.finished();
        let (a, wanted) = (&mut self.anim, self.wanted);
        if locked {
            a.turn_rate = 0.0;
        } else {
            let mut turn = wrap_angle(wanted - a.heading);
            // Turn around through the front, so the face stays in view.
            if turn.abs() > 2.2 && sin(wanted) < 0.4 && sin(a.heading + turn / 2.0) > 0.1 {
                turn -= if turn > 0.0 { 2.0 * PI } else { -2.0 * PI };
            }
            let most = dt as f32 * 15.0;
            let now = clamp(turn * ease(18.0, dt) as f32, -most, most);
            a.heading = wrap_angle(a.heading + now);
            a.turn_rate += (now / dt as f32 - a.turn_rate) * ease(20.0, dt) as f32;
        }

        let paw = project_ground(cos(a.heading) * REACH, sin(a.heading) * REACH);
        let ex = m.p.x - f64::from(paw.x) * k - self.pos.x;
        let ey = m.p.y - (f64::from(paw.y) * k - 1.0) - self.pos.y;
        let err = hypot(ex, ey);
        // Busy spinning or purring: stay put, but glide along if the pointer leaves.
        let pull = if locked { (1.0 - 90.0 / err.max(1.0)).max(0.0) } else { 1.0 };
        let mut speed = 0.0;
        if pull > 0.0 {
            let f = ease(if m.left { 22.0 } else { 11.0 }, dt) * pull;
            self.pos.x += ex * f;
            self.pos.y += ey * f;
            speed = err * f / dt;
        }
        let unit = speed / k;
        let push = (unit - self.velocity) * ease(9.0, dt);
        self.velocity += push;
        a.push = clamp((push / dt) as f32 / 2200.0, -1.0, 1.0);
        (unit, err)
    }

    fn hit(&mut self, a: Act) {
        self.anim.play(a, true);
        self.cue = Some(a);
    }

    /// Picks the move, most urgent first.
    fn choose(&mut self, dt: f64, m: &MouseSample, shake: Option<Act>, unit: f64, err: f64) {
        let k = self.size * self.shrink;
        let act = self.anim.act;
        self.anim.held = m.left || m.right || m.other;
        if m.left_clicks > 0 {
            self.down_at = Some(m.p);
        }
        if !m.left {
            self.down_at = None;
            self.dragging = false;
        } else if self.down_at.is_some_and(|d| m.p.distance(d) > 6.0) {
            self.dragging = true;
        }
        self.scroll_idle = if m.scroll != 0.0 { 0.0 } else { self.scroll_idle + dt };
        let moving = unit > 26.0 || err > 9.0 * k;
        let can_leave = matches!(act, Act::Stretch | Act::Wake) && moving && self.gap > 70.0 * k;
        let unfinished = act.duration().is_some() && !self.anim.finished() && !can_leave;

        if let Some(s) = shake {
            if s == Act::Fall {
                self.anim.heading = if cos(self.anim.heading) <= 0.0 { -2.75 } else { -0.4 };
                self.wanted = self.anim.heading;
            }
            self.hit(s);
        } else if m.left_clicks > 0 {
            self.hit(Act::LeftPaw);
        } else if m.right_clicks > 0 {
            self.hit(Act::RightPaw);
        } else if m.other_clicks > 0 {
            self.hit(Act::BothPaws);
        } else if self.dragging {
            self.anim.play(Act::Drag, false);
        } else if let Some(v) = m.volume {
            self.anim.loudness = v;
            self.hit(Act::Meow);
            if act == Act::Meow {
                self.anim.step(0.13); // already talking: skip the pop-in
            }
        } else if unfinished {
            // Let it end first.
        } else if self.scroll_idle < 0.32 && (m.scroll != 0.0 || act == Act::Roll) {
            if act != Act::Roll {
                self.cue = Some(Act::Roll);
            }
            self.anim.play(Act::Roll, false);
        } else if moving {
            let next = if act == Act::Sleep && self.anim.t > 3.0 && self.gap < 90.0 * k {
                Act::Wake
            } else if unit > (if act == Act::Run { 190.0 } else { 260.0 }) {
                Act::Run
            } else {
                Act::Walk
            };
            self.anim.play(next, false);
        } else if m.busy {
            self.anim.play(Act::Loading, false);
        } else {
            self.pass_time(act);
        }
    }

    /// Nothing is going on.
    fn pass_time(&mut self, act: Act) {
        let toy = self.toy != Plaything::None;
        let Playtime { from, long } = self.playtime;
        if act == Act::Sleep && self.idle < 0.1 {
            self.anim.play(Act::Wake, false);
        } else if self.allow_sleep && self.idle > (if toy { 80.0 } else { 40.0 }) {
            self.anim.play(Act::Sleep, false);
        } else if toy && self.calm > from {
            self.anim.toys = self.toy;
            if self.calm < from + long {
                self.anim.play(Act::Play, false);
            } else {
                let rng = &mut self.anim.rng;
                self.playtime = Playtime { from: self.calm + rng.range(8.0, 14.0), long: rng.range(14.0, 20.0) };
                self.anim.play(Act::Sit, false);
            }
        } else if self.idle > self.next_stretch.max(6.0) {
            self.next_stretch = self.idle + self.anim.rng.range(14.0, 24.0);
            self.anim.play(Act::Stretch, true);
        } else if self.idle > 6.0 {
            self.anim.play(Act::Sit, false);
        } else {
            self.anim.play(Act::Idle, false);
        }
    }
}
