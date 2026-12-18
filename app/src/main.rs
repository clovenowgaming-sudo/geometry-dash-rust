//! Neon Dash - a Geometry Dash remake in Rust (macroquad).
//!
//! Artwork is drawn procedurally with vector primitives, and the built-in
//! music loop is an original synth track from `tools/generate_music.py`.
//! If real Geometry Dash assets have been imported into `assets/gd/`
//! (see `tools/import_gd_assets.py`, run against a local GD assets folder),
//! the original block/spike/portal sprites and level songs are used
//! instead; those files are git-ignored and never shipped by this repo.
//! Gameplay lives in the `neondash-core` crate so it can be unit-tested
//! headlessly.

use macroquad::audio::{load_sound_from_bytes, play_sound, stop_sound, PlaySoundParams, Sound};
use macroquad::file::{load_file, set_pc_assets_folder};
use macroquad::prelude::*;
use neondash_core::level::all_levels;
use neondash_core::{Game, Input, Level, Mode, Player, ALL_MODES};
use std::collections::VecDeque;
use std::path::PathBuf;

// ---------------------------------------------------------------------------
// Small helpers
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Pt {
    x: f32,
    y: f32,
}

fn pt(x: f32, y: f32) -> Pt {
    Pt { x, y }
}

fn col(r: u8, g: u8, b: u8) -> Color {
    Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
}

fn with_alpha(c: Color, a: f32) -> Color {
    Color::new(c.r, c.g, c.b, a)
}

fn mode_color(m: Mode) -> Color {
    match m {
        Mode::Cube => col(250, 200, 60),
        Mode::Ship => col(255, 110, 60),
        Mode::Ball => col(250, 80, 180),
        Mode::Ufo => col(170, 90, 255),
        Mode::Wave => col(70, 160, 255),
        Mode::Robot => col(60, 220, 190),
        Mode::Spider => col(255, 80, 80),
        Mode::Swing => col(120, 255, 90),
        Mode::Jetpack => col(255, 170, 40),
    }
}

fn mode_index(m: Mode) -> usize {
    match m {
        Mode::Cube => 0,
        Mode::Ship => 1,
        Mode::Ball => 2,
        Mode::Ufo => 3,
        Mode::Wave => 4,
        Mode::Robot => 5,
        Mode::Spider => 6,
        Mode::Swing => 7,
        Mode::Jetpack => 8,
    }
}

/// Textures cropped from a real GD install (optional, git-ignored).
/// Every field is None when the imported assets are not present, in
/// which case the procedural vector drawing is used instead.
struct GdAssets {
    block: Option<Texture2D>,
    spike: Option<Texture2D>,
    pad: Option<Texture2D>,
    portals: [Option<Texture2D>; 9],
    players: [Option<Texture2D>; 9],
}

impl GdAssets {
    fn portal(&self, m: Mode) -> Option<&Texture2D> {
        self.portals[mode_index(m)].as_ref()
    }
    fn player(&self, m: Mode) -> Option<&Texture2D> {
        self.players[mode_index(m)].as_ref()
    }
}

async fn tex_opt(path: &str) -> Option<Texture2D> {
    load_texture(path).await.ok()
}

/// Where to find the `assets/` folder at runtime, in priority order:
/// next to the executable (downloaded builds: unzip and drop the imported
/// GD assets into `assets/gd/` beside the .exe), then `app/assets` when
/// running `cargo run` from the repo root, then `./assets`.
fn pc_assets_folder() -> String {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let cand = dir.join("assets");
            if cand.is_dir() {
                return cand.to_string_lossy().into_owned();
            }
        }
    }
    if std::path::Path::new("app/assets").is_dir() {
        return "app/assets".to_string();
    }
    "assets".to_string()
}

async fn load_gd_assets() -> GdAssets {
    set_pc_assets_folder(&pc_assets_folder());
    let portal_files = [
        "gd/portal_cube.png",
        "gd/portal_ship.png",
        "gd/portal_ball.png",
        "gd/portal_ufo.png",
        "gd/portal_wave.png",
        "gd/portal_robot.png",
        "gd/portal_spider.png",
        "gd/portal_swing.png",
        "gd/portal_jetpack.png",
    ];
    let player_files = [
        "gd/player_cube.png",
        "gd/player_ship.png",
        "gd/player_ball.png",
        "gd/player_ufo.png",
        "gd/player_wave.png",
        "gd/player_robot.png",
        "gd/player_spider.png",
        "gd/player_swing.png",
        "gd/player_jetpack.png",
    ];
    let mut portals: [Option<Texture2D>; 9] = [None, None, None, None, None, None, None, None, None];
    let mut players: [Option<Texture2D>; 9] = [None, None, None, None, None, None, None, None, None];
    for i in 0..9 {
        portals[i] = tex_opt(portal_files[i]).await;
        players[i] = tex_opt(player_files[i]).await;
    }
    GdAssets {
        block: tex_opt("gd/block.png").await,
        spike: tex_opt("gd/spike.png").await,
        pad: tex_opt("gd/pad.png").await,
        portals,
        players,
    }
}

/// Load the official level songs (gd/level1..3.mp3) if imported.
async fn load_gd_music() -> [Option<Sound>; 3] {
    let mut out: [Option<Sound>; 3] = [None, None, None];
    for i in 0..3 {
        if let Ok(bytes) = load_file(&format!("gd/level{}.mp3", i + 1)).await {
            out[i] = load_sound_from_bytes(&bytes).await.ok();
        }
    }
    out
}

fn stop_all_music(synth: &Option<Sound>, gd: &[Option<Sound>; 3]) {
    if let Some(s) = synth {
        stop_sound(s);
    }
    for t in gd {
        if let Some(s) = t {
            stop_sound(s);
        }
    }
}

fn play_for_level(synth: &Option<Sound>, gd: &[Option<Sound>; 3], level_idx: usize) {
    stop_all_music(synth, gd);
    let chosen = gd.get(level_idx).and_then(|o| o.as_ref()).or(synth.as_ref());
    if let Some(s) = chosen {
        play_sound(s, PlaySoundParams { looped: true, volume: 0.4 });
    }
}

/// Draw a texture centred at `center` with the given pixel size.
fn draw_tex_centered(tex: &Texture2D, center: Pt, w: f32, h: f32, rot_rad: f32) {
    draw_texture_ex(
        tex,
        center.x - w * 0.5,
        center.y - h * 0.5,
        WHITE,
        DrawTextureParams {
            dest_size: Some(vec2(w, h)),
            rotation: rot_rad,
            ..Default::default()
        },
    );
}

fn theme_bg(theme: u32) -> (Color, Color, Color, Color) {
    // (background, band, block fill, block outline)
    match theme % 3 {
        1 => (col(32, 8, 58), col(46, 14, 82), col(24, 16, 46), col(150, 90, 255)),
        2 => (col(42, 10, 26), col(60, 16, 38), col(30, 12, 24), col(255, 90, 110)),
        _ => (col(8, 10, 48), col(14, 18, 72), col(10, 14, 38), col(60, 190, 255)),
    }
}

fn text_w(text: &str, size: f32) -> f32 {
    measure_text(text, None, (size.max(1.0)) as u16, 1.0).width
}

fn draw_centered(text: &str, y: f32, size: f32, color: Color) {
    draw_text(text, screen_width() * 0.5 - text_w(text, size) * 0.5, y, size, color);
}

fn mouse_inside(x: f32, y: f32, w: f32, h: f32) -> bool {
    let (mx, my) = mouse_position();
    mx >= x && mx <= x + w && my >= y && my <= y + h
}

