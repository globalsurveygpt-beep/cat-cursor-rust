//! The moves: how the cat holds its body, and the springs that carry it from one move to the next.

use crate::maths::{PI, V3, clamp, clamp01, cos, exp, frac, sin, smooth, wrap_angle};
use crate::named::named;
use crate::rng::Rng;
use crate::toys::Plaything;

named! {
    /// Everything the cat can be doing.
    Act {
        Idle = "idle", Walk = "walk", Run = "run", Sit = "sit", Loading = "loading", Sleep = "sleep", Wake = "wake",
        LeftPaw = "leftPaw", RightPaw = "rightPaw", BothPaws = "bothPaws", Drag = "drag", Fall = "fall", Purr = "purr",
        Stretch = "stretch", Meow = "meow", Roll = "roll", Play = "play",
    }
}

impl Act {
    /// Length of one play in seconds. `None` lasts as long as the situation does.
    pub const fn duration(self) -> Option<f32> {
        match self {
            Act::LeftPaw | Act::RightPaw => Some(0.42),
            Act::BothPaws => Some(0.5),
            Act::Fall => Some(2.6),
            Act::Purr => Some(2.0),
            Act::Stretch => Some(1.3),
            Act::Wake => Some(0.9),
            Act::Meow => Some(1.1),
            _ => None,
        }
    }
    pub const fn is_tap(self) -> bool {
        matches!(self, Act::LeftPaw | Act::RightPaw | Act::BothPaws)
    }
}

/// The numbers are what the shader expects.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EyeMode {
    Open = 0,
    Happy = 1,
    Closed = 2,
    Dizzy = 3,
}

/// Joint positions in cat space, where a standing cat is about 100 tall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub hip: V3,
    pub chest: V3,
    pub head: V3,
    /// Paws: front left, front right, hind left, hind right.
    pub fl: V3,
    pub fr: V3,
    pub hl: V3,
    pub hr: V3,
    pub tail_base: V3,
    pub head_yaw: f32,
    pub head_pitch: f32,
    pub head_roll: f32,
    pub ear_back: f32,
    pub tail_up: f32,
    pub tail_curl: f32,
    pub tail_side: f32,
    pub tail_side_curl: f32,
    pub roll_x: f32,
    pub roll_y: f32,
    pub lift: f32,
    pub hip_r: f32,
    pub chest_r: f32,
    pub eye_open: f32,
    pub mouth: f32,
    pub tuck: f32,
    /// Above 0 is tall and thin, below 0 short and wide.
    pub squash: f32,
    pub tail_wave: f32,
}

const fn v(x: f32, y: f32, z: f32) -> V3 {
    V3::new(x, y, z)
}
const fn all(x: f32) -> V3 {
    V3::new(x, x, x)
}

impl Pose {
    /// How many numbers a pose is made of.
    pub const LEN: usize = 42;

    pub const REST: Self = Self {
        hip: v(-17.0, 0.0, 33.0),
        chest: v(11.0, 0.0, 34.0),
        head: v(23.0, 0.0, 58.0),
        fl: v(13.0, 7.0, 5.0),
        fr: v(13.0, -7.0, 5.0),
        hl: v(-20.0, 7.5, 5.0),
        hr: v(-20.0, -7.5, 5.0),
        tail_base: v(-11.0, 0.0, 7.0),
        head_yaw: 0.0,
        head_pitch: 0.24,
        head_roll: 0.0,
        ear_back: 0.0,
        tail_up: 0.98,
        tail_curl: 0.135,
        tail_side: 0.0,
        tail_side_curl: 0.0,
        roll_x: 0.0,
        roll_y: 0.0,
        lift: 0.0,
        hip_r: 14.5,
        chest_r: 13.5,
        eye_open: 1.0,
        mouth: 0.0,
        tuck: 0.0,
        squash: 0.0,
        tail_wave: 0.1,
    };
    const STILL: Self = Self::from_values([0.0; Self::LEN]);

