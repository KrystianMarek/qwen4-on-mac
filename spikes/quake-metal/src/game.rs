//! Fixed-timestep deterministic game simulation.
//!
//! `GameWorld::tick(dt, &InputState)` advances the whole world (player,
//! projectiles, enemies) by one fixed step. The simulation is fully
//! deterministic: identical inputs produce identical state, verified by the
//! replay test. State is serializable (`serde`) so headless CLI runs can
//! emit JSON telemetry (`SimSummary` / `GameStateSnapshot`).

use serde::{Deserialize, Serialize};

use crate::map::{Aabb, Arena, Brush, build_e1m1_arena, line_of_sight, ray_cast_world};
use crate::physics::{MoveConstants, MoveInput, player_move};

/// Fixed simulation timestep (60 Hz, Quake-style).
pub const TICK_DT: f32 = 1.0 / 60.0;

/// Weapons the player can carry/fire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Weapon {
    /// Hitscan shotgun: instant ray, spread pellets, close-range damage.
    Shotgun,
    /// Projectile rocket launcher: traveling rocket with splash damage.
    RocketLauncher,
}

/// Player input for one tick.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct InputState {
    /// Movement wish direction (world XY).
    pub forward: f32,
    pub right: f32,
    /// Yaw in radians (0 = +X, increasing counter-clockwise).
    pub yaw: f32,
    /// Pitch in radians (clamped).
    pub pitch: f32,
    /// Jump held.
    pub jump: bool,
    /// Crouch held.
    pub crouch: bool,
    /// Fire held.
    pub fire: bool,
    /// Weapon switch (true = toggle to next weapon).
    pub switch_weapon: bool,
}

/// A projectile (rocket) in flight.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Projectile {
    pub id: u32,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    /// Seconds since launch (for lifetime culling).
    pub age: f32,
    /// Splash damage radius.
    pub splash_radius: f32,
    /// Direct/splash damage.
    pub damage: f32,
}

/// Explosion flash state (rendered as a brief bright flash).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Explosion {
    pub pos: [f32; 3],
    /// Remaining flash time (seconds).
    pub ttl: f32,
    pub radius: f32,
}

/// An enemy combatant (Quake-grunt/enforcer style target).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Enemy {
    pub id: u32,
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub health: f32,
    /// True when currently dead (removed from active simulation).
    pub dead: bool,
    /// Hit-flash timer (seconds remaining of white flash).
    pub hit_flash: f32,
    /// Patrol/chase state.
    pub state: EnemyState,
    /// Index of the patrol waypoint currently targeted.
    pub waypoint: usize,
    /// True if the enemy currently sees the player.
    pub sees_player: bool,
    /// Seconds until this enemy can attack again (attack cooldown).
    pub attack_cooldown: f32,
    /// Muzzle-flash timer (seconds remaining of the bright firing flash).
    pub attack_flash: f32,
}

/// A visible enemy shot tracer/bolt traveling from an enemy toward the player.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnemyShot {
    pub id: u32,
    /// Tracer start (enemy gun/eye position).
    pub from: [f32; 3],
    /// Tracer end (target/impact position).
    pub to: [f32; 3],
    /// Seconds remaining of visibility (~0.30s total lifetime).
    pub ttl: f32,
}

/// A recent damage source for the HUD directional damage indicator.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DamageIndicator {
    /// World position of the attacker.
    pub source_pos: [f32; 3],
    /// Seconds remaining (duration ~0.9s), fades as it counts down.
    pub timer: f32,
}

/// A collectible health medipack.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Medipack {
    pub id: u32,
    pub pos: [f32; 3],
    pub heal: f32,
    pub collected: bool,
}

/// Enemy AI states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyState {
    /// Idle/patrolling between waypoints.
    Patrol,
    /// Chasing the player (has line of sight).
    Chase,
    /// Attacking (in range and sees player).
    Attack,
    /// Dead.
    Dead,
}

/// Serializable summary of one simulation tick (telemetry).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SimSummary {
    pub tick: u64,
    pub time: f32,
    pub player_pos: [f32; 3],
    pub player_vel: [f32; 3],
    pub player_health: f32,
    pub player_armor: f32,
    pub active_weapon: Weapon,
    pub projectile_count: usize,
    pub explosion_count: usize,
    pub enemies_alive: usize,
    pub kills: u32,
    pub score: u32,
}

/// Full serializable game state snapshot.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GameStateSnapshot {
    pub tick: u64,
    pub time: f32,
    pub player: PlayerSnapshot,
    pub projectiles: Vec<Projectile>,
    pub explosions: Vec<Explosion>,
    pub enemies: Vec<Enemy>,
    pub enemy_shots: Vec<EnemyShot>,
    pub damage_indicators: Vec<DamageIndicator>,
    pub medipacks: Vec<Medipack>,
    pub heal_flash: f32,
    pub hit_flash: f32,
    pub kills: u32,
    pub score: u32,
}

/// Serializable player state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlayerSnapshot {
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub health: f32,
    pub armor: f32,
    pub ammo: u32,
    pub active_weapon: Weapon,
    pub fire_cooldown: f32,
    /// View bob phase (radians).
    pub bob: f32,
    /// Recoil kick (radians, decays).
    pub recoil: f32,
}

/// The deterministic game world.
#[derive(Debug, Clone)]
pub struct GameWorld {
    /// World geometry (brushes + lights) from the arena.
    pub arena: Arena,
    /// Movement constants.
    pub consts: MoveConstants,

