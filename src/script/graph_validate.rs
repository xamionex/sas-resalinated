//! Static validation for schema version 2 graph scripts.

use super::api;
use super::ast::Expr;
use super::graph::*;
use super::parser::ScriptError;
use std::collections::{BTreeMap, BTreeSet};

pub fn validate_graph_script(script: &GraphScript) -> Vec<ScriptError> {
    let mut errors = Vec::new();
    validate_functions(script, &mut errors);
    validate_graph(
        &script.graph,
        &script.functions,
        "script",
        false,
        &[],
        &mut errors,
    );
    errors
}

fn validate_functions(script: &GraphScript, errors: &mut Vec<ScriptError>) {
    let mut names: BTreeMap<&str, &str> = BTreeMap::new();
    for (id, func) in &script.functions {
        let context = format!("function {}", if func.name.is_empty() { id } else { &func.name });
        let name = if func.name.is_empty() {
            id.as_str()
        } else {
            func.name.as_str()
        };
        if !crate::script::parser::is_ident(name) {
            errors.push(ScriptError::new(
                0,
                format!("{}: invalid function name '{}'", context, name),
            ));
        }
        if api::lookup(name).is_some() {
            errors.push(ScriptError::new(
                0,
                format!("{}: function name conflicts with a built-in function", context),
            ));
        }
        if let Some(other) = names.insert(name, id.as_str())
            && other != id.as_str()
        {
            errors.push(ScriptError::new(
                0,
                format!("{}: duplicate function name '{}'", context, name),
            ));
        }
        let mut param_names = BTreeSet::new();
        for param in &func.params {
            if !crate::script::parser::is_ident(param) {
                errors.push(ScriptError::new(
                    0,
                    format!("{}: invalid parameter name '{}'", context, param),
                ));
            }
            if !param_names.insert(param.as_str()) {
                errors.push(ScriptError::new(
                    0,
                    format!("{}: duplicate parameter '{}'", context, param),
                ));
            }
        }
        let entries = func
            .graph
            .nodes
            .values()
            .filter(|n| n.kind == NodeKind::FunctionEntry)
            .count();
        if entries != 1 {
            errors.push(ScriptError::new(
                0,
                format!(
                    "{}: expected exactly one Function Entry node, found {}",
                    context, entries
                ),
            ));
        }
        validate_graph(
            &func.graph,
            &script.functions,
            &context,
            true,
            &func.params,
            errors,
        );
    }
}

