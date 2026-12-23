//! How the mech moves: the behaviour of the bot-avatars package (MIT licence), with the settings
//! Blobi gives it (no jumps of its own, a modest turn of the head).
use std::f64::consts::{PI, TAU};

const DEG: f64 = PI / 180.0;
/// How far the head turns while idle: as Blobi asks, times what the package has.
const TURN: f64 = 0.7;
const YAW: f64 = 35.0 * DEG;
const PITCH: f64 = 14.0 * DEG;
const ROLL: f64 = 3.2 * DEG;

// A jump, in seconds and hundredths of the head.
const JUMP_HEIGHT: f64 = 26.0;
const JUMP_TIME: f64 = 0.68;
const SQUASH: f64 = 1.15;
const POKE_SQUASH_TIME: f64 = 0.24;
const GROUND_TIME: f64 = 0.11;
const RISE_TIME: f64 = 0.33;
/// How far into a squash it is deepest.
const PULSE: f64 = 2.0 / 7.0;
const JUMP: f64 = POKE_SQUASH_TIME + JUMP_TIME + PULSE * POKE_SQUASH_TIME + GROUND_TIME + RISE_TIME + 0.05;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doing {
    Idle,
    Working,
    Sleeping,
}

/// How the head stands at one moment. Angles in radians, lengths in hundredths of its size.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub yaw: f64,
    pub pitch: f64,
    pub roll: f64,
    pub y: f64,
    pub sx: f64,
    pub sy: f64,
    pub blink: f64,
    pub look: (f64, f64),
    pub breath: f64,
    pub laugh: f64,
    /// How much of idle, working and sleeping there is in it.
    pub w: [f64; 3],
}

/// Pitch, roll, height and look of a state's own bearing.
fn bearing(d: Doing) -> [f64; 5] {
    match d {
        Doing::Idle => [0.0; 5],
        Doing::Working => [5.0 * DEG, 0.0, 0.0, 0.0, 0.0],
        Doing::Sleeping => [-16.0 * DEG, 6.0 * DEG, 3.0, 0.0, 1.0],
    }
}

const ALL: [Doing; 3] = [Doing::Idle, Doing::Working, Doing::Sleeping];

fn only(d: Doing) -> [f64; 3] {
    ALL.map(|o| if o == d { 1.0 } else { 0.0 })
}

impl Pose {
    fn plain(d: Doing) -> Pose {
        Pose { yaw: 0.0, pitch: 0.0, roll: 0.0, y: 0.0, sx: 1.0, sy: 1.0, blink: 0.0, look: (0.0, 0.0), breath: 0.0, laugh: 0.0, w: only(d) }
    }
    /// For those who asked for less movement.
    pub fn rest(d: Doing) -> Pose {
        let [pitch, roll, y, lx, ly] = bearing(d);
        Pose { pitch, roll, y, look: (lx, ly), ..Pose::plain(d) }
    }
}

struct Rand(u32);

impl Rand {
    fn new(seed: f64) -> Rand {
        let n = (seed * 1e6).floor() as u64 + 1;
        // The original multiplies as floating point numbers and keeps the low 32 bits.
        Rand((((n as f64) * 2654435761.0) as u64 as u32).max(1))
    }
    /// 0 to 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(1831565813);
        let mut s = self.0;
        s = (s ^ (s >> 15)).wrapping_mul(s | 1);
        s ^= s.wrapping_add((s ^ (s >> 7)).wrapping_mul(s | 61));
        (s ^ (s >> 14)) as f64 / 4294967296.0
    }
    /// `from` and up to `more` above it.
    fn from(&mut self, from: f64, more: f64) -> f64 {
        from + self.next() * more
    }
    fn side(&mut self) -> f64 {
        if self.next() < 0.5 {
            -1.0
        } else {
            1.0
        }
    }
    /// Either way, as far as `amp`.
    fn either(&mut self, amp: f64) -> f64 {
        (self.next() * 2.0 - 1.0) * amp
    }
}

fn near(v: f64, to: f64, rate: f64, dt: f64) -> f64 {
    v + (to - v) * (1.0 - (-rate * dt).exp())
}

/// Something that picks a new target now and then and goes there: the head like a soft spring, the
/// eyes as fast as eyes do.
#[derive(Default)]
struct Drift {
    amp: f64,
    hold: (f64, f64),
    rate: f64,
    spring: bool,
    value: f64,
    vel: f64,
    target: f64,
    next: f64,
}

