//! Authentic Quake player movement & collision.
//!
//! Implements the classic `pm.hpp` movement model:
//! - [`pm_friction`] — ground friction deceleration.
//! - [`pm_accelerate`] — ground acceleration clamped to `max_speed`
//!   (projected velocity), the basis of Quake running.
//! - [`pm_air_accelerate`] — air acceleration that projects onto the wish
//!   direction *without* the speed clamp, enabling strafe-jumping /
//!   bunny-hopping beyond `max_speed`.
//! - Gravity, jump impulse, crouch/eye-height.
//! - Stair step-up (default 18 Quake units, configurable).
//! - Swept/iterative AABB slide collision against world brushes.

use crate::map::{Aabb, Brush};

/// Quake-equivalent movement constants (units: Quake units, seconds).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveConstants {
    /// Maximum ground speed (Quake: 320).
    pub max_speed: f32,
    /// Ground acceleration (Quake: 10).
    pub accel: f32,
    /// Air acceleration (Quake: 10).
    pub air_accel: f32,
    /// Friction (Quake: 6).
    pub friction: f32,
    /// Gravity (Quake: 800 um/s^2).
    pub gravity: f32,
    /// Jump velocity (Quake: 265 um/s).
    pub jump_velocity: f32,
    /// Maximum stair step-up height in Quake units (Quake: 18).
    pub step_height: f32,
    /// Player bounding box half-width (XY).
    pub player_half_width: f32,
    /// Player height (Z), from feet.
    pub player_height: f32,
    /// Crouch height (Z).
    pub crouch_height: f32,
    /// Eye height above feet when standing.
    pub eye_height: f32,
    /// Eye height above feet when crouching.
    pub crouch_eye_height: f32,
}

impl Default for MoveConstants {
    fn default() -> Self {
        Self {
            max_speed: 320.0,
            accel: 10.0,
            air_accel: 10.0,
            friction: 6.0,
            gravity: 800.0,
            jump_velocity: 265.0,
            step_height: 18.0,
            player_half_width: 16.0,
            player_height: 56.0,
            crouch_height: 36.0,
            eye_height: 48.0,
            crouch_eye_height: 28.0,
        }
    }
}

/// Player input for one movement step.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MoveInput {
    /// Wish direction in world space (XY plane used for movement).
    pub wish_dir: [f32; 3],
    /// True when the jump button is held this frame.
    pub jump: bool,
    /// True when crouch is held.
    pub crouch: bool,
}

/// Result of a movement step: new position/velocity and ground state.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoveOutput {
    /// New position (feet).
    pub pos: [f32; 3],
    /// New velocity.
    pub vel: [f32; 3],
    /// True if the player ended on ground.
    pub on_ground: bool,
    /// True if the player stepped up this frame.
    pub stepped_up: bool,
    /// True if the player jumped this frame.
    pub jumped: bool,
}

/// Player bounding box (AABB from feet) at a position, with current height.
pub fn player_aabb(pos: [f32; 3], half_width: f32, height: f32) -> Aabb {
    Aabb::new(
        [pos[0] - half_width, pos[1] - half_width, pos[2]],
        [pos[0] + half_width, pos[1] + half_width, pos[2] + height],
    )
}

/// Quake `PM_Friction`: decelerate the horizontal velocity on ground.
///
/// `vel` is modified in place. Classic drop = `friction * dt * speed`,
/// floored at zero.
pub fn pm_friction(vel: &mut [f32; 3], dt: f32, friction: f32) {
    let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
    if speed < 0.1 {
        vel[0] = 0.0;
        vel[1] = 0.0;
        return;
    }
    let control = friction * dt * speed;
    let newspeed = if speed < control {
        0.0
    } else {
        speed - control
    };
    let scale = newspeed / speed;
    vel[0] *= scale;
    vel[1] *= scale;
}

/// Quake `PM_Accelerate`: accelerate toward `wish_dir` on ground, clamping
/// the resulting horizontal speed to `max_speed`.
pub fn pm_accelerate(
    vel: &mut [f32; 3],
    wish_dir: [f32; 3],
    wish_speed: f32,
    dt: f32,
    accel: f32,
    max_speed: f32,
) {
    if wish_speed <= 0.0 {
        return;
    }
    // Current speed in the wish direction.
    let current = vel[0] * wish_dir[0] + vel[1] * wish_dir[1] + vel[2] * wish_dir[2];
    if current >= wish_speed {
        return;
    }
    let add_speed = wish_speed - current;
    let accel_speed = (accel * dt * wish_speed).min(add_speed);

    vel[0] += wish_dir[0] * accel_speed;
    vel[1] += wish_dir[1] * accel_speed;
    vel[2] += wish_dir[2] * accel_speed;

    clamp_speed_to(vel, max_speed);
}

