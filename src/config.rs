use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::custom::config::CustomWidgetConfig;
use crate::custom::layer::CommunityLayer;

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Legacy identifier created by older versions without explicit consent.
    /// Never use it for outgoing telemetry; it is removed on migration.
    #[serde(skip_serializing)]
    pub machine_id: Option<String>,
    pub telemetry: crate::telemetry::TelemetryConfig,
    pub ui: UiConfig,
    pub widgets: WidgetConfig,
    pub dashboard: DashboardConfig,
    pub extensions: Option<toml::Value>,
    /// User-defined custom widgets declared via `[[custom_widgets]]` entries.
    /// Existing configs that omit this field load fine — serde defaults to an
    /// empty `Vec`.
    pub custom_widgets: Vec<CustomWidgetConfig>,
    /// User-defined custom pages declared via `[[pages]]`.
    #[serde(default)]
    pub pages: Vec<CustomPageConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomPageConfig {
    pub name: String,
    pub layout: Vec<Vec<String>>,
}

fn default_dashboard_preset() -> String {
    "overview".to_string()
}

fn default_dashboard_layout() -> Vec<Vec<String>> {
    DashboardConfig::preset_overview()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DashboardConfig {
    /// The currently selected layout preset name (e.g. "overview", "cockpit", "minimal").
    #[serde(default = "default_dashboard_preset")]
    pub preset: String,
    /// Multi-column layout specifying the panel names in order for each column.
    #[serde(default = "default_dashboard_layout")]
    pub layout: Vec<Vec<String>>,
    /// Custom community layers.
    #[serde(
        default,
        deserialize_with = "crate::custom::layer::deserialize_layers",
        serialize_with = "crate::custom::layer::serialize_inline_layers"
    )]
    pub layers: BTreeMap<String, CommunityLayer>,
}

