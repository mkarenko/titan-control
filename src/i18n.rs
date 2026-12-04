//! Languages of the app: the same 22 as the monitor's OSD (in another order).
//!
//! The window texts are written in Polish (`window.blp`) and translated at runtime (`ui/translate.rs`); texts built
//! in code use the keys below. English is the base for every other language: `src/lang/<code>.tsv` holds one
//! `English text<TAB>translation` per line, and a text without a line stays in English.

use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum AppLang {
    EN,
    PL,
    DE,
    ES,
    FR,
    UA,
    IT,
    PT,
    PtBr,
    NL,
    FI,
    EL,
    TR,
    RU,
    JA,
    KO,
    ZhCn,
    ZhTw,
    AR,
    HI,
    TH,
    VI,
}

/// A language: id saved in the settings (never changes), file code, name in its own language, locale for GTK.
pub struct LangInfo {
    pub lang: AppLang,
    pub id: u32,
    pub code: &'static str,
    pub native: &'static str,
    pub locale: &'static str,
}

/// In the order of the language list in Preferences (alphabetical by English name). Ids 0-5 are those of the first
/// versions of the app (they stay, saved settings use them).
pub const LANGUAGES: &[LangInfo] = &[
    LangInfo { lang: AppLang::AR, id: 18, code: "ar", native: "العربية", locale: "ar" },
    LangInfo { lang: AppLang::ZhCn, id: 16, code: "zh_CN", native: "简体中文", locale: "zh_CN:zh" },
    LangInfo { lang: AppLang::ZhTw, id: 17, code: "zh_TW", native: "繁體中文", locale: "zh_TW:zh" },
    LangInfo { lang: AppLang::NL, id: 9, code: "nl", native: "Nederlands", locale: "nl_NL:nl" },
    LangInfo { lang: AppLang::EN, id: 0, code: "en", native: "English", locale: "en_US:en" },
    LangInfo { lang: AppLang::FI, id: 10, code: "fi", native: "Suomi", locale: "fi_FI:fi" },
    LangInfo { lang: AppLang::FR, id: 4, code: "fr", native: "Français", locale: "fr_FR:fr" },
    LangInfo { lang: AppLang::DE, id: 2, code: "de", native: "Deutsch", locale: "de_DE:de" },
    LangInfo { lang: AppLang::EL, id: 11, code: "el", native: "Ελληνικά", locale: "el_GR:el" },
    LangInfo { lang: AppLang::HI, id: 19, code: "hi", native: "हिन्दी", locale: "hi_IN:hi" },
    LangInfo { lang: AppLang::IT, id: 6, code: "it", native: "Italiano", locale: "it_IT:it" },
    LangInfo { lang: AppLang::JA, id: 14, code: "ja", native: "日本語", locale: "ja_JP:ja" },
    LangInfo { lang: AppLang::KO, id: 15, code: "ko", native: "한국어", locale: "ko_KR:ko" },
    LangInfo { lang: AppLang::PL, id: 1, code: "pl", native: "Polski", locale: "pl_PL:pl" },
    LangInfo { lang: AppLang::PT, id: 7, code: "pt", native: "Português", locale: "pt_PT:pt" },
    LangInfo { lang: AppLang::PtBr, id: 8, code: "pt_BR", native: "Português (Brasil)", locale: "pt_BR:pt" },
    LangInfo { lang: AppLang::RU, id: 13, code: "ru", native: "Русский", locale: "ru_RU:ru" },
    LangInfo { lang: AppLang::ES, id: 3, code: "es", native: "Español", locale: "es_ES:es" },
    LangInfo { lang: AppLang::TH, id: 20, code: "th", native: "ไทย", locale: "th_TH:th" },
    LangInfo { lang: AppLang::TR, id: 12, code: "tr", native: "Türkçe", locale: "tr_TR:tr" },
    LangInfo { lang: AppLang::UA, id: 5, code: "uk", native: "Українська", locale: "uk_UA:uk" },
    LangInfo { lang: AppLang::VI, id: 21, code: "vi", native: "Tiếng Việt", locale: "vi_VN:vi" },
];