    /// How fast each joint follows its target. Loose parts are slowest.
    const SPEED: [f32; Self::LEN] = Self {
        hip: all(1.0),
        chest: all(1.0),
        head: all(0.82),
        fl: all(1.5),
        fr: all(1.5),
        hl: all(1.5),
        hr: all(1.5),
        tail_base: all(1.0),
        head_yaw: 0.8,
        head_pitch: 0.8,
        head_roll: 0.7,
        ear_back: 0.95,
        tail_up: 0.55,
        tail_curl: 0.42,
        tail_side: 0.5,
        tail_side_curl: 0.4,
        roll_x: 0.8,
        roll_y: 0.8,
        lift: 1.0,
        hip_r: 1.0,
        chest_r: 1.0,
        eye_open: 2.0,
        mouth: 1.4,
        tuck: 1.2,
        squash: 0.9,
        tail_wave: 0.6,
    }
    .values();

    /// How much each joint swings past its target. 1 is not at all.
    const CALM: [f32; Self::LEN] = Self {
        hip: all(0.68),
        chest: all(0.68),
        head: all(0.55),
        fl: all(1.0),
        fr: all(1.0),
        hl: all(1.0),
        hr: all(1.0),
        tail_base: all(1.0),
        head_yaw: 0.6,
        head_pitch: 0.5,
        head_roll: 0.5,
        ear_back: 0.35,
        tail_up: 0.75,
        tail_curl: 0.7,
        tail_side: 0.5,
        tail_side_curl: 0.55,
        roll_x: 0.8,
        roll_y: 1.0,
        lift: 0.8,
        hip_r: 0.6,
        chest_r: 0.6,
        eye_open: 1.0,
        mouth: 0.7,
        tuck: 1.0,
        squash: 0.34,
        tail_wave: 1.0,
    }
    .values();

    /// Every number of the pose in a fixed order.
    #[rustfmt::skip]
    pub const fn values(&self) -> [f32; Self::LEN] {
        let p = self;
        [
            p.hip.x, p.hip.y, p.hip.z, p.chest.x, p.chest.y, p.chest.z, p.head.x, p.head.y, p.head.z,
            p.fl.x, p.fl.y, p.fl.z, p.fr.x, p.fr.y, p.fr.z, p.hl.x, p.hl.y, p.hl.z, p.hr.x, p.hr.y, p.hr.z,
            p.tail_base.x, p.tail_base.y, p.tail_base.z,
            p.head_yaw, p.head_pitch, p.head_roll, p.ear_back, p.tail_up, p.tail_curl, p.tail_side, p.tail_side_curl,
            p.roll_x, p.roll_y, p.lift, p.hip_r, p.chest_r, p.eye_open, p.mouth, p.tuck, p.squash, p.tail_wave,
        ]
    }
    #[rustfmt::skip]
    pub const fn from_values(a: [f32; Self::LEN]) -> Self {
        Self {
            hip: v(a[0], a[1], a[2]), chest: v(a[3], a[4], a[5]), head: v(a[6], a[7], a[8]),
            fl: v(a[9], a[10], a[11]), fr: v(a[12], a[13], a[14]), hl: v(a[15], a[16], a[17]), hr: v(a[18], a[19], a[20]),
            tail_base: v(a[21], a[22], a[23]),
            head_yaw: a[24], head_pitch: a[25], head_roll: a[26], ear_back: a[27],
            tail_up: a[28], tail_curl: a[29], tail_side: a[30], tail_side_curl: a[31],
            roll_x: a[32], roll_y: a[33], lift: a[34], hip_r: a[35], chest_r: a[36],
            eye_open: a[37], mouth: a[38], tuck: a[39], squash: a[40], tail_wave: a[41],
        }
    }

    /// Moves the pose towards `goal` as if every joint hung on a spring. `motion` is how fast each joint is moving.
    fn spring(&mut self, motion: &mut Self, goal: &Self, rate: f32, dt: f32) {
        let steps = ((dt * 240.0).ceil() as i32).max(1);
        let h = dt / steps as f32;
        let (mut x, mut u, g) = (self.values(), motion.values(), goal.values());
        for i in 0..Self::LEN {
            let w = rate * Self::SPEED[i];
            for _ in 0..steps {
                u[i] = (u[i] + w * w * h * (g[i] - x[i])) / (1.0 + 2.0 * Self::CALM[i] * w * h);
                x[i] += u[i] * h;
            }
        }
        *self = Self::from_values(x);
        *motion = Self::from_values(u);
    }
}