impl DashboardConfig {
    pub const BUILTIN_PRESETS: [&'static str; 4] = ["overview", "cockpit", "monitoring", "minimal"];

    /// Return all available presets: built-in presets first, followed by custom community layers in deterministic order.
    pub fn available_presets(&self) -> Vec<String> {
        let mut list: Vec<String> = Self::BUILTIN_PRESETS
            .iter()
            .map(|s| s.to_string())
            .collect();
        for (key, layer) in &self.layers {
            if layer.enabled && !list.contains(key) {
                list.push(key.clone());
            }
        }
        list
    }

    /// Retrieve layout matrix for a given preset or community layer.
    pub fn get_layout_for(&self, name: &str) -> Option<Vec<Vec<String>>> {
        match name {
            "overview" | "lookout" | "panoramic" => Some(Self::preset_overview()),
            "cockpit" => Some(Self::preset_cockpit()),
            "monitoring" => Some(Self::preset_monitoring()),
            "minimal" => Some(Self::preset_minimal()),
            custom => self.layers.get(custom).map(|l| l.layout.clone()),
        }
    }

    /// Retrieve community layer definition by name if present.
    pub fn get_layer(&self, name: &str) -> Option<&CommunityLayer> {
        self.layers.get(name)
    }

    /// Load external community layers from disk (~/.config/orbit/layers/*.toml and repo layers/*.toml).
    pub fn discover_external_layers(&mut self) {
        let discovered = crate::custom::layer::discover_layers();
        for (key, layer) in discovered {
            self.layers.entry(key).or_insert(layer);
        }
    }

    /// Clean, balanced 3-column daily driver.
    pub fn preset_overview() -> Vec<Vec<String>> {
        let col = |names: &[&str]| names.iter().map(|s| s.to_string()).collect();
        vec![
            col(&["gauges", "cpu", "memory", "storage"]),
            col(&["clock", "media", "processes"]),
            col(&["weather", "calendar", "status"]),
        ]
    }

    /// Dense operational cockpit for power users.
    pub fn preset_cockpit() -> Vec<Vec<String>> {
        let col = |names: &[&str]| names.iter().map(|s| s.to_string()).collect();
        vec![
            col(&["system", "gauges", "cpu", "memory", "storage"]),
            col(&["clock", "media", "processes", "network"]),
            col(&["weather", "calendar", "upnext", "status"]),
        ]
    }

    /// Focused hardware, process, and network telemetry.
    pub fn preset_monitoring() -> Vec<Vec<String>> {
        vec![
            vec!["system".into(), "gauges".into(), "cpu".into()],
            vec![
                "memory".into(),
                "network".into(),
                "gpu".into(),
                "storage".into(),
            ],
            vec!["processes".into()],
        ]
    }

    /// Zen 2-column view with just essentials and zero clutter.
    pub fn preset_minimal() -> Vec<Vec<String>> {
        vec![
            vec!["clock".into(), "weather".into()],
            vec!["gauges".into(), "cpu".into(), "memory".into()],
        ]
    }

    /// The legacy cockpit shipped before v0.11. Configs that still hold it
    /// verbatim were never customised, so they're upgraded on load.
    fn legacy_cockpit() -> Vec<Vec<String>> {
        let col = |names: &[&str]| names.iter().map(|s| s.to_string()).collect();
        vec![
            col(&["system", "gauges", "cpu", "storage"]),
            col(&["clock", "media", "visualizer", "processes"]),
            col(&["status", "weather", "memory", "network", "calendar"]),
        ]
    }

    /// Fill an empty layout and upgrade an untouched legacy cockpit.
    fn migrate(&mut self) {
        if self.layout.is_empty()
            || (self.layout == Self::preset_overview() && self.preset != "overview")
        {
            let p =
                if self.preset.is_empty() || self.preset == "lookout" || self.preset == "panoramic"
                {
                    "overview".to_string()
                } else {
                    self.preset.clone()
                };
            self.apply_preset(&p);
            return;
        }

        if self.preset == "lookout" || self.preset == "panoramic" {
            self.apply_preset("overview");
            return;
        }

        if self.layout == Self::legacy_cockpit()
            || (self.layout == Self::preset_cockpit() && self.preset != "cockpit")
        {
            if self.preset.is_empty() {
                self.preset = "overview".to_string();
            }
            let p = self.preset.clone();
            self.apply_preset(&p);
        }
    }

    pub fn apply_preset(&mut self, preset_name: &str) {
        self.preset = preset_name.to_string();
        if let Some(layout) = self.get_layout_for(preset_name) {
            if !layout.is_empty() {
                self.layout = layout;
            }
        }
    }
}

impl Default for DashboardConfig {
    fn default() -> Self {
        Self {
            preset: "overview".to_string(),
            layout: Self::preset_overview(),
            layers: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum PerformanceMode {
    VeryLight,
    Light,
    #[default]
    Normal,
    High,
    VeryHigh,
}

/// The shape of the whole UI, independent of the colour theme: borders,
/// titles, fills and focus markers.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DesignStyle {
    /// Rounded borders, quiet titles. The default.
    Soft,
    /// Material UI style: clean crisp cards, elevated pill badges and structured dividers.
    #[default]
    Material,
    /// No boxes at all: titles and whitespace carry the structure.
    Minimal,
    /// Heavy borders, inverted uppercase title blocks.
    Brutalist,
    /// Filled, softly bordered panels floating over the page.
    Glass,
    /// Double-line borders and [BRACKETED] titles, like an old BIOS screen.
    Retro,
    /// Accent-lit borders with bright title tags.
    Neon,
    /// Cyberdeck aesthetic: angled brackets ◢ TITLE ◣, high-tech markers and glowing borders.
    Cyber,
}

impl DesignStyle {
    pub const ALL: [DesignStyle; 8] = [
        DesignStyle::Soft,
        DesignStyle::Material,
        DesignStyle::Minimal,
        DesignStyle::Brutalist,
        DesignStyle::Glass,
        DesignStyle::Retro,
        DesignStyle::Neon,
        DesignStyle::Cyber,
    ];
    pub fn label(&self) -> &'static str {
        match self {
            Self::Soft => "soft",
            Self::Material => "material",
            Self::Minimal => "minimal",
            Self::Brutalist => "brutalist",
            Self::Glass => "glass",
            Self::Retro => "retro",
            Self::Neon => "neon",
            Self::Cyber => "cyber",
        }
    }
}

impl PerformanceMode {
    /// Human name for menus and the status bar.
    pub fn label(&self) -> &'static str {
        match self {
            Self::VeryLight => "Very Light",
            Self::Light => "Light",
            Self::Normal => "Normal",
            Self::High => "High",
            Self::VeryHigh => "Very High",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub performance_mode: PerformanceMode,
    /// Design style (see DesignStyle).
    pub style: DesignStyle,
    /// Monitor page layout: classic | processes | side | graphs.
    pub monitor_layout: String,
    /// Focus page layout: classic | writer | planner | files.
    pub focus_layout: String,
    /// Seconds between data samples (CPU, memory, processes, ...).
    pub refresh_rate: f64,
    /// Render frames per second. Animations (visualizer, matrix, donut) run at this rate.
    pub fps: u32,
    pub theme: String,
    pub startup_mode: String,
    pub obsidian_vault: String,
    /// 24-hour clock (false = 12-hour with am/pm).
    pub clock_24h: bool,
    /// Custom 12h/24h time format: "12h" | "24h"
    #[serde(default)]
    pub time_format: Option<String>,
    /// Clock font: standard | rounded | digital
    pub clock_font: String,
    pub pinned_media_path: String,
    /// Prefer portable terminal block graphics over high-resolution image protocols.
    pub pixel_images: bool,
    /// Clock style (fill): solid | dotted | hollow
    pub clock_style: String,
    pub timezones: Vec<String>,
    /// Visualizer style: bars | mirror | wave | peaks.
    pub visualizer: String,
    /// Gauge style: arc | bars | vertical | dots | braille.
    pub gauge_style: String,
    /// History graph style: block | braille.
    #[serde(default = "default_graph_style")]
    pub graph_style: String,
    /// Meter style: block | braille | dots | ascii.
    #[serde(default = "default_meter_style")]
    pub meter_style: String,
    /// Motion enabled for 3D/animations (true | false)
    #[serde(default = "default_motion_enabled")]
    pub motion_enabled: bool,
    /// Motion speed multiplier (0.25 to 3.0)
    #[serde(default = "default_motion_speed")]
    pub motion_speed: f32,
    /// Motion mode: spin | tumble | wobble | swing
    #[serde(default = "default_motion_mode")]
    pub motion_mode: String,
    /// Transparent background
    pub transparent: Option<bool>,
    /// Seconds between Ambient scene changes (0 = stay on one scene).
    #[serde(default = "default_ambient_rotate_secs")]
    pub ambient_rotate_secs: u64,
    /// Pomodoro lengths in minutes.
    #[serde(default = "default_focus_minutes")]
    pub focus_minutes: u64,
    #[serde(default = "default_break_minutes")]
    pub break_minutes: u64,
    #[serde(default = "default_long_break_minutes")]
    pub long_break_minutes: u64,
    /// Click, scroll and select with the mouse. Off leaves the terminal's
    /// own text selection alone.
    #[serde(default = "default_true")]
    pub mouse: bool,
    /// Desktop notifications for alerts and the focus timer.
    #[serde(default = "default_true")]
    pub notify: bool,
    /// Terminal audible bell (\x07) and visual alert when Pomodoro focus timer completes.
    #[serde(default = "default_true")]
    pub focus_bell: bool,
    /// Dim every colour during these hours: "22:00-07:00", "always", or ""
    /// (off). Wraps past midnight.
    pub night_hours: String,
    /// Low battery alert threshold percentage (10, 15, 20, 25, 30).
    #[serde(default = "default_battery_alert_pct")]
    pub battery_alert_pct: u8,
    /// Root disk full alert threshold percentage (80, 85, 90, 95).
    #[serde(default = "default_disk_alert_pct")]
    pub disk_alert_pct: u8,
    /// Suppress desktop alert notifications during these hours: "22:00-07:00", "always", or "" (off).
    #[serde(default)]
    pub quiet_hours: String,
    /// Maximize contrast and outdoor visibility.
    #[serde(default)]
    pub high_contrast: bool,
    /// Ambient scenes excluded from automatic rotation.
    #[serde(default)]
    pub ambient_exclude: Vec<String>,
    /// Unit for weather temperatures: celsius | fahrenheit.
    #[serde(default = "default_temperature_unit")]
    pub temperature_unit: String,
}

/// Unit weather temperatures are drawn in. Readings stay in Celsius
/// everywhere else; this only changes the numbers on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TempUnit {
    #[default]
    Celsius,
    Fahrenheit,
}

impl TempUnit {
    /// A Celsius reading in this unit.
    pub fn from_celsius(self, c: f32) -> f32 {
        match self {
            TempUnit::Celsius => c,
            TempUnit::Fahrenheit => c * 9.0 / 5.0 + 32.0,
        }
    }

