//! Level data and the builder used to author the three built-in levels.
//!
//! Coordinates are integer tiles: a solid at `(x, y)` occupies the square
//! `[x, x+1] x [y, y+1]`. A ground whose walking surface is `top = 0` is
//! therefore made of tiles at `y = -1, -2, -3`.

use crate::Mode;

#[derive(Clone, Copy, Debug)]
pub struct Spike {
    pub x: i32,
    /// Bottom of the spike's tile.
    pub y: i32,
    pub down: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Portal {
    pub x: f32,
    pub y_min: f32,
    pub y_max: f32,
    pub mode: Mode,
    pub speed_factor: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pad {
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct Orb {
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Debug)]
pub struct Level {
    pub name: &'static str,
    pub difficulty: &'static str,
    pub stars: u32,
    /// Cruise speed in blocks/second at speed_factor 1 (GD "normal" ~10.386).
    pub speed: f32,
    /// Theme index selecting the background palette in the app.
    pub theme: u32,
    pub solids: Vec<(i32, i32)>,
    pub spikes: Vec<Spike>,
    pub portals: Vec<Portal>,
    pub pads: Vec<Pad>,
    pub orbs: Vec<Orb>,
    pub end_x: f32,
    pub death_y: f32,
    pub ceil_y: f32,
}

impl Level {
    pub fn is_solid(&self, x: i32, y: i32) -> bool {
        self.solids.binary_search(&(x, y)).is_ok()
    }
}

pub struct LevelBuilder {
    name: &'static str,
    difficulty: &'static str,
    stars: u32,
    speed: f32,
    theme: u32,
    solids: Vec<(i32, i32)>,
    spikes: Vec<Spike>,
    portals: Vec<Portal>,
    pads: Vec<Pad>,
    orbs: Vec<Orb>,
    end_x: f32,
}

impl LevelBuilder {
    pub fn new(name: &'static str, difficulty: &'static str, stars: u32, speed: f32, theme: u32) -> Self {
        LevelBuilder {
            name,
            difficulty,
            stars,
            speed,
            theme,
            solids: Vec::new(),
            spikes: Vec::new(),
            portals: Vec::new(),
            pads: Vec::new(),
            orbs: Vec::new(),
            end_x: 0.0,
        }
    }

    pub fn solid(&mut self, x: i32, y: i32) {
        self.solids.push((x, y));
    }

    /// Solid ground whose top surface is at `top` (3 tiles deep).
    pub fn ground(&mut self, x1: i32, x2: i32, top: i32) {
        for x in x1..=x2 {
            for layer in 0..3 {
                self.solid(x, top - 1 - layer);
            }
        }
    }

    /// One-tile platform whose top surface is at `top`.
    pub fn platform(&mut self, x1: i32, x2: i32, top: i32) {
        for x in x1..=x2 {
            self.solid(x, top - 1);
        }
    }

    /// Vertical column of tiles from `y_bottom` to `y_top_tile` (inclusive tile bottoms).
    pub fn column(&mut self, x: i32, y_bottom: i32, y_top_tile: i32) {
        let mut y = y_bottom;
        while y <= y_top_tile {
            self.solid(x, y);
            y += 1;
        }
    }

    /// Ceiling slab whose underside is at `bottom` (3 tiles thick).
    pub fn ceiling(&mut self, x1: i32, x2: i32, bottom: i32) {
        for x in x1..=x2 {
            for layer in 0..3 {
                self.solid(x, bottom + layer);
            }
        }
    }

    /// Upward spike sitting on a surface at height `top`.
    pub fn spike(&mut self, x: i32, top: i32) {
        self.spikes.push(Spike { x, y: top, down: false });
    }

    pub fn spikes(&mut self, x: i32, count: i32, top: i32) {
        for i in 0..count {
            self.spike(x + i, top);
        }
    }

    /// Downward spike hanging from a ceiling whose underside is at `bottom`.
    pub fn spike_down(&mut self, x: i32, bottom: i32) {
        self.spikes.push(Spike { x, y: bottom - 1, down: true });
    }

    pub fn spikes_down(&mut self, x: i32, count: i32, bottom: i32) {
        for i in 0..count {
            self.spike_down(x + i, bottom);
        }
    }

    /// Tall gamemode portal centred at `yc`. Gates are deliberately tall
    /// (12 blocks) so crossing one mid-flight still triggers.
    pub fn portal(&mut self, x: i32, mode: Mode, yc: f32) {
        self.portal_speed(x, mode, yc, 1.0);
    }

    pub fn portal_speed(&mut self, x: i32, mode: Mode, yc: f32, speed_factor: f32) {
        self.portals.push(Portal {
            x: x as f32 + 0.5,
            y_min: yc - 6.0,
            y_max: yc + 6.0,
            mode,
            speed_factor,
        });
    }

    /// Yellow jump pad sitting on a surface at height `top`.
    pub fn pad(&mut self, x: i32, top: i32) {
        self.pads.push(Pad { x, y: top });
    }

    /// Yellow orb centred in tile `(x, y)`; tap in range to trigger.
    pub fn orb(&mut self, x: i32, y: i32) {
        self.orbs.push(Orb { x: x as f32 + 0.5, y: y as f32 + 0.5 });
    }

    pub fn finish(&mut self, x: i32) {
        self.end_x = x as f32;
    }

    pub fn build(mut self) -> Level {
        self.solids.sort_unstable();
        self.solids.dedup();
        let max_x = self.solids.iter().map(|s| s.0).max().unwrap_or(0) as f32 + 1.0;
        Level {
            name: self.name,
            difficulty: self.difficulty,
            stars: self.stars,
            speed: self.speed,
            theme: self.theme,
            solids: self.solids,
            spikes: self.spikes,
            portals: self.portals,
            pads: self.pads,
            orbs: self.orbs,
            end_x: if self.end_x > 0.0 { self.end_x } else { max_x },
            death_y: -7.0,
            ceil_y: 26.0,
        }
    }
}

// ---------------------------------------------------------------------------
// Built-in levels. Original layouts (not copies of RobTop's), each section
// teaches one gamemode before testing it.
// ---------------------------------------------------------------------------

pub fn level1() -> Level {
    let mut b = LevelBuilder::new("Neon Madness", "Easy", 1, 10.386, 0);
    // Cube intro: single/double spikes and a small staircase.
    b.ground(0, 38, 0);
    b.spike(7, 0);
    b.spike(12, 0);
    b.spikes(17, 2, 0);
    b.solid(22, 0);
    b.solid(23, 0);
    b.solid(23, 1);
    b.spike(27, 0);
    // Ship corridor between ground (ends) and a ceiling at y=8.
    b.portal(32, Mode::Ship, 3.0);
    b.ceiling(34, 54, 8);
    b.column(42, -1, 1); // pillar up to y=2
    b.column(48, 6, 10); // hanging pillar down to y=6
    b.column(52, -1, 0); // low pillar, top y=1
    b.portal(56, Mode::Cube, 3.0);
    // Cube outro: stairs, then a pad launch over a triple spike.
    b.ground(56, 96, 0);
    b.spike(61, 0);
    b.spikes(66, 2, 0);
    b.solid(71, 0);
    b.solid(72, 0);
    b.solid(72, 1);
    b.platform(73, 75, 2);
    b.spike(79, 0);
    b.pad(83, 0);
    b.spikes(84, 3, 0);
    b.finish(94);
    b.build()
}

pub fn level2() -> Level {
    let mut b = LevelBuilder::new("Pulse Runner", "Normal", 3, 10.386, 1);
    // Cube intro with a pad over a triple spike.
    b.ground(0, 58, 0);
    b.spike(8, 0);
    b.spikes(13, 2, 0);
    b.solid(18, 0);
    b.solid(19, 0);
    b.solid(19, 1);
    b.spike(22, 0);
    b.pad(26, 0);
    b.spikes(27, 3, 0);
    // UFO: hop over ground pillars and floor spikes (tap to flap).
    b.portal(32, Mode::Ufo, 3.0);
    b.column(38, -1, 1);
    b.spike(42, 0);
    b.column(46, -1, 1);
    b.spike(50, 0);
    b.column(54, -1, 1);
    // Ball: flip to the ceiling runway, ride over the floor spikes.
    b.portal(62, Mode::Ball, 3.0);
    b.ground(60, 92, 0);
    b.ceiling(64, 88, 6);
    b.spikes(71, 4, 0);
    b.spikes(80, 4, 0);
    // Wave: slower diagonal corridor, step up over a block, duck under
    // ceiling spikes.
    b.portal_speed(96, Mode::Wave, 3.0, 0.85);
    b.ground(92, 124, 0);
    b.ceiling(98, 122, 7);
    b.solid(106, 0);
    b.solid(107, 0);
    b.spikes_down(114, 2, 7);
    b.spike_down(118, 7);
    // Robot: charge-jumps over spikes and onto a high platform.
    b.portal(126, Mode::Robot, 2.5);
    b.ground(124, 150, 0);
    b.spikes(132, 3, 0);
    b.column(143, 0, 2);
    b.platform(143, 149, 3);
    // Cube finale: double spike, orb jump, pad over a triple.
    b.portal(152, Mode::Cube, 2.5);
    b.ground(150, 190, 0);
    b.spikes(157, 2, 0);
    b.spikes(164, 4, 0);
    b.orb(165, 2);
    b.pad(174, 0);
    b.spikes(175, 3, 0);
    b.finish(188);
    b.build()
}

pub fn level3() -> Level {
    let mut b = LevelBuilder::new("Polaris Verdict", "Hard", 7, 12.9, 2);
    // Cube intro at fast speed (triple spike is fair at this speed).
    b.ground(0, 36, 0);
    b.spike(7, 0);
    b.spikes(12, 2, 0);
    b.spikes(18, 3, 0);
    b.solid(25, 0);
    b.solid(26, 0);
    b.solid(26, 1);
    b.platform(27, 29, 2);
    b.spike(33, 0);
    // Ship slalom in a ceiling corridor over a pit.
    b.portal(38, Mode::Ship, 4.0);
    b.ceiling(42, 66, 9);
    b.column(46, -1, 2);
    b.column(52, 6, 11);
    b.column(58, -1, 1);
    b.portal(70, Mode::Cube, 4.0);
    b.ground(68, 140, 0);
    b.spike(74, 0);
    b.pad(79, 0);
    b.spikes(80, 3, 0);
    // Robot: long charge-jump over 4 spikes, then up to a platform.
    b.portal(88, Mode::Robot, 2.5);
    b.spikes(94, 4, 0);
    b.column(108, 0, 2);
    b.platform(108, 114, 3);
    // Spider: alternate floor/ceiling as spikes appear on each surface.
    b.portal(120, Mode::Spider, 2.5);
    b.ceiling(124, 148, 5);
    b.spike_down(130, 5);
    b.spikes(136, 3, 0);
    b.spike_down(143, 5);
    // Swing copter: hold/release slalom under a high ceiling.
    b.portal(154, Mode::Swing, 4.0);
    b.ground(150, 182, 0);
    b.ceiling(158, 180, 9);
    b.column(164, -1, 2);
    b.column(170, 6, 11);
    b.column(176, -1, 1);
    // Jetpack: floatier thrust, same style corridor.
    b.portal(186, Mode::Jetpack, 4.0);
    b.ground(182, 216, 0);
    b.ceiling(190, 214, 9);
    b.column(198, -1, 2);
    b.column(205, 6, 11);
    b.column(211, -1, 1);
    // Wave at speed: hold for steps, release for ceiling spikes.
    b.portal_speed(220, Mode::Wave, 4.0, 0.9);
    b.ground(216, 250, 0);
    b.ceiling(224, 248, 7);
    b.solid(232, 0);
    b.solid(233, 0);
    b.spikes_down(239, 2, 7);
    b.solid(243, 0);
    // Ball: ceiling ride, drop before the ceiling spikes, flip back up
    // over the final floor spikes.
    b.portal(254, Mode::Ball, 3.0);
    b.ground(250, 282, 0);
    b.ceiling(260, 282, 6);
    b.spikes(266, 4, 0);
    b.spikes_down(274, 2, 6);
    b.spikes(278, 3, 0);
    // UFO finale over pillars.
    b.portal(286, Mode::Ufo, 4.0);
    b.ground(284, 310, 0);
    b.column(294, -1, 1);
    b.column(302, -1, 2);
    // Cube outro at full speed.
    b.portal(314, Mode::Cube, 3.0);
    b.ground(312, 342, 0);
    b.spikes(319, 2, 0);
    b.spikes(325, 3, 0);
    b.pad(332, 0);
    b.spikes(333, 3, 0);
    b.finish(340);
    b.build()
}

pub fn all_levels() -> Vec<Level> {
    vec![level1(), level2(), level3()]
}
