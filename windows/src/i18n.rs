//! Translations.
//!
//! The user interface sources are Polish, like the Linux application's Blueprint files: a text is looked up in the
//! Polish → English dictionary below and returned unchanged for Polish. Every other language starts from that English
//! text and looks it up in the tables the Linux application uses (`src/lang/<code>.tsv`, one `English<TAB>translation`
//! per line); a text without a line there stays in English.

use std::collections::HashMap;
use std::sync::OnceLock;

/// The languages of the Linux application (the 22 of the monitor's OSD).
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

/// A language: id saved in the settings (the same ids as the Linux application), its name in its own language, the
/// Windows primary language id and its translation table.
pub struct LangInfo {
    pub lang: AppLang,
    pub id: u32,
    pub native: &'static str,
    primary: u16,
    table: &'static str,
}

/// In the order of the language list in Preferences (alphabetical by English name), like on Linux.
pub const LANGUAGES: &[LangInfo] = &[
    LangInfo { lang: AppLang::AR, id: 18, native: "العربية", primary: 0x01, table: include_str!("../../src/lang/ar.tsv") },
    LangInfo { lang: AppLang::ZhCn, id: 16, native: "简体中文", primary: 0x04, table: include_str!("../../src/lang/zh_CN.tsv") },
    LangInfo { lang: AppLang::ZhTw, id: 17, native: "繁體中文", primary: 0x04, table: include_str!("../../src/lang/zh_TW.tsv") },
    LangInfo { lang: AppLang::NL, id: 9, native: "Nederlands", primary: 0x13, table: include_str!("../../src/lang/nl.tsv") },
    LangInfo { lang: AppLang::EN, id: 0, native: "English", primary: 0x09, table: "" },
    LangInfo { lang: AppLang::FI, id: 10, native: "Suomi", primary: 0x0B, table: include_str!("../../src/lang/fi.tsv") },
    LangInfo { lang: AppLang::FR, id: 4, native: "Français", primary: 0x0C, table: include_str!("../../src/lang/fr.tsv") },
    LangInfo { lang: AppLang::DE, id: 2, native: "Deutsch", primary: 0x07, table: include_str!("../../src/lang/de.tsv") },
    LangInfo { lang: AppLang::EL, id: 11, native: "Ελληνικά", primary: 0x08, table: include_str!("../../src/lang/el.tsv") },
    LangInfo { lang: AppLang::HI, id: 19, native: "हिन्दी", primary: 0x39, table: include_str!("../../src/lang/hi.tsv") },
    LangInfo { lang: AppLang::IT, id: 6, native: "Italiano", primary: 0x10, table: include_str!("../../src/lang/it.tsv") },
    LangInfo { lang: AppLang::JA, id: 14, native: "日本語", primary: 0x11, table: include_str!("../../src/lang/ja.tsv") },
    LangInfo { lang: AppLang::KO, id: 15, native: "한국어", primary: 0x12, table: include_str!("../../src/lang/ko.tsv") },
    LangInfo { lang: AppLang::PL, id: 1, native: "Polski", primary: 0x15, table: "" },
    LangInfo { lang: AppLang::PT, id: 7, native: "Português", primary: 0x16, table: include_str!("../../src/lang/pt.tsv") },
    LangInfo { lang: AppLang::PtBr, id: 8, native: "Português (Brasil)", primary: 0x16, table: include_str!("../../src/lang/pt_BR.tsv") },
    LangInfo { lang: AppLang::RU, id: 13, native: "Русский", primary: 0x19, table: include_str!("../../src/lang/ru.tsv") },
    LangInfo { lang: AppLang::ES, id: 3, native: "Español", primary: 0x0A, table: include_str!("../../src/lang/es.tsv") },
    LangInfo { lang: AppLang::TH, id: 20, native: "ไทย", primary: 0x1E, table: include_str!("../../src/lang/th.tsv") },
    LangInfo { lang: AppLang::TR, id: 12, native: "Türkçe", primary: 0x1F, table: include_str!("../../src/lang/tr.tsv") },
    LangInfo { lang: AppLang::UA, id: 5, native: "Українська", primary: 0x22, table: include_str!("../../src/lang/uk.tsv") },
    LangInfo { lang: AppLang::VI, id: 21, native: "Tiếng Việt", primary: 0x2A, table: include_str!("../../src/lang/vi.tsv") },
];

fn info(lang: AppLang) -> &'static LangInfo {
    LANGUAGES.iter().find(|info| info.lang == lang).expect("every language is in LANGUAGES")
}

/// The language of the Windows user interface; English when the app has no such language.
pub fn detect_system_lang() -> AppLang {
    lang_for_langid(unsafe { user_ui_language() })
}

/// Language for a Windows LANGID: the primary language in the low 10 bits, the sublanguage above them.
fn lang_for_langid(langid: u16) -> AppLang {
    let (primary, sub) = (langid & 0x03FF, langid >> 10);
    match (primary, sub) {
        // Chinese: Taiwan, Hong Kong and Macau use the traditional script.
        (0x04, 0x01 | 0x03 | 0x05) => AppLang::ZhTw,
        (0x04, _) => AppLang::ZhCn,
        // Portuguese: sublanguage 1 is Brazil.
        (0x16, 0x01) => AppLang::PtBr,
        (0x16, _) => AppLang::PT,
        _ => LANGUAGES.iter().find(|info| info.primary == primary).map_or(AppLang::EN, |info| info.lang),
    }
}

/// LANGID of the user interface language, read through `kernel32!GetUserDefaultUILanguage`.
unsafe fn user_ui_language() -> u16 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetUserDefaultUILanguage() -> u16;
    }
    unsafe { GetUserDefaultUILanguage() }
}

/// Id saved in the settings for a language.
pub fn lang_index(lang: &AppLang) -> u32 {
    info(*lang).id
}

/// Language of a saved id; English for an unknown id.
pub fn lang_from_index(index: u32) -> AppLang {
    LANGUAGES.iter().find(|info| info.id == index).map_or(AppLang::EN, |info| info.lang)
}