    /// "°C" or "°F".
    pub fn suffix(self) -> &'static str {
        match self {
            TempUnit::Celsius => "°C",
            TempUnit::Fahrenheit => "°F",
        }
    }
}

/// Presets offered in the settings menu, in cycle order.
pub const NIGHT_PRESETS: [&str; 6] = [
    "",
    "21:00-07:00",
    "22:00-07:00",
    "23:00-07:00",
    "00:00-07:00",
    "always",
];

fn parse_hhmm(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

impl UiConfig {
    /// Whether night dimming applies at `minute` (minutes since midnight).
    pub fn night_at(&self, minute: u32) -> bool {
        let spec = self.night_hours.trim();
        if spec == "always" {
            return true;
        }
        let Some((a, b)) = spec
            .split_once('-')
            .and_then(|(a, b)| Some((parse_hhmm(a)?, parse_hhmm(b)?)))
        else {
            return false;
        };
        if a <= b {
            (a..b).contains(&minute)
        } else {
            minute >= a || minute < b
        }
    }

    /// Whether quiet hours apply at `minute` (minutes since midnight).
    pub fn quiet_at(&self, minute: u32) -> bool {
        let spec = self.quiet_hours.trim();
        if spec.is_empty() {
            return false;
        }
        if spec == "always" {
            return true;
        }
        let Some((a, b)) = spec
            .split_once('-')
            .and_then(|(a, b)| Some((parse_hhmm(a)?, parse_hhmm(b)?)))
        else {
            return false;
        };
        if a <= b {
            (a..b).contains(&minute)
        } else {
            minute >= a || minute < b
        }
    }

    /// Whether time is displayed in 24-hour format (derived from `time_format` or `clock_24h`).
    pub fn is_24h(&self) -> bool {
        if let Some(ref tf) = self.time_format {
            let s = tf.trim().to_lowercase();
            if s == "12h" || s == "12" {
                return false;
            }
            if s == "24h" || s == "24" {
                return true;
            }
        }
        self.clock_24h
    }

    /// Weather temperature unit. Anything but "fahrenheit" (or "f") is Celsius,
    /// so a typo keeps today's behaviour.
    pub fn temp_unit(&self) -> TempUnit {
        match self.temperature_unit.trim().to_lowercase().as_str() {
            "fahrenheit" | "f" => TempUnit::Fahrenheit,
            _ => TempUnit::Celsius,
        }
    }

    /// Canonical time format string ("12h" or "24h").
    pub fn time_format_str(&self) -> &'static str {
        if self.is_24h() {
            "24h"
        } else {
            "12h"
        }
    }
}

fn default_battery_alert_pct() -> u8 {
    20
}

fn default_disk_alert_pct() -> u8 {
    90
}

fn default_true() -> bool {
    true
}
fn default_ambient_rotate_secs() -> u64 {
    300
}
fn default_focus_minutes() -> u64 {
    25
}
fn default_break_minutes() -> u64 {
    5
}
fn default_long_break_minutes() -> u64 {
    15
}

fn default_motion_enabled() -> bool {
    true
}

fn default_motion_speed() -> f32 {
    1.0
}

fn default_motion_mode() -> String {
    "spin".to_string()
}

fn default_graph_style() -> String {
    "braille".to_string()
}

fn default_temperature_unit() -> String {
    "celsius".to_string()
}

fn default_meter_style() -> String {
    "braille".to_string()
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            performance_mode: PerformanceMode::Normal,
            style: DesignStyle::Material,
            monitor_layout: "classic".to_string(),
            focus_layout: "classic".to_string(),
            refresh_rate: 0.5,
            fps: 30,
            theme: "dark".to_string(),
            startup_mode: "dashboard".to_string(),
            obsidian_vault: "~".to_string(),
            clock_24h: true,
            time_format: Some("24h".to_string()),
            clock_font: "minimal".to_string(),
            pinned_media_path: "".to_string(),
            pixel_images: true,
            clock_style: "braille".to_string(),
            timezones: vec![
                "UTC".to_string(),
                "America/New_York".to_string(),
                "Asia/Tokyo".to_string(),
            ],
            visualizer: "bars".to_string(),
            gauge_style: "arc".to_string(),
            graph_style: "braille".to_string(),
            meter_style: "braille".to_string(),
            motion_enabled: true,
            motion_speed: 1.0,
            motion_mode: "spin".to_string(),
            transparent: None,
            ambient_rotate_secs: default_ambient_rotate_secs(),
            focus_minutes: default_focus_minutes(),
            break_minutes: default_break_minutes(),
            long_break_minutes: default_long_break_minutes(),
            night_hours: String::new(),
            battery_alert_pct: default_battery_alert_pct(),
            disk_alert_pct: default_disk_alert_pct(),
            quiet_hours: String::new(),
            high_contrast: false,
            ambient_exclude: Vec::new(),
            temperature_unit: default_temperature_unit(),
            mouse: true,
            notify: true,
            focus_bell: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct WidgetConfig {
    pub cpu: bool,
    pub memory: bool,
    pub disk: bool,
    pub network: bool,
    pub gpu: bool,
    pub clock: bool,
    pub calendar: bool,
    pub music_viz: bool,
    pub processes: bool,
    pub media: bool,
    pub matrix: bool,
    pub video: bool,
    pub pinned_media: bool,
    pub weather: bool,
    pub tasks: bool,
    pub agenda: bool,
    pub news: bool,
    pub news_feed: String,
    #[serde(default = "default_true")]
    pub agents: bool,
}

impl Default for WidgetConfig {
    fn default() -> Self {
        Self {
            cpu: true,
            memory: true,
            disk: true,
            network: true,
            gpu: true,
            clock: true,
            calendar: true,
            music_viz: true,
            processes: true,
            media: true,
            matrix: true,
            video: true,
            pinned_media: true,
            weather: true,
            tasks: true,
            agenda: true,
            news: true,
            news_feed: "https://news.ycombinator.com/rss".to_string(),
            agents: true,
        }
    }
}

impl Config {
    pub fn load() -> Self {
        clean_orphaned_extensions();
        let mut cfg = Self::load_from_path(std::path::Path::new(&config_path()));
        cfg.dashboard.discover_external_layers();
        cfg.dashboard.migrate();
        cfg
    }

    // Shared entry point for startup and isolated unit fixtures. No user path
    // lookup or extension discovery/cleanup occurs here.
    fn load_from_path(path: &std::path::Path) -> Self {
        let content = match std::fs::read_to_string(path) {
            Ok(content) => content,
            Err(_) => return Self::default(),
        };
        let mut cfg: Config = match toml::from_str(&content) {
            Ok(cfg) => cfg,
            // Preserve malformed or invalid existing config; never infer consent.
            Err(_) => return Self::default(),
        };
        cfg.ui.refresh_rate = cfg.ui.refresh_rate.clamp(0.1, 10.0);
        cfg.ui.fps = cfg.ui.fps.clamp(5, 120);

        if let Some(ref tf) = cfg.ui.time_format {
            let s = tf.trim().to_lowercase();
            if s == "12h" || s == "12" {
                cfg.ui.clock_24h = false;
            } else if s == "24h" || s == "24" {
                cfg.ui.clock_24h = true;
            }
        } else {
            cfg.ui.time_format = Some(if cfg.ui.clock_24h {
                "24h".to_string()
            } else {
                "12h".to_string()
            });
        }

        // Only the consent table and legacy identifier are touched by this
        // migration. Do not run an ordinary settings save on a user's startup.
        if crate::telemetry::normalize(&mut cfg) {
            let edited = crate::telemetry::edit_config_text(&cfg, &content);
            if edited
                .as_deref()
                .is_none_or(|text| !write_config_atomically(path, Some(&content), text))
            {
                // If consent/ID cannot be persisted safely, skip this launch report.
                cfg.telemetry.enabled = false;
                cfg.telemetry.installation_id = None;
            }
        }
        cfg
    }

    /// Persist runtime settings only. The on-disk telemetry table is never
    /// overwritten by stale in-memory state; consent is an explicit user edit.
    /// Invalid/unreadable existing files are retained unchanged.
    pub fn save(&self) {
        self.save_to_path(std::path::Path::new(&config_path()));
    }

    fn save_to_path(&self, path: &std::path::Path) {
        let existing = match std::fs::read_to_string(path) {
            Ok(content) => Some(content),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => None,
            Err(_) => return,
        };
        let content = existing.as_deref().unwrap_or_default();
        // Validate against the actual config type as well as TOML syntax before
        // changing anything. This includes invalid legacy/telemetry fields.
        if existing.is_some() && toml::from_str::<Self>(content).is_err() {
            return;
        }
        let Ok(mut doc) = content.parse::<toml_edit::DocumentMut>() else {
            return;
        };
        let Ok(original_values) = toml::from_str::<toml::Value>(content) else {
            return;
        };
        for (name, serialized) in [
            ("ui", toml::Value::try_from(&self.ui)),
            ("widgets", toml::Value::try_from(&self.widgets)),
            ("dashboard", toml::Value::try_from(&self.dashboard)),
        ] {
            let Ok(toml::Value::Table(values)) = serialized else {
                return;
            };
            let item = doc
                .entry(name)
                .or_insert(toml_edit::Item::Table(toml_edit::Table::new()));
            let Some(table) = item.as_table_like_mut() else {
                return;
            };
            // Preserve unrelated keys. Optional ordinary UI fields may be
            // deliberately cleared by the app; remove just those known fields.
            if name == "ui" {
                for key in ["time_format", "transparent"] {
                    if !values.contains_key(key) {
                        table.remove(key);
                    }
                }
            }
            for (key, value) in values {
                if original_values.get(name).and_then(|table| table.get(&key)) == Some(&value) {
                    continue;
                }
                let Ok(text) = toml::to_string(&toml::Value::Table(
                    [(key.clone(), value)].into_iter().collect(),
                )) else {
                    return;
                };
                let Ok(mut entry_doc) = text.parse::<toml_edit::DocumentMut>() else {
                    return;
                };
                let Some(value) = entry_doc.remove(&key) else {
                    return;
                };
                table.insert(&key, value);
            }
        }
        // Legacy and telemetry keys are intentionally untouched: only load-time
        // migration updates them, after explicit on-disk consent.
        let _ = write_config_atomically(path, existing.as_deref(), &doc.to_string());
    }
}

// Same-directory exclusive temporary file, then commit only if the source is
// still the observed text. Don't replace symlinks, directories, malformed or
// newly changed files. Failed writes/renames leave the original untouched.
fn write_config_atomically(path: &std::path::Path, original: Option<&str>, updated: &str) -> bool {
    use std::io::Write;
    if original == Some(updated) {
        return true;
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(std::path::Path::new("."));
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_file() && original.is_some() => Some(metadata),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound && original.is_none() => None,
        _ => return false,
    };
    if std::fs::create_dir_all(parent).is_err() {
        return false;
    }
    let temp = parent.join(format!(".orbit-config-{}.tmp", uuid::Uuid::new_v4()));
    let result = (|| -> std::io::Result<()> {
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)?;
        if let Some(metadata) = metadata {
            file.set_permissions(metadata.permissions())?;
        } else {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
        }
        file.write_all(updated.as_bytes())?;
        file.sync_all()?;
        drop(file);
        let unchanged = match std::fs::read_to_string(path) {
            Ok(value) => original == Some(value.as_str()),
            Err(err) => err.kind() == std::io::ErrorKind::NotFound && original.is_none(),
        };
        if !unchanged {
            return Err(std::io::Error::other("config changed"));
        }
        // Recheck file type to avoid replacing user-managed symlinks.
        if let Ok(metadata) = std::fs::symlink_metadata(path) {
            if !metadata.file_type().is_file() {
                return Err(std::io::Error::other("not a regular config file"));
            }
        }
        std::fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result.is_ok()
}

pub fn config_path() -> String {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        format!("{}/orbit/config.toml", xdg)
    } else if let Ok(home) = std::env::var("HOME") {
        format!("{}/.config/orbit/config.toml", home)
    } else {
        "config.toml".to_string()
    }
}

pub fn prune_components_from_enabled_str(content: &str, to_remove: &[&str]) -> String {
    let Some(start_idx) = content.find("enabled = [") else {
        return content.to_string();
    };
    let after_bracket = start_idx + "enabled = [".len();
    let Some(rel_end) = content[after_bracket..].find(']') else {
        return content.to_string();
    };
    let end_idx = after_bracket + rel_end;

    let array_content = &content[after_bracket..end_idx];
    let items: Vec<&str> = array_content
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut kept = Vec::new();
    for item in items {
        let clean = item.trim_matches(|c| c == '"' || c == '\'' || c == ' ');
        if !to_remove.iter().any(|r| r.eq_ignore_ascii_case(clean)) {
            kept.push(item);
        }
    }

    let new_array_content = if kept.is_empty() {
        "".to_string()
    } else {
        kept.join(", ")
    };

    format!(
        "{}{}{}",
        &content[..after_bracket],
        new_array_content,
        &content[end_idx..]
    )
}

pub fn prune_components_from_pages_str(content: &str, to_remove: &[&str]) -> String {
    let mut out = Vec::new();
    let mut in_pages = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            in_pages = trimmed == "[[pages]]";
        }

        if in_pages && trimmed.starts_with("layout") {
            if let Ok(mut table) = line.parse::<toml::Table>() {
                if let Some(layout_val) = table.get_mut("layout") {
                    if let Some(cols) = layout_val.as_array_mut() {
                        for col in cols.iter_mut() {
                            if let Some(items) = col.as_array_mut() {
                                items.retain(|item| {
                                    if let Some(s) = item.as_str() {
                                        !to_remove.iter().any(|r| r.eq_ignore_ascii_case(s))
                                    } else {
                                        true
                                    }
                                });
                            }
                        }
                        cols.retain(|col| {
                            if let Some(items) = col.as_array() {
                                !items.is_empty()
                            } else {
                                true
                            }
                        });
                    }
                }
                out.push(table.to_string().trim().to_string());
                continue;
            }
        }
        out.push(line.to_string());
    }

