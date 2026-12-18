//! Neon Dash core: pure gameplay for a Geometry-Dash-style rhythm platformer.
//!
//! No rendering, no I/O. One block = 1.0 world unit, +y is up.
//! `grav_dir` is +1 for normal gravity (pulls toward -y) and -1 for reversed
//! gravity (pulls toward +y, e.g. ball/spider on a ceiling).
//! The velocity component along the gravity axis is called `axis` below:
//! positive means moving *away* from the surface the player stands on
//! ("up" relative to gravity), negative means falling toward it.

pub mod level;

pub use level::{Level, LevelBuilder, Orb, Pad, Portal, Spike};

/// All 9 Geometry Dash gamemodes (2.2 roster).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Cube,
    Ship,
    Ball,
    Ufo,
    Wave,
    Robot,
    Spider,
    Swing,
    Jetpack,
}

pub const ALL_MODES: [Mode; 9] = [
    Mode::Cube,
    Mode::Ship,
    Mode::Ball,
    Mode::Ufo,
    Mode::Wave,
    Mode::Robot,
    Mode::Spider,
    Mode::Swing,
    Mode::Jetpack,
];

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Cube => "Cube",
            Mode::Ship => "Ship",
            Mode::Ball => "Ball",
            Mode::Ufo => "UFO",
            Mode::Wave => "Wave",
            Mode::Robot => "Robot",
            Mode::Spider => "Spider",
            Mode::Swing => "Swing Copter",
            Mode::Jetpack => "Jetpack",
        }
    }

    /// Short control hint shown in menus.
    pub fn hint(self) -> &'static str {
        match self {
            Mode::Cube => "tap / hold to jump",
            Mode::Ship => "hold to fly up",
            Mode::Ball => "tap to flip gravity",
            Mode::Ufo => "tap to flap",
            Mode::Wave => "hold = up-right, release = down-right",
            Mode::Robot => "hold to charge, release to jump",
            Mode::Spider => "tap to teleport to the opposite surface",
            Mode::Swing => "tap to flip swing direction",
            Mode::Jetpack => "hold to thrust",
        }
    }

    pub fn required_letter(self) -> char {
        match self {
            Mode::Cube => 'C',
            Mode::Ship => 'S',
            Mode::Ball => 'B',
            Mode::Ufo => 'U',
            Mode::Wave => 'W',
            Mode::Robot => 'R',
            Mode::Spider => 'P',
            Mode::Swing => 'G',
            Mode::Jetpack => 'J',
        }
    }
}

/// One frame of player input. `pressed`/`released` are edge events and are
/// only true on the first substep they are passed to.
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub holding: bool,
    pub pressed: bool,
    pub released: bool,
}

impl Input {
    pub fn idle() -> Self {
        Self::default()
    }
    pub fn hold() -> Self {
        Input { holding: true, pressed: false, released: false }
    }
    pub fn tap() -> Self {
        Input { holding: true, pressed: true, released: false }
    }
}

#[derive(Clone, Debug)]
pub struct Player {
    pub mode: Mode,
    /// Centre of the player hitbox, in blocks.
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// +1 normal gravity, -1 reversed.
    pub grav_dir: i32,
    /// Swing Copter only: +1 accelerating away from gravity, -1 toward it.
    /// Starts at -1 (diving/falling); every tap flips it.
    pub swing_dir: i32,
    /// Degrees, counter-clockwise positive (y-up world).
    pub rotation: f32,
    pub grounded: bool,
    pub speed_factor: f32,
    /// Robot charge 0..=1 (and reused as a generic hold timer).
    pub charge: f32,
    pub buffer: f32,
    pub prev_holding: bool,
    pub dead: bool,
}

impl Player {
    pub fn new() -> Self {
        Player {
            mode: Mode::Cube,
            x: 1.5,
            y: 0.45,
            vx: 0.0,
            vy: 0.0,
            grav_dir: 1,
            swing_dir: -1,
            rotation: 0.0,
            grounded: true,
            speed_factor: 1.0,
            charge: 0.0,
            buffer: 0.0,
            prev_holding: false,
            dead: false,
        }
    }

    /// Half-size of the hitbox in blocks.
    pub fn half(&self) -> f32 {
        match self.mode {
            Mode::Wave => 0.34,
            Mode::Ship => 0.42,
            _ => 0.45,
        }
    }