fn validate_graph(
    graph: &NodeGraph,
    functions: &BTreeMap<String, GraphFunctionDef>,
    context: &str,
    is_function: bool,
    function_params: &[String],
    errors: &mut Vec<ScriptError>,
) {
    for (id, node) in &graph.nodes {
        let node_context = format!("{} node {}", context, id);
        if node.kind == NodeKind::FunctionEntry && !is_function {
            errors.push(ScriptError::new(
                0,
                format!("{}: Function Entry is only allowed inside a function", node_context),
            ));
        }
        if node.kind.is_event() && is_function {
            errors.push(ScriptError::new(
                0,
                format!("{}: event nodes are only allowed in the main graph", node_context),
            ));
        }
        match node.kind {
            NodeKind::Call => match node.call_kind {
                CallKind::Api => match api::lookup(&node.function) {
                    Some(func) => {
                        if func.returns_value {
                            errors.push(ScriptError::new(
                                0,
                                format!(
                                    "{}: '{}' is a query; use a Query node or value expression",
                                    node_context, node.function
                                ),
                            ));
                        }
                        let params = api::param_names(func);
                        for (index, _param) in params.iter().enumerate() {
                            let port = format!("arg{}", index);
                            if let Some(Expr::Str { value }) = node.inputs.get(&port) {
                                if let Some(message) =
                                    api::bad_literal_argument(&node.function, index, value)
                                {
                                    errors.push(ScriptError::new(
                                        0,
                                        format!("{}: {}", node_context, message),
                                    ));
                                }
                            }
                        }
                    }
                    None => errors.push(ScriptError::new(
                        0,
                        format!("{}: unknown function '{}'", node_context, node.function),
                    )),
                },
                CallKind::Function => {
                    if !functions.contains_key(&node.function) {
                        errors.push(ScriptError::new(
                            0,
                            format!("{}: unknown custom function '{}'", node_context, node.function),
                        ));
                    }
                }
            },
            NodeKind::Query => match api::lookup(&node.function) {
                Some(func) => {
                    if !func.returns_value {
                        errors.push(ScriptError::new(
                            0,
                            format!("{}: '{}' is a command, not a query", node_context, node.function),
                        ));
                    }
                }
                None => errors.push(ScriptError::new(
                    0,
                    format!("{}: unknown query '{}'", node_context, node.function),
                )),
            },
            NodeKind::ValueCall => {
                if !functions.contains_key(&node.function) {
                    errors.push(ScriptError::new(
                        0,
                        format!("{}: unknown custom function '{}'", node_context, node.function),
                    ));
                }
            }
            NodeKind::Let | NodeKind::Set | NodeKind::Change | NodeKind::Var | NodeKind::ForEach => {
                if !crate::script::parser::is_ident(&node.variable) {
                    errors.push(ScriptError::new(
                        0,
                        format!("{}: invalid variable name '{}'", node_context, node.variable),
                    ));
                }
            }
            _ => {}
        }
        for (port_id, expr) in &node.inputs {
            validate_expr(expr, functions, &node_context, errors);
            let _ = port_id;
        }
    }

    let mut incoming: BTreeSet<(String, String)> = BTreeSet::new();
    let mut seen_links: BTreeSet<(String, String, String, String)> = BTreeSet::new();
    for link in &graph.links {
        let key = (
            link.from.clone(),
            link.from_port.clone(),
            link.to.clone(),
            link.to_port.clone(),
        );
        if !seen_links.insert(key) {
            errors.push(ScriptError::new(0, format!("{}: duplicate link", context)));
        }
        let Some(from_node) = graph.nodes.get(&link.from) else {
            errors.push(ScriptError::new(
                0,
                format!("{}: link source node '{}' not found", context, link.from),
            ));
            continue;
        };
        let Some(to_node) = graph.nodes.get(&link.to) else {
            errors.push(ScriptError::new(
                0,
                format!("{}: link target node '{}' not found", context, link.to),
            ));
            continue;
        };
        let Some(from_port) = output_port(from_node, &link.from_port, function_params) else {
            errors.push(ScriptError::new(
                0,
                format!(
                    "{}: node '{}' has no output port '{}'",
                    context, link.from, link.from_port
                ),
            ));
            continue;
        };
        let Some(to_port) = input_port(to_node, &link.to_port, functions) else {
            errors.push(ScriptError::new(
                0,
                format!(
                    "{}: node '{}' has no input port '{}'",
                    context, link.to, link.to_port
                ),
            ));
            continue;
        };
        if from_port.kind != to_port.kind {
            errors.push(ScriptError::new(
                0,
                format!(
                    "{}: cannot link output '{}' to input '{}' (port types differ)",
                    context, link.from_port, link.to_port
                ),
            ));
        }
        if !incoming.insert((link.to.clone(), link.to_port.clone())) {
            errors.push(ScriptError::new(
                0,
                format!(
                    "{}: input '{}.{}' has more than one incoming link",
                    context, link.to, link.to_port
                ),
            ));
        }
    }
    if graph_has_cycle(graph) {
        errors.push(ScriptError::new(
            0,
            format!("{}: graph contains a cycle", context),
        ));
    }
}

fn validate_expr(
    expr: &Expr,
    functions: &BTreeMap<String, GraphFunctionDef>,
    context: &str,
    errors: &mut Vec<ScriptError>,
) {
    match expr {
        Expr::Number { .. } | Expr::Bool { .. } | Expr::Str { .. } | Expr::Ident { .. } => {}
        Expr::List { items } => {
            for item in items {
                validate_expr(item, functions, context, errors);
            }
        }
        Expr::Unary { expr, .. } => validate_expr(expr, functions, context, errors),
        Expr::Binary { left, right, .. } => {
            validate_expr(left, functions, context, errors);
            validate_expr(right, functions, context, errors);
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            validate_expr(cond, functions, context, errors);
            validate_expr(then_expr, functions, context, errors);
            validate_expr(else_expr, functions, context, errors);
        }
        Expr::Call { name, args } => {
            for arg in args {
                validate_expr(arg, functions, context, errors);
            }
            if let Some(func) = api::lookup(name) {
                if !func.returns_value {
                    errors.push(ScriptError::new(
                        0,
                        format!(
                            "{}: '{}' is a command and cannot be used in an expression",
                            context, name
                        ),
                    ));
                }
                if args.len() < func.min_args || args.len() > func.max_args {
                    errors.push(ScriptError::new(
                        0,
                        format!(
                            "{}: '{}' expects {} argument(s), got {}",
                            context, name, func.min_args, args.len()
                        ),
                    ));
                }
            } else if let Some(func) = functions
                .values()
                .find(|f| f.name == *name || f.id == *name)
            {
                if args.len() != func.params.len() {
                    errors.push(ScriptError::new(
                        0,
                        format!(
                            "{}: function '{}' expects {} argument(s), got {}",
                            context, name, func.params.len(), args.len()
                        ),
                    ));
                }
            } else {
                errors.push(ScriptError::new(
                    0,
                    format!("{}: unknown function '{}'", context, name),
                ));
            }
        }
    }
}

