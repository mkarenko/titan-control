//! The Scenes page: list, save/edit dialog, applying a scene (from the page and from the tray).

use crate::monitor::{self, WorkerCmd};
use crate::scenes::{self, SCENE_INPUTS, Scene};
use crate::ui::translate::tr_pl;
use crate::App;
use adw::prelude::*;
use gtk4::glib;
use libadwaita as adw;
use std::collections::HashMap;
use std::rc::Rc;

pub fn setup(a: &Rc<App>) {
    watch_schedule(a);
    let a2 = a.clone();
    a.ui.get::<adw::ButtonRow>("scene_save").connect_activated(move |_| open_dialog(&a2, None));
    rebuild(a);
}

/// Rebuilds the list of scenes (and the tray submenu) after a change of the scenes or of the language.
pub fn rebuild(a: &Rc<App>) {
    let lang = a.lang();
    let group: adw::PreferencesGroup = a.ui.get("scene_list");
    for row in a.scene_rows.borrow_mut().drain(..) {
        group.remove(&row);
    }
    let scenes = a.cfg.borrow().scenes.clone();
    group.set_description(if scenes.is_empty() { Some(tr_pl(&lang, "Brak zapisanych scen")) } else { None }.as_deref());
    let settings_word = tr_pl(&lang, "ustawień");
    for (index, scene) in scenes.iter().enumerate() {
        let row = adw::ActionRow::builder()
            .title(glib::markup_escape_text(&scene.name))
            .subtitle(glib::markup_escape_text(&scenes::summary(scene, &settings_word)))
            .activatable(true)
            .build();
        row.set_tooltip_text(Some(&tr_pl(&lang, "Zastosuj scenę")));
        for (icon, tooltip, action) in [
            ("titan-save-symbolic", "Zapisz w tej scenie bieżące ustawienia monitora", Action::UpdateValues),
            ("titan-edit-symbolic", "Nazwa, wejście, usuwanie", Action::Edit),
        ] {
            let button = gtk4::Button::builder()
                .icon_name(icon)
                .valign(gtk4::Align::Center)
                .tooltip_text(tr_pl(&lang, tooltip))
                .css_classes(["flat"])
                .build();
            let a2 = a.clone();
            button.connect_clicked(move |_| match action {
                Action::UpdateValues => update_values(&a2, index),
                Action::Edit => open_dialog(&a2, Some(index)),
            });
            row.add_suffix(&button);
        }
        let a2 = a.clone();
        row.connect_activated(move |_| apply(&a2, index));
        group.add(&row);
        a.scene_rows.borrow_mut().push(row);
    }
    if let Ok(mut names) = a.tray_scenes.lock() {
        *names = scenes.iter().map(|scene| scene.name.clone()).collect();
    }
    a.refresh_tray();
}

#[derive(Clone, Copy)]
enum Action {
    UpdateValues,
    Edit,
}

/// Applies a scene at its time of day while the app runs (a scene whose time passed while the app was not running is
/// not applied later: that would override what you set by hand).
fn watch_schedule(a: &Rc<App>) {
    let a = a.clone();
    glib::timeout_add_local(std::time::Duration::from_secs(15), move || {
        let Ok(now) = glib::DateTime::now_local() else { return glib::ControlFlow::Continue };
        let minute = (now.hour() * 60 + now.minute()) as u16;
        let key = now.to_unix() / 60;
        if a.scene_minute.replace(key) == key {
            return glib::ControlFlow::Continue;
        }
        let due: Vec<usize> = a
            .cfg
            .borrow()
            .scenes
            .iter()
            .enumerate()
            .filter(|(_, scene)| scene.at == Some(minute))
            .map(|(index, _)| index)
            .collect();
        for index in due {
            apply(&a, index);
        }
        glib::ControlFlow::Continue
    });
}

/// Applies a scene: the screen shows its values at once, the worker writes them in the order the monitor accepts.
pub fn apply(a: &Rc<App>, index: usize) {
    let Some(scene) = a.cfg.borrow().scenes.get(index).cloned() else { return };
    if a.ui.get::<adw::Banner>("monitor_banner").is_revealed() {
        log!("[scene] \"{}\" not applied: the monitor does not answer", scene.name);
        return;
    }
    log!("[scene] applying \"{}\"", scene.name);
    let values: HashMap<u8, u16> = scene.values.iter().map(|(code, value)| (*code, *value)).collect();
    if values.contains_key(&monitor::VCP_MODE) {
        crate::start_profile_load(a);
    }
    a.bindings.show_local(&values);
    if let Some(brightness) = values.get(&monitor::VCP_BRIGHTNESS) {
        crate::backlight::follow(a, *brightness);
    }
    let _ = a.tx().send(WorkerCmd::ApplyScene { writes: scenes::ordered_writes(&scene.values), input: scene.input });
    if values.contains_key(&monitor::VCP_HDR) {
        crate::sync_system_hdr(a);
    }
}