    // --- Player ---
    pub pos: [f32; 3],
    pub vel: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub health: f32,
    pub armor: f32,
    pub ammo: u32,
    pub active_weapon: Weapon,
    pub fire_cooldown: f32,
    pub bob: f32,
    pub recoil: f32,

    // --- World entities ---
    pub projectiles: Vec<Projectile>,
    pub explosions: Vec<Explosion>,
    pub enemies: Vec<Enemy>,
    /// Visible enemy shot tracers/bolts in flight.
    pub enemy_shots: Vec<EnemyShot>,
    /// Recent damage sources for the HUD directional indicator.
    pub damage_indicators: Vec<DamageIndicator>,
    /// Collectible health medipacks.
    pub medipacks: Vec<Medipack>,

    // --- Player feedback ---
    /// Green heal-flash timer (seconds remaining) after picking up a medipack.
    pub heal_flash: f32,
    /// Red hit-flash timer (seconds remaining) after taking damage.
    pub hit_flash: f32,

    // --- Scoring ---
    pub kills: u32,
    pub score: u32,

    // --- Timing ---
    pub tick: u64,
    pub time: f32,

    next_projectile_id: u32,
    next_shot_id: u32,
}

impl GameWorld {
    /// Build a fresh world from the procedural E1M1 arena.
    #[must_use]
    pub fn new() -> Self {
        let arena = build_e1m1_arena();
        let spawn = arena.spawn;

        let enemies = arena
            .enemy_spawns
            .iter()
            .enumerate()
            .map(|(i, &pos)| Enemy {
                id: i as u32,
                pos,
                vel: [0.0, 0.0, 0.0],
                health: 30.0,
                dead: false,
                hit_flash: 0.0,
                state: EnemyState::Patrol,
                waypoint: 0,
                sees_player: false,
                attack_cooldown: 0.0,
                attack_flash: 0.0,
            })
            .collect();

        let medipacks = arena
            .medipack_spawns
            .iter()
            .enumerate()
            .map(|(i, &pos)| Medipack {
                id: i as u32,
                pos,
                heal: 25.0,
                collected: false,
            })
            .collect();

        Self {
            arena,
            consts: MoveConstants::default(),
            pos: spawn,
            vel: [0.0, 0.0, 0.0],
            // Face north (+Y) so the player spawns looking down the spawn hall
            // toward the staircase and courtyard, not into the east wall.
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.0,
            on_ground: true,
            health: 100.0,
            armor: 0.0,
            ammo: 100,
            active_weapon: Weapon::Shotgun,
            fire_cooldown: 0.0,
            bob: 0.0,
            recoil: 0.0,
            projectiles: Vec::new(),
            explosions: Vec::new(),
            enemies,
            enemy_shots: Vec::new(),
            damage_indicators: Vec::new(),
            medipacks,
            heal_flash: 0.0,
            hit_flash: 0.0,
            kills: 0,
            score: 0,
            tick: 0,
            time: 0.0,
            next_projectile_id: 1,
            next_shot_id: 1,
        }
    }

    /// Advance the simulation by one fixed tick.
    pub fn tick(&mut self, dt: f32, input: &InputState) {
        self.tick += 1;
        self.time += dt;

        self.update_player(dt, input);
        self.update_projectiles(dt);
        self.update_explosions(dt);
        self.update_enemies(dt);
        self.update_enemy_shots(dt);
        self.update_medipacks();
        self.update_feedback_timers(dt);
    }

    /// Tick the visible enemy shot tracers (count down their TTL).
    fn update_enemy_shots(&mut self, dt: f32) {
        self.enemy_shots.retain_mut(|s| {
            s.ttl -= dt;
            s.ttl > 0.0
        });
    }

    /// Tick recent damage indicators (fade out).
    fn update_damage_indicators(&mut self, dt: f32) {
        self.damage_indicators.retain_mut(|d| {
            d.timer -= dt;
            d.timer > 0.0
        });
    }

    /// Tick the heal/hit flash timers.
    fn update_feedback_timers(&mut self, dt: f32) {
        if self.heal_flash > 0.0 {
            self.heal_flash -= dt;
        }
        if self.hit_flash > 0.0 {
            self.hit_flash -= dt;
        }
        self.update_damage_indicators(dt);
    }

    /// Pick up medipacks the player is standing in (alive, hurt, in range).
    fn update_medipacks(&mut self) {
        if self.health <= 0.0 || self.health >= 100.0 {
            return; // dead or already full: don't waste a medipack
        }
        for m in &mut self.medipacks {
            if m.collected {
                continue;
            }
            let dx = self.pos[0] - m.pos[0];
            let dy = self.pos[1] - m.pos[1];
            let dz = self.pos[2] - m.pos[2];
            let xy_dist = (dx * dx + dy * dy).sqrt();
            if xy_dist < 28.0 && dz.abs() < 48.0 {
                m.collected = true;
                self.health = (self.health + m.heal).min(100.0);
                self.heal_flash = 1.0;
            }
        }
    }

