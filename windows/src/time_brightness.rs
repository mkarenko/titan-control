//! Applies the user-defined 24-hour brightness curve using the PC's local time.

use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use crate::{app::App, brightness_curve::brightness_at, linked, monitor, ui};

pub const TIMER_TIME_BRIGHTNESS: usize = 7;
/// Check the local-time curve every 15 minutes; `sync` still applies changes immediately.
const INTERVAL_MS: u32 = 15 * 60_000;

#[repr(C)]
#[derive(Default)]
struct SystemTime {
    year: u16,
    month: u16,
    day_of_week: u16,
    day: u16,
    hour: u16,
    minute: u16,
    second: u16,
    milliseconds: u16,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetLocalTime(time: *mut SystemTime);
}

fn minutes_from_hms(hour: u16, minute: u16) -> u16 {
    ((hour % 24) * 60 + minute % 60) as u16
}

fn local_minutes() -> u16 {
    let mut time = SystemTime::default();
    unsafe { GetLocalTime(&mut time) };
    minutes_from_hms(time.hour, time.minute)
}

/// Starts or stops the 15-minute timer according to the selected automation mode.
pub fn sync(app: &mut App) {
    let wanted = app.settings.time_brightness_curve.enabled && !app.settings.auto_brightness;
    if wanted != app.time_brightness_timer {
        unsafe {
            if wanted {
                SetTimer(app.host, TIMER_TIME_BRIGHTNESS, INTERVAL_MS, None);
            } else {
                KillTimer(app.host, TIMER_TIME_BRIGHTNESS);
            }
        }
        app.time_brightness_timer = wanted;
    }
    if wanted {
        tick(app);
    }
}

/// Applies the curve value for the current local minute, if automation is allowed to write brightness.
pub fn tick(app: &mut App) {
    if !app.settings.time_brightness_curve.enabled || app.settings.auto_brightness {
        sync(app);
        return;
    }
    if !app.connected || app.brightness_manual_override_active() {
        return;
    }
    if app.availability().get(&monitor::VCP_BRIGHTNESS) == Some(&false) {
        return;
    }
    let Some(value) = brightness_at(&app.settings.time_brightness_curve.points, local_minutes()) else {
        return;
    };
    let value = value as u16;
    if app.get(monitor::VCP_BRIGHTNESS) == Some(value) {
        return;
    }

    // Automatic writes deliberately do not call App::set: they must not start a manual-override pause.
    app.local_change(monitor::VCP_BRIGHTNESS, value);
    app.send(monitor::VCP_BRIGHTNESS, value);
    linked::follow(app, value);
    ui::apply_state(app);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_time_conversion_handles_day_boundaries() {
        assert_eq!(minutes_from_hms(0, 0), 0);
        assert_eq!(minutes_from_hms(23, 59), 1439);
        assert_eq!(minutes_from_hms(24, 0), 0);
        assert_eq!(minutes_from_hms(7, 30), 450);
    }

    #[test]
    fn timer_runs_every_fifteen_minutes() {
        assert_eq!(INTERVAL_MS, 15 * 60_000);
    }
}