    fn snap_rotation(&mut self) {
        self.rotation = if self.grav_dir == 1 { 0.0 } else { 180.0 };
    }
}

impl Default for Player {
    fn default() -> Self {
        Self::new()
    }
}

// Physics constants calibrated to real Geometry Dash at 1x speed, in
// blocks/second (measured from GD 2.2 gameplay):
//   cube jump: v0 20.5, g 95  -> apex 2.21 blocks, airtime 0.43 s
//   ship: accel up 58 / gravity 45, vmax 12
//   ball gravity 80, ufo flap 12.5 with g 57 (hop ~1.4 blocks)
//   wave flies at atan(0.86) ~ 40 degrees, spider falls with cube gravity
//   swing copter: tap flips acceleration direction, |a| 45, vmax 12
// Horizontal speeds: slow 8.372, normal 10.386, fast 12.914 blocks/s.
const CUBE_GRAVITY: f32 = 95.0;
const CUBE_JUMP: f32 = 20.5;
const SHIP_GRAVITY: f32 = 45.0;
const SHIP_THRUST: f32 = 103.0; // added to gravity while holding: net +58
const BALL_GRAVITY: f32 = 80.0;
const UFO_GRAVITY: f32 = 57.0;
const UFO_FLAP: f32 = 12.5;
const ROBOT_GRAVITY: f32 = 95.0;
const ROBOT_JUMP_MIN: f32 = 14.0;
const ROBOT_JUMP_MAX: f32 = 26.0;
const ROBOT_CHARGE_TIME: f32 = 0.30;
const SPIDER_GRAVITY: f32 = 95.0;
const SWING_ACCEL: f32 = 45.0;
const JETPACK_GRAVITY: f32 = 35.0;
const JETPACK_THRUST: f32 = 90.0;
const PAD_POWER: f32 = 24.5;
const ORB_POWER: f32 = 21.0;
const SUBSTEP: f32 = 1.0 / 240.0;

fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo { lo } else if v > hi { hi } else { v }
}

