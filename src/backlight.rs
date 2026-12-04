//! Linked displays: the brightness slider of the app also sets the brightness of other screens, e.g. the built-in
//! display of a laptop (`/sys/class/backlight`). The write goes through systemd-logind (`SetBrightness` of the
//! user's session), so no root rights or udev rules are needed.

use crate::ui::bindings::Bindings;
use crate::monitor::VCP_BRIGHTNESS;
use crate::ui::translate::tr_pl;
use crate::App;
use adw::prelude::*;
use gtk4::{gio, glib};
use libadwaita as adw;
use std::rc::Rc;

const SYSFS: &str = "/sys/class/backlight";

/// A backlight the system exposes (the built-in display of a laptop, usually one).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Panel {
    pub name: String,
    pub max: u32,
}

/// Backlights found in sysfs, sorted by name; devices without a usable range are left out.
pub fn list() -> Vec<Panel> {
    let Ok(entries) = std::fs::read_dir(SYSFS) else { return Vec::new() };
    let mut panels: Vec<Panel> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let max = std::fs::read_to_string(entry.path().join("max_brightness")).ok()?.trim().parse().ok()?;
            (max > 0).then_some(Panel { name, max })
        })
        .collect();
    panels.sort_by(|a, b| a.name.cmp(&b.name));
    panels
}

/// Monitor brightness (0-100 %) as the raw value of a backlight. Never 0: that would switch the screen off.
pub fn raw_value(max: u32, percent: u16) -> u32 {
    ((max as u64 * percent.min(100) as u64 / 100) as u32).max(1)
}

/// Sets the brightness of the selected backlights to `percent`.
pub fn set_percent(names: &[String], percent: u16) {
    let panels = list();
    for name in names {
        let Some(panel) = panels.iter().find(|panel| &panel.name == name) else { continue };
        let value = raw_value(panel.max, percent);
        let name = name.clone();
        glib::spawn_future_local(async move {
            let result = async {
                let connection = gio::bus_get_future(gio::BusType::System).await?;
                connection
                    .call_future(
                        Some("org.freedesktop.login1"),
                        "/org/freedesktop/login1/session/auto",
                        "org.freedesktop.login1.Session",
                        "SetBrightness",
                        Some(&("backlight", name.as_str(), value).to_variant()),
                        None,
                        gio::DBusCallFlags::NONE,
                        -1,
                    )
                    .await
            }
            .await;
            if let Err(error) = result {
                log!("[linked] brightness of {name} not set: {error}");
            }
        });
    }
}

/// Sends the monitor brightness to the linked displays chosen in the settings.
pub fn follow(a: &App, percent: u16) {
    let linked = a.cfg.borrow().linked_backlights.clone();
    if !linked.is_empty() {
        set_percent(&linked, percent);
    }
}

/// Makes the brightness slider drive the linked displays and builds the list of switches.
pub fn setup(a: &Rc<App>) {
    let b: &Rc<Bindings> = &a.bindings;
    let tx = a.tx().clone();
    let app = Rc::downgrade(a);
    b.set_sender(VCP_BRIGHTNESS, move |value| {
        let _ = tx.send(crate::monitor::WorkerCmd::Set(VCP_BRIGHTNESS, value));
        if let Some(app) = app.upgrade() {
            follow(&app, value);
        }
    });
    rebuild(a);
}

/// Rebuilds the switches (one per backlight found); the group is hidden when the computer has no other display
/// with a backlight.
pub fn rebuild(a: &Rc<App>) {
    let lang = a.lang();
    let group: adw::PreferencesGroup = a.ui.get("linked_group");
    for row in a.linked_rows.borrow_mut().drain(..) {
        group.remove(&row);
    }
    let panels = list();
    group.set_visible(!panels.is_empty());
    let linked = a.cfg.borrow().linked_backlights.clone();
    for panel in panels {
        let row = adw::SwitchRow::builder()
            .title(tr_pl(&lang, "Wbudowany ekran"))
            .subtitle(glib::markup_escape_text(&panel.name))
            .active(linked.contains(&panel.name))
            .build();
        let a2 = a.clone();
        let name = panel.name.clone();
        row.connect_active_notify(move |row| {
            let on = row.is_active();
            a2.save_cfg(|cfg| {
                cfg.linked_backlights.retain(|linked| linked != &name);
                if on {
                    cfg.linked_backlights.push(name.clone());
                }
            });
        });
        group.add(&row);
        a.linked_rows.borrow_mut().push(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_value_scales_and_never_reaches_zero() {
        assert_eq!(raw_value(65535, 100), 65535);
        assert_eq!(raw_value(65535, 50), 32767);
        assert_eq!(raw_value(255, 0), 1);
        assert_eq!(raw_value(100, 250), 100);
    }
}