    let mut final_str = out.join("\n");
    if content.ends_with('\n') && !final_str.ends_with('\n') {
        final_str.push('\n');
    }
    final_str
}

pub fn remove_page_block_from_str(content: &str, page_name: &str) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut result_lines: Vec<&str> = Vec::new();

    let mut current_block: Vec<&str> = Vec::new();
    let mut in_pages_block = false;
    let mut block_matches_target = false;

    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with('[') {
            if in_pages_block {
                if !block_matches_target {
                    result_lines.extend(current_block);
                }
                current_block = Vec::new();
                in_pages_block = false;
                block_matches_target = false;
            }
            if trimmed == "[[pages]]" {
                in_pages_block = true;
                current_block.push(line);
                continue;
            }
        }

        if in_pages_block {
            if trimmed.starts_with("name") {
                if let Some((_k, v)) = trimmed.split_once('=') {
                    let clean_val = v.trim().trim_matches(|c| c == '"' || c == '\'');
                    if clean_val.eq_ignore_ascii_case(page_name) {
                        block_matches_target = true;
                    }
                }
            }
            current_block.push(line);
        } else {
            result_lines.push(line);
        }
    }

    if in_pages_block && !block_matches_target {
        result_lines.extend(current_block);
    }

    let mut out = result_lines.join("\n");
    if content.ends_with('\n') && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn reset_startup_mode_if_matches_str(content: &str, targets: &[&str]) -> String {
    let lines: Vec<&str> = content.lines().collect();
    let mut result_lines = Vec::new();

    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with("startup_mode") {
            if let Some((_k, v)) = trimmed.split_once('=') {
                let clean_val = v.trim().trim_matches(|c| c == '"' || c == '\'');
                if targets.iter().any(|t| t.eq_ignore_ascii_case(clean_val)) {
                    let indent = line.len() - line.trim_start().len();
                    let spaces = &line[..indent];
                    result_lines.push(format!("{}startup_mode = \"dashboard\"", spaces));
                    continue;
                }
            }
        }
        result_lines.push(line.to_string());
    }

    let mut out = result_lines.join("\n");
    if content.ends_with('\n') && !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

