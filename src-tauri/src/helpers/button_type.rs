pub fn to_label(button_type: &str) -> &'static str {
    match button_type {
        "Toggle" => "toggle",
        "Momentary" => "momentary",
        "ThreePositionUp" | "ThreePositionDown" => "3pos",
        "Set" => "set",
        "Switch" => "switch",
        _ => "",
    }
}

pub fn to_color(button_type: &str) -> &'static str {
    match button_type {
        "Toggle" => "var(--chart-1)",
        "Momentary" => "var(--chart-2)",
        "ThreePositionUp" | "ThreePositionDown" => "var(--primary)",
        "Set" | "Switch" => "var(--chart-3)",
        _ => "var(--muted-foreground)",
    }
}
