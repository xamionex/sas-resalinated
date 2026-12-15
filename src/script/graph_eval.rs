//! Dry-run evaluator for schema version 2 graph scripts. Mirrors the loader graph VM.

use super::api;
use super::ast::{BinOp, Expr, UnaryOp};
use super::eval::{DryRunHost, DryRunResult, EvalLimits, Host, Value};
use super::graph::*;
use super::graph_validate::validate_graph_script;
use super::parser::ScriptError;
use std::collections::HashMap;

enum Flow {
    Normal,
    Break,
    Continue,
    Return(Option<Value>),
}

struct Runtime<'a> {
    host: &'a mut dyn Host,
    scopes: Vec<HashMap<String, Value>>,
    steps: u64,
    limits: EvalLimits,
    depth: usize,
}

fn err(message: impl Into<String>) -> ScriptError {
    ScriptError::new(0, message.into())
}

impl<'a> Runtime<'a> {
    fn step(&mut self) -> Result<(), ScriptError> {
        self.steps += 1;
        if self.steps > self.limits.max_steps {
            return Err(err(format!(
                "script exceeded the step limit of {}",
                self.limits.max_steps
            )));
        }
        Ok(())
    }

    fn lookup(&self, name: &str) -> Option<Value> {
        for scope in self.scopes.iter().rev() {
            if let Some(value) = scope.get(name) {
                return Some(value.clone());
            }
        }
        None
    }

    fn define(&mut self, name: &str, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    fn assign(&mut self, name: &str, value: Value) -> Result<(), ScriptError> {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return Ok(());
            }
        }
        Err(err(format!("unknown variable '{}'", name)))
    }
}

pub fn dry_run_graph(
    script: &GraphScript,
    event: &str,
    limits: &EvalLimits,
) -> Result<DryRunResult, ScriptError> {
    let errors = validate_graph_script(script);
    if !errors.is_empty() {
        return Err(err(errors
            .iter()
            .map(|e| e.message.clone())
            .collect::<Vec<_>>()
            .join("; ")));
    }
    let mut host = DryRunHost::default();
    run_event(script, event, &mut host, limits)?;
    Ok(DryRunResult {
        actions: host.actions,
        trace: host.trace,
    })
}

pub fn run_event(
    script: &GraphScript,
    event: &str,
    host: &mut dyn Host,
    limits: &EvalLimits,
) -> Result<(), ScriptError> {
    let mut rt = Runtime {
        host,
        scopes: vec![HashMap::new()],
        steps: 0,
        limits: limits.clone(),
        depth: 0,
    };
    let event_nodes: Vec<String> = script
        .graph
        .nodes
        .iter()
        .filter(|(_, n)| n.kind.event_name() == Some(event))
        .map(|(id, _)| id.clone())
        .collect();
    for node_id in event_nodes {
        rt.scopes = vec![HashMap::new()];
        rt.steps = 0;
        rt.depth = 0;
        let _ = exec_links(&mut rt, script, &script.graph, &node_id, "exec_out", &[])?;
    }
    Ok(())
}

fn incoming<'a>(graph: &'a NodeGraph, to: &str, port: &str) -> Option<&'a GraphLink> {
    graph
        .links
        .iter()
        .find(|l| l.to == to && l.to_port == port)
}

fn eval_input(
    rt: &mut Runtime,
    script: &GraphScript,
    graph: &NodeGraph,
    node_id: &str,
    node: &GraphNode,
    port: &str,
    function_params: &[String],
) -> Result<Value, ScriptError> {
    rt.step()?;
    if let Some(link) = incoming(graph, node_id, port) {
        return eval_output(rt, script, graph, &link.from, &link.from_port, function_params);
    }
    let expr = default_input_expr(node, port, &script.functions);
    eval_expr(rt, script, &expr)
}

