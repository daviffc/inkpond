use crate::color::Rgb;
use serde::{Deserialize, Serialize};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// Frame rate cap while the desktop is visible.
    pub fps: u32,
    pub seed: u64,
    pub render: RenderConfig,
    pub pond: PondConfig,
    pub theme: ThemeConfig,
    pub power: PowerConfig,
    pub taskbar: TaskbarConfig,
    pub widgets: Vec<WidgetConfig>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RenderConfig {
    /// Integer pixel scale of the 8x8 glyphs.
    pub scale: u32,
    /// Extra pixels between text rows (before scaling).
    pub line_gap: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PondConfig {
    pub koi: usize,
    /// Cruise speed in cells per second.
    pub speed: f32,
    /// Body length in cells.
    pub koi_length: f32,
    pub lily_pads: usize,
    /// 0 = still water, 1 = ripples everywhere.
    pub ripples: f32,
    /// How often the water layer is recomputed. Higher is cheaper.
    pub water_interval_ms: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ThemePreset {
    Midnight,
    Paper,
    Moss,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ThemeConfig {
    pub preset: ThemePreset,
    pub background: Option<Rgb>,
    pub water: Option<Rgb>,
    pub pad: Option<Rgb>,
    pub flower: Option<Rgb>,
    pub text: Option<Rgb>,
    /// Each variety is a list of body colors, e.g. kohaku = white + red.
    pub koi: Option<Vec<Vec<Rgb>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub background: Rgb,
    pub water: Rgb,
    pub pad: Rgb,
    pub flower: Rgb,
    pub text: Rgb,
    pub koi: Vec<Vec<Rgb>>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PowerConfig {
    pub pause_on_fullscreen: bool,
    /// Frame rate on battery. 0 pauses the animation on battery.
    pub battery_fps: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TaskbarMode {
    Off,
    Clear,
    Tint,
    Blur,
    Acrylic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TaskbarConfig {
    pub mode: TaskbarMode,
    pub color: Rgb,
    pub opacity: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum WidgetKind {
    Clock,
    Date,
    Text,
    Stats,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Anchor {
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WidgetConfig {
    pub kind: WidgetKind,
    pub anchor: Anchor,
    /// Offset in cells from the anchor point.
    pub offset: [i32; 2],
    pub color: Option<Rgb>,
    pub text: String,
    pub seconds: bool,
    pub hour12: bool,
    /// Draw with the 8x8 big font (one cell per glyph pixel).
    pub big: bool,
    /// Character used for big-font pixels.
    pub fill: char,
    /// Clear the cells behind the widget so it stays readable.
    pub backdrop: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            fps: 24,
            seed: 7,
            render: RenderConfig::default(),
            pond: PondConfig::default(),
            theme: ThemeConfig::default(),
            power: PowerConfig::default(),
            taskbar: TaskbarConfig::default(),
            widgets: vec![
                WidgetConfig {
                    kind: WidgetKind::Clock,
                    anchor: Anchor::TopRight,
                    offset: [-4, 3],
                    big: true,
                    ..Default::default()
                },
                WidgetConfig {
                    kind: WidgetKind::Date,
                    anchor: Anchor::TopRight,
                    offset: [-4, 13],
                    ..Default::default()
                },
            ],
        }
    }
}

impl Default for RenderConfig {
    fn default() -> Self {
        RenderConfig { scale: 1, line_gap: 4 }
    }
}

impl Default for PondConfig {
    fn default() -> Self {
        PondConfig { koi: 7, speed: 7.0, koi_length: 28.0, lily_pads: 5, ripples: 0.35, water_interval_ms: 400 }
    }
}

impl Default for ThemeConfig {
    fn default() -> Self {
        ThemeConfig {
            preset: ThemePreset::Midnight,
            background: None,
            water: None,
            pad: None,
            flower: None,
            text: None,
            koi: None,
        }
    }
}

impl Default for PowerConfig {
    fn default() -> Self {
        PowerConfig { pause_on_fullscreen: true, battery_fps: 10 }
    }
}

impl Default for TaskbarConfig {
    fn default() -> Self {
        TaskbarConfig { mode: TaskbarMode::Off, color: Rgb::new(11, 15, 20), opacity: 160 }
    }
}

impl Default for WidgetConfig {
    fn default() -> Self {
        WidgetConfig {
            kind: WidgetKind::Text,
            anchor: Anchor::TopLeft,
            offset: [0, 0],
            color: None,
            text: String::new(),
            seconds: false,
            hour12: false,
            big: false,
            fill: '#',
            backdrop: false,
        }
    }
}

const fn c(hex: u32) -> Rgb {
    Rgb::new((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

impl ThemePreset {
    pub fn theme(self) -> Theme {
        let kohaku = vec![c(0xf2efe8), c(0xd9482b)];
        let showa = vec![c(0x1b1b1f), c(0xd9482b), c(0xf2efe8)];
        let ogon = vec![c(0xe8a93a), c(0xf6d27a)];
        let asagi = vec![c(0x6f8fa8), c(0xd97a3a)];
        match self {
            ThemePreset::Midnight => Theme {
                background: c(0x0b0f14),
                water: c(0x1d3a4a),
                pad: c(0x2f5d3a),
                flower: c(0xe7a0b8),
                text: c(0xe8e3d9),
                koi: vec![kohaku, showa, ogon, asagi],
            },
            ThemePreset::Paper => Theme {
                background: c(0xf2ede4),
                water: c(0xb9c4c9),
                pad: c(0x6d8a5a),
                flower: c(0xc2557a),
                text: c(0x2b2b2b),
                koi: vec![vec![c(0x2b2b2b), c(0xc0392b)], vec![c(0x2b2b2b)], vec![c(0xc77d1f), c(0x2b2b2b)]],
            },
            ThemePreset::Moss => Theme {
                background: c(0x0e1510),
                water: c(0x2a4030),
                pad: c(0x5f8a3c),
                flower: c(0xf0d8a8),
                text: c(0xd8e2c8),
                koi: vec![kohaku, ogon, asagi],
            },
        }
    }
}

impl ThemeConfig {
    pub fn resolve(&self) -> Theme {
        let mut t = self.preset.theme();
        if let Some(v) = self.background {
            t.background = v;
        }
        if let Some(v) = self.water {
            t.water = v;
        }
        if let Some(v) = self.pad {
            t.pad = v;
        }
        if let Some(v) = self.flower {
            t.flower = v;
        }
        if let Some(v) = self.text {
            t.text = v;
        }
        if let Some(v) = &self.koi {
            let v: Vec<Vec<Rgb>> = v.iter().filter(|p| !p.is_empty()).cloned().collect();
            if !v.is_empty() {
                t.koi = v;
            }
        }
        t
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConfigError {
    Parse(String),
    Invalid(Vec<String>),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Parse(e) => write!(f, "config parse error: {e}"),
            ConfigError::Invalid(v) => write!(f, "invalid config: {}", v.join("; ")),
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    pub fn from_toml(s: &str) -> Result<Self, ConfigError> {
        let cfg: Config = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn to_toml(&self) -> String {
        toml::to_string_pretty(self).expect("config is always serializable")
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        let mut e = Vec::new();
        if !(1..=60).contains(&self.fps) {
            e.push(format!("fps must be 1..=60, got {}", self.fps));
        }
        if self.power.battery_fps > 60 {
            e.push(format!("power.battery_fps must be 0..=60, got {}", self.power.battery_fps));
        }
        if !(1..=4).contains(&self.render.scale) {
            e.push(format!("render.scale must be 1..=4, got {}", self.render.scale));
        }
        if self.render.line_gap > 16 {
            e.push(format!("render.line_gap must be 0..=16, got {}", self.render.line_gap));
        }
        if self.pond.koi > 64 {
            e.push(format!("pond.koi must be 0..=64, got {}", self.pond.koi));
        }
        if self.pond.lily_pads > 32 {
            e.push(format!("pond.lily_pads must be 0..=32, got {}", self.pond.lily_pads));
        }
        if !(0.5..=60.0).contains(&self.pond.speed) {
            e.push(format!("pond.speed must be 0.5..=60, got {}", self.pond.speed));
        }
        if !(6.0..=80.0).contains(&self.pond.koi_length) {
            e.push(format!("pond.koi_length must be 6..=80, got {}", self.pond.koi_length));
        }
        if !(0.0..=1.0).contains(&self.pond.ripples) {
            e.push(format!("pond.ripples must be 0..=1, got {}", self.pond.ripples));
        }
        if !(50..=10_000).contains(&self.pond.water_interval_ms) {
            e.push(format!("pond.water_interval_ms must be 50..=10000, got {}", self.pond.water_interval_ms));
        }
        if self.widgets.len() > 16 {
            e.push(format!("at most 16 widgets, got {}", self.widgets.len()));
        }
        for (i, w) in self.widgets.iter().enumerate() {
            if !w.fill.is_ascii_graphic() {
                e.push(format!("widgets[{i}].fill must be a visible ASCII character"));
            }
            if w.kind == WidgetKind::Text && w.text.is_empty() {
                e.push(format!("widgets[{i}] is a text widget without text"));
            }
        }
        if e.is_empty() { Ok(()) } else { Err(ConfigError::Invalid(e)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_valid_and_roundtrips() {
        let cfg = Config::default();
        cfg.validate().unwrap();
        let back = Config::from_toml(&cfg.to_toml()).unwrap();
        assert_eq!(cfg, back);
    }

    #[test]
    fn empty_file_gives_defaults() {
        assert_eq!(Config::from_toml("").unwrap(), Config::default());
    }

    #[test]
    fn partial_file_overrides_only_given_fields() {
        let cfg =
            Config::from_toml("fps = 30\n[pond]\nkoi = 3\n[theme]\npreset = \"paper\"\nwater = \"#000000\"").unwrap();
        assert_eq!(cfg.fps, 30);
        assert_eq!(cfg.pond.koi, 3);
        assert_eq!(cfg.pond.speed, PondConfig::default().speed);
        let theme = cfg.theme.resolve();
        assert_eq!(theme.water, Rgb::new(0, 0, 0));
        assert_eq!(theme.background, ThemePreset::Paper.theme().background);
    }

    #[test]
    fn widgets_parse() {
        let cfg = Config::from_toml(
            "[[widgets]]\nkind = \"text\"\ntext = \"breathe\"\nanchor = \"bottom-left\"\noffset = [2, -2]\n\
             [[widgets]]\nkind = \"clock\"\nbig = true\nfill = \"@\"\nseconds = true",
        )
        .unwrap();
        assert_eq!(cfg.widgets.len(), 2);
        assert_eq!(cfg.widgets[0].anchor, Anchor::BottomLeft);
        assert_eq!(cfg.widgets[0].offset, [2, -2]);
        assert_eq!(cfg.widgets[1].fill, '@');
    }

    #[test]
    fn unknown_fields_are_rejected() {
        assert!(matches!(Config::from_toml("fsp = 3"), Err(ConfigError::Parse(_))));
        assert!(matches!(Config::from_toml("[pond]\nfish = 3"), Err(ConfigError::Parse(_))));
    }

    #[test]
    fn bad_values_are_all_reported() {
        let err = Config::from_toml("fps = 0\n[render]\nscale = 9\n[pond]\nkoi = 500").unwrap_err();
        match err {
            ConfigError::Invalid(v) => assert_eq!(v.len(), 3, "{v:?}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn bad_color_is_a_parse_error() {
        assert!(matches!(Config::from_toml("[theme]\nwater = \"blue\""), Err(ConfigError::Parse(_))));
    }

    #[test]
    fn text_widget_needs_text_and_visible_fill() {
        let err =
            Config::from_toml("[[widgets]]\nkind = \"text\"\n[[widgets]]\nkind = \"clock\"\nfill = \" \"").unwrap_err();
        assert!(matches!(err, ConfigError::Invalid(ref v) if v.len() == 2), "{err:?}");
    }

    #[test]
    fn empty_koi_palette_falls_back_to_preset() {
        let t = ThemeConfig { koi: Some(vec![vec![]]), ..Default::default() }.resolve();
        assert_eq!(t.koi, ThemePreset::Midnight.theme().koi);
    }

    #[test]
    fn shipped_example_is_valid() {
        let cfg = Config::from_toml(include_str!("../../../examples/inkpond.toml")).unwrap();
        assert_eq!(cfg.widgets.len(), 4);
    }

    #[test]
    fn every_preset_has_koi() {
        for p in [ThemePreset::Midnight, ThemePreset::Paper, ThemePreset::Moss] {
            assert!(p.theme().koi.iter().all(|v| !v.is_empty()));
        }
    }
}