/// Quake `PM_AirAccelerate`: air control that projects onto the wish
/// direction *without* clamping the final speed to `max_speed`. This is what
/// lets strafing + jumping gain speed beyond `max_speed` (bunny hopping).
pub fn pm_air_accelerate(
    vel: &mut [f32; 3],
    wish_dir: [f32; 3],
    wish_speed: f32,
    dt: f32,
    air_accel: f32,
) {
    if wish_speed <= 0.0 {
        return;
    }
    let current = vel[0] * wish_dir[0] + vel[1] * wish_dir[1] + vel[2] * wish_dir[2];
    if current >= wish_speed {
        return;
    }
    let add_speed = wish_speed - current;
    // Classic Quake caps the air-control wish speed at 30 um/s.
    let accel_speed = (air_accel * dt * wish_speed.min(30.0)).min(add_speed);

    vel[0] += wish_dir[0] * accel_speed;
    vel[1] += wish_dir[1] * accel_speed;
    vel[2] += wish_dir[2] * accel_speed;
    // NOTE: no clamp to max_speed here — this is the strafe-jump enabler.
}

/// Clamp the horizontal (XY) speed to `max_speed`, preserving direction.
fn clamp_speed_to(vel: &mut [f32; 3], max_speed: f32) {
    let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
    if speed > max_speed && speed > 0.0 {
        let scale = max_speed / speed;
        vel[0] *= scale;
        vel[1] *= scale;
    }
}

/// Normalize a 3-vector in place; returns its original length.
fn normalize(v: &mut [f32; 3]) -> f32 {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-8 {
        v[0] /= len;
        v[1] /= len;
        v[2] /= len;
    }
    len
}

/// Full Quake-style movement step: friction, accelerate/air-accelerate,
/// gravity, jump, then swept collision with step-up.
///
/// `pos`/`vel` are the player's feet position and velocity. `brushes` is the
/// world collision geometry.
pub fn player_move(
    pos: &mut [f32; 3],
    vel: &mut [f32; 3],
    input: &MoveInput,
    on_ground: bool,
    dt: f32,
    consts: &MoveConstants,
    brushes: &[Brush],
) -> MoveOutput {
    let height = if input.crouch {
        consts.crouch_height
    } else {
        consts.player_height
    };

    // Normalize wish direction (XY only for movement).
    let mut wish = input.wish_dir;
    wish[2] = 0.0;
    let wish_len = normalize(&mut wish);
    let wish_speed = wish_len.min(1.0) * consts.max_speed;

    let mut jumped = false;
    if on_ground {
        // Ground: friction then accelerate.
        pm_friction(vel, dt, consts.friction);
        pm_accelerate(vel, wish, wish_speed, dt, consts.accel, consts.max_speed);

        // Jump impulse.
        if input.jump {
            vel[2] = consts.jump_velocity;
            jumped = true;
        }
    } else {
        // Air: air accelerate (strafe-jump enabler).
        pm_air_accelerate(vel, wish, wish_speed, dt, consts.air_accel);
    }

    // Gravity.
    vel[2] -= consts.gravity * dt;

    // Swept collision + step-up.
    let (new_pos, new_vel, landed, stepped) = sweep_move(*pos, *vel, height, consts, dt, brushes);

    *pos = new_pos;
    *vel = new_vel;

    MoveOutput {
        pos: new_pos,
        vel: new_vel,
        on_ground: landed,
        stepped_up: stepped,
        jumped,
    }
}

