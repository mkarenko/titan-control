//! The settings window contents: every page, section and row, in display order.
//!
//! The layout follows the Linux user interface (`src/ui/window.blp`): the same pages, the same rows in the same order,
//! the same option labels. Rows name the VCP code they drive; [`crate::monitor`] decides where that code lives.

use crate::monitor;

/// What a row looks like and which value it takes.
pub enum Kind {
    /// Read-only text: the monitor title and subtitle on the overview page, the model and usage time on the
    /// monitor page, and the status line of the window.
    Text(DynText),
    /// Trackbar with a value label. `factor` multiplies the position (OSD transparency: 20 per step).
    Slider { min: i32, max: i32, factor: u16 },
    /// Check box / pill toggle switch that writes `on` or `off`.
    Switch { on: u16, off: u16 },
    /// Inline segmented toggle pills (like `Adw.ToggleGroup`).
    ToggleGroup { values: &'static [u16], options: &'static [&'static str] },
    /// Drop-down list of option values.
    Choice { values: &'static [u16], options: &'static [&'static str] },
    /// Colour buttons, one per value.
    Swatches { values: &'static [u16], options: &'static [&'static str], colors: &'static [u32] },
    /// Button that runs an action.
    Action(Action),
    /// Picture mode list, writes 0x22 with the Default or Custom value of the chosen mode.
    PictureMode,
    /// Default / Custom variant of the active picture mode, writes 0x22.
    Variant,
    /// Collapsible section title (the label of the row); following rows belong to it.
    Section,
    /// Plain (bold) group title (the label of the row).
    Header,
    /// System display mode of the overview page: resolution, refresh rate, scaling.
    SystemResolution,
    SystemRefresh,
    SystemScaling,
    /// Global Auto Profiles enable/disable toggle.
    AutoHdrToggle,
    /// Default profile selector restored when monitored apps close.
    AutoProfilesDefault,
}

/// Text rows whose content is set at run time.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DynText {
    MonitorTitle,
    MonitorSubtitle,
    Model,
    Usage,
    AutoHdrStatus,
}

/// Buttons that are not a plain value write.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    PowerOff,
    ResetColors,
    ResetBrightnessContrast,
    ResetFactory,
    PipSwap,
    PipReset,
    AutoHdrDiscover,
    AutoHdrBrowse,
}

pub struct Row {
    /// Polish source text, translated before it is shown.
    pub label: &'static str,
    pub kind: Kind,
    /// Setting written by this row; also the key of the value shown.
    pub code: Option<u8>,
    /// Explanation shown as a tooltip (the Linux rows keep it behind an info button or as a subtitle).
    pub tooltip: Option<&'static str>,
    /// Tray-shortcut id: the row gets a star to add it to the tray menu.
    pub favorite: Option<&'static str>,
    /// Inside a collapsible section or below a switch: drawn indented.
    pub sub: bool,
}

/// English search analogies (acronyms and common alternative terms) for global filtering.
pub fn search_aliases(row: &Row) -> &'static str {
    match (&row.kind, row.code) {
        (Kind::SystemResolution, _) => "res 4k 2160p uhd display size",
        (Kind::SystemRefresh, _) => "hz fps hertz frequency",
        (Kind::SystemScaling, _) => "dpi zoom windows scale",
        (Kind::PictureMode, _) => "picture mode preset profile",
        (Kind::Variant, _) => "variant default custom",
        (Kind::AutoHdrToggle | Kind::AutoProfilesDefault, _) => {
            "auto profiles auto hdr windows hdr game detection automatic default"
        }
        (Kind::Action(Action::AutoHdrDiscover | Action::AutoHdrBrowse), _) => {
            "auto hdr locate find browse executable exe app"
        }
        (Kind::Action(Action::PowerOff), _) => "power off shutdown sleep dpms",
        (Kind::Action(Action::PipSwap | Action::PipReset), _) => {
            "pip pbp split screen picture by picture dual input"
        }
        (
            Kind::Action(Action::ResetColors | Action::ResetBrightnessContrast | Action::ResetFactory),
            _,
        ) => "reset defaults wipe",
        (Kind::Text(DynText::Model | DynText::Usage), _) => "hours runtime uptime",
        (_, Some(code)) => match code {
            monitor::VCP_RATIO => "aspect ratio 16:9 21:9 4:3 1:1 ultrawide",
            monitor::VCP_BRIGHTNESS => "luminance luma nits backlight",
            monitor::VCP_CONTRAST => "black level white level",
            monitor::VCP_DCR => "dynamic contrast auto contrast",
            monitor::VCP_LOW_BLUE => "lbl blue light eye care night light",
            monitor::VCP_SHARPNESS => "sharp clarity crisp",
            monitor::VCP_GAMMA => "tone curve s curve",
            monitor::VCP_HDR => "high dynamic range hdr10 pq wide gamut",
            monitor::VCP_COLOR_ENHANCE => "vibrance vivid saturation boost",
            monitor::VCP_CR_ENHANCE => "contrast enhance clarity",
            monitor::VCP_SHADOW_BALANCE => "black equalizer black stabilizer dark boost shadows",
            monitor::VCP_SUPER_RES => "super resolution upscale ai sharpen",
            monitor::VCP_NIGHT_VISION => "dark boost low light",
            monitor::VCP_DYNAMIC_OD => "overdrive response time ghosting blur ms",
            monitor::VCP_LOCAL_DIMMING => "fald mini led miniled dimming zones",
            monitor::VCP_HALO_CONTROL => "blooming halo backlight bleed",
            monitor::VCP_DYDS => {
                "bfi mbr mprt backlight strobing black frame insertion motion blur reduction ull"
            }
            monitor::VCP_COLOR_TEMP => "white balance kelvin 6500k",
            monitor::VCP_RED | monitor::VCP_GREEN | monitor::VCP_BLUE => "white point gain rgb",
            monitor::VCP_HUE_RED
            | monitor::VCP_HUE_YELLOW
            | monitor::VCP_HUE_GREEN
            | monitor::VCP_HUE_CYAN
            | monitor::VCP_HUE_BLUE
            | monitor::VCP_HUE_MAGENTA => "6-axis tint color phase",
            monitor::VCP_SATURATION_RED
            | monitor::VCP_SATURATION_YELLOW
            | monitor::VCP_SATURATION_GREEN
            | monitor::VCP_SATURATION_CYAN
            | monitor::VCP_SATURATION_BLUE
            | monitor::VCP_SATURATION_MAGENTA => "6-axis chroma vividness",
            monitor::VCP_ADAPTIVE_SYNC => "vrr variable refresh rate freesync g-sync gsync tearing",
            monitor::VCP_SCREEN_SIZE => "dual mode 25 inch 24.5 wide crop esports",
            monitor::VCP_FPS_COUNTER | monitor::VCP_FPS_POS => "refresh counter hz overlay osd fps",
            monitor::VCP_CROSSHAIR | monitor::VCP_CROSSHAIR_SHAPE | monitor::VCP_CROSSHAIR_COLOR => {
                "reticle aim sight dot"
            }
            monitor::VCP_STOPWATCH | monitor::VCP_STOPWATCH_TIME | monitor::VCP_STOPWATCH_POS => {
                "timer countdown"
            }
            monitor::VCP_GAME_TIME | monitor::VCP_GAME_TIME_VAL | monitor::VCP_GAME_TIME_POS => {
                "playtime session timer"
            }
            monitor::VCP_MAGNIFIER
            | monitor::VCP_MAGNIFIER_ZOOM
            | monitor::VCP_MAGNIFIER_SIZE
            | monitor::VCP_MAGNIFIER_POS => "zoom scope sniper zoom",
            monitor::VCP_HAWKEYE
            | monitor::VCP_HAWKEYE_SIZE
            | monitor::VCP_HAWKEYE_POS
            | monitor::VCP_HAWKEYE_LEVEL => "sniper scope center zoom",
            monitor::VCP_EYESHIELD_REMINDER => "eyeshield eye break rest alert",
            monitor::VCP_INPUT_SELECT => "input port dp displayport hdmi usb-c usbc type-c switch input",
            monitor::VCP_OUTPUT_RANGE => "0-255 16-235 limited full quantization black level",
            monitor::VCP_USB_HUB_SOURCE => "kvm upstream usb-b usb-c peripherals",
            monitor::VCP_VOLUME => "sound audio speaker speakers",
            monitor::VCP_MUTE => "silence audio off",
            monitor::VCP_PIP_MODE
            | monitor::VCP_PIP_SOURCE
            | monitor::VCP_AUDIO_SOURCE
            | monitor::VCP_PIP_POSITION
            | monitor::VCP_PIP_SIZE => "pip pbp split screen picture by picture dual input",
            monitor::VCP_REAR_LED
            | monitor::VCP_LED_MODE
            | monitor::VCP_LED_COLOR
            | monitor::VCP_LED_STRENGTH
            | monitor::VCP_LED_FRONT_COLOR
            | monitor::VCP_LED_REAR_COLOR => "rgb ambient rear light",
            monitor::VCP_POWER_LED => "power led status led power indicator standby led",
            monitor::VCP_OSD_LOCK => "menu lock buttons lock",
            monitor::VCP_BUTTON_LOCK => "custom 1 custom 2 front buttons hotkey lock",
            monitor::VCP_OSD_LANG => "osd language",
            monitor::VCP_OSD_TIME => "osd timeout menu timeout duration",
            monitor::VCP_OSD_H_POS | monitor::VCP_OSD_V_POS | monitor::VCP_OSD_TRANS => {
                "osd position opacity alpha"
            }
            monitor::VCP_POWER_SAVING => "eco standby sleep dpms",
            monitor::VCP_USB_POWER_SLEEP => "charging always on usb standby usb",
            monitor::VCP_QUICK_BOOT => "fast boot fast wake instant on",
            _ => "",
        },
        _ => "",
    }
}

const fn row(label: &'static str, kind: Kind, code: Option<u8>) -> Row {
    Row { label, kind, code, tooltip: None, favorite: None, sub: false }
}

const fn slider(label: &'static str, code: u8, max: i32) -> Row {
    row(label, Kind::Slider { min: 0, max, factor: 1 }, Some(code))
}

const fn slider_range(label: &'static str, code: u8, min: i32, max: i32) -> Row {
    row(label, Kind::Slider { min, max, factor: 1 }, Some(code))
}

const fn slider_factor(label: &'static str, code: u8, max: i32, factor: u16) -> Row {
    row(label, Kind::Slider { min: 0, max, factor }, Some(code))
}

const fn switch(label: &'static str, code: u8, on: u16, off: u16) -> Row {
    row(label, Kind::Switch { on, off }, Some(code))
}

const fn toggles(label: &'static str, code: u8, values: &'static [u16], options: &'static [&'static str]) -> Row {
    row(label, Kind::ToggleGroup { values, options }, Some(code))
}

const fn choice(label: &'static str, code: u8, values: &'static [u16], options: &'static [&'static str]) -> Row {
    row(label, Kind::Choice { values, options }, Some(code))
}

