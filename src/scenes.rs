//! Scenes: named sets of monitor settings (work, gaming, movie...) that are applied together, optionally ending
//! with a switch of the input.

use crate::monitor::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A saved scene.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Scene {
    pub name: String,
    /// Setting code → value, as read from the monitor when the scene was saved.
    pub values: BTreeMap<u8, u16>,
    /// Input to switch to after everything else (value of `VCP_INPUT_SELECT`); `None` = leave the input alone.
    #[serde(default)]
    pub input: Option<u16>,
    /// Time of day (minutes after midnight) at which the app applies the scene by itself while it is running.
    #[serde(default)]
    pub at: Option<u16>,
}

/// "22:00", "6:30" or "2200" as minutes after midnight; `None` for anything else (including empty text).
pub fn parse_time(text: &str) -> Option<u16> {
    let text = text.trim();
    let (hours, minutes) = match text.split_once(':') {
        Some((hours, minutes)) => (hours, minutes),
        None if text.len() == 4 => text.split_at(2),
        None => return None,
    };
    let (hours, minutes) = (hours.trim().parse::<u16>().ok()?, minutes.trim().parse::<u16>().ok()?);
    (hours < 24 && minutes < 60).then_some(hours * 60 + minutes)
}

pub fn format_time(minutes: u16) -> String {
    format!("{:02}:{:02}", minutes / 60, minutes % 60)
}

/// Settings a scene keeps, in the order they are written when no rule says otherwise. Left out on purpose:
/// the six hue and saturation axes and the User RGB gains (rarely scene specific, and locked by Color Enhance),
/// Output Range (two-step write, locked with HDR), PIP, OSD settings and everything that is an action.
pub const SCENE_CODES: &[u8] = &[
    VCP_MODE,
    VCP_BRIGHTNESS,
    VCP_CONTRAST,
    VCP_SHARPNESS,
    VCP_LOW_BLUE,
    VCP_GAMMA,
    VCP_COLOR_TEMP,
    VCP_COLOR_ENHANCE,
    VCP_CR_ENHANCE,
    VCP_SHADOW_BALANCE,
    VCP_SUPER_RES,
    VCP_NIGHT_VISION,
    VCP_DYNAMIC_OD,
    VCP_HDR,
    VCP_DCR,
    VCP_LOCAL_DIMMING,
    VCP_HALO_CONTROL,
    VCP_ADAPTIVE_SYNC,
    VCP_DYDS,
    VCP_SCREEN_SIZE,
    VCP_RATIO,
    VCP_FPS_COUNTER,
    VCP_CROSSHAIR,
    VCP_REAR_LED,
    VCP_LED_MODE,
    VCP_LED_COLOR,
    VCP_LED_STRENGTH,
    VCP_LED_FRONT_COLOR,
    VCP_LED_REAR_COLOR,
    VCP_POWER_LED,
    VCP_VOLUME,
    VCP_MUTE,
];

/// Inputs a scene can switch to: label and `VCP_INPUT_SELECT` value (the first entry means "no switch").
pub const SCENE_INPUTS: &[(&str, Option<u16>)] = &[
    ("Bez zmiany", None),
    ("USB-C", Some(3)),
    ("HDMI 1", Some(4)),
    ("HDMI 2", Some(5)),
    ("DisplayPort", Some(1)),
];

/// The scene's settings from the current values of the monitor.
pub fn capture(state: &std::collections::HashMap<u8, u16>) -> BTreeMap<u8, u16> {
    SCENE_CODES.iter().filter_map(|code| state.get(code).map(|value| (*code, *value))).collect()
}

/// Writes in the order the monitor accepts them. The picture mode goes first (it loads a profile), HDR off before
/// everything it locks and HDR on last, DCR off before the settings it excludes and DCR on after them, Adaptive-Sync
/// before DyDs.
pub fn ordered_writes(values: &BTreeMap<u8, u16>) -> Vec<(u8, u16)> {
    let priority = |code: u8, value: u16| -> u8 {
        match code {
            VCP_MODE => 0,
            VCP_HDR if value == HDR_VALUES[0] => 1,
            VCP_DCR if value == 0 => 2,
            VCP_ADAPTIVE_SYNC => 4,
            VCP_DYDS => 5,
            VCP_DCR => 6,
            VCP_HDR => 9,
            _ => 3,
        }
    };
    let mut writes: Vec<(u8, u16)> = SCENE_CODES
        .iter()
        .filter_map(|code| values.get(code).map(|value| (*code, *value)))
        .collect();
    writes.sort_by_key(|&(code, value)| priority(code, value)); // stable: keeps SCENE_CODES order inside a priority
    writes
}