/// Draw a button; returns true on the frame it is clicked.
fn button(x: f32, y: f32, w: f32, h: f32, label: &str, size: f32, accent: Color) -> bool {
    let hovered = mouse_inside(x, y, w, h);
    let fill = if hovered { accent } else { col(16, 20, 44) };
    draw_rectangle(x, y, w, h, fill);
    draw_rectangle_lines(x, y, w, h, 2.5, accent);
    let tc = if hovered { WHITE } else { col(220, 230, 255) };
    draw_text(label, x + w * 0.5 - text_w(label, size) * 0.5, y + h * 0.5 + size * 0.35, size, tc);
    hovered && is_mouse_button_pressed(MouseButton::Left)
}

// ---------------------------------------------------------------------------
// Vector-shape rendering (the "assets": everything is drawn, nothing loaded)
// ---------------------------------------------------------------------------

fn xf1(center: Pt, scale: f32, rot_deg: f32, local: Pt) -> Pt {
    let r = rot_deg.to_radians();
    let (s, c) = r.sin_cos();
    let wx = local.x * c - local.y * s;
    let wy = local.x * s + local.y * c;
    pt(center.x + wx * scale, center.y - wy * scale)
}

fn xf(center: Pt, scale: f32, rot_deg: f32, locals: &[Pt]) -> Vec<Pt> {
    locals.iter().map(|l| xf1(center, scale, rot_deg, *l)).collect()
}

fn fill_poly(pts: &[Pt], color: Color) {
    if pts.len() < 3 {
        return;
    }
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for p in pts {
        min_y = min_y.min(p.y);
        max_y = max_y.max(p.y);
    }
    let step = 3.0f32;
    let mut y = min_y + step * 0.5;
    while y < max_y {
        let mut xs: Vec<f32> = Vec::new();
        for i in 0..pts.len() {
            let a = pts[i];
            let b = pts[(i + 1) % pts.len()];
            if (a.y <= y && b.y > y) || (b.y <= y && a.y > y) {
                xs.push(a.x + (y - a.y) * (b.x - a.x) / (b.y - a.y));
            }
        }
        xs.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let mut i = 0;
        while i + 1 < xs.len() {
            draw_line(xs[i], y, xs[i + 1], y, step * 1.7, color);
            i += 2;
        }
        y += step;
    }
}

fn poly_outline(pts: &[Pt], thickness: f32, color: Color) {
    if pts.len() < 2 {
        return;
    }
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
    }
}

fn circle_at(center: Pt, scale: f32, rot: f32, local: Pt, radius_blocks: f32, fill: Color) {
    let p = xf1(center, scale, rot, local);
    draw_circle(p.x, p.y, radius_blocks * scale, fill);
}

fn draw_player_shape(mode: Mode, center: Pt, scale: f32, rotation: f32, holding: bool, charge: f32, time: f32, assets: &GdAssets) {
    // Real GD icon if the icon sheet was imported (see import_gd_assets.py).
    if let Some(tex) = assets.player(mode) {
        let aspect = if tex.height() > 0.0 { tex.width() / tex.height() } else { 1.0 };
        let h = scale * 0.95;
        draw_tex_centered(tex, center, h * aspect, h, -rotation.to_radians());
        return;
    }
    let mc = mode_color(mode);
    let dark = col(16, 16, 24);
    let thick = (scale * 0.075).max(2.0);
    match mode {
        Mode::Cube => {
            let pts = xf(center, scale, rotation, &[pt(-0.45, -0.45), pt(0.45, -0.45), pt(0.45, 0.45), pt(-0.45, 0.45)]);
            fill_poly(&pts, mc);
            poly_outline(&pts, thick, WHITE);
            let inner = xf(center, scale, rotation, &[pt(-0.05, -0.18), pt(0.34, -0.18), pt(0.34, 0.20), pt(-0.05, 0.20)]);
            poly_outline(&inner, thick * 0.7, dark);
            let eye = xf1(center, scale, rotation, pt(0.14, 0.01));
            draw_circle(eye.x, eye.y, scale * 0.07, dark);
        }
        Mode::Ship => {
            if holding {
                let flick = 0.14 * (0.5 + 0.5 * (time * 34.0).sin());
                let flame = xf(center, scale, rotation, &[pt(-0.42, 0.10), pt(-0.78 - flick, 0.0), pt(-0.42, -0.10)]);
                fill_poly(&flame, col(80, 220, 255));
            }
            let body = xf(center, scale, rotation, &[pt(0.58, 0.0), pt(-0.45, 0.34), pt(-0.28, 0.0), pt(-0.45, -0.34)]);
            fill_poly(&body, mc);
            poly_outline(&body, thick, WHITE);
            circle_at(center, scale, rotation, pt(-0.04, 0.20), 0.20, col(255, 220, 80));
            let cock = xf1(center, scale, rotation, pt(-0.04, 0.20));
            draw_circle_lines(cock.x, cock.y, scale * 0.20, thick * 0.7, dark);
        }
        Mode::Ball => {
            draw_circle(center.x, center.y, scale * 0.45, mc);
            draw_circle_lines(center.x, center.y, scale * 0.45, thick, WHITE);
            // curved arrow on the ball face
            let mut prev: Option<Pt> = None;
            for i in 0..=10 {
                let a = (20.0 + i as f32 * 13.0).to_radians();
                let p = xf1(center, scale, rotation, pt(a.cos() * 0.27, a.sin() * 0.27));
                if let Some(q) = prev {
                    draw_line(q.x, q.y, p.x, p.y, thick * 0.8, WHITE);
                }
                prev = Some(p);
            }
        }
        Mode::Ufo => {
            let base = xf(center, scale, rotation, &[pt(0.52, -0.02), pt(0.36, -0.20), pt(-0.36, -0.20), pt(-0.52, -0.02), pt(-0.36, 0.12), pt(0.36, 0.12)]);
            fill_poly(&base, mc);
            poly_outline(&base, thick, WHITE);
            circle_at(center, scale, rotation, pt(0.0, 0.16), 0.27, col(120, 230, 255));
            circle_at(center, scale, rotation, pt(0.0, 0.17), 0.15, col(110, 240, 130));
            for ex in [-0.06f32, 0.06f32] {
                circle_at(center, scale, rotation, pt(ex, 0.19), 0.035, dark);
            }
        }
        Mode::Wave => {
            let body = xf(center, scale, rotation, &[pt(0.58, 0.0), pt(-0.42, 0.38), pt(-0.16, 0.0), pt(-0.42, -0.38)]);
            fill_poly(&body, mc);
            poly_outline(&body, thick, WHITE);
            let fin = xf(center, scale, rotation, &[pt(-0.30, 0.30), pt(-0.34, 0.52), pt(-0.10, 0.36)]);
            fill_poly(&fin, WHITE);
        }
        Mode::Robot => {
            let body = xf(center, scale, rotation, &[pt(-0.38, -0.34), pt(0.38, -0.34), pt(0.38, 0.34), pt(-0.38, 0.34)]);
            fill_poly(&body, mc);
            poly_outline(&body, thick, WHITE);
            let a = xf1(center, scale, rotation, pt(0.0, 0.34));
            let b = xf1(center, scale, rotation, pt(0.0, 0.50));
            draw_line(a.x, a.y, b.x, b.y, thick * 0.8, WHITE);
            draw_circle(b.x, b.y, scale * 0.08, col(255, 220, 80));
            let e1 = xf1(center, scale, rotation, pt(-0.20, 0.06));
            let e2 = xf1(center, scale, rotation, pt(0.22, 0.06));
            draw_line(e1.x, e1.y, e2.x, e2.y, thick, dark);
            if charge > 0.01 {
                let segs = (charge * 12.0) as i32;
                let mut prev: Option<Pt> = None;
                for i in 0..=segs {
                    let ang = (200.0 - i as f32 * (160.0 / 12.0)).to_radians();
                    let p = xf1(center, scale, rotation, pt(0.02 + ang.cos() * 0.58, 0.02 + ang.sin() * 0.58));
                    if let Some(q) = prev {
                        draw_line(q.x, q.y, p.x, p.y, thick * 0.9, col(255, 160, 40));
                    }
                    prev = Some(p);
                }
            }
        }
        Mode::Spider => {
            for side in [-1.0f32, 1.0] {
                for leg in 0..3 {
                    let sway = 0.05 * ((time * 10.0 + leg as f32 * 2.1 + if side > 0.0 { 1.3 } else { 0.0 }).sin());
                    let hip = xf1(center, scale, rotation, pt(side * 0.18, -0.08 - leg as f32 * 0.06));
                    let foot = xf1(center, scale, rotation, pt(side * (0.42 + leg as f32 * 0.07), -0.38 + sway));
                    let knee = xf1(center, scale, rotation, pt(side * 0.44, -0.18 + leg as f32 * 0.05));
                    draw_line(hip.x, hip.y, knee.x, knee.y, thick * 0.7, WHITE);
                    draw_line(knee.x, knee.y, foot.x, foot.y, thick * 0.7, WHITE);
                }
            }
            draw_circle(center.x, center.y, scale * 0.30, mc);
            draw_circle_lines(center.x, center.y, scale * 0.30, thick, WHITE);
            for ex in [-0.11f32, 0.11f32] {
                circle_at(center, scale, rotation, pt(ex, 0.05), 0.055, WHITE);
            }
        }
        Mode::Swing => {
            for end in [0.55f32, -0.55f32] {
                let p0 = xf1(center, scale, rotation, pt(0.0, end * 0.5));
                let p1 = xf1(center, scale, rotation, pt(0.0, end));
                draw_line(p0.x, p0.y, p1.x, p1.y, thick * 0.8, WHITE);
                draw_circle(p1.x, p1.y, scale * 0.17, mc);
                draw_circle_lines(p1.x, p1.y, scale * 0.17, thick * 0.6, WHITE);
            }
            let body = xf(center, scale, rotation, &[pt(-0.28, -0.28), pt(0.28, -0.28), pt(0.28, 0.28), pt(-0.28, 0.28)]);
            fill_poly(&body, col(250, 200, 60));
            poly_outline(&body, thick, WHITE);
        }
        Mode::Jetpack => {
            let pack = xf(center, scale, rotation, &[pt(-0.48, -0.28), pt(-0.22, -0.28), pt(-0.22, 0.30), pt(-0.48, 0.30)]);
            fill_poly(&pack, col(150, 150, 170));
            poly_outline(&pack, thick * 0.8, WHITE);
            if holding {
                let flick = 0.16 * (0.5 + 0.5 * (time * 38.0 + 1.0).sin());
                let flame = xf(center, scale, rotation, &[pt(-0.46, -0.26), pt(-0.35, -0.66 - flick), pt(-0.24, -0.26)]);
                fill_poly(&flame, col(255, 140, 40));
            }
            let body = xf(center, scale, rotation, &[pt(-0.10, -0.36), pt(0.44, -0.36), pt(0.44, 0.36), pt(-0.10, 0.36)]);
            fill_poly(&body, col(255, 220, 80));
            poly_outline(&body, thick, WHITE);
            let eye = xf1(center, scale, rotation, pt(0.20, 0.05));
            draw_circle(eye.x, eye.y, scale * 0.07, dark);
        }
    }
}