/// Non-blocking script asset reference warnings shown in the spell editor.
pub fn asset_reference_warnings(
    script: &GraphScript,
    assets: &crate::spell_assets::SpellAssetsFile,
) -> Vec<String> {
    fn check_expr(
        expr: &Expr,
        assets: &crate::spell_assets::SpellAssetsFile,
        out: &mut Vec<String>,
    ) {
        match expr {
            Expr::Call { name, args } => {
                if name == "spawn_effect" {
                    if let Some(Expr::Str { value }) = args.first() {
                        if !value.is_empty() && !assets.sheets.contains_key(value) {
                            let message = format!(
                                "spawn_effect: '{}' is not in spell_assets.json; the vanilla effect fallback will be used",
                                value
                            );
                            if !out.contains(&message) {
                                out.push(message);
                            }
                        }
                    }
                }
                for arg in args {
                    check_expr(arg, assets, out);
                }
            }
            Expr::List { items } => {
                for item in items {
                    check_expr(item, assets, out);
                }
            }
            Expr::Unary { expr, .. } => check_expr(expr, assets, out),
            Expr::Binary { left, right, .. } => {
                check_expr(left, assets, out);
                check_expr(right, assets, out);
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                check_expr(cond, assets, out);
                check_expr(then_expr, assets, out);
                check_expr(else_expr, assets, out);
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut graphs: Vec<&NodeGraph> = vec![&script.graph];
    for function in script.functions.values() {
        graphs.push(&function.graph);
    }
    for graph in graphs {
        for node in graph.nodes.values() {
            if node.kind == NodeKind::Call && node.function == "spawn_effect" {
                if let Some(Expr::Str { value }) = node.inputs.get("arg0") {
                    if !value.is_empty() && !assets.sheets.contains_key(value) {
                        let message = format!(
                            "spawn_effect: '{}' is not in spell_assets.json; the vanilla effect fallback will be used",
                            value
                        );
                        if !out.contains(&message) {
                            out.push(message);
                        }
                    }
                }
            }
            for expr in node.inputs.values() {
                check_expr(expr, assets, &mut out);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::parse_script;

    #[test]
    fn asset_warnings_report_unknown_spawn_effect_sheet() {
        let source = "event cast:\n  spawn_effect(\"my_sheet\", 0, 0, 0, 1)\n  spawn_effect(\"missing_sheet\", 0, 0, 0, 1)\n";
        let legacy = parse_script("s", "S", source).unwrap();
        let script = migrate_legacy_script("s", "S", &legacy);
        let mut assets = crate::spell_assets::SpellAssetsFile::default();
        assets.sheets.insert("my_sheet".into(), crate::spell_assets::SpellSheet::default());
        let warnings = asset_reference_warnings(&script, &assets);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("missing_sheet"));
    }

    #[test]
    fn migrated_script_validates() {
        let source = "event cast:\n  let angle = aim_angle()\n  repeat 2:\n    play_sound(\"a\")\n  if self_hp() < 10:\n    heal(1)\n  else:\n    call_me(2)\n\nfunc call_me(x):\n  return x + 1\n";
        let legacy = parse_script("s", "S", source).unwrap();
        let script = migrate_legacy_script("s", "S", &legacy);
        let errors = validate_graph_script(&script);
        assert!(errors.is_empty(), "{:?}", errors);
    }

    #[test]
    fn cycle_and_duplicate_input_are_rejected() {
        let mut script = GraphScript::default();
        let a = script.graph.add_node(default_node_for_kind(NodeKind::EventCast));
        let b = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        let c = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        script.graph.links.push(GraphLink {
            from: a.clone(),
            from_port: "exec_out".into(),
            to: b.clone(),
            to_port: "exec_in".into(),
        });
        script.graph.links.push(GraphLink {
            from: b.clone(),
            from_port: "exec_out".into(),
            to: a.clone(),
            to_port: "exec_in".into(),
        });
        script.graph.links.push(GraphLink {
            from: c,
            from_port: "exec_out".into(),
            to: b.clone(),
            to_port: "exec_in".into(),
        });
        let errors = validate_graph_script(&script);
        assert!(errors.iter().any(|e| e.message.contains("cycle")));
        assert!(errors
            .iter()
            .any(|e| e.message.contains("more than one incoming")));
    }
}