/// Translation of a Polish source text.
pub fn tr(lang: &AppLang, source: &str) -> String {
    match lang {
        AppLang::PL => source.to_string(),
        AppLang::EN => english(source).unwrap_or(source).to_string(),
        other => {
            let english = english(source).unwrap_or(source);
            translated(*other, english).unwrap_or(english).to_string()
        }
    }
}

fn english(source: &str) -> Option<&'static str> {
    PL_EN.iter().find(|(pl, _)| *pl == source).map(|(_, en)| *en)
}

type Table = HashMap<&'static str, &'static str>;

/// Translation of an English text from the language's table (read once).
fn translated(lang: AppLang, english: &str) -> Option<&'static str> {
    if lang == AppLang::RU {
        if let Some(entry) = RU_WINDOWS.iter().find(|(key, _)| *key == english) {
            return Some(entry.1);
        }
    }
    static TABLES: OnceLock<HashMap<AppLang, Table>> = OnceLock::new();
    let tables = TABLES.get_or_init(|| LANGUAGES.iter().map(|info| (info.lang, parse_table(info.table))).collect());
    tables.get(&lang)?.get(english).copied()
}

fn parse_table(text: &'static str) -> Table {
    text.lines()
        .filter(|line| !line.starts_with('#'))
        .filter_map(|line| line.split_once('\t'))
        .filter(|(_, translation)| !translation.is_empty())
        .collect()
}