/// Turns "what the cat is doing" into a pose, blending smoothly between moves.
#[derive(Clone, Debug)]
pub struct Animator {
    pub act: Act,
    /// Seconds since the move began, and since the animator was made.
    pub t: f32,
    pub time: f32,
    pub pose: Pose,
    motion: Pose,
    /// Set by the follower: turning speed, and speeding up (+) or braking (-).
    pub turn_rate: f32,
    pub push: f32,
    /// Ground angle. 0 is right, -PI/2 towards the viewer.
    pub heading: f32,
    /// Where in the walk cycle, 0 to 1, and cycles per second.
    pub phase: f32,
    pub gait: f32,
    /// The button is still down: keep the paw on the ground.
    pub held: bool,
    pub roll_angle: f32,
    pub roll_speed: f32,
    pub loudness: f32,
    /// Lifts a cape. 0 hangs, 1 flies straight back.
    pub wind: f32,
    blink_at: f32,
    twitch_at: f32,
    /// What it may play with, and the toy in use.
    pub toys: Plaything,
    pub toy: Plaything,
    /// The toy pops in, and shrinks away when play stops.
    pub toy_time: f32,
    pub toy_show: f32,
    pub rng: Rng,
}

impl Animator {
    pub fn new(seed: u64) -> Self {
        Self {
            act: Act::Idle,
            t: 0.0,
            time: 0.0,
            pose: Pose::REST,
            motion: Pose::STILL,
            turn_rate: 0.0,
            push: 0.0,
            heading: -2.3,
            phase: 0.0,
            gait: 1.3,
            held: false,
            roll_angle: 0.0,
            roll_speed: 5.0,
            loudness: 0.7,
            wind: 0.0,
            blink_at: 2.0,
            twitch_at: 3.0,
            toys: Plaything::Yarn,
            toy: Plaything::Yarn,
            toy_time: 0.0,
            toy_show: 0.0,
            rng: Rng::new(seed),
        }
    }

    pub fn finished(&self) -> bool {
        self.act.duration().is_some_and(|d| self.t >= d)
    }

    /// Begins a move. The one already under way goes on, unless `restart` is set.
    pub fn play(&mut self, a: Act, restart: bool) {
        if a == self.act && !restart {
            return;
        }
        // A kick of squash and stretch sells the change of move.
        self.motion.squash += match (self.act, a) {
            (Act::Run, Act::Idle | Act::Walk) | (Act::Roll, _) => -2.6,
            (_, Act::Run) => -1.6,
            (_, Act::Sit | Act::Sleep) => -1.4,
            (_, Act::Meow | Act::Purr) => 1.8,
            (_, Act::BothPaws) => 2.4,
            (_, Act::Stretch | Act::Wake) => 1.0,
            _ => 0.0,
        };
        self.act = a;
        self.t = 0.0;
        if a == Act::Roll {
            self.roll_angle = 0.0;
        }
        if a == Act::Play {
            self.toy = self.toys.pick(&mut self.rng);
        }
    }

    /// Jumps to a moment of the move, without any blending. For still pictures.
    pub fn seek(&mut self, t: f32) {
        self.t = t;
        self.time = t;
        self.toy_time = t;
        self.toy_show = if self.act == Act::Play { 1.0 } else { 0.0 };
        self.phase = t * self.gait;
        self.roll_angle = t * self.roll_speed;
        self.wind = match self.act {
            Act::Run => 1.0,
            Act::Walk => 0.45,
            _ => 0.0,
        };
        self.pose = self.target();
        self.motion = Pose::STILL;
    }