const fn header(title: &'static str) -> Row {
    row(title, Kind::Header, None)
}

const fn section(title: &'static str) -> Row {
    row(title, Kind::Section, None)
}

const fn text(label: &'static str, which: DynText) -> Row {
    row(label, Kind::Text(which), None)
}

const fn tooltip(mut row: Row, text: &'static str) -> Row {
    row.tooltip = Some(text);
    row
}

const fn star(mut row: Row, id: &'static str) -> Row {
    row.favorite = Some(id);
    row
}

const fn sub(mut row: Row) -> Row {
    row.sub = true;
    row
}

// ───────────────────────────── option labels ─────────────────────────────



const HDR_OPTIONS: [&str; 4] = ["Off", "Auto", "Game", "Movie"];
const GAMMA_OPTIONS: [&str; 6] = ["1.8", "2.0", "2.2", "2.4", "2.6", "S Curve"];
const NIGHT_VISION_OPTIONS: [&str; 5] = ["Off", "Lvl 1", "Lvl 2", "Auto 1", "Auto 2"];
const DYNAMIC_OD_OPTIONS: [&str; 5] = ["Off", "Lvl 1", "Lvl 2", "Lvl 3", "Top Speed"];
const LOCAL_DIMMING_OPTIONS: [&str; 5] = ["Off", "Low", "Smooth", "Medium", "High"];
const DYDS_OPTIONS: [&str; 7] = ["Off", "Low", "Med", "High", "ULL-1", "ULL-2", "ULL-3"];
const COLOR_TEMP_OPTIONS: [&str; 6] = ["Warm", "Natural", "Cold", "User 1", "User 2", "User 3"];
const SCREEN_SIZE_OPTIONS: [&str; 2] = ["Wide", "25\""];
/// Corners in the order the UI shows them: top left, top right, bottom left, bottom right.
const CORNER_OPTIONS: [&str; 4] = ["\u{2196}", "\u{2197}", "\u{2199}", "\u{2198}"];
const CENTER_OPTIONS: [&str; 5] = ["\u{2196}", "\u{2197}", "\u{2022}", "\u{2199}", "\u{2198}"];
const SHAPE_OPTIONS: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
const TIME_OPTIONS: [&str; 4] = ["15", "30", "45", "60"];
const ZOOM_OPTIONS: [&str; 3] = ["\u{00d7}1.5", "\u{00d7}2", "\u{00d7}4"];
const SMALL_MEDIUM_LARGE: [&str; 3] = ["Mały", "Średni", "Duży"];
const LEVEL_OPTIONS: [&str; 5] = ["1", "2", "3", "4", "5"];
const USB_HUB_OPTIONS: [&str; 2] = ["USB-C", "USB-B"];
const INPUT_OPTIONS: [&str; 5] = ["Auto", "DisplayPort", "USB-C", "HDMI 1", "HDMI 2"];
const OUTPUT_RANGE_OPTIONS: [&str; 3] = ["Auto", "Ograniczony", "Pełny"];
const PIP_MODE_OPTIONS: [&str; 5] = ["Wyłączony", "PIP (obraz w obrazie)", "PBP 1:1", "PBP 2:1", "PBP 1:2"];
const PIP_SOURCE_OPTIONS: [&str; 4] = ["DisplayPort", "USB-C", "HDMI 1", "HDMI 2"];
const AUDIO_SOURCE_OPTIONS: [&str; 4] = ["Auto", "USB-C", "HDMI 1", "HDMI 2"];
const PIP_SIZE_OPTIONS: [&str; 3] = ["Mały", "Średni", "Duży"];
const RATIO_OPTIONS: [&str; 5] = ["Panoramiczny", "4:3", "1:1", "21:9", "Auto"];
const LED_MODE_OPTIONS: [&str; 7] =
    ["Normal", "Breathe", "Flicker", "Plain Water", "Star", "Colorful Pearls", "Colorful Water"];
