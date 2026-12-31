//! Parameter presets: maps live [`Metrics`] to OSC addresses and typed values.
//!
//! Names are verified against upstream sources (see DECISIONS.md for commits):
//! * HRtoVRChat_OSC — `HRtoVRChat_OSC/ParamsManager.cs`, `ConfigManager.cs`
//! * VRCOSC — `VRCOSC.App/SDK/Modules/Heartrate/HeartrateModule.cs`

use std::collections::BTreeMap;

use serde::Serialize;

use crate::config::{CustomMapping, Metric, OscTarget, Preset, ValueKind};
use crate::osc::{parse_address_pattern, AddressPattern, OscValue, AVATAR_PREFIX};
use crate::processing::{normalize, split_digits};

/// RMSSD (ms) that maps to 1.0 in normalised HRV parameters.
pub const HRV_FULL_SCALE_MS: f64 = 200.0;

/// A snapshot of every value a preset may send.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Metrics {
    pub connected: bool,
    /// Current BPM (smoothed if smoothing is on), rounded.
    pub hr: u16,
    /// Raw BPM.
    pub hr_raw: u16,
    /// Max heart rate used for zones/percent.
    pub max_hr: u16,
    pub zone: u8,
    pub hrv_ms: Option<f64>,
    /// Battery percent 0..=100.
    pub battery: Option<u8>,
    pub beat_toggle: bool,
    pub beat_pulse: bool,
    pub session_min: Option<u16>,
    pub session_avg: Option<f64>,
    pub session_max: Option<u16>,
    /// Rolling 10 s average (VRCOSC "Average").
    pub avg_10s: Option<f64>,
    /// RR interval rose / fell by more than iron-heart's 50 ms threshold on the last beat.
    pub twitch_up: bool,
    pub twitch_down: bool,
    /// Heart rate alert showing: 0 none, 1 high, 2 low.
    pub alert: u8,
}

impl Metrics {
    /// The zeroed metrics sent on disconnect in "send 0" mode.
    pub fn zeroed(&self) -> Metrics {
        Metrics {
            connected: false,
            max_hr: self.max_hr,
            ..Default::default()
        }
    }
}

/// What a message represents; drives priority and disconnect behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Beat toggles/pulses: highest priority, timing-sensitive.
    Beat,
    /// Connected / enabled flags.
    Connection,
    /// Heart rate triggers: turned off (not held) on disconnect, like the connection flags.
    Trigger,
    /// Everything else.
    Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ParamMsg {
    pub address: String,
    pub value: OscValue,
    pub role: Role,
}

fn p(prefix: &str, name: &str, value: OscValue, role: Role) -> ParamMsg {
    ParamMsg {
        address: format!("{prefix}{name}"),
        value,
        role,
    }
}

fn int(v: impl Into<i64>) -> OscValue {
    OscValue::Int(v.into().clamp(i32::MIN as i64, i32::MAX as i64) as i32)
}

fn float(v: f64) -> OscValue {
    OscValue::Float(v as f32)
}

/// HRV mapped to 0..1 (0..200 ms).
pub fn hrv_normalized(hrv_ms: Option<f64>) -> f64 {
    hrv_ms.map_or(0.0, |v| (v / HRV_FULL_SCALE_MS).clamp(0.0, 1.0))
}

/// Builds every message for `target`'s preset from `m`.
pub fn messages(target: &OscTarget, m: &Metrics) -> Vec<ParamMsg> {
    messages_with_avatar(target, m, None)
}

