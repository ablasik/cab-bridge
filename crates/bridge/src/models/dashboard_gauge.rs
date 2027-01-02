use serde::{Deserialize, Serialize};

use super::{GaugeZone, Severity, to_game};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardGauge {
    pub name: String,
    pub mqtt_topic: String,
    pub unit: String,
    #[serde(default)]
    pub min: f64,
    #[serde(default = "default_max")]
    pub max: f64,
    #[serde(default)]
    pub decimals: u8,
    #[serde(default)]
    pub zones: Vec<GaugeZone>,
}

impl DashboardGauge {
    /// A zone reaches from the one below it up to its `hi`, in whatever order they were entered. Above all of them the
    /// highest counts, and the most serious one of two with the same end.
    pub fn severity(&self, value: f64) -> Severity {
        // The game sends 4.8 as 4.80000019.
        let around = self.zones.iter().map(|z| z.hi);
        let around = around.filter(|hi| to_game(value) <= to_game(*hi));
        let end = around.min_by(f64::total_cmp);
        let end = end.or_else(|| self.zones.iter().map(|z| z.hi).max_by(f64::total_cmp));
        let zones = self.zones.iter().filter(|z| Some(z.hi) == end);
        zones.map(|z| z.severity).max().unwrap_or_default()
    }
}

fn default_max() -> f64 {
    100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_order_of_the_zones_does_not_matter() {
        let zone = |hi, severity| GaugeZone { hi, severity };
        let mut gauge = DashboardGauge {
            name: "Pipe".into(),
            mqtt_topic: "a/pipe".into(),
            unit: "bar".into(),
            min: 0.0,
            max: 10.0,
            decimals: 1,
            zones: vec![
                zone(3.0, Severity::Critical),
                zone(5.0, Severity::Warning),
                zone(8.0, Severity::Normal),
            ],
        };
        for _ in 0..gauge.zones.len() {
            gauge.zones.rotate_left(1);
            let found = [1.0, 3.0, 4.0, 6.0, 9.0].map(|v| gauge.severity(v));
            assert_eq!(
                found,
                [
                    Severity::Critical,
                    Severity::Critical,
                    Severity::Warning,
                    Severity::Normal,
                    Severity::Normal
                ]
            );
        }
        // "Add Zone" starts each one at the end of the gauge.
        gauge.zones = vec![zone(10.0, Severity::Normal), zone(10.0, Severity::Critical)];
        for _ in 0..gauge.zones.len() {
            gauge.zones.rotate_left(1);
            assert_eq!(
                [9.0, 11.0].map(|v| gauge.severity(v)),
                [Severity::Critical; 2]
            );
        }
        gauge.zones = vec![zone(4.8, Severity::Warning), zone(10.0, Severity::Normal)];
        assert_eq!(gauge.severity(4.8_f32.into()), Severity::Warning);
        gauge.zones.clear();
        assert_eq!(gauge.severity(1.0), Severity::Normal);
    }
}