/// Step one fixed substep. `orbs_used[i]` tracks orb consumption this attempt.
pub fn step_player(p: &mut Player, level: &Level, input: Input, dt: f32, orbs_used: &mut [bool]) {
    if p.dead || dt <= 0.0 {
        return;
    }
    let mut g = p.grav_dir as f32;
    if input.pressed {
        p.buffer = 0.15;
    } else if p.buffer > 0.0 {
        p.buffer = (p.buffer - dt).max(0.0);
    }

    let speed = level.speed * p.speed_factor;
    p.vx = speed;

    let mut axis = p.vy * g; // + = away from gravity surface
    let was_grounded = p.grounded;

    // ---- per-mode physics -------------------------------------------------
    match p.mode {
        Mode::Cube => {
            axis -= CUBE_GRAVITY * dt;
            axis = axis.max(-32.0);
            if was_grounded {
                p.vy = 0.0;
                axis = 0.0;
                p.snap_rotation();
                if input.holding || p.buffer > 0.0 {
                    axis = CUBE_JUMP;
                    p.buffer = 0.0;
                    p.grounded = false;
                }
            } else {
                p.rotation -= g * 420.0 * dt;
            }
        }
        Mode::Ship => {
            axis -= SHIP_GRAVITY * dt;
            if input.holding {
                axis += SHIP_THRUST * dt;
            }
            axis = clamp(axis, -12.0, 12.0);
            p.rotation = clamp(axis * 3.2, -38.0, 38.0);
        }
        Mode::Ball => {
            axis -= BALL_GRAVITY * dt;
            axis = axis.max(-18.0);
            if was_grounded {
                p.vy = 0.0;
                axis = 0.0;
                p.snap_rotation();
                if input.holding || p.buffer > 0.0 {
                    p.grav_dir = -p.grav_dir;
                    p.buffer = 0.0;
                    p.grounded = false;
                    // snap_rotation uses the new grav_dir next landing;
                    // flip the icon instantly so the swap reads clearly.
                    p.rotation = if p.grav_dir == 1 { 0.0 } else { 180.0 };
                    g = p.grav_dir as f32;
                    axis = 2.0; // small push away from the new surface
                }
            } else {
                p.rotation -= g * 420.0 * dt;
            }
        }
        Mode::Ufo => {
            axis -= UFO_GRAVITY * dt;
            axis = axis.max(-10.5);
            if input.pressed || p.buffer > 0.0 {
                axis = UFO_FLAP;
                p.buffer = 0.0;
                p.grounded = false;
            }
            p.rotation = clamp(axis * 2.2, -25.0, 25.0);
        }
        Mode::Wave => {
            let comp = speed * 0.86;
            axis = if input.holding { comp } else { -comp };
            p.rotation = if input.holding { 40.7 * g } else { -40.7 * g };
        }
        Mode::Robot => {
            axis -= ROBOT_GRAVITY * dt;
            axis = axis.max(-32.0);
            if was_grounded {
                p.vy = 0.0;
                axis = 0.0;
                p.snap_rotation();
                if input.holding {
                    p.charge = (p.charge + dt / ROBOT_CHARGE_TIME).min(1.0);
                    if p.charge >= 1.0 {
                        axis = ROBOT_JUMP_MAX;
                        p.charge = 0.0;
                        p.grounded = false;
                    }
                } else if input.released && p.charge > 0.02 {
                    axis = ROBOT_JUMP_MIN + (ROBOT_JUMP_MAX - ROBOT_JUMP_MIN) * p.charge;
                    p.charge = 0.0;
                    p.grounded = false;
                }
            } else {
                p.charge = 0.0;
                p.rotation -= g * 400.0 * dt;
            }
        }
        Mode::Spider => {
            axis -= SPIDER_GRAVITY * dt;
            axis = axis.max(-20.0);
            if was_grounded {
                p.vy = 0.0;
                axis = 0.0;
                p.snap_rotation();
                if input.pressed || p.buffer > 0.0 {
                    p.buffer = 0.0;
                    spider_teleport(p, level);
                    // teleport sets grounded/grav_dir; recompute axis frame.
                    g = p.grav_dir as f32;
                    axis = 0.0;
                }
            }
        }
        Mode::Swing => {
            // GD Swing Copter: each tap flips the acceleration direction.
            // Holding does not thrust by itself.
            if input.pressed {
                p.swing_dir = -p.swing_dir;
            }
            axis += p.swing_dir as f32 * SWING_ACCEL * dt;
            axis = clamp(axis, -12.0, 12.0);
            p.rotation = clamp(axis * 5.0, -70.0, 70.0);
        }
        Mode::Jetpack => {
            axis -= JETPACK_GRAVITY * dt;
            if input.holding {
                axis += JETPACK_THRUST * dt;
            }
            axis = clamp(axis, -12.0, 10.0);
            p.rotation = clamp(axis * 2.5, -28.0, 28.0);
        }
    }

    // Yellow orbs: tap while overlapping.
    if input.pressed && p.mode != Mode::Wave && p.mode != Mode::Spider {
        for (i, orb) in level.orbs.iter().enumerate() {
            if i < orbs_used.len() && !orbs_used[i] {
                let dx = p.x - orb.x;
                let dy = p.y - orb.y;
                if dx * dx + dy * dy < 0.95 * 0.95 {
                    orbs_used[i] = true;
                    axis = ORB_POWER;
                    p.grounded = false;
                    p.buffer = 0.0;
                    break;
                }
            }
        }
    }

    p.vy = axis * g;
    p.prev_holding = input.holding;

    // ---- integrate --------------------------------------------------------
    let prev_x = p.x;
    let prev_y = p.y;
    let h = p.half();
    p.x += p.vx * dt;
    p.y += p.vy * dt;

    // ---- solid collision --------------------------------------------------
    let mut grounded_new = false;
    let tx1 = (p.x - h).floor() as i32;
    let tx2 = (p.x + h - 1e-4).floor() as i32;
    let ty1 = (p.y - h).floor() as i32;
    let ty2 = (p.y + h - 1e-4).floor() as i32;
    let mut died_on_wall = false;
    for tx in tx1..=tx2 {
        for ty in ty1..=ty2 {
            if !level.is_solid(tx, ty) {
                continue;
            }
            let left = tx as f32;
            let right = left + 1.0;
            let bottom = ty as f32;
            let top = bottom + 1.0;
            if p.x - h >= right || p.x + h <= left || p.y - h >= top || p.y + h <= bottom {
                continue; // touched after a previous snap in this loop
            }
            let prev_bottom = prev_y - h;
            let prev_top = prev_y + h;
            let prev_right = prev_x + h;
            if p.grav_dir == 1 && p.vy <= 0.0 && prev_bottom >= top - 0.25 {
                p.y = top + h;
                p.vy = 0.0;
                grounded_new = true;
            } else if p.grav_dir == -1 && p.vy >= 0.0 && prev_top <= bottom + 0.25 {
                p.y = bottom - h;
                p.vy = 0.0;
                grounded_new = true;
            } else if p.grav_dir == 1 && p.vy > 0.0 && prev_top <= bottom + 0.25 {
                // bonked a ceiling while moving up: slide, don't die
                p.y = bottom - h;
                p.vy = 0.0;
            } else if p.grav_dir == -1 && p.vy < 0.0 && prev_bottom >= top - 0.25 {
                p.y = top + h;
                p.vy = 0.0;
            } else if prev_right <= left + 0.25 {
                died_on_wall = true; // ran face-first into a wall
            } else {
                // Deep overlap (e.g. spawned inside): push out upward
                // relative to gravity instead of tunnelling through.
                p.y = if p.grav_dir == 1 { top + h } else { bottom - h };
                p.vy = 0.0;
                grounded_new = true;
            }
        }
    }
    if died_on_wall {
        p.dead = true;
        return;
    }
    // Standing exactly on a surface gives zero penetration, so the tile
    // below/above falls outside the overlap range above and grounded
    // would flicker every other substep (breaking robot charge, ball
    // flips, hold-jumps...). Probe the surface tile in the gravity
    // direction: grounded iff a solid sits within a hair of the feet/head
    // and we are not moving away from that surface.
    let mut grounded_probe = false;
    if !grounded_new {
        let toward = p.vy * p.grav_dir as f32; // <= 0: moving toward the surface
        if toward <= 0.5 {
            let (ty, dist) = if p.grav_dir == 1 {
                let surf = p.y - h;
                let ty = (surf - 0.02).floor() as i32;
                (ty, surf - (ty as f32 + 1.0))
            } else {
                let surf = p.y + h;
                let ty = (surf + 0.02).floor() as i32;
                (ty, ty as f32 - surf)
            };
            if dist >= -0.01 && dist <= 0.06 {
                let qx1 = (p.x - h + 0.02).floor() as i32;
                let qx2 = (p.x + h - 0.02).floor() as i32;
                for tx in qx1..=qx2 {
                    if level.is_solid(tx, ty) {
                        grounded_probe = true;
                        break;
                    }
                }
            }
        }
    }
    p.grounded = grounded_new || grounded_probe;

    // ---- spikes ------------------------------------------------------------
    let sh = if p.mode == Mode::Wave { 0.30 } else { h };
    for s in &level.spikes {
        let (sx1, sx2, sy1, sy2) = if s.down {
            (
                s.x as f32 + 0.38,
                s.x as f32 + 0.62,
                s.y as f32 + 0.45,
                s.y as f32 + 1.0,
            )
        } else {
            (
                s.x as f32 + 0.38,
                s.x as f32 + 0.62,
                s.y as f32,
                s.y as f32 + 0.55,
            )
        };
        if p.x + sh > sx1 && p.x - sh < sx2 && p.y + sh > sy1 && p.y - sh < sy2 {
            p.dead = true;
            return;
        }
    }

    // ---- pads ---------------------------------------------------------------
    for pad in &level.pads {
        let px1 = pad.x as f32;
        let py = pad.y as f32;
        if p.x + h > px1 && p.x - h < px1 + 1.0 && p.y - h < py + 0.5 && p.y + h > py {
            let axis_now = p.vy * p.grav_dir as f32;
            if axis_now <= 1.0 {
                p.vy = p.grav_dir as f32 * PAD_POWER;
                p.grounded = false;
            }
        }
    }

    // ---- portals ------------------------------------------------------------
    for portal in &level.portals {
        if prev_x < portal.x && p.x >= portal.x && p.y >= portal.y_min && p.y <= portal.y_max {
            apply_portal(p, portal.mode, portal.speed_factor);
        }
    }

    // ---- fell out of the world ----------------------------------------------
    if p.y < level.death_y || p.y > level.ceil_y + 14.0 {
        p.dead = true;
    }
}

