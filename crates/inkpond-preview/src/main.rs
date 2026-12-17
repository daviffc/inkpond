//! Headless front-end: renders screenshots, benchmarks the engine and plays the
//! pond in a truecolor terminal. Works on any OS, which is how the core is
//! developed and measured without a Windows desktop.

use inkpond_core::engine::Damage;
use inkpond_core::time::{LocalTime, SysStats};
use inkpond_core::{Config, Engine};
use std::io::{BufWriter, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const USAGE: &str = "usage:
  inkpond-preview png   [--width W] [--height H] [--warmup N] [--config FILE] [--out FILE]
  inkpond-preview bench [--width W] [--height H] [--frames N] [--config FILE]
  inkpond-preview term  [--cols C] [--rows R] [--frames N] [--config FILE]
  inkpond-preview config";

#[derive(Debug)]
struct Args {
    cmd: String,
    width: u32,
    height: u32,
    cols: u32,
    rows: u32,
    frames: u32,
    warmup: u32,
    config: Option<PathBuf>,
    out: PathBuf,
}

fn parse(mut it: impl Iterator<Item = String>) -> Result<Args, String> {
    let cmd = it.next().ok_or_else(|| USAGE.to_string())?;
    let mut a = Args {
        cmd,
        width: 1920,
        height: 1080,
        cols: 120,
        rows: 36,
        frames: 600,
        warmup: 96,
        config: None,
        out: PathBuf::from("inkpond.png"),
    };
    while let Some(flag) = it.next() {
        let mut val = || it.next().ok_or_else(|| format!("{flag} needs a value"));
        let num = |v: String| v.parse::<u32>().map_err(|_| format!("{flag}: not a number: {v}"));
        match flag.as_str() {
            "--width" => a.width = num(val()?)?,
            "--height" => a.height = num(val()?)?,
            "--cols" => a.cols = num(val()?)?,
            "--rows" => a.rows = num(val()?)?,
            "--frames" => a.frames = num(val()?)?,
            "--warmup" => a.warmup = num(val()?)?,
            "--config" => a.config = Some(PathBuf::from(val()?)),
            "--out" => a.out = PathBuf::from(val()?),
            _ => return Err(format!("unknown flag {flag}\n{USAGE}")),
        }
    }
    Ok(a)
}

fn load_config(path: &Option<PathBuf>) -> Result<Config, String> {
    match path {
        None => Ok(Config::default()),
        Some(p) => {
            let text = std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))?;
            Config::from_toml(&text).map_err(|e| e.to_string())
        }
    }
}

fn fixed_time() -> LocalTime {
    LocalTime::from_unix(1_797_513_545, -180)
}

fn write_png(engine: &Engine, out: &PathBuf) -> Result<(), String> {
    let fb = engine.framebuffer();
    let file = std::fs::File::create(out).map_err(|e| e.to_string())?;
    let mut enc = png::Encoder::new(BufWriter::new(file), fb.width(), fb.height());
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    let mut data = Vec::with_capacity(fb.pixels().len() * 3);
    for p in fb.pixels() {
        data.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, *p as u8]);
    }
    w.write_image_data(&data).map_err(|e| e.to_string())
}

fn png_cmd(a: &Args, cfg: Config) -> Result<(), String> {
    let dt = 1.0 / cfg.fps as f32;
    let mut e = Engine::new(cfg, a.width, a.height);
    let stats = SysStats { cpu_percent: Some(3.0), mem_percent: Some(41.0) };
    for _ in 0..=a.warmup {
        e.frame(dt, &fixed_time(), &stats);
    }
    write_png(&e, &a.out)?;
    println!("wrote {} ({}x{})", a.out.display(), a.width, a.height);
    Ok(())
}

#[derive(Debug, PartialEq)]
struct BenchReport {
    frames: u32,
    mean_ms: f64,
    p99_ms: f64,
    dirty_pct: f64,
    cpu_pct_one_core: f64,
}