/// Short description of a scene for its row: picture mode, HDR, number of settings, input.
pub fn summary(scene: &Scene, settings_word: &str) -> String {
    let mut parts = Vec::new();
    if let Some((mode, custom)) = scene.values.get(&VCP_MODE).and_then(|value| picture_mode_from_vcp(*value)) {
        let name = PICTURE_MODE_NAMES.get(mode).copied().unwrap_or("?");
        parts.push(format!("{name} ({})", if custom { "Custom" } else { "Default" }));
    }
    if let Some(hdr) = scene.values.get(&VCP_HDR) {
        let names = ["HDR Off", "HDR Auto", "HDR Game", "HDR Movie"];
        parts.push(names.get(*hdr as usize).copied().unwrap_or("HDR").to_string());
    }
    parts.push(format!("{} {settings_word}", scene.values.len()));
    if let Some(input) = scene.input
        && let Some((label, _)) = SCENE_INPUTS.iter().find(|(_, value)| *value == Some(input))
    {
        parts.push(format!("→ {label}"));
    }
    if let Some(at) = scene.at {
        parts.push(format!("⏰ {}", format_time(at)));
    }
    parts.join(" · ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scene_values(pairs: &[(u8, u16)]) -> BTreeMap<u8, u16> {
        pairs.iter().copied().collect()
    }

    #[test]
    fn mode_first_hdr_on_last() {
        let values = scene_values(&[(VCP_HDR, 2), (VCP_BRIGHTNESS, 80), (VCP_MODE, 6), (VCP_DYDS, 2), (VCP_ADAPTIVE_SYNC, 1)]);
        let order: Vec<u8> = ordered_writes(&values).into_iter().map(|(code, _)| code).collect();
        assert_eq!(order, [VCP_MODE, VCP_BRIGHTNESS, VCP_ADAPTIVE_SYNC, VCP_DYDS, VCP_HDR]);
    }

    #[test]
    fn hdr_off_comes_before_what_it_locks() {
        let values = scene_values(&[(VCP_BRIGHTNESS, 80), (VCP_HDR, 0), (VCP_MODE, 6), (VCP_DCR, 0)]);
        let order: Vec<u8> = ordered_writes(&values).into_iter().map(|(code, _)| code).collect();
        assert_eq!(order, [VCP_MODE, VCP_HDR, VCP_DCR, VCP_BRIGHTNESS]);
    }

    #[test]
    fn capture_keeps_only_scene_settings() {
        let state = std::collections::HashMap::from([(VCP_BRIGHTNESS, 40), (VCP_HUE_RED, 50), (VCP_OSD_TIME, 10)]);
        assert_eq!(capture(&state), scene_values(&[(VCP_BRIGHTNESS, 40)]));
    }

    #[test]
    fn times_are_parsed_leniently() {
        assert_eq!(parse_time("22:00"), Some(1320));
        assert_eq!(parse_time(" 6:30 "), Some(390));
        assert_eq!(parse_time("0745"), Some(465));
        for bad in ["", "24:00", "12:60", "abc", "12", "1:2:3"] {
            assert_eq!(parse_time(bad), None, "{bad}");
        }
        assert_eq!(format_time(390), "06:30");
    }

    #[test]
    fn scenes_survive_json() {
        let scene = Scene {
            name: "Gaming".into(),
            values: scene_values(&[(VCP_BRIGHTNESS, 80)]),
            input: Some(5),
            at: Some(22 * 60),
        };
        let json = serde_json::to_string(&scene).unwrap();
        assert_eq!(serde_json::from_str::<Scene>(&json).unwrap(), scene);
    }
}