    pub fn step(&mut self, dt: f32) {
        self.time += dt;
        let wind = match self.act {
            Act::Run => 1.0,
            Act::Walk | Act::Drag => 0.45,
            Act::Fall => 0.7,
            _ => 0.0,
        };
        self.wind += (wind - self.wind) * (1.0 - exp(-7.0 * dt));
        // While the button is held, freeze the tap at the moment of contact.
        if self.held && self.act.is_tap() && self.t > 0.16 {
            self.t = 0.16;
        } else {
            self.t += dt;
        }
        if let Some(d) = self.act.duration() {
            self.t = self.t.min(d);
        }
        let playing = self.act == Act::Play;
        if playing {
            self.toy_time = self.t;
        }
        let (show, pace) = if playing { (1.0, 9.0) } else { (0.0, 16.0) };
        self.toy_show += (show - self.toy_show) * (1.0 - exp(-pace * dt));
        self.phase = frac(self.phase + self.gait * dt);
        if self.act == Act::Roll {
            self.roll_angle += self.roll_speed * dt;
        }
        if self.time > self.blink_at + 0.16 {
            self.blink_at = self.time + self.rng.range(1.8, 4.5) as f32;
        }
        if self.time > self.twitch_at + 0.25 {
            self.twitch_at = self.time + self.rng.range(2.5, 6.0) as f32;
        }
        let rate = match self.act {
            Act::LeftPaw | Act::RightPaw | Act::BothPaws => 46.0,
            Act::Walk | Act::Run | Act::Drag | Act::Roll => 34.0,
            Act::Sleep | Act::Sit | Act::Loading => 11.0,
            Act::Play => 24.0,
            _ => 19.0,
        };
        // Whole-body rotations wrap, so unwind them before blending back.
        if self.act != Act::Roll && self.pose.roll_y.abs() > PI {
            self.pose.roll_y = wrap_angle(self.pose.roll_y);
            self.motion.roll_y = 0.0;
        }
        let goal = self.target();
        self.pose.spring(&mut self.motion, &goal, rate, dt.min(0.05));
        let p = &mut self.pose;
        if self.act == Act::Roll {
            p.roll_y = goal.roll_y;
            self.motion.roll_y = 0.0;
        }
        p.squash = clamp(p.squash, -0.22, 0.2);
        p.eye_open = clamp01(p.eye_open);
        p.mouth = p.mouth.max(0.0);
        p.tuck = clamp01(p.tuck);
        p.ear_back = clamp(p.ear_back, -0.15, 1.0);
        if self.act != Act::Roll {
            p.tail_up = p.tail_up.max(-0.35);
            p.tail_curl = p.tail_curl.max(-0.12);
        }
    }

    pub fn eyes(&self) -> EyeMode {
        let closed = match self.act {
            Act::Purr | Act::Meow => return EyeMode::Happy,
            Act::Play if self.toy.happy(self.t) => return EyeMode::Happy,
            Act::Fall => return EyeMode::Dizzy,
            Act::Sleep => self.t > 0.8,
            Act::Wake => self.t < 0.55,
            Act::Stretch => self.t > 0.35 && self.t < 0.95,
            _ => false,
        };
        if closed { EyeMode::Closed } else { EyeMode::Open }
    }

    /// Extra turn on top of the heading: spinning, or turning while purring.
    pub fn spin(&self) -> f32 {
        match self.act {
            Act::Purr => smooth(self.t / 2.0) * 2.0 * PI,
            Act::Fall => smooth(self.t / 0.8) * 4.0 * PI,
            _ => 0.0,
        }
    }

    fn view_side(&self) -> f32 {
        if cos(self.heading) <= 0.0 { 1.0 } else { -1.0 }
    }

