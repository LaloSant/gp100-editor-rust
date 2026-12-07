use egui::{Color32, Context, Rounding, Stroke, Visuals};

pub(in crate::app) fn apply(ctx: &Context) {
    let mut visuals = Visuals::dark();
    visuals.panel_fill = Color32::from_rgb(25, 26, 31);
    visuals.window_fill = Color32::from_rgb(31, 32, 38);
    visuals.extreme_bg_color = Color32::from_rgb(15, 16, 20);
    visuals.faint_bg_color = Color32::from_rgb(37, 39, 47);
    visuals.selection.bg_fill = Color32::from_rgb(52, 94, 210);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(132, 164, 255));
    visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(34, 36, 44);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(43, 45, 54);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(58, 65, 82);
    visuals.widgets.active.bg_fill = Color32::from_rgb(49, 91, 196);
    visuals.window_rounding = Rounding::same(8.0);
    ctx.set_visuals(visuals);
}

pub(in crate::app) fn parse_hex_color(hex: &str) -> Color32 {
    let hex = hex.strip_prefix('#').unwrap_or(hex);
    if hex.len() != 6 {
        return Color32::LIGHT_BLUE;
    }
    let Ok(red) = u8::from_str_radix(&hex[0..2], 16) else {
        return Color32::LIGHT_BLUE;
    };
    let Ok(green) = u8::from_str_radix(&hex[2..4], 16) else {
        return Color32::LIGHT_BLUE;
    };
    let Ok(blue) = u8::from_str_radix(&hex[4..6], 16) else {
        return Color32::LIGHT_BLUE;
    };
    Color32::from_rgb(red, green, blue)
}