const LED_STRENGTH_OPTIONS: [&str; 3] = ["Mocna", "Standard", "Delikatna"];
const LED_SIDE_OPTIONS: [&str; 6] = ["Czerwony", "Zielony", "Niebieski", "Żółty", "Fioletowy", "Cyjan"];
const POWER_LED_OPTIONS: [&str; 4] = ["Off", "Lvl 1", "Lvl 2", "Lvl 3"];
const POWER_SAVING_OPTIONS: [&str; 3] = ["Off", "Lvl 1", "Lvl 2"];
const CROSSHAIR_COLOR_OPTIONS: [&str; 8] = ["Czerwony", "Żółty", "Zielony", "Cyjan", "Niebieski", "Fioletowy", "Biały", "Auto"];
const LED_COLOR_OPTIONS: [&str; 7] =
    ["Czerwony", "Zielony", "Niebieski", "Żółty", "Fioletowy", "Cyjan", "Kolorowy (tylko Breathe i Plain Water)"];

const CROSSHAIR_COLORS: [u32; 8] = [
    0xD32F2F, 0xF2C200, 0x388E3C, 0x00ACC1, 0x1E88E5, 0x8E24AA, 0xFFFFFF, 0x808080,
];
const LED_COLORS: [u32; 7] = [0xD32F2F, 0x388E3C, 0x1E88E5, 0xF2C200, 0x8E24AA, 0x00ACC1, 0xFF7043];