    fn target(&self) -> Pose {
        let mut p = Pose::REST;
        let (t, time, act) = (self.t, self.time, self.act);
        match act {
            Act::Idle | Act::Purr | Act::Meow | Act::LeftPaw | Act::RightPaw | Act::BothPaws => {
                let breathe = sin(time * 2.4);
                p.head.z += breathe * 0.7;
                p.chest.z += breathe * 0.4;
                p.tail_up += sin(time * 1.7) * 0.14;
                p.tail_curl += sin(time * 1.7 - 0.9) * 0.1;
                p.tail_side = sin(time * 1.1) * 0.3;
            }
            Act::Walk => walk(&mut p, self.phase),
            Act::Run => run(&mut p, self.phase),
            Act::Sit => sit(&mut p, time),
            Act::Play => self.toy.pose(&mut p, t),
            Act::Loading => {
                sit(&mut p, time);
                p.head_roll = sin(time * 2.6) * 0.2;
                p.head.y = -sin(time * 2.6) * 2.5;
            }
            Act::Sleep if t < 0.45 => sit(&mut p, time),
            Act::Sleep => loaf(&mut p, time),
            Act::Wake if t < 0.12 => loaf(&mut p, time),
            Act::Wake if t < 0.65 => bow(&mut p),
            Act::Wake => {}
            Act::Stretch => {
                if t < 1.1 {
                    bow(&mut p);
                    p.tail_up += sin(time * 6.0) * 0.1;
                }
            }
            Act::Drag => {
                walk(&mut p, self.phase);
                let (hl, hr) = (p.hl, p.hr);
                bow(&mut p);
                (p.hl, p.hr) = (hl, hr);
                p.hip = v(-13.0, 0.0, 35.0);
                p.chest = v(15.0, 0.0, 24.0);
                p.head = v(25.0, 0.0, 41.0);
                p.fl = v(32.0, 5.0, 7.0);
                p.fr = v(32.0, -5.0, 7.0);
            }
            Act::Roll => {
                p.hip = v(-6.0, 0.0, 21.0);
                p.chest = v(6.0, 0.0, 23.0);
                p.head = v(9.0, 0.0, 27.0);
                p.hip_r = 18.5;
                p.chest_r = 18.0;
                p.fl = v(12.0, 5.0, 11.0);
                p.fr = v(12.0, -5.0, 11.0);
                p.hl = v(3.0, 7.0, 7.0);
                p.hr = v(3.0, -7.0, 7.0);
                p.head_pitch = -0.7;
                p.ear_back = 0.8;
                p.tuck = 1.0;
                p.tail_base = v(-13.0, 0.0, -4.0);
                p.tail_up = -1.2;
                p.tail_curl = 0.62;
                p.tail_wave = 0.0;
                p.roll_y = self.roll_angle;
            }
            Act::Fall => {
                p.tail_up = 0.5;
                if t < 0.8 {
                    run(&mut p, self.phase);
                    p.head.z += 4.0;
                } else if t < 2.15 {
                    // On its back, paws in the air.
                    let k = sin(time * 9.0) * 1.5;
                    p.roll_x = PI * 0.9;
                    p.lift = 2.0;
                    p.hip = v(-16.0, 0.0, 33.0);
                    p.chest = v(12.0, 0.0, 34.0);
                    p.head = v(34.0, 0.0, 37.0);
                    p.head_pitch = -0.85;
                    p.head_yaw = 0.35 * self.view_side();
                    p.fl = v(14.0 + k, 8.0, 1.0);
                    p.fr = v(10.0 - k, -8.0, 1.0);
                    p.hl = v(-20.0 - k, 8.0, 1.0);
                    p.hr = v(-16.0 + k, -8.0, 1.0);
                    p.tail_up = 0.0;
                    p.tail_curl = 0.02;
                } else {
                    loaf(&mut p, time);
                    p.head.z += 8.0;
                }
            }
        }

        match act {
            Act::LeftPaw | Act::RightPaw | Act::BothPaws => tap(&mut p, act, t),
            Act::Meow => {
                let k = smooth(t / 0.12) * (1.0 - smooth((t - 0.8) / 0.25));
                p.squash = 0.07 * k;
                p.head_pitch = 0.24 + 0.3 * k;
                p.head.z += 3.0 * k;
                p.mouth = k;
                p.ear_back = 0.35 * k;
            }
            Act::Purr => {
                p.head.y = sin(time * 40.0) * 0.5;
                p.hip.y = -sin(time * 40.0) * 0.5;
                p.head_pitch = 0.22;
                let f = self.phase;
                p.fl += foot(f, 3.0, 4.0);
                p.hr += foot(f, 3.0, 4.0);
                p.fr += foot(f + 0.5, 3.0, 4.0);
                p.hl += foot(f + 0.5, 3.0, 4.0);
            }
            _ => {}
        }

        // At rest, look towards the person at the screen, and keep the resting tail on the visible side.
        let look = wrap_angle(-PI / 2.0 - self.heading);
        match act {
            Act::Sit | Act::Loading | Act::Sleep => {
                p.head_yaw = clamp(look, -0.5, 0.5);
                p.tail_side *= self.view_side();
                p.tail_side_curl *= self.view_side();
            }
            Act::Idle => p.head_yaw = clamp(look, -0.25, 0.25),
            _ => {}
        }
        if matches!(act, Act::Idle | Act::Walk | Act::Run) {
            let (lean, bend) = (self.push * 6.0, clamp(self.turn_rate * 0.09, -1.0, 1.0));
            p.chest.x -= lean * 0.4;
            p.head.x -= lean;
            p.head.z -= lean.abs() * 0.3;
            p.hip.z -= (-lean).max(0.0) * 0.6;
            p.ear_back += self.push.max(0.0) * 0.5;
            p.tail_up -= self.push * 0.12;
            p.tail_side -= bend * 0.8;
            p.tail_side_curl -= bend * 0.05;
            p.head_yaw += bend * 0.35;
            p.head_roll -= bend * 0.16;
            p.head.y += bend * 3.0;
            p.hip.y -= bend * 2.0;
        }
        if matches!(act, Act::Idle | Act::Sit | Act::Walk | Act::Loading | Act::Play) {
            if time > self.blink_at {
                p.eye_open = 0.0;
            }
            if time > self.twitch_at {
                p.ear_back += 0.3;
            }
        }
        p
    }
}

