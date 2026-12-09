//! Versioned JSON configuration stored in the OS app data directory.
//!
//! Every struct uses `#[serde(default)]`, so missing fields (older files, hand edits) fall
//! back to defaults and unknown fields are ignored. Structural changes bump
//! [`CURRENT_SCHEMA_VERSION`] and add a step to [`migrate`].

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::alerts::AlertConfig;
use crate::error::{KtError, KtResult};
use crate::history::HistoryConfig;
use crate::processing::{Smoothing, ZoneConfig};
use crate::source::SourceKind;

pub const CURRENT_SCHEMA_VERSION: u32 = 3;
pub const CONFIG_FILE: &str = "config.json";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub schema_version: u32,
    pub device: DeviceConfig,
    pub source: SourceConfig,
    pub processing: ProcessingConfig,
    pub zones: ZoneConfig,
    pub alerts: AlertConfig,
    /// Saved session history (local only).
    pub history: HistoryConfig,
    pub osc: OscConfig,
    pub ui: UiConfig,
    pub overlay: OverlayConfig,
    pub steamvr: SteamVrConfig,
    /// Discord Rich Presence.
    pub discord: DiscordConfig,
    pub debug: DebugConfig,
    pub updates: UpdateConfig,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            schema_version: CURRENT_SCHEMA_VERSION,
            device: DeviceConfig::default(),
            source: SourceConfig::default(),
            processing: ProcessingConfig::default(),
            zones: ZoneConfig::default(),
            alerts: AlertConfig::default(),
            history: HistoryConfig::default(),
            osc: OscConfig::default(),
            ui: UiConfig::default(),
            overlay: OverlayConfig::default(),
            steamvr: SteamVrConfig::default(),
            discord: DiscordConfig::default(),
            debug: DebugConfig::default(),
            updates: UpdateConfig::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RememberedDevice {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct DeviceConfig {
    pub last_device: Option<RememberedDevice>,
    /// Custom display names keyed by device ID.
    pub device_names: HashMap<String, String>,
    pub auto_connect: bool,
    pub show_all_devices: bool,
    /// Seconds without data before the sensor is treated as disconnected.
    pub stale_timeout_secs: u32,
    /// Show the built-in demo sensor in the device list.
    pub demo_device: bool,
}

impl DeviceConfig {
    /// Returns the custom name for `id` if non-empty, otherwise `fallback`.
    pub fn display_name(&self, id: &str, fallback: &str) -> String {
        self.device_names
            .get(id)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
            .unwrap_or(fallback)
            .to_string()
    }
}

impl Default for DeviceConfig {
    fn default() -> Self {
        Self {
            last_device: None,
            device_names: HashMap::new(),
            auto_connect: true,
            show_all_devices: false,
            stale_timeout_secs: 5,
            demo_device: true,
        }
    }
}

/// Which heart rate source is active, per-source settings and the optional fallback.
/// Tokens and keys are not stored here; they live in the OS credential store.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct SourceConfig {
    pub active: SourceKind,
    pub hyperate: HypeRateConfig,
    pub osc_input: OscInputConfig,
    pub fallback: FallbackConfig,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct HypeRateConfig {
    /// The ID shown in the HypeRate app.
    pub device_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct OscInputConfig {
    pub port: u16,
    /// OSC address carrying the heart rate (a bare name gets the /avatar/parameters/ prefix).
    pub address: String,
    /// Listen on all interfaces instead of only this PC.
    pub lan: bool,
}

impl Default for OscInputConfig {
    fn default() -> Self {
        Self {
            port: 9010,
            address: "/avatar/parameters/HR".into(),
            lan: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FallbackConfig {
    pub enabled: bool,
    pub backup: SourceKind,
    /// Seconds the main source may be stale before switching to the backup.
    pub after_secs: u32,
}

impl Default for FallbackConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            backup: SourceKind::Demo,
            after_secs: 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProcessingConfig {
    pub smoothing: Smoothing,
    /// Estimate HRV from heart rate for avatars when the source sends no beat intervals.
    pub estimate_hrv: bool,
}

impl Default for ProcessingConfig {
    fn default() -> Self {
        Self {
            smoothing: Smoothing::default(),
            estimate_hrv: true,
        }
    }
}

/// OSC parameter preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Preset {
    #[default]
    KittyTooth,
    HrToVrchat,
    IronHeart,
    Vrcosc,
    Custom,
}

impl Preset {
    pub fn label(self) -> &'static str {
        match self {
            Preset::KittyTooth => "KittyTooth",
            Preset::HrToVrchat => "HRtoVRChat",
            Preset::IronHeart => "Iron Heart",
            Preset::Vrcosc => "VRCOSC Heartrate",
            Preset::Custom => "Custom",
        }
    }

    /// Default normalisation range, matching each upstream project's defaults.
    pub fn default_range(self) -> (u16, u16) {
        match self {
            Preset::KittyTooth | Preset::Custom => (40, 200),
            // HRtoVRChat_OSC: MinHR = 0, MaxHR = 255
            Preset::HrToVrchat => (0, 255),
            // iron-heart: floatHR = BPM / 255 mapped to -1..1
            Preset::IronHeart => (0, 255),
            // VRCOSC: NormalisedLowerbound = 0, NormalisedUpperbound = 240
            Preset::Vrcosc => (0, 240),
        }
    }
}

/// Values that can be mapped in the custom preset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Metric {
    /// Current (smoothed if enabled) BPM.
    Hr,
    /// Raw, unsmoothed BPM.
    HrRaw,
    /// 0..1 over the target's min/max range.
    Normalized,
    /// -1..1 over the target's min/max range.
    NormalizedSigned,
    /// 0..1 fraction of max heart rate.
    Percent,
    Ones,
    Tens,
    Hundreds,
    Connected,
    BeatToggle,
    BeatPulse,
    Zone,
    /// RMSSD in milliseconds.
    HrvMs,
    /// RMSSD mapped 0..200 ms -> 0..1.
    HrvNormalized,
    /// 0..1.
    Battery,
    SessionMin,
    SessionAvg,
    SessionMax,
    /// Heart rate alert: 0 none, 1 high, 2 low.
    Alert,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    Int,
    Float,
    Bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomMapping {
    /// Full OSC address or a bare parameter name (prefixed with `/avatar/parameters/`).
    pub address: String,
    pub metric: Metric,
    pub kind: ValueKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OscTarget {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: u16,
    pub enabled: bool,
    pub preset: Preset,
    pub custom: Vec<CustomMapping>,
    /// Use the VRChat OSC port discovered through OSCQuery when available.
    pub use_oscquery: bool,
    /// Send chatbox messages to this target (when chatbox output is on).
    pub chatbox: bool,
    /// Normalisation range override; `None` uses the preset default.
    pub range: Option<(u16, u16)>,
}

impl Default for OscTarget {
    fn default() -> Self {
        Self {
            id: "vrchat".into(),
            name: "VRChat".into(),
            host: "127.0.0.1".into(),
            port: 9000,
            enabled: true,
            preset: Preset::KittyTooth,
            custom: Vec::new(),
            use_oscquery: true,
            chatbox: true,
            range: None,
        }
    }
}

impl OscTarget {
    pub fn range(&self) -> (u16, u16) {
        self.range.unwrap_or_else(|| self.preset.default_range())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum DisconnectBehavior {
    /// Send Connected=false and leave the other parameters at their last value.
    #[default]
    HoldLast,
    /// Send Connected=false and zero all values.
    SendZero,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatboxConfig {
    pub enabled: bool,
    /// Tokens: {hr} {heart} {min} {avg} {max} {hrv} {zone} {battery}
    pub template: String,
    /// Seconds between sends; never less than 2.
    pub interval_secs: f64,
    /// Send without the notification sound.
    pub silent: bool,
}

impl Default for ChatboxConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            template: "{hr} bpm {heart}".into(),
            interval_secs: 2.0,
            silent: true,
        }
    }
}

/// What a trigger compares against.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum TriggerWhen {
    /// Heart rate at or above `value` bpm.
    #[default]
    Bpm,
    /// Heart rate zone `value` (1-5) or higher.
    Zone,
}

/// A bool avatar parameter that turns on while the heart rate is high enough (blush, sweat,
/// steam...). It turns off again a few bpm below the threshold so it doesn't flicker, and
/// always turns off when there is no live reading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Trigger {
    pub enabled: bool,
    /// Parameter to set; a bare name gets the `/avatar/parameters/` prefix.
    pub address: String,
    pub when: TriggerWhen,
    /// BPM (30-250) or zone (1-5), depending on `when`.
    pub value: u16,
}

impl Default for Trigger {
    fn default() -> Self {
        Self {
            enabled: true,
            address: "KittyTooth/Blush".into(),
            when: TriggerWhen::Bpm,
            value: 120,
        }
    }
}

pub const MAX_TRIGGERS: usize = 16;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OscConfig {
    pub targets: Vec<OscTarget>,
    /// Keepalive resend interval in ms (0 disables keepalive).
    pub keepalive_ms: u32,
    /// Max messages per second per target (1..=20).
    pub max_rate: u32,
    pub on_disconnect: DisconnectBehavior,
    /// Advertise KittyTooth via OSCQuery/mDNS and discover VRChat's OSC port.
    pub oscquery: bool,
    /// With OSCQuery, send VRChat only the parameters its current avatar has. Until the avatar
    /// is known (or if reading it fails) everything is sent.
    pub avatar_filter: bool,
    /// Bool parameters switched on by heart rate thresholds.
    pub triggers: Vec<Trigger>,
    pub chatbox: ChatboxConfig,
}

impl Default for OscConfig {
    fn default() -> Self {
        Self {
            targets: vec![OscTarget::default()],
            keepalive_ms: 1000,
            max_rate: 20,
            on_disconnect: DisconnectBehavior::HoldLast,
            oscquery: true,
            avatar_filter: true,
            triggers: Vec::new(),
            chatbox: ChatboxConfig::default(),
        }
    }
}

pub const MAX_RATE_CAP: u32 = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Dark,
    Light,
    System,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: Theme,
    /// A preset name ("pink", "peach", "lilac", "sky") or a custom "#rrggbb".
    pub accent: String,
    pub start_minimized: bool,
    /// Closing the main window hides it to the tray instead of quitting.
    pub close_to_tray: bool,
    pub autostart: bool,
    pub mini_always_on_top: bool,
    /// Graph range: "60s", "5m" or "session".
    pub graph_range: String,
    /// Interface motion: "on" (always animate), "reduced", or "system" (follow the OS setting).
    pub motion: String,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: Theme::Dark,
            accent: "pink".into(),
            start_minimized: false,
            close_to_tray: true,
            autostart: false,
            mini_always_on_top: true,
            graph_range: "60s".into(),
            motion: "on".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OverlayConfig {
    pub enabled: bool,
    pub port: u16,
}

impl Default for OverlayConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            port: 9123,
        }
    }
}