// ---------------------------------------------------------------------------
// World rendering
// ---------------------------------------------------------------------------

struct Cam {
    x: f32, // world x at left edge
    y: f32, // world y at bottom edge
    scale: f32,
    view_w: f32,
    view_h: f32,
}

fn w2s(cam: &Cam, wx: f32, wy: f32) -> Pt {
    pt((wx - cam.x) * cam.scale, screen_height() - (wy - cam.y) * cam.scale)
}

fn draw_background(theme: u32, cam: &Cam) {
    let (bg, band, _, _) = theme_bg(theme);
    clear_background(bg);
    let sh = screen_height();
    for i in 0..5 {
        let c = with_alpha(band, 0.55);
        draw_rectangle(0.0, sh * (i as f32) / 5.0, screen_width(), sh / 5.0 + 1.0, c);
    }
    // parallax grid of squares
    let cell = cam.scale * 2.0;
    let off_x = -(cam.x * 0.35 * cam.scale) % cell;
    let off_y = (cam.y * 0.35 * cam.scale) % cell;
    let grid_c = Color::new(1.0, 1.0, 1.0, 0.07);
    let mut sx = off_x - cell;
    while sx < screen_width() {
        let mut sy = off_y - cell;
        while sy < sh {
            draw_rectangle_lines(sx, sy, cell, cell, 1.5, grid_c);
            sy += cell;
        }
        sx += cell;
    }
}

fn draw_world(level: &Level, cam: &Cam, time: f32, orbs_used: &[bool], assets: &GdAssets) {
    let (_, _, fill, line_c) = theme_bg(level.theme);
    let s = cam.scale;
    let x1 = cam.x.floor() as i32 - 1;
    let x2 = cam.x + cam.view_w;
    // solids
    for &(tx, ty) in &level.solids {
        if tx < x1 || tx as f32 > x2 {
            continue;
        }
        let p = w2s(cam, tx as f32, ty as f32 + 1.0);
        if p.y < -s || p.y > screen_height() + s {
            continue;
        }
        if let Some(tex) = &assets.block {
            draw_texture_ex(tex, p.x, p.y, WHITE, DrawTextureParams { dest_size: Some(vec2(s, s)), ..Default::default() });
        } else {
            draw_rectangle(p.x, p.y, s + 1.0, s + 1.0, fill);
            draw_rectangle_lines(p.x, p.y, s, s, 2.0, line_c);
            if !level.is_solid(tx, ty + 1) {
                draw_line(p.x, p.y, p.x + s, p.y, 4.0, WHITE);
            }
        }
    }
    // spikes
    for sp in &level.spikes {
        if sp.x < x1 || sp.x as f32 > x2 {
            continue;
        }
        if let Some(tex) = &assets.spike {
            let c = w2s(cam, sp.x as f32 + 0.5, sp.y as f32 + 0.5);
            let rot = if sp.down { std::f32::consts::PI } else { 0.0 };
            draw_tex_centered(tex, c, s, s, rot);
            continue;
        }
        let pts = if sp.down {
            let a = w2s(cam, sp.x as f32, sp.y as f32 + 1.0);
            let b = w2s(cam, sp.x as f32 + 1.0, sp.y as f32 + 1.0);
            let tip = w2s(cam, sp.x as f32 + 0.5, sp.y as f32);
            vec![a, b, tip]
        } else {
            let a = w2s(cam, sp.x as f32, sp.y as f32);
            let b = w2s(cam, sp.x as f32 + 1.0, sp.y as f32);
            let tip = w2s(cam, sp.x as f32 + 0.5, sp.y as f32 + 1.0);
            vec![a, b, tip]
        };
        fill_poly(&pts, col(235, 240, 255));
        poly_outline(&pts, 2.5, col(20, 20, 30));
    }
    // portals (tall gates)
    for portal in &level.portals {
        if portal.x < cam.x - 3.0 || portal.x > x2 + 3.0 {
            continue;
        }
        let c = mode_color(portal.mode);
        let top_y = portal.y_max.max(cam.y + cam.view_h);
        let bot_y = portal.y_min.min(cam.y);
        let p_top = w2s(cam, portal.x, top_y.min(cam.y + cam.view_h));
        let p_bot = w2s(cam, portal.x, bot_y.max(cam.y));
        let gx = p_top.x;
        let gw = s * 0.45;
        draw_rectangle(gx - gw, p_bot.y, gw * 2.0, p_top.y - p_bot.y, with_alpha(c, 0.16));
        draw_line(gx - gw, p_bot.y, gx - gw, p_top.y, 4.0, c);
        draw_line(gx + gw, p_bot.y, gx + gw, p_top.y, 4.0, c);
        draw_line(gx - gw, p_top.y, gx + gw, p_top.y, 4.0, c);
        draw_line(gx - gw, p_bot.y, gx + gw, p_bot.y, 4.0, c);
        if let Some(tex) = assets.portal(portal.mode) {
            let cyc = (portal.y_min + portal.y_max) * 0.5;
            let c = w2s(cam, portal.x, cyc);
            if c.y > -s * 4.0 && c.y < screen_height() + s * 4.0 {
                let dh = s * 3.1;
                let aspect = if tex.height() > 0.0 { tex.width() / tex.height() } else { 0.4 };
                draw_tex_centered(tex, c, dh * aspect, dh, 0.0);
            }
        }
        let label = portal.mode.name().to_uppercase();
        let ly = (p_top.y - 10.0).max(24.0);
        draw_text(&label, gx - text_w(&label, 15.0) * 0.5, ly, 15.0, c);
    }
    // pads
    for pad in &level.pads {
        if pad.x < x1 || pad.x as f32 > x2 {
            continue;
        }
        let p = w2s(cam, pad.x as f32 + 0.5, pad.y as f32);
        if let Some(tex) = &assets.pad {
            // boost_01 chevron points right; rotate it to point up like a pad
            let c = pt(p.x, p.y - s * 0.30);
            draw_tex_centered(tex, c, s * 1.05, s * 0.85, -std::f32::consts::FRAC_PI_2);
        } else {
            draw_circle(p.x, p.y - s * 0.06, s * 0.30, col(255, 215, 40));
            draw_circle_lines(p.x, p.y - s * 0.06, s * 0.30, 3.0, WHITE);
        }
    }
    // orbs
    for (i, orb) in level.orbs.iter().enumerate() {
        if i < orbs_used.len() && orbs_used[i] {
            continue;
        }
        if orb.x < cam.x - 2.0 || orb.x > x2 + 2.0 {
            continue;
        }
        let p = w2s(cam, orb.x, orb.y);
        let r = s * (0.27 + 0.04 * (time * 5.0).sin());
        draw_circle(p.x, p.y, r, col(255, 215, 40));
        draw_circle_lines(p.x, p.y, r, 3.0, WHITE);
    }
    // finish gate
    let fx = level.end_x;
    if fx > cam.x - 2.0 && fx < x2 + 2.0 {
        let base = w2s(cam, fx, 0.0);
        for i in 0..8 {
            let yy = base.y - i as f32 * s * 0.5;
            let cc = if i % 2 == 0 { WHITE } else { col(20, 20, 24) };
            draw_rectangle(base.x - s * 0.25, yy - s * 0.5, s * 0.5, s * 0.5, cc);
        }
        draw_line(base.x, base.y, base.x, base.y - s * 4.0, 3.0, WHITE);
    }
}