/// Polish source → English. The first part is the dictionary of the Linux user interface
/// (`src/ui/translate.rs`), the second part covers texts that only the Windows build shows.
const PL_EN: &[(&str, &str)] = &[
    // ── window, tabs ──
    ("Titan Control", "Titan Control"),
    ("Menu główne", "Main menu"),
    ("Odśwież informacje i ustawienia z monitora", "Read the monitor info and settings again"),
    ("Przegląd", "Overview"),
    ("Łączenie z monitorem…", "Connecting to the monitor…"),
    ("Tryb obrazu", "Picture mode"),
    ("Gaming", "Gaming"),
    ("Wejścia i dźwięk", "Inputs and audio"),
    ("Oświetlenie", "Lighting"),
    ("Monitor", "Monitor"),
    // ── picture mode ──
    ("Jasność", "Brightness"),
    ("Kontrast", "Contrast"),
    ("Głośność", "Volume"),
    ("Wycisz", "Mute"),
    ("Źródło sygnału", "Input source"),
    ("Oświetlenie LED", "LED lighting"),
    ("Blokada OSD", "OSD lock"),
    ("Aktywny tryb", "Active mode"),
    ("Ustawienia trybu", "Mode settings"),
    ("Domyślne", "Default"),
    ("Własne", "Custom"),
    ("Podstawowe", "Basic"),
    ("Ostrość", "Sharpness"),
    ("Dynamiczny kontrast", "Dynamic contrast"),
    ("Lokalne przyciemnianie", "Local dimming"),
    ("Tylko przy włączonym lokalnym przyciemnianiu", "Only with local dimming on"),
    ("Kolor", "Color"),
    ("Edytowalne tylko dla profili User 1–3", "Editable only for User 1–3"),
    ("Czerwony (R)", "Red (R)"),
    ("Zielony (G)", "Green (G)"),
    ("Niebieski (B)", "Blue (B)"),
    ("Kolor 6-osiowy", "6-axis color"),
    ("Temperatura barwowa", "Color temperature"),
    ("Efekty", "Effects"),
    (
        "W KDE Plasma (Wayland) włącza i wyłącza też HDR w systemie. Z firmware 2025-09-20 przy HDR włączonym w monitorze i w systemie zablokowane są: tryb obrazu, jasność, kontrast, DCR, Low Blue Light, Color Enhance, CR Enhance, Shadow Balance, Night Vision, DyDs, wyłączenie lokalnego przyciemniania, zakres RGB i lupa",
        "On KDE Plasma (Wayland) it also turns HDR on and off in the system. With firmware 2025-09-20, while HDR is on in both the monitor and the system, these are locked: picture mode, brightness, contrast, DCR, Low Blue Light, Color Enhance, CR Enhance, Shadow Balance, Night Vision, DyDs, turning local dimming off, RGB range and the magnifier",
    ),
    ("Niedostępna przy włączonym Adaptive-Sync", "Not available while Adaptive-Sync is on"),
    (
        "Eyeshield Reminder. Przez DDC można je tylko włączyć (co 30 min) lub wyłączyć; inny odstęp ustawisz w OSD",
        "Eyeshield Reminder. Over DDC it can only be turned on (every 30 min) or off; set another interval in the OSD",
    ),
    ("Podświetlenie", "Backlight"),
    ("Odcień (Hue)", "Hue"),
    ("Cyjan (C)", "Cyan (C)"),
    ("Magenta (M)", "Magenta (M)"),
    ("Żółty (Y)", "Yellow (Y)"),
    ("Nasycenie (Saturation)", "Saturation"),
    (
        "Przy włączonym Color Enhance nasycenie ustawia on sam: suwaki pokazują wartości dla jego poziomu i są zablokowane",
        "While Color Enhance is on it sets the saturation itself: the sliders show the values for its level and are locked",
    ),
    // ── gaming ──
    ("Wydajność", "Performance"),
    ("Rozmiar ekranu (DualMode)", "Screen size (DualMode)"),
    ("Nakładki", "Overlays"),
    ("Licznik FPS/Hz", "FPS/Hz counter"),
    ("Pozycja", "Position"),
    ("Prawy górny", "Top right"),
    ("Lewy górny", "Top left"),
    ("Prawy dolny", "Bottom right"),
    ("Lewy dolny", "Bottom left"),
    ("Celownik", "Crosshair"),
    ("Kształt", "Shape"),
    ("Czerwony", "Red"),
    ("Żółty", "Yellow"),
    ("Zielony", "Green"),
    ("Cyjan", "Cyan"),
    ("Niebieski", "Blue"),
    ("Fioletowy", "Purple"),
    ("Biały", "White"),
    ("Kolorowy (tylko Breathe i Plain Water)", "Colorful (Breathe and Plain Water only)"),
    ("Stoper", "Stopwatch"),
    ("Czas (min)", "Time (min)"),
    ("Czas gry", "Game time"),
    ("Lupa", "Magnifier"),
    ("Powiększenie", "Zoom"),
    ("Rozmiar", "Size"),
    ("Mały", "Small"),
    ("Średni", "Medium"),
    ("Duży", "Large"),
    ("Środek", "Center"),
    ("Poziom", "Level"),
    // ── overview ──
    ("Tryb wyświetlania", "Display mode"),
    ("Rozdzielczość", "Resolution"),
    ("Odświeżanie", "Refresh rate"),
    ("Skalowanie", "Scaling"),
    ("Obraz monitora", "Monitor picture"),
    ("Proporcje obrazu", "Aspect ratio"),
    (
        "Skalowanie sygnału wejściowego przez monitor. Proporcja 21:9 wymaga szerokiego trybu ekranu (np. 3K Wide), którego monitor nie przyjmuje przez DDC",
        "How the monitor scales the input signal. 21:9 needs a wide screen mode (e.g. 3K Wide), which the monitor does not accept over DDC",
    ),
    ("Panoramiczny", "Wide screen"),
    // ── monitor page ──
    ("Monitor nie zgłasza pakietu, wybierz ręcznie. Z pakietem 2025-09-20 DyDs działa razem z Adaptive-Sync", "The monitor does not report the package, choose it yourself. With the 2025-09-20 package DyDs works together with Adaptive-Sync"),
    ("O programie", "About"),
    ("Pokaż plik logu", "Show the log file"),
    ("Strona programu", "Website"),
    ("Zgłoś błąd", "Report a bug"),
    ("Sygnał", "Signal"),
    ("Zakres RGB (Output Range)", "RGB range (Output Range)"),
    ("Ograniczony", "Limited"),
    ("Pełny", "Full"),
    ("Hub USB", "USB hub"),
    ("Który port upstream obsługuje porty USB monitora", "Which upstream port serves the monitor's USB ports"),
    ("Obraz w obrazie", "Picture in picture"),
    (
        "Przy włączonym PIP/PBP monitor wyłącza m.in. DCR, HDR, Adaptive-Sync, DyDs i nakładki gamingowe",
        "With PIP/PBP on, the monitor disables DCR, HDR, Adaptive-Sync, DyDs, gaming overlays and more",
    ),
    ("Tryb", "Mode"),
    ("Wyłączony", "Off"),
    ("PIP (obraz w obrazie)", "PIP (picture in picture)"),
    ("Źródło podrzędne", "Secondary source"),
    ("Tylko w trybie PIP", "PIP mode only"),
    ("Zamień obrazy", "Swap pictures"),
    ("Resetuj ustawienia PIP", "Reset PIP settings"),
    ("Dźwięk", "Audio"),
    ("Źródło dźwięku", "Audio source"),
    ("Dźwięk przy włączonym PIP/PBP; dostępne tylko podłączone wejścia", "Sound while PIP/PBP is on; only connected inputs are available"),
    ("Podświetlenie LED", "LED backlight"),
    ("Efekt", "Effect"),
    ("Star – tylko kolor · Colorful Pearls – bez ustawień", "Star – color only · Colorful Pearls – no settings"),
    ("Intensywność", "Strength"),
    ("Mocna", "Highest"),
    ("Delikatna", "Soft"),
    ("Kolory przód / tył", "Front / rear colors"),
    ("Tylko dla efektu Colorful Water", "Colorful Water effect only"),
    ("Przód", "Front"),
    ("Tył", "Rear"),
    ("Dioda zasilania", "Power LED"),
    ("Jasność diody", "LED brightness"),
    ("Menu OSD", "OSD menu"),
    ("Blokuje przyciski menu na monitorze", "Locks the menu buttons on the monitor"),
    ("Blokada przycisków skrótów", "Shortcut button lock"),
    ("Blokuje przyciski 2 i 3 (Custom 1 / Custom 2)", "Locks buttons 2 and 3 (Custom 1 / Custom 2)"),
    ("Język", "Language"),
    ("Chiński (uproszczony)", "Chinese (simplified)"),
    ("Angielski", "English"),
    ("Francuski", "French"),
    ("Niemiecki", "German"),
    ("Włoski", "Italian"),
    ("Japoński", "Japanese"),
    ("Koreański", "Korean"),
    ("Portugalski", "Portuguese"),
    ("Rosyjski", "Russian"),
    ("Hiszpański", "Spanish"),
    ("Turecki", "Turkish"),
    ("Chiński (tradycyjny)", "Chinese (traditional)"),
    ("Portugalski (Brazylia)", "Portuguese (Brazil)"),
    ("Arabski", "Arabic"),
    ("Holenderski", "Dutch"),
    ("Fiński", "Finnish"),
    ("Grecki", "Greek"),
    ("Polski", "Polish"),
    ("Tajski", "Thai"),
    ("Ukraiński", "Ukrainian"),
    ("Wietnamski", "Vietnamese"),
    ("Czas wyświetlania (s)", "Display time (s)"),
    ("Położenie i przezroczystość", "Position and transparency"),
    ("Pozycja pozioma", "Horizontal position"),
    ("Pozycja pionowa", "Vertical position"),
    ("Przezroczystość", "Transparency"),
    ("Przypomnienie o przerwie", "Break reminder"),
    ("Zasilanie", "Power"),
    ("Oszczędzanie energii", "Power saving"),
    ("Zasilanie USB w uśpieniu", "USB power in sleep"),
    ("Porty USB monitora ładują, gdy monitor śpi", "The monitor's USB ports charge while it sleeps"),
    ("Wyłącz monitor", "Turn the monitor off"),
    ("Informacje", "Information"),
    ("Wgrany pakiet firmware", "Installed firmware package"),
    ("Czas pracy", "Usage time"),
    ("Przywracanie", "Restore"),
    ("Każda akcja wymaga potwierdzenia", "Every action asks for confirmation"),
    ("Resetuj kolory", "Reset colors"),
    ("Resetuj jasność i kontrast", "Reset brightness and contrast"),
    ("Przywróć ustawienia fabryczne", "Restore factory settings"),
    ("Wybór monitora", "Monitor"),
    ("Model", "Model"),
    // ── preferences ──
    ("Preferencje", "Preferences"),
    ("Ogólne", "General"),
    ("Wygląd", "Appearance"),
    ("Język aplikacji", "App language"),
    ("Motyw", "Theme"),
    ("Systemowy", "System"),
    ("Jasny", "Light"),
    ("Ciemny", "Dark"),
    ("Ikona w zasobniku", "Tray icon"),
    ("Kolory motywu", "Theme colors"),
    ("Jasna", "Light"),
    ("Ciemna", "Dark"),
    ("Uruchamianie", "Startup"),
    ("Uruchamiaj z systemem", "Start with the system"),
    ("Uruchamiaj zminimalizowany", "Start minimized"),
    ("Zasobnik", "Tray"),
    (
        "Przytrzymaj klawisz, aby pokazać gwiazdki przy ustawieniach i dodać je do menu w zasobniku (do 5)",
        "Hold the key to show stars next to settings and add them to the tray menu (up to 5)",
    ),
    ("Klawisz ulubionych", "Favorites key"),
    // ── texts only the Windows build shows ──
    ("Zastosuj", "Apply"),
    ("Zamknij", "Close"),
    ("Anuluj", "Cancel"),
    ("Resetuj", "Reset"),
    ("Wyłącz", "Turn off"),
    ("Wyłączyć monitor?", "Turn the monitor off?"),
    ("Włączysz go ponownie tylko przyciskiem zasilania na monitorze.", "Only the monitor's power button turns it on again."),
    ("Zresetować kolory?", "Reset colors?"),
    ("Kolory wrócą do wartości fabrycznych (temperatura barwowa: Warm).", "The colors return to their factory values (color temperature: Warm)."),
    ("Zresetować jasność i kontrast?", "Reset brightness and contrast?"),
    ("Jasność i kontrast wrócą do wartości fabrycznych (90 / 50).", "Brightness and contrast return to their factory values (90 / 50)."),
    ("Przywrócić ustawienia fabryczne?", "Restore factory settings?"),
    ("Wszystkie ustawienia monitora wrócą do wartości fabrycznych.", "All monitor settings return to their factory values."),
    ("Szukam monitora...", "Searching for monitor..."),
    ("Wykrywam monitory...", "Detecting monitors..."),
    ("Szukam monitorów...", "Searching for monitors..."),
    ("Wczytuję zapisane ustawienia...", "Loading cached settings..."),
    ("Odczytuję profil obrazu...", "Reading the picture profile..."),
    ("Nie znaleziono monitora", "Monitor not found"),
    ("Pokaż", "Show"),
    ("Ukryj", "Hide"),
    ("Wyjdź", "Quit"),
    ("Suwaki", "Sliders"),
    ("Opcje", "Options"),
    ("Przełączniki", "Toggles"),
    ("Nie udało się zmienić trybu wyświetlania", "Display mode change failed"),
    ("Skalowanie ustawia się w Windows (Ustawienia → System → Ekran); aplikacja tylko pokazuje wartość", "Scaling is set in Windows (Settings → System → Display); the application only shows the value"),
    ("Monitor gotowy", "Monitor ready"),
    ("Ustawienia monitora wczytane", "Monitor settings read"),
    ("Monitor nie przyjął wartości, ustawiono wartość zgłoszoną przez monitor", "The monitor did not accept the value; the value it reports was set"),
    ("Odśwież", "Refresh"),
    ("Zapisz log", "Save log"),
    ("Wersja", "Version"),
    ("Uruchom z Windows", "Start with Windows"),
    ("Sterowanie monitorem przez DDC/CI (dxva2). Menu programu:", "Monitor control over DDC/CI (dxva2). Application menu:"),
    ("Szukaj...", "Search..."),
    ("Brak pasujących ustawień", "No matching settings"),
    ("Programy (*.exe)", "Executables (*.exe)"),
    ("Wszystkie pliki (*.*)", "All files (*.*)"),
    // ── Auto Profiles & Saved Profiles ──
    ("Auto Profiles", "Auto Profiles"),
    ("Włącz Auto Profiles", "Enable Auto Profiles"),
    ("Domyślny profil", "Default profile"),
    ("Poprzednie ustawienia", "Previous settings"),
    ("HDR włączony dla:", "HDR enabled for:"),
    ("HDR", "HDR"),
    ("(Brak profilu)", "(No profile)"),
    ("Zapisz", "Save"),
    ("Nowy", "New"),
    ("Usuń profil?", "Delete profile?"),
    ("Wybrany profil zostanie usunięty.", "The selected profile will be deleted."),
    ("Nowy profil", "New profile"),
    ("Nazwa profilu", "Profile name"),
    // ── Profiles with an input switch, linked displays, automatic brightness (from the Linux scenes) ──
    ("Przełącz wejście na końcu", "Switch the input at the end"),
    ("Bez zmiany", "No change"),
    ("Zapisane profile", "Saved profiles"),
    ("Jasność automatyczna", "Automatic brightness"),
    ("Jasność automatyczna laptopa", "Laptop automatic brightness"),
    ("Auto Brightness", "Auto Brightness"),
    ("Włącz jasność według czasu", "Enable time-based brightness"),
    ("Punkty krzywej", "Curve points"),
    ("Punkt", "Point"),
    ("Czas (GG:MM)", "Time (HH:MM)"),
    ("Jasność (%)", "Brightness (%)"),
    ("Jasność monitora i połączonych ekranów dopasowuje się do czujnika światła laptopa. Ręczna zmiana suwakiem działa do następnej zmiany oświetlenia", "The brightness of the monitor and of the linked displays follows the laptop's ambient light sensor. A change made with the slider lasts until the next significant light change"),
    ("To ustawienie używa wyłącznie czujnika światła laptopa. Czujnik światła samego monitora włącza się osobno w jego OSD; niezawodnego sterowania przez DDC/CI nie ma. Ręczna jasność może zostać nadpisana przez automatykę monitora", "This setting uses only the laptop's ambient light sensor. The monitor's own light sensor is enabled separately in its OSD; reliable control over DDC/CI is not available. Manual brightness changes may be overridden by the monitor's automation"),
    ("Połączone ekrany", "Linked displays"),
    ("Suwak jasności steruje też zaznaczonymi ekranami", "The brightness slider also controls the selected displays"),
    ("Wbudowany ekran", "Built-in display"),
    ("Status", "Status"),
    ("Wyłączone", "Off"),
    ("Dodaj aplikacje do listy poniżej", "Add applications to the list below"),
    ("Monitorowanie aktywne (oczekiwanie na aplikację)", "Monitoring active (waiting for an application)"),
    ("Aktywne:", "Active:"),
    ("Monitorowane aplikacje", "Monitored applications"),
    ("Wykryj aplikacje", "Locate applications"),
    ("Znajdź...", "Browse..."),
    ("Dodaj plik .exe", "Add .exe file"),
    ("Wybierz plik wykonywalny (.exe)", "Select executable (.exe)"),
    ("Usuń", "Delete"),
    ("Dodaj", "Add"),
    ("Filtruj listę...", "Filter list..."),
    ("Brak wykrytych aplikacji", "No applications found"),
    ("Nie znaleziono żadnych aplikacji.", "No applications were found."),
    ("Wybierz aplikacje", "Locate applications"),
    // ── feature tooltips ──
    (
        "Gotowe profile obrazu: Standard, DyDs/ULL FPS (redukcja rozmycia stroboskopem w FPS), DyDs/LD (strojenie lokalnego przyciemniania do MOBA/AAA), tryby gatunkowe oraz przestrzenie barw (sRGB, AdobeRGB, DCI-P3)",
        "Preset picture modes: Standard, DyDs/ULL FPS (backlight-strobing blur reduction for FPS), DyDs/LD (local dimming tuning for MOBA/AAA), genre modes, and color-space clamps (sRGB, AdobeRGB, DCI-P3)",
    ),
    (
        "Domyślne używa ustawień fabrycznych trybu; Własne odblokowuje ręczną edycję jasności, kontrastu, gammy i kolorów",
        "Default uses factory preset values for the mode; Custom unlocks manual edits to brightness, contrast, gamma, and colors",
    ),
    (
        "Dynamiczny kontrast — automatycznie reguluje podświetlenie pod jasność sceny (blokuje ręczną jasność, kontrast, Shadow Balance i lokalne przyciemnianie)",
        "Dynamic Contrast Ratio — automatically adjusts backlight to scene brightness (locks manual brightness, contrast, Shadow Balance, and local dimming)",
    ),
    (
        "Redukuje emisję krótkofalowego światła niebieskiego (0–4), aby zmniejszyć zmęczenie oczu",
        "Filters short-wavelength blue light (0–4) to reduce eye strain",
    ),
    (
        "Krzywa jasności i tonów (1.8–2.6); S Curve podbija kontrast w cieniach i światłach",
        "Luminance tone curve (1.8–2.6); S Curve boosts shadow depth and highlight punch",
    ),
    (
        "Automatycznie zwiększa nasycenie i żywość kolorów (1–10); gdy jest włączone, ręczne suwaki nasycenia są zablokowane",
        "Automatically boosts color vibrancy (1–10); while active, manual 6-axis Saturation sliders are locked",
    ),
    (
        "Wzmocnienie lokalnego kontrastu i wyrazistości detali w ciemnych i jasnych partiach obrazu (0–5)",
        "Enhances local contrast and micro-detail crispness across dark and bright regions (0–5)",
    ),
    (
        "Korektor czerni (Black Equalizer, 0–100) — rozjaśnia ciemne strefy, ułatwiając dostrzeżenie przeciwników w cieniu bez prześwietlania jasnych miejsc",
        "Black Equalizer (0–100) — lifts dark shadow detail to spot enemies without blowing out bright areas",
    ),
    (
        "Super Resolution (0–5) — wyostrza i poprawia szczegółowość krawędzi przy treściach o niższej rozdzielczości",
        "Super Resolution (0–5) — sharpens edges and reconstructs fine detail on softer or lower-resolution content",
    ),
    (
        "Inteligentne rozjaśnianie ciemnych scen: Lvl 1–2 działa stale, a Auto 1–2 włącza się automatycznie tylko w bardzo ciemnych ujęciach",
        "Smart dark-scene booster: Lvl 1–2 stay active permanently, while Auto 1–2 engage automatically only in dark scenes",
    ),
    (
        "Dynamic Overdrive — przyspiesza czas reakcji pikseli (płynniejszy ruch bez smużenia); wyższe poziomy zmniejszają ghosting kosztem możliwego przesterowania",
        "Dynamic Overdrive — speeds up pixel response time to reduce motion blur/ghosting; higher levels trade slight overshoot for speed",
    ),
    (
        "Steruje 1152 strefami Mini-LED FALD dla głębokiej czerni i wysokiego kontrastu (blokuje DCR; wyłączane przy DyDs ULL)",
        "Controls the 1,152-zone Mini-LED FALD backlight for deep blacks and high contrast (locks DCR; disabled by DyDs ULL)",
    ),
    (
        "Ogranicza poświatę (blooming) wokół jasnych obiektów na ciemnym tle. Dostępne tylko przy włączonym lokalnym przyciemnianiu",
        "Reduces glowing halos/blooming around bright objects on dark backgrounds. Available only with local dimming enabled",
    ),
    (
        "Technologia klarowności ruchu (Black Hole / DyDs): Low–High dostrajają podświetlenie w ruchu, a ULL-1..3 włączają stroboskopową redukcję rozmycia (BFI) kosztem lokalnego przyciemniania",
        "Dynamic Display motion clarity (DyDs): Low–High tune dynamic backlight response, while ULL-1..3 enable Ultra-Low Latency backlight strobing (BFI), turning off Local Dimming",
    ),
    (
        "Balans bieli: gotowe presety (Warm/Natural/Cold) lub własne profile User 1–3, które odblokowują suwaki RGB poniżej",
        "White balance: factory presets (Warm/Natural/Cold) or customizable User 1–3 slots, which unlock the R/G/B sliders below",
    ),
    (
        "Synchronizuje odświeżanie monitora z klatkami GPU (VRR / FreeSync / G-Sync Compatible), eliminując rozrywanie obrazu (tearing)",
        "Variable Refresh Rate (VRR / FreeSync / G-Sync Compatible) — syncs monitor refresh rate to GPU FPS to eliminate screen tearing",
    ),
    (
        "Przełącza pełny ekran 27\" (4K do 160 Hz) oraz pomniejszony obszar 25\" do gier FPS (FHD do 320 Hz w Windows)",
        "Switches between the full 27\" display (4K up to 160 Hz) and a smaller 25\" esports area (paired with FHD up to 320 Hz)",
    ),
    (
        "Luneta snajperska w rogu ekranu (GAME+) — powiększa centralny obszar celownika w osobnym okienku bez zasłaniania reszty widoku",
        "Inset sniper scope (GAME+) — magnifies the center aim area in a dedicated corner window without obstructing your full view",
    ),
    (
        "Zakres poziomów czerni i bieli sygnału: Pełny (0–255 dla PC), Ograniczony (16–235 dla konsol i TV) lub Auto",
        "Signal quantization levels: Full (0–255 for PC), Limited (16–235 for consoles/video players), or Auto",
    ),
    (
        "Tryb eco ograniczający pobór mocy i maksymalną jasność podświetlenia (Lvl 1 / Lvl 2)",
        "Eco power mode limiting maximum backlight brightness and power draw (Lvl 1 / Lvl 2)",
    ),
    (
        "Skraca czas wybudzania monitora ze stanu czuwania kosztem nieco wyższego poboru mocy w spoczynku",
        "Speeds up monitor wake-up from standby at the cost of slightly higher standby power draw",
    ),
    ("Podłącz monitor P275MV PLUS i uruchom program ponownie.", "Connect the P275MV PLUS monitor and restart the application."),
];

