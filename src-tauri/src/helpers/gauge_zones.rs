use crate::models::GaugeZone;

/// Resolve severity token from value + zone list.
pub fn resolve(value: f64, zones: &[GaugeZone]) -> &'static str {
    if zones.is_empty() {
        return "success";
    }
    for z in zones {
        if value <= z.hi {
            return severity_to_token(&z.severity);
        }
    }
    severity_to_token(&zones.last().unwrap().severity)
}

pub fn severity_to_color(severity: &str) -> &'static str {
    to_color(severity_to_token(severity))
}

pub fn to_color(token: &str) -> &'static str {
    match token {
        "warning" => "var(--chart-2)",
        "destructive" => "var(--destructive)",
        _ => "var(--chart-1)",
    }
}

pub fn to_bar_class(token: &str) -> &'static str {
    match token {
        "warning" => "bg-warning",
        "destructive" => "bg-destructive",
        _ => "bg-primary",
    }
}

fn severity_to_token(severity: &str) -> &'static str {
    match severity {
        "normal" => "success",
        "warning" => "warning",
        "critical" => "destructive",
        _ => "success",
    }
}