/// Swept AABB movement against world brushes with iterative sliding and
/// stair step-up.
///
/// Moves along each axis separately (X, then Y, then Z), resolving
/// collisions by clamping to the brush face. If horizontal movement is
/// blocked and the obstacle is lower than `step_height`, attempts a step-up.
fn sweep_move(
    pos: [f32; 3],
    vel: [f32; 3],
    height: f32,
    consts: &MoveConstants,
    dt: f32,
    brushes: &[Brush],
) -> ([f32; 3], [f32; 3], bool, bool) {
    let half = consts.player_half_width;
    let mut p = pos;
    let mut v = vel;
    let mut landed = false;
    let mut stepped = false;

    // Move along each axis, clamping against brushes.
    for axis in 0..3 {
        let delta = v[axis] * dt;
        if delta.abs() < 1e-9 {
            continue;
        }
        let mut np = p;
        np[axis] += delta;

        // Find brushes that block this axis move; clamp to the nearest face.
        let mut blocked = false;
        let mut clamp = np[axis];
        for b in brushes {
            if !player_aabb(np, half, height).intersects(b.aabb) {
                continue;
            }
            // For horizontal moves (X, Y), ignore brushes the player is merely
            // standing on: a brush whose top is at or below the player's feet
            // is ground, not a wall. Only a brush rising above the feet blocks
            // horizontal movement. (Without this, the floor you stand on would
            // "block" horizontal motion and clamp you to its extent.)
            if axis < 2 && b.aabb.max[2] <= p[2] + 1e-3 {
                continue;
            }
            blocked = true;
            if delta > 0.0 {
                // Moving +axis: clamp against the brush's min face.
                let face = if axis == 2 {
                    b.aabb.min[axis] - height - 1e-4
                } else {
                    b.aabb.min[axis] - half - 1e-4
                };
                clamp = clamp.min(face);
            } else {
                // Moving -axis: clamp against the brush's max face.
                let face = if axis == 2 {
                    b.aabb.max[axis] + 1e-4
                } else {
                    b.aabb.max[axis] + half + 1e-4
                };
                clamp = clamp.max(face);
            }
        }

        if blocked {
            // Attempt step-up for horizontal axes (X, Y).
            if axis < 2 {
                let stepped_pos = try_step_up(
                    p,
                    [np[0], np[1], p[2]],
                    half,
                    height,
                    consts.step_height,
                    brushes,
                );
                if let Some(stepped_pos) = stepped_pos {
                    p = stepped_pos;
                    stepped = true;
                    continue;
                }
            }
            np[axis] = clamp;
            v[axis] = 0.0;
            if axis == 2 && delta < 0.0 {
                landed = true;
            }
            p = np;
        } else {
            p = np;
        }
    }

    // Ground check: probe slightly below the feet.
    let probe = player_aabb([p[0], p[1], p[2] - 1.0], half, height);
    let on_ground = brushes.iter().any(|b| probe.intersects(b.aabb));
    if on_ground && v[2] < 0.0 {
        v[2] = 0.0;
        landed = true;
    }

    (p, v, landed || on_ground, stepped)
}