// Windows-only strings and Russian overrides. Keep these out of src/lang/*.tsv: the Linux tests require every
// language table to have exactly the same keys, while most of these texts do not exist in the Linux UI at all.
const RU_WINDOWS: &[(&str, &str)] = &[
    ("Colorful (Breathe and Plain Water only)", "Разноцветный (только «Дыхание» и «Чистая вода»)"),
    ("Colorful Water effect only", "Только для эффекта «Разноцветная вода»"),
    ("Star – color only · Colorful Pearls – no settings", "«Звезда» — только цвет · «Разноцветные жемчужины» — без настроек"),
    ("(No profile)", "(Нет профиля)"),
    ("Active:", "Активно:"),
    ("Add", "Добавить"),
    ("Add .exe file", "Добавить файл .exe"),
    ("Add applications to the list below", "Добавьте приложения в список ниже"),
    ("Apply", "Применить"),
    ("Auto Profiles", "Автопрофили"),
    ("Browse...", "Обзор..."),
    ("Close", "Закрыть"),
    ("Default profile", "Профиль по умолчанию"),
    ("Delete profile?", "Удалить профиль?"),
    ("Display mode change failed", "Не удалось изменить режим экрана"),
    ("Enable Auto Profiles", "Включить автопрофили"),
    ("Filter list...", "Фильтр списка..."),
    ("Gaming", "Игры"),
    ("Game", "Игра"),
    ("Hindi", "Хинди"),
    ("Locate applications", "Найти приложения"),
    ("Lvl 1", "Ур. 1"),
    ("Lvl 2", "Ур. 2"),
    ("Lvl 3", "Ур. 3"),
    ("Model", "Модель"),
    ("Monitor control over DDC/CI (dxva2). Application menu:", "Управление монитором через DDC/CI (dxva2). Меню программы:"),
    ("Monitor not found", "Монитор не найден"),
    ("Monitor ready", "Монитор готов"),
    ("Monitor settings read", "Настройки монитора прочитаны"),
    ("Monitored applications", "Отслеживаемые приложения"),
    ("Monitoring active (waiting for an application)", "Мониторинг активен (ожидание приложения)"),
    ("Movie", "Фильм"),
    ("New", "Новый"),
    ("New profile", "Новый профиль"),
    ("No applications found", "Приложения не найдены"),
    ("No applications were found.", "Приложения не найдены."),
    ("No matching settings", "Нет подходящих настроек"),
    ("Previous settings", "Предыдущие настройки"),
    ("Profile name", "Название профиля"),
    ("Quick Boot", "Быстрый запуск"),
    ("Refresh", "Обновить"),
    ("Remove", "Удалить"),
    ("Save log", "Сохранить журнал"),
    ("Saved profiles", "Сохранённые профили"),
    ("Scaling is set in Windows (Settings → System → Display); the application only shows the value", "Масштабирование настраивается в Windows (Параметры → Система → Дисплей); приложение только показывает значение"),
    ("Search...", "Поиск..."),
    ("Select executable (.exe)", "Выбор исполняемого файла (.exe)"),
    ("Start with Windows", "Запускать с Windows"),
    ("Status", "Состояние"),
    ("The monitor did not accept the value; the value it reports was set", "Монитор не принял значение; установлено значение, о котором сообщил монитор"),
    ("The selected profile will be deleted.", "Выбранный профиль будет удалён."),
    ("Version", "Версия"),
    ("Auto 1", "Авто 1"),
    ("Auto 2", "Авто 2"),
    ("Med", "Средний"),
    ("Smooth", "Плавный"),
    ("Top Speed", "Максимальная скорость"),
    ("Wide", "Широкий"),
    ("User 1", "Пользователь 1"),
    ("User 2", "Пользователь 2"),
    ("User 3", "Пользователь 3"),
    ("Buy me a coffee", "Поддержать проект"),
    ("HDR enabled for:", "HDR включён для:"),
    ("Connect the P275MV PLUS monitor and restart the application.", "Подключите монитор P275MV PLUS и перезапустите программу."),
    ("Executables (*.exe)", "Исполняемые файлы (*.exe)"),
    ("All files (*.*)", "Все файлы (*.*)"),
    ("S Curve", "S-образная кривая"),
    ("DyDs/ULL FPS", "DyDs/ULL FPS — режим FPS"),
    ("DyDs/LD", "DyDs/LD — локальное затемнение"),
    ("h", "ч"),
    ("min", "мин"),
    ("The brightness of the monitor and of the linked displays follows the laptop's ambient light sensor. A change made with the slider lasts until the next significant light change", "Яркость монитора и связанных экранов определяется датчиком освещённости ноутбука. Ручное изменение ползунком действует до следующего существенного изменения освещения"),
    ("Laptop automatic brightness", "Автояркость от датчика ноутбука"),
    ("Auto Brightness", "Автояркость"),
    ("Enable time-based brightness", "Включить яркость по времени"),
    ("Curve points", "Точки кривой"),
    ("Point", "Точка"),
    ("Time (HH:MM)", "Время (ЧЧ:ММ)"),
    ("Brightness (%)", "Яркость (%)"),
    ("This setting uses only the laptop's ambient light sensor. The monitor's own light sensor is enabled separately in its OSD; reliable control over DDC/CI is not available. Manual brightness changes may be overridden by the monitor's automation", "Настройка использует только датчик освещённости ноутбука. Датчик самого монитора включается отдельно в его OSD; надёжного управления им через DDC/CI нет. Ручная яркость может быть переопределена автоматикой монитора"),
    ("Breathe", "Дыхание"),
    ("Flicker", "Мерцание"),
    ("Plain Water", "Чистая вода"),
    ("Star", "Звезда"),
    ("Colorful Pearls", "Разноцветные жемчужины"),
    ("Colorful Water", "Разноцветная вода"),
    ("RTS Mode", "Режим RTS"),
    ("FPS Mode", "Режим FPS"),
    ("MOBA Mode", "Режим MOBA"),
    ("Movie Mode", "Режим фильма"),
    ("Reading Mode", "Режим чтения"),
    ("Night Mode", "Ночной режим"),
    ("Eye Care Mode", "Режим заботы о глазах"),
    ("Mac View Mode", "Режим Mac View"),
    ("E-Book Mode", "Режим E-Book"),
    ("sRGB Mode", "Режим sRGB"),
    ("AdobeRGB Mode", "Режим AdobeRGB"),
    ("DCI-P3 Mode", "Режим DCI-P3"),
    ("Preset picture modes: Standard, DyDs/ULL FPS (backlight-strobing blur reduction for FPS), DyDs/LD (local dimming tuning for MOBA/AAA), genre modes, and color-space clamps (sRGB, AdobeRGB, DCI-P3)", "Готовые режимы изображения: Стандартный, DyDs/ULL FPS (уменьшение размытия стробированием подсветки в FPS), DyDs/LD (настройка локального затемнения для MOBA/AAA), игровые режимы и цветовые пространства (sRGB, AdobeRGB, DCI-P3)"),
    ("Default uses factory preset values for the mode; Custom unlocks manual edits to brightness, contrast, gamma, and colors", "По умолчанию используются заводские настройки режима; Пользовательский позволяет вручную менять яркость, контрастность, гамму и цвета"),
    ("Dynamic Contrast Ratio — automatically adjusts backlight to scene brightness (locks manual brightness, contrast, Shadow Balance, and local dimming)", "Динамическая контрастность — автоматически регулирует подсветку в зависимости от яркости сцены (блокирует ручные яркость, контрастность, Shadow Balance и локальное затемнение)"),
    ("Filters short-wavelength blue light (0–4) to reduce eye strain", "Фильтрует синий свет короткой длины волны (0–4), уменьшая усталость глаз"),
    ("Luminance tone curve (1.8–2.6); S Curve boosts shadow depth and highlight punch", "Кривая тонов яркости (1.8–2.6); S Curve усиливает глубину теней и яркость светлых участков"),
    ("Automatically boosts color vibrancy (1–10); while active, manual 6-axis Saturation sliders are locked", "Автоматически усиливает насыщенность и сочность цветов (1–10); при работе ручные ползунки насыщенности по 6 осям заблокированы"),
    ("Enhances local contrast and micro-detail crispness across dark and bright regions (0–5)", "Усиливает локальную контрастность и чёткость мелких деталей в тёмных и светлых областях (0–5)"),
    ("Black Equalizer (0–100) — lifts dark shadow detail to spot enemies without blowing out bright areas", "Black Equalizer (0–100) — раскрывает детали в тёмных тенях, помогая замечать противников, не пересвечивая светлые участки"),
    ("Super Resolution (0–5) — sharpens edges and reconstructs fine detail on softer or lower-resolution content", "Super Resolution (0–5) — повышает чёткость краёв и восстанавливает мелкие детали на мягком или низкоразрешённом контенте"),
    ("Smart dark-scene booster: Lvl 1–2 stay active permanently, while Auto 1–2 engage automatically only in dark scenes", "Умное повышение яркости тёмных сцен: уровни 1–2 работают постоянно, а Авто 1–2 включаются автоматически только в очень тёмных сценах"),
    ("Dynamic Overdrive — speeds up pixel response time to reduce motion blur/ghosting; higher levels trade slight overshoot for speed", "Dynamic Overdrive — ускоряет время отклика пикселей, уменьшая размытие и следы движения; более высокие уровни дают небольшой перелёт ради скорости"),
    ("Controls the 1,152-zone Mini-LED FALD backlight for deep blacks and high contrast (locks DCR; disabled by DyDs ULL)", "Управляет подсветкой Mini-LED FALD с 1152 зонами для глубокой чёрной области и высокой контрастности (блокирует DCR; отключается при DyDs ULL)"),
    ("Reduces glowing halos/blooming around bright objects on dark backgrounds. Available only with local dimming enabled", "Уменьшает светящиеся ореолы и bloom вокруг ярких объектов на тёмном фоне. Доступно только при включённом локальном затемнении"),
    ("Dynamic Display motion clarity (DyDs): Low–High tune dynamic backlight response, while ULL-1..3 enable Ultra-Low Latency backlight strobing (BFI), turning off Local Dimming", "Dynamic Display — чёткость движения (DyDs): Low–High настраивают реакцию динамической подсветки, а ULL-1..3 включают стробирование подсветки Ultra-Low Latency (BFI) с отключением локального затемнения"),
    ("White balance: factory presets (Warm/Natural/Cold) or customizable User 1–3 slots, which unlock the R/G/B sliders below", "Баланс белого: заводские пресеты (Warm/Natural/Cold) или настраиваемые профили User 1–3, открывающие ползунки R/G/B ниже"),
    ("Variable Refresh Rate (VRR / FreeSync / G-Sync Compatible) — syncs monitor refresh rate to GPU FPS to eliminate screen tearing", "Variable Refresh Rate (VRR / FreeSync / G-Sync Compatible) — синхронизирует частоту обновления монитора с FPS видеокарты и устраняет разрывы изображения"),
    ("Switches between the full 27\" display (4K up to 160 Hz) and a smaller 25\" esports area (paired with FHD up to 320 Hz)", "Переключает между полным экраном 27\" (4K до 160 Гц) и уменьшенной игровой областью 25\" (с FHD до 320 Гц)"),
    ("Inset sniper scope (GAME+) — magnifies the center aim area in a dedicated corner window without obstructing your full view", "Вставной прицел снайпера (GAME+) — увеличивает центральную область прицеливания в отдельном угловом окне, не закрывая общий обзор"),
    ("Signal quantization levels: Full (0–255 for PC), Limited (16–235 for consoles/video players), or Auto", "Уровни квантования сигнала: Полный (0–255 для ПК), Ограниченный (16–235 для консолей и видео) или Авто"),
    ("Eco power mode limiting maximum backlight brightness and power draw (Lvl 1 / Lvl 2)", "Эко-режим питания, ограничивающий максимальную яркость подсветки и энергопотребление (ур. 1 / ур. 2)"),
    ("Speeds up monitor wake-up from standby at the cost of slightly higher standby power draw", "Ускоряет выход монитора из спящего режима ценой немного большего энергопотребления в спящем режиме"),
];