pub fn remove_page_from_config(page_name: &str, components: &[String]) -> Result<(), String> {
    let path = config_path();
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Ok(()),
    };

    let comp_refs: Vec<&str> = components.iter().map(|s| s.as_str()).collect();
    let mut targets = vec![page_name];
    targets.extend(&comp_refs);

    let content = remove_page_block_from_str(&content, page_name);
    let content = prune_components_from_enabled_str(&content, &comp_refs);
    let new_content = reset_startup_mode_if_matches_str(&content, &targets);

    std::fs::write(&path, new_content)
        .map_err(|e| format!("Failed to write config.toml: {}", e))?;
    Ok(())
}

pub fn remove_component_from_config(comp_id: &str) -> Result<(), String> {
    let path = config_path();
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Ok(()),
    };

    let targets = [comp_id];
    let content = prune_components_from_enabled_str(&content, &targets);
    let content = prune_components_from_pages_str(&content, &targets);
    let new_content = reset_startup_mode_if_matches_str(&content, &targets);

    std::fs::write(&path, new_content)
        .map_err(|e| format!("Failed to write config.toml: {}", e))?;
    Ok(())
}

pub fn clean_orphaned_extensions() {
    let path = config_path();
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return,
    };

    let ext_dir = match directories::ProjectDirs::from("", "", "orbit") {
        Some(p) => p.config_dir().join("extensions"),
        None => return,
    };

    let cfg: Config = match toml::from_str(&content) {
        Ok(c) => c,
        Err(_) => return,
    };

    let mut orphaned_comps = Vec::new();
    if let Some(ext_val) = &cfg.extensions {
        if let Some(arr) = ext_val.get("enabled").and_then(|v| v.as_array()) {
            for item in arr {
                if let Some(comp_id) = item.as_str() {
                    let wasm_file = ext_dir.join(format!("{}.wasm", comp_id));
                    if !wasm_file.exists() {
                        orphaned_comps.push(comp_id.to_string());
                    }
                }
            }
        }
    }

    let mut orphaned_pages = Vec::new();
    for page in &cfg.pages {
        let all_widgets: Vec<&str> = page
            .layout
            .iter()
            .flat_map(|col| col.iter().map(|s| s.as_str()))
            .collect();
        let has_any_valid = all_widgets.iter().any(|w| {
            matches!(
                w.to_lowercase().as_str(),
                "system"
                    | "gauges"
                    | "gauge"
                    | "cpu"
                    | "storage"
                    | "disk"
                    | "memory"
                    | "network"
                    | "gpu"
                    | "processes"
                    | "process"
                    | "clock"
                    | "calendar"
                    | "weather"
                    | "media"
                    | "music_viz"
                    | "visualizer"
                    | "matrix"
                    | "tasks"
                    | "agenda"
                    | "news"
                    | "status"
                    | "files"
                    | "notes"
                    | "donut"
            ) || cfg
                .custom_widgets
                .iter()
                .any(|c| c.id.eq_ignore_ascii_case(w))
                || ext_dir.join(format!("{}.wasm", w)).exists()
        });

        if !has_any_valid && !all_widgets.is_empty() {
            orphaned_pages.push(page.name.clone());
        }
    }

    if orphaned_comps.is_empty() && orphaned_pages.is_empty() {
        return;
    }

    let mut updated_content = content;
    for page_name in &orphaned_pages {
        updated_content = remove_page_block_from_str(&updated_content, page_name);
        updated_content = reset_startup_mode_if_matches_str(&updated_content, &[page_name]);
    }

    let comp_refs: Vec<&str> = orphaned_comps.iter().map(|s| s.as_str()).collect();
    updated_content = prune_components_from_enabled_str(&updated_content, &comp_refs);
    updated_content = prune_components_from_pages_str(&updated_content, &comp_refs);
    updated_content = reset_startup_mode_if_matches_str(&updated_content, &comp_refs);

    let _ = std::fs::write(&path, updated_content);
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TelemetryFixture {
        dir: std::path::PathBuf,
        path: std::path::PathBuf,
    }

    impl TelemetryFixture {
        fn new(content: Option<&str>) -> Self {
            let dir =
                std::env::temp_dir().join(format!("orbit-telemetry-test-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir(&dir).unwrap();
            let path = dir.join("config.toml");
            if let Some(content) = content {
                std::fs::write(&path, content).unwrap();
            }
            Self { dir, path }
        }
        fn read(&self) -> String {
            std::fs::read_to_string(&self.path).unwrap()
        }
        fn load(&self) -> Config {
            Config::load_from_path(&self.path)
        }
        fn save(&self, cfg: &Config) {
            cfg.save_to_path(&self.path);
        }
    }

    impl Drop for TelemetryFixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn image_quality_defaults_to_portable_and_persists_explicit_choice() {
        let f = TelemetryFixture::new(Some("[ui]\nfps = 42\n"));
        let mut cfg = f.load();
        assert!(cfg.ui.pixel_images);
        cfg.ui.pixel_images = false;
        f.save(&cfg);
        let reloaded = f.load();
        assert!(!reloaded.ui.pixel_images);
        assert_eq!(reloaded.ui.fps, 42);
    }

    #[test]
    fn telemetry_file_missing_is_off_without_materializing_identifier() {
        let f = TelemetryFixture::new(None);
        let cfg = f.load();
        assert!(!cfg.telemetry.enabled);
        assert!(cfg.telemetry.installation_id.is_none());
        assert!(!f.path.exists());
        assert!(!crate::telemetry::dispatch(&cfg, |_| panic!(
            "unexpected POST"
        )));
        f.save(&cfg);
        let doc: toml::Value = toml::from_str(&f.read()).unwrap();
        assert!(doc.get("machine_id").is_none());
        assert!(doc.get("telemetry").is_none());
    }

    #[test]
    fn telemetry_file_migration_preserves_other_fields_and_comments() {
        let original = r#"# important note
machine_id = "00000000-0000-4000-8000-000000000001"
custom_key = "keep"

[ui]
fps = 42 # user setting
new_unknown = "retain here"

[extra]
flag = true # unrelated
"#;
        let f = TelemetryFixture::new(Some(original));
        let cfg = f.load();
        assert!(!crate::telemetry::dispatch(&cfg, |_| panic!(
            "legacy must not send"
        )));
        let edited = f.read();
        assert!(edited.contains("# important note"));
        assert!(edited.contains("fps = 42 # user setting"));
        assert!(edited.contains(r#"new_unknown = "retain here""#));
        assert!(edited.contains("flag = true # unrelated"));
        let doc: toml::Value = toml::from_str(&edited).unwrap();
        assert!(doc.get("machine_id").is_none());
        assert_eq!(doc["telemetry"]["enabled"].as_bool(), Some(false));
        assert!(doc["telemetry"].get("installation_id").is_none());
        let mut cfg = cfg;
        cfg.ui.fps = 51;
        f.save(&cfg);
        let doc: toml::Value = toml::from_str(&f.read()).unwrap();
        assert_eq!(doc["ui"]["fps"].as_integer(), Some(51));
        assert_eq!(doc["ui"]["new_unknown"].as_str(), Some("retain here"));
        assert_eq!(doc["custom_key"].as_str(), Some("keep"));
        assert_eq!(doc["extra"]["flag"].as_bool(), Some(true));
        assert_eq!(doc["telemetry"]["enabled"].as_bool(), Some(false));
    }

    #[test]
    fn telemetry_file_explicit_consent_persists_and_revocation_is_not_overwritten() {
        let f = TelemetryFixture::new(Some(
            r#"machine_id = "00000000-0000-4000-8000-000000000001"
[telemetry]
enabled = true # explicit opt-in
unknown = "keep"
"#,
        ));
        let cfg = f.load();
        let id = cfg.telemetry.installation_id.clone().unwrap();
        assert_ne!(id, "00000000-0000-4000-8000-000000000001");
        assert!(crate::telemetry::dispatch(&cfg, |p| assert_eq!(
            p["machine_id"],
            id
        )));
        assert_eq!(
            f.load().telemetry.installation_id.as_deref(),
            Some(id.as_str())
        );
        // An ordinary settings save from an already running app must not undo
        // a user's external edit to the consent setting.
        let edited = f.read().replace("enabled = true", "enabled = false");
        std::fs::write(&f.path, edited).unwrap();
        f.save(&cfg);
        let doc: toml::Value = toml::from_str(&f.read()).unwrap();
        assert_eq!(doc["telemetry"]["enabled"].as_bool(), Some(false));
        assert_eq!(doc["telemetry"]["unknown"].as_str(), Some("keep"));
        let revoked = f.load();
        assert!(!crate::telemetry::dispatch(&revoked, |_| panic!(
            "unexpected POST"
        )));
        assert!(revoked.telemetry.installation_id.is_none());
        assert!(!f.read().contains("installation_id"));
        std::fs::write(
            &f.path,
            f.read().replace("enabled = false", "enabled = true"),
        )
        .unwrap();
        let reenabled = f.load();
        assert_ne!(
            reenabled.telemetry.installation_id.as_deref(),
            Some(id.as_str())
        );
    }

    #[test]
    fn telemetry_file_invalid_or_malformed_config_never_rewritten() {
        for original in [
            "[telemetry
enabled = true
",
            r#"[telemetry]
enabled = "true"
"#,
            "machine_id = 7
[telemetry]
enabled = true
",
            r#"[ui]
fps = "invalid"
[telemetry]
enabled = true
"#,
        ] {
            let f = TelemetryFixture::new(Some(original));
            let cfg = f.load();
            assert!(!crate::telemetry::dispatch(&cfg, |_| panic!(
                "invalid config must not send"
            )));
            assert_eq!(f.read(), original);
            f.save(&cfg);
            assert_eq!(f.read(), original);
        }
    }

    #[cfg(unix)]
    #[test]
    fn telemetry_file_symlink_migration_does_not_replace_target_or_send() {
        let f = TelemetryFixture::new(None);
        let real = f.dir.join("actual.toml");
        let original = "[telemetry]
enabled = true
";
        std::fs::write(&real, original).unwrap();
        std::os::unix::fs::symlink(&real, &f.path).unwrap();
        let cfg = f.load();
        assert!(!crate::telemetry::dispatch(&cfg, |_| panic!(
            "failed persistence must not send"
        )));
        assert!(std::fs::symlink_metadata(&f.path)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(std::fs::read_to_string(real).unwrap(), original);
    }

    #[test]
    fn night_hours_wrap_past_midnight() {
        let ui = |s: &str| UiConfig {
            night_hours: s.to_string(),
            ..Default::default()
        };
        let at = |h: u32, m: u32| h * 60 + m;
        let n = ui("22:00-07:00");
        assert!(n.night_at(at(22, 0)) && n.night_at(at(3, 0)) && n.night_at(at(6, 59)));
        assert!(!n.night_at(at(7, 0)) && !n.night_at(at(21, 59)) && !n.night_at(at(12, 0)));
        let d = ui("01:00-05:30");
        assert!(d.night_at(at(1, 0)) && !d.night_at(at(5, 30)) && !d.night_at(at(0, 59)));
        assert!(ui("always").night_at(at(12, 0)));
        for off in ["", "nonsense", "25:00-07:00"] {
            assert!(!ui(off).night_at(at(23, 0)), "{off:?}");
        }
    }

    #[test]
    fn test_dashboard_config_defaults() {
        let toml_str = r#"
            [ui]
            fps = 60
        "#;
        let cfg: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.dashboard.layout, DashboardConfig::preset_overview());
        assert_eq!(cfg.dashboard.preset, "overview");
        assert_eq!(
            cfg.dashboard.layout[2],
            vec!["weather", "calendar", "status"]
        );
    }

    #[test]
    fn legacy_cockpit_upgrades_but_custom_layouts_stay() {
        let mut legacy = DashboardConfig {
            preset: "cockpit".into(),
            layout: DashboardConfig::legacy_cockpit(),
            layers: BTreeMap::new(),
        };
        legacy.migrate();
        assert_eq!(legacy.layout, DashboardConfig::preset_cockpit());

        let mut custom_layout = DashboardConfig::legacy_cockpit();
        custom_layout[0].push("gpu".into());
        let mut custom = DashboardConfig {
            preset: "cockpit".into(),
            layout: custom_layout.clone(),
            layers: BTreeMap::new(),
        };
        custom.migrate();
        assert_eq!(custom.layout, custom_layout);
    }

    #[test]
    fn test_dashboard_config_custom_layout() {
        let toml_str = r#"
            [dashboard]
            layout = [
                ["clock", "system"],
                ["processes", "weather"]
            ]
        "#;
        let cfg: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.dashboard.layout.len(), 2);
        assert_eq!(cfg.dashboard.layout[0], vec!["clock", "system"]);
        assert_eq!(cfg.dashboard.layout[1], vec!["processes", "weather"]);
    }

    #[test]
    fn test_dashboard_config_community_layers_inline_map() {
        let toml_str = r#"
            [dashboard]
            preset = "devops"

            [dashboard.layers.devops]
            name = "DevOps Suite"
            description = "Telemetry stack"
            layout = [
                ["cpu", "memory"],
                ["network", "storage"]
            ]
            ratios = [50, 50]
            scene = "cyberpunk"
        "#;
        let mut cfg: Config = toml::from_str(toml_str).unwrap();
        assert!(cfg.dashboard.layers.contains_key("devops"));
        let expected_layout = cfg.dashboard.layers["devops"].layout.clone();
        assert_eq!(
            cfg.dashboard.layers["devops"].name.as_deref(),
            Some("DevOps Suite")
        );
        assert_eq!(expected_layout.len(), 2);
        assert_eq!(cfg.dashboard.layers["devops"].ratios, Some(vec![50, 50]));

        let presets = cfg.dashboard.available_presets();
        assert_eq!(
            presets,
            vec!["overview", "cockpit", "monitoring", "minimal", "devops"]
        );

        cfg.dashboard.apply_preset("devops");
        assert_eq!(cfg.dashboard.layout, expected_layout);

        // Fallback test
        cfg.dashboard.apply_preset("nonexistent");
        assert_eq!(cfg.dashboard.preset, "nonexistent");
        // Layout unchanged from previous valid preset
        assert_eq!(cfg.dashboard.layout, expected_layout);
    }

    #[test]
    fn test_dashboard_config_community_layers_array_syntax() {
        let toml_str = r#"
            [dashboard]
            [[dashboard.layers]]
            id = "zen"
            name = "Zen Focus"
            layout = [["clock"], ["weather"]]

            [[dashboard.layers]]
            id = "hacker"
            layout = [["system"], ["processes"]]
        "#;
        let cfg: Config = toml::from_str(toml_str).unwrap();
        assert_eq!(cfg.dashboard.layers.len(), 2);
        assert!(cfg.dashboard.layers.contains_key("zen"));
        assert!(cfg.dashboard.layers.contains_key("hacker"));
        assert_eq!(
            cfg.dashboard.layers["zen"].name.as_deref(),
            Some("Zen Focus")
        );
    }

    #[test]
    fn test_dashboard_config_roundtrip_preserves_inline_layers() {
        let mut dash = DashboardConfig::default();
        let mut layer = CommunityLayer {
            id: Some("custom_a".into()),
            name: Some("Custom A".into()),
            description: None,
            layout: vec![vec!["cpu".into()]],
            ratios: None,
            scene: None,
            visual: None,
            enabled: true,
            is_external: false,
        };
        dash.layers.insert("custom_a".into(), layer.clone());

        // External layer should be skipped on serialize
        layer.is_external = true;
        dash.layers.insert("external_b".into(), layer);

        let toml_out = toml::to_string(&dash).expect("serialize dash");
        assert!(toml_out.contains("custom_a"));
        assert!(!toml_out.contains("external_b"));

        let deserialized: DashboardConfig = toml::from_str(&toml_out).expect("deserialize dash");
        assert!(deserialized.layers.contains_key("custom_a"));
        assert!(!deserialized.layers.contains_key("external_b"));
    }

    #[test]
    fn test_prune_components_from_enabled_str() {
        let sample = r#"[extensions]
enabled = ["comp_a", "comp_b", "comp_c"]
"#;
        let pruned = prune_components_from_enabled_str(sample, &["comp_b"]);
        assert_eq!(
            pruned,
            r#"[extensions]
enabled = ["comp_a", "comp_c"]
"#
        );

        let pruned_all = prune_components_from_enabled_str(sample, &["comp_a", "comp_b", "comp_c"]);
        assert_eq!(
            pruned_all,
            r#"[extensions]
enabled = []
"#
        );
    }

    #[test]
    fn test_remove_page_block_from_str() {
        let sample = r#"[[pages]]
layout = [["a", "b"]]
name = "First Page"

[[pages]]
layout = [["c", "d"]]
name = "Second Page"

[ui]
theme = "dark"
"#;
        let result = remove_page_block_from_str(sample, "Second Page");
        assert!(!result.contains("Second Page"));
        assert!(result.contains("First Page"));
        assert!(result.contains("[ui]"));
    }

    #[test]
    fn test_reset_startup_mode_if_matches_str() {
        let sample = r#"[ui]
startup_mode = "CryptoPulse Terminal"
theme = "dark"
"#;
        let result = reset_startup_mode_if_matches_str(sample, &["CryptoPulse Terminal"]);
        assert!(result.contains("startup_mode = \"dashboard\""));
        assert!(result.contains("theme = \"dark\""));
    }

    #[test]
    fn test_time_format_config_and_helpers() {
        // 1. time_format = "12h"
        let toml_12h = r#"
            [ui]
            time_format = "12h"
        "#;
        let cfg1: Config = toml::from_str(toml_12h).unwrap();
        assert!(!cfg1.ui.is_24h());
        assert_eq!(cfg1.ui.time_format_str(), "12h");

        // 2. time_format = "24h"
        let toml_24h = r#"
            [ui]
            time_format = "24h"
        "#;
        let cfg2: Config = toml::from_str(toml_24h).unwrap();
        assert!(cfg2.ui.is_24h());
        assert_eq!(cfg2.ui.time_format_str(), "24h");

        // 3. Fallback to clock_24h = false
        let toml_legacy_12h = r#"
            [ui]
            clock_24h = false
        "#;
        let cfg3: Config = toml::from_str(toml_legacy_12h).unwrap();
        assert!(!cfg3.ui.is_24h());
        assert_eq!(cfg3.ui.time_format_str(), "12h");

        // 4. Fallback to clock_24h = true
        let toml_legacy_24h = r#"
            [ui]
            clock_24h = true
        "#;
        let cfg4: Config = toml::from_str(toml_legacy_24h).unwrap();
        assert!(cfg4.ui.is_24h());
        assert_eq!(cfg4.ui.time_format_str(), "24h");
    }

    #[test]
    fn temperature_unit_defaults_to_celsius() {
        // A config that never mentions the key keeps today's behaviour.
        let cfg: Config = toml::from_str("[ui]\ntheme = \"dark\"\n").unwrap();
        assert_eq!(cfg.ui.temperature_unit, "celsius");
        assert_eq!(cfg.ui.temp_unit(), TempUnit::Celsius);
        assert_eq!(Config::default().ui.temp_unit(), TempUnit::Celsius);
    }

    #[test]
    fn temperature_unit_parses_fahrenheit_and_falls_back() {
        let unit = |v: &str| {
            let toml = format!("[ui]\ntemperature_unit = \"{}\"\n", v);
            toml::from_str::<Config>(&toml).unwrap().ui.temp_unit()
        };
        assert_eq!(unit("fahrenheit"), TempUnit::Fahrenheit);
        assert_eq!(unit(" Fahrenheit "), TempUnit::Fahrenheit);
        assert_eq!(unit("F"), TempUnit::Fahrenheit);
        assert_eq!(unit("celsius"), TempUnit::Celsius);
        assert_eq!(unit("kelvin"), TempUnit::Celsius);
        assert_eq!(unit(""), TempUnit::Celsius);
    }

    #[test]
    fn temperature_unit_survives_a_save() {
        // `save()` rewrites `[ui]` from `toml::Value::try_from(&self.ui)`.
        let mut cfg = Config::default();
        cfg.ui.temperature_unit = "fahrenheit".to_string();
        let mut doc = toml::map::Map::new();
        doc.insert("ui".into(), toml::Value::try_from(&cfg.ui).unwrap());
        let text = toml::to_string(&toml::Value::Table(doc)).unwrap();
        let back: Config = toml::from_str(&text).unwrap();
        assert_eq!(back.ui.temp_unit(), TempUnit::Fahrenheit);
    }

    #[test]
    fn celsius_to_fahrenheit_conversion() {
        let f = TempUnit::Fahrenheit;
        assert_eq!(f.from_celsius(0.0), 32.0);
        assert_eq!(f.from_celsius(100.0), 212.0);
        assert_eq!(f.from_celsius(-40.0), -40.0);
        assert!((f.from_celsius(21.5) - 70.7).abs() < 1e-4);
        assert_eq!(TempUnit::Celsius.from_celsius(21.5), 21.5);
        assert_eq!(f.suffix(), "°F");
        assert_eq!(TempUnit::Celsius.suffix(), "°C");
    }
}
