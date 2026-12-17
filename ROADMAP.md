# Roadmap

## v0.1 — functional
- [x] Workspace: core, preview, Windows front-end
- [x] Deterministic koi simulation (wander, wall avoidance, separation, rope body)
- [x] Water ripples, lily pads, three themes
- [x] 8x8 software rasterizer with dirty-span redraw
- [x] Widgets: big clock, date, text, CPU/RAM stats
- [x] TOML config with validation and hot reload
- [x] Frame pacing: fullscreen pause, battery throttle, manual pause
- [x] Desktop host (classic WorkerW and 24H2 Progman layout), `--windowed` debug mode
- [x] Taskbar accent modes with restore on exit
- [x] Tray icon menu
- [x] CI (fmt, clippy on both platforms, tests, benchmark, Windows artifact) and tag release
- [ ] Manual test on Windows 11 (desktop host, tray, taskbar, reload)
- [ ] Measure the whole Windows process (Task Manager / `Get-Process`) and publish the numbers

## v0.2 — owner feedback after the first run (top priority, in this order)
Feedback from the first test on Windows 11 (2026-12-17). Work starts after the other
portfolio projects are done; see "Schedule" at the end of this file.

1. **Settings app that opens on double-click.** Launching `inkpond.exe` opens a window; no
   terminal, no flags. The window edits everything the TOML file holds, with a live preview:
   - Wallpaper: scene (see item 4), theme and colors, density/amount, speed, fps
   - Clock and other widgets: on/off, position, font, size, color, 12/24 h, seconds
   - Taskbar: mode, color, opacity, with instant apply
   - General: pause on fullscreen, battery fps, start with Windows
   - Apply/Revert; closing the window keeps the wallpaper running in the tray; tray
     "Settings…" reopens it
   - Resource rule: the GUI lives in its own process (`inkpond.exe` launcher/settings,
     `inkpond.exe --engine` for the wallpaper), so its memory is freed when the window
     closes. The engine budget does not change.
2. **No ASCII clock.** Widgets render as clean anti-aliased text (real font), not big ASCII
   glyphs. Only the wallpaper itself is ASCII. Default: small clock and date, no big digits.
3. **Many small, colorful koi.** Default 30–50 koi at roughly a third of the current length,
   finer shading, and more varieties with vivid palettes (kohaku, taisho sanke, showa, tancho,
   ogon, kigoi, asagi, shusui, chagoi, butterfly). Benchmark must stay within budget.
4. **More wallpapers.** A scene system with several ASCII wallpapers selectable in the app,
   researched from public projects for ideas only (reimplemented from scratch, license
   checked; no copied code): e.g. matrix rain, night sky/starfield, rain, fireflies, ocean
   waves, falling sakura, aquarium, smoke/fluid, Game of Life, growing bonsai.

## v0.3 — robustness
- [ ] Multi-monitor: one canvas per monitor, or one spanning canvas
- [ ] Lock screen / display-off detection (`WTSRegisterSessionNotification`, power broadcast)
- [ ] Recover cleanly from explorer.exe restarts (integration test with `--windowed`)
- [ ] Single tray icon resource (embedded .ico) instead of the default application icon
- [ ] Start with Windows (registry Run key, toggle in the tray)
- [ ] Property tests for the simulation (no NaN, fish stay inside for random sizes and seeds)

## v0.4 — looks
- [ ] Ripple rings when a koi turns sharply
- [ ] Koi shadows and depth (fish that dive fade into the water)
- [ ] More fonts: scaled box-drawing and block glyphs
- [ ] Theme gallery screenshots generated in CI
- [ ] Animated GIF in the README generated from `inkpond-preview`

## v0.5 — widgets
- [ ] Rainmeter-style layout presets
- [ ] Weather widget (opt-in, cached, one request per 30 min)
- [ ] Media widget (now playing) via Windows media session API
- [ ] Calendar widget

## Docs
- [ ] `docs/SYSTEM-DESIGN.pt-BR.md`: architecture, decisions and trade-offs, interview questions

## Schedule
Paused until the other portfolio projects (nfe-extractor, the Java task manager and the
rest of that backlog) are finished. v0.2 is the first thing picked up afterwards.
