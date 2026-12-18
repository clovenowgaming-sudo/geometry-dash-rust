# Neon Dash — Geometry Dash Remake (Rust)

Remake Geometry Dash dari nol pakai **Rust + [macroquad](https://macroquad.rs)**,
dengan semua **9 gamemode** versi 2.2: Cube, Ship, Ball, UFO, Wave, Robot,
Spider, Swing Copter, dan Jetpack.

> Fan remake tidak resmi, tidak berafiliasi dengan RobTop Games.

## Aset GD asli (lokal, dari folder `assets` kamu)

Game ini bisa memakai sprite & lagu Geometry Dash asli dari folder aset lokal
(mis. hasil ekstrak GD di `~/assets`) — block, spike, pad, portal per-mode,
dan lagu resmi tiap level:

```bash
python3 tools/import_gd_assets.py ~/assets
cargo run --release
```

Script itu men-crop sprite dari sheet `GJ_GameSheet*-hd.png/.plist` ke
`app/assets/gd/` dan menyalin `StereoMadness.mp3` / `BackOnTrack.mp3` /
`Polargeist.mp3` sebagai lagu level 1–3. Kalau sheet ikon pemain
(`GJ_GameSheet01`) ada di foldermu, ikon cube/ship/dst. ikut terimport;
kalau tidak ada, ikon mode digambar prosedural (gaya neon GD).

Catatan lisensi: sprite & lagu di atas adalah karya berhak cipta RobTop.
File-file itu **di-gitignore dan tidak ikut ter-upload ke GitHub** — repo ini
hanya berisi script import-nya. Build dari checkout bersih (termasuk GitHub
Actions) otomatis memakai artwork vektor prosedural + musik synth bawaan
(`app/assets/neon_loop.wav`, digenerate `tools/generate_music.py`), jadi
game-nya tetap bisa dimainkan penuh di mana saja. Untuk build lokal/Android
dengan aset asli, jalankan script import dulu baru build.

Di Windows, zip hasil build berisi folder `assets/gd/` kosong di sebelah
`neondash.exe`: salin hasil import (`app/assets/gd/*`) ke folder itu dan
game akan langsung memakai sprite/lagu GD asli saat dijalankan.

## Gamemode (9)

| Mode | Cara main |
|---|---|
| Cube | Tap/hold untuk lompat (hold = lompat lagi saat mendarat) |
| Ship | Hold untuk terbang naik, lepas untuk turun |
| Ball | Tap untuk membalik gravitasi (lantai ↔ langit-langit) |
| UFO | Tap berulang untuk flap kecil |
| Wave | Hold = diagonal naik, lepas = diagonal turun |
| Robot | Hold untuk charge lompatan, lepas untuk melompat sejauh charge-nya |
| Spider | Tap untuk teleport ke permukaan seberangnya |
| Swing Copter | Tap untuk membalik arah akselerasi (naik ↔ menyelam) |
| Jetpack | Hold untuk thrust, karakter tetap tegak |

Termasuk juga: portal antar-mode, yellow pad, yellow orb, practice mode
(checkpoint otomatis), pause, retry cepat, dan progress % per level.

Physics dikalibrasi ke GD 2.2 asli (terukur dari gameplay): cube lompat
20.5 blk/s dengan gravitasi 95 blk/s² (apex 2.21 blok, airtime 0.43 dtk),
ship akselerasi 58/45 vmax 12, UFO flap 12.5/g57, wave sudut ±40°, swing
copter tap-to-flip, speed portal 8.372 / 10.386 / 12.914 blk/s.

## Level Editor

Dari menu utama klik **LEVEL EDITOR**: klik/drag untuk menaruh Block,
Spike (atas/bawah), Portal mode apa saja (klik tombol PORTAL lagi untuk
ganti mode), Pad, dan Orb; `A/D` atau tombol panah untuk scroll,
**GROUND** membuat lantai, **SAVE** menyimpan ke `editor_level.txt`
(di sebelah exe), **PLAY** langsung mencoba level buatanmu.

## Level bawaan

1. **Neon Madness** — Easy ★1 — Cube + Ship
2. **Pulse Runner** — Normal ★3 — Cube, UFO, Ball, Wave, Robot
3. **Polaris Verdict** — Hard ★7 — semua 9 mode di satu level

## Kontrol

- **Keyboard**: `Space` / `↑` / `W` (tap, hold, lepas — sama seperti GD)
- **Mouse**: klik kiri (tap & hold)
- **Layar sentuh (Android)**: sentuh untuk tap/hold, lepas untuk release
- `P` pause, `R` retry, `Esc` ke menu (dari pause), tombol di layar untuk pause/menu

## Build & jalan lokal

Butuh Rust (via [rustup](https://www.rust-lang.org/tools/install)).

```bash
cargo run --release        # desktop (Windows/Linux/macOS)
cargo test                 # unit test core: physics kesembilan mode
```

## Build Android (.apk)

Mengikuti panduan resmi macroquad: <https://macroquad.rs/articles/android>

Prasyarat: Android SDK + NDK, dan `cargo-quad-apk`:

```bash
cargo install cargo-quad-apk
export ANDROID_HOME=/path/ke/android-sdk
export NDK_HOME=/path/ke/android-ndk
cd app
cargo quad-apk build --release
# APK keluar di ../target/android-artifacts/release/apk/
```

## Build di GitHub (Windows + Android) — sudah disiapkan

Workflow [`.github/workflows/geometry-dash-rust.yml`](.github/workflows/geometry-dash-rust.yml):

1. menjalankan `cargo test` untuk core (physics 9 mode),
2. build **Windows** `.exe` (di-zip) di `windows-latest`,
3. build **Android** `.apk` (aarch64) pakai `cargo-quad-apk` + Android SDK/NDK,
4. kalau push tag `v*` (mis. `v0.1.0`), otomatis membuat **GitHub Release**
   berisi zip Windows + APK Android.

Cara pakai: push perubahan ke repo ini, lalu buka tab
**Actions → Neon Dash (Geometry Dash Rust) → Run workflow** (atau tunggu
build otomatis dari push). Hasil build bisa diunduh dari **Artifacts** di
halaman run workflow tersebut.

## Struktur proyek

```
.
├── Cargo.toml               # workspace
├── core/                    # gameplay murni (tanpa grafis): physics 9 mode,
│   └── src/                 #   tabrakan, portal/pad/orb, dan 3 level bawaan
│       ├── lib.rs           #   engine + unit test tiap mode
│       └── level.rs         #   LevelBuilder + definisi level
├── app/                     # binary macroquad (rendering, menu, input, musik)
│   ├── assets/
│   │   ├── neon_loop.wav    # musik loop orisinal bawaan (fallback)
│   │   └── gd/              # aset GD asli hasil import (git-ignored)
│   └── src/main.rs
└── tools/
    ├── generate_music.py    # generator musik synth bawaan
    └── import_gd_assets.py  # import sprite/lagu dari folder aset GD lokal
```