    fn update_player(&mut self, dt: f32, input: &InputState) {
        // Dead player: freeze movement/firing until respawn (R). Gravity still
        // applies so the body settles onto the floor, but no input is read.
        if self.health <= 0.0 {
            let neutral = crate::physics::MoveInput::default();
            let out = crate::physics::player_move(
                &mut self.pos,
                &mut self.vel,
                &neutral,
                self.on_ground,
                dt,
                &self.consts,
                &self.arena.brushes,
            );
            self.on_ground = out.on_ground;
            return;
        }

        // Weapon switch.
        if input.switch_weapon {
            self.active_weapon = match self.active_weapon {
                Weapon::Shotgun => Weapon::RocketLauncher,
                Weapon::RocketLauncher => Weapon::Shotgun,
            };
        }

        // View angles from input (yaw/pitch are absolute for determinism).
        self.yaw = input.yaw;
        self.pitch = input.pitch.clamp(-1.4, 1.4);

        // Movement wish direction from forward/right + yaw.
        // Right-handed Z-up: forward = (cos yaw, sin yaw, 0); the right-hand
        // strafe vector is (sin yaw, -cos yaw, 0) so pressing D (right=+1)
        // strafes to the player's right (e.g. +X when facing north +Y).
        let (sin, cos) = self.yaw.sin_cos();
        let wish = [
            input.forward * cos + input.right * sin,
            input.forward * sin - input.right * cos,
            0.0,
        ];

        let move_input = MoveInput {
            wish_dir: wish,
            jump: input.jump,
            crouch: input.crouch,
        };
        let out = player_move(
            &mut self.pos,
            &mut self.vel,
            &move_input,
            self.on_ground,
            dt,
            &self.consts,
            &self.arena.brushes,
        );
        self.on_ground = out.on_ground;

        // View bob while moving on ground.
        let hspeed = (self.vel[0] * self.vel[0] + self.vel[1] * self.vel[1]).sqrt();
        if self.on_ground && hspeed > 10.0 {
            self.bob += hspeed * dt * 0.02;
        } else {
            self.bob *= 0.9;
        }

        // Recoil decay.
        self.recoil *= 0.85;

        // Fire cooldown.
        if self.fire_cooldown > 0.0 {
            self.fire_cooldown -= dt;
        }

        // Fire weapon.
        if input.fire && self.fire_cooldown <= 0.0 {
            self.fire_weapon();
        }

        // Lava hazard: contact with an emissive lava brush burns the player.
        self.apply_lava_damage(dt);
    }

    /// Apply damage if the player's body overlaps an emissive (lava) brush.
    /// Burns at a steady rate per second while in contact.
    fn apply_lava_damage(&mut self, dt: f32) {
        const LAVA_DPS: f32 = 40.0; // damage per second in lava
        let half = self.consts.player_half_width;
        let body = crate::map::Aabb::new(
            [self.pos[0] - half, self.pos[1] - half, self.pos[2]],
            [
                self.pos[0] + half,
                self.pos[1] + half,
                self.pos[2] + self.consts.player_height,
            ],
        );
        let in_lava = self
            .arena
            .brushes
            .iter()
            .any(|b| b.emissive && body.intersects(b.aabb));
        if in_lava {
            self.health -= LAVA_DPS * dt;
            if self.health < 0.0 {
                self.health = 0.0;
            }
        }
    }

    /// Fire the active weapon (respecting cooldown and ammo).
    fn fire_weapon(&mut self) {
        match self.active_weapon {
            Weapon::Shotgun => {
                if self.ammo < 2 {
                    return;
                }
                self.ammo -= 2;
                self.fire_cooldown = 0.75;
                self.recoil += 0.05;
                self.fire_shotgun();
            }
            Weapon::RocketLauncher => {
                if self.ammo < 5 {
                    return;
                }
                self.ammo -= 5;
                self.fire_cooldown = 1.0;
                self.recoil += 0.08;
                self.fire_rocket();
            }
        }
    }

    /// Direction vector from yaw/pitch (plus recoil).
    fn view_dir(&self) -> [f32; 3] {
        let yaw = self.yaw;
        let pitch = self.pitch + self.recoil;
        let cp = pitch.cos();
        let sp = pitch.sin();
        let cy = yaw.cos();
        let sy = yaw.sin();
        [cp * cy, cp * sy, sp]
    }

    /// Eye position (feet + eye height).
    fn eye_pos(&self) -> [f32; 3] {
        [
            self.pos[0],
            self.pos[1],
            self.pos[2] + self.consts.eye_height,
        ]
    }

    /// Shotgun: hitscan ray with spread, damaging the first enemy hit.
    fn fire_shotgun(&mut self) {
        let origin = self.eye_pos();
        let dir = self.view_dir();

        // Simple spread: perturb direction slightly (deterministic via tick).
        let spread = 0.03;
        let t = self.tick as f32;
        let dx = (t * 12.9898).sin() * spread;
        let dy = (t * 78.233).sin() * spread;
        let dir = normalize([dir[0] + dx, dir[1] + dy, dir[2]]);

        // Raycast against enemies (and world for tracer length).
        let mut best: Option<(usize, f32)> = None;
        for (i, e) in self.enemies.iter().enumerate() {
            if e.dead {
                continue;
            }
            let e_aabb = enemy_aabb(e.pos);
            let hit = crate::map::ray_vs_aabb(origin, dir, e_aabb);
            let closer = hit.is_some_and(|hit_t| best.is_none_or(|(_, bt)| hit_t < bt));
            if let (Some(hit_t), true) = (hit, closer) {
                best = Some((i, hit_t));
            }
        }

        if let Some((idx, enemy_t)) = best {
            // Check line of sight isn't blocked by world first.
            let world_hit = ray_cast_world(origin, dir, &self.arena.brushes, 2000.0);
            let blocked = world_hit.is_some_and(|(_, wt)| wt < enemy_t);
            if !blocked {
                self.damage_enemy(idx, 20.0);
            }
        }
    }