impl Drift {
    fn new(spring: bool) -> Drift {
        Drift { spring, ..Drift::default() }
    }
    fn set(&mut self, amp: f64, least: f64, most: f64, rate: f64) {
        (self.amp, self.hold, self.rate, self.next) = (amp, (least, most), rate, 0.0);
    }
    /// Goes there and stays, until told otherwise.
    fn aim(&mut self, to: f64) {
        (self.target, self.next) = (to, f64::INFINITY);
    }
    fn update(&mut self, rand: &mut Rand, now: f64, dt: f64) {
        if now >= self.next {
            self.target = rand.either(self.amp);
            self.next = now + rand.from(self.hold.0, self.hold.1 - self.hold.0);
        }
        if self.spring {
            let a = self.rate * 1.6;
            self.vel += (a * a * (self.target - self.value) - 1.8 * a * self.vel) * dt;
            self.value += self.vel * dt;
        } else {
            self.value = near(self.value, self.target, self.rate, dt);
        }
    }
}

/// Something that happens once in a while, from 0 to 1.
struct Event {
    secs: f64,
    at: Option<f64>,
}

impl Event {
    fn new(secs: f64) -> Event {
        Event { secs, at: None }
    }
    fn fire(&mut self) {
        self.at = Some(0.0);
    }
    fn update(&mut self, dt: f64) -> Option<f64> {
        self.at = self.at.map(|p| p + dt / self.secs).filter(|p| *p < 1.0);
        self.at
    }
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}
fn in_out(t: f64) -> f64 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
/// One squash and back.
fn pulse(t: f64) -> f64 {
    if t <= 0.0 || t >= 1.0 {
        return 0.0;
    }
    let i = 7.0 * t;
    let end = if t > 0.85 { 1.0 - (t - 0.85) / 0.15 } else { 1.0 };
    i * i * (2.0 - i).exp() / 4.0 * smooth(end)
}
/// Standing up again after a squash.
fn rise(t: f64) -> f64 {
    if t <= 0.0 {
        return 1.0;
    }
    if t >= 1.0 {
        return 0.0;
    }
    let s = 4.2 * t;
    (1.0 + s) * (-s).exp() - t * t * t * 0.078
}
fn grounded(t: f64) -> f64 {
    1.0 + 0.25 * pulse(t)
}
/// Close to the ground at either end of a hop.
fn landing(t: f64) -> f64 {
    (-(t.abs().min((t - 1.0).abs()) / 0.11).powi(2)).exp()
}

/// Where the pointer is from the head, -1 to 1 across it, and how much to follow it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pull {
    pub x: f64,
    pub y: f64,
    pub strength: f64,
}

pub struct Sim {
    pub pose: Pose,
    doing: Doing,
    rand: Rand,
    t: f64,
    from: [f64; 3],
    change: f64,
    change_secs: f64,
    yaw: Drift,
    pitch: Drift,
    roll: Drift,
    look_x: Drift,
    look_y: Drift,
    gaze_at: f64,
    gaze: (f64, f64),
    blink: Event,
    blink_again: bool,
    blink_at: f64,
    dart: Event,
    dart_to: (f64, f64),
    dart_at: f64,
    jump: Event,
    jump_side: f64,
    nod: Event,
    nod_at: f64,
    laugh: Event,
    laugh_at: f64,
    hop: f64,
    hops: u32,
    hop_gain: f64,
    breath: f64,
    ptr: Pull,
    ptr_to: Pull,
    base_yaw: f64,
    prev_yaw: f64,
    lead: f64,
    jelly: f64,
    jelly_v: f64,
}