/// OSD languages in the order of the language list (MCCS language codes), see the Linux build.
const OSD_LANGUAGE_VALUES: [u16; 22] = [
    0x0D, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0A, 0x0C, 0x01, 0x0E, 0x0F, 0x14, 0x16, 0x17, 0x19,
    0x1E, 0x23, 0x24, 0x25,
];
const OSD_LANGUAGE_OPTIONS: [&str; 22] = [
    "Chiński (uproszczony)",
    "Angielski",
    "Francuski",
    "Niemiecki",
    "Włoski",
    "Japoński",
    "Koreański",
    "Portugalski",
    "Rosyjski",
    "Hiszpański",
    "Turecki",
    "Chiński (tradycyjny)",
    "Portugalski (Brazylia)",
    "Arabski",
    "Holenderski",
    "Fiński",
    "Grecki",
    "Hindi",
    "Polski",
    "Tajski",
    "Ukraiński",
    "Wietnamski",
];

/// Monitor values of the four corners in UI order (monitor: 0 top right, 1 top left, 2 bottom right, 3 bottom left).
const CORNER_VALUES: [u16; 4] = [1, 0, 3, 2];
/// Magnifier positions: 1 top right, 2 top left, 5 center, 3 bottom right, 4 bottom left.
const MAGNIFIER_POS_VALUES: [u16; 5] = [2, 1, 5, 4, 3];
/// HawkEye positions: 0 top right, 1 top left, 2 center, 3 bottom right, 4 bottom left.
const HAWKEYE_POS_VALUES: [u16; 5] = [1, 0, 2, 4, 3];

pub struct Page {
    pub title: &'static str,
    pub rows: Vec<Row>,
}

/// Builds the pages of the settings window.
pub fn pages() -> Vec<Page> {
    vec![
        overview(),
        picture(),
        gaming(),
        inputs(),
        lighting(),
        monitor_page(),
        auto_brightness_page(),
        auto_hdr_page(),
    ]
}

fn auto_brightness_page() -> Page {
    Page {
        title: "Auto Brightness",
        rows: Vec::new(),
    }
}

fn overview() -> Page {
    Page {
        title: "Przegląd",
        rows: vec![
            text("", DynText::MonitorTitle),
            text("", DynText::MonitorSubtitle),
            header("Tryb wyświetlania"),
            row("Rozdzielczość", Kind::SystemResolution, None),
            row("Odświeżanie", Kind::SystemRefresh, None),
            row("Skalowanie", Kind::SystemScaling, None),
            header("Obraz monitora"),
            tooltip(
                choice(
                    "Proporcje obrazu",
                    monitor::VCP_RATIO,
                    &monitor::values::RATIO,
                    &RATIO_OPTIONS,
                ),
                "Skalowanie sygnału wejściowego przez monitor. Proporcja 21:9 wymaga szerokiego trybu ekranu (np. 3K Wide), którego monitor nie przyjmuje przez DDC",
            ),
        ],
    }
}