// ---------------------------------------------------------------------------
// Particles / save file
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Particle {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max_life: f32,
    color: Color,
    size: f32,
}

fn spawn_explosion(particles: &mut Vec<Particle>, x: f32, y: f32, color: Color, seed: u32) {
    for i in 0..26 {
        let a = ((seed.wrapping_mul(2654435761).wrapping_add(i * 40503) % 628) as f32) / 100.0;
        let sp = 3.0 + (((i as usize) * 37 + seed as usize) % 7) as f32;
        particles.push(Particle {
            x,
            y,
            vx: a.cos() * sp,
            vy: a.sin() * sp + 3.0,
            life: 0.0,
            max_life: 0.7 + (i % 5) as f32 * 0.12,
            color,
            size: 0.10 + (i % 4) as f32 * 0.04,
        });
    }
}

fn save_file() -> PathBuf {
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join(".neondash_save.txt")
}

fn load_best(levels: &[Level]) -> Vec<u32> {
    let mut best = vec![0u32; levels.len()];
    if let Ok(text) = std::fs::read_to_string(save_file()) {
        for line in text.lines() {
            if let Some((name, val)) = line.split_once('=') {
                if let Ok(v) = val.trim().parse::<u32>() {
                    for (i, l) in levels.iter().enumerate() {
                        if l.name == name.trim() {
                            best[i] = v;
                        }
                    }
                }
            }
        }
    }
    best
}

fn store_best(levels: &[Level], best: &[u32]) {
    let mut out = String::new();
    for (i, l) in levels.iter().enumerate() {
        out.push_str(&format!("{}={}\n", l.name, best.get(i).copied().unwrap_or(0)));
    }
    let _ = std::fs::write(save_file(), out);
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

fn window_conf() -> Conf {
    Conf {
        window_title: "Neon Dash - Geometry Dash Remake (Rust)".to_owned(),
        window_width: 1280,
        window_height: 720,
        high_dpi: true,
        ..Default::default()
    }
}

// ---------------------------------------------------------------------------
// Level editor
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum EditorTool {
    Block,
    SpikeUp,
    SpikeDown,
    Portal,
    Pad,
    Orb,
    Erase,
}

#[derive(Clone, Copy)]
enum EditObj {
    Block(i32, i32),
    Spike(i32, i32, bool), // x, tile y, down
    Portal(i32, i32, Mode),
    Pad(i32, i32),
    Orb(i32, i32),
}

fn obj_at(o: &EditObj, x: i32, y: i32) -> bool {
    match *o {
        EditObj::Block(bx, by) | EditObj::Pad(bx, by) | EditObj::Orb(bx, by) => bx == x && by == y,
        EditObj::Spike(bx, by, _) => bx == x && by == y,
        EditObj::Portal(bx, by, _) => bx == x && by == y,
    }
}

fn apply_tool(objs: &mut Vec<EditObj>, tool: EditorTool, portal_mode: Mode, tile: (i32, i32)) {
    let (x, y) = tile;
    match tool {
        EditorTool::Block => {
            if !objs.iter().any(|o| matches!(o, EditObj::Block(bx, by) if *bx == x && *by == y)) {
                objs.push(EditObj::Block(x, y));
            }
        }
        EditorTool::SpikeUp => {
            if !objs.iter().any(|o| matches!(o, EditObj::Spike(bx, by, false) if *bx == x && *by == y)) {
                objs.retain(|o| !matches!(o, EditObj::Spike(bx, by, _) if *bx == x && *by == y));
                objs.push(EditObj::Spike(x, y, false));
            }
        }
        EditorTool::SpikeDown => {
            if !objs.iter().any(|o| matches!(o, EditObj::Spike(bx, by, true) if *bx == x && *by == y)) {
                objs.retain(|o| !matches!(o, EditObj::Spike(bx, by, _) if *bx == x && *by == y));
                objs.push(EditObj::Spike(x, y, true));
            }
        }
        EditorTool::Portal => {
            objs.retain(|o| !obj_at(o, x, y) || !matches!(o, EditObj::Portal(_, _, _)));
            if !objs.iter().any(|o| matches!(o, EditObj::Portal(bx, by, _) if *bx == x && *by == y)) {
                objs.push(EditObj::Portal(x, y, portal_mode));
            }
        }
        EditorTool::Pad => {
            if !objs.iter().any(|o| matches!(o, EditObj::Pad(bx, by) if *bx == x && *by == y)) {
                objs.push(EditObj::Pad(x, y));
            }
        }
        EditorTool::Orb => {
            if !objs.iter().any(|o| matches!(o, EditObj::Orb(bx, by) if *bx == x && *by == y)) {
                objs.push(EditObj::Orb(x, y));
            }
        }
        EditorTool::Erase => {
            objs.retain(|o| !obj_at(o, x, y));
        }
    }
}

fn build_editor_level(objs: &[EditObj]) -> Level {
    let mut solids: Vec<(i32, i32)> = Vec::new();
    let mut spikes = Vec::new();
    let mut portals = Vec::new();
    let mut pads = Vec::new();
    let mut orbs = Vec::new();
    let mut max_x: i32 = 30;
    for o in objs {
        match *o {
            EditObj::Block(x, y) => {
                solids.push((x, y));
                max_x = max_x.max(x);
            }
            EditObj::Spike(x, y, down) => {
                spikes.push(neondash_core::Spike { x, y, down });
                max_x = max_x.max(x);
            }
            EditObj::Portal(x, y, mode) => {
                portals.push(neondash_core::Portal {
                    x: x as f32 + 0.5,
                    y_min: y as f32 - 5.5,
                    y_max: y as f32 + 6.5,
                    mode,
                    speed_factor: 1.0,
                });
                max_x = max_x.max(x);
            }
            EditObj::Pad(x, y) => {
                pads.push(neondash_core::Pad { x, y });
                max_x = max_x.max(x);
            }
            EditObj::Orb(x, y) => {
                orbs.push(neondash_core::Orb { x: x as f32 + 0.5, y: y as f32 + 0.5 });
                max_x = max_x.max(x);
            }
        }
    }
    solids.sort_unstable();
    solids.dedup();
    Level {
        name: "My Level",
        difficulty: "Editor",
        stars: 0,
        speed: 10.386,
        theme: 0,
        solids,
        spikes,
        portals,
        pads,
        orbs,
        end_x: (max_x + 10).max(40) as f32,
        death_y: -7.0,
        ceil_y: 26.0,
    }
}

fn editor_save_path() -> std::path::PathBuf {
    // next to the executable when possible, else the working directory
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            return dir.join("editor_level.txt");
        }
    }
    std::path::PathBuf::from("editor_level.txt")
}