/// Where a paw is in the walk cycle: on the ground going back, then lifted forward.
fn foot(p: f32, amp: f32, lift: f32) -> V3 {
    let p = frac(p);
    if p < 0.55 {
        return v(amp * (1.0 - 2.0 * p / 0.55), 0.0, 0.0);
    }
    let q = (p - 0.55) / 0.45;
    v(amp * (-1.0 + 2.0 * smooth(q)), 0.0, lift * sin(PI * q))
}

/// Lifts a paw, or both, and slaps it down on the pointer.
fn tap(p: &mut Pose, act: Act, t: f32) {
    let both = act == Act::BothPaws;
    if t < 0.07 {
        let up = v(25.0, 0.0, 32.0);
        p.squash = 0.07;
        if both {
            p.lift = 9.0;
            p.fl = up + v(4.0, 6.0, -6.0);
            p.fr = up + v(4.0, -6.0, -6.0);
            p.chest.z += 6.0;
            p.head.z += 5.0;
        } else {
            p.chest.z += 4.0;
            p.head += v(-2.0, 0.0, 4.0);
            if act == Act::LeftPaw {
                p.fl = up + v(0.0, 7.0, 0.0);
            } else {
                p.fr = up + v(0.0, -7.0, 0.0);
            }
        }
    } else if t < 0.3 {
        p.chest = v(16.0, 0.0, 26.0);
        p.head = v(28.0, 0.0, 45.0);
        p.head_pitch = 0.05;
        if both || act == Act::LeftPaw {
            p.fl = v(32.0, 4.0, 5.0);
        }
        if both || act == Act::RightPaw {
            p.fr = v(32.0, -4.0, 5.0);
        }
        p.tail_up = 1.5;
        p.squash = if both { -0.12 } else { -0.07 };
    }
}

fn walk(p: &mut Pose, phase: f32) {
    let (a, w) = (11.0, phase * 2.0 * PI);
    p.fl += foot(phase, a, 8.0);
    p.hr += foot(phase + 0.08, a, 7.0);
    p.fr += foot(phase + 0.5, a, 8.0);
    p.hl += foot(phase + 0.58, a, 7.0);
    let bob = sin(w * 2.0) * 1.6;
    p.hip.z += bob;
    p.chest.z -= bob * 0.6;
    p.head.z -= bob * 0.5;
    p.head.x += sin(w * 2.0 + 0.6) * 0.9;
    p.hip.y = sin(w) * 1.2;
    p.chest.y = -sin(w);
    p.tail_up = 0.95 + sin(w * 2.0) * 0.07;
    p.tail_side = sin(w) * 0.32;
    p.tail_curl = 0.15;
    p.tail_wave = 0.14;
    p.squash = sin(w * 2.0 + 0.5) * 0.022;
    p.head_roll = sin(w) * 0.045;
}