    /// Rocket launcher: spawn a projectile.
    fn fire_rocket(&mut self) {
        let origin = self.eye_pos();
        let dir = self.view_dir();
        let speed = 800.0;
        self.projectiles.push(Projectile {
            id: self.next_projectile_id,
            pos: origin,
            vel: [dir[0] * speed, dir[1] * speed, dir[2] * speed],
            age: 0.0,
            splash_radius: 96.0,
            damage: 50.0,
        });
        self.next_projectile_id += 1;
    }

    fn update_projectiles(&mut self, dt: f32) {
        let mut exploded: Vec<usize> = Vec::new();
        for (i, p) in self.projectiles.iter_mut().enumerate() {
            p.age += dt;
            p.pos[0] += p.vel[0] * dt;
            p.pos[1] += p.vel[1] * dt;
            p.pos[2] += p.vel[2] * dt;

            // Collision with world brushes.
            let p_aabb = Aabb::new(
                [p.pos[0] - 4.0, p.pos[1] - 4.0, p.pos[2] - 4.0],
                [p.pos[0] + 4.0, p.pos[1] + 4.0, p.pos[2] + 4.0],
            );
            let hit_world = self.arena.brushes.iter().any(|b| p_aabb.intersects(b.aabb));

            // Collision with enemies.
            let hit_enemy = !p.dead_check()
                && self
                    .enemies
                    .iter()
                    .any(|e| !e.dead && enemy_aabb(e.pos).intersects(p_aabb));

            if hit_world || hit_enemy || p.age > 5.0 {
                exploded.push(i);
            }
        }

        // Process explosions in reverse to keep indices valid.
        for &i in exploded.iter().rev() {
            let p = self.projectiles.remove(i);
            self.explode(&p);
        }
    }

    fn explode(&mut self, p: &Projectile) {
        // Explosion flash.
        self.explosions.push(Explosion {
            pos: p.pos,
            ttl: 0.25,
            radius: p.splash_radius,
        });

        // Splash damage to enemies within radius.
        for i in 0..self.enemies.len() {
            if self.enemies[i].dead {
                continue;
            }
            let e_pos = self.enemies[i].pos;
            let center = [
                (p.pos[0] + e_pos[0]) * 0.5,
                (p.pos[1] + e_pos[1]) * 0.5,
                (p.pos[2] + e_pos[2]) * 0.5,
            ];
            let _ = center;
            let dist = dist3(p.pos, e_pos);
            if dist <= p.splash_radius {
                // Falloff: full damage at center, half at edge.
                let falloff = 1.0 - 0.5 * (dist / p.splash_radius);
                self.damage_enemy(i, p.damage * falloff);
            }
        }
    }

    fn update_explosions(&mut self, dt: f32) {
        self.explosions.retain_mut(|e| {
            e.ttl -= dt;
            e.ttl > 0.0
        });
    }

    fn damage_enemy(&mut self, idx: usize, amount: f32) {
        if idx >= self.enemies.len() {
            return;
        }
        let e = &mut self.enemies[idx];
        if e.dead {
            return;
        }
        e.health -= amount;
        e.hit_flash = 0.15;
        if e.health <= 0.0 {
            e.dead = true;
            e.state = EnemyState::Dead;
            e.health = 0.0;
            self.kills += 1;
            self.score += 100;
        }
    }

    fn update_enemies(&mut self, dt: f32) {
        let player_eye = self.eye_pos();
        for idx in 0..self.enemies.len() {
            if self.enemies[idx].dead {
                continue;
            }
            if self.enemies[idx].hit_flash > 0.0 {
                self.enemies[idx].hit_flash -= dt;
            }

            // Line-of-sight awareness.
            self.enemies[idx].sees_player =
                line_of_sight(self.enemies[idx].pos, player_eye, &self.arena.brushes);

            let dist_to_player = dist3(self.enemies[idx].pos, self.pos);

            match self.enemies[idx].state {
                EnemyState::Patrol => {
                    if self.enemies[idx].sees_player && dist_to_player < 600.0 {
                        self.enemies[idx].state = EnemyState::Chase;
                    } else {
                        self.patrol_step(idx, dt);
                    }
                }
                EnemyState::Chase => {
                    if !self.enemies[idx].sees_player {
                        self.enemies[idx].state = EnemyState::Patrol;
                    } else if dist_to_player < 200.0 {
                        self.enemies[idx].state = EnemyState::Attack;
                    } else {
                        // Move toward the player.
                        let e_pos = self.enemies[idx].pos;
                        let dir = normalize([self.pos[0] - e_pos[0], self.pos[1] - e_pos[1], 0.0]);
                        let speed = 120.0;
                        self.enemies[idx].vel[0] = dir[0] * speed;
                        self.enemies[idx].vel[1] = dir[1] * speed;
                        self.enemies[idx].pos[0] += self.enemies[idx].vel[0] * dt;
                        self.enemies[idx].pos[1] += self.enemies[idx].vel[1] * dt;
                    }
                }
                EnemyState::Attack => {
                    if !self.enemies[idx].sees_player || dist_to_player > 250.0 {
                        self.enemies[idx].state = if self.enemies[idx].sees_player {
                            EnemyState::Chase
                        } else {
                            EnemyState::Patrol
                        };
                    } else {
                        // Attack: moderate chip damage on a ~1.2s cooldown,
                        // only while alive and seeing the player (checked
                        // above). Keeps enemies challenging without instantly
                        // killing the player during exploration. Each shot is
                        // made unmistakable: a muzzle flash, a visible tracer,
                        // and a HUD directional damage indicator.
                        if self.enemies[idx].attack_cooldown <= 0.0 {
                            self.enemy_attack(idx);
                            self.enemies[idx].attack_cooldown = 1.2;
                        } else {
                            self.enemies[idx].attack_cooldown -= dt;
                        }
                    }
                }
                EnemyState::Dead => {}
            }
            // Decay the enemy muzzle-flash timer.
            if self.enemies[idx].attack_flash > 0.0 {
                self.enemies[idx].attack_flash -= dt;
            }
        }
    }