/// Detects an avatar's profile only when its parameters contain an unambiguous profile
/// signature. Shared parameters such as `HR` and `isHRConnected` do not identify a profile.
pub fn avatar_profile(params: &BTreeMap<String, ValueKind>) -> Option<Preset> {
    let kittytooth = params
        .keys()
        .any(|p| p.starts_with("/avatar/parameters/KittyTooth/"));
    let vrcosc = params
        .keys()
        .any(|p| p.starts_with("/avatar/parameters/VRCOSC/Heartrate/"));
    let hrtovrchat = params.keys().any(|p| {
        matches!(
            p.as_str(),
            "/avatar/parameters/onesHR"
                | "/avatar/parameters/tensHR"
                | "/avatar/parameters/hundredsHR"
                | "/avatar/parameters/HRPercent"
                | "/avatar/parameters/FullHRPercent"
                | "/avatar/parameters/isHRActive"
        )
    });
    let iron_heart = params.keys().any(|p| {
        matches!(
            p.as_str(),
            "/avatar/parameters/isHRReconnecting"
                | "/avatar/parameters/floatHR"
                | "/avatar/parameters/HRTwitchUp"
                | "/avatar/parameters/HRTwitchDown"
                | "/avatar/parameters/HRActivity"
                | "/avatar/parameters/HRBattery"
                | "/avatar/parameters/HRBatteryFloat"
        )
    });
    match (kittytooth, vrcosc, hrtovrchat, iron_heart) {
        (true, false, false, false) => Some(Preset::KittyTooth),
        (false, true, false, false) => Some(Preset::Vrcosc),
        (false, false, true, false) => Some(Preset::HrToVrchat),
        (false, false, false, true) => Some(Preset::IronHeart),
        _ => None,
    }
}

/// Builds every message for `target`'s preset from `m`, expanding any custom glob/regex
/// patterns against `avatar` parameters whose type matches the mapping's `kind`.
pub fn messages_with_avatar(
    target: &OscTarget,
    m: &Metrics,
    avatar: Option<&BTreeMap<String, ValueKind>>,
) -> Vec<ParamMsg> {
    let (lo, hi) = target.range();
    let norm = normalize(m.hr as f64, lo as f64, hi as f64);
    match target.preset {
        Preset::KittyTooth => kittytooth(m, norm),
        Preset::HrToVrchat => hrtovrchat(m, norm),
        Preset::IronHeart => iron_heart(m, norm),
        Preset::Vrcosc => vrcosc(m, norm),
        Preset::Custom => custom(&target.custom, m, norm, avatar),
    }
}