/// Optional SteamVR integration: an in-headset BPM overlay and controller buzz on alerts.
/// String fields (not enums) so a bad hand edit falls back to the default instead of making the
/// whole file unreadable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SteamVrConfig {
    pub enabled: bool,
    /// Show the heart rate overlay in the headset.
    pub overlay: bool,
    /// Where the overlay sits: "left_wrist", "right_wrist" or "hud".
    pub attach: String,
    /// "small", "medium" or "large".
    pub size: String,
    /// Watch face on the "outside" (back) or "inside" of the wrist.
    pub wrist_side: String,
    /// How far up the forearm the watch sits: "near" (by the hand), "normal" or "far".
    pub wrist_offset: String,
    /// Overlay opacity in percent (20..=100).
    pub opacity: u32,
    /// Fade a wrist overlay out unless you look at it (alerts always show).
    pub fade: bool,
    /// How close to the centre of view it must be: "narrow", "normal" or "wide".
    pub fade_angle: String,
    /// Buzz the controllers when a heart rate alert fires or reminds.
    pub haptics: bool,
    /// Which controller buzzes: "left", "right" or "both".
    pub haptics_hand: String,
}

impl Default for SteamVrConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            overlay: true,
            attach: "left_wrist".into(),
            size: "medium".into(),
            wrist_side: "outside".into(),
            wrist_offset: "normal".into(),
            opacity: 90,
            fade: true,
            fade_angle: "normal".into(),
            haptics: true,
            haptics_hand: "both".into(),
        }
    }
}