fn apply_portal(p: &mut Player, mode: Mode, speed_factor: f32) {
    p.mode = mode;
    if speed_factor > 0.0 {
        p.speed_factor = speed_factor;
    }
    // Most portals restore normal gravity; Ball and Spider keep the
    // current gravity direction (that is how reversed setups are built).
    match mode {
        Mode::Ball | Mode::Spider => {}
        _ => {
            p.grav_dir = 1;
        }
    }
    p.charge = 0.0;
    if mode == Mode::Swing {
        p.swing_dir = -1; // start diving, like entering a swing section in GD
    }
    if matches!(mode, Mode::Cube | Mode::Robot) && p.grounded {
        p.snap_rotation();
    }
    if mode == Mode::Cube || mode == Mode::Robot || mode == Mode::Spider {
        // keep vy sane through the transition
        p.vy = clamp(p.vy, -20.0, 20.0);
    }
}

/// Spider: teleport to the nearest solid surface in the direction opposite
/// the current gravity (floor -> ceiling above, ceiling -> floor below),
/// in the player's current column. Falls back to a gravity flip.
fn spider_teleport(p: &mut Player, level: &Level) {
    let h = p.half();
    let tx = p.x.floor() as i32;
    if p.grav_dir == 1 {
        // standing on a floor: find first solid tile above
        let mut ty = (p.y + h).floor() as i32 + 1;
        while ty <= (p.y + h).floor() as i32 + 14 {
            if level.is_solid(tx, ty) {
                p.y = ty as f32 - h;
                p.grav_dir = -1;
                p.vy = 0.0;
                p.grounded = true;
                p.snap_rotation();
                return;
            }
            ty += 1;
        }
    } else {
        let mut ty = (p.y - h).floor() as i32 - 1;
        while ty >= (p.y - h).floor() as i32 - 14 {
            if level.is_solid(tx, ty) {
                p.y = ty as f32 + 1.0 + h;
                p.grav_dir = 1;
                p.vy = 0.0;
                p.grounded = true;
                p.snap_rotation();
                return;
            }
            ty -= 1;
        }
    }
    // No opposite surface in range: just flip gravity in place.
    p.grav_dir = -p.grav_dir;
    p.vy = 0.0;
    p.grounded = false;
}

