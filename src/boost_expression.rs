//! Expression entries of the SaS2 talisman and artifact boosts.

use eframe::egui;
use egui::Ui;
use std::collections::BTreeMap;

/// The keywords SaS2Resalter provides. Derived maximums are left out because they read the boosts.
pub const BOOST_KEYWORDS: [&str; 14] = [
    "lvl", "str", "dex", "vit", "will", "end", "mag", "wis", "luck", "hp", "mp", "sp", "gold",
    "salt",
];

/// Value with every keyword at 10, or why the loader would reject the expression.
pub fn check_expression(text: &str) -> Result<f64, String> {
    let expr = sas_parser::value_expr::parse_value_expr(text)?;
    let mut used = Vec::new();
    sas_parser::value_expr::expression_keywords(&expr, &mut used);
    if let Some(name) = used
        .iter()
        .find(|name| !BOOST_KEYWORDS.contains(&name.as_str()))
    {
        return Err(format!("unsupported keyword '{name}'"));
    }
    let context: BTreeMap<String, f64> = BOOST_KEYWORDS
        .iter()
        .map(|name| (name.to_string(), 10.0))
        .collect();
    sas_parser::value_expr::eval_value_expr(&expr, &context)
}

/// Text field with the check result as hover text.
pub fn expression_field(ui: &mut Ui, text: &mut String) {
    let status = (!text.trim().is_empty()).then(|| check_expression(text));
    let color = match status {
        Some(Err(_)) => egui::Color32::LIGHT_RED,
        _ => ui.visuals().text_color(),
    };
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .hint_text("none")
            .text_color(color)
            .desired_width(200.0),
    );
    let hint = format!("Keywords: {}", BOOST_KEYWORDS.join(", "));
    match status {
        Some(Ok(value)) => response.on_hover_text(format!(
            "{value:.2} with every keyword at 10. Replaces Min, Max and Static.\n{hint}"
        )),
        Some(Err(error)) => response.on_hover_text(format!("{error}\n{hint}")),
        None => response.on_hover_text(hint),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expressions_allow_only_loader_keywords() {
        assert_eq!(check_expression("lvl * 2 + str"), Ok(30.0));
        assert!(check_expression("xhp * 0.1").is_err());
        assert!(check_expression("max(1, xsp)").is_err());
        assert!(check_expression("2 +").is_err());
    }
}