fn save_editor_level(objs: &[EditObj]) {
    let mut out = String::new();
    for o in objs {
        match *o {
            EditObj::Block(x, y) => out.push_str(&format!("B {x} {y}\n")),
            EditObj::Spike(x, y, down) => out.push_str(&format!("S {x} {y} {}\n", if down { 1 } else { 0 })),
            EditObj::Portal(x, y, m) => out.push_str(&format!("P {x} {y} {}\n", m.required_letter())),
            EditObj::Pad(x, y) => out.push_str(&format!("A {x} {y}\n")),
            EditObj::Orb(x, y) => out.push_str(&format!("O {x} {y}\n")),
        }
    }
    let _ = std::fs::write(editor_save_path(), out);
}

fn load_editor_level() -> Vec<EditObj> {
    let mut objs = Vec::new();
    if let Ok(text) = std::fs::read_to_string(editor_save_path()) {
        for line in text.lines() {
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.len() < 3 {
                continue;
            }
            let (Ok(x), Ok(y)) = (t[1].parse::<i32>(), t[2].parse::<i32>()) else {
                continue;
            };
            match t[0] {
                "B" => objs.push(EditObj::Block(x, y)),
                "S" => objs.push(EditObj::Spike(x, y, t.get(3).copied() == Some("1"))),
                "P" => {
                    let letter = t.get(3).and_then(|s| s.chars().next()).unwrap_or('C');
                    let mode = ALL_MODES.iter().copied().find(|m| m.required_letter() == letter).unwrap_or(Mode::Cube);
                    objs.push(EditObj::Portal(x, y, mode));
                }
                "A" => objs.push(EditObj::Pad(x, y)),
                "O" => objs.push(EditObj::Orb(x, y)),
                _ => {}
            }
        }
    }
    objs
}

#[derive(Clone, Copy, PartialEq)]
enum PlayState {
    Running,
    Paused,
    Dead,
    Complete,
}