fn eval_output(
    rt: &mut Runtime,
    script: &GraphScript,
    graph: &NodeGraph,
    node_id: &str,
    port_id: &str,
    function_params: &[String],
) -> Result<Value, ScriptError> {
    rt.step()?;
    let node = graph
        .nodes
        .get(node_id)
        .ok_or_else(|| err(format!("node '{}' not found", node_id)))?;
    match node.kind {
        NodeKind::FunctionEntry => {
            let index = port_id
                .strip_prefix("param")
                .and_then(|s| s.parse::<usize>().ok())
                .ok_or_else(|| err(format!("unknown Function Entry port '{}'", port_id)))?;
            let name = function_params
                .get(index)
                .ok_or_else(|| err(format!("unknown parameter output '{}'", port_id)))?;
            rt.lookup(name)
                .ok_or_else(|| err(format!("unknown variable '{}'", name)))
        }
        NodeKind::ConstNumber | NodeKind::ConstBool | NodeKind::ConstString => {
            let expr = default_input_expr(node, "value", &script.functions);
            eval_expr(rt, script, &expr)
        }
        NodeKind::Var => rt
            .lookup(&node.variable)
            .ok_or_else(|| err(format!("unknown variable '{}'", node.variable))),
        NodeKind::Unary => {
            let value = eval_input(rt, script, graph, node_id, node, "value", function_params)?;
            match node.op_unary.unwrap_or(UnaryOp::Neg) {
                UnaryOp::Neg => Ok(Value::Number(
                    -value
                        .as_number()
                        .map_err(|m| err(m))?,
                )),
                UnaryOp::Not => Ok(Value::Bool(!value.truthy())),
            }
        }
        NodeKind::Binary => {
            let op = node.op_binary.unwrap_or(BinOp::Add);
            if matches!(op, BinOp::And) {
                let left = eval_input(rt, script, graph, node_id, node, "left", function_params)?;
                if !left.truthy() {
                    return Ok(Value::Bool(false));
                }
                let right = eval_input(rt, script, graph, node_id, node, "right", function_params)?;
                return Ok(Value::Bool(right.truthy()));
            }
            if matches!(op, BinOp::Or) {
                let left = eval_input(rt, script, graph, node_id, node, "left", function_params)?;
                if left.truthy() {
                    return Ok(Value::Bool(true));
                }
                let right = eval_input(rt, script, graph, node_id, node, "right", function_params)?;
                return Ok(Value::Bool(right.truthy()));
            }
            let left = eval_input(rt, script, graph, node_id, node, "left", function_params)?;
            let right = eval_input(rt, script, graph, node_id, node, "right", function_params)?;
            eval_binary_values(op, left, right)
        }
        NodeKind::Ternary => {
            let cond = eval_input(rt, script, graph, node_id, node, "cond", function_params)?;
            if cond.truthy() {
                eval_input(rt, script, graph, node_id, node, "then", function_params)
            } else {
                eval_input(rt, script, graph, node_id, node, "else", function_params)
            }
        }
        NodeKind::Query => {
            let params = target_params(node, &script.functions);
            let mut args = Vec::with_capacity(params.len());
            for i in 0..params.len() {
                args.push(eval_input(
                    rt,
                    script,
                    graph,
                    node_id,
                    node,
                    &format!("arg{}", i),
                    function_params,
                )?);
            }
            rt.host
                .call(&node.function, args)
                .map_err(|m| err(m))
        }
        NodeKind::ValueCall => {
            let params = target_params(node, &script.functions);
            let mut args = Vec::with_capacity(params.len());
            for i in 0..params.len() {
                args.push(eval_input(
                    rt,
                    script,
                    graph,
                    node_id,
                    node,
                    &format!("arg{}", i),
                    function_params,
                )?);
            }
            call_function(rt, script, &node.function, args)
        }
        _ => Err(err(format!(
            "node '{}' ({}) is not a value node",
            node_id,
            node.kind.title()
        ))),
    }
}

fn eval_binary_values(op: BinOp, left: Value, right: Value) -> Result<Value, ScriptError> {
    match op {
        BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Mod => {
            let a = left.as_number().map_err(|m| err(m))?;
            let b = right.as_number().map_err(|m| err(m))?;
            let value = match op {
                BinOp::Add => a + b,
                BinOp::Sub => a - b,
                BinOp::Mul => a * b,
                BinOp::Div => {
                    if b == 0.0 {
                        return Err(err("division by zero"));
                    }
                    a / b
                }
                BinOp::Mod => {
                    if b == 0.0 {
                        return Err(err("modulo by zero"));
                    }
                    a % b
                }
                _ => unreachable!(),
            };
            Ok(Value::Number(value))
        }
        BinOp::Eq => Ok(Value::Bool(values_equal(&left, &right))),
        BinOp::Ne => Ok(Value::Bool(!values_equal(&left, &right))),
        BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
            let a = left.as_number().map_err(|m| err(m))?;
            let b = right.as_number().map_err(|m| err(m))?;
            let value = match op {
                BinOp::Lt => a < b,
                BinOp::Le => a <= b,
                BinOp::Gt => a > b,
                BinOp::Ge => a >= b,
                _ => unreachable!(),
            };
            Ok(Value::Bool(value))
        }
        BinOp::And => Ok(Value::Bool(left.truthy() && right.truthy())),
        BinOp::Or => Ok(Value::Bool(left.truthy() || right.truthy())),
    }
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x == y,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Str(x), Value::Str(y)) => x == y,
        (Value::List(x), Value::List(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| values_equal(a, b))
        }
        _ => false,
    }
}