/// A running attempt: player + level + orb state.
#[derive(Clone)]
pub struct Game {
    pub level: Level,
    pub player: Player,
    pub orbs_used: Vec<bool>,
}

impl Game {
    pub fn new(level: Level) -> Self {
        let n = level.orbs.len();
        Game { level, player: Player::new(), orbs_used: vec![false; n] }
    }

    pub fn step(&mut self, input: Input, frame_dt: f32) {
        if self.player.dead {
            return;
        }
        let mut remaining = frame_dt.min(0.1);
        let mut first = true;
        while remaining > 1e-6 {
            let h = remaining.min(SUBSTEP);
            let inp = if first {
                input
            } else {
                Input { holding: input.holding, pressed: false, released: false }
            };
            // clone-free borrow shuffle: step_player only needs &Level.
            let orbs_ptr: &mut [bool] = &mut self.orbs_used;
            let level_ref: &Level = &self.level;
            step_player(&mut self.player, level_ref, inp, h, orbs_ptr);
            if self.player.dead {
                break;
            }
            first = false;
            remaining -= h;
        }
    }

    pub fn progress(&self) -> f32 {
        let e = self.level.end_x.max(1.0);
        clamp(self.player.x / e, 0.0, 1.0)
    }

    pub fn percent(&self) -> u32 {
        (self.progress() * 100.0) as u32
    }

