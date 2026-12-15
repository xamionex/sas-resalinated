//! Spell scripting language: AST, text parser/formatter, validator and dry-run evaluator.
//!
//! The editor exposes two views of the same AST: a block editor (simple mode) and the text
//! syntax (advanced mode). Presets store the serialized AST in `spell_scripts.json`; the
//! loaders execute that AST directly.

pub mod api;
pub mod ast;
pub mod eval;
pub mod format;
pub mod graph;
pub mod graph_eval;
pub mod graph_validate;
pub mod parser;
pub mod validate;

pub use ast::{Branch, EVENTS, Expr, FunctionDef, SCRIPT_SCHEMA_VERSION, ScriptDef, Stmt};
pub use graph::{
    CallKind, GraphFunctionDef, GraphLink, GraphNode, GraphScript, NodeGraph, NodeKind, PortDef,
    PortKind, GRAPH_SCHEMA_VERSION, default_input_expr, default_node_for_kind, input_ports,
    migrate_legacy_script, new_function_graph, output_ports, output_ports_for_function,
    starter_graph_script, target_params,
};
pub use eval::{DryRunHost, DryRunResult, EvalLimits, HostAction, Value, dry_run, run_event};
pub use parser::{ScriptError, parse_expr_text, parse_script};
pub use graph_eval::dry_run_graph;
pub use graph_validate::validate_graph_script;
pub use validate::validate_script;

/// Parse text and run the static validator. The parser fills `source` with the canonical text.
pub fn parse_and_validate(
    id: &str,
    name: &str,
    source: &str,
) -> Result<ScriptDef, Vec<ScriptError>> {
    let script = parse_script(id, name, source).map_err(|e| vec![e])?;
    let errors = validate_script(&script);
    if errors.is_empty() {
        Ok(script)
    } else {
        Err(errors)
    }
}