impl Sim {
    /// `seed` from 0 to 1.
    pub fn new(seed: f64, doing: Doing) -> Sim {
        let mut r = Rand::new(seed);
        let t = r.next() * 10.0;
        let (hop, breath) = (r.next(), r.next());
        let blink_at = t + r.from(1.0, 3.0);
        // The package's own jumps, which Blobi turns off, take their numbers all the same.
        r.next();
        let nod_at = t + r.from(3.0, 4.0);
        let dart_at = t + r.from(1.0, 2.0);
        let laugh_at = t + r.from(0.6, 1.5);
        let mut sim = Sim {
            pose: Pose::plain(doing),
            doing,
            rand: r,
            t,
            from: only(doing),
            change: 1.0,
            change_secs: 1.2,
            yaw: Drift::new(true),
            pitch: Drift::new(true),
            roll: Drift::new(true),
            look_x: Drift::new(false),
            look_y: Drift::new(false),
            gaze_at: 0.0,
            gaze: (0.0, 0.0),
            blink: Event::new(0.17),
            blink_again: false,
            blink_at,
            dart: Event::new(0.12),
            dart_to: (0.0, 0.0),
            dart_at,
            jump: Event::new(JUMP),
            jump_side: 1.0,
            nod: Event::new(1.7),
            nod_at,
            laugh: Event::new(0.8),
            laugh_at,
            hop,
            hops: 0,
            hop_gain: 0.0,
            breath,
            ptr: Pull::default(),
            ptr_to: Pull::default(),
            base_yaw: 0.0,
            prev_yaw: 0.0,
            lead: 0.0,
            jelly: 0.0,
            jelly_v: 0.0,
        };
        sim.begin();
        if doing == Doing::Idle {
            sim.rand.next();
        }
        sim
    }

    pub fn set(&mut self, doing: Doing) {
        if doing == self.doing {
            return;
        }
        self.from = self.pose.w;
        self.change = 0.0;
        self.change_secs = match (self.doing, doing) {
            (Doing::Sleeping, _) => 1.0,
            (_, Doing::Idle) => 1.2,
            (_, Doing::Working) => 0.7,
            (_, Doing::Sleeping) => 1.4,
        };
        self.doing = doing;
        self.begin();
    }

    fn begin(&mut self) {
        match self.doing {
            Doing::Idle => {
                self.yaw.set(YAW, 2.6, 5.4, 2.0);
                self.pitch.set(PITCH, 2.8, 5.8, 1.8);
                self.roll.set(ROLL, 3.4, 6.6, 1.5);
                (self.gaze_at, self.gaze) = (0.0, (0.0, 0.0));
                self.look_x.set(3.6, 0.6, 2.2, 13.0);
                self.look_y.set(2.4, 0.6, 2.2, 13.0);
            }
            Doing::Working => {
                self.yaw.set(16.0 * DEG, 0.9, 1.8, 4.0);
                self.pitch.set(3.0 * DEG, 1.2, 2.4, 3.0);
                self.roll.set(0.0, 1.0, 2.0, 3.0);
                self.look_x.set(2.0, 0.5, 1.2, 12.0);
                self.look_y.set(1.0, 0.5, 1.2, 12.0);
                (self.hop, self.hops) = (0.0, 0);
                self.laugh_at = self.t + 0.5 + self.rand.next() * 1.2;
            }
            Doing::Sleeping => {
                self.yaw.set(7.0 * DEG, 3.0, 6.0, 0.7);
                self.pitch.set(3.0 * DEG, 3.0, 6.0, 0.7);
                self.roll.set(2.0 * DEG, 3.0, 6.0, 0.6);
                self.look_x.set(0.0, 2.0, 4.0, 2.0);
                self.look_y.set(0.0, 2.0, 4.0, 2.0);
                self.nod_at = self.t + 2.5 + self.rand.next() * 4.0;
            }
        }
    }

    pub fn pull(&mut self, to: Pull) {
        self.ptr_to = Pull { x: to.x.clamp(-1.2, 1.2), y: to.y.clamp(-1.2, 1.2), strength: to.strength.clamp(0.0, 1.0) };
    }

    /// A hop and a full turn, whatever it is doing.
    pub fn poke(&mut self) {
        if self.jump.at.is_some_and(|p| p < 0.6) {
            return;
        }
        self.jump_side = self.rand.side();
        self.jump.fire();
    }

    /// Where to look next: mostly across to the opposite corner, now and then only sideways, or
    /// back to the middle.
    fn next_gaze(&mut self) -> (f64, f64) {
        let (x, y) = self.gaze;
        let r = self.rand.next();
        if (x, y) == (0.0, 0.0) {
            return [(1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, 1.0)][(r * 4.0) as usize % 4];
        }
        match r {
            r if r < 0.66 => (-x, -y),
            r if r < 0.85 => (-x, y),
            _ => (0.0, 0.0),
        }
    }