    pub fn is_complete(&self) -> bool {
        !self.player.dead && self.player.x >= self.level.end_x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat_level() -> Level {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.build()
    }

    fn run(game: &mut Game, seconds: f32, input: Input) {
        let steps = (seconds * 60.0) as i32;
        for i in 0..steps {
            let inp = if i == 0 { input } else { Input { holding: input.holding, ..input } };
            let inp = Input { pressed: i == 0 && input.pressed, released: false, holding: inp.holding };
            game.step(inp, 1.0 / 60.0);
            if game.player.dead {
                break;
            }
        }
    }

    #[test]
    fn cube_jump_height_and_landing() {
        let mut g = Game::new(flat_level());
        let mut peak = 0.0f32;
        for i in 0..60 {
            let inp = Input { holding: i == 0, pressed: i == 0, released: false };
            g.step(inp, 1.0 / 60.0);
            peak = peak.max(g.player.y);
            if g.player.dead { panic!("cube died on flat ground"); }
        }
        // GD cube jump: apex 2.21 blocks above the feet -> centre ~2.66
        assert!(peak > 2.3 && peak < 3.0, "peak {peak}");
        run(&mut g, 0.5, Input::idle());
        assert!(g.player.grounded, "cube should land");
    }

    #[test]
    fn cube_runs_into_spike_and_dies() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.spike(10, 0);
        let mut g = Game::new(b.build());
        run(&mut g, 2.0, Input::idle());
        assert!(g.player.dead);
    }