fn bench(cfg: Config, width: u32, height: u32, frames: u32) -> BenchReport {
    let fps = cfg.fps;
    let dt = 1.0 / fps as f32;
    let mut e = Engine::new(cfg, width, height);
    let stats = SysStats::default();
    e.frame(dt, &fixed_time(), &stats);
    let total_px = width as f64 * height as f64;
    let mut times = Vec::with_capacity(frames as usize);
    let mut dirty = 0.0;
    for _ in 0..frames.max(1) {
        let t = Instant::now();
        let d = e.frame(dt, &fixed_time(), &stats);
        times.push(t.elapsed());
        dirty += match d {
            Damage::None => 0.0,
            Damage::Full => total_px,
            Damage::Rects(r) => r.iter().map(|r| r.area() as f64).sum(),
        };
    }
    times.sort();
    let n = times.len();
    let mean = times.iter().sum::<Duration>().as_secs_f64() * 1000.0 / n as f64;
    let p99 = times[((n as f64 * 0.99) as usize).min(n - 1)].as_secs_f64() * 1000.0;
    BenchReport {
        frames: n as u32,
        mean_ms: mean,
        p99_ms: p99,
        dirty_pct: dirty / (total_px * n as f64) * 100.0,
        cpu_pct_one_core: mean * fps as f64 / 10.0,
    }
}

fn term_cmd(a: &Args, cfg: Config) -> Result<(), String> {
    let fps = cfg.fps;
    let dt = 1.0 / fps as f32;
    let bg = cfg.theme.resolve().background;
    // One terminal character per cell: render at 8x(8+gap) pixels per cell.
    let r = inkpond_core::raster::Rasterizer::new(1, cfg.render.line_gap, bg);
    let mut e = Engine::new(cfg, a.cols * r.cell_w(), a.rows * r.cell_h());
    let out = std::io::stdout();
    let mut out = BufWriter::new(out.lock());
    write!(out, "\x1b[?25l\x1b[2J").map_err(|e| e.to_string())?;
    for _ in 0..a.frames {
        let start = Instant::now();
        e.frame(dt, &fixed_time(), &SysStats::default());
        write!(out, "\x1b[H\x1b[48;2;{};{};{}m", bg.r, bg.g, bg.b).map_err(|e| e.to_string())?;
        for row in e.grid().cells().chunks(e.grid().cols().max(1)) {
            for c in row {
                write!(out, "\x1b[38;2;{};{};{}m{}", c.fg.r, c.fg.g, c.fg.b, c.ch as char)
                    .map_err(|e| e.to_string())?;
            }
            writeln!(out).map_err(|e| e.to_string())?;
        }
        out.flush().map_err(|e| e.to_string())?;
        std::thread::sleep(Duration::from_secs_f32(dt).saturating_sub(start.elapsed()));
    }
    write!(out, "\x1b[0m\x1b[?25h").map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let a = parse(std::env::args().skip(1))?;
    let cfg = load_config(&a.config)?;
    match a.cmd.as_str() {
        "png" => png_cmd(&a, cfg),
        "bench" => {
            let r = bench(cfg, a.width, a.height, a.frames);
            println!(
                "{}x{} frames={} mean={:.3}ms p99={:.3}ms dirty={:.2}% est_cpu={:.2}% of one core",
                a.width, a.height, r.frames, r.mean_ms, r.p99_ms, r.dirty_pct, r.cpu_pct_one_core
            );
            Ok(())
        }
        "term" => term_cmd(&a, cfg),
        "config" => {
            print!("{}", Config::default().to_toml());
            Ok(())
        }
        _ => Err(USAGE.to_string()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Result<Args, String> {
        parse(s.split_whitespace().map(String::from))
    }

    #[test]
    fn parses_flags() {
        let a = args("bench --width 800 --height 600 --frames 10").unwrap();
        assert_eq!((a.cmd.as_str(), a.width, a.height, a.frames), ("bench", 800, 600, 10));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(args("").is_err());
        assert!(args("png --width").is_err());
        assert!(args("png --width abc").is_err());
        assert!(args("png --nope 1").is_err());
    }

    #[test]
    fn bench_reports_sane_numbers() {
        let r = bench(Config::default(), 640, 360, 30);
        assert_eq!(r.frames, 30);
        assert!(r.mean_ms > 0.0 && r.p99_ms >= r.mean_ms * 0.5);
        assert!(r.dirty_pct > 0.0 && r.dirty_pct < 100.0);
    }

    #[test]
    fn png_is_written() {
        let dir = std::env::temp_dir().join(format!("inkpond-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("shot.png");
        let a = Args { out: out.clone(), width: 320, height: 200, warmup: 2, ..args("png").unwrap() };
        png_cmd(&a, Config::default()).unwrap();
        let bytes = std::fs::read(&out).unwrap();
        assert_eq!(&bytes[1..4], b"PNG");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn missing_config_file_is_an_error() {
        assert!(load_config(&Some(PathBuf::from("/definitely/not/here.toml"))).is_err());
    }
}