impl SteamVrConfig {
    pub fn sanitize(&mut self) {
        let d = SteamVrConfig::default();
        if !matches!(self.attach.as_str(), "left_wrist" | "right_wrist" | "hud") {
            self.attach = d.attach;
        }
        if !matches!(self.size.as_str(), "small" | "medium" | "large") {
            self.size = d.size;
        }
        if !matches!(self.wrist_side.as_str(), "outside" | "inside") {
            self.wrist_side = d.wrist_side.clone();
        }
        if !matches!(self.wrist_offset.as_str(), "near" | "normal" | "far") {
            self.wrist_offset = d.wrist_offset.clone();
        }
        if !matches!(self.fade_angle.as_str(), "narrow" | "normal" | "wide") {
            self.fade_angle = d.fade_angle;
        }
        if !matches!(self.haptics_hand.as_str(), "left" | "right" | "both") {
            self.haptics_hand = d.haptics_hand;
        }
        self.opacity = self.opacity.clamp(20, 100);
    }
}

/// Optional Discord Rich Presence ("Playing KittyTooth" with your heart rate).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct DiscordConfig {
    pub enabled: bool,
    /// Show the heart rate zone next to the BPM.
    pub show_zone: bool,
    /// Show the sensor's name.
    pub show_device: bool,
    /// A "Get KittyTooth" button linking to the GitHub page.
    pub button: bool,
    /// Overrides the built-in Discord application ID (digits only; empty = built-in).
    pub app_id: String,
}

