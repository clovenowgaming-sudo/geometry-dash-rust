#!/usr/bin/env python3
"""Import real Geometry Dash sprites/songs from a local GD assets folder.

Usage:
    python3 tools/import_gd_assets.py [path-to-gd-assets]

Defaults to ~/assets (a folder containing GJ_GameSheet*-hd.plist/.png sprite
sheets and the official .mp3 songs, e.g. extracted from a GD install).

It crops the sprites the game uses (basic block, spike, yellow pad, and one
portal front per gamemode) out of the TexturePacker sheets into individual
PNGs under app/assets/gd/, and copies the three level songs there as
level1.mp3 / level2.mp3 / level3.mp3.

IMPORTANT: those files are RobTop's copyrighted artwork/music. They are
intentionally covered by .gitignore and are NOT meant to be committed or
redistributed - they only exist on this machine so the game can run with
the original assets locally. Builds made without them (e.g. GitHub Actions
on a fresh checkout) automatically fall back to the procedural vector
artwork and the synth loop in app/assets/neon_loop.wav.

Note: player character icons live in GJ_GameSheet01 in a full GD install.
If your assets folder has that sheet, frames named e.g. player_01_001.png /
ship_01_001.png are also picked up automatically as player_<mode>.png when
present; otherwise the (already GD-styled) procedural icons are used.
"""
import plistlib
import shutil
import sys
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "app" / "assets" / "gd"

# output file -> frame name inside the sheets
SPRITES = {
    "block.png": "block001_01_001.png",
    "spike.png": "spike_01_001.png",
    "pad.png": "boost_01_001.png",  # yellow jump pad
    "portal_cube.png": "portal_02_front_001.png",
    "portal_ship.png": "portal_04_front_001.png",
    "portal_ball.png": "portal_03_front_001.png",
    "portal_ufo.png": "portal_10_front_001.png",
    "portal_wave.png": "portal_01_front_001.png",
    "portal_robot.png": "portal_05_front_001.png",
    "portal_spider.png": "portal_07_front_001.png",
    "portal_swing.png": "portal_08_front_001.png",
    "portal_jetpack.png": "portal_06_front_001.png",
}

# Optional player icons (only if the full icon sheet is in the folder).
PLAYER_SPRITES = {
    "player_cube.png": ["playerCube_01_001.png", "player_01_001.png", "cube_01_001.png", "icon_01_001.png"],
    "player_ship.png": ["playerShip_01_001.png", "ship_01_001.png", "ship01_001.png"],
    "player_ball.png": ["playerBall_01_001.png", "ball_01_001.png"],
    "player_ufo.png": ["playerUfo_01_001.png", "ufo_01_001.png"],
    "player_wave.png": ["playerWave_01_001.png", "wave_01_001.png"],
    "player_robot.png": ["playerRobot_01_001.png", "robot_01_001.png"],
    "player_spider.png": ["playerSpider_01_001.png", "spider_01_001.png"],
    "player_swing.png": ["playerSwing_01_001.png", "swing_01_001.png"],
    "player_jetpack.png": ["playerJetpack_01_001.png", "jetpack_01_001.png"],
}

SONGS = {
    "level1.mp3": "StereoMadness.mp3",
    "level2.mp3": "BackOnTrack.mp3",
    "level3.mp3": "Polargeist.mp3",
}


def parse_rect(s):
    s = s.strip("{}")
    a, b = s.split("},{")
    x, y = a.split(",")
    w, h = b.split(",")
    return int(x), int(y), int(w), int(h)


def load_frames(src):
    """frame name -> (sheet png path, frame dict), searching GJ sheets."""
    frames = {}
    for pf in sorted(src.glob("*-hd.plist")):
        try:
            with open(pf, "rb") as fh:
                data = plistlib.load(fh)
        except Exception:
            continue
        sheet = pf.with_suffix(".png")
        if not sheet.exists():
            # TexturePacker metadata may name the real texture file
            name = data.get("metadata", {}).get("realTextureFileName")
            if name and (src / name).exists():
                sheet = src / name
            else:
                continue
        for name, fr in data.get("frames", {}).items():
            frames.setdefault(name, (sheet, fr))
    return frames


def crop(frames, frame_name):
    sheet, fr = frames[frame_name]
    img = Image.open(sheet).convert("RGBA")
    x, y, w, h = parse_rect(fr["textureRect"])
    out = img.crop((x, y, x + w, y + h))
    if fr.get("textureRotated"):
        out = out.transpose(Image.ROTATE_90)
    return out


def main():
    src = Path(sys.argv[1]).expanduser() if len(sys.argv) > 1 else Path.home() / "assets"
    if not src.is_dir():
        print(f"error: GD assets folder not found: {src}", file=sys.stderr)
        print("pass the folder as argument, e.g. python3 tools/import_gd_assets.py ~/assets", file=sys.stderr)
        return 1
    OUT.mkdir(parents=True, exist_ok=True)
    frames = load_frames(src)
    print(f"found {len(frames)} sprites in {src}")

    ok = 0
    for out_name, frame_name in SPRITES.items():
        dest = OUT / out_name
        if frame_name in frames:
            crop(frames, frame_name).save(dest)
            print(f"  sprite {out_name} <- {frame_name}")
            ok += 1
        else:
            print(f"  MISSING sprite {frame_name} (skipped {out_name})")
    for out_name, candidates in PLAYER_SPRITES.items():
        found = next((c for c in candidates if c in frames), None)
        if found:
            crop(frames, found).save(OUT / out_name)
            print(f"  sprite {out_name} <- {found} (player icon)")
            ok += 1
        else:
            print(f"  no player icon sheet for {out_name} (procedural icon will be used)")

    for out_name, song in SONGS.items():
        s = src / song
        if s.exists():
            shutil.copyfile(s, OUT / out_name)
            print(f"  song   {out_name} <- {song}")
            ok += 1
        else:
            print(f"  MISSING song {song} (skipped {out_name})")

    print(f"done: {ok} files imported into {OUT}")
    print("reminder: app/assets/gd/* is git-ignored - do not commit RobTop's assets.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
