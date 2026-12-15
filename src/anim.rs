use std::time::Instant;

use crate::config::AnimationProfile;

/// Real macOS-style damped harmonic spring (`F = -stiffness*(x - target) - damping*v`).
/// Frame-rate independent via clamped `dt` integration.
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    pub value: f32,
    pub velocity: f32,
    pub target: f32,
}

impl Spring {
    pub const fn new(initial: f32) -> Self {
        Self {
            value: initial,
            velocity: 0.0,
            target: initial,
        }
    }

    pub fn snap(&mut self, val: f32) {
        self.value = val;
        self.target = val;
        self.velocity = 0.0;
    }

    pub fn impulse(&mut self, vel: f32) {
        self.velocity += vel;
    }

    /// Steps the spring using profile + user speed/bounce multipliers.
    /// Returns `true` if still moving.
    pub fn step(
        &mut self,
        dt: f32,
        profile: AnimationProfile,
        speed_mult: f32,
        bounce_mult: f32,
    ) -> bool {
        if profile == AnimationProfile::Off {
            let moved = (self.value - self.target).abs() > 0.0001;
            self.value = self.target;
            self.velocity = 0.0;
            return moved;
        }

        // Base natural frequency (omega) and damping ratio (zeta < 1.0 = macOS underdamped bounce)
        let (base_omega, base_zeta) = match profile {
            AnimationProfile::MacOsSpring => (22.0f32, 0.64f32),
            AnimationProfile::FluidSmooth => (17.0f32, 0.88f32),
            AnimationProfile::Snappy => (32.0f32, 0.80f32),
            AnimationProfile::Off => (40.0, 1.0),
        };

        let omega = (base_omega * speed_mult.clamp(0.4, 2.5)).clamp(6.0, 65.0);
        // Higher bounce_mult -> lower damping ratio -> livelier macOS overshoot
        let zeta = (base_zeta / bounce_mult.clamp(0.5, 1.8)).clamp(0.36, 1.05);

        // Sub-step integration for numerical stability even on frame drops
        let clamped_dt = dt.clamp(0.001, 0.050);
        let steps = 2;
        let h = clamped_dt / (steps as f32);
        let stiffness = omega * omega;
        let damping = 2.0 * zeta * omega;

        for _ in 0..steps {
            let disp = self.value - self.target;
            let accel = -stiffness * disp - damping * self.velocity;
            self.velocity += accel * h;
            self.value += self.velocity * h;
        }

        if (self.value - self.target).abs() < 0.0008 && self.velocity.abs() < 0.004 {
            self.value = self.target;
            self.velocity = 0.0;
            false
        } else {
            true
        }
    }
}

/// Smooth marquee scroller for long track titles (pauses at start & end, glides smoothly).
#[derive(Debug, Clone)]
pub struct MarqueeState {
    pub offset: f32,
    pause_timer: f32,
    direction: f32,
    last_key: String,
}

impl Default for MarqueeState {
    fn default() -> Self {
        Self {
            offset: 0.0,
            pause_timer: 1.8,
            direction: 1.0,
            last_key: String::new(),
        }
    }
}

impl MarqueeState {
    pub fn reset_if_changed(&mut self, key: &str) {
        if self.last_key != key {
            self.last_key.clear();
            self.last_key.push_str(key);
            self.offset = 0.0;
            self.pause_timer = 1.8;
            self.direction = 1.0;
        }
    }

    pub fn step(&mut self, dt: f32, overflow_px: f32, enabled: bool) {
        if !enabled || overflow_px <= 2.0 {
            self.offset = 0.0;
            self.pause_timer = 1.4;
            self.direction = 1.0;
            return;
        }
        if self.pause_timer > 0.0 {
            self.pause_timer -= dt;
            return;
        }
        let speed = 28.0f32; // DIPs per second
        self.offset += self.direction * speed * dt;
        if self.offset >= overflow_px {
            self.offset = overflow_px;
            self.direction = -1.0;
            self.pause_timer = 1.6;
        } else if self.offset <= 0.0 {
            self.offset = 0.0;
            self.direction = 1.0;
            self.pause_timer = 2.0;
        }
    }
}

pub struct FrameClock {
    last: Instant,
}

impl FrameClock {
    pub fn new() -> Self {
        Self {
            last: Instant::now(),
        }
    }

    pub fn tick(&mut self) -> f32 {
        let now = Instant::now();
        let dt = now.duration_since(self.last).as_secs_f32();
        self.last = now;
        dt.clamp(0.001, 0.050)
    }
}