fn picture() -> Page {
    let rows = vec![
        header("Tryb obrazu"),
        tooltip(
            star(row("Aktywny tryb", Kind::PictureMode, Some(monitor::VCP_MODE)), "picture_mode"),
            "Gotowe profile obrazu: Standard, DyDs/ULL FPS (redukcja rozmycia stroboskopem w FPS), DyDs/LD (strojenie lokalnego przyciemniania do MOBA/AAA), tryby gatunkowe oraz przestrzenie barw (sRGB, AdobeRGB, DCI-P3)",
        ),
        tooltip(
            row("Ustawienia trybu", Kind::Variant, Some(monitor::VCP_MODE)),
            "Domyślne używa ustawień fabrycznych trybu; Własne odblokowuje ręczną edycję jasności, kontrastu, gammy i kolorów",
        ),
        header("Podstawowe"),
        star(slider("Jasność", monitor::VCP_BRIGHTNESS, 100), "brightness"),
        star(slider("Kontrast", monitor::VCP_CONTRAST, 100), "contrast"),
        tooltip(
            star(switch("DCR", monitor::VCP_DCR, 1, 0), "dcr"),
            "Dynamiczny kontrast — automatycznie reguluje podświetlenie pod jasność sceny (blokuje ręczną jasność, kontrast, Shadow Balance i lokalne przyciemnianie)",
        ),
        tooltip(
            star(slider("Low Blue Light", monitor::VCP_LOW_BLUE, 4), "low_blue_light"),
            "Redukuje emisję krótkofalowego światła niebieskiego (0–4), aby zmniejszyć zmęczenie oczu",
        ),
        star(slider("Ostrość", monitor::VCP_SHARPNESS, 5), "sharpness"),
        tooltip(
            star(
                toggles("Gamma", monitor::VCP_GAMMA, &monitor::GAMMA_VALUES, &GAMMA_OPTIONS),
                "gamma",
            ),
            "Krzywa jasności i tonów (1.8–2.6); S Curve podbija kontrast w cieniach i światłach",
        ),
        header("Efekty"),
        tooltip(
            star(
                toggles("HDR", monitor::VCP_HDR, &monitor::HDR_VALUES, &HDR_OPTIONS),
                "hdr",
            ),
            "W KDE Plasma (Wayland) włącza i wyłącza też HDR w systemie. Z firmware 2025-09-20 przy HDR włączonym w monitorze i w systemie zablokowane są: tryb obrazu, jasność, kontrast, DCR, Low Blue Light, Color Enhance, CR Enhance, Shadow Balance, Night Vision, DyDs, wyłączenie lokalnego przyciemniania, zakres RGB i lupa",
        ),
        tooltip(
            star(slider("Color Enhance", monitor::VCP_COLOR_ENHANCE, 10), "color_enhance"),
            "Automatycznie zwiększa nasycenie i żywość kolorów (1–10); gdy jest włączone, ręczne suwaki nasycenia są zablokowane",
        ),
        tooltip(
            star(slider("CR Enhance", monitor::VCP_CR_ENHANCE, 5), "cr_enhance"),
            "Wzmocnienie lokalnego kontrastu i wyrazistości detali w ciemnych i jasnych partiach obrazu (0–5)",
        ),
        tooltip(
            star(slider("Shadow Balance", monitor::VCP_SHADOW_BALANCE, 100), "shadow_balance"),
            "Korektor czerni (Black Equalizer, 0–100) — rozjaśnia ciemne strefy, ułatwiając dostrzeżenie przeciwników w cieniu bez prześwietlania jasnych miejsc",
        ),
        tooltip(
            star(slider("Super Res", monitor::VCP_SUPER_RES, 5), "super_res"),
            "Super Resolution (0–5) — wyostrza i poprawia szczegółowość krawędzi przy treściach o niższej rozdzielczości",
        ),
        tooltip(
            star(
                toggles(
                    "Night Vision",
                    monitor::VCP_NIGHT_VISION,
                    &monitor::NIGHT_VISION_VALUES,
                    &NIGHT_VISION_OPTIONS,
                ),
                "night_vision",
            ),
            "Inteligentne rozjaśnianie ciemnych scen: Lvl 1–2 działa stale, a Auto 1–2 włącza się automatycznie tylko w bardzo ciemnych ujęciach",
        ),
        tooltip(
            star(
                toggles(
                    "Dynamic OD",
                    monitor::VCP_DYNAMIC_OD,
                    &monitor::DYNAMIC_OD_VALUES,
                    &DYNAMIC_OD_OPTIONS,
                ),
                "dynamic_od",
            ),
            "Dynamic Overdrive — przyspiesza czas reakcji pikseli (płynniejszy ruch bez smużenia); wyższe poziomy zmniejszają ghosting kosztem możliwego przesterowania",
        ),
        header("Podświetlenie"),
        tooltip(
            star(
                toggles(
                    "Lokalne przyciemnianie",
                    monitor::VCP_LOCAL_DIMMING,
                    &monitor::LOCAL_DIMMING_VALUES,
                    &LOCAL_DIMMING_OPTIONS,
                ),
                "local_dimming",
            ),
            "Steruje 1152 strefami Mini-LED FALD dla głębokiej czerni i wysokiego kontrastu (blokuje DCR; wyłączane przy DyDs ULL)",
        ),
        tooltip(
            star(slider("Halo Control", monitor::VCP_HALO_CONTROL, 100), "halo_control"),
            "Ogranicza poświatę (blooming) wokół jasnych obiektów na ciemnym tle. Dostępne tylko przy włączonym lokalnym przyciemnianiu",
        ),
        tooltip(
            star(
                toggles("DyDs", monitor::VCP_DYDS, &monitor::DYDS_VALUES, &DYDS_OPTIONS),
                "dyds",
            ),
            "Technologia klarowności ruchu (Black Hole / DyDs): Low–High dostrajają podświetlenie w ruchu, a ULL-1..3 włączają stroboskopową redukcję rozmycia (BFI) kosztem lokalnego przyciemniania",
        ),
        header("Kolor"),
        tooltip(
            star(
                toggles(
                    "Temperatura barwowa",
                    monitor::VCP_COLOR_TEMP,
                    &monitor::COLOR_TEMP_VALUES,
                    &COLOR_TEMP_OPTIONS,
                ),
                "color_temp_profile",
            ),
            "Balans bieli: gotowe presety (Warm/Natural/Cold) lub własne profile User 1–3, które odblokowują suwaki RGB poniżej",
        ),
        section("RGB"),
        sub(tooltip(
            star(slider("Czerwony (R)", monitor::VCP_RED, 100), "color_temp_red"),
            "Edytowalne tylko dla profili User 1–3",
        )),
        sub(tooltip(
            star(slider("Zielony (G)", monitor::VCP_GREEN, 100), "color_temp_green"),
            "Edytowalne tylko dla profili User 1–3",
        )),
        sub(tooltip(
            star(slider("Niebieski (B)", monitor::VCP_BLUE, 100), "color_temp_blue"),
            "Edytowalne tylko dla profili User 1–3",
        )),
        section("Odcień (Hue)"),
        sub(star(slider("Czerwony (R)", monitor::VCP_HUE_RED, 100), "hue_red")),
        sub(star(slider("Zielony (G)", monitor::VCP_HUE_GREEN, 100), "hue_green")),
        sub(star(slider("Niebieski (B)", monitor::VCP_HUE_BLUE, 100), "hue_blue")),
        sub(star(slider("Cyjan (C)", monitor::VCP_HUE_CYAN, 100), "hue_cyan")),
        sub(star(slider("Magenta (M)", monitor::VCP_HUE_MAGENTA, 100), "hue_magenta")),
        sub(star(slider("Żółty (Y)", monitor::VCP_HUE_YELLOW, 100), "hue_yellow")),
        section("Nasycenie (Saturation)"),
        sub(star(slider("Czerwony (R)", monitor::VCP_SATURATION_RED, 100), "saturation_red")),
        sub(star(slider("Zielony (G)", monitor::VCP_SATURATION_GREEN, 100), "saturation_green")),
        sub(star(slider("Niebieski (B)", monitor::VCP_SATURATION_BLUE, 100), "saturation_blue")),
        sub(star(slider("Cyjan (C)", monitor::VCP_SATURATION_CYAN, 100), "saturation_cyan")),
        sub(star(slider("Magenta (M)", monitor::VCP_SATURATION_MAGENTA, 100), "saturation_magenta")),
        sub(star(slider("Żółty (Y)", monitor::VCP_SATURATION_YELLOW, 100), "saturation_yellow")),
    ];
    Page { title: "Tryb obrazu", rows }
}

