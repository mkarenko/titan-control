//! Automatic brightness from the ambient light sensor of the laptop, like on Linux (`ambient.rs` there, which reads
//! `iio-sensor-proxy`). Windows offers the sensor as `Windows.Devices.Sensors.LightSensor` (WinRT).
//!
//! A background thread finds the sensor and, while the automation is on, reads it once a second. The window thread
//! takes the reading on a timer: when the suggested brightness moved by at least `MIN_STEP` points it becomes the
//! new target, and the brightness moves there in small steps (a smooth change instead of a jump). The monitor and
//! the linked displays get every step. The timer only runs while the automation is on.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use windows::Devices::Sensors::LightSensor;
use windows::Win32::System::WinRT::{RO_INIT_MULTITHREADED, RoInitialize};
use windows_sys::Win32::UI::WindowsAndMessaging::{KillTimer, SetTimer};

use crate::app::App;
use crate::monitor;

/// Timer id of the host window (the other ids are in `app.rs`).
pub const TIMER_AMBIENT: usize = 6;
/// A step of the transition (ms); the sensor is read once a second.
const RAMP_STEP_MS: u32 = 250;
const READ_INTERVAL: Duration = Duration::from_secs(1);
/// The target only changes when the suggestion moved by at least this many points (no flicker from small changes).
const MIN_STEP: u16 = 3;

/// Brightness (%) for an illuminance in lux: points of a curve, interpolated on a logarithmic scale (as on Linux).
const CURVE: &[(f64, f64)] =
    &[(0.0, 15.0), (10.0, 25.0), (50.0, 40.0), (150.0, 55.0), (400.0, 70.0), (1000.0, 85.0), (3000.0, 100.0)];

/// State of the transition on the window thread.
#[derive(Default)]
pub struct Ambient {
    /// Last brightness taken as a target, compared with new suggestions.
    applied: Option<u16>,
    target: Option<u16>,
    /// Brightness of the last step.
    current: Option<i32>,
    timer: bool,
}

static AVAILABLE: OnceLock<bool> = OnceLock::new();
static READING: AtomicBool = AtomicBool::new(false);
/// Last illuminance in lux (`f64` bits); `u64::MAX` = no reading yet.
static LUX: AtomicU64 = AtomicU64::new(u64::MAX);

/// Whether the laptop has a light sensor (false while the sensor is still being looked for).
pub fn available() -> bool {
    AVAILABLE.get().copied().unwrap_or(false)
}

pub fn percent_for_lux(lux: f64) -> u16 {
    let x = (1.0 + lux.max(0.0)).ln();
    let point = |(lux, percent): (f64, f64)| ((1.0 + lux).ln(), percent);
    let mut previous = point(CURVE[0]);
    for &entry in &CURVE[1..] {
        let next = point(entry);
        if x <= next.0 {
            let t = (x - previous.0) / (next.0 - previous.0);
            return (previous.1 + t * (next.1 - previous.1)).round() as u16;
        }
        previous = next;
    }
    previous.1 as u16
}

/// One step towards a target `distance` points away: a quarter of it, but 1 to 8 points.
fn ramp_step(distance: i32) -> i32 {
    distance.signum() * ((distance.abs() + 3) / 4).clamp(1, 8)
}

/// Looks for the sensor on a background thread and keeps reading it while the automation is on.
pub fn start(app: &mut App) {
    READING.store(app.settings.auto_brightness, Ordering::Relaxed);
    let host = app.host as isize;
    let _ = std::thread::Builder::new().name("ambient".into()).stack_size(256 * 1024).spawn(move || {
        let sensor = unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.and_then(|()| LightSensor::GetDefault());
        let Ok(sensor) = sensor else {
            log!("[AMBIENT] no light sensor");
            let _ = AVAILABLE.set(false);
            return;
        };
        log!("[AMBIENT] the laptop has a light sensor");
        let _ = AVAILABLE.set(true);
        // The window thread starts its timer once it knows about the sensor.
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW(
                host as windows_sys::Win32::Foundation::HWND,
                crate::WM_AMBIENT_READY,
                0,
                0,
            );
        }
        loop {
            if READING.load(Ordering::Relaxed) {
                match sensor.GetCurrentReading().and_then(|reading| reading.IlluminanceInLux()) {
                    Ok(lux) => LUX.store(f64::from(lux).to_bits(), Ordering::Relaxed),
                    Err(error) => log!("[AMBIENT] reading failed: {error}"),
                }
            }
            std::thread::sleep(READ_INTERVAL);
        }
    });
}

