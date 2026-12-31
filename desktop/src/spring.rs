//! Spring-based animation system for liquid glass motion
//!
//! Implements damped spring physics matching Apple's animation feel:
//! - Natural acceleration and deceleration
//! - Proper settling behavior
//! - Configurable stiffness and damping
//!
//! Based on the spring-damper system used in Core Animation

use serde::{Deserialize, Serialize};

/// Spring animation parameters matching Apple's CASpringAnimation
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SpringParams {
    /// Spring stiffness (200-300 is typical for UI)
    pub stiffness: f32,
    /// Damping ratio (0.7-0.85 is typical for UI)
    /// 1.0 = critically damped, <1.0 = underdamped (bouncy), >1.0 = overdamped (slow)
    pub damping: f32,
    /// Mass of the animated object (0.8-1.2 typical)
    pub mass: f32,
    /// Initial velocity
    pub initial_velocity: f32,
    /// Threshold for considering animation complete
    pub epsilon: f32,
}

impl Default for SpringParams {
    fn default() -> Self {
        Self::default_ui()
    }
}

impl SpringParams {
    /// Default spring for UI elements (smooth, quick settling)
    pub fn default_ui() -> Self {
        Self {
            stiffness: 250.0,
            damping: 0.75,
            mass: 1.0,
            initial_velocity: 0.0,
            epsilon: 0.001,
        }
    }

    /// Bouncy spring for playful interactions
    pub fn bouncy() -> Self {
        Self {
            stiffness: 200.0,
            damping: 0.6,
            mass: 0.8,
            initial_velocity: 0.0,
            epsilon: 0.001,
        }
    }

    /// Smooth spring for gentle transitions
    pub fn smooth() -> Self {
        Self {
            stiffness: 300.0,
            damping: 0.85,
            mass: 1.2,
            initial_velocity: 0.0,
            epsilon: 0.001,
        }
    }

    /// Snappy spring for immediate response
    pub fn snappy() -> Self {
        Self {
            stiffness: 400.0,
            damping: 0.8,
            mass: 0.7,
            initial_velocity: 0.0,
            epsilon: 0.001,
        }
    }

    /// Gentle spring for large motions
    pub fn gentle() -> Self {
        Self {
            stiffness: 180.0,
            damping: 0.9,
            mass: 1.5,
            initial_velocity: 0.0,
            epsilon: 0.001,
        }
    }
}

/// Spring animation state for a single value
#[derive(Debug, Clone, Copy)]
pub struct Spring {
    /// Current value
    pub value: f32,
    /// Target value
    pub target: f32,
    /// Current velocity
    pub velocity: f32,
    /// Spring parameters
    pub params: SpringParams,
    /// Time accumulated
    pub time: f32,
}

impl Spring {
    pub fn new(initial_value: f32) -> Self {
        Self {
            value: initial_value,
            target: initial_value,
            velocity: 0.0,
            params: SpringParams::default(),
            time: 0.0,
        }
    }

    pub fn with_params(initial_value: f32, params: SpringParams) -> Self {
        Self {
            value: initial_value,
            target: initial_value,
            velocity: params.initial_velocity,
            params,
            time: 0.0,
        }
    }

    /// Set new target value
    pub fn set_target(&mut self, target: f32) {
        self.target = target;
        self.time = 0.0;
    }

    /// Set target with initial velocity
    pub fn set_target_with_velocity(&mut self, target: f32, velocity: f32) {
        self.target = target;
        self.velocity = velocity;
        self.time = 0.0;
    }

    /// Update spring simulation
    pub fn update(&mut self, delta_time: f32) {
        if self.is_at_rest() {
            return;
        }

        // Clamp huge frame deltas (debugger pauses, compositor hitches, tab
        // suspends) so the explicit integrator cannot explode; non-positive
        // deltas are skipped entirely.
        let delta_time = delta_time.clamp(0.0, 1.0 / 30.0);
        if delta_time <= 0.0 {
            return;
        }

        self.time += delta_time;

        let displacement = self.value - self.target;

        // Spring-damper equation
        // F = -kx - cv
        // where k is stiffness, c is damping coefficient, x is displacement, v is velocity

        let spring_force = -self.params.stiffness * displacement;
        let c = if self.params.damping < 5.0 {
            2.0 * self.params.damping * (self.params.stiffness * self.params.mass).sqrt()
        } else {
            self.params.damping
        };
        let damping_force = -c * self.velocity;

        let acceleration = (spring_force + damping_force) / self.params.mass;

        // Semi-implicit Euler integration (more stable than explicit Euler)
        self.velocity += acceleration * delta_time;
        self.value += self.velocity * delta_time;
    }

    /// Check if spring is at rest
    pub fn is_at_rest(&self) -> bool {
        let displacement = (self.value - self.target).abs();
        let velocity = self.velocity.abs();
        displacement < self.params.epsilon && velocity < self.params.epsilon
    }

    /// Snap to target immediately
    pub fn snap_to_target(&mut self) {
        self.value = self.target;
        self.velocity = 0.0;
    }
}
