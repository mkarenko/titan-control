//! Time-of-day brightness curve model and smooth cyclic interpolation.
//!
//! Points are stored as minutes after midnight. Every non-empty normalized curve has explicit endpoints at
//! 00:00 and 24:00. Catmull–Rom interpolation uses neighboring points on both sides of each segment, including
//! across midnight, so the rendered curve does not have a flat spot at every point.

use serde::{Deserialize, Serialize};

pub const MINUTES_PER_DAY: u16 = 24 * 60;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrightnessPoint {
    /// Minute after midnight, clamped to `0..=1440`.
    pub minute: u16,
    /// Monitor brightness in percent, clamped to `0..=100`.
    pub brightness: u8,
}

impl BrightnessPoint {
    pub fn new(minute: u16, brightness: u8) -> Self {
        Self {
            minute: minute.min(MINUTES_PER_DAY),
            brightness: brightness.min(100),
        }
    }
}

fn default_points() -> Vec<BrightnessPoint> {
    vec![BrightnessPoint::new(0, 50), BrightnessPoint::new(MINUTES_PER_DAY, 50)]
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct BrightnessCurve {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default = "default_points")]
    pub points: Vec<BrightnessPoint>,
}

impl Default for BrightnessCurve {
    fn default() -> Self {
        Self {
            enabled: false,
            points: default_points(),
        }
    }
}

impl BrightnessCurve {
    pub fn normalized(mut self) -> Self {
        if self.points.is_empty() {
            self.points = default_points();
        }
        self.points = normalized_points(self.points);
        self
    }
}

/// Sorts points and keeps the last value at a duplicate minute.
pub fn normalize_points(points: Vec<BrightnessPoint>) -> Vec<BrightnessPoint> {
    let mut points: Vec<BrightnessPoint> = points
        .into_iter()
        .map(|point| BrightnessPoint::new(point.minute, point.brightness))
        .collect();
    points.sort_by_key(|point| point.minute);

    let mut normalized: Vec<BrightnessPoint> = Vec::with_capacity(points.len());
    for point in points {
        if normalized.last().is_some_and(|last| last.minute == point.minute) {
            *normalized.last_mut().expect("last point exists") = point;
        } else {
            normalized.push(point);
        }
    }
    normalized
}

/// Normalizes and guarantees the two fixed, brightness-synchronized endpoints. Empty curves stay empty.
pub fn normalized_points(points: Vec<BrightnessPoint>) -> Vec<BrightnessPoint> {
    let mut points = normalize_points(points);
    if points.is_empty() {
        return points;
    }
    let first = points.first().map(|point| point.brightness).unwrap_or(50);
    let last = points.last().map(|point| point.brightness).unwrap_or(first);
    if !points.iter().any(|point| point.minute == 0) {
        points.push(BrightnessPoint::new(0, first));
    }
    if !points.iter().any(|point| point.minute == MINUTES_PER_DAY) {
        points.push(BrightnessPoint::new(MINUTES_PER_DAY, last));
    }
    let left = points
        .iter()
        .find(|point| point.minute == 0)
        .map(|point| point.brightness)
        .unwrap_or(first);
    if let Some(right) = points.iter_mut().find(|point| point.minute == MINUTES_PER_DAY) {
        right.brightness = left;
    }
    normalize_points(points)
}