fn gaming() -> Page {
    Page {
        title: "Gaming",
        rows: vec![
            header("Wydajność"),
            tooltip(
                star(switch("Adaptive-Sync", monitor::VCP_ADAPTIVE_SYNC, 1, 0), "adaptive_sync"),
                "Synchronizuje odświeżanie monitora z klatkami GPU (VRR / FreeSync / G-Sync Compatible), eliminując rozrywanie obrazu (tearing)",
            ),
            tooltip(
                star(
                    toggles(
                        "Rozmiar ekranu (DualMode)",
                        monitor::VCP_SCREEN_SIZE,
                        &[0, 1],
                        &SCREEN_SIZE_OPTIONS,
                    ),
                    "screen_size",
                ),
                "Przełącza pełny ekran 27\" (4K do 160 Hz) oraz pomniejszony obszar 25\" do gier FPS (FHD do 320 Hz w Windows)",
            ),
            header("Nakładki"),
            star(switch("Licznik FPS/Hz", monitor::VCP_FPS_COUNTER, 1, 0), "fps_counter"),
            sub(toggles("Pozycja", monitor::VCP_FPS_POS, &CORNER_VALUES, &CORNER_OPTIONS)),
            star(switch("Celownik", monitor::VCP_CROSSHAIR, 1, 0), "crosshair"),
            sub(toggles("Kształt", monitor::VCP_CROSSHAIR_SHAPE, &[1, 2, 3, 4, 5, 6], &SHAPE_OPTIONS)),
            sub(row(
                "Kolor",
                Kind::Swatches {
                    values: &[0, 1, 2, 3, 4, 5, 6, 7],
                    options: &CROSSHAIR_COLOR_OPTIONS,
                    colors: &CROSSHAIR_COLORS,
                },
                Some(monitor::VCP_CROSSHAIR_COLOR),
            )),
            star(switch("Stoper", monitor::VCP_STOPWATCH, 1, 0), "stopwatch"),
            sub(toggles("Czas (min)", monitor::VCP_STOPWATCH_TIME, &[1, 2, 3, 4], &TIME_OPTIONS)),
            sub(toggles("Pozycja", monitor::VCP_STOPWATCH_POS, &CORNER_VALUES, &CORNER_OPTIONS)),
            star(switch("Czas gry", monitor::VCP_GAME_TIME, 1, 0), "game_time"),
            sub(toggles("Czas (min)", monitor::VCP_GAME_TIME_VAL, &[1, 2, 3, 4], &TIME_OPTIONS)),
            sub(toggles("Pozycja", monitor::VCP_GAME_TIME_POS, &CORNER_VALUES, &CORNER_OPTIONS)),
            tooltip(
                star(switch("Lupa", monitor::VCP_MAGNIFIER, 1, 0), "magnifier"),
                "Niedostępna przy włączonym Adaptive-Sync",
            ),
            sub(toggles("Powiększenie", monitor::VCP_MAGNIFIER_ZOOM, &[0, 1, 2], &ZOOM_OPTIONS)),
            sub(toggles("Rozmiar", monitor::VCP_MAGNIFIER_SIZE, &[1, 2, 3], &SMALL_MEDIUM_LARGE)),
            sub(toggles("Pozycja", monitor::VCP_MAGNIFIER_POS, &MAGNIFIER_POS_VALUES, &CENTER_OPTIONS)),
            tooltip(
                star(switch("Hawkeye Vision", monitor::VCP_HAWKEYE, 1, 0), "hawkeye"),
                "Luneta snajperska w rogu ekranu (GAME+) — powiększa centralny obszar celownika w osobnym okienku bez zasłaniania reszty widoku",
            ),
            sub(toggles("Rozmiar", monitor::VCP_HAWKEYE_SIZE, &[0, 1, 2], &SMALL_MEDIUM_LARGE)),
            sub(toggles("Pozycja", monitor::VCP_HAWKEYE_POS, &HAWKEYE_POS_VALUES, &CENTER_OPTIONS)),
            sub(toggles("Poziom", monitor::VCP_HAWKEYE_LEVEL, &[0, 1, 2, 3, 4], &LEVEL_OPTIONS)),
            tooltip(
                switch("Przypomnienie o przerwie", monitor::VCP_EYESHIELD_REMINDER, 1, 0),
                "Eyeshield Reminder. Przez DDC można je tylko włączyć (co 30 min) lub wyłączyć; inny odstęp ustawisz w OSD",
            ),
        ],
    }
}