fn eval_expr(rt: &mut Runtime, script: &GraphScript, expr: &Expr) -> Result<Value, ScriptError> {
    rt.step()?;
    match expr {
        Expr::Number { value } => Ok(Value::Number(*value)),
        Expr::Bool { value } => Ok(Value::Bool(*value)),
        Expr::Str { value } => Ok(Value::Str(value.clone())),
        Expr::Ident { name } => rt
            .lookup(name)
            .ok_or_else(|| err(format!("unknown variable '{}'", name))),
        Expr::List { items } => {
            let mut out = Vec::with_capacity(items.len());
            for item in items {
                out.push(eval_expr(rt, script, item)?);
            }
            Ok(Value::List(out))
        }
        Expr::Unary { op, expr } => {
            let value = eval_expr(rt, script, expr)?;
            match op {
                UnaryOp::Neg => Ok(Value::Number(
                    -value.as_number().map_err(|m| err(m))?,
                )),
                UnaryOp::Not => Ok(Value::Bool(!value.truthy())),
            }
        }
        Expr::Binary { op, left, right } => {
            if matches!(op, BinOp::And) {
                let l = eval_expr(rt, script, left)?;
                if !l.truthy() {
                    return Ok(Value::Bool(false));
                }
                let r = eval_expr(rt, script, right)?;
                return Ok(Value::Bool(r.truthy()));
            }
            if matches!(op, BinOp::Or) {
                let l = eval_expr(rt, script, left)?;
                if l.truthy() {
                    return Ok(Value::Bool(true));
                }
                let r = eval_expr(rt, script, right)?;
                return Ok(Value::Bool(r.truthy()));
            }
            let l = eval_expr(rt, script, left)?;
            let r = eval_expr(rt, script, right)?;
            eval_binary_values(*op, l, r)
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            if eval_expr(rt, script, cond)?.truthy() {
                eval_expr(rt, script, then_expr)
            } else {
                eval_expr(rt, script, else_expr)
            }
        }
        Expr::Call { name, args } => {
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(eval_expr(rt, script, arg)?);
            }
            if let Some(func) = api::lookup(name) {
                if !func.returns_value {
                    return Err(err(format!(
                        "'{}' is a command and cannot be used in an expression",
                        name
                    )));
                }
                rt.host.call(name, values).map_err(|m| err(m))
            } else if script.functions.contains_key(name)
                || script.function_by_name(name).is_some()
            {
                call_function(rt, script, name, values)
            } else {
                Err(err(format!("unknown function '{}'", name)))
            }
        }
    }
}

fn call_function(
    rt: &mut Runtime,
    script: &GraphScript,
    function_key: &str,
    args: Vec<Value>,
) -> Result<Value, ScriptError> {
    let func = script
        .function_by_id_or_name(function_key)
        .ok_or_else(|| err(format!("unknown custom function '{}'", function_key)))?;
    if args.len() != func.params.len() {
        return Err(err(format!(
            "function '{}' expects {} argument(s), got {}",
            func.name,
            func.params.len(),
            args.len()
        )));
    }
    if rt.depth >= rt.limits.max_depth {
        return Err(err("call depth limit exceeded"));
    }
    let entry_id = func
        .graph
        .nodes
        .iter()
        .find(|(_, n)| n.kind == NodeKind::FunctionEntry)
        .map(|(id, _)| id.clone())
        .ok_or_else(|| err(format!("function '{}' has no Function Entry node", func.name)))?;
    let mut scope = HashMap::new();
    for (name, value) in func.params.iter().zip(args) {
        scope.insert(name.clone(), value);
    }
    rt.scopes.push(scope);
    rt.depth += 1;
    let flow = exec_links(rt, script, &func.graph, &entry_id, "exec_out", &func.params);
    rt.depth -= 1;
    rt.scopes.pop();
    match flow? {
        Flow::Return(Some(value)) => Ok(value),
        Flow::Return(None) => Err(err(format!("function '{}' returned no value", func.name))),
        _ => Err(err(format!(
            "function '{}' did not return a value",
            func.name
        ))),
    }
}