fn catmull_rom(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * (2.0 * p1
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}

/// Evaluates the curve at a minute after midnight. Empty curves have no value.
pub fn brightness_at(points: &[BrightnessPoint], minute: u16) -> Option<u8> {
    let points = normalized_points(points.to_vec());
    brightness_at_normalized(&points, minute)
}

/// Evaluates an already normalized curve without allocating or rounding painted samples.
pub fn brightness_at_normalized_f64(points: &[BrightnessPoint], minute: u16) -> Option<f64> {
    let first = points.first()?;
    let minute = minute.min(MINUTES_PER_DAY);
    if let Some(point) = points.iter().find(|point| point.minute == minute) {
        return Some(point.brightness as f64);
    }
    if points.len() == 1 {
        return Some(first.brightness as f64);
    }

    // Previous day, current day, next day. Excluding the boundary copies avoids duplicate times while
    // preserving synchronized endpoint values.
    let day = MINUTES_PER_DAY as i32;
    let mut extended: Vec<(i32, u8)> = Vec::with_capacity(points.len() * 3);
    for offset in [-day, 0, day] {
        for point in points {
            if (offset == -day && point.minute == 0) || (offset == day && point.minute == MINUTES_PER_DAY) {
                continue;
            }
            extended.push((point.minute as i32 + offset, point.brightness));
        }
    }
    extended.sort_by_key(|entry| entry.0);

    for index in 0..extended.len().saturating_sub(1) {
        let p1 = extended[index];
        let p2 = extended[index + 1];
        let target = minute as i32;
        if target < p1.0 || target > p2.0 || p2.0 <= p1.0 {
            continue;
        }
        let p0 = if index > 0 { extended[index - 1] } else { p1 };
        let p3 = extended.get(index + 2).copied().unwrap_or(p2);
        let t = (minute as i32 - p1.0) as f64 / (p2.0 - p1.0) as f64;
        let value = catmull_rom(
            p0.1 as f64,
            p1.1 as f64,
            p2.1 as f64,
            p3.1 as f64,
            t,
        );
        return Some(value.clamp(0.0, 100.0));
    }
    None
}

/// Evaluates an already normalized curve and rounds only the final monitor value.
pub fn brightness_at_normalized(points: &[BrightnessPoint], minute: u16) -> Option<u8> {
    brightness_at_normalized_f64(points, minute)
        .map(|value| value.round().clamp(0.0, 100.0) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_single_point_curves_are_well_defined() {
        assert_eq!(brightness_at(&[], 100), None);
        let constant = vec![BrightnessPoint::new(600, 37)];
        assert_eq!(brightness_at(&constant, 0), Some(37));
        assert_eq!(brightness_at(&constant, 1439), Some(37));
    }

    #[test]
    fn smooth_curve_wraps_through_explicit_endpoints() {
        let points = vec![
            BrightnessPoint::new(0, 20),
            BrightnessPoint::new(720, 80),
            BrightnessPoint::new(1440, 20),
        ];
        assert_eq!(brightness_at(&points, 0), Some(20));
        assert_eq!(brightness_at(&points, 720), Some(80));
        assert_eq!(brightness_at(&points, 1440), Some(20));
        assert!(brightness_at(&points, 360).is_some_and(|value| (20..=80).contains(&value)));
        assert!(brightness_at(&points, 1080).is_some_and(|value| (20..=80).contains(&value)));
        assert!(brightness_at(&points, 1439).is_some_and(|value| (20..=80).contains(&value)));
    }

    #[test]
    fn endpoints_are_added_to_legacy_curves() {
        let points = vec![BrightnessPoint::new(360, 0), BrightnessPoint::new(1080, 100)];
        assert_eq!(brightness_at(&points, 0), Some(0));
        assert_eq!(brightness_at(&points, 360), Some(0));
        assert!(brightness_at(&points, 720).is_some_and(|value| value <= 100));
        assert_eq!(brightness_at(&points, 1080), Some(100));
        assert_eq!(brightness_at(&points, 1440), Some(0));
    }

    #[test]
    fn differing_endpoints_are_synchronized() {
        let points = vec![
            BrightnessPoint::new(0, 39),
            BrightnessPoint::new(600, 50),
            BrightnessPoint::new(1440, 68),
        ];
        let normalized = normalized_points(points.clone());
        assert_eq!(normalized.first().map(|point| point.brightness), Some(39));
        assert_eq!(normalized.last().map(|point| point.brightness), Some(39));
        assert_eq!(brightness_at(&points, 0), Some(39));
        assert_eq!(brightness_at(&points, 1440), Some(39));
    }

    #[test]
    fn normalization_sorts_deduplicates_and_clamps() {
        let points = normalize_points(vec![
            BrightnessPoint { minute: 720, brightness: 200 },
            BrightnessPoint { minute: 0, brightness: 10 },
            BrightnessPoint { minute: 720, brightness: 30 },
            BrightnessPoint { minute: 1440, brightness: 40 },
        ]);
        assert_eq!(
            points,
            vec![
                BrightnessPoint::new(0, 10),
                BrightnessPoint::new(720, 30),
                BrightnessPoint::new(1440, 40),
            ]
        );
    }

    #[test]
    fn default_and_legacy_curves_have_linked_endpoints() {
        let default = BrightnessCurve::default();
        assert_eq!(
            default.points,
            vec![BrightnessPoint::new(0, 50), BrightnessPoint::new(1440, 50)]
        );
        assert_eq!(brightness_at(&default.points, 1440), Some(50));

        let legacy = BrightnessCurve {
            enabled: false,
            points: vec![BrightnessPoint::new(600, 37)],
        }
        .normalized();
        assert_eq!(legacy.points.first().map(|point| point.minute), Some(0));
        assert_eq!(legacy.points.last().map(|point| point.minute), Some(1440));
        assert_eq!(legacy.points.first().map(|point| point.brightness), Some(37));
        assert_eq!(legacy.points.last().map(|point| point.brightness), Some(37));
    }

    #[test]
    fn catmull_rom_is_bounded_and_not_linear_between_points() {
        let points = vec![BrightnessPoint::new(0, 0), BrightnessPoint::new(720, 100)];
        let first = brightness_at(&points, 180).expect("first quarter");
        let middle = brightness_at(&points, 360).expect("middle");
        let third = brightness_at(&points, 540).expect("third quarter");
        assert!(first <= middle && middle <= third);
        assert_ne!(first, 25, "Catmull–Rom must not be the old linear ramp");
        for minute in 0..=1440 {
            assert!(brightness_at(&points, minute).is_some_and(|value| value <= 100));
        }
    }
}
