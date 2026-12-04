//! The Titan Army P275M* series: what each model is and which features it has, so the app offers only what the
//! detected monitor can do.
//!
//! The data comes from the manufacturer's pages, retailer listings and reviews (October 2026) and from the owner's
//! notes; only the P275MV PLUS has been tried on real hardware. A feature marked `None` is unknown and stays
//! available. The model is recognised by the name in the monitor's EDID (the EDID of the regular P275MV PLUS and
//! of the Enhanced version carries the same name).

/// A model of the series.
pub struct Model {
    /// Normalised EDID names (see [`normalise`]).
    pub names: &'static [&'static str],
    /// Dynamic backlight modes DyDs (and the DyDs picture modes).
    pub dyds: Option<bool>,
    /// RGB lighting of the monitor (the LED page).
    pub led: Option<bool>,
    /// Ambient light sensor (switch over DDC code DA, which no model has been seen to answer yet).
    pub light_sensor: Option<bool>,
    /// USB hub and USB-C (the upstream selection and the USB power setting).
    pub usb: Option<bool>,
}

pub const MODELS: &[Model] = &[
    Model {
        names: &["P275MV"],
        dyds: Some(false),
        led: Some(false),
        light_sensor: Some(false),
        usb: Some(true),
    },
    Model {
        names: &["P275MVA"],
        dyds: Some(true),
        led: Some(false),
        light_sensor: Some(true),
        usb: Some(false),
    },
    Model {
        names: &["P275MVPLUS", "P275MVPLUSENHANCED"],
        dyds: Some(true),
        led: Some(true),
        light_sensor: Some(false),
        usb: Some(true),
    },
    Model {
        names: &["P275MVMAX"],
        dyds: Some(true),
        led: Some(true),
        light_sensor: Some(false),
        usb: Some(true),
    },
    Model {
        names: &["P275MR"],
        dyds: None,
        led: None,
        light_sensor: None,
        usb: None,
    },
    Model {
        names: &["P275MS"],
        dyds: Some(false),
        led: Some(false),
        light_sensor: Some(false),
        usb: Some(false),
    },
    Model {
        names: &["P275MS+", "P275MSPLUS"],
        dyds: Some(true),
        led: Some(true),
        light_sensor: Some(true),
        usb: Some(false),
    },
];

/// Upper case, without spaces, dashes and the brand: `Titan Army P275MV-A` → `P275MVA`.
fn normalise(name: &str) -> String {
    let upper: String = name.to_uppercase().chars().filter(|c| !matches!(c, ' ' | '-' | '_')).collect();
    upper.strip_prefix("TITANARMY").unwrap_or(&upper).to_string()
}

/// The model with this EDID name; `None` when it is not one of the known models (a P275M* of a newer model, for
/// example): then nothing is hidden.
pub fn detect(edid_name: &str) -> Option<&'static Model> {
    let name = normalise(edid_name);
    MODELS.iter().find(|model| model.names.contains(&name.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edid_names_are_recognised() {
        let first_name = |name: &str| detect(name).map(|model| model.names[0]);
        assert_eq!(first_name("P275MV PLUS"), Some("P275MVPLUS"));
        assert_eq!(first_name("Titan Army P275MV-A"), Some("P275MVA"));
        assert_eq!(first_name("p275mv max"), Some("P275MVMAX"));
        assert_eq!(first_name("P275MS+"), Some("P275MS+"));
        assert_eq!(first_name("P275MV"), Some("P275MV"));
        assert!(detect("P275MX").is_none());
        assert!(detect("LG ULTRAGEAR").is_none());
    }

    #[test]
    fn every_model_has_unique_normalised_names() {
        let mut names: Vec<&str> = MODELS.iter().flat_map(|model| model.names.iter().copied()).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
        assert!(MODELS.iter().flat_map(|model| model.names).all(|name| normalise(name) == *name));
    }
}