pub fn info(lang: AppLang) -> &'static LangInfo {
    LANGUAGES.iter().find(|info| info.lang == lang).expect("every language is in LANGUAGES")
}

/// The language of the system (`LC_ALL`, `LC_MESSAGES` or `LANG`, e.g. `pt_BR.UTF-8`); English when unknown.
pub fn detect_system_lang() -> AppLang {
    let locale = ["LC_ALL", "LC_MESSAGES", "LANG"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.is_empty() && value != "C" && value != "POSIX")
        .unwrap_or_default()
        .to_lowercase();
    let starts = |prefixes: &[&str]| prefixes.iter().any(|prefix| locale.starts_with(prefix));
    if starts(&["pt_br"]) {
        AppLang::PtBr
    } else if starts(&["zh_tw", "zh_hk", "zh_hant"]) {
        AppLang::ZhTw
    } else {
        LANGUAGES
            .iter()
            .find(|info| {
                let code = info.code.to_lowercase();
                code != "pt_br" && code != "zh_tw" && locale.split(['_', '.', '@']).next() == code.split('_').next()
            })
            .map(|info| info.lang)
            .unwrap_or(AppLang::EN)
    }
}

pub fn lang_from_index(id: u32) -> AppLang {
    LANGUAGES.iter().find(|info| info.id == id).map(|info| info.lang).unwrap_or(AppLang::EN)
}

const TABLES: &[(AppLang, &str)] = &[
    (AppLang::AR, include_str!("lang/ar.tsv")),
    (AppLang::ZhCn, include_str!("lang/zh_CN.tsv")),
    (AppLang::ZhTw, include_str!("lang/zh_TW.tsv")),
    (AppLang::NL, include_str!("lang/nl.tsv")),
    (AppLang::FI, include_str!("lang/fi.tsv")),
    (AppLang::FR, include_str!("lang/fr.tsv")),
    (AppLang::DE, include_str!("lang/de.tsv")),
    (AppLang::EL, include_str!("lang/el.tsv")),
    (AppLang::HI, include_str!("lang/hi.tsv")),
    (AppLang::IT, include_str!("lang/it.tsv")),
    (AppLang::JA, include_str!("lang/ja.tsv")),
    (AppLang::KO, include_str!("lang/ko.tsv")),
    (AppLang::PT, include_str!("lang/pt.tsv")),
    (AppLang::PtBr, include_str!("lang/pt_BR.tsv")),
    (AppLang::RU, include_str!("lang/ru.tsv")),
    (AppLang::ES, include_str!("lang/es.tsv")),
    (AppLang::TH, include_str!("lang/th.tsv")),
    (AppLang::TR, include_str!("lang/tr.tsv")),
    (AppLang::UA, include_str!("lang/uk.tsv")),
    (AppLang::VI, include_str!("lang/vi.tsv")),
];

type Table = HashMap<&'static str, &'static str>;

fn tables() -> &'static HashMap<AppLang, Table> {
    static CELL: OnceLock<HashMap<AppLang, Table>> = OnceLock::new();
    CELL.get_or_init(|| {
        TABLES
            .iter()
            .map(|(lang, text)| {
                let table = text
                    .lines()
                    .filter(|line| !line.starts_with('#'))
                    .filter_map(|line| line.split_once('\t'))
                    .collect();
                (*lang, table)
            })
            .collect()
    })
}

/// The translation of an English text into `lang` (`None` for English, Polish and texts without a translation).
pub fn other(lang: AppLang, english: &str) -> Option<&'static str> {
    tables().get(&lang)?.get(english).copied()
}

/// Whether the other languages have a translation for this English text (window texts that are already in English).
pub fn is_english_text(text: &str) -> bool {
    tables().values().next().is_some_and(|table| table.contains_key(text))
}

pub fn tr(lang: &AppLang, key: &str) -> String {
    match lang {
        AppLang::PL => tr_pl(key),
        AppLang::EN => tr_en(key),
        _ => {
            let english = tr_en(key);
            other(*lang, &english).map(str::to_string).unwrap_or(english)
        }
    }
}