impl Default for DiscordConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            show_zone: true,
            show_device: true,
            button: true,
            app_id: String::new(),
        }
    }
}

impl DiscordConfig {
    pub fn sanitize(&mut self) {
        self.app_id = self
            .app_id
            .chars()
            .filter(char::is_ascii_digit)
            .take(24)
            .collect();
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct DebugConfig {
    /// Log BLE packet -> OSC send latency for every packet.
    pub log_latency: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateConfig {
    /// Check GitHub for a new version on launch and every 6 hours. Never installs by itself.
    pub auto_check: bool,
}

impl Default for UpdateConfig {
    fn default() -> Self {
        Self { auto_check: true }
    }
}

impl Config {
    /// Clamps every value into its valid range. Returns `self` for chaining.
    pub fn sanitized(mut self) -> Self {
        self.schema_version = CURRENT_SCHEMA_VERSION;
        self.device.stale_timeout_secs = self.device.stale_timeout_secs.clamp(2, 60);
        self.device.device_names = self
            .device
            .device_names
            .into_iter()
            .filter_map(|(k, v)| {
                let id = k.trim().to_string();
                let name: String = v.trim().chars().take(64).collect();
                (!id.is_empty() && !name.is_empty()).then_some((id, name))
            })
            .collect();
        self.zones.sanitize();
        self.alerts.sanitize();
        self.history.sanitize();
        self.osc.max_rate = self.osc.max_rate.clamp(1, MAX_RATE_CAP);
        if self.osc.keepalive_ms != 0 {
            self.osc.keepalive_ms = self.osc.keepalive_ms.clamp(200, 10_000);
        }
        if !self.osc.chatbox.interval_secs.is_finite() || self.osc.chatbox.interval_secs < 2.0 {
            self.osc.chatbox.interval_secs = 2.0;
        }
        self.osc.chatbox.interval_secs = self.osc.chatbox.interval_secs.min(60.0);
        if self.osc.chatbox.template.chars().count() > 144 {
            self.osc.chatbox.template = self.osc.chatbox.template.chars().take(144).collect();
        }
        self.osc.triggers.truncate(MAX_TRIGGERS);
        for t in &mut self.osc.triggers {
            t.address = t.address.trim().to_string();
            t.value = match t.when {
                TriggerWhen::Bpm => t.value.clamp(30, crate::processing::MAX_VALID_BPM),
                TriggerWhen::Zone => t.value.clamp(1, 5),
            };
        }
        let mut seen = std::collections::HashSet::new();
        for (i, t) in self.osc.targets.iter_mut().enumerate() {
            if t.id.trim().is_empty() || !seen.insert(t.id.clone()) {
                t.id = format!("target-{}", i + 1);
                seen.insert(t.id.clone());
            }
            if t.port == 0 {
                t.port = 9000;
            }
            t.host = t.host.trim().to_string();
            if t.host.is_empty() {
                t.host = "127.0.0.1".into();
            }
            if let Some((lo, hi)) = t.range {
                if lo >= hi {
                    t.range = None;
                }
            }
        }
        if !is_hex_color(&self.ui.accent) && !ACCENT_PRESETS.contains(&self.ui.accent.as_str()) {
            self.ui.accent = UiConfig::default().accent;
        }
        if !matches!(self.ui.graph_range.as_str(), "60s" | "5m" | "session") {
            self.ui.graph_range = "60s".into();
        }
        if !matches!(self.ui.motion.as_str(), "on" | "reduced" | "system") {
            self.ui.motion = "on".into();
        }
        self.source.fallback.after_secs = self.source.fallback.after_secs.clamp(2, 120);
        if self.source.osc_input.port < 1024 {
            self.source.osc_input.port = OscInputConfig::default().port;
        }
        self.source.osc_input.address = self.source.osc_input.address.trim().to_string();
        if self.source.osc_input.address.is_empty() {
            self.source.osc_input.address = OscInputConfig::default().address;
        }
        self.source.hyperate.device_id = self.source.hyperate.device_id.trim().chars().take(32).collect();
        if self.overlay.port < 1024 {
            self.overlay.port = OverlayConfig::default().port;
        }
        self.steamvr.sanitize();
        self.discord.sanitize();
        self
    }
}

/// Named accent presets (colors defined in the UI's tokens.css).
pub const ACCENT_PRESETS: [&str; 4] = ["pink", "peach", "lilac", "sky"];

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

/// Migrates a raw JSON config of any known version to the current schema.
/// Returns the migrated value and the version it started from.
pub fn migrate(mut v: Value) -> KtResult<(Value, u32)> {
    if !v.is_object() {
        return Err(KtError::Config("config root is not an object".into()));
    }
    let from = v
        .get("schema_version")
        .and_then(Value::as_u64)
        .map(|n| n as u32)
        .unwrap_or(1);
    let mut ver = from;
    while ver < CURRENT_SCHEMA_VERSION {
        v = match ver {
            1 => migrate_v1_to_v2(v),
            2 => migrate_v2_to_v3(v),
            _ => return Err(KtError::Config(format!("unknown schema version {ver}"))),
        };
        ver += 1;
    }
    // Newer than us (downgrade): keep known fields, defaults fill the rest.
    if let Some(o) = v.as_object_mut() {
        o.insert("schema_version".into(), json!(CURRENT_SCHEMA_VERSION));
    }
    Ok((v, from))
}

/// v1 (0.x prototype) was a flat object with a single OSC target.
fn migrate_v1_to_v2(v: Value) -> Value {
    let s = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
    let n = |k: &str| v.get(k).and_then(Value::as_u64);
    let b = |k: &str| v.get(k).and_then(Value::as_bool);
    let preset = match s("preset").as_deref() {
        Some("hrtovrchat") | Some("hr_to_vrchat") => "hr_to_vrchat",
        Some("vrcosc") => "vrcosc",
        _ => "kitty_tooth",
    };
    let last_device = s("last_device").map(
        |id| json!({ "id": id, "name": s("last_device_name").unwrap_or_else(|| "Heart rate sensor".into()) }),
    );
    json!({
        "schema_version": 2,
        "device": {
            "last_device": last_device,
            "auto_connect": b("auto_connect").unwrap_or(true),
            "stale_timeout_secs": n("stale_timeout").unwrap_or(5),
        },
        "processing": { "smoothing": s("smoothing").unwrap_or_else(|| "off".into()) },
        "osc": {
            "targets": [{
                "id": "vrchat",
                "name": "VRChat",
                "host": s("osc_host").unwrap_or_else(|| "127.0.0.1".into()),
                "port": n("osc_port").unwrap_or(9000),
                "enabled": true,
                "preset": preset,
            }]
        },
        "ui": { "theme": s("theme").unwrap_or_else(|| "dark".into()) }
    })
}

/// v3 adds `source`. A remembered demo device means the demo source was in use.
fn migrate_v2_to_v3(mut v: Value) -> Value {
    let demo = v
        .pointer("/device/last_device/id")
        .and_then(Value::as_str)
        .is_some_and(|id| id.starts_with(crate::sensor::DEMO_PREFIX));
    if let Some(o) = v.as_object_mut() {
        o.entry("source")
            .or_insert_with(|| json!({ "active": if demo { "demo" } else { "ble" } }));
        o.insert("schema_version".into(), json!(3));
    }
    v
}

/// Outcome of loading the config file.
#[derive(Debug, Clone)]
pub struct LoadReport {
    pub config: Config,
    /// Version the file was migrated from (if a migration happened).
    pub migrated_from: Option<u32>,
    /// Set when the file was unreadable and defaults were used (a backup is kept).
    pub recovered: Option<KtError>,
}

/// Loads and saves the config file atomically.
#[derive(Debug, Clone)]
pub struct ConfigStore {
    dir: PathBuf,
}

impl ConfigStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    pub fn path(&self) -> PathBuf {
        self.dir.join(CONFIG_FILE)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Parses a config from JSON text, migrating as needed.
    pub fn parse(text: &str) -> KtResult<(Config, u32)> {
        let raw: Value = serde_json::from_str(text)?;
        let (migrated, from) = migrate(raw)?;
        let cfg: Config = serde_json::from_value(migrated)?;
        Ok((cfg.sanitized(), from))
    }

    /// Loads the config. Never fails: a missing file yields defaults, a corrupt file is
    /// backed up and replaced by defaults (reported in [`LoadReport::recovered`]).
    pub fn load(&self) -> LoadReport {
        let path = self.path();
        let text = match fs::read_to_string(&path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return LoadReport {
                    config: Config::default(),
                    migrated_from: None,
                    recovered: None,
                }
            }
            Err(e) => {
                return LoadReport {
                    config: Config::default(),
                    migrated_from: None,
                    recovered: Some(e.into()),
                }
            }
        };
        match Self::parse(&text) {
            Ok((config, from)) => {
                let migrated_from = (from != CURRENT_SCHEMA_VERSION).then_some(from);
                if let Some(v) = migrated_from {
                    let _ = fs::write(self.dir.join(format!("config.v{v}.bak.json")), &text);
                    let _ = self.save(&config);
                }
                LoadReport {
                    config,
                    migrated_from,
                    recovered: None,
                }
            }
            Err(e) => {
                let backup = self.dir.join(format!(
                    "config.corrupt-{}.json",
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0)
                ));
                let _ = fs::write(backup, &text);
                LoadReport {
                    config: Config::default(),
                    migrated_from: None,
                    recovered: Some(e),
                }
            }
        }
    }

    /// Atomically writes the config (temp file + rename).
    pub fn save(&self, cfg: &Config) -> KtResult<()> {
        fs::create_dir_all(&self.dir)?;
        let text = serde_json::to_string_pretty(cfg)?;
        let tmp = self.dir.join(format!("{CONFIG_FILE}.tmp"));
        fs::write(&tmp, text)?;
        fs::rename(&tmp, self.path())?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "kittytooth-test-{name}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn default_roundtrip() {
        let c = Config::default();
        let s = serde_json::to_string(&c).unwrap();
        let (back, from) = ConfigStore::parse(&s).unwrap();
        assert_eq!(from, CURRENT_SCHEMA_VERSION);
        assert_eq!(back, c);
    }

    #[test]
    fn defaults_are_vrchat() {
        let c = Config::default();
        assert_eq!(c.osc.targets.len(), 1);
        assert_eq!(c.osc.targets[0].host, "127.0.0.1");
        assert_eq!(c.osc.targets[0].port, 9000);
        assert_eq!(c.osc.keepalive_ms, 1000);
        assert_eq!(c.osc.max_rate, 20);
        assert_eq!(c.device.stale_timeout_secs, 5);
        assert_eq!(c.ui.theme, Theme::Dark);
        assert!(c.updates.auto_check);
    }

    #[test]
    fn update_check_defaults_on_for_older_files() {
        let (c, _) = ConfigStore::parse(r#"{"schema_version":3,"ui":{"theme":"light"}}"#).unwrap();
        assert!(c.updates.auto_check);
        let (c, _) = ConfigStore::parse(r#"{"schema_version":3,"updates":{"auto_check":false}}"#).unwrap();
        assert!(!c.updates.auto_check);
    }

    #[test]
    fn missing_fields_get_defaults() {
        let (c, _) = ConfigStore::parse(r#"{"schema_version":2,"device":{"auto_connect":false}}"#).unwrap();
        assert!(!c.device.auto_connect);
        assert_eq!(c.device.stale_timeout_secs, 5);
        assert_eq!(c.osc.targets[0].port, 9000);
    }

    #[test]
    fn unknown_fields_ignored() {
        let (c, _) = ConfigStore::parse(r#"{"schema_version":2,"future_thing":{"x":1}}"#).unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn migrates_v1() {
        let v1 = r#"{
            "osc_host": "192.168.1.20", "osc_port": 9001, "preset": "hrtovrchat",
            "smoothing": "light", "last_device": "AA:BB:CC:DD:EE:FF",
            "last_device_name": "Polar H10 1234", "stale_timeout": 8, "theme": "light"
        }"#;
        let (c, from) = ConfigStore::parse(v1).unwrap();
        assert_eq!(from, 1);
        assert_eq!(c.schema_version, CURRENT_SCHEMA_VERSION);
        assert_eq!(c.osc.targets.len(), 1);
        assert_eq!(c.osc.targets[0].host, "192.168.1.20");
        assert_eq!(c.osc.targets[0].port, 9001);
        assert_eq!(c.osc.targets[0].preset, Preset::HrToVrchat);
        assert_eq!(c.processing.smoothing, Smoothing::Light);
        assert_eq!(c.device.stale_timeout_secs, 8);
        assert_eq!(c.ui.theme, Theme::Light);
        assert_eq!(
            c.device.last_device,
            Some(RememberedDevice {
                id: "AA:BB:CC:DD:EE:FF".into(),
                name: "Polar H10 1234".into()
            })
        );
    }

    #[test]
    fn newer_version_loads_known_fields() {
        let (c, from) =
            ConfigStore::parse(r#"{"schema_version":99,"device":{"stale_timeout_secs":9}}"#).unwrap();
        assert_eq!(from, 99);
        assert_eq!(c.device.stale_timeout_secs, 9);
        assert_eq!(c.schema_version, CURRENT_SCHEMA_VERSION);
    }

    #[test]
    fn sanitize_clamps() {
        let mut c = Config::default();
        c.device.stale_timeout_secs = 0;
        c.osc.max_rate = 500;
        c.osc.keepalive_ms = 5;
        c.osc.chatbox.interval_secs = 0.5;
        c.ui.accent = "pink".into();
        c.osc.targets.push(OscTarget {
            port: 0,
            host: "  ".into(),
            range: Some((200, 100)),
            ..OscTarget::default()
        });
        let c = c.sanitized();
        assert_eq!(c.device.stale_timeout_secs, 2);
        assert_eq!(c.osc.max_rate, 20);
        assert_eq!(c.osc.keepalive_ms, 200);
        assert_eq!(c.osc.chatbox.interval_secs, 2.0);
        assert_eq!(c.ui.accent, "pink");
        assert_eq!(c.osc.targets[1].port, 9000);
        assert_eq!(c.osc.targets[1].host, "127.0.0.1");
        assert_eq!(c.osc.targets[1].range, None);
        assert_ne!(c.osc.targets[0].id, c.osc.targets[1].id, "duplicate ids fixed");
    }

    #[test]
    fn keepalive_zero_means_disabled() {
        let mut c = Config::default();
        c.osc.keepalive_ms = 0;
        assert_eq!(c.sanitized().osc.keepalive_ms, 0);
    }

    #[test]
    fn store_save_load_and_missing_file() {
        let d = tmpdir("store");
        let store = ConfigStore::new(&d);
        let r = store.load();
        assert!(r.recovered.is_none());
        assert_eq!(r.config, Config::default());
        let mut c = Config::default();
        c.zones.age = Some(30);
        store.save(&c).unwrap();
        assert_eq!(store.load().config, c);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn store_recovers_from_corrupt_file() {
        let d = tmpdir("corrupt");
        let store = ConfigStore::new(&d);
        fs::write(store.path(), "{ not json").unwrap();
        let r = store.load();
        assert!(r.recovered.is_some());
        assert_eq!(r.config, Config::default());
        let backups = fs::read_dir(&d)
            .unwrap()
            .filter(|e| {
                e.as_ref()
                    .unwrap()
                    .file_name()
                    .to_string_lossy()
                    .starts_with("config.corrupt-")
            })
            .count();
        assert_eq!(backups, 1);
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn store_migrates_on_disk_with_backup() {
        let d = tmpdir("migrate");
        let store = ConfigStore::new(&d);
        fs::write(store.path(), r#"{"osc_port": 9002}"#).unwrap();
        let r = store.load();
        assert_eq!(r.migrated_from, Some(1));
        assert_eq!(r.config.osc.targets[0].port, 9002);
        assert!(d.join("config.v1.bak.json").exists());
        let on_disk: Value = serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
        assert_eq!(on_disk["schema_version"], CURRENT_SCHEMA_VERSION);
        assert_eq!(on_disk["source"]["active"], "ble");
        fs::remove_dir_all(d).ok();
    }

    #[test]
    fn migrates_v2_source() {
        let (c, from) = ConfigStore::parse(
            r#"{"schema_version":2,"device":{"last_device":{"id":"demo:strap","name":"Demo"}}}"#,
        )
        .unwrap();
        assert_eq!(from, 2);
        assert_eq!(c.source.active, SourceKind::Demo);
        let (c, _) = ConfigStore::parse(
            r#"{"schema_version":2,"device":{"last_device":{"id":"AA:BB","name":"H10"}}}"#,
        )
        .unwrap();
        assert_eq!(c.source.active, SourceKind::Ble);
        assert_eq!(c.source.osc_input.port, 9010);
        assert!(!c.source.fallback.enabled);
    }

    #[test]
    fn source_sanitize() {
        let mut c = Config::default();
        c.source.fallback.after_secs = 0;
        c.source.osc_input.port = 80;
        c.source.osc_input.address = "  ".into();
        c.source.hyperate.device_id = "  abc  ".into();
        let c = c.sanitized();
        assert_eq!(c.source.fallback.after_secs, 2);
        assert_eq!(c.source.osc_input.port, 9010);
        assert_eq!(c.source.osc_input.address, "/avatar/parameters/HR");
        assert_eq!(c.source.hyperate.device_id, "abc");
    }

    #[test]
    fn discord_defaults_and_sanitize() {
        let c = Config::default();
        assert!(!c.discord.enabled, "Rich Presence is opt-in");
        assert!(c.discord.button && c.discord.show_zone);
        let (c, _) =
            ConfigStore::parse(r#"{"schema_version":3,"discord":{"enabled":true,"app_id":" 12-34 x"}}"#)
                .unwrap();
        assert!(c.discord.enabled);
        assert_eq!(c.discord.app_id, "1234");
    }

    #[test]
    fn steamvr_defaults_and_sanitize() {
        let c = Config::default();
        assert!(!c.steamvr.enabled, "SteamVR is opt-in");
        assert_eq!(c.steamvr.attach, "left_wrist");
        let (c, _) = ConfigStore::parse(
            r#"{"schema_version":3,"steamvr":{"enabled":true,"attach":"forehead","size":"huge","opacity":3,"haptics_hand":"feet","fade_angle":"sideways"}}"#,
        )
        .unwrap();
        assert!(c.steamvr.enabled);
        assert_eq!(c.steamvr.attach, "left_wrist");
        assert_eq!(c.steamvr.size, "medium");
        assert_eq!(c.steamvr.opacity, 20);
        assert_eq!(c.steamvr.haptics_hand, "both");
        assert_eq!(c.steamvr.fade_angle, "normal");
        assert_eq!(
            (c.steamvr.wrist_side.as_str(), c.steamvr.wrist_offset.as_str()),
            ("outside", "normal")
        );
        assert!(c.steamvr.fade, "fade defaults on");
        assert!(
            c.steamvr.overlay && c.steamvr.haptics,
            "missing fields default on"
        );
        let (c, _) =
            ConfigStore::parse(r#"{"schema_version":3,"steamvr":{"attach":"hud","opacity":900}}"#).unwrap();
        assert_eq!(c.steamvr.attach, "hud");
        assert_eq!(c.steamvr.opacity, 100);
    }

    #[test]
    fn triggers_and_avatar_filter() {
        let c = Config::default();
        assert!(
            c.osc.avatar_filter,
            "send only the avatar's parameters when it is known"
        );
        assert!(c.osc.triggers.is_empty(), "no triggers until the user adds one");
        let (c, _) = ConfigStore::parse(
            r#"{"schema_version":3,"osc":{"avatar_filter":false,"triggers":[
                {"address":" Sweat ","when":"zone","value":9},
                {"address":"Blush","value":5},
                {"when":"bpm","value":999}
            ]}}"#,
        )
        .unwrap();
        assert!(!c.osc.avatar_filter);
        let t = &c.osc.triggers;
        assert_eq!(
            (t[0].address.as_str(), t[0].when, t[0].value),
            ("Sweat", TriggerWhen::Zone, 5)
        );
        assert_eq!((t[1].when, t[1].value), (TriggerWhen::Bpm, 30));
        assert_eq!((t[2].address.as_str(), t[2].value), ("KittyTooth/Blush", 250));
        assert!(t.iter().all(|t| t.enabled), "missing fields default on");
        let mut c = Config::default();
        c.osc.triggers = vec![Trigger::default(); 40];
        assert_eq!(c.sanitized().osc.triggers.len(), MAX_TRIGGERS);
    }

    #[test]
    fn non_object_rejected() {
        assert!(ConfigStore::parse("[1,2]").is_err());
    }

    #[test]
    fn preset_ranges() {
        assert_eq!(Preset::HrToVrchat.default_range(), (0, 255));
        assert_eq!(Preset::IronHeart.default_range(), (0, 255));
        assert_eq!(Preset::Vrcosc.default_range(), (0, 240));
        let t = OscTarget {
            range: Some((50, 150)),
            ..Default::default()
        };
        assert_eq!(t.range(), (50, 150));
    }
}