fn exec_links(
    rt: &mut Runtime,
    script: &GraphScript,
    graph: &NodeGraph,
    from_id: &str,
    from_port: &str,
    function_params: &[String],
) -> Result<Flow, ScriptError> {
    let targets: Vec<String> = graph
        .links
        .iter()
        .filter(|l| l.from == from_id && l.from_port == from_port)
        .map(|l| l.to.clone())
        .collect();
    for target in targets {
        let flow = exec_node(rt, script, graph, &target, function_params)?;
        if !matches!(flow, Flow::Normal) {
            return Ok(flow);
        }
    }
    Ok(Flow::Normal)
}

fn exec_node(
    rt: &mut Runtime,
    script: &GraphScript,
    graph: &NodeGraph,
    node_id: &str,
    function_params: &[String],
) -> Result<Flow, ScriptError> {
    rt.step()?;
    let node = graph
        .nodes
        .get(node_id)
        .ok_or_else(|| err(format!("node '{}' not found", node_id)))?
        .clone();
    match node.kind {
        NodeKind::EventCast
        | NodeKind::EventTick
        | NodeKind::EventHit
        | NodeKind::EventExpire
        | NodeKind::FunctionEntry => {
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Call => {
            let params = target_params(&node, &script.functions);
            let mut args = Vec::with_capacity(params.len());
            for i in 0..params.len() {
                args.push(eval_input(
                    rt,
                    script,
                    graph,
                    node_id,
                    &node,
                    &format!("arg{}", i),
                    function_params,
                )?);
            }
            if node.call_kind == CallKind::Function {
                let _ = call_function(rt, script, &node.function, args)?;
            } else {
                let _ = rt
                    .host
                    .call(&node.function, args)
                    .map_err(|m| err(m))?;
            }
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Let => {
            let value = eval_input(rt, script, graph, node_id, &node, "value", function_params)?;
            rt.define(&node.variable, value);
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Set => {
            let value = eval_input(rt, script, graph, node_id, &node, "value", function_params)?;
            rt.assign(&node.variable, value)?;
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Change => {
            let delta = eval_input(rt, script, graph, node_id, &node, "value", function_params)?
                .as_number()
                .map_err(|m| err(m))?;
            let current = rt
                .lookup(&node.variable)
                .ok_or_else(|| err(format!("unknown variable '{}'", node.variable)))?
                .as_number()
                .map_err(|m| err(m))?;
            rt.assign(&node.variable, Value::Number(current + delta))?;
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::If => {
            let count = node.branch_count();
            let mut matched = false;
            for i in 0..count {
                let cond = eval_input(
                    rt,
                    script,
                    graph,
                    node_id,
                    &node,
                    &format!("cond{}", i),
                    function_params,
                )?;
                if cond.truthy() {
                    matched = true;
                    let flow = exec_links(
                        rt,
                        script,
                        graph,
                        node_id,
                        &format!("then{}", i),
                        function_params,
                    )?;
                    if !matches!(flow, Flow::Normal) {
                        return Ok(flow);
                    }
                    break;
                }
            }
            if !matched {
                let flow = exec_links(rt, script, graph, node_id, "else", function_params)?;
                if !matches!(flow, Flow::Normal) {
                    return Ok(flow);
                }
            }
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Repeat => {
            let count = eval_input(rt, script, graph, node_id, &node, "count", function_params)?
                .as_number()
                .map_err(|m| err(m))?;
            let count = count.max(0.0).trunc() as u64;
            for _ in 0..count {
                rt.scopes.push(HashMap::new());
                let flow = exec_links(rt, script, graph, node_id, "body", function_params);
                rt.scopes.pop();
                match flow? {
                    Flow::Normal => {}
                    Flow::Continue => continue,
                    Flow::Break => break,
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                }
            }
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::While => {
            while eval_input(rt, script, graph, node_id, &node, "cond", function_params)?.truthy()
            {
                rt.scopes.push(HashMap::new());
                let flow = exec_links(rt, script, graph, node_id, "body", function_params);
                rt.scopes.pop();
                match flow? {
                    Flow::Normal => {}
                    Flow::Continue => continue,
                    Flow::Break => break,
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                }
            }
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::ForEach => {
            let list = eval_input(rt, script, graph, node_id, &node, "list", function_params)?;
            let Value::List(items) = list else {
                return Err(err("for each expects a list"));
            };
            for item in items {
                rt.scopes.push(HashMap::new());
                rt.define(&node.variable, item);
                let flow = exec_links(rt, script, graph, node_id, "body", function_params);
                rt.scopes.pop();
                match flow? {
                    Flow::Normal => {}
                    Flow::Continue => continue,
                    Flow::Break => break,
                    Flow::Return(value) => return Ok(Flow::Return(value)),
                }
            }
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Wait => {
            let seconds = eval_input(rt, script, graph, node_id, &node, "seconds", function_params)?
                .as_number()
                .map_err(|m| err(m))?;
            rt.host.wait(seconds);
            return exec_links(rt, script, graph, node_id, "exec_out", function_params);
        }
        NodeKind::Break => return Ok(Flow::Break),
        NodeKind::Continue => return Ok(Flow::Continue),
        NodeKind::Return => {
            let value = eval_input(rt, script, graph, node_id, &node, "value", function_params)?;
            return Ok(Flow::Return(Some(value)));
        }
        _ => Err(err(format!(
            "node '{}' ({}) cannot be executed as a flow node",
            node_id,
            node.kind.title()
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::parse_script;

    fn legacy_script() -> GraphScript {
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
        let legacy = parse_script("dry", "Dry", source).unwrap();
        migrate_legacy_script("dry", "Dry", &legacy)
    }

    #[test]
    fn migrated_graph_runs_like_legacy_script() {
        let script = legacy_script();
        let result = dry_run_graph(&script, "cast", &EvalLimits::default()).unwrap();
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
    }

    #[test]
    fn fan_out_runs_in_link_order_and_value_wires_work() {
        let mut script = GraphScript::default();
        let event = script.graph.add_node(default_node_for_kind(NodeKind::EventCast));
        let a = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        let b = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        // value nodes: left = 2, right = 3, sum = left + right linked to a.seconds
        let mut left = default_node_for_kind(NodeKind::ConstNumber);
        left.inputs.insert("value".into(), Expr::Number { value: 2.0 });
        let left_id = script.graph.add_node(left);
        let mut right = default_node_for_kind(NodeKind::ConstNumber);
        right.inputs.insert("value".into(), Expr::Number { value: 3.0 });
        let right_id = script.graph.add_node(right);
        let sum = script.graph.add_node(default_node_for_kind(NodeKind::Binary));
        // link wipes default arguments: use links
        let fns = script.functions.clone();
        script
            .graph
            .connect(&left_id, "out", &sum, "left", &fns, &[])
            .unwrap();
        script
            .graph
            .connect(&right_id, "out", &sum, "right", &fns, &[])
            .unwrap();
        script
            .graph
            .connect(&sum, "out", &a, "seconds", &fns, &[])
            .unwrap();
        script
            .graph
            .connect(&event, "exec_out", &a, "exec_in", &fns, &[])
            .unwrap();
        script
            .graph
            .connect(&event, "exec_out", &b, "exec_in", &fns, &[])
            .unwrap();
        let events = script
            .graph
            .nodes
            .values()
            .filter(|n| n.kind == NodeKind::EventCast)
            .count();
        assert_eq!(events, 1);
        let result = dry_run_graph(&script, "cast", &EvalLimits::default()).unwrap();
        assert_eq!(result.actions.len(), 2);
        assert_eq!(result.actions[0].name, "wait");
        assert_eq!(result.actions[0].args, vec![Value::Number(5.0)]);
    }

    #[test]
    fn multiple_events_and_custom_functions_and_orphans() {
        let mut script = GraphScript::default();
        let mut fg = new_function_graph([40.0, 40.0]);
        let entry = fg
            .nodes
            .iter()
            .find(|(_, n)| n.kind == NodeKind::FunctionEntry)
            .map(|(id, _)| id.clone())
            .unwrap();
        let mut mul = default_node_for_kind(NodeKind::Binary);
        mul.op_binary = Some(BinOp::Mul);
        let mul_id = fg.add_node(mul);
        let mut two = default_node_for_kind(NodeKind::ConstNumber);
        two.inputs.insert("value".into(), Expr::Number { value: 2.0 });
        let two_id = fg.add_node(two);
        let ret = fg.add_node(default_node_for_kind(NodeKind::Return));
        fg.links.push(GraphLink {
            from: entry.clone(),
            from_port: "exec_out".into(),
            to: ret.clone(),
            to_port: "exec_in".into(),
        });
        fg.links.push(GraphLink {
            from: entry.clone(),
            from_port: "param0".into(),
            to: mul_id.clone(),
            to_port: "left".into(),
        });
        fg.links.push(GraphLink {
            from: two_id,
            from_port: "out".into(),
            to: mul_id.clone(),
            to_port: "right".into(),
        });
        fg.links.push(GraphLink {
            from: mul_id,
            from_port: "out".into(),
            to: ret,
            to_port: "value".into(),
        });
        script.functions.insert(
            "double".into(),
            GraphFunctionDef {
                id: "double".into(),
                name: "double".into(),
                params: vec!["x".into()],
                graph: fg,
            },
        );
        let e1 = script.graph.add_node(default_node_for_kind(NodeKind::EventTick));
        let e2 = script.graph.add_node(default_node_for_kind(NodeKind::EventTick));
        let call = {
            let mut n = default_node_for_kind(NodeKind::Call);
            n.call_kind = CallKind::Function;
            n.function = "double".into();
            n.inputs.insert("arg0".into(), Expr::Number { value: 21.0 });
            script.graph.add_node(n)
        };
        let wait2 = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        let _orphan = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        script.graph.links.push(GraphLink {
            from: e1,
            from_port: "exec_out".into(),
            to: call,
            to_port: "exec_in".into(),
        });
        script.graph.links.push(GraphLink {
            from: e2,
            from_port: "exec_out".into(),
            to: wait2,
            to_port: "exec_in".into(),
        });
        let result = dry_run_graph(&script, "tick", &EvalLimits::default()).unwrap();
        assert_eq!(result.actions.len(), 1);
        assert_eq!(result.actions[0].name, "wait");
        assert_eq!(result.actions[0].args, vec![Value::Number(1.0)]);
        let errors = validate_graph_script(&script);
        assert!(errors.is_empty(), "{:?}", errors);
    }

    #[test]
    fn value_call_function_returns_value_into_action_arg() {
        let mut script = GraphScript::default();
        let mut fg = new_function_graph([40.0, 40.0]);
        let entry = fg
            .nodes
            .iter()
            .find(|(_, n)| n.kind == NodeKind::FunctionEntry)
            .map(|(id, _)| id.clone())
            .unwrap();
        let mut mul = default_node_for_kind(NodeKind::Binary);
        mul.op_binary = Some(BinOp::Mul);
        let mul_id = fg.add_node(mul);
        let mut two = default_node_for_kind(NodeKind::ConstNumber);
        two.inputs.insert("value".into(), Expr::Number { value: 2.0 });
        let two_id = fg.add_node(two);
        let ret = fg.add_node(default_node_for_kind(NodeKind::Return));
        fg.links.push(GraphLink { from: entry.clone(), from_port: "exec_out".into(), to: ret.clone(), to_port: "exec_in".into() });
        fg.links.push(GraphLink { from: entry, from_port: "param0".into(), to: mul_id.clone(), to_port: "left".into() });
        fg.links.push(GraphLink { from: two_id, from_port: "out".into(), to: mul_id.clone(), to_port: "right".into() });
        fg.links.push(GraphLink { from: mul_id, from_port: "out".into(), to: ret, to_port: "value".into() });
        script.functions.insert("double".into(), GraphFunctionDef { id: "double".into(), name: "double".into(), params: vec!["x".into()], graph: fg });

        let event = script.graph.add_node(default_node_for_kind(NodeKind::EventCast));
        let wait = script.graph.add_node(default_node_for_kind(NodeKind::Wait));
        let value_call = {
            let mut n = default_node_for_kind(NodeKind::ValueCall);
            n.call_kind = CallKind::Function;
            n.function = "double".into();
            n.inputs.insert("arg0".into(), Expr::Number { value: 21.0 });
            script.graph.add_node(n)
        };
        script.graph.links.push(GraphLink { from: event, from_port: "exec_out".into(), to: wait.clone(), to_port: "exec_in".into() });
        script.graph.links.push(GraphLink { from: value_call, from_port: "out".into(), to: wait, to_port: "seconds".into() });
        let result = dry_run_graph(&script, "cast", &EvalLimits::default()).unwrap();
        assert_eq!(result.actions[0].name, "wait");
        assert_eq!(result.actions[0].args, vec![Value::Number(42.0)]);
    }
}