#[macroquad::main(window_conf)]
async fn main() {
    let levels = all_levels();
    let mut best = load_best(&levels);

    let synth_music: Option<Sound> = match load_sound_from_bytes(include_bytes!("../assets/neon_loop.wav")).await {
        Ok(s) => Some(s),
        Err(_) => None,
    };
    // Optional real GD assets imported into assets/gd/ (see
    // tools/import_gd_assets.py). Absent on a fresh checkout / CI, where
    // the procedural artwork and synth loop above are used instead.
    let gd_assets = load_gd_assets().await;
    let gd_music = load_gd_music().await;
    let mut current_level_idx: usize = 0;

    let mut playing = false;
    let mut practice = false;
    let mut game: Option<Game> = None;
    let mut state = PlayState::Running;
    let mut attempts: u32 = 0;
    let mut death_timer: f32 = 0.0;
    let mut grace: f32 = 0.0;
    let mut prev_holding_any: bool = false;
    let mut cam_x: f32 = 0.0;
    let mut cam_y: f32 = -2.5;
    let mut snap_cam = true;
    let mut checkpoint: Option<(Player, Vec<bool>)> = None;
    let mut checkpoint_timer: f32 = 0.0;
    let mut particles: Vec<Particle> = Vec::new();
    let mut trail: VecDeque<(f32, f32, Mode)> = VecDeque::new();
    let mut time: f32 = 0.0;
    let mut frame: u32 = 0;
    // editor state
    let mut editing = false;
    let mut edit_objs: Vec<EditObj> = load_editor_level();
    let mut edit_tool = EditorTool::Block;
    let mut edit_portal_mode = Mode::Cube;
    let mut edit_cam_x: f32 = 0.0;
    let mut edit_last_tile: Option<(i32, i32)> = None;

    loop {
        let dt = get_frame_time().min(0.05);
        time += dt;
        frame += 1;
        let sw = screen_width();
        let sh = screen_height();

        // ------------------------------------------------ menu screen
        if !playing {
            // ------------------------- level editor screen
            if editing {
                let e_view_h = 12.0f32;
                let e_scale = sh / e_view_h;
                let e_view_w = sw / e_scale;
                if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
                    edit_cam_x = (edit_cam_x - 18.0 * dt).max(0.0);
                }
                if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
                    edit_cam_x += 18.0 * dt;
                }
                let e_cam_y = -3.0f32;
                let e_cam = Cam { x: edit_cam_x, y: e_cam_y, scale: e_scale, view_w: e_view_w, view_h: e_view_h };
                draw_background(0, &e_cam);
                // grid
                let gx1 = edit_cam_x.floor() as i32;
                let gx2 = (edit_cam_x + e_view_w).ceil() as i32;
                for gx in gx1..=gx2 {
                    let a = w2s(&e_cam, gx as f32, e_cam_y);
                    let b = w2s(&e_cam, gx as f32, e_cam_y + e_view_h);
                    draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.08));
                }
                for gy in -3..9 {
                    let a = w2s(&e_cam, edit_cam_x, gy as f32);
                    let b = w2s(&e_cam, edit_cam_x + e_view_w, gy as f32);
                    draw_line(a.x, a.y, b.x, b.y, 1.0, Color::new(1.0, 1.0, 1.0, 0.08));
                }
                let lvl = build_editor_level(&edit_objs);
                let orb_blank = vec![false; lvl.orbs.len()];
                draw_world(&lvl, &e_cam, time, &orb_blank, &gd_assets);
                // cursor tile
                let (mx, my) = mouse_position();
                let tile = (
                    (edit_cam_x + mx / e_scale).floor() as i32,
                    (e_cam_y + (sh - my) / e_scale).floor() as i32,
                );
                if my > 58.0 {
                    let p = w2s(&e_cam, tile.0 as f32, tile.1 as f32 + 1.0);
                    draw_rectangle(p.x, p.y, e_scale, e_scale, Color::new(1.0, 1.0, 1.0, 0.16));
                    draw_rectangle_lines(p.x, p.y, e_scale, e_scale, 2.0, WHITE);
                }
                // painting (drag to paint multiple tiles)
                let mouse_down = is_mouse_button_down(MouseButton::Left);
                if mouse_down && my > 58.0 && edit_last_tile != Some(tile) {
                    apply_tool(&mut edit_objs, edit_tool, edit_portal_mode, tile);
                    edit_last_tile = Some(tile);
                }
                if !mouse_down {
                    edit_last_tile = None;
                }
                // toolbar
                draw_rectangle(0.0, 0.0, sw, 56.0, col(10, 12, 28));
                let bw = (sw / 12.0 - 4.0).clamp(52.0, 118.0);
                let tool_defs: [(&str, EditorTool); 7] = [
                    ("BLOCK", EditorTool::Block),
                    ("SPIKE^", EditorTool::SpikeUp),
                    ("SPIKEv", EditorTool::SpikeDown),
                    ("PORTAL", EditorTool::Portal),
                    ("PAD", EditorTool::Pad),
                    ("ORB", EditorTool::Orb),
                    ("ERASE", EditorTool::Erase),
                ];
                for (i, (label, tool)) in tool_defs.iter().enumerate() {
                    let x = 8.0 + i as f32 * (bw + 4.0);
                    let lbl_owned;
                    let lbl: &str = if *tool == EditorTool::Portal {
                        lbl_owned = format!("{}>", edit_portal_mode.name().to_uppercase());
                        &lbl_owned
                    } else {
                        label
                    };
                    if button(x, 8.0, bw, 40.0, lbl, 14.0, mode_color(edit_portal_mode)) {
                        if *tool == EditorTool::Portal && edit_tool == EditorTool::Portal {
                            let idx = mode_index(edit_portal_mode);
                            edit_portal_mode = ALL_MODES[(idx + 1) % 9];
                        } else {
                            edit_tool = *tool;
                        }
                    }
                    if edit_tool == *tool {
                        draw_rectangle_lines(x, 8.0, bw, 40.0, 3.0, WHITE);
                    }
                }
                let actions = ["GROUND", "CLEAR", "SAVE", "PLAY", "MENU"];
                for (j, label) in actions.iter().enumerate() {
                    let x = 8.0 + (7 + j) as f32 * (bw + 4.0);
                    let accent = match *label {
                        "PLAY" => col(90, 255, 150),
                        "MENU" => col(255, 120, 120),
                        _ => col(255, 200, 90),
                    };
                    if button(x, 8.0, bw, 40.0, label, 14.0, accent) {
                        match *label {
                            "GROUND" => {
                                for gx in 0..90 {
                                    if !edit_objs.iter().any(|o| matches!(o, EditObj::Block(bx, by) if *bx == gx && *by == -1)) {
                                        edit_objs.push(EditObj::Block(gx, -1));
                                    }
                                }
                            }
                            "CLEAR" => edit_objs.clear(),
                            "SAVE" => save_editor_level(&edit_objs),
                            "PLAY" => {
                                if !edit_objs.is_empty() {
                                    current_level_idx = usize::MAX;
                                    game = Some(Game::new(build_editor_level(&edit_objs)));
                                    playing = true;
                                    editing = false;
                                    state = PlayState::Running;
                                    attempts = 1;
                                    checkpoint = None;
                                    checkpoint_timer = 0.0;
                                    particles.clear();
                                    trail.clear();
                                    grace = 0.15;
                                    prev_holding_any = false;
                                    snap_cam = true;
                                    play_for_level(&synth_music, &gd_music, current_level_idx);
                                }
                            }
                            _ => editing = false, // MENU
                        }
                    }
                }
                if edit_objs.is_empty() {
                    draw_centered("Empty level - press GROUND for a floor, then build with BLOCK", sh * 0.45, 20.0, col(190, 210, 255));
                }
                draw_text("Click/drag: place - A/D or arrows: scroll - PORTAL button again: change mode - PLAY: test", 8.0, sh - 10.0, 15.0, col(170, 190, 225));
                next_frame().await;
                continue;
            }
            let aspect = sw / sh.max(1.0);
            let view_h = if aspect >= 1.6 { 10.0 } else if aspect >= 1.2 { 12.0 } else { 16.0 };
            let scale = sh / view_h;
            let fake_cam = Cam { x: time * 1.2, y: -2.5, scale, view_w: sw / scale, view_h };
            draw_background(0, &fake_cam);
            // bouncing cube logo
            let bob = (time * 3.2).sin() * 10.0;
            let logo_scale = (sh * 0.055).max(28.0);
            draw_player_shape(Mode::Cube, pt(sw * 0.5, sh * 0.16 + bob), logo_scale, (time * 40.0).sin() * 14.0, false, 0.0, time, &gd_assets);

            let title_size = (sw * 0.085).clamp(30.0, 96.0);
            draw_centered("NEON DASH", sh * 0.30, title_size, WHITE);
            let sub_size = (sw * 0.022).clamp(13.0, 24.0);
            draw_centered("GEOMETRY DASH REMAKE - RUST EDITION", sh * 0.30 + title_size * 0.62, sub_size, col(140, 220, 255));

            // practice toggle + level editor entry
            let pw = 250.0f32;
            let py = sh * 0.30 + title_size * 0.62 + 16.0;
            let plabel = if practice { "PRACTICE: ON" } else { "PRACTICE: OFF" };
            if button(sw * 0.5 - pw - 6.0, py, pw, 38.0, plabel, 18.0, col(90, 255, 140)) {
                practice = !practice;
            }
            if button(sw * 0.5 + 6.0, py, pw, 38.0, "LEVEL EDITOR", 18.0, col(255, 170, 60)) {
                editing = true;
            }

            // level cards
            let landscape = sw >= 760.0;
            let mut clicked_level: Option<usize> = None;
            for (i, lvl) in levels.iter().enumerate() {
                let (cx, cy, cw, ch) = if landscape {
                    let cw2 = (sw * 0.27).min(330.0);
                    let total = cw2 * 3.0 + 36.0;
                    (sw * 0.5 - total * 0.5 + i as f32 * (cw2 + 18.0), sh * 0.47, cw2, 176.0)
                } else {
                    (sw * 0.08, sh * 0.44 + i as f32 * 118.0, sw * 0.84, 104.0)
                };
                let (_, _, _, accent) = theme_bg(lvl.theme);
                let hovered = mouse_inside(cx, cy, cw, ch);
                draw_rectangle(cx, cy, cw, ch, if hovered { col(24, 30, 66) } else { col(12, 16, 40) });
                draw_rectangle_lines(cx, cy, cw, ch, 3.0, accent);
                let name_size = (18.0f32).min(cw * 1.55 / lvl.name.len().max(1) as f32 * 1.6);
                draw_text(lvl.name, cx + cw * 0.5 - text_w(lvl.name, name_size) * 0.5, cy + 40.0, name_size, WHITE);
                let diff = format!("{}  {} stars", lvl.difficulty, lvl.stars);
                draw_text(&diff, cx + cw * 0.5 - text_w(&diff, 17.0) * 0.5, cy + 68.0, 17.0, col(190, 210, 255));
                let best_txt = if best[i] >= 100 {
                    "COMPLETED!".to_string()
                } else if best[i] > 0 {
                    format!("Best: {}%", best[i])
                } else {
                    "NEW".to_string()
                };
                draw_text(&best_txt, cx + cw * 0.5 - text_w(&best_txt, 17.0) * 0.5, cy + 94.0, 17.0, col(255, 210, 90));
                draw_text("PLAY >", cx + cw * 0.5 - text_w("PLAY >", 20.0) * 0.5, cy + ch - 22.0, 20.0, col(120, 255, 160));
                if hovered && is_mouse_button_pressed(MouseButton::Left) {
                    clicked_level = Some(i);
                }
            }

            if let Some(i) = clicked_level {
                current_level_idx = i;
                game = Some(Game::new(levels[i].clone()));
                playing = true;
                state = PlayState::Running;
                attempts = 1;
                checkpoint = None;
                checkpoint_timer = 0.0;
                particles.clear();
                trail.clear();
                grace = 0.15;
                prev_holding_any = false;
                snap_cam = true;
                play_for_level(&synth_music, &gd_music, current_level_idx);
            }

            // 9-mode showcase
            let show_y = if landscape { sh * 0.47 + 176.0 + 52.0 } else { sh * 0.44 + 3.0 * 118.0 + 24.0 };
            let spacing = (sw / 10.0).min(92.0);
            let start_x = sw * 0.5 - spacing * 4.0;
            for (i, m) in ALL_MODES.iter().enumerate() {
                let cx = start_x + i as f32 * spacing;
                let rot = if *m == Mode::Wave { -45.0 } else { 0.0 };
                draw_player_shape(*m, pt(cx, show_y), spacing * 0.42, rot, false, 0.0, time, &gd_assets);
                let nm = m.name();
                draw_text(nm, cx - text_w(nm, 11.0) * 0.5, show_y + spacing * 0.62, 11.0, col(200, 215, 255));
            }
            draw_centered(
                "SPACE / CLICK / TAP: press, hold & release - all 9 modes!   P pause - R retry - Esc (in pause) menu",
                sh - 18.0,
                (sw * 0.02).clamp(12.0, 19.0),
                col(170, 190, 225),
            );
            next_frame().await;
            continue;
        }

        // ------------------------------------------------ playing
        let aspect = sw / sh.max(1.0);
        let view_h = if aspect >= 1.6 { 10.0 } else if aspect >= 1.2 { 12.0 } else { 16.0 };
        let scale = sh / view_h;
        let view_w = sw / scale;

        let key_holding = is_key_down(KeyCode::Space) || is_key_down(KeyCode::Up) || is_key_down(KeyCode::W);
        let click_holding = is_mouse_button_down(MouseButton::Left);
        let ui_rects = [
            (sw - 118.0, 10.0, 50.0, 42.0), // pause
            (sw - 60.0, 10.0, 50.0, 42.0),  // menu
        ];
        let over_ui = ui_rects.iter().any(|(x, y, w, h)| mouse_inside(*x, *y, *w, *h));
        let mut holding_any = key_holding || (click_holding && !over_ui);
        let mut pressed_any = is_key_pressed(KeyCode::Space)
            || is_key_pressed(KeyCode::Up)
            || is_key_pressed(KeyCode::W)
            || (is_mouse_button_pressed(MouseButton::Left) && !over_ui);
        let released_any = !holding_any && prev_holding_any;
        if grace > 0.0 {
            grace -= dt;
            holding_any = false;
            pressed_any = false;
        }
        prev_holding_any = key_holding || click_holding;

        // pause / menu shortcuts
        if state == PlayState::Running || state == PlayState::Paused {
            if is_key_pressed(KeyCode::P) || is_key_pressed(KeyCode::Escape) {
                // Escape in pause returns to menu below via button; P toggles.
                if is_key_pressed(KeyCode::P) {
                    state = if state == PlayState::Paused { PlayState::Running } else { PlayState::Paused };
                }
            }
        }

        let mut restart_now = false;
        let mut to_menu = false;

        if state == PlayState::Running {
            if let Some(g) = game.as_mut() {
                let mut remaining = dt;
                let mut first = true;
                while remaining > 0.0 {
                    let chunk = remaining.min(1.0 / 60.0);
                    let inp = Input {
                        holding: holding_any,
                        pressed: first && pressed_any,
                        released: first && released_any,
                    };
                    g.step(inp, chunk);
                    remaining -= chunk;
                    first = false;
                    if g.player.dead || g.is_complete() {
                        break;
                    }
                }
                if g.player.dead {
                    state = PlayState::Dead;
                    death_timer = 0.0;
                    let (px, py) = (g.player.x, g.player.y);
                    spawn_explosion(&mut particles, px, py, mode_color(g.player.mode), attempts.wrapping_mul(31) + frame);
                    stop_all_music(&synth_music, &gd_music);
                    if !practice {
                        // editor levels are not in `levels`: no best-% for them
                        if let Some(li) = levels.iter().position(|l| l.name == g.level.name) {
                            if g.percent() > best[li] {
                                best[li] = g.percent();
                                store_best(&levels, &best);
                            }
                        }
                    }
                } else if g.is_complete() {
                    state = PlayState::Complete;
                    stop_all_music(&synth_music, &gd_music);
                    if !practice {
                        if let Some(li) = levels.iter().position(|l| l.name == g.level.name) {
                            best[li] = 100;
                            store_best(&levels, &best);
                        }
                    }
                    let g2 = g.clone();
                    spawn_explosion(&mut particles, g2.player.x, g2.player.y, col(255, 220, 80), 777);
                }
            }
            // practice checkpoints, about once a second on solid ground
            checkpoint_timer -= dt;
            if practice {
                if let Some(g) = game.as_ref() {
                    let m = g.player.mode;
                    let on_surface = g.player.grounded
                        && matches!(m, Mode::Cube | Mode::Robot | Mode::Ball | Mode::Spider);
                    if on_surface && checkpoint_timer <= 0.0 {
                        checkpoint = Some((g.player.clone(), g.orbs_used.clone()));
                        checkpoint_timer = 1.0;
                    }
                }
            }
            if is_key_pressed(KeyCode::R) {
                restart_now = true;
            }
        } else if state == PlayState::Dead {
            death_timer += dt;
            if (death_timer > 0.7 && (pressed_any || is_key_pressed(KeyCode::R))) || death_timer > 1.6 {
                restart_now = true;
            }
        }

        // particles always animate while playing screens are up
        for p in particles.iter_mut() {
            p.life += dt;
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vy -= 22.0 * dt;
        }
        particles.retain(|p| p.life < p.max_life);

        if restart_now {
            if let Some(g) = game.as_mut() {
                if practice {
                    if let Some((pl, orbs)) = checkpoint.clone() {
                        g.player = pl;
                        g.player.dead = false;
                        g.orbs_used = orbs;
                    } else {
                        *g = Game::new(g.level.clone());
                    }
                } else {
                    *g = Game::new(g.level.clone());
                }
            }
            attempts += 1;
            state = PlayState::Running;
            particles.clear();
            trail.clear();
            grace = 0.15;
            snap_cam = true;
            checkpoint_timer = 0.0;
            play_for_level(&synth_music, &gd_music, current_level_idx);
        }

        // ---- draw the world
        let (draw_cx, draw_cy) = match game.as_ref() {
            Some(g) => (g.player.x - view_w * 0.32, g.player.y - view_h * 0.45),
            None => (0.0, -2.5),
        };
        let target_y = draw_cy.clamp(-3.0, 8.0);
        if snap_cam {
            cam_x = draw_cx;
            cam_y = target_y;
            snap_cam = false;
        } else {
            cam_x = draw_cx;
            let k = 1.0 - (-7.0 * dt).exp();
            cam_y += (target_y - cam_y) * k;
        }
        let cam = Cam { x: cam_x, y: cam_y, scale, view_w, view_h };
        let theme = game.as_ref().map(|g| g.level.theme).unwrap_or(0);
        draw_background(theme, &cam);
        if let Some(g) = game.as_ref() {
            draw_world(&g.level, &cam, time, &g.orbs_used, &gd_assets);
        }

        // trail
        if state == PlayState::Running {
            if let Some(g) = game.as_ref() {
                if frame % 2 == 0 {
                    trail.push_back((g.player.x, g.player.y, g.player.mode));
                    while trail.len() > 16 {
                        trail.pop_front();
                    }
                }
            }
        }
        let trail_len = trail.len();
        for (i, (tx, ty, tm)) in trail.iter().enumerate() {
            let c = mode_color(*tm);
            let a = (i as f32 / trail_len.max(1) as f32) * 0.35;
            let p = w2s(&cam, *tx, *ty);
            draw_circle(p.x, p.y, scale * 0.30, with_alpha(c, a));
        }

        // player
        if let Some(g) = game.as_ref() {
            if state != PlayState::Dead {
                let p = &g.player;
                let c = w2s(&cam, p.x, p.y);
                draw_player_shape(p.mode, c, scale, p.rotation, holding_any, p.charge, time, &gd_assets);
                // robot charge bar
                if p.mode == Mode::Robot && p.charge > 0.01 {
                    let bw = scale * 1.2;
                    draw_rectangle(c.x - bw * 0.5, c.y - scale * 0.85, bw, scale * 0.14, col(30, 30, 40));
                    draw_rectangle(c.x - bw * 0.5, c.y - scale * 0.85, bw * p.charge, scale * 0.14, col(255, 160, 40));
                }
            }
        }

        // explosion particles
        for p in &particles {
            let sp = w2s(&cam, p.x, p.y);
            let a = 1.0 - p.life / p.max_life.max(0.01);
            draw_circle(sp.x, sp.y, p.size * scale, with_alpha(p.color, a.max(0.0)));
        }

        // ---- HUD
        if let Some(g) = game.as_ref() {
            let bar_w = (sw * 0.44).min(460.0);
            let bx = sw * 0.5 - bar_w * 0.5;
            draw_rectangle(bx, 12.0, bar_w, 16.0, col(14, 16, 36));
            draw_rectangle(bx, 12.0, bar_w * g.progress(), 16.0, col(90, 220, 255));
            draw_rectangle_lines(bx, 12.0, bar_w, 16.0, 2.0, WHITE);
            let pct = format!("{}%", g.percent());
            draw_text(&pct, sw * 0.5 - text_w(&pct, 15.0) * 0.5, 26.0, 15.0, WHITE);

            draw_text(&format!("Attempt {}", attempts), 14.0, 26.0, 18.0, WHITE);
            draw_text(g.level.name, 14.0, 50.0, 16.0, col(170, 205, 255));
            let mc = mode_color(g.player.mode);
            draw_text(g.player.mode.name(), 14.0, 74.0, 18.0, mc);
            if practice {
                draw_text("PRACTICE", 14.0, 98.0, 16.0, col(110, 255, 150));
            }
        }

        // top-right buttons (pause / menu)
        let pause_clicked = button(sw - 118.0, 10.0, 50.0, 42.0, "II", 18.0, col(90, 200, 255));
        let menu_clicked = button(sw - 60.0, 10.0, 50.0, 42.0, "X", 18.0, col(255, 120, 120));
        if pause_clicked && (state == PlayState::Running || state == PlayState::Paused) {
            state = if state == PlayState::Paused { PlayState::Running } else { PlayState::Paused };
        }
        if menu_clicked || is_key_pressed(KeyCode::Escape) && state == PlayState::Paused {
            to_menu = true;
        }

        // ---- overlays
        if state == PlayState::Paused || state == PlayState::Dead || state == PlayState::Complete {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.45));
            let pw = (sw * 0.62).min(440.0);
            let ph = (sh * 0.52).min(320.0);
            let px = sw * 0.5 - pw * 0.5;
            let py = sh * 0.5 - ph * 0.5;
            draw_rectangle(px, py, pw, ph, col(12, 16, 38));
            draw_rectangle_lines(px, py, pw, ph, 3.0, col(90, 200, 255));
            let bw = pw * 0.62;
            let bx = px + pw * 0.5 - bw * 0.5;
            match state {
                PlayState::Paused => {
                    draw_text("PAUSED", px + pw * 0.5 - text_w("PAUSED", 40.0) * 0.5, py + 62.0, 40.0, WHITE);
                    if button(bx, py + 92.0, bw, 46.0, "RESUME", 22.0, col(90, 255, 150)) {
                        state = PlayState::Running;
                        grace = 0.15;
                        prev_holding_any = key_holding || click_holding;
                    }
                    if button(bx, py + 152.0, bw, 46.0, "RESTART", 22.0, col(255, 200, 90)) {
                        restart_now = true;
                    }
                    if button(bx, py + 212.0, bw, 46.0, "MENU", 22.0, col(255, 120, 120)) {
                        to_menu = true;
                    }
                }
                PlayState::Dead => {
                    let pct = game.as_ref().map(|g| g.percent()).unwrap_or(0);
                    let big = format!("{}%", pct);
                    draw_text(&big, px + pw * 0.5 - text_w(&big, 58.0) * 0.5, py + 92.0, 58.0, col(255, 110, 110));
                    let att = format!("Attempt {}", attempts);
                    draw_text(&att, px + pw * 0.5 - text_w(&att, 20.0) * 0.5, py + 124.0, 20.0, WHITE);
                    let hint = if practice { "respawning at checkpoint..." } else { "tap / SPACE to retry" };
                    draw_text(hint, px + pw * 0.5 - text_w(hint, 17.0) * 0.5, py + 152.0, 17.0, col(190, 210, 255));
                    if button(bx, py + 182.0, bw, 46.0, "RETRY", 22.0, col(90, 255, 150)) {
                        restart_now = true;
                    }
                    if button(bx, py + 242.0, bw, 46.0, "MENU", 22.0, col(255, 120, 120)) {
                        to_menu = true;
                    }
                }
                PlayState::Complete => {
                    draw_text("LEVEL", px + pw * 0.5 - text_w("LEVEL", 34.0) * 0.5, py + 58.0, 34.0, col(140, 230, 255));
                    draw_text("COMPLETE!", px + pw * 0.5 - text_w("COMPLETE!", 44.0) * 0.5, py + 108.0, 44.0, col(120, 255, 150));
                    let stars = game.as_ref().map(|g| g.level.stars).unwrap_or(1);
                    let st = "*".repeat(stars as usize);
                    draw_text(&st, px + pw * 0.5 - text_w(&st, 26.0) * 0.5, py + 142.0, 26.0, col(255, 210, 90));
                    if button(bx, py + 172.0, bw, 46.0, "REPLAY", 22.0, col(90, 255, 150)) {
                        restart_now = true;
                    }
                    if button(bx, py + 232.0, bw, 46.0, "MENU", 22.0, col(255, 120, 120)) {
                        to_menu = true;
                    }
                }
                PlayState::Running => {}
            }
            // handle restart/menu requests raised by this frame's buttons
            if restart_now && state != PlayState::Running {
                if let Some(g) = game.as_mut() {
                    if practice {
                        if let Some((pl, orbs)) = checkpoint.clone() {
                            g.player = pl;
                            g.player.dead = false;
                            g.orbs_used = orbs;
                        } else {
                            *g = Game::new(g.level.clone());
                        }
                    } else if state == PlayState::Paused {
                        *g = Game::new(g.level.clone());
                    } else {
                        *g = Game::new(g.level.clone());
                    }
                }
                attempts += 1;
                state = PlayState::Running;
                particles.clear();
                trail.clear();
                grace = 0.15;
                snap_cam = true;
                play_for_level(&synth_music, &gd_music, current_level_idx);
            }
        }

        // R during pause/complete also restarts
        if state != PlayState::Running && is_key_pressed(KeyCode::R) {
            state = PlayState::Dead;
            death_timer = 10.0; // forces the restart branch above next frame neatly
            // simpler: restart immediately on this frame's end
            if let Some(g) = game.as_mut() {
                *g = Game::new(g.level.clone());
            }
            attempts += 1;
            state = PlayState::Running;
            particles.clear();
            trail.clear();
            grace = 0.15;
            snap_cam = true;
            play_for_level(&synth_music, &gd_music, current_level_idx);
        }

        if to_menu {
            playing = false;
            game = None;
            checkpoint = None;
            trail.clear();
            stop_all_music(&synth_music, &gd_music);
        }

        next_frame().await;
    }
}
