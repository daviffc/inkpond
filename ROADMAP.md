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

## v0.2 — robustness
- [ ] Multi-monitor: one canvas per monitor, or one spanning canvas
- [ ] Lock screen / display-off detection (`WTSRegisterSessionNotification`, power broadcast)
- [ ] Recover cleanly from explorer.exe restarts (integration test with `--windowed`)
- [ ] Single tray icon resource (embedded .ico) instead of the default application icon
- [ ] Start with Windows (registry Run key, toggle in the tray)
- [ ] Property tests for the simulation (no NaN, fish stay inside for random sizes and seeds)

## v0.3 — looks
- [ ] Ripple rings when a koi turns sharply
- [ ] Koi shadows and depth (fish that dive fade into the water)
- [ ] More fonts: scaled box-drawing and block glyphs
- [ ] Theme gallery screenshots generated in CI
- [ ] Animated GIF in the README generated from `inkpond-preview`

## v0.4 — widgets
- [ ] Rainmeter-style layout presets
- [ ] Weather widget (opt-in, cached, one request per 30 min)
- [ ] Media widget (now playing) via Windows media session API
- [ ] Calendar widget

## Docs
- [ ] `docs/SYSTEM-DESIGN.pt-BR.md`: architecture, decisions and trade-offs, interview questions
