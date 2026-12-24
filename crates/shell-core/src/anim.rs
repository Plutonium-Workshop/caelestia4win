/// Material 3 easing curves and a small time-based tween used for every
/// animated property in the shell. No frame-driven implicit state: a value is
/// a pure function of elapsed time, so 60 Hz and 120 Hz displays behave alike.

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Easing {
    Linear,
    Emphasized,
    EmphasizedAccel,
    EmphasizedDecel,
    Standard,
    StandardAccel,
    StandardDecel,
    ExpressiveFastSpatial,
    ExpressiveDefaultSpatial,
    ExpressiveSlowSpatial,
    ExpressiveFastEffects,
    ExpressiveDefaultEffects,
    ExpressiveSlowEffects,
}

impl Easing {
    pub fn bezier(self) -> (f32, f32, f32, f32) {
        match self {
            Easing::Linear => (0.0, 0.0, 1.0, 1.0),
            // Material 3 "emphasized" is a multi-segment curve upstream. A
            // single cubic is used here as the closest monotonic approximation.
            Easing::Emphasized => (0.2, 0.0, 0.0, 1.0),
            Easing::EmphasizedAccel => (0.3, 0.0, 0.8, 0.15),
            Easing::EmphasizedDecel => (0.05, 0.7, 0.1, 1.0),
            Easing::Standard => (0.2, 0.0, 0.0, 1.0),
            Easing::StandardAccel => (0.3, 0.0, 1.0, 1.0),
            Easing::StandardDecel => (0.0, 0.0, 0.0, 1.0),
            Easing::ExpressiveFastSpatial => (0.42, 1.67, 0.21, 0.9),
            Easing::ExpressiveDefaultSpatial => (0.38, 1.21, 0.22, 1.0),
            Easing::ExpressiveSlowSpatial => (0.39, 1.29, 0.35, 0.98),
            Easing::ExpressiveFastEffects => (0.31, 0.94, 0.34, 1.0),
            Easing::ExpressiveDefaultEffects => (0.34, 0.80, 0.34, 1.0),
            Easing::ExpressiveSlowEffects => (0.34, 0.88, 0.34, 1.0),
        }
    }

    pub fn sample(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if matches!(self, Easing::Linear) || t == 0.0 || t == 1.0 {
            return t;
        }
        let (x1, y1, x2, y2) = self.bezier();
        // Solve x(u) = t by Newton-Raphson with a bisection fallback.
        let mut u = t;
        for _ in 0..8 {
            let x = bezier_axis(u, x1, x2) - t;
            if x.abs() < 1e-5 {
                break;
            }
            let d = bezier_deriv(u, x1, x2);
            if d.abs() < 1e-5 {
                break;
            }
            u = (u - x / d).clamp(0.0, 1.0);
        }
        let mut lo = 0.0f32;
        let mut hi = 1.0f32;
        if (bezier_axis(u, x1, x2) - t).abs() > 1e-3 {
            for _ in 0..20 {
                let mid = (lo + hi) * 0.5;
                if bezier_axis(mid, x1, x2) < t {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            u = (lo + hi) * 0.5;
        }
        bezier_axis(u, y1, y2)
    }
}

fn bezier_axis(u: f32, p1: f32, p2: f32) -> f32 {
    let v = 1.0 - u;
    3.0 * v * v * u * p1 + 3.0 * v * u * u * p2 + u * u * u
}

fn bezier_deriv(u: f32, p1: f32, p2: f32) -> f32 {
    let v = 1.0 - u;
    3.0 * v * v * p1 + 6.0 * v * u * (p2 - p1) + 3.0 * u * u * (1.0 - p2)
}

/// A scalar value that moves smoothly toward a target.
#[derive(Clone, Copy, Debug)]
pub struct Tween {
    pub from: f32,
    pub to: f32,
    pub start_ms: u64,
    pub duration_ms: u64,
    pub easing: Easing,
}

impl Tween {
    pub fn new(value: f32) -> Self {
        Self { from: value, to: value, start_ms: 0, duration_ms: 0, easing: Easing::Standard }
    }
    pub fn set_immediate(&mut self, value: f32) {
        self.from = value;
        self.to = value;
        self.duration_ms = 0;
        self.start_ms = 0;
    }
    pub fn set(&mut self, target: f32, now: u64, duration_ms: u64, easing: Easing) {
        if (target - self.to).abs() < 1e-4 && (self.value(now) - target).abs() < 1e-3 {
            return;
        }
        self.from = self.value(now);
        self.to = target;
        self.start_ms = now;
        self.duration_ms = duration_ms;
        self.easing = easing;
    }
    pub fn value(&self, now: u64) -> f32 {
        if self.duration_ms == 0 {
            return self.to;
        }
        let elapsed = now.saturating_sub(self.start_ms) as f32;
        let t = (elapsed / self.duration_ms as f32).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * self.easing.sample(t)
    }
    pub fn is_animating(&self, now: u64) -> bool {
        self.duration_ms > 0 && now < self.start_ms + self.duration_ms && (self.from - self.to).abs() > 1e-4
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Smooth spring-ish overshoot used for small hover and magnification effects.
pub fn spring_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - (-6.0 * t).exp() * (t * 8.0).cos()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_have_fixed_endpoints() {
        for easing in [
            Easing::Emphasized,
            Easing::ExpressiveDefaultSpatial,
            Easing::StandardDecel,
        ] {
            assert!((easing.sample(0.0) - 0.0).abs() < 1e-4);
            assert!((easing.sample(1.0) - 1.0).abs() < 1e-4);
        }
    }

    #[test]
    fn tween_finishes_at_target() {
        let mut tw = Tween::new(0.0);
        tw.set(1.0, 100, 400, Easing::Standard);
        assert!((tw.value(100) - 0.0).abs() < 1e-3);
        assert!((tw.value(500) - 1.0).abs() < 1e-3);
        assert!(!tw.is_animating(500));
    }
}