/// Turns the automation on or off (Preferences); the setting is saved by the caller.
pub fn set_enabled(app: &mut App, on: bool) {
    READING.store(on, Ordering::Relaxed);
    app.ambient = Ambient::default();
    if !on {
        LUX.store(u64::MAX, Ordering::Relaxed);
        log!("[AMBIENT] automatic brightness off");
    } else {
        log!("[AMBIENT] automatic brightness on");
    }
    sync_timer(app);
}

/// Runs the step timer exactly while the automation is on and the sensor exists.
pub fn sync_timer(app: &mut App) {
    let wanted = app.settings.auto_brightness && available() && !app.settings.time_brightness_curve.enabled;
    if wanted == app.ambient.timer {
        return;
    }
    unsafe {
        if wanted {
            SetTimer(app.host, TIMER_AMBIENT, RAMP_STEP_MS, None);
        } else {
            KillTimer(app.host, TIMER_AMBIENT);
        }
    }
    app.ambient.timer = wanted;
}

/// A timer step: take a new target when the light changed enough, then move one step towards it.
pub fn tick(app: &mut App) {
    if app.settings.time_brightness_curve.enabled {
        sync_timer(app);
        return;
    }
    if app.brightness_manual_override_active() {
        return;
    }
    if !app.settings.auto_brightness {
        sync_timer(app);
        return;
    }
    let bits = LUX.load(Ordering::Relaxed);
    if bits == u64::MAX {
        return;
    }
    let lux = f64::from_bits(bits);
    let suggestion = percent_for_lux(lux);
    if app.ambient.applied.is_none_or(|last| last.abs_diff(suggestion) >= MIN_STEP) {
        log!("[AMBIENT] {lux:.0} lx -> {suggestion} %");
        app.ambient.applied = Some(suggestion);
        app.ambient.target = Some(suggestion);
    }
    let Some(target) = app.ambient.target.map(i32::from) else { return };
    // The monitor takes the step when it answers and the brightness is not locked (HDR, a non-custom profile);
    // the linked displays follow either way. A change by the automation does not count as an edit of the profile.
    let brightness_free = app.connected && app.availability().get(&monitor::VCP_BRIGHTNESS) != Some(&false);
    // Steps start from the monitor's brightness (a move of the slider in between counts), or from the last step
    // while only the linked displays follow.
    let monitor_brightness = app.get(monitor::VCP_BRIGHTNESS).map(i32::from).filter(|_| brightness_free);
    let current = monitor_brightness.or(app.ambient.current).unwrap_or(target);
    if current == target {
        app.ambient.target = None;
        app.ambient.current = Some(current);
        return;
    }
    let value = (current + ramp_step(target - current)).clamp(0, 100);
    app.ambient.current = Some(value);
    let value = value as u16;
    if brightness_free {
        app.local_change(monitor::VCP_BRIGHTNESS, value);
        app.send(monitor::VCP_BRIGHTNESS, value);
        crate::ui::apply_state(app);
    }
    crate::linked::follow(app, value);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_steps_are_small_and_reach_the_target() {
        assert_eq!(ramp_step(0), 0);
        assert_eq!(ramp_step(1), 1);
        assert_eq!(ramp_step(-60), -8);
        let (mut value, target) = (15, 100);
        let mut steps = 0;
        while value != target {
            value += ramp_step(target - value);
            steps += 1;
            assert!(steps < 100);
        }
    }

    #[test]
    fn curve_is_monotonic_and_bounded() {
        let mut last = 0;
        for lux in [0.0, 1.0, 5.0, 20.0, 80.0, 200.0, 500.0, 1500.0, 5000.0, 100000.0] {
            let percent = percent_for_lux(lux);
            assert!((15..=100).contains(&percent), "{lux}: {percent}");
            assert!(percent >= last);
            last = percent;
        }
        assert_eq!(percent_for_lux(150.0), 55);
    }
}
