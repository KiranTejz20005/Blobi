//! Motion. Springs are solved exactly rather than integrated, so a curve looks the same at 60, 120
//! or 165 Hz and a dropped frame lands where it should. Retargeting keeps position and velocity.
use std::time::Duration;

/// A damped spring, in the same units as the original design (Motion's stiffness/damping/mass).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub stiffness: f32,
    pub damping: f32,
    pub mass: f32,
}

impl Spring {
    pub const fn new(stiffness: f32, damping: f32) -> Spring {
        Spring { stiffness, damping, mass: 1.0 }
    }

    /// A critically damped spring that is within 0.1% of its target after `secs`.
    pub fn settle(secs: f32) -> Spring {
        // (1 + wt)e^(-wt) = 0.001 at wt = 9.233.
        let w = 9.233 / secs.max(0.001);
        Spring { stiffness: w * w, damping: 2.0 * w, mass: 1.0 }
    }

    /// Position and velocity after `dt` seconds.
    pub fn step(&self, x: f32, v: f32, target: f32, dt: f32) -> (f32, f32) {
        let (k, c, m) = (self.stiffness as f64, self.damping as f64, self.mass as f64);
        let (t, d0, v0) = (dt as f64, (x - target) as f64, v as f64);
        let w0 = (k / m).sqrt();
        let g = c / (2.0 * m);
        let e = (-g * t).exp();
        let disc = g * g - w0 * w0;
        let (d, vel) = if disc.abs() < 1e-6 * w0 * w0 {
            let b = v0 + g * d0;
            (e * (d0 + b * t), e * (b - g * (d0 + b * t)))
        } else if disc < 0.0 {
            let wd = (-disc).sqrt();
            let b = (v0 + g * d0) / wd;
            let (s, co) = (wd * t).sin_cos();
            (e * (d0 * co + b * s), e * ((b * wd - g * d0) * co - (d0 * wd + g * b) * s))
        } else {
            let r = disc.sqrt();
            let (r1, r2) = (-g + r, -g - r);
            let a = (v0 - r2 * d0) / (r1 - r2);
            let b = d0 - a;
            let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
            (a * e1 + b * e2, a * r1 * e1 + b * r2 * e2)
        };
        ((d + target as f64) as f32, vel as f32)
    }
}

/// A CSS `cubic-bezier(x1, y1, x2, y2)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve(pub f32, pub f32, pub f32, pub f32);

impl Default for Curve {
    fn default() -> Self {
        Curve(0.25, 0.1, 0.25, 1.0)
    }
}

impl Curve {
    pub const LINEAR: Curve = Curve(0.0, 0.0, 1.0, 1.0);
    /// The app's strong ease-out.
    pub const OUT: Curve = Curve(0.23, 1.0, 0.32, 1.0);
    pub const IN_OUT: Curve = Curve(0.42, 0.0, 0.58, 1.0);