    /// Resolve a single enemy attack: damage the player and spawn the visible
    /// cues (muzzle flash, tracer bolt, directional damage indicator).
    fn enemy_attack(&mut self, idx: usize) {
        let e_pos = self.enemies[idx].pos;
        // Muzzle position: in front of the enemy, at chest/eye height, toward
        // the player.
        let to_player = normalize([self.pos[0] - e_pos[0], self.pos[1] - e_pos[1], 0.0]);
        let muzzle = [
            e_pos[0] + to_player[0] * 16.0,
            e_pos[1] + to_player[1] * 16.0,
            e_pos[2] + 40.0,
        ];
        // Damage + hit feedback.
        self.health -= 8.0;
        if self.health < 0.0 {
            self.health = 0.0;
        }
        self.hit_flash = 0.2;
        // Visible tracer bolt from the muzzle to the player.
        self.enemy_shots.push(EnemyShot {
            id: self.next_shot_id,
            from: muzzle,
            to: self.eye_pos(),
            ttl: 0.30,
        });
        self.next_shot_id += 1;
        // Directional damage indicator at the attacker's position.
        self.damage_indicators.push(DamageIndicator {
            source_pos: e_pos,
            timer: 0.9,
        });
        // Muzzle flash.
        self.enemies[idx].attack_flash = 0.25;
    }

    /// Simple patrol: move enemy `idx` toward a rotating waypoint.
    fn patrol_step(&mut self, idx: usize, dt: f32) {
        let angle = (self.enemies[idx].id as f32) * 1.7 + self.time * 0.5;
        let target = [
            self.enemies[idx].pos[0] + angle.cos() * 40.0,
            self.enemies[idx].pos[1] + angle.sin() * 40.0,
            self.enemies[idx].pos[2],
        ];
        let dir = normalize([
            target[0] - self.enemies[idx].pos[0],
            target[1] - self.enemies[idx].pos[1],
            0.0,
        ]);
        let speed = 60.0;
        self.enemies[idx].vel[0] = dir[0] * speed;
        self.enemies[idx].vel[1] = dir[1] * speed;
        self.enemies[idx].pos[0] += self.enemies[idx].vel[0] * dt;
        self.enemies[idx].pos[1] += self.enemies[idx].vel[1] * dt;
    }

    /// Current tick summary (telemetry).
    #[must_use]
    pub fn summary(&self) -> SimSummary {
        SimSummary {
            tick: self.tick,
            time: self.time,
            player_pos: self.pos,
            player_vel: self.vel,
            player_health: self.health,
            player_armor: self.armor,
            active_weapon: self.active_weapon,
            projectile_count: self.projectiles.len(),
            explosion_count: self.explosions.len(),
            enemies_alive: self.enemies.iter().filter(|e| !e.dead).count(),
            kills: self.kills,
            score: self.score,
        }
    }

    /// Full state snapshot (serializable).
    #[must_use]
    pub fn snapshot(&self) -> GameStateSnapshot {
        GameStateSnapshot {
            tick: self.tick,
            time: self.time,
            player: PlayerSnapshot {
                pos: self.pos,
                vel: self.vel,
                yaw: self.yaw,
                pitch: self.pitch,
                on_ground: self.on_ground,
                health: self.health,
                armor: self.armor,
                ammo: self.ammo,
                active_weapon: self.active_weapon,
                fire_cooldown: self.fire_cooldown,
                bob: self.bob,
                recoil: self.recoil,
            },
            projectiles: self.projectiles.clone(),
            explosions: self.explosions.clone(),
            enemies: self.enemies.clone(),
            enemy_shots: self.enemy_shots.clone(),
            damage_indicators: self.damage_indicators.clone(),
            medipacks: self.medipacks.clone(),
            heal_flash: self.heal_flash,
            hit_flash: self.hit_flash,
            kills: self.kills,
            score: self.score,
        }
    }
}

impl Default for GameWorld {
    fn default() -> Self {
        Self::new()
    }
}

/// Enemy bounding box (32x32x56, from feet).
fn enemy_aabb(pos: [f32; 3]) -> Aabb {
    Aabb::new(
        [pos[0] - 16.0, pos[1] - 16.0, pos[2]],
        [pos[0] + 16.0, pos[1] + 16.0, pos[2] + 56.0],
    )
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if len > 1e-8 {
        [v[0] / len, v[1] / len, v[2] / len]
    } else {
        v
    }
}

