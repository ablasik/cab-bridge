pub fn to_css_var(color: &str) -> &'static str {
    match color.to_lowercase().as_str() {
        "red" => "var(--destructive)",
        "orange" => "var(--chart-5)",
        "yellow" => "var(--chart-2)",
        "green" => "var(--chart-1)",
        "blue" => "var(--primary)",
        _ => "var(--muted-foreground)",
    }
}

pub fn to_status_token(color: &str) -> &'static str {
    match color.to_lowercase().as_str() {
        "red" => "destructive",
        "orange" | "yellow" => "warning",
        "green" => "success",
        _ => "muted-foreground",
    }
}