/// A new script with a working starter program: one projectile along the aim angle.
pub fn starter_script(id: &str, name: &str) -> ScriptDef {
    let source = "event cast:\n  spawn_projectile(\"fire_orb\", self_x(), self_y(), aim_angle(), 600, 10, \"fire\")\n";
    parse_script(id, name, source).unwrap_or_else(|_| ScriptDef {
        id: id.to_string(),
        name: name.to_string(),
        ..Default::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_text_and_ast() {
        let source = r#"event cast:
  let angle = aim_angle()
  let side = self_facing()
  repeat 3:
    spawn_projectile("fire_orb", self_x() + side * 10, self_y(), angle + (rand(-10, 10)), 600, 20 * (1 + 0.5), "fire")
    wait 0.1
  if self_hp() < 50 and self_mp() >= 10:
    heal(25)
    debug("healed")
  else if self_hp() < 10:
    debug("low")
  else:
    play_sound("heal")

event tick:
  debug(time())

func burst(count, angle):
  let i = 0
  while i < count:
    spawn_effect("spark", self_x(), self_y(), angle, 1)
    change i by 1
  return i
"#;
        let script = parse_script("test", "Test", source).unwrap();
        assert!(validate_script(&script).is_empty());
        let text = format::format_script(&script);
        let reparsed = parse_script("test", "Test", &text).unwrap();
        assert_eq!(script.cast, reparsed.cast);
        assert_eq!(script.tick, reparsed.tick);
        assert_eq!(script.functions, reparsed.functions);
        assert_eq!(text, format::format_script(&reparsed));
    }

    #[test]
    fn ternary_and_precedence_preserved() {
        let cases = [
            "a ? b : c ? d : e",
            "(a + b) * c",
            "a + b * c",
            "not (a and b)",
            "not a == b",
            "-(a * b)",
            "a - (b - c)",
        ];
        for case in cases {
            let expr = parse_expr_text(case).unwrap();
            let text = format::format_expr(&expr);
            let reparsed = parse_expr_text(&text).unwrap_or_else(|e| {
                panic!("failed to reparse '{}' from '{}': {}", text, case, e)
            });
            assert_eq!(expr, reparsed, "case {}", case);
        }
    }

    #[test]
    fn parser_reports_line_numbers() {
        let err = parse_script("bad", "Bad", "event cast:\n  let x = 1\n  nope(").unwrap_err();
        assert_eq!(err.line, 3);
        assert!(err.message.contains("expected"));
    }

    #[test]
    fn validator_catches_unknown_function_and_variable() {
        let script = parse_script(
            "bad",
            "Bad",
            "event cast:\n  let x = 1\n  foo(x)\n  spawn_projectile(\"a\", y, 0, 0, 0, 1, \"fire\")\n",
        )
        .unwrap();
        let errors = validate_script(&script);
        assert!(errors.iter().any(|e| e.message.contains("unknown function 'foo'")));
        assert!(errors.iter().any(|e| e.message.contains("unknown variable 'y'")));
    }

    #[test]
    fn validator_catches_unknown_projectile_kind_and_element() {
        let script = parse_script(
            "bad_assets",
            "Bad Assets",
            "event cast:\n  spawn_projectile(\"ice_orb\", 0, 0, 0, 10, 1, \"ice\")\n  damage_area(0, 0, 10, 1, \"arcane\")\n",
        )
        .unwrap();
        let errors = validate_script(&script);
        assert!(errors.iter().any(|e| e.message.contains("unknown kind 'ice_orb'")));
        assert!(errors.iter().any(|e| e.message.contains("unknown element 'ice'")));
    }

    #[test]
    fn validator_catches_arity_and_void_in_expression() {
        let script = parse_script(
            "bad",
            "Bad",
            "func f(a):\n  return a\n\nfunc g():\n  return f(1, 2)\n\nevent cast:\n  let x = play_sound(\"a\")\n",
        )
        .unwrap();
        let errors = validate_script(&script);
        assert!(errors.iter().any(|e| e.message.contains("expects 1 argument")));
        assert!(errors.iter().any(|e| e.message.contains("does not return a value")));
    }

    #[test]
    fn dry_run_executes_events_functions_and_loops() {
        let source = r#"event cast:
  let angle = aim_angle()
  repeat 3:
    spawn_projectile("fire_orb", self_x(), self_y(), angle + rand(-10, 10), 600, 20, "fire")
  if self_hp() < 150:
    heal(25)
  debug(burst(2))
  wait 0.5
  debug(time())

func burst(count):
  let total = 0
  for each id in enemy_list():
    let d = enemy_distance(id)
    debug(d)
    damage_area(enemy_x(id), enemy_y(id), 10, 5, "fire")
    change total by 1
  return total
"#;
        let script = parse_script("dry", "Dry", source).unwrap();
        let result = dry_run(&script, "cast", &EvalLimits::default()).unwrap();
        let names: Vec<&str> = result.actions.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "spawn_projectile",
                "spawn_projectile",
                "spawn_projectile",
                "heal",
                "debug",
                "damage_area",
                "debug",
                "damage_area",
                "debug",
                "wait",
                "debug",
            ]
        );
        assert!(result.trace.contains(&"2".to_string()));
        assert!(result.trace.contains(&"0.5".to_string()));
        let wait = result.actions.iter().find(|a| a.name == "wait").unwrap();
        assert_eq!(wait.args, vec![Value::Number(0.5)]);
    }

    #[test]
    fn step_budget_stops_infinite_loops() {
        let script = parse_script("loop", "Loop", "event cast:\n  while true:\n    debug(1)\n").unwrap();
        let limits = EvalLimits {
            max_steps: 100,
            max_depth: 8,
        };
        let err = dry_run(&script, "cast", &limits).unwrap_err();
        assert!(err.message.contains("step limit"));
    }

    #[test]
    fn dry_run_requires_validation_to_pass() {
        let script = parse_script("bad", "Bad", "event cast:\n  foo()\n").unwrap();
        assert!(dry_run(&script, "cast", &EvalLimits::default()).is_err());
    }
}