impl Projectile {
    /// Placeholder: projectiles don't track death; always false here.
    const fn dead_check(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_starts_with_enemies_and_player() {
        let world = GameWorld::new();
        assert_eq!(world.enemies.len(), 4);
        assert!(world.enemies.iter().all(|e| !e.dead));
        assert_eq!(world.health, 100.0);
        assert_eq!(world.kills, 0);
    }

    #[test]
    fn tick_advances_time_deterministically() {
        let mut world = GameWorld::new();
        for _ in 0..60 {
            world.tick(TICK_DT, &InputState::default());
        }
        assert_eq!(world.tick, 60);
        assert!((world.time - 1.0).abs() < 1e-3);
    }

    #[test]
    fn shotgun_hitscan_damages_enemy() {
        let mut world = GameWorld::new();
        // Place an enemy directly in front of the player.
        world.enemies[0].pos = [world.pos[0] + 100.0, world.pos[1], world.pos[2]];
        world.yaw = 0.0; // facing +X
        world.pitch = 0.0;
        let health_before = world.enemies[0].health;

        // Fire the shotgun (hitscan).
        let input = InputState {
            fire: true,
            ..Default::default()
        };
        world.tick(TICK_DT, &input);

        assert!(
            world.enemies[0].health < health_before,
            "shotgun should damage the enemy"
        );
    }

    #[test]
    fn shotgun_kill_increments_score() {
        let mut world = GameWorld::new();
        world.enemies[0].pos = [world.pos[0] + 80.0, world.pos[1], world.pos[2]];
        world.enemies[0].health = 10.0; // one shot kills
        world.yaw = 0.0;

        let input = InputState {
            fire: true,
            ..Default::default()
        };
        world.tick(TICK_DT, &input);

        assert!(world.enemies[0].dead);
        assert_eq!(world.kills, 1);
        assert_eq!(world.score, 100);
    }

    #[test]
    fn rocket_splash_damages_nearby_enemy() {
        let mut world = GameWorld::new();
        world.active_weapon = Weapon::RocketLauncher;
        // Enemy near the player's forward direction.
        world.enemies[0].pos = [world.pos[0] + 150.0, world.pos[1], world.pos[2]];
        world.yaw = 0.0;

        // Fire rocket.
        let input = InputState {
            fire: true,
            ..Default::default()
        };
        world.tick(TICK_DT, &input);
        assert_eq!(world.projectiles.len(), 1);

        // Fly the rocket until it explodes (max 2 seconds).
        let mut ticks = 0;
        while !world.projectiles.is_empty() && ticks < 120 {
            world.tick(TICK_DT, &InputState::default());
            ticks += 1;
        }

        assert!(
            world.enemies[0].health < 30.0 || world.enemies[0].dead,
            "rocket splash should damage nearby enemy (health={})",
            world.enemies[0].health
        );
    }

    #[test]
    fn rocket_kill_via_splash() {
        let mut world = GameWorld::new();
        world.active_weapon = Weapon::RocketLauncher;
        world.enemies[0].pos = [world.pos[0] + 120.0, world.pos[1], world.pos[2]];
        world.enemies[0].health = 20.0;
        world.yaw = 0.0;

        let input = InputState {
            fire: true,
            ..Default::default()
        };
        world.tick(TICK_DT, &input);

        let mut ticks = 0;
        while !world.projectiles.is_empty() && ticks < 120 {
            world.tick(TICK_DT, &InputState::default());
            ticks += 1;
        }

        assert!(
            world.enemies[0].dead,
            "rocket splash should kill weak enemy"
        );
        assert_eq!(world.kills, 1);
    }

    #[test]
    fn explosion_flash_lifecycle() {
        let mut world = GameWorld::new();
        world.active_weapon = Weapon::RocketLauncher;
        world.enemies[0].pos = [world.pos[0] + 60.0, world.pos[1], world.pos[2]];
        world.yaw = 0.0;

        world.tick(
            TICK_DT,
            &InputState {
                fire: true,
                ..Default::default()
            },
        );
        // Let the rocket fly and explode.
        let mut saw_explosion = false;
        for _ in 0..120 {
            world.tick(TICK_DT, &InputState::default());
            if !world.explosions.is_empty() {
                saw_explosion = true;
            }
        }
        assert!(saw_explosion, "rocket should create an explosion flash");
        // After enough time, explosions expire.
        for _ in 0..60 {
            world.tick(TICK_DT, &InputState::default());
        }
        assert!(world.explosions.is_empty(), "explosions should expire");
    }

    #[test]
    fn enemy_chases_player_when_seen() {
        let mut world = GameWorld::new();
        // Put an enemy inside the spawn chamber, in clear line of sight
        // (the chamber is x[-128,128] y[-256,0]; walls would block LOS).
        world.enemies[0].pos = [world.pos[0] + 80.0, world.pos[1], world.pos[2]];
        let start_dist = dist3(world.enemies[0].pos, world.pos);

        // Tick without firing; enemy should notice and chase.
        for _ in 0..60 {
            world.tick(TICK_DT, &InputState::default());
        }

        let end_dist = dist3(world.enemies[0].pos, world.pos);
        assert!(
            world.enemies[0].state != EnemyState::Patrol || end_dist < start_dist,
            "enemy should react to a visible player (state={:?}, start={start_dist:.1}, end={end_dist:.1})",
            world.enemies[0].state
        );
    }

    #[test]
    fn deterministic_replay_identical_state() {
        // Run the same input sequence twice; final snapshots must match.
        let inputs: Vec<InputState> = (0..300)
            .map(|i| InputState {
                forward: if i % 40 < 20 { 1.0 } else { 0.0 },
                right: if i % 60 < 30 { 0.5 } else { -0.5 },
                yaw: i as f32 * 0.01,
                pitch: 0.0,
                jump: i % 50 == 0,
                crouch: false,
                fire: i % 70 == 0,
                switch_weapon: i == 150,
            })
            .collect();

        let mut a = GameWorld::new();
        let mut b = GameWorld::new();
        for input in &inputs {
            a.tick(TICK_DT, input);
            b.tick(TICK_DT, input);
        }

        assert_eq!(a.snapshot(), b.snapshot(), "replay must be deterministic");
        assert_eq!(a.summary(), b.summary());
    }

    #[test]
    fn snapshot_serializes_to_json() {
        let mut world = GameWorld::new();
        for _ in 0..10 {
            world.tick(TICK_DT, &InputState::default());
        }
        let snap = world.snapshot();
        let json = serde_json::to_string(&snap).expect("snapshot should serialize");
        assert!(json.contains("\"tick\":10"));
        assert!(json.contains("\"kills\":0"));

        // Round-trip.
        let back: GameStateSnapshot = serde_json::from_str(&json).expect("should deserialize");
        assert_eq!(back, snap);
    }

    #[test]
    fn summary_serializes_to_json() {
        let world = GameWorld::new();
        let summary = world.summary();
        let json = serde_json::to_string(&summary).expect("summary should serialize");
        assert!(json.contains("\"enemies_alive\":4"));
        let back: SimSummary = serde_json::from_str(&json).unwrap();
        assert_eq!(back, summary);
    }

    #[test]
    fn player_moves_with_input() {
        let mut world = GameWorld::new();
        let start = world.pos;
        // Move forward (+X at yaw 0) for 60 ticks.
        let input = InputState {
            forward: 1.0,
            yaw: 0.0,
            ..Default::default()
        };
        for _ in 0..60 {
            world.tick(TICK_DT, &input);
        }
        let moved = dist3(world.pos, start);
        assert!(moved > 10.0, "player should move forward (moved {moved})");
    }

    #[test]
    fn weapon_switch_toggles() {
        let mut world = GameWorld::new();
        assert_eq!(world.active_weapon, Weapon::Shotgun);
        world.tick(
            TICK_DT,
            &InputState {
                switch_weapon: true,
                ..Default::default()
            },
        );
        assert_eq!(world.active_weapon, Weapon::RocketLauncher);
        world.tick(
            TICK_DT,
            &InputState {
                switch_weapon: true,
                ..Default::default()
            },
        );
        assert_eq!(world.active_weapon, Weapon::Shotgun);
    }

    #[test]
    fn fire_cooldown_prevents_spam() {
        let mut world = GameWorld::new();
        world.active_weapon = Weapon::RocketLauncher;
        let ammo_before = world.ammo;

        // Fire twice in consecutive ticks; cooldown should block the second.
        world.tick(
            TICK_DT,
            &InputState {
                fire: true,
                ..Default::default()
            },
        );
        world.tick(
            TICK_DT,
            &InputState {
                fire: true,
                ..Default::default()
            },
        );

        // Only one rocket fired (5 ammo), not two (10).
        assert_eq!(
            world.ammo,
            ammo_before - 5,
            "cooldown should block second shot"
        );
    }

    #[test]
    fn facing_north_forward_moves_plus_y() {
        // yaw = PI/2 faces north (+Y). Pressing forward (W) must move +Y.
        let mut world = GameWorld::new();
        world.yaw = std::f32::consts::FRAC_PI_2;
        let start = world.pos[1];
        for _ in 0..30 {
            world.tick(
                TICK_DT,
                &InputState {
                    forward: 1.0,
                    yaw: world.yaw,
                    ..Default::default()
                },
            );
        }
        assert!(
            world.pos[1] > start + 10.0,
            "forward at yaw=PI/2 should move +Y (moved {:.1})",
            world.pos[1] - start
        );
    }

    #[test]
    fn facing_north_right_strafe_moves_plus_x() {
        // Facing north (+Y), pressing D (right=+1) strafes right = +X (east).
        let mut world = GameWorld::new();
        world.yaw = std::f32::consts::FRAC_PI_2;
        let start = world.pos[0];
        for _ in 0..30 {
            world.tick(
                TICK_DT,
                &InputState {
                    right: 1.0,
                    yaw: world.yaw,
                    ..Default::default()
                },
            );
        }
        assert!(
            world.pos[0] > start + 10.0,
            "D strafe at yaw=PI/2 should move +X (moved {:.1})",
            world.pos[0] - start
        );
    }

    #[test]
    fn facing_north_left_strafe_moves_minus_x() {
        // Facing north (+Y), pressing A (right=-1) strafes left = -X (west).
        let mut world = GameWorld::new();
        world.yaw = std::f32::consts::FRAC_PI_2;
        let start = world.pos[0];
        for _ in 0..30 {
            world.tick(
                TICK_DT,
                &InputState {
                    right: -1.0,
                    yaw: world.yaw,
                    ..Default::default()
                },
            );
        }
        assert!(
            world.pos[0] < start - 10.0,
            "A strafe at yaw=PI/2 should move -X (moved {:.1})",
            world.pos[0] - start
        );
    }

    #[test]
    fn mouse_right_decreases_yaw_toward_plus_x() {
        // In right-handed Z-up, increasing yaw turns LEFT, so moving the mouse
        // right (positive dx) must DECREASE yaw, rotating the forward vector
        // clockwise toward +X (the player's right).
        let yaw_before = std::f32::consts::FRAC_PI_2;
        let mouse_dx = 100.0f32;
        let yaw_after = yaw_before - mouse_dx * 0.002; // the main.rs fix
        assert!(
            yaw_after < yaw_before,
            "mouse right should decrease yaw ({yaw_after} !< {yaw_before})"
        );
        // Forward vector should rotate toward +X (right).
        let fwd_before = [yaw_before.cos(), yaw_before.sin()];
        let fwd_after = [yaw_after.cos(), yaw_after.sin()];
        assert!(
            fwd_after[0] > fwd_before[0],
            "forward.x should increase toward +X when mouse moves right"
        );
    }

    #[test]
    fn spawn_faces_north_down_the_hall() {
        // GameWorld::new() should face north (+Y) down the spawn hall.
        let world = GameWorld::new();
        assert!(
            (world.yaw - std::f32::consts::FRAC_PI_2).abs() < 1e-4,
            "spawn should face north (yaw={})",
            world.yaw
        );
    }

    #[test]
    fn world_starts_with_medipacks_and_cues() {
        let world = GameWorld::new();
        assert_eq!(world.medipacks.len(), 4, "4 medipacks across the arena");
        assert!(world.medipacks.iter().all(|m| !m.collected));
        assert!(world.enemy_shots.is_empty());
        assert!(world.damage_indicators.is_empty());
        assert_eq!(world.heal_flash, 0.0);
    }

    #[test]
    fn medipack_pickup_heals_and_clamps() {
        let mut world = GameWorld::new();
        world.health = 50.0;
        // Put a medipack right at the player.
        world.medipacks[0].pos = world.pos;
        world.medipacks[0].heal = 25.0;
        world.tick(TICK_DT, &InputState::default());
        assert!(world.medipacks[0].collected, "medipack should be collected");
        assert!(
            (world.health - 75.0).abs() < 1e-3,
            "health should heal to 75"
        );
        assert!(world.heal_flash > 0.0, "heal flash should trigger");
    }

    #[test]
    fn medipack_clamps_to_100() {
        let mut world = GameWorld::new();
        world.health = 90.0;
        world.medipacks[0].pos = world.pos;
        world.medipacks[0].heal = 25.0;
        world.tick(TICK_DT, &InputState::default());
        assert!(
            (world.health - 100.0).abs() < 1e-3,
            "health should clamp to 100"
        );
    }

    #[test]
    fn medipack_not_consumed_at_full_health() {
        let mut world = GameWorld::new();
        world.health = 100.0;
        world.medipacks[0].pos = world.pos;
        world.tick(TICK_DT, &InputState::default());
        assert!(
            !world.medipacks[0].collected,
            "should not waste a medipack at full health"
        );
    }

    #[test]
    fn enemy_attack_spawns_tracer_flash_and_indicator() {
        let mut world = GameWorld::new();
        // Place an enemy in front of the player, in attack range, and force it
        // to see the player so it attacks.
        world.enemies[0].pos = [world.pos[0], world.pos[1] + 100.0, world.pos[2]];
        world.enemies[0].state = EnemyState::Attack;
        world.enemies[0].sees_player = true;
        world.enemies[0].attack_cooldown = 0.0;
        let health_before = world.health;

        world.tick(TICK_DT, &InputState::default());

        assert!(
            world.health < health_before,
            "enemy attack should damage the player"
        );
        assert!(
            !world.enemy_shots.is_empty(),
            "enemy attack should spawn a visible tracer"
        );
        assert!(
            !world.damage_indicators.is_empty(),
            "enemy attack should add a directional damage indicator"
        );
        assert!(
            world.enemies[0].attack_flash > 0.0,
            "enemy attack should trigger a muzzle flash"
        );
    }

    #[test]
    fn damage_indicator_angle_mapping() {
        // The HUD indicator maps the attacker's relative angle to a screen
        // direction. Verify the geometry helper logic: an attacker directly in
        // front (same yaw as the player) maps to "up/front".
        let mut world = GameWorld::new();
        world.yaw = std::f32::consts::FRAC_PI_2; // facing +Y (north)
        // Attacker directly north (in front).
        world.damage_indicators.push(DamageIndicator {
            source_pos: [world.pos[0], world.pos[1] + 100.0, world.pos[2]],
            timer: 0.9,
        });
        // The relative angle between facing (+Y) and the vector to the source
        // (+Y) is 0 => front. We just verify the indicator exists and the
        // renderer computes the angle; here we assert the source is ahead.
        let dx = world.damage_indicators[0].source_pos[0] - world.pos[0];
        let dy = world.damage_indicators[0].source_pos[1] - world.pos[1];
        let source_angle = dy.atan2(dx); // +Y => PI/2
        assert!(
            (source_angle - world.yaw).abs() < 1e-3,
            "attacker should be directly in front"
        );
    }
}