/// Native preset under `/avatar/parameters/KittyTooth/`.
fn kittytooth(m: &Metrics, norm: f64) -> Vec<ParamMsg> {
    let pre = format!("{AVATAR_PREFIX}KittyTooth/");
    let (ones, tens, hundreds) = split_digits(m.hr);
    let percent = if m.max_hr > 0 {
        (m.hr as f64 / m.max_hr as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mut v = vec![
        p(&pre, "Connected", OscValue::Bool(m.connected), Role::Connection),
        p(&pre, "HR", int(m.hr), Role::Value),
        p(&pre, "Normalized", float(norm), Role::Value),
        p(&pre, "Percent", float(percent), Role::Value),
        p(&pre, "Ones", int(ones), Role::Value),
        p(&pre, "Tens", int(tens), Role::Value),
        p(&pre, "Hundreds", int(hundreds), Role::Value),
        p(&pre, "Zone", int(m.zone), Role::Value),
        p(&pre, "HRV", float(hrv_normalized(m.hrv_ms)), Role::Value),
        p(&pre, "Beat", OscValue::Bool(m.beat_toggle), Role::Beat),
        p(&pre, "BeatPulse", OscValue::Bool(m.beat_pulse), Role::Beat),
        p(&pre, "Alert", int(m.alert), Role::Value),
    ];
    if let Some(b) = m.battery {
        v.push(p(&pre, "Battery", float(b as f64 / 100.0), Role::Value));
    }
    v
}

/// HRtoVRChat_OSC compatible parameters (root of `/avatar/parameters/`).
fn hrtovrchat(m: &Metrics, norm: f64) -> Vec<ParamMsg> {
    let pre = AVATAR_PREFIX;
    let (ones, tens, hundreds) = split_digits(m.hr);
    vec![
        p(
            pre,
            "isHRConnected",
            OscValue::Bool(m.connected),
            Role::Connection,
        ),
        p(pre, "isHRActive", OscValue::Bool(m.connected), Role::Connection),
        // Upstream clamps HR to 0..255.
        p(pre, "HR", int(m.hr.min(255)), Role::Value),
        p(pre, "onesHR", int(ones), Role::Value),
        p(pre, "tensHR", int(tens), Role::Value),
        p(pre, "hundredsHR", int(hundreds), Role::Value),
        p(pre, "HRPercent", float(norm), Role::Value),
        p(pre, "FullHRPercent", float(2.0 * norm - 1.0), Role::Value),
        // Upstream isHRBeat: true for ~100 ms on each beat.
        p(pre, "isHRBeat", OscValue::Bool(m.beat_pulse), Role::Beat),
        p(pre, "HeartBeatToggle", OscValue::Bool(m.beat_toggle), Role::Beat),
    ]
}

/// iron-heart compatible parameters (root of `/avatar/parameters/`).
///
/// Matches iron-heart's default `[osc.addresses]`: `HR` (int 0-255), `floatHR`
/// (BPM/255 mapped to -1..1 unless *only positive* is set upstream), the connection and
/// battery flags, per-beat toggles/pulses, and RR twitch flags. `RRInterval` is deliberately
/// not sent: upstream marks it local-debugging only and it exceeds VRChat's 0-255 Int range.
fn iron_heart(m: &Metrics, _norm: f64) -> Vec<ParamMsg> {
    let pre = AVATAR_PREFIX;
    // Upstream clamps HR to 0..255 and always divides by 255, even if the target's
    // normalise range is overridden.
    let hr = m.hr.min(255);
    let mut v = vec![
        p(
            pre,
            "isHRConnected",
            OscValue::Bool(m.connected),
            Role::Connection,
        ),
        // KittyTooth never hides a disconnection (iron-heart's hide_disconnections option).
        p(pre, "isHRReconnecting", OscValue::Bool(false), Role::Connection),
        p(pre, "HR", int(hr), Role::Value),
        // Upstream default `only_positive_float_bpm = false`, i.e. -1..1 over 0-255.
        p(pre, "floatHR", float(hr as f64 / 255.0 * 2.0 - 1.0), Role::Value),
        p(pre, "isHRBeat", OscValue::Bool(m.beat_pulse), Role::Beat),
        p(pre, "HeartBeatToggle", OscValue::Bool(m.beat_toggle), Role::Beat),
        p(pre, "HRTwitchUp", OscValue::Bool(m.twitch_up), Role::Beat),
        p(pre, "HRTwitchDown", OscValue::Bool(m.twitch_down), Role::Beat),
        // Activities are off by default upstream; the index is 0 until one is selected.
        p(pre, "HRActivity", int(0), Role::Value),
    ];
    if let Some(b) = m.battery {
        v.push(p(pre, "HRBattery", int(b), Role::Value));
        v.push(p(pre, "HRBatteryFloat", float(b as f64 / 100.0), Role::Value));
    }
    v
}

/// VRCOSC Heartrate module compatible parameters under `/avatar/parameters/VRCOSC/Heartrate/`.
fn vrcosc(m: &Metrics, norm: f64) -> Vec<ParamMsg> {
    let pre = format!("{AVATAR_PREFIX}VRCOSC/Heartrate/");
    let (ones, tens, hundreds) = split_digits(m.hr);
    vec![
        p(&pre, "Enabled", OscValue::Bool(m.connected), Role::Connection),
        p(&pre, "Connected", OscValue::Bool(m.connected), Role::Connection),
        p(&pre, "Value", int(m.hr), Role::Value),
        p(&pre, "Normalised", float(norm), Role::Value),
        p(
            &pre,
            "Average",
            int(m.avg_10s.map_or(m.hr as i64, |a| a.round() as i64)),
            Role::Value,
        ),
        // Upstream legacy digit parameters are floats: digit / 10.
        p(&pre, "Units", float(ones as f64 / 10.0), Role::Value),
        p(&pre, "Tens", float(tens as f64 / 10.0), Role::Value),
        p(&pre, "Hundreds", float(hundreds as f64 / 10.0), Role::Value),
        // Upstream default BeatMode is toggle.
        p(&pre, "Beat", OscValue::Bool(m.beat_toggle), Role::Beat),
    ]
}

/// Raw numeric value of a metric.
pub fn metric_value(metric: Metric, m: &Metrics, norm: f64) -> f64 {
    let (ones, tens, hundreds) = split_digits(m.hr);
    let b = |v: bool| if v { 1.0 } else { 0.0 };
    match metric {
        Metric::Hr => m.hr as f64,
        Metric::HrRaw => m.hr_raw as f64,
        Metric::Normalized => norm,
        Metric::NormalizedSigned => 2.0 * norm - 1.0,
        Metric::Percent => {
            if m.max_hr > 0 {
                (m.hr as f64 / m.max_hr as f64).clamp(0.0, 1.0)
            } else {
                0.0
            }
        }
        Metric::Ones => ones as f64,
        Metric::Tens => tens as f64,
        Metric::Hundreds => hundreds as f64,
        Metric::Connected => b(m.connected),
        Metric::BeatToggle => b(m.beat_toggle),
        Metric::BeatPulse => b(m.beat_pulse),
        Metric::Zone => m.zone as f64,
        Metric::HrvMs => m.hrv_ms.unwrap_or(0.0),
        Metric::HrvNormalized => hrv_normalized(m.hrv_ms),
        Metric::Battery => m.battery.map_or(0.0, |v| v as f64 / 100.0),
        Metric::SessionMin => m.session_min.unwrap_or(0) as f64,
        Metric::SessionAvg => m.session_avg.unwrap_or(0.0),
        Metric::SessionMax => m.session_max.unwrap_or(0) as f64,
        Metric::Alert => m.alert as f64,
    }
}

/// Converts a metric value to the chosen OSC type. Bools are true when the value >= 0.5.
pub fn convert(v: f64, kind: ValueKind) -> OscValue {
    match kind {
        ValueKind::Int => int(v.round() as i64),
        ValueKind::Float => float(v),
        ValueKind::Bool => OscValue::Bool(v >= 0.5),
    }
}

fn metric_role(metric: Metric) -> Role {
    match metric {
        Metric::Connected => Role::Connection,
        Metric::BeatToggle | Metric::BeatPulse => Role::Beat,
        _ => Role::Value,
    }
}

/// User-defined mappings. Invalid addresses are skipped (they are validated on save).
/// Pattern mappings expand to every avatar parameter matching both the pattern and `kind`.
fn custom(
    maps: &[CustomMapping],
    m: &Metrics,
    norm: f64,
    avatar: Option<&BTreeMap<String, ValueKind>>,
) -> Vec<ParamMsg> {
    let mut out = Vec::new();
    for c in maps {
        let Ok(pat) = parse_address_pattern(&c.address) else {
            continue;
        };
        let value = convert(metric_value(c.metric, m, norm), c.kind);
        let role = metric_role(c.metric);
        match pat {
            AddressPattern::Exact(address) => out.push(ParamMsg { address, value, role }),
            AddressPattern::Pattern { .. } => {
                let Some(params) = avatar else {
                    continue;
                };
                for (addr, &param_kind) in params {
                    if param_kind == c.kind && pat.matches(addr) {
                        out.push(ParamMsg {
                            address: addr.clone(),
                            value,
                            role,
                        });
                    }
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn metrics() -> Metrics {
        Metrics {
            connected: true,
            hr: 128,
            hr_raw: 130,
            max_hr: 190,
            zone: 3,
            hrv_ms: Some(50.0),
            battery: Some(80),
            beat_toggle: true,
            beat_pulse: false,
            session_min: Some(60),
            session_avg: Some(95.4),
            session_max: Some(150),
            avg_10s: Some(126.6),
            twitch_up: true,
            twitch_down: false,
            alert: 1,
        }
    }

    fn target(preset: Preset) -> OscTarget {
        OscTarget {
            preset,
            ..Default::default()
        }
    }

    fn get<'a>(v: &'a [ParamMsg], addr: &str) -> &'a ParamMsg {
        v.iter()
            .find(|m| m.address == addr)
            .unwrap_or_else(|| panic!("missing {addr}"))
    }

    #[test]
    fn kittytooth_addresses_and_types() {
        let v = messages(&target(Preset::KittyTooth), &metrics());
        let k = |n: &str| get(&v, &format!("/avatar/parameters/KittyTooth/{n}")).value;
        assert_eq!(k("HR"), OscValue::Int(128));
        assert_eq!(k("Normalized"), OscValue::Float(0.55)); // (128-40)/160
        assert_eq!(k("Percent"), OscValue::Float((128.0f64 / 190.0) as f32));
        assert_eq!(k("Ones"), OscValue::Int(8));
        assert_eq!(k("Tens"), OscValue::Int(2));
        assert_eq!(k("Hundreds"), OscValue::Int(1));
        assert_eq!(k("Connected"), OscValue::Bool(true));
        assert_eq!(k("Beat"), OscValue::Bool(true));
        assert_eq!(k("BeatPulse"), OscValue::Bool(false));
        assert_eq!(k("Zone"), OscValue::Int(3));
        assert_eq!(k("HRV"), OscValue::Float(0.25));
        assert_eq!(k("Battery"), OscValue::Float(0.8));
        assert_eq!(k("Alert"), OscValue::Int(1));
        assert_eq!(v.len(), 13);
    }

    #[test]
    fn kittytooth_omits_unknown_battery() {
        let mut m = metrics();
        m.battery = None;
        let v = messages(&target(Preset::KittyTooth), &m);
        assert!(v.iter().all(|x| !x.address.ends_with("/Battery")));
    }

    #[test]
    fn hrtovrchat_addresses_and_types() {
        let v = messages(&target(Preset::HrToVrchat), &metrics());
        let k = |n: &str| get(&v, &format!("/avatar/parameters/{n}")).value;
        assert_eq!(k("HR"), OscValue::Int(128));
        assert_eq!(k("onesHR"), OscValue::Int(8));
        assert_eq!(k("tensHR"), OscValue::Int(2));
        assert_eq!(k("hundredsHR"), OscValue::Int(1));
        assert_eq!(k("isHRConnected"), OscValue::Bool(true));
        assert_eq!(k("isHRActive"), OscValue::Bool(true));
        assert_eq!(k("isHRBeat"), OscValue::Bool(false));
        assert_eq!(k("HeartBeatToggle"), OscValue::Bool(true));
        let pct = 128.0f64 / 255.0;
        assert_eq!(k("HRPercent"), OscValue::Float(pct as f32));
        assert_eq!(k("FullHRPercent"), OscValue::Float((2.0 * pct - 1.0) as f32));
        assert_eq!(v.len(), 10);
    }

    #[test]
    fn hrtovrchat_clamps_hr_to_255() {
        let mut m = metrics();
        m.hr = 300;
        let v = messages(&target(Preset::HrToVrchat), &m);
        assert_eq!(get(&v, "/avatar/parameters/HR").value, OscValue::Int(255));
    }

    #[test]
    fn iron_heart_addresses_and_types() {
        let v = messages(&target(Preset::IronHeart), &metrics());
        let k = |n: &str| get(&v, &format!("/avatar/parameters/{n}")).value;
        let norm = 128.0f64 / 255.0;
        assert_eq!(k("isHRConnected"), OscValue::Bool(true));
        assert_eq!(k("isHRReconnecting"), OscValue::Bool(false));
        assert_eq!(k("HR"), OscValue::Int(128));
        assert_eq!(k("floatHR"), OscValue::Float((2.0 * norm - 1.0) as f32));
        assert_eq!(k("isHRBeat"), OscValue::Bool(false));
        assert_eq!(k("HeartBeatToggle"), OscValue::Bool(true));
        assert_eq!(k("HRTwitchUp"), OscValue::Bool(true));
        assert_eq!(k("HRTwitchDown"), OscValue::Bool(false));
        assert_eq!(k("HRActivity"), OscValue::Int(0));
        assert_eq!(k("HRBattery"), OscValue::Int(80));
        assert_eq!(k("HRBatteryFloat"), OscValue::Float(0.8));
        // RRInterval is local-debugging only and intentionally omitted.
        assert!(v.iter().all(|m| !m.address.ends_with("/RRInterval")));
        assert_eq!(v.len(), 11);
    }

    #[test]
    fn iron_heart_omits_unknown_battery() {
        let mut m = metrics();
        m.battery = None;
        let v = messages(&target(Preset::IronHeart), &m);
        assert!(v.iter().all(|x| !x.address.ends_with("HRBattery")));
        assert!(v.iter().all(|x| !x.address.ends_with("HRBatteryFloat")));
    }

    #[test]
    fn iron_heart_clamps_hr_to_255() {
        let mut m = metrics();
        m.hr = 300;
        let v = messages(&target(Preset::IronHeart), &m);
        assert_eq!(get(&v, "/avatar/parameters/HR").value, OscValue::Int(255));
        assert_eq!(get(&v, "/avatar/parameters/floatHR").value, OscValue::Float(1.0));
    }

    #[test]
    fn iron_heart_float_hr_always_divides_by_255() {
        let mut t = target(Preset::IronHeart);
        t.range = Some((40, 200));
        let v = messages(&t, &metrics());
        assert_eq!(
            get(&v, "/avatar/parameters/floatHR").value,
            OscValue::Float((128.0f64 / 255.0 * 2.0 - 1.0) as f32)
        );
    }

    #[test]
    fn vrcosc_addresses_and_types() {
        let v = messages(&target(Preset::Vrcosc), &metrics());
        let k = |n: &str| get(&v, &format!("/avatar/parameters/VRCOSC/Heartrate/{n}")).value;
        assert_eq!(k("Enabled"), OscValue::Bool(true));
        assert_eq!(k("Connected"), OscValue::Bool(true));
        assert_eq!(k("Value"), OscValue::Int(128));
        assert_eq!(k("Normalised"), OscValue::Float((128.0f64 / 240.0) as f32));
        assert_eq!(k("Average"), OscValue::Int(127));
        assert_eq!(k("Units"), OscValue::Float(0.8));
        assert_eq!(k("Tens"), OscValue::Float(0.2));
        assert_eq!(k("Hundreds"), OscValue::Float(0.1));
        assert_eq!(k("Beat"), OscValue::Bool(true));
        assert_eq!(v.len(), 9);
    }

    #[test]
    fn custom_mapping_types() {
        let t = OscTarget {
            preset: Preset::Custom,
            custom: vec![
                CustomMapping {
                    address: "MyHR".into(),
                    metric: Metric::Hr,
                    kind: ValueKind::Int,
                },
                CustomMapping {
                    address: "/foo/norm".into(),
                    metric: Metric::Normalized,
                    kind: ValueKind::Float,
                },
                CustomMapping {
                    address: "Alive".into(),
                    metric: Metric::Connected,
                    kind: ValueKind::Bool,
                },
                CustomMapping {
                    address: "HrvAsInt".into(),
                    metric: Metric::HrvMs,
                    kind: ValueKind::Int,
                },
                CustomMapping {
                    address: "bad address".into(),
                    metric: Metric::Hr,
                    kind: ValueKind::Int,
                },
            ],
            ..Default::default()
        };
        let v = messages(&t, &metrics());
        assert_eq!(v.len(), 4);
        assert_eq!(get(&v, "/avatar/parameters/MyHR").value, OscValue::Int(128));
        assert_eq!(get(&v, "/foo/norm").value, OscValue::Float(0.55));
        assert_eq!(get(&v, "/avatar/parameters/Alive").value, OscValue::Bool(true));
        assert_eq!(get(&v, "/avatar/parameters/Alive").role, Role::Connection);
        assert_eq!(get(&v, "/avatar/parameters/HrvAsInt").value, OscValue::Int(50));
    }

    #[test]
    fn every_metric_maps() {
        let m = metrics();
        let all = [
            (Metric::Hr, 128.0),
            (Metric::HrRaw, 130.0),
            (Metric::Normalized, 0.55),
            (Metric::NormalizedSigned, 0.1),
            (Metric::Ones, 8.0),
            (Metric::Tens, 2.0),
            (Metric::Hundreds, 1.0),
            (Metric::Connected, 1.0),
            (Metric::BeatToggle, 1.0),
            (Metric::BeatPulse, 0.0),
            (Metric::Zone, 3.0),
            (Metric::HrvMs, 50.0),
            (Metric::HrvNormalized, 0.25),
            (Metric::Battery, 0.8),
            (Metric::SessionMin, 60.0),
            (Metric::SessionAvg, 95.4),
            (Metric::SessionMax, 150.0),
            (Metric::Alert, 1.0),
        ];
        for (metric, want) in all {
            let got = metric_value(metric, &m, 0.55);
            assert!((got - want).abs() < 1e-9, "{metric:?}: {got} != {want}");
        }
        assert!((metric_value(Metric::Percent, &m, 0.55) - 128.0 / 190.0).abs() < 1e-9);
    }

    #[test]
    fn conversions() {
        assert_eq!(convert(71.6, ValueKind::Int), OscValue::Int(72));
        assert_eq!(convert(0.25, ValueKind::Float), OscValue::Float(0.25));
        assert_eq!(convert(0.5, ValueKind::Bool), OscValue::Bool(true));
        assert_eq!(convert(0.49, ValueKind::Bool), OscValue::Bool(false));
    }

    #[test]
    fn zeroed_metrics() {
        let z = metrics().zeroed();
        assert!(!z.connected);
        assert_eq!(z.hr, 0);
        assert_eq!(z.max_hr, 190);
        let v = messages(&target(Preset::KittyTooth), &z);
        assert_eq!(
            get(&v, "/avatar/parameters/KittyTooth/HR").value,
            OscValue::Int(0)
        );
        assert_eq!(
            get(&v, "/avatar/parameters/KittyTooth/Normalized").value,
            OscValue::Float(0.0)
        );
    }

    #[test]
    fn hrv_scale() {
        assert_eq!(hrv_normalized(None), 0.0);
        assert_eq!(hrv_normalized(Some(100.0)), 0.5);
        assert_eq!(hrv_normalized(Some(500.0)), 1.0);
    }

    /// VRChat's expression parameters: Int is 0-255 and Float is -1..1 (anything else is clamped
    /// or wraps on the avatar). Holds for every preset across every BPM KittyTooth accepts,
    /// extreme HRV and battery, and with or without a live reading.
    #[test]
    fn every_preset_stays_in_vrchat_ranges() {
        for preset in [
            Preset::KittyTooth,
            Preset::HrToVrchat,
            Preset::IronHeart,
            Preset::Vrcosc,
        ] {
            for hr in 0..=crate::processing::MAX_VALID_BPM {
                for connected in [true, false] {
                    let m = Metrics {
                        connected,
                        hr,
                        hr_raw: hr,
                        hrv_ms: Some(900.0),
                        battery: Some(100),
                        avg_10s: Some(hr as f64),
                        zone: 5,
                        alert: 2,
                        ..metrics()
                    };
                    for msg in messages(&target(preset), &m) {
                        match msg.value {
                            OscValue::Int(i) => assert!((0..=255).contains(&i), "{} = {i}", msg.address),
                            OscValue::Float(f) => {
                                assert!((-1.0..=1.0).contains(&f), "{} = {f}", msg.address)
                            }
                            OscValue::Bool(_) => {}
                        }
                    }
                }
            }
        }
    }

    /// On disconnect only `Role::Connection` messages go out (unless "send 0" is chosen), so
    /// each preset must tag exactly its connection flags, and they must all read `false`.
    #[test]
    fn disconnect_frame_is_the_connection_flags() {
        let off = Metrics {
            connected: false,
            ..metrics()
        };
        let flags = |preset| {
            let mut v: Vec<(String, OscValue)> = messages(&target(preset), &off)
                .into_iter()
                .filter(|m| m.role == Role::Connection)
                .map(|m| (m.address, m.value))
                .collect();
            v.sort_by(|a, b| a.0.cmp(&b.0));
            v
        };
        let f = |a: &str| (format!("/avatar/parameters/{a}"), OscValue::Bool(false));
        assert_eq!(flags(Preset::KittyTooth), vec![f("KittyTooth/Connected")]);
        assert_eq!(
            flags(Preset::HrToVrchat),
            vec![f("isHRActive"), f("isHRConnected")]
        );
        assert_eq!(
            flags(Preset::IronHeart),
            vec![f("isHRConnected"), f("isHRReconnecting")]
        );
        assert_eq!(
            flags(Preset::Vrcosc),
            vec![f("VRCOSC/Heartrate/Connected"), f("VRCOSC/Heartrate/Enabled")]
        );
    }

    #[test]
    fn detects_iron_heart_profile() {
        let mut avatar = BTreeMap::new();
        avatar.insert("/avatar/parameters/floatHR".into(), ValueKind::Float);
        assert_eq!(avatar_profile(&avatar), Some(Preset::IronHeart));
    }

    #[test]
    fn mixed_profiles_stay_ambiguous() {
        let mut avatar = BTreeMap::new();
        avatar.insert("/avatar/parameters/floatHR".into(), ValueKind::Float);
        avatar.insert("/avatar/parameters/onesHR".into(), ValueKind::Int);
        assert_eq!(avatar_profile(&avatar), None);
    }

    #[test]
    fn custom_pattern_matches_avatar_name_and_type() {
        let mut avatar = BTreeMap::new();
        avatar.insert("/avatar/parameters/MyHeartBeat".into(), ValueKind::Bool);
        avatar.insert("/avatar/parameters/HeartBeat_Left".into(), ValueKind::Bool);
        avatar.insert("/avatar/parameters/HeartBeatFloat".into(), ValueKind::Float);
        avatar.insert("/avatar/parameters/HR_1".into(), ValueKind::Int);
        avatar.insert("/avatar/parameters/HR_2".into(), ValueKind::Float);

        let t = OscTarget {
            preset: Preset::Custom,
            custom: vec![
                CustomMapping {
                    address: "*HeartBeat".into(),
                    metric: Metric::BeatToggle,
                    kind: ValueKind::Bool,
                },
                CustomMapping {
                    address: "regex:^HR_\\d+$".into(),
                    metric: Metric::Hr,
                    kind: ValueKind::Int,
                },
            ],
            ..Default::default()
        };

        let v = messages_with_avatar(&t, &metrics(), Some(&avatar));
        let addrs: Vec<&str> = v.iter().map(|m| m.address.as_str()).collect();
        assert_eq!(
            addrs,
            vec![
                "/avatar/parameters/HeartBeat_Left",
                "/avatar/parameters/MyHeartBeat",
                "/avatar/parameters/HR_1",
            ]
        );
        assert_eq!(
            get(&v, "/avatar/parameters/MyHeartBeat").value,
            OscValue::Bool(true)
        );
        assert_eq!(get(&v, "/avatar/parameters/HR_1").value, OscValue::Int(128));
        // Without an avatar, patterns produce no messages.
        assert!(messages_with_avatar(&t, &metrics(), None).is_empty());
    }
}