fn inputs() -> Page {
    Page {
        title: "Wejścia i dźwięk",
        rows: vec![
            header("Sygnał"),
            choice(
                "Źródło sygnału",
                monitor::VCP_INPUT_SELECT,
                &monitor::values::INPUT_SELECT,
                &INPUT_OPTIONS,
            ),
            tooltip(
                choice(
                    "Zakres RGB (Output Range)",
                    monitor::VCP_OUTPUT_RANGE,
                    &monitor::OUTPUT_RANGE_VALUES,
                    &OUTPUT_RANGE_OPTIONS,
                ),
                "Zakres poziomów czerni i bieli sygnału: Pełny (0–255 dla PC), Ograniczony (16–235 dla konsol i TV) lub Auto",
            ),
            tooltip(
                toggles(
                    "Hub USB",
                    monitor::VCP_USB_HUB_SOURCE,
                    &monitor::values::USB_HUB_SOURCE,
                    &USB_HUB_OPTIONS,
                ),
                "Który port upstream obsługuje porty USB monitora",
            ),
            header("Dźwięk"),
            slider("Głośność", monitor::VCP_VOLUME, 100),
            switch("Wycisz", monitor::VCP_MUTE, 1, 0),
            header("Obraz w obrazie"),
            tooltip(
                choice("Tryb", monitor::VCP_PIP_MODE, &monitor::values::PIP_MODE, &PIP_MODE_OPTIONS),
                "Przy włączonym PIP/PBP monitor wyłącza m.in. DCR, HDR, Adaptive-Sync, DyDs i nakładki gamingowe",
            ),
            choice(
                "Źródło podrzędne",
                monitor::VCP_PIP_SOURCE,
                &monitor::values::PIP_SOURCE,
                &PIP_SOURCE_OPTIONS,
            ),
            tooltip(
                choice(
                    "Źródło dźwięku",
                    monitor::VCP_AUDIO_SOURCE,
                    &monitor::values::AUDIO_SOURCE,
                    &AUDIO_SOURCE_OPTIONS,
                ),
                "Dźwięk przy włączonym PIP/PBP; dostępne tylko podłączone wejścia",
            ),
            tooltip(
                toggles("Pozycja", monitor::VCP_PIP_POSITION, &CORNER_VALUES, &CORNER_OPTIONS),
                "Tylko w trybie PIP",
            ),
            tooltip(
                toggles("Rozmiar", monitor::VCP_PIP_SIZE, &monitor::values::PIP_SIZE, &PIP_SIZE_OPTIONS),
                "Tylko w trybie PIP",
            ),
            row("Zamień obrazy", Kind::Action(Action::PipSwap), Some(monitor::VCP_PIP_SWAP)),
            row("Resetuj ustawienia PIP", Kind::Action(Action::PipReset), Some(monitor::VCP_PIP_RESET)),
        ],
    }
}