/// Formats usage time in the selected language.
pub fn usage_minutes(lang: &AppLang, minutes: u16) -> String {
    format!("{} {} {} {}", minutes / 60, tr(lang, "h"), minutes % 60, tr(lang, "min"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_have_unique_ids_and_known_windows_ids() {
        let mut ids: Vec<u32> = LANGUAGES.iter().map(|info| info.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), LANGUAGES.len());
        assert_eq!(lang_from_index(lang_index(&AppLang::PL)), AppLang::PL);
        assert_eq!(lang_from_index(999), AppLang::EN);
        assert_eq!(lang_for_langid(0x0415), AppLang::PL);
        assert_eq!(lang_for_langid(0x0407), AppLang::DE);
        assert_eq!(lang_for_langid(0x0416), AppLang::PtBr);
        assert_eq!(lang_for_langid(0x0816), AppLang::PT);
        assert_eq!(lang_for_langid(0x0804), AppLang::ZhCn);
        assert_eq!(lang_for_langid(0x0404), AppLang::ZhTw);
        assert_eq!(lang_for_langid(0x0C04), AppLang::ZhTw);
        assert_eq!(lang_for_langid(0x0409), AppLang::EN);
        assert_eq!(lang_for_langid(0x0436), AppLang::EN);
    }

    #[test]
    fn other_languages_go_through_english() {
        assert_eq!(tr(&AppLang::PL, "Wbudowany ekran"), "Wbudowany ekran");
        assert_eq!(tr(&AppLang::EN, "Wbudowany ekran"), "Built-in display");
        let german = tr(&AppLang::DE, "Wbudowany ekran");
        assert!(!german.is_empty() && german != "Built-in display" && german != "Wbudowany ekran", "{german}");
        // A text without a translation stays in English.
        assert_eq!(tr(&AppLang::DE, "Zapisane profile"), "Saved profiles");
    }

    #[test]
    fn russian_covers_the_windows_dictionary() {
        let missing: Vec<_> = PL_EN
            .iter()
            .map(|(_, english)| *english)
            .filter(|english| *english != "Titan Control")
            .filter(|english| translated(AppLang::RU, english).is_none())
            .collect();
        assert!(missing.is_empty(), "missing Russian translations: {missing:?}");
    }

    #[test]
    fn russian_windows_controls_are_translated() {
        for (source, expected) in [
            ("Nowy", "Новый"),
            ("Usuń", "Удалить"),
            ("Zapisane profile", "Сохранённые профили"),
            ("Gaming", "Игры"),
            ("Auto Profiles", "Автопрофили"),
            ("Game", "Игра"),
            ("Movie", "Фильм"),
            ("HDR włączony dla:", "HDR включён для:"),
            ("Low Blue Light", "Фильтр синего света"),
            ("Color Enhance", "Улучшение цвета"),
            ("CR Enhance", "Улучшение контраста"),
            ("Shadow Balance", "Баланс теней"),
            ("Super Res", "Суперразрешение"),
            ("Night Vision", "Ночное видение"),
            ("Dynamic OD", "Динамический OD"),
            ("Halo Control", "Управление ореолом"),
            ("S Curve", "S-образная кривая"),
            ("DyDs/ULL FPS", "DyDs/ULL FPS — режим FPS"),
            ("DyDs/LD", "DyDs/LD — локальное затемнение"),
        ] {
            assert_eq!(tr(&AppLang::RU, source), expected, "{source}");
        }
    }

    #[test]
    fn russian_picture_mode_names_are_localized() {
        // Protocol and hardware names (HDR, DCR, DyDs, RGB, Adaptive-Sync, USB/HDMI/DisplayPort and Hawkeye
        // Vision) are intentionally not translated; every picture-mode label has a Russian form.
        for name in crate::monitor::PICTURE_MODE_NAMES {
            assert_ne!(tr(&AppLang::RU, name), name, "{name}");
        }
    }

    #[test]
    fn russian_usage_units_are_translated() {
        assert_eq!(usage_minutes(&AppLang::RU, 65), "1 ч 5 мин");
    }
}