/// Replaces the values of a scene with the monitor's current ones (name and input stay).
fn update_values(a: &Rc<App>, index: usize) {
    let values = scenes::capture(&a.bindings.state());
    a.save_cfg(|cfg| {
        if let Some(scene) = cfg.scenes.get_mut(index) {
            scene.values = values;
        }
    });
    rebuild(a);
}

/// Dialog for a new scene (`None`) or for the name and input of an existing one; an existing scene can be deleted.
fn open_dialog(a: &Rc<App>, existing: Option<usize>) {
    let lang = a.lang();
    let current: Option<Scene> = existing.and_then(|index| a.cfg.borrow().scenes.get(index).cloned());

    let name_row = adw::EntryRow::builder()
        .title(tr_pl(&lang, "Nazwa"))
        .text(current.as_ref().map(|scene| scene.name.as_str()).unwrap_or_default())
        .build();
    let labels: Vec<String> = SCENE_INPUTS.iter().map(|(label, _)| tr_pl(&lang, label)).collect();
    let label_refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let selected = current
        .as_ref()
        .and_then(|scene| SCENE_INPUTS.iter().position(|(_, value)| *value == scene.input))
        .unwrap_or(0) as u32;
    let input_row = adw::ComboRow::builder()
        .title(tr_pl(&lang, "Przełącz wejście na końcu"))
        .model(&gtk4::StringList::new(&label_refs))
        .selected(selected)
        .build();
    let time_row = adw::EntryRow::builder()
        .title(tr_pl(&lang, "Zastosuj automatycznie o godzinie (GG:MM, puste = tylko ręcznie)"))
        .text(current.as_ref().and_then(|scene| scene.at).map(scenes::format_time).unwrap_or_default())
        .build();
    let list = gtk4::ListBox::builder()
        .selection_mode(gtk4::SelectionMode::None)
        .css_classes(["boxed-list"])
        .build();
    list.append(&name_row);
    list.append(&input_row);
    list.append(&time_row);

    let heading = tr_pl(&lang, if existing.is_some() { "Edytuj scenę" } else { "Nowa scena" });
    let dialog = adw::AlertDialog::new(Some(&heading), None);
    dialog.set_extra_child(Some(&list));
    dialog.add_response("cancel", &tr_pl(&lang, "Anuluj"));
    if existing.is_some() {
        dialog.add_response("delete", &tr_pl(&lang, "Usuń"));
        dialog.set_response_appearance("delete", adw::ResponseAppearance::Destructive);
    }
    dialog.add_response("save", &tr_pl(&lang, "Zapisz"));
    dialog.set_response_appearance("save", adw::ResponseAppearance::Suggested);
    dialog.set_default_response(Some("save"));
    dialog.set_close_response("cancel");

    let a2 = a.clone();
    dialog.connect_response(None, move |_, response| {
        match response {
            "save" => {
                let typed = name_row.text().trim().to_string();
                let input = SCENE_INPUTS.get(input_row.selected() as usize).and_then(|(_, value)| *value);
                let at = scenes::parse_time(&time_row.text());
                match existing {
                    Some(index) => a2.save_cfg(|cfg| {
                        if let Some(scene) = cfg.scenes.get_mut(index) {
                            if !typed.is_empty() {
                                scene.name = typed.clone();
                            }
                            scene.input = input;
                            scene.at = at;
                        }
                    }),
                    None => {
                        let count = a2.cfg.borrow().scenes.len() + 1;
                        let name = if typed.is_empty() { format!("{} {count}", tr_pl(&a2.lang(), "Scena")) } else { typed };
                        let values = scenes::capture(&a2.bindings.state());
                        a2.save_cfg(|cfg| cfg.scenes.push(Scene { name, values, input, at }));
                    }
                }
            }
            "delete" => {
                if let Some(index) = existing {
                    a2.save_cfg(|cfg| {
                        if index < cfg.scenes.len() {
                            cfg.scenes.remove(index);
                        }
                    });
                }
            }
            _ => return,
        }
        rebuild(&a2);
    });
    dialog.present(Some(&a.ui.window));
}