    pub fn update(&mut self, dt: f64) {
        let dt = dt.min(0.05);
        self.t += dt;
        let now = self.t;
        if self.change < 1.0 {
            self.change = (self.change + dt / self.change_secs).min(1.0);
            let f = 0.5 - 0.5 * (PI * self.change).cos();
            let to = only(self.doing);
            self.pose.w = std::array::from_fn(|i| self.from[i] + (to[i] - self.from[i]) * f);
        }
        let [idle, working, sleeping] = self.pose.w;
        let awake = idle + working;
        let mut own = [0.0; 5];
        for (d, w) in ALL.into_iter().zip(self.pose.w) {
            own.iter_mut().zip(bearing(d)).for_each(|(o, b)| *o += b * w);
        }

        if self.doing == Doing::Idle && now >= self.gaze_at {
            self.gaze = self.next_gaze();
            let far = self.rand.from(0.84, 0.16);
            self.yaw.aim(self.gaze.0 * YAW * far * TURN);
            self.pitch.aim(self.gaze.1 * PITCH * far);
            self.roll.aim(self.gaze.0 * ROLL * far * TURN);
            self.gaze_at = now + self.rand.from(2.6, 1.8);
        }
        for d in [&mut self.yaw, &mut self.pitch, &mut self.roll, &mut self.look_x, &mut self.look_y] {
            d.update(&mut self.rand, now, dt);
        }
        self.ptr.strength = near(self.ptr.strength, self.ptr_to.strength, 8.0, dt);
        self.ptr.x = near(self.ptr.x, self.ptr_to.x, 14.0, dt);
        self.ptr.y = near(self.ptr.y, self.ptr_to.y, 14.0, dt);
        let h = self.ptr.strength;
        let l = 1.0 - 0.75 * h;
        self.base_yaw = near(self.base_yaw, self.yaw.value * l + 22.0 * DEG * self.ptr.x * h, 5.0, dt);
        let mut pitch = own[0] + self.pitch.value * l - 12.0 * DEG * self.ptr.y * h;
        let mut roll = own[1] + self.roll.value * l;
        let mut look = (own[3] + self.look_x.value * l + 4.5 * self.ptr.x * h, own[4] + self.look_y.value * l + 3.0 * self.ptr.y * h);
        let (mut turn, mut y, mut sx, mut sy, mut laugh) = (0.0, own[2], 1.0, 1.0, 0.0f64);

        if now >= self.blink_at && self.blink.at.is_none() && awake > 0.5 {
            self.blink.fire();
            self.blink_again = !self.blink_again && self.rand.next() < 0.22;
            self.blink_at = now + if self.blink_again { 0.28 } else { self.rand.from(2.2, 2.6) };
        }
        let blink = self.blink.update(dt).map_or(0.0, |p| (PI * p).sin());
        if now >= self.dart_at && self.dart.at.is_none() && awake > 0.5 {
            self.dart.fire();
            self.dart_to = (self.rand.either(4.0), self.rand.either(2.0));
            self.dart.secs = self.rand.from(0.25, 0.45);
            self.dart_at = now + 1.2 + self.rand.next() * 2.6;
        }
        if let Some(p) = self.dart.update(dt) {
            let k = if p < 0.15 {
                p / 0.15
            } else if p > 0.8 {
                (1.0 - p) / 0.2
            } else {
                1.0
            };
            look.0 += self.dart_to.0 * k * awake;
            look.1 += self.dart_to.1 * k * awake;
        }

        if let Some(p) = self.jump.update(dt) {
            let at = (p * JUMP - POKE_SQUASH_TIME) / JUMP_TIME;
            let q = at.clamp(0.0, 1.0);
            let up = (PI * q).sin();
            let landed = (at - 1.0) * JUMP_TIME;
            let deepest = PULSE * POKE_SQUASH_TIME;
            let squash = SQUASH
                * if at < 0.0 {
                    smooth((1.0 + at * JUMP_TIME / POKE_SQUASH_TIME).max(0.0))
                } else if landed > 0.0 {
                    let after = landed - deepest - GROUND_TIME;
                    if landed <= deepest {
                        pulse(landed / POKE_SQUASH_TIME)
                    } else if after <= 0.0 {
                        grounded((landed - deepest) / GROUND_TIME)
                    } else {
                        rise(after / RISE_TIME)
                    }
                } else if at < 0.2 {
                    landing(at)
                } else {
                    0.0
                };
            turn += TAU * in_out(q);
            y -= JUMP_HEIGHT * up;
            sx += 0.16 * squash - 0.06 * up;
            sy += -0.18 * squash + 0.09 * up;
            roll += self.jump_side * 6.0 * DEG * up;
            laugh = laugh.max(up);
        }

        // Working, it hops on the spot, every third time with a full turn.
        let busy = self.doing == Doing::Working;
        if busy {
            self.hop_gain = working;
        }
        if self.hop_gain > 0.02 && (busy || self.hop > 0.0) {
            self.hop += dt / JUMP_TIME;
            if self.hop >= 1.0 {
                if busy {
                    self.hop -= 1.0;
                    self.hops += 1;
                } else if (self.hop - 1.0) * JUMP_TIME >= GROUND_TIME + RISE_TIME {
                    (self.hop, self.hop_gain) = (0.0, 0.0);
                }
            }
            let (gain, k) = (self.hop_gain, self.hop.min(1.0));
            let up = (PI * k).sin();
            let big = self.hops % 3 == 2;
            y -= if big { JUMP_HEIGHT } else { 18.0 } * up * gain;
            let landed = (self.hop - 1.0) * JUMP_TIME;
            let squash = if busy || self.hop <= 1.0 {
                landing(self.hop)
            } else if landed < GROUND_TIME {
                grounded(landed / GROUND_TIME)
            } else {
                rise((landed - GROUND_TIME) / RISE_TIME)
            };
            sx += (0.16 * squash - 0.06 * up) * gain;
            sy += (-0.18 * squash + 0.09 * up) * gain;
            if big {
                turn += TAU * in_out(k) * gain;
                laugh = laugh.max(up * gain);
            }
            roll += if self.hops.is_multiple_of(2) { 6.0 } else { -6.0 } * DEG * up * gain;
        }
        if busy && now >= self.laugh_at && self.laugh.at.is_none() {
            self.laugh.fire();
            self.laugh.secs = self.rand.from(0.6, 0.5);
            self.laugh_at = now + 1.6 + self.rand.next() * 2.2;
        }
        if let Some(p) = self.laugh.update(dt) {
            laugh = laugh.max(if p < 0.18 {
                p / 0.18
            } else if p > 0.78 {
                (1.0 - p) / 0.22
            } else {
                1.0
            });
        }

        if self.doing == Doing::Sleeping && now >= self.nod_at && self.nod.at.is_none() {
            self.nod.fire();
            self.nod_at = now + 4.0 + self.rand.next() * 4.0;
        }
        if let Some(p) = self.nod.update(dt) {
            let k = if p < 0.72 { in_out(p / 0.72) } else { 1.0 - in_out((p - 0.72) / 0.28) };
            pitch -= 13.0 * DEG * k * sleeping;
        }

        self.breath += dt / (3.6 + 1.2 * sleeping);
        let breath = (self.breath * TAU).sin();
        sx += breath * (0.008 + 0.014 * sleeping);
        sy += breath * (0.012 + 0.02 * sleeping);
        y += (now * TAU / 3.4).sin() * 2.0 * (1.0 - sleeping);

        // The eyes run ahead of a turn, and a fast one stretches the head.
        let moved = (self.base_yaw - self.prev_yaw + PI).rem_euclid(TAU) - PI;
        self.prev_yaw = self.base_yaw;
        let speed = if dt > 0.0 { moved / dt } else { 0.0 };
        self.lead = near(self.lead, (speed * 2.4).clamp(-2.2, 2.2), 9.0, dt);
        let wide = (0.055 * speed.abs()).min(0.22);
        self.jelly_v += (256.0 * (wide - self.jelly) - 14.4 * self.jelly_v) * dt;
        self.jelly += self.jelly_v * dt;
        let q = self.jelly.clamp(-0.08, 0.28) * 0.6;

        self.pose = Pose {
            yaw: self.base_yaw + turn,
            pitch,
            roll,
            y,
            sx: sx * (1.0 + q),
            sy: sy * (1.0 - 0.55 * q),
            blink,
            look: (look.0 + self.lead, look.1),
            breath,
            laugh: near(self.pose.laugh, laugh, 30.0, dt),
            w: self.pose.w,
        };
    }
}
