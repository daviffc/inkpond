# inkpond

![CI](https://github.com/daviffc/inkpond/actions/workflows/ci.yml/badge.svg) ![license](https://img.shields.io/badge/license-MIT-blue)

> 🚧 Work in progress. The engine runs and is tested; the Windows shell layer builds in CI but still needs hands-on testing across Windows versions.

An animated ASCII koi pond that lives **behind your desktop icons** on Windows, with a big clock, date, system stats and taskbar transparency. Built in Rust to cost almost nothing: no browser engine, no GPU runtime, no garbage collector.

![inkpond preview](docs/preview.png)

*Rendered by `inkpond-preview` from the same engine the Windows app uses.*

## Why it is cheap

| Technique | Effect |
| --- | --- |
| Only changed cells are re-rasterized and blitted | ~6% of the screen per frame at 1080p |
| Water layer recomputed every 400 ms, koi every frame | Background noise never dominates the frame |
| 8x8 bitmap font in a software rasterizer + one GDI `BitBlt` per dirty span | No GPU context, no font engine |
| Pauses when a fullscreen app, game or presentation is active | Zero frames while you play |
| Lower frame rate on battery | Configurable, 0 pauses |
| Widgets are drawn into the same grid | No extra windows to compose |

### Measured

Engine only (simulation + composition + rasterization), `inkpond-preview bench`, 1200 frames at the default 24 fps, on a 2.3 GHz Xeon cloud vCPU:

| Resolution | Mean frame | p99 frame | Dirty pixels / frame | CPU of one core at 24 fps | Peak RSS |
| --- | --- | --- | --- | --- | --- |
| 1920x1080 | 0.87–0.93 ms | 2.2–2.9 ms | 5.8% | ~2.1% | 13 MB |
| 2560x1440 | 1.09 ms | 4.0 ms | 3.9% | ~2.6% | not measured |

CI prints the same benchmark for every commit (see the run summary). Not measured yet: the Windows process as a whole (DIB section + GDI blits), which is the number that matters for the "under 10% RAM and CPU" goal. That measurement is on the [roadmap](ROADMAP.md).

## Features

- Koi with rope-like bodies, swimming undulation, fins and per-fish color patches (kohaku, showa, ogon, asagi palettes)
- Drifting ripples and lily pads with flowers
- Widgets: big clock (12/24 h, optional seconds), date, free text, CPU/RAM stats; nine anchors plus offsets
- Taskbar modes: clear, tint, blur, acrylic (same mechanism as TranslucentTB), restored on exit
- Hot-reloaded TOML config with validation; invalid edits keep the last good config and are logged
- Tray menu: open config, reload, pause/resume, quit
- Three themes: `midnight`, `paper`, `moss`, every color overridable

## Run

Windows 10/11 x64:

```powershell
cargo build --release -p inkpond-win
.\target\release\inkpond.exe             # wallpaper mode
.\target\release\inkpond.exe --windowed  # same renderer in a normal window, for debugging
```

Prebuilt `inkpond.exe` files are attached to each CI run (`inkpond-windows-x64` artifact).

Any OS (headless):

```sh
cargo run --release -p inkpond-preview -- term                    # play the pond in a truecolor terminal
cargo run --release -p inkpond-preview -- png --out pond.png      # screenshot
cargo run --release -p inkpond-preview -- bench                   # frame-time benchmark
cargo run --release -p inkpond-preview -- config > inkpond.toml   # default config
```

## Configuration

The live file is `%APPDATA%\inkpond\inkpond.toml`, created on first run. Every key is optional; see [`examples/inkpond.toml`](examples/inkpond.toml) for all of them. Errors and lifecycle events go to `%APPDATA%\inkpond\inkpond.log`.

## Architecture

```
crates/
  inkpond-core     platform-independent: koi simulation, value noise, scene composition,
                   widgets, 8x8 rasterizer with dirty spans, frame pacing, config
  inkpond-preview  headless front-end: PNG, terminal, benchmark
  inkpond-win      Win32 front-end: WorkerW/Progman desktop host, DIB section + BitBlt,
                   timers, tray icon, taskbar accent, power and fullscreen detection
```

Everything that can be deterministic is: same seed and same frame times give the same pixels, which is what the tests rely on. The Win32 layer uses `windows-sys` declarations, which also type-check on Linux, so clippy covers it in both CI jobs.

## Known limits

- Primary monitor only.
- The desktop host differs between Windows 10, Windows 11 and Windows 11 24H2+; both strategies are implemented, but only CI builds have been verified so far.
- Taskbar transparency uses an undocumented API; Windows updates can break it.
- No lock-screen detection yet (the animation keeps its normal rate while locked).

## License

MIT © 2026 Davi Coelho