fn tr_en(key: &str) -> String {
    match key {
        // Power
        "power_off" => "Turn off",

        // Reset
        "reset_btn" => "Reset",
        "cancel_btn" => "Cancel",
        "confirm_reset_colors_title" => "Reset colors?",
        "confirm_reset_colors_body" => "The colors return to their factory values (color temperature: Warm).",
        "confirm_reset_settings_title" => "Reset brightness and contrast?",
        "confirm_reset_settings_body" => "Brightness and contrast return to their factory values (90 / 50).",
        "confirm_reset_factory_title" => "Restore factory settings?",
        "confirm_reset_factory_body" => "All monitor settings return to their factory values.",
        "confirm_power_off_title" => "Turn the monitor off?",
        "confirm_power_off_body" => "Only the monitor's power button turns it on again.",

        // Profiles
        "brightness" => "Brightness",
        "contrast" => "Contrast",
        "sharpness" => "Sharpness",
        "shadow_balance" => "Shadow Balance",
        "cr_enhance" => "CR Enhance",
        "color_enhance" => "Color Enhance",
        "super_res" => "Super Res",
        "dcr" => "DCR",
        "low_blue_light" => "Low Blue Light",
        "color_temp_profile" => "Color temperature",
        "rgb_gain" => "RGB",
        "red" => "Red",
        "green" => "Green",
        "blue" => "Blue",
        "axis_red" => "Red",
        "axis_green" => "Green",
        "axis_blue" => "Blue",
        "axis_cyan" => "Cyan",
        "axis_magenta" => "Magenta",
        "axis_yellow" => "Yellow",
        "hdr" => "HDR",
        "input_source" => "Input source",
        "gamma" => "Gamma",
        "night_vision" => "Night Vision",
        "dynamic_od" => "Dynamic OD",
        "hue" => "Hue",
        "saturation" => "Saturation",

        // Gaming - Game Aid
        "screen_size" => "Screen size (DualMode)",
        "fps_counter" => "FPS/Hz counter",
        "crosshair" => "Crosshair",
        "stopwatch" => "Stopwatch",
        "game_time" => "Game time",
        "magnifier" => "Magnifier",
        "hawkeye" => "Hawkeye Vision",

        // Gaming - Picture Enhance
        "adaptive_sync" => "Adaptive-Sync",
        "local_dimming" => "Local dimming",
        "dyds" => "DyDs",
        "halo_control" => "Halo Control",

        // Splash / Tray
        "splash_searching" => "Searching for monitor...",
        "splash_detecting_monitors" => "Detecting monitors...",
        "splash_searching_monitors" => "Searching for monitors...",
        "splash_loading_cached" => "Loading cached settings...",
        "splash_reading_profile" => "Reading the picture profile...",
        "splash_waiting" => "Waiting for the monitor...",
        "tray_show" => "Show",
        "tray_hide" => "Hide",
        "tray_quit" => "Quit",
        "tray_scenes" => "Scenes",
        "tray_sliders" => "Sliders",
        "tray_options" => "Options",
        "tray_toggles" => "Toggles",

        _ => key,
    }
    .into()
}

