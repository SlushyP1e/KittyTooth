//! Heart rate triggers: bool avatar parameters that switch on at a BPM or zone threshold, so an
//! avatar can blush, sweat or steam. Each one has a little hysteresis so a heart rate hovering
//! at the threshold doesn't make the effect flicker.

use serde::Serialize;

use crate::config::{Trigger, TriggerWhen};
use crate::osc::presets::{ParamMsg, Role};
use crate::osc::{normalize_address, OscValue};
use crate::processing::ZoneConfig;

/// A trigger that is on turns off only once the heart rate is this far below its threshold.
pub const HYSTERESIS_BPM: u16 = 3;

/// The BPM at which `t` turns on.
pub fn threshold(t: &Trigger, zones: &ZoneConfig) -> u16 {
    match t.when {
        TriggerWhen::Bpm => t.value,
        TriggerWhen::Zone => zones.zone_floor(t.value.min(5) as u8),
    }
}

/// Updates the on/off state of each trigger (`states` follows `triggers` by index). `bpm` is
/// `None` while there is no live reading, which turns every trigger off.
pub fn update(states: &mut Vec<bool>, triggers: &[Trigger], zones: &ZoneConfig, bpm: Option<u16>) {
    states.resize(triggers.len(), false);
    for (on, t) in states.iter_mut().zip(triggers) {
        *on = match bpm {
            Some(b) if t.enabled => {
                let th = threshold(t, zones);
                if *on {
                    b >= th.saturating_sub(HYSTERESIS_BPM)
                } else {
                    b >= th
                }
            }
            _ => false,
        };
    }
}

/// The OSC messages for the triggers. Disabled triggers and invalid addresses send nothing.
pub fn messages(triggers: &[Trigger], states: &[bool]) -> Vec<ParamMsg> {
    triggers
        .iter()
        .zip(states)
        .filter(|(t, _)| t.enabled)
        .filter_map(|(t, &on)| {
            Some(ParamMsg {
                address: normalize_address(&t.address).ok()?,
                value: OscValue::Bool(on),
                role: Role::Trigger,
            })
        })
        .collect()
}

/// A trigger's live state, for the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TriggerStatus {
    pub address: String,
    pub threshold_bpm: u16,
    pub active: bool,
}

pub fn statuses(triggers: &[Trigger], states: &[bool], zones: &ZoneConfig) -> Vec<TriggerStatus> {
    triggers
        .iter()
        .zip(states)
        .filter(|(t, _)| t.enabled)
        .map(|(t, &on)| TriggerStatus {
            address: normalize_address(&t.address).unwrap_or_else(|_| t.address.clone()),
            threshold_bpm: threshold(t, zones),
            active: on,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bpm(value: u16) -> Trigger {
        Trigger {
            value,
            ..Default::default()
        }
    }

    #[test]
    fn turns_on_at_threshold_and_off_below_hysteresis() {
        let z = ZoneConfig::default();
        let t = [bpm(120)];
        let mut s = Vec::new();
        let mut run = |b: Option<u16>| {
            update(&mut s, &t, &z, b);
            s[0]
        };
        assert!(!run(Some(119)));
        assert!(run(Some(120)), "on at the threshold");
        assert!(run(Some(118)), "stays on just below");
        assert!(run(Some(117)), "stays on at threshold - hysteresis");
        assert!(!run(Some(116)), "off below the hysteresis band");
        assert!(!run(Some(119)), "needs the full threshold to turn on again");
        assert!(run(Some(130)));
        assert!(!run(None), "no live reading turns it off");
    }

    #[test]
    fn zone_trigger_uses_the_zone_boundary() {
        // Max HR 190, zone 4 starts at 80 % = 152 bpm.
        let z = ZoneConfig::default();
        let t = Trigger {
            when: TriggerWhen::Zone,
            value: 4,
            ..Default::default()
        };
        assert_eq!(threshold(&t, &z), 152);
        assert_eq!(z.zone(151), 3);
        assert_eq!(z.zone(152), 4);
        let t = [t];
        let mut s = Vec::new();
        update(&mut s, &t, &z, Some(152));
        assert!(s[0]);
        update(&mut s, &t, &z, Some(151));
        assert!(s[0], "hysteresis applies to zones too");
    }

    #[test]
    fn disabled_and_invalid_triggers_send_nothing() {
        let z = ZoneConfig::default();
        let t = vec![
            bpm(100),
            Trigger {
                enabled: false,
                ..bpm(100)
            },
            Trigger {
                address: "has space".into(),
                ..bpm(100)
            },
        ];
        let mut s = Vec::new();
        update(&mut s, &t, &z, Some(150));
        assert_eq!(s, vec![true, false, true]);
        let m = messages(&t, &s);
        assert_eq!(m.len(), 1);
        assert_eq!(m[0].address, "/avatar/parameters/KittyTooth/Blush");
        assert_eq!(m[0].value, OscValue::Bool(true));
        assert_eq!(m[0].role, Role::Trigger);
        let st = statuses(&t, &s, &z);
        assert_eq!(st.len(), 2, "disabled triggers are not listed");
        assert_eq!(st[0].threshold_bpm, 100);
    }

    #[test]
    fn states_follow_the_trigger_list() {
        let z = ZoneConfig::default();
        let mut s = vec![true, true, true];
        update(&mut s, &[bpm(200)], &z, Some(100));
        assert_eq!(s, vec![false]);
    }
}