fn lighting() -> Page {
    Page {
        title: "Oświetlenie",
        rows: vec![
            header("Podświetlenie LED"),
            switch("Oświetlenie LED", monitor::VCP_REAR_LED, 0, 1),
            tooltip(
                choice("Efekt", monitor::VCP_LED_MODE, &monitor::values::LED_MODE, &LED_MODE_OPTIONS),
                "Star – tylko kolor · Colorful Pearls – bez ustawień",
            ),
            row(
                "Kolor",
                Kind::Swatches {
                    values: &monitor::values::LED_COLOR,
                    options: &LED_COLOR_OPTIONS,
                    colors: &LED_COLORS,
                },
                Some(monitor::VCP_LED_COLOR),
            ),
            toggles(
                "Intensywność",
                monitor::VCP_LED_STRENGTH,
                &monitor::values::LED_STRENGTH,
                &LED_STRENGTH_OPTIONS,
            ),
            section("Kolory przód / tył"),
            sub(
                tooltip(
                    choice(
                        "Przód",
                        monitor::VCP_LED_FRONT_COLOR,
                        &monitor::values::LED_SIDE_COLOR,
                        &LED_SIDE_OPTIONS,
                    ),
                    "Tylko dla efektu Colorful Water",
                ),
            ),
            sub(choice(
                "Tył",
                monitor::VCP_LED_REAR_COLOR,
                &monitor::values::LED_SIDE_COLOR,
                &LED_SIDE_OPTIONS,
            )),
            header("Dioda zasilania"),
            toggles(
                "Jasność diody",
                monitor::VCP_POWER_LED,
                &monitor::values::POWER_LED,
                &POWER_LED_OPTIONS,
            ),
        ],
    }
}

fn monitor_page() -> Page {
    Page {
        title: "Monitor",
        rows: vec![
            header("Menu OSD"),
            tooltip(switch("Blokada OSD", monitor::VCP_OSD_LOCK, 1, 0), "Blokuje przyciski menu na monitorze"),
            tooltip(
                switch("Blokada przycisków skrótów", monitor::VCP_BUTTON_LOCK, 1, 2),
                "Blokuje przyciski 2 i 3 (Custom 1 / Custom 2)",
            ),
            choice(
                "Język",
                monitor::VCP_OSD_LANG,
                &OSD_LANGUAGE_VALUES,
                &OSD_LANGUAGE_OPTIONS,
            ),
            slider_range("Czas wyświetlania (s)", monitor::VCP_OSD_TIME, 5, 60),
            section("Położenie i przezroczystość"),
            sub(slider("Pozycja pozioma", monitor::VCP_OSD_H_POS, 100)),
            sub(slider("Pozycja pionowa", monitor::VCP_OSD_V_POS, 100)),
            sub(slider_factor("Przezroczystość", monitor::VCP_OSD_TRANS, 5, 20)),
            header("Zasilanie"),
            tooltip(
                toggles(
                    "Oszczędzanie energii",
                    monitor::VCP_POWER_SAVING,
                    &monitor::POWER_SAVING_VALUES,
                    &POWER_SAVING_OPTIONS,
                ),
                "Tryb eco ograniczający pobór mocy i maksymalną jasność podświetlenia (Lvl 1 / Lvl 2)",
            ),
            tooltip(
                switch("Zasilanie USB w uśpieniu", monitor::VCP_USB_POWER_SLEEP, 1, 0),
                "Porty USB monitora ładują, gdy monitor śpi",
            ),
            tooltip(
                switch("Quick Boot", monitor::VCP_QUICK_BOOT, 1, 0),
                "Skraca czas wybudzania monitora ze stanu czuwania kosztem nieco wyższego poboru mocy w spoczynku",
            ),
            row("Wyłącz monitor", Kind::Action(Action::PowerOff), None),
            header("Informacje"),
            text("Model", DynText::Model),
            text("Czas pracy", DynText::Usage),
            header("Przywracanie"),
            row("Resetuj kolory", Kind::Action(Action::ResetColors), None),
            row("Resetuj jasność i kontrast", Kind::Action(Action::ResetBrightnessContrast), None),
            row("Przywróć ustawienia fabryczne", Kind::Action(Action::ResetFactory), None),
        ],
    }
}

fn auto_hdr_page() -> Page {
    Page {
        title: "Auto Profiles",
        rows: vec![
            header("Auto Profiles"),
            row("Włącz Auto Profiles", Kind::AutoHdrToggle, None),
            row("Status", Kind::Text(DynText::AutoHdrStatus), None),
            row("Domyślny profil", Kind::AutoProfilesDefault, None),
            header("Monitorowane aplikacje"),
            row("Wykryj aplikacje", Kind::Action(Action::AutoHdrDiscover), None),
            row("Dodaj plik .exe", Kind::Action(Action::AutoHdrBrowse), None),
        ],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_aliases_cover_common_analogies() {
        let all: Vec<Row> = pages().into_iter().flat_map(|p| p.rows).collect();
        let find = |code: u8| all.iter().find(|r| r.code == Some(code)).expect("row");
        assert!(search_aliases(find(monitor::VCP_ADAPTIVE_SYNC)).contains("vrr"));
        assert!(search_aliases(find(monitor::VCP_LOCAL_DIMMING)).contains("fald"));
        assert!(search_aliases(find(monitor::VCP_DYDS)).contains("bfi"));
        assert!(search_aliases(find(monitor::VCP_USB_HUB_SOURCE)).contains("kvm"));
        assert!(search_aliases(find(monitor::VCP_PIP_MODE)).contains("split screen"));
    }
}