fn tr_pl(key: &str) -> String {
    match key {
        // Power
        "power_off" => "Wyłącz",

        // Reset
        "reset_btn" => "Resetuj",
        "cancel_btn" => "Anuluj",
        "confirm_reset_colors_title" => "Zresetować kolory?",
        "confirm_reset_colors_body" => "Kolory wrócą do wartości fabrycznych (temperatura barwowa: Warm).",
        "confirm_reset_settings_title" => "Zresetować jasność i kontrast?",
        "confirm_reset_settings_body" => "Jasność i kontrast wrócą do wartości fabrycznych (90 / 50).",
        "confirm_reset_factory_title" => "Przywrócić ustawienia fabryczne?",
        "confirm_reset_factory_body" => "Wszystkie ustawienia monitora wrócą do wartości fabrycznych.",
        "confirm_power_off_title" => "Wyłączyć monitor?",
        "confirm_power_off_body" => "Włączysz go ponownie tylko przyciskiem zasilania na monitorze.",

        // Profiles
        "brightness" => "Jasność",
        "contrast" => "Kontrast",
        "sharpness" => "Ostrość",
        "shadow_balance" => "Shadow Balance",
        "cr_enhance" => "CR Enhance",
        "color_enhance" => "Color Enhance",
        "super_res" => "Super Res",
        "dcr" => "DCR",
        "low_blue_light" => "Low Blue Light",
        "color_temp_profile" => "Temperatura barwowa",
        "rgb_gain" => "RGB",
        "red" => "Czerwony (R)",
        "green" => "Zielony (G)",
        "blue" => "Niebieski (B)",
        "axis_red" => "Czerwony (R)",
        "axis_green" => "Zielony (G)",
        "axis_blue" => "Niebieski (B)",
        "axis_cyan" => "Cyjan (C)",
        "axis_magenta" => "Magenta (M)",
        "axis_yellow" => "Żółty (Y)",
        "hdr" => "HDR",
        "input_source" => "Źródło sygnału",
        "gamma" => "Gamma",
        "night_vision" => "Night Vision",
        "dynamic_od" => "Dynamic OD",
        "hue" => "Odcień",
        "saturation" => "Nasycenie",

        // Gaming - Game Aid
        "screen_size" => "Rozmiar ekranu (DualMode)",
        "fps_counter" => "Licznik FPS/Hz",
        "crosshair" => "Celownik",
        "stopwatch" => "Stoper",
        "game_time" => "Czas gry",
        "magnifier" => "Lupa",
        "hawkeye" => "Hawkeye Vision",

        // Gaming - Picture Enhance
        "adaptive_sync" => "Adaptive-Sync",
        "local_dimming" => "Lokalne przyciemnianie",
        "dyds" => "DyDs",
        "halo_control" => "Halo Control",

        // Splash / Tray
        "splash_searching" => "Szukam monitora...",
        "splash_detecting_monitors" => "Wykrywam monitory...",
        "splash_searching_monitors" => "Szukam monitorów...",
        "splash_loading_cached" => "Wczytuję zapisane ustawienia...",
        "splash_reading_profile" => "Odczytuję profil obrazu...",
        "splash_waiting" => "Czekam na monitor...",
        "tray_show" => "Pokaż",
        "tray_hide" => "Ukryj",
        "tray_quit" => "Wyjdź",
        "tray_scenes" => "Sceny",
        "tray_sliders" => "Suwaki",
        "tray_options" => "Opcje",
        "tray_toggles" => "Przełączniki",

        _ => return tr_en(key),
    }
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn every_language_translates_the_same_texts() {
        let keys = |text: &str| -> BTreeSet<String> {
            text.lines().filter(|line| !line.starts_with('#')).filter_map(|line| line.split_once('\t')).map(|(key, _)| key.to_string()).collect()
        };
        let reference = keys(TABLES[0].1);
        assert!(reference.len() > 200);
        for (lang, text) in TABLES {
            let own = keys(text);
            assert_eq!(own, reference, "{lang:?} differs from the other tables");
            let lines = text.lines().filter(|line| !line.starts_with('#')).count();
            assert_eq!(lines, reference.len(), "{lang:?} has duplicate lines");
            assert!(text.lines().filter(|line| !line.starts_with('#')).all(|line| line.split_once('\t').is_some_and(|(_, tr)| !tr.trim().is_empty())));
        }
    }

    #[test]
    fn every_language_is_listed_once_with_its_own_table() {
        let mut ids: Vec<u32> = LANGUAGES.iter().map(|info| info.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 22);
        for info in LANGUAGES {
            assert_eq!(lang_from_index(info.id), info.lang);
            let has_table = TABLES.iter().any(|(lang, _)| *lang == info.lang);
            assert_eq!(has_table, !matches!(info.lang, AppLang::EN | AppLang::PL), "{}", info.code);
        }
    }

    #[test]
    fn translations_are_found() {
        assert_eq!(other(AppLang::DE, "Brightness"), Some("Helligkeit"));
        assert_eq!(other(AppLang::JA, "Brightness"), Some("明るさ"));
        assert_eq!(other(AppLang::EN, "Brightness"), None);
        assert_eq!(tr(&AppLang::PtBr, "brightness"), "Brilho");
        assert_eq!(tr(&AppLang::DE, "no_such_key"), "no_such_key");
    }
}