    pub fn at(&self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let f = |a: f32, b: f32, s: f32| {
            let i = 1.0 - s;
            3.0 * i * i * s * a + 3.0 * i * s * s * b + s * s * s
        };
        // x(s) rises with s for valid curves, so bisection always converges.
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if f(self.0, self.2, mid) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        f(self.1, self.3, (lo + hi) / 2.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Motion {
    Spring(Spring),
    Tween { secs: f32, curve: Curve },
    Instant,
}

/// The app's motion language: every surface draws its movement from these.
pub mod motion {
    use super::{Curve, Motion, Spring};

    const fn spring(stiffness: f32, damping: f32) -> Motion {
        Motion::Spring(Spring::new(stiffness, damping))
    }
    const fn tween(secs: f32) -> Motion {
        Motion::Tween { secs, curve: Curve::OUT }
    }

    /// The shell and all that travels with it: settles, does not wobble.
    pub const NOTCH: Motion = spring(400.0, 38.0);
    /// The same spring after a flick away, with about 7% overshoot.
    pub const NOTCH_FLICK: Motion = spring(400.0, 26.0);
    /// A card growing or moving.
    pub const BODY: Motion = spring(400.0, 32.0);
    /// Small glyphs and labels arriving.
    pub const POP: Motion = spring(480.0, 26.0);
    /// A bar or ring settling on a new reading.
    pub const GLIDE: Motion = spring(160.0, 24.0);
    /// A press.
    pub const PRESS: Motion = spring(600.0, 32.0);
    /// Hover tints and other small colour changes.
    pub const HOVER: Motion = tween(0.15);
    /// Something leaving: quicker than it came.
    pub const EXIT: Motion = tween(0.16);
    /// Every movement when Windows asks for reduced motion.
    pub const CALM: Motion = tween(0.15);
}

/// One number on its way to a target.
#[derive(Clone, Copy, Debug)]
pub struct Animated {
    value: f32,
    velocity: f32,
    target: f32,
    motion: Motion,
    from: f32,
    elapsed: f32,
    moving: bool,
}

/// Close enough to stop, relative to nothing: values are pixels or 0..=1 fractions.
const REST: f32 = 0.001;
const REST_SPEED: f32 = 0.02;

impl Animated {
    pub fn new(value: f32) -> Animated {
        Animated { value, velocity: 0.0, target: value, motion: Motion::Instant, from: value, elapsed: 0.0, moving: false }
    }
    pub fn value(&self) -> f32 {
        self.value
    }
    pub fn target(&self) -> f32 {
        self.target
    }
    pub fn velocity(&self) -> f32 {
        self.velocity
    }
    pub fn moving(&self) -> bool {
        self.moving
    }

    /// Jump there with no movement.
    pub fn set(&mut self, value: f32) {
        *self = Animated::new(value);
    }

    /// Head for `target`. Asking again for the same target changes nothing, so it is safe every frame.
    pub fn to(&mut self, target: f32, motion: Motion) {
        if !target.is_finite() || target == self.target {
            return;
        }
        if motion == Motion::Instant {
            self.set(target);
            return;
        }
        self.target = target;
        self.motion = motion;
        self.from = self.value;
        self.elapsed = 0.0;
        self.moving = true;
        if matches!(motion, Motion::Tween { .. }) {
            self.velocity = 0.0;
        }
    }

    /// Move on by `dt`; returns whether it is still moving.
    pub fn advance(&mut self, dt: Duration) -> bool {
        if !self.moving {
            return false;
        }
        let dt = dt.as_secs_f32();
        match self.motion {
            Motion::Spring(s) => {
                (self.value, self.velocity) = s.step(self.value, self.velocity, self.target, dt);
                if (self.value - self.target).abs() < REST && self.velocity.abs() < REST_SPEED {
                    self.set(self.target);
                }
            }
            Motion::Tween { secs, curve } => {
                self.elapsed += dt;
                if self.elapsed >= secs {
                    self.set(self.target);
                } else {
                    self.value = self.from + (self.target - self.from) * curve.at(self.elapsed / secs);
                }
            }
            Motion::Instant => self.set(self.target),
        }
        self.moving
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(mut a: Animated, hz: f32, secs: f32) -> Animated {
        for _ in 0..(hz * secs).round() as u32 {
            a.advance(Duration::from_secs_f32(1.0 / hz));
        }
        a
    }

    #[test]
    fn a_spring_is_the_same_at_any_frame_rate() {
        for m in [motion::NOTCH, motion::NOTCH_FLICK, Motion::Spring(Spring::settle(0.28)), Motion::Spring(Spring::new(100.0, 60.0))] {
            let mut a = Animated::new(240.0);
            a.to(760.0, m);
            let (slow, fast) = (run(a, 60.0, 0.1), run(a, 960.0, 0.1));
            assert!((slow.value() - fast.value()).abs() < 0.1, "{m:?}: {} vs {}", slow.value(), fast.value());
        }
    }

    #[test]
    fn springs_come_to_rest_exactly_on_target() {
        for m in [motion::NOTCH, motion::NOTCH_FLICK, motion::BODY, motion::POP, motion::GLIDE, motion::PRESS] {
            let mut a = Animated::new(0.0);
            a.to(520.0, m);
            let a = run(a, 165.0, 2.0);
            assert!(!a.moving(), "{m:?} never rests");
            assert_eq!(a.value(), 520.0);
        }
    }

    #[test]
    fn only_the_flick_overshoots_visibly() {
        let peak = |m| {
            let mut a = Animated::new(0.0);
            a.to(100.0, m);
            let mut p = 0.0f32;
            for _ in 0..330 {
                a.advance(Duration::from_secs_f32(1.0 / 165.0));
                p = p.max(a.value());
            }
            p
        };
        assert!(peak(motion::NOTCH) < 100.5);
        let flick = peak(motion::NOTCH_FLICK);
        assert!(flick > 104.0 && flick < 110.0, "{flick}");
    }

    #[test]
    fn settle_lands_on_time() {
        let (x, _) = Spring::settle(0.3).step(0.0, 0.0, 1.0, 0.3);
        assert!((x - 0.999).abs() < 0.0005, "{x}");
    }

    #[test]
    fn retargeting_midway_keeps_position_and_speed() {
        let mut a = Animated::new(0.0);
        a.to(100.0, motion::NOTCH);
        a.advance(Duration::from_millis(40));
        let (x, v) = (a.value(), a.velocity());
        a.to(0.0, motion::NOTCH);
        assert_eq!((a.value(), a.velocity()), (x, v));
        assert!(v > 0.0);
    }

    #[test]
    fn asking_for_the_same_target_does_not_restart() {
        let m = Motion::Tween { secs: 0.2, curve: Curve::LINEAR };
        let mut a = Animated::new(0.0);
        for _ in 0..10 {
            a.to(1.0, m);
            a.advance(Duration::from_millis(10));
        }
        assert!((a.value() - 0.5).abs() < 0.001);
    }

    #[test]
    fn a_bad_target_is_ignored() {
        let mut a = Animated::new(5.0);
        a.to(f32::NAN, motion::NOTCH);
        assert_eq!(a.value(), 5.0);
        assert!(!a.moving());
    }

    #[test]
    fn curves_match_css() {
        assert_eq!(Curve::OUT.at(0.0), 0.0);
        assert_eq!(Curve::OUT.at(1.0), 1.0);
        assert!((Curve::LINEAR.at(0.3) - 0.3).abs() < 1e-4);
        assert!((Curve::IN_OUT.at(0.5) - 0.5).abs() < 1e-4);
        assert!(Curve::OUT.at(0.3) > 0.7);
    }
}