fn run(p: &mut Pose, phase: f32) {
    let w = phase * 2.0 * PI;
    let (s, c) = (sin(w), cos(w));
    p.hip = v(-18.0 - s * 4.0, 0.0, 29.0 + c * 4.0);
    p.chest = v(12.0 + s * 4.0, 0.0, 30.0 - c * 3.0);
    p.head = v(27.0 + s * 3.0, 0.0, 50.0 - c * 2.5);
    p.lift = s.max(0.0) * 7.0;
    p.fl = v(14.0 + s * 20.0, 6.0, 5.0 + c.max(0.0) * 9.0);
    p.fr = v(14.0 + sin(w - 0.5) * 20.0, -6.0, 5.0 + cos(w - 0.5).max(0.0) * 9.0);
    p.hl = v(-17.0 - s * 19.0, 6.5, 5.0 + (-c).max(0.0) * 7.0);
    p.hr = v(-17.0 - sin(w - 0.4) * 19.0, -6.5, 5.0 + (-cos(w - 0.4)).max(0.0) * 7.0);
    p.squash = s * 0.05;
    p.tail_up = 0.6 + c * 0.2;
    p.tail_curl = 0.07 + s * 0.05;
    p.tail_wave = 0.16;
    p.ear_back = 0.35;
    p.hip_r = 13.5;
    p.chest_r = 12.5;
}

fn sit(p: &mut Pose, time: f32) {
    let b = sin(time * 2.1);
    p.hip = v(-8.0, 0.0, 17.0);
    p.chest = v(4.0, 0.0, 38.0 + b * 0.5);
    p.head = v(9.0, 0.0, 63.0 + b * 0.8);
    p.hip_r = 18.5 + b * 0.2;
    p.chest_r = 14.5;
    p.fl = v(12.0, 5.0, 5.0);
    p.fr = v(12.0, -5.0, 5.0);
    p.hl = v(5.0, 11.0, 5.0);
    p.hr = v(5.0, -11.0, 5.0);
    p.tail_base = v(-13.0, 0.0, -10.0);
    p.tail_up = -0.1;
    p.tail_curl = 0.07 + sin(time * 1.3).max(0.0) * 0.09;
    p.tail_side = 0.85 + sin(time * 0.9) * 0.12;
    p.tail_side_curl = 0.25 + sin(time * 0.9 - 0.8) * 0.07;
    p.tail_wave = 0.0;
}

fn loaf(p: &mut Pose, time: f32) {
    let b = sin(time * 1.6);
    p.hip = v(-12.0, 0.0, 15.0 + b * 0.5);
    p.chest = v(6.0, 0.0, 14.0);
    p.head = v(17.0, 3.0, 20.0 + b * 0.5);
    p.hip_r = 16.0 + b * 0.5;
    p.chest_r = 14.0;
    p.fl = v(14.0, 7.0, 5.0);
    p.fr = v(14.0, -7.0, 5.0);
    p.hl = v(-6.0, 11.0, 5.0);
    p.hr = v(-6.0, -11.0, 5.0);
    p.head_pitch = 0.1;
    p.head_roll = 0.13;
    p.tail_base = v(-13.0, 0.0, -9.0);
    p.tail_up = 0.0;
    p.tail_curl = 0.0;
    p.tail_side = 1.0;
    p.tail_side_curl = 0.42;
    p.tail_wave = 0.0;
}

fn bow(p: &mut Pose) {
    p.hip = v(-14.0, 0.0, 37.0);
    p.chest = v(15.0, 0.0, 19.0);
    p.head = v(24.0, 0.0, 34.0);
    p.head_pitch = 0.2;
    p.fl = v(35.0, 6.0, 5.0);
    p.fr = v(35.0, -6.0, 5.0);
    p.tail_up = 1.2;
    p.tail_curl = 0.1;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_keep_their_places() {
        let a: [f32; Pose::LEN] = std::array::from_fn(|i| i as f32);
        assert_eq!(Pose::from_values(a).values(), a);
        assert_eq!(size_of::<Pose>(), Pose::LEN * 4, "a field is missing from the list");
    }
}
