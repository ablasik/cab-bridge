use serde::{Deserialize, Serialize};

use crate::models::{ControllerProfile, ControllerState, SimulatorState};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DrivingClassification {
    pub id: String,
    pub label: String,
    pub color: String,
    pub icon: String,
    pub sub_label: String,
    pub is_active: bool,
    pub is_reverse: bool,
    pub motor_current: f64,
    pub speed: f64,
}

pub fn classify(
    state: &ControllerState,
    sim_state: &SimulatorState,
    profile: &ControllerProfile,
) -> DrivingClassification {
    let cfg = &profile.driving_state;

    let throttle_norm = if !profile.axes.is_empty() && !state.axes.is_empty() {
        state.axes[0].max(0) as f64 / 16383.0
    } else {
        0.0
    };
    let brake_norm = if profile.axes.len() > 1 && state.axes.len() > 1 {
        state.axes[1].max(0) as f64 / 16383.0
    } else {
        0.0
    };

    let pipe = *sim_state
        .gauges
        .get("physics_output_eu07/pipe_pressure")
        .unwrap_or(&5.0);
    let cyl = *sim_state
        .gauges
        .get("physics_output_eu07/brake_cylinder1_pressure")
        .unwrap_or(&0.0);
    let motor = *sim_state
        .gauges
        .get("physics_output_eu07/motor12_current")
        .unwrap_or(&0.0);
    let speed = *sim_state
        .gauges
        .get("physics_output_eu07/hasler_speed")
        .unwrap_or(&0.0);

    let id = if brake_norm > cfg.emergency_brake_norm {
        "emergency"
    } else {
        let tract =
            throttle_norm > cfg.traction_throttle_norm && motor > cfg.traction_motor_threshold;
        let pneu = pipe < cfg.pipe_pressure_threshold || cyl > cfg.cylinder_pressure_threshold;
        let ed = !tract && motor > cfg.ed_motor_current_threshold && speed > cfg.ed_speed_threshold;

        if ed && pneu {
            "blended"
        } else if ed {
            "ed"
        } else if pneu {
            "pneumatic"
        } else if tract {
            "traction"
        } else {
            "coasting"
        }
    };

    let (label, color, icon) = match id {
        "emergency" => ("EMERGENCY", "var(--destructive)", "!!"),
        "blended" => ("BLENDED", "var(--chart-4)", "\u{27D0}"),
        "ed" => ("ED BRAKE", "var(--chart-3)", "\u{27F2}"),
        "pneumatic" => ("PNEUMATIC", "var(--warning)", "\u{25CE}"),
        "traction" => ("TRACTION", "var(--success)", "\u{27F6}"),
        _ => ("COASTING", "var(--muted-foreground)", "\u{2014}"),
    };

    let sub_label = match id {
        "traction" => format!("Throttle {:.0}%", throttle_norm * 100.0),
        "ed" => "Regen \u{2192} Grid".to_string(),
        "pneumatic" => format!("Cyl {:.1} bar", cyl),
        "blended" => "ED + Pneumatic".to_string(),
        "emergency" => "Full pipe dump".to_string(),
        _ => "Idle".to_string(),
    };

    DrivingClassification {
        id: id.to_string(),
        label: label.to_string(),
        color: color.to_string(),
        icon: icon.to_string(),
        sub_label,
        is_active: id != "coasting",
        is_reverse: id == "ed" || id == "blended",
        motor_current: motor,
        speed,
    }
}
