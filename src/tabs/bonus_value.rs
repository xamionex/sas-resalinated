//! Value field of the Bonus sections: a number by default, switchable to a formula.

use eframe::egui;
use egui::Ui;
use std::collections::BTreeMap;

/// Variable name and what it holds.
pub type Variable = (&'static str, &'static str);

/// The formula that was left by switching to a number, and the number it was replaced with.
type Stash = (String, String);

fn number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|value| value.is_finite())
}

/// What a formula becomes as a number. One without variables keeps its result, any other becomes the unset value.
fn formula_as_number(text: &str, unset: &str) -> String {
    sas_parser::value_expr::parse_value_expr(text)
        .and_then(|expr| sas_parser::value_expr::eval_value_expr(&expr, &BTreeMap::new()))
        .ok()
        .filter(|value| value.is_finite())
        .map(|value| value.to_string())
        .unwrap_or_else(|| unset.to_string())
}

/// Edits `value`, where an empty string means unset. `unset` is what a number field stores for zero or a dropped formula.
/// Returns true when the value changed.
pub fn value_field(
    ui: &mut Ui,
    key: impl std::hash::Hash + std::fmt::Debug,
    value: &mut String,
    speed: f64,
    unset: Option<&str>,
    check: fn(&str) -> Result<f64, String>,
    variables: &[Variable],
) -> bool {
    let mode_id = egui::Id::new(("bonus_formula_mode", &key));
    let stash_id = egui::Id::new(("bonus_formula_stash", &key));
    let written = !value.trim().is_empty() && number(value).is_none();
    let formula = written || ui.data(|data| data.get_temp::<bool>(mode_id)).unwrap_or(false);
    // Stays in formula mode while the text passes through a plain number during typing.
    ui.data_mut(|data| data.insert_temp(mode_id, formula));

    let before = value.clone();
    ui.horizontal(|ui| {
        if formula {
            let names: Vec<&str> = variables.iter().map(|variable| variable.0).collect();
            ui.add(
                egui::TextEdit::singleline(value)
                    .hint_text("e.g. lvl * 2")
                    .desired_width(220.0),
            )
            .on_hover_text(format!("Variables: {}", names.join(", ")));
        } else {
            let mut shown = number(value).unwrap_or(0.0);
            if ui
                .add(egui::DragValue::new(&mut shown).speed(speed).max_decimals(4))
                .changed()
            {
                *value = match unset {
                    Some(unset) if shown == 0.0 => unset.to_string(),
                    _ => shown.to_string(),
                };
            }
        }

        let (label, hint) = if formula {
            ("Number", "Switch to a plain number")
        } else {
            ("Formula", "Switch to a formula that can use variables")
        };
        if ui.small_button(label).on_hover_text(hint).clicked() {
            if formula {
                let number = formula_as_number(value, unset.unwrap_or_default());
                if written {
                    let stash: Stash = (value.clone(), number.clone());
                    ui.data_mut(|data| data.insert_temp(stash_id, stash));
                }
                *value = number;
            } else if let Some((text, left)) = ui.data(|data| data.get_temp::<Stash>(stash_id))
                && left == *value
            {
                *value = text;
            }
            ui.data_mut(|data| data.insert_temp(mode_id, !formula));
        }

        if formula
            && !value.trim().is_empty()
            && let Err(error) = check(value)
        {
            ui.colored_label(egui::Color32::LIGHT_RED, "invalid")
                .on_hover_text(error);
        }
    });
    *value != before
}

/// Collapsed reference of what a formula may use.
pub fn formula_help(ui: &mut Ui, id: &str, variables: &[Variable]) {
    egui::CollapsingHeader::new("Formula help")
        .id_salt(id)
        .show(ui, |ui| {
            egui::Grid::new((id, "variables"))
                .num_columns(2)
                .spacing([12.0, 2.0])
                .show(ui, |ui| {
                    for (name, meaning) in variables {
                        ui.monospace(*name);
                        ui.label(*meaning);
                        ui.end_row();
                    }
                });
            ui.label("Operators: + - * / %, comparisons == != < <= > >=, and, or, not, and condition ? a : b.");
            ui.label("Functions: min(a, b), max(a, b), clamp(x, low, high), pow(x, y), sqrt(x), abs(x), floor(x), ceil(x), round(x).");
            ui.label("Examples: lvl * 2, str >= 20 ? 0.1 : 0, min(gold / 100000, 0.5).");
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_constant_formula_keeps_its_value_as_a_number() {
        assert_eq!(formula_as_number("1 / 4", ""), "0.25");
        assert_eq!(formula_as_number("lvl * 2", ""), "");
        assert_eq!(formula_as_number("lvl * 2", "1"), "1");
        assert_eq!(formula_as_number("", ""), "");
        assert!(number("0.5").is_some() && number("lvl").is_none() && number("inf").is_none());
    }
}
