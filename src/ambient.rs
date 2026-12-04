//! Automatic brightness from the ambient light sensor of the laptop (`iio-sensor-proxy` on the system bus). The
//! brightness the sensor suggests goes to the monitor and to the linked displays like a move of the brightness slider.

use crate::monitor::VCP_BRIGHTNESS;
use crate::ui::bindings;
use crate::App;
use adw::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

const BUS: &str = "net.hadess.SensorProxy";
const PATH: &str = "/net/hadess/SensorProxy";

/// The light is checked this often, and the brightness changes only when the suggestion moved by at least `MIN_STEP` points (the
/// monitor takes every write seriously: no flicker from small changes of the light).
const INTERVAL: Duration = Duration::from_secs(1);
const MIN_STEP: u16 = 3;
/// A step of the transition to a new brightness (the slider sends at most about three writes per second, so a
/// step moves several points).
const RAMP_STEP: Duration = Duration::from_millis(250);

/// Brightness (%) for an illuminance in lux: points of a curve, interpolated on a logarithmic scale.
const CURVE: &[(f64, f64)] = &[(0.0, 15.0), (10.0, 25.0), (50.0, 40.0), (150.0, 55.0), (400.0, 70.0), (1000.0, 85.0), (3000.0, 100.0)];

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

async fn property(connection: &gio::DBusConnection, name: &str) -> Option<glib::Variant> {
    let reply = connection
        .call_future(
            Some(BUS),
            PATH,
            "org.freedesktop.DBus.Properties",
            "Get",
            Some(&(BUS, name).to_variant()),
            None,
            gio::DBusCallFlags::NONE,
            2000,
        )
        .await
        .ok()?;
    reply.child_value(0).as_variant()
}

async fn call(connection: &gio::DBusConnection, method: &str) {
    let result = connection
        .call_future(Some(BUS), PATH, BUS, method, None, None, gio::DBusCallFlags::NONE, 2000)
        .await;
    if let Err(error) = result {
        log!("[ambient] {method} failed: {error}");
    }
}

/// Looks for the sensor; when the laptop has one (in lux), shows the switch and starts following it if it is on.
pub fn setup(a: &Rc<App>) {
    let switch: adw::SwitchRow = a.ui.get("row_auto_brightness");
    let a2 = a.clone();
    switch.connect_active_notify(move |row| {
        if bindings::suppressed() {
            return;
        }
        let on = row.is_active();
        a2.save_cfg(|cfg| cfg.auto_brightness = on);
        a2.ambient_applied.set(None);
        a2.ambient_target.set(None);
        let a3 = a2.clone();
        glib::spawn_future_local(async move { track(&a3, on).await });
    });

    let a2 = a.clone();
    glib::spawn_future_local(async move {
        let Ok(connection) = gio::bus_get_future(gio::BusType::System).await else { return };
        let has_sensor = property(&connection, "HasAmbientLight").await.and_then(|v| v.get::<bool>()) == Some(true);
        let unit = property(&connection, "LightLevelUnit").await.and_then(|v| v.get::<String>());
        if !has_sensor || unit.as_deref() != Some("lux") {
            log!("[ambient] no light sensor in lux (sensor: {has_sensor}, unit: {unit:?})");
            return;
        }
        log!("[ambient] the laptop has a light sensor");
        a2.ui.get::<gtk4::Widget>("ambient_group").set_visible(true);
        let on = a2.cfg.borrow().auto_brightness;
        let switch: adw::SwitchRow = a2.ui.get("row_auto_brightness");
        bindings::suppress(|| switch.set_active(on));
        let a3 = a2.clone();
        glib::timeout_add_local(INTERVAL, move || {
            tick(&a3);
            glib::ControlFlow::Continue
        });
        track(&a2, on).await;
    });
}