    #[test]
    fn cube_can_jump_a_single_spike() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.spike(10, 0);
        let mut g = Game::new(b.build());
        // run, jump shortly before the spike, keep holding to re-jump safely past it
        for i in 0..180 {
            let near = g.player.x > 7.2 && g.player.x < 8.6;
            let inp = if i == 0 || near {
                Input { holding: near, pressed: near && !g.player.prev_holding, released: false }
            } else {
                Input::idle()
            };
            g.step(inp, 1.0 / 60.0);
            if g.player.dead { break; }
        }
        assert!(!g.player.dead, "cube should survive a timed single-spike jump");
        assert!(g.player.x > 12.0);
    }

    #[test]
    fn ball_flips_gravity_on_tap_and_lands_on_ceiling() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.ceiling(5, 40, 6);
        b.portal(2, Mode::Ball, 3.0);
        let mut g = Game::new(b.build());
        run(&mut g, 0.4, Input::idle());
        assert_eq!(g.player.mode, Mode::Ball);
        // tap to flip to the ceiling
        g.step(Input::tap(), 1.0 / 60.0);
        run(&mut g, 1.2, Input::idle());
        assert_eq!(g.player.grav_dir, -1);
        assert!(g.player.grounded, "ball should be attached to the ceiling");
        assert!(g.player.y > 5.0, "ball y {}", g.player.y);
        assert!(!g.player.dead);
    }

    #[test]
    fn ship_rises_when_holding() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.portal(2, Mode::Ship, 3.0);
        let mut g = Game::new(b.build());
        run(&mut g, 0.2, Input::idle());
        assert_eq!(g.player.mode, Mode::Ship);
        let y0 = g.player.y;
        run(&mut g, 0.6, Input::hold());
        assert!(g.player.y > y0 + 2.0, "ship {} -> {}", y0, g.player.y);
        let y1 = g.player.y;
        // ship momentum takes ~0.5s just to reverse, so give it a second
        run(&mut g, 1.2, Input::idle());
        assert!(g.player.y < y1 - 1.0, "ship should fall when released");
    }

    #[test]
    fn ufo_flaps_on_tap() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.portal(2, Mode::Ufo, 3.0);
        let mut g = Game::new(b.build());
        run(&mut g, 0.2, Input::idle());
        assert_eq!(g.player.mode, Mode::Ufo);
        g.step(Input::tap(), 1.0 / 60.0);
        assert!(g.player.vy > 5.0, "ufo vy {}", g.player.vy);
    }

    #[test]
    fn wave_moves_diagonally() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.ceiling(0, 80, 10);
        b.portal(2, Mode::Wave, 5.0);
        let mut g = Game::new(b.build());
        g.player.y = 5.0;
        run(&mut g, 0.2, Input::idle());
        assert_eq!(g.player.mode, Mode::Wave);
        g.step(Input::hold(), 1.0 / 60.0);
        assert!(g.player.vy > 4.0, "wave up vy {}", g.player.vy);
        g.step(Input::idle(), 1.0 / 60.0);
        assert!(g.player.vy < -4.0, "wave down vy {}", g.player.vy);
    }

    #[test]
    fn robot_full_charge_jumps_higher_than_tap() {
        fn peak_after_charge(charge_seconds: f32, release: bool) -> f32 {
            let mut g = Game::new(flat_level());
            g.player.mode = Mode::Robot;
            let mut peak = 0.0f32;
            let charge_steps = (charge_seconds * 60.0) as i32;
            for _i in 0..charge_steps {
                g.step(Input::hold(), 1.0 / 60.0);
                peak = peak.max(g.player.y);
            }
            if release {
                g.step(Input { holding: false, pressed: false, released: true }, 1.0 / 60.0);
            }
            for _ in 0..90 {
                g.step(Input::idle(), 1.0 / 60.0);
                peak = peak.max(g.player.y);
            }
            peak
        }
        let short = peak_after_charge(0.05, true);
        let full = peak_after_charge(0.45, true);
        assert!(full > short + 1.0, "full charge peak {full} vs tap {short}");
        assert!(full > 3.5, "full robot jump should clear ~4 blocks, peak {full}");
    }

    #[test]
    fn spider_teleports_to_ceiling() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.ceiling(5, 40, 5);
        b.portal(2, Mode::Spider, 3.0);
        let mut g = Game::new(b.build());
        run(&mut g, 0.5, Input::idle());
        assert_eq!(g.player.mode, Mode::Spider);
        g.step(Input::tap(), 1.0 / 60.0);
        run(&mut g, 0.3, Input::idle());
        assert_eq!(g.player.grav_dir, -1);
        assert!(g.player.y > 4.0, "spider should hang from ceiling y={}", g.player.y);
        // tap again: back to the floor
        g.step(Input::tap(), 1.0 / 60.0);
        run(&mut g, 0.3, Input::idle());
        assert_eq!(g.player.grav_dir, 1);
        assert!(g.player.y < 1.0, "spider should be back on floor y={}", g.player.y);
    }

    #[test]
    fn swing_tap_flips_and_jetpack_rises_when_holding() {
        // Swing Copter (GD): tap flips the acceleration direction.
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.ceiling(0, 80, 12);
        b.portal(2, Mode::Swing, 4.0);
        let mut g = Game::new(b.build());
        g.player.y = 2.0;
        run(&mut g, 0.15, Input::idle());
        assert_eq!(g.player.mode, Mode::Swing);
        let y0 = g.player.y;
        g.step(Input::tap(), 1.0 / 60.0); // flip: now accelerating up
        run(&mut g, 0.4, Input::idle());
        assert!(g.player.y > y0 + 1.0, "swing after tap y {y0} -> {}", g.player.y);
        let y1 = g.player.y;
        g.step(Input::tap(), 1.0 / 60.0); // flip back: accelerating down
        run(&mut g, 0.6, Input::idle());
        assert!(g.player.y < y1 - 0.3, "swing after 2nd tap y {y1} -> {}", g.player.y);
        assert!(!g.player.dead);

        // Jetpack: holding thrusts upward.
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 80, 0);
        b.ceiling(0, 80, 12);
        b.portal(2, Mode::Jetpack, 4.0);
        let mut g = Game::new(b.build());
        g.player.y = 2.0;
        run(&mut g, 0.15, Input::idle());
        assert_eq!(g.player.mode, Mode::Jetpack);
        let y0 = g.player.y;
        run(&mut g, 0.5, Input::hold());
        assert!(g.player.y > y0 + 1.5, "jetpack y {y0} -> {}", g.player.y);
        assert!(!g.player.dead);
    }

    #[test]
    fn portals_cover_all_nine_modes() {
        let mut b = LevelBuilder::new("Test", "Easy", 1, 10.37, 0);
        b.ground(0, 400, 0);
        b.ceiling(0, 400, 16);
        let mut x = 5;
        for m in ALL_MODES {
            b.portal(x, m, 4.0);
            x += 10;
        }
        let level = b.build();
        let mut g = Game::new(level.clone());
        // Teleport the player just in front of each portal in turn: this
        // isolates portal switching from any one mode's flight path.
        let mut x = 5.0f32;
        for m in ALL_MODES {
            g.player.x = x - 0.6;
            g.player.y = 4.0;
            g.player.vy = 0.0;
            g.player.grounded = false;
            g.player.grav_dir = 1;
            g.player.dead = false;
            for _ in 0..30 {
                g.step(Input::idle(), 1.0 / 60.0);
                if g.player.mode == m {
                    break;
                }
            }
            assert_eq!(g.player.mode, m, "portal at {x} should switch to {m:?}");
            x += 10.0;
        }
    }
}