/// Try to step up over a low obstacle: lift the player by `step_height`,
/// move horizontally, then drop back down. Returns the new position if the
/// step-up is valid (no collision while lifted), else `None`.
fn try_step_up(
    from: [f32; 3],
    to_xy: [f32; 3],
    half: f32,
    height: f32,
    step_height: f32,
    brushes: &[Brush],
) -> Option<[f32; 3]> {
    // Lifted position at the target XY, raised by step_height.
    let lifted = [to_xy[0], to_xy[1], from[2] + step_height];
    let lifted_aabb = player_aabb(lifted, half, height);

    // Must not collide with anything while lifted.
    for b in brushes {
        if lifted_aabb.intersects(b.aabb) {
            return None;
        }
    }

    // Drop straight down from the lifted position: find the highest brush
    // surface at or below the lifted feet (the surface we would land on).
    let mut land_z = f32::NEG_INFINITY;
    for b in brushes {
        let column = Aabb::new(
            [lifted[0] - half, lifted[1] - half, lifted[2] - 1000.0],
            [lifted[0] + half, lifted[1] + half, lifted[2]],
        );
        if column.intersects(b.aabb) {
            let top = b.aabb.max[2];
            if top <= lifted[2] + 1e-3 && top > land_z {
                land_z = top;
            }
        }
    }
    if land_z == f32::NEG_INFINITY {
        return None;
    }

    // Only step up if the rise is within the step limit.
    let rise = land_z - from[2];
    if rise > step_height + 1e-3 || rise < -1e-3 {
        return None;
    }

    Some([lifted[0], lifted[1], land_z])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::map::Aabb;

    fn flat_ground() -> Vec<Brush> {
        vec![Brush::solid(
            Aabb::new([-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 8.0]),
            0,
        )]
    }

    #[test]
    fn friction_slows_ground_speed() {
        let consts = MoveConstants::default();
        let mut vel = [300.0, 0.0, 0.0];
        pm_friction(&mut vel, 1.0 / 60.0, consts.friction);
        assert!(vel[0] < 300.0, "friction should reduce speed");
        assert!(vel[0] > 0.0);
    }

    #[test]
    fn friction_stops_slow_speed() {
        let mut vel = [0.05, 0.0, 0.0];
        pm_friction(&mut vel, 1.0 / 60.0, 6.0);
        assert_eq!(vel[0], 0.0);
    }

    #[test]
    fn accelerate_clamps_to_max_speed() {
        let consts = MoveConstants::default();
        let mut vel = [0.0, 0.0, 0.0];
        for _ in 0..120 {
            pm_accelerate(
                &mut vel,
                [1.0, 0.0, 0.0],
                consts.max_speed,
                1.0 / 60.0,
                consts.accel,
                consts.max_speed,
            );
        }
        let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
        assert!(
            speed <= consts.max_speed + 1e-3,
            "speed {speed} exceeds max"
        );
        assert!(speed > consts.max_speed * 0.9, "should approach max speed");
    }

    #[test]
    fn air_accelerate_enables_strafe_jump_speed_gain() {
        // Classic bunny-hop: strafe at ~45 degrees to the current velocity
        // while jumping each frame. Air acceleration projects onto the wish
        // direction without the max_speed clamp, so horizontal speed grows
        // beyond max_speed (Quake strafe-jumping).
        let consts = MoveConstants::default();
        let mut vel = [0.0f32, 0.0, 0.0];
        let dt = 1.0 / 60.0;
        let strafe = 45.0f32.to_radians();

        for _frame in 0..600 {
            let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
            // Wish direction = velocity direction rotated by the strafe angle.
            let wish = if speed > 1.0 {
                let vx = vel[0] / speed;
                let vy = vel[1] / speed;
                [
                    vx * strafe.cos() - vy * strafe.sin(),
                    vx * strafe.sin() + vy * strafe.cos(),
                    0.0,
                ]
            } else {
                [1.0, 0.0, 0.0]
            };
            pm_air_accelerate(&mut vel, wish, consts.max_speed, dt, consts.air_accel);
            // Jump impulse each frame (bunny hop).
            vel[2] = consts.jump_velocity;
        }

        let speed = (vel[0] * vel[0] + vel[1] * vel[1]).sqrt();
        assert!(
            speed > consts.max_speed,
            "strafe-jumping should exceed max_speed (got {speed})"
        );
    }

    #[test]
    fn gravity_pulls_player_down() {
        let consts = MoveConstants::default();
        let mut vel = [0.0, 0.0, 0.0];
        let mut pos = [0.0, 0.0, 200.0];
        let brushes: Vec<Brush> = vec![];
        let input = MoveInput::default();

        let mut on_ground = false;
        for _ in 0..30 {
            let out = player_move(
                &mut pos,
                &mut vel,
                &input,
                on_ground,
                1.0 / 60.0,
                &consts,
                &brushes,
            );
            on_ground = out.on_ground;
        }
        assert!(vel[2] < 0.0, "velocity should be downward");
        assert!(pos[2] < 200.0, "position should fall");
    }

    #[test]
    fn jump_arc_returns_to_ground() {
        let consts = MoveConstants::default();
        let brushes = flat_ground();
        let mut pos = [0.0, 0.0, 8.0];
        let mut vel = [0.0, 0.0, 0.0];

        let input = MoveInput {
            jump: true,
            ..Default::default()
        };
        let out = player_move(
            &mut pos,
            &mut vel,
            &input,
            true,
            1.0 / 60.0,
            &consts,
            &brushes,
        );
        assert!(out.jumped);
        assert!(vel[2] > 0.0, "jump should give upward velocity");

        // Simulate until landing (max 3 seconds).
        let mut landed = false;
        let mut on_ground = out.on_ground;
        for _ in 0..180 {
            let out = player_move(
                &mut pos,
                &mut vel,
                &MoveInput::default(),
                on_ground,
                1.0 / 60.0,
                &consts,
                &brushes,
            );
            on_ground = out.on_ground;
            if out.on_ground && vel[2] <= 0.0 {
                landed = true;
                break;
            }
        }
        assert!(landed, "player should land after jump");
        assert!(pos[2] >= 8.0 - 1e-3, "should land on the ground");
    }

    #[test]
    fn wall_blocks_horizontal_movement() {
        let consts = MoveConstants::default();
        let brushes = vec![
            Brush::solid(Aabb::new([-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 8.0]), 0), // floor
            Brush::solid(Aabb::new([-100.0, 50.0, 0.0], [100.0, 60.0, 100.0]), 0),      // wall
        ];
        let mut pos = [0.0, 0.0, 8.0];
        let mut vel = [0.0, 0.0, 0.0];
        let input = MoveInput {
            wish_dir: [0.0, 1.0, 0.0],
            ..Default::default()
        };

        for _ in 0..60 {
            player_move(
                &mut pos,
                &mut vel,
                &input,
                true,
                1.0 / 60.0,
                &consts,
                &brushes,
            );
        }
        assert!(
            pos[1] < 50.0 - consts.player_half_width + 1.0,
            "player passed through wall: y={}",
            pos[1]
        );
    }

    #[test]
    fn step_up_climbs_low_obstacle() {
        let consts = MoveConstants::default();
        let brushes = vec![
            Brush::solid(Aabb::new([-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 8.0]), 0), // floor
            Brush::solid(Aabb::new([-100.0, 40.0, 8.0], [100.0, 80.0, 20.0]), 0),       // step
        ];
        let mut pos = [0.0, 0.0, 8.0];
        let mut vel = [0.0, 0.0, 0.0];
        let input = MoveInput {
            wish_dir: [0.0, 1.0, 0.0],
            ..Default::default()
        };

        // Run at the step; track the highest z reached (the player climbs the
        // step, then may run off its far edge back onto the floor).
        let mut max_z = pos[2];
        let mut max_y = pos[1];
        for _ in 0..90 {
            player_move(
                &mut pos,
                &mut vel,
                &input,
                true,
                1.0 / 60.0,
                &consts,
                &brushes,
            );
            max_z = max_z.max(pos[2]);
            max_y = max_y.max(pos[1]);
        }
        assert!(
            max_z >= 20.0 - 1e-3,
            "player should step up onto the step: max_z={max_z}"
        );
        assert!(
            max_y > 40.0,
            "player should move past the step: max_y={max_y}"
        );
    }

    #[test]
    fn step_height_is_configurable() {
        // A 30-unit obstacle: climbable with step_height 40.
        let consts = MoveConstants {
            step_height: 40.0,
            ..MoveConstants::default()
        };
        let brushes = vec![
            Brush::solid(Aabb::new([-1000.0, -1000.0, 0.0], [1000.0, 1000.0, 8.0]), 0),
            Brush::solid(Aabb::new([-100.0, 40.0, 8.0], [100.0, 80.0, 38.0]), 0), // 30-high
        ];
        let mut pos = [0.0, 0.0, 8.0];
        let mut vel = [0.0, 0.0, 0.0];
        let input = MoveInput {
            wish_dir: [0.0, 1.0, 0.0],
            ..Default::default()
        };
        let mut max_z = pos[2];
        for _ in 0..90 {
            player_move(
                &mut pos,
                &mut vel,
                &input,
                true,
                1.0 / 60.0,
                &consts,
                &brushes,
            );
            max_z = max_z.max(pos[2]);
        }
        assert!(
            max_z >= 38.0 - 1e-3,
            "should climb 30-unit step with step_height 40 (max_z={max_z})"
        );
    }

    #[test]
    fn crouch_reduces_height() {
        let consts = MoveConstants::default();
        assert!(consts.crouch_height < consts.player_height);
        assert!(consts.crouch_eye_height < consts.eye_height);
    }

    #[test]
    fn arena_staircase_is_climbable_via_step_up() {
        // Integration: climb the E1M1 arena staircase with step-up movement.
        use crate::map::build_e1m1_arena;
        let arena = build_e1m1_arena();
        let consts = MoveConstants::default();
        let mut pos = arena.spawn;
        let mut vel = [0.0, 0.0, 0.0];
        let input = MoveInput {
            wish_dir: [0.0, 1.0, 0.0],
            ..Default::default()
        };

        let mut max_z = pos[2];
        for _ in 0..360 {
            player_move(
                &mut pos,
                &mut vel,
                &input,
                true,
                1.0 / 60.0,
                &consts,
                &arena.brushes,
            );
            max_z = max_z.max(pos[2]);
            if pos[1] > 300.0 {
                break;
            }
        }
        assert!(
            max_z >= 128.0 - 1e-3,
            "player should climb stairs to bridge (max_z={max_z}, y={})",
            pos[1]
        );
    }
}