/// Starts (`on`) or stops listening to the sensor.
async fn track(a: &Rc<App>, on: bool) {
    let Ok(connection) = gio::bus_get_future(gio::BusType::System).await else { return };
    if !on {
        if a.ambient_subscription.borrow_mut().take().is_none() {
            return;
        }
        call(&connection, "ReleaseLight").await;
        log!("[ambient] automatic brightness off");
        return;
    }
    if a.ambient_subscription.borrow().is_some() {
        return;
    }
    let app = Rc::downgrade(a);
    let subscription = connection.subscribe_to_signal(
        Some(BUS),
        Some("org.freedesktop.DBus.Properties"),
        Some("PropertiesChanged"),
        Some(PATH),
        Some(BUS),
        gio::DBusSignalFlags::NONE,
        move |signal| {
            let changed = signal.parameters.child_value(1);
            let lux = glib::VariantDict::new(Some(&changed)).lookup::<f64>("LightLevel").ok().flatten();
            if let (Some(lux), Some(app)) = (lux, app.upgrade()) {
                app.ambient_lux.set(Some(lux));
            }
        },
    );
    *a.ambient_subscription.borrow_mut() = Some(subscription);
    call(&connection, "ClaimLight").await;
    if let Some(lux) = property(&connection, "LightLevel").await.and_then(|v| v.get::<f64>()) {
        a.ambient_lux.set(Some(lux));
    }
    log!("[ambient] automatic brightness on");
    tick(a);
}

/// Whether the monitor can take a brightness write now: it answers and does not have the brightness locked (HDR).
fn monitor_free(a: &App) -> bool {
    !a.ui.get::<adw::Banner>("monitor_banner").is_revealed() && a.ui.get::<gtk4::Widget>("row_brightness").is_sensitive()
}

/// Takes the brightness the sensor suggests as the new target when it moved enough; `ramp` moves there.
fn tick(a: &Rc<App>) {
    if !a.cfg.borrow().auto_brightness || bindings::pointer_down() {
        return;
    }
    let Some(lux) = a.ambient_lux.get() else { return };
    let target = percent_for_lux(lux);
    if a.ambient_applied.get().is_some_and(|last| last.abs_diff(target) < MIN_STEP) {
        return;
    }
    a.ambient_applied.set(Some(target));
    a.ambient_target.set(Some(target));
    log!("[ambient] {lux:.0} lx -> {target} %");
    if !a.ambient_ramping.replace(true) {
        let start = a.bindings.get(VCP_BRIGHTNESS).map_or(target as i32, i32::from);
        ramp(a, start);
    }
}

/// One step towards a target `distance` points away: a quarter of it, but 1 to 8 points (quick, yet in steps, and the
/// monitor is not flooded with writes).
fn ramp_step(distance: i32) -> i32 {
    distance.signum() * ((distance.abs() + 3) / 4).clamp(1, 8)
}

/// Moves the brightness to the target in small steps, so the change is smooth instead of a jump: a few points every
/// `RAMP_STEP`. The monitor (when it can take it) and the linked displays get every step; holding the slider, turning
/// the automation off or reaching the target ends the ramp.
fn ramp(a: &Rc<App>, start: i32) {
    let a = a.clone();
    let current = std::cell::Cell::new(start);
    glib::timeout_add_local(RAMP_STEP, move || {
        let target = a.ambient_target.get().map(i32::from);
        let Some(target) = target.filter(|_| a.cfg.borrow().auto_brightness && !bindings::pointer_down()) else {
            a.ambient_ramping.set(false);
            return glib::ControlFlow::Break;
        };
        let value = (current.get() + ramp_step(target - current.get())).clamp(0, 100);
        current.set(value);
        let value = value as u16;
        if monitor_free(&a) {
            a.bindings.show_local(&HashMap::from([(VCP_BRIGHTNESS, value)]));
            a.bindings.slider_change(VCP_BRIGHTNESS, value);
        } else {
            crate::backlight::follow(&a, value);
        }
        if current.get() == target {
            a.ambient_ramping.set(false);
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramp_steps_are_small_and_reach_the_target() {
        assert_eq!(ramp_step(0), 0);
        assert_eq!(ramp_step(1), 1);
        assert_eq!(ramp_step(-1), -1);
        assert_eq!(ramp_step(60), 8);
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
            assert!(percent >= last, "{lux}: {percent} < {last}");
            last = percent;
        }
        assert_eq!(percent_for_lux(0.0), 15);
        assert_eq!(percent_for_lux(150.0), 55);
        assert_eq!(percent_for_lux(-3.0), 15);
    }
}
