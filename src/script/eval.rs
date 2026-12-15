//! Reference evaluator used by the editor's dry-run panel and tests.
//!
//! The loaders implement the same semantics in `ScriptVm.cs`; keep the API names and math in sync.

use super::api;
use super::ast::*;
use super::parser::ScriptError;
use super::validate::validate_script;
use std::collections::HashMap;
use std::fmt;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Number(f64),
    Bool(bool),
    Str(String),
    List(Vec<Value>),
}

impl Value {
    pub fn as_number(&self) -> Result<f64, String> {
        match self {
            Value::Number(n) => Ok(*n),
            other => Err(format!("expected a number, got {}", other)),
        }
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
            Value::List(l) => !l.is_empty(),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Number(n) => write!(f, "{}", super::format::format_number(*n)),
            Value::Bool(b) => write!(f, "{}", b),
            Value::Str(s) => write!(f, "\"{}\"", s),
            Value::List(items) => {
                write!(f, "[")?;
                for (index, item) in items.iter().enumerate() {
                    if index > 0 {
                        write!(f, ", ")?;
                    }
                    write!(f, "{}", item)?;
                }
                write!(f, "]")
            }
        }
    }
}

pub trait Host {
    fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String>;
    fn wait(&mut self, seconds: f64);
}

#[derive(Clone, Debug)]
pub struct EvalLimits {
    pub max_steps: u64,
    pub max_depth: usize,
}

impl Default for EvalLimits {
    fn default() -> Self {
        Self {
            max_steps: 100_000,
            max_depth: 64,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HostAction {
    pub name: String,
    pub args: Vec<Value>,
}

pub fn run_event(
    script: &ScriptDef,
    event: &str,
    host: &mut dyn Host,
    limits: &EvalLimits,
) -> Result<(), ScriptError> {
    let stmts = script
        .event(event)
        .ok_or_else(|| ScriptError::new(0, format!("unknown event '{}'", event)))?;
    let mut vm = Vm {
        script,
        host,
        scopes: vec![HashMap::new()],
        steps: 0,
        limits: limits.clone(),
        depth: 0,
    };
    let _ = vm.exec_block(stmts)?;
    Ok(())
}

enum Flow {
    Normal,
    Break,
    Continue,
    Return(Option<Value>),
}

struct Vm<'a> {
    script: &'a ScriptDef,
    host: &'a mut dyn Host,
    scopes: Vec<HashMap<String, Value>>,
    steps: u64,
    limits: EvalLimits,
    depth: usize,
}

impl<'a> Vm<'a> {
    fn step(&mut self) -> Result<(), ScriptError> {
        self.steps += 1;
        if self.steps > self.limits.max_steps {
            return Err(ScriptError::new(
                0,
                format!("script exceeded the step limit of {}", self.limits.max_steps),
            ));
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

    fn assign(&mut self, name: &str, value: Value) -> Result<(), String> {
        for scope in self.scopes.iter_mut().rev() {
            if scope.contains_key(name) {
                scope.insert(name.to_string(), value);
                return Ok(());
            }
        }
        Err(format!("unknown variable '{}'", name))
    }

    fn exec_block(&mut self, stmts: &[Stmt]) -> Result<Flow, ScriptError> {
        for stmt in stmts {
            self.step()?;
            match stmt {
                Stmt::Let { name, value } => {
                    let value = self.eval(value)?;
                    if let Some(scope) = self.scopes.last_mut() {
                        scope.insert(name.clone(), value);
                    }
                }
                Stmt::Set { name, value } => {
                    let value = self.eval(value)?;
                    self.assign(name, value).map_err(|m| ScriptError::new(0, m))?;
                }
                Stmt::Change { name, value } => {
                    let delta = self.eval(value)?.as_number().map_err(|m| ScriptError::new(0, m))?;
                    let current = self
                        .lookup(name)
                        .ok_or_else(|| ScriptError::new(0, format!("unknown variable '{}'", name)))?;
                    let current = current
                        .as_number()
                        .map_err(|m| ScriptError::new(0, m))?;
                    self.assign(name, Value::Number(current + delta))
                        .map_err(|m| ScriptError::new(0, m))?;
                }
                Stmt::Call { name, args } => {
                    let values = self.eval_args(args)?;
                    self.invoke_call(name, values, false)?;
                }
                Stmt::If {
                    branches,
                    else_body,
                } => {
                    let mut matched = false;
                    for branch in branches {
                        if self.eval(&branch.cond)?.truthy() {
                            matched = true;
                            let flow = self.exec_scoped(&branch.body)?;
                            if !matches!(flow, Flow::Normal) {
                                return Ok(flow);
                            }
                            break;
                        }
                    }
                    if !matched && !else_body.is_empty() {
                        let flow = self.exec_scoped(else_body)?;
                        if !matches!(flow, Flow::Normal) {
                            return Ok(flow);
                        }
                    }
                }
                Stmt::Repeat { count, body } => {
                    let n = self.eval(count)?.as_number().map_err(|m| ScriptError::new(0, m))?;
                    let n = n.max(0.0).trunc() as u64;
                    for _ in 0..n {
                        let flow = self.exec_scoped(body)?;
                        match flow {
                            Flow::Normal => {}
                            Flow::Continue => continue,
                            Flow::Break => break,
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                        }
                    }
                }
                Stmt::While { cond, body } => {
                    while self.eval(cond)?.truthy() {
                        let flow = self.exec_scoped(body)?;
                        match flow {
                            Flow::Normal | Flow::Continue => {}
                            Flow::Break => break,
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                        }
                    }
                }
                Stmt::ForEach { var, list, body } => {
                    let list = self.eval(list)?;
                    let Value::List(items) = list else {
                        return Err(ScriptError::new(0, "for each expects a list"));
                    };
                    for item in items {
                        self.scopes.push(HashMap::from([(var.clone(), item)]));
                        let flow = self.exec_block(body);
                        self.scopes.pop();
                        match flow? {
                            Flow::Normal => {}
                            Flow::Continue => continue,
                            Flow::Break => break,
                            Flow::Return(value) => return Ok(Flow::Return(value)),
                        }
                    }
                }
                Stmt::Wait { seconds } => {
                    let seconds = self
                        .eval(seconds)?
                        .as_number()
                        .map_err(|m| ScriptError::new(0, m))?;
                    self.host.wait(seconds);
                }
                Stmt::Break => return Ok(Flow::Break),
                Stmt::Continue => return Ok(Flow::Continue),
                Stmt::Return { value } => {
                    let value = match value {
                        Some(expr) => Some(self.eval(expr)?),
                        None => None,
                    };
                    return Ok(Flow::Return(value));
                }
            }
        }
        Ok(Flow::Normal)
    }

    fn exec_scoped(&mut self, stmts: &[Stmt]) -> Result<Flow, ScriptError> {
        self.scopes.push(HashMap::new());
        let flow = self.exec_block(stmts);
        self.scopes.pop();
        flow
    }

    fn eval_args(&mut self, args: &[Expr]) -> Result<Vec<Value>, ScriptError> {
        let mut values = Vec::with_capacity(args.len());
        for arg in args {
            values.push(self.eval(arg)?);
        }
        Ok(values)
    }

    fn invoke_call(
        &mut self,
        name: &str,
        args: Vec<Value>,
        want_value: bool,
    ) -> Result<Value, ScriptError> {
        if let Some(func) = self.script.functions.get(name) {
            if self.depth >= self.limits.max_depth {
                return Err(ScriptError::new(0, "call depth limit exceeded"));
            }
            if args.len() != func.params.len() {
                return Err(ScriptError::new(
                    0,
                    format!("func '{}' expects {} argument(s)", name, func.params.len()),
                ));
            }
            self.depth += 1;
            self.scopes
                .push(func.params.iter().cloned().zip(args).collect());
            let result = self.exec_block(&func.body);
            self.scopes.pop();
            self.depth -= 1;
            match result? {
                Flow::Return(Some(value)) => return Ok(value),
                Flow::Return(None) => {
                    if want_value {
                        return Err(ScriptError::new(
                            0,
                            format!("func '{}' returned no value", name),
                        ));
                    }
                    return Ok(Value::Bool(true));
                }
                _ => {
                    if want_value {
                        return Err(ScriptError::new(
                            0,
                            format!("func '{}' did not return a value", name),
                        ));
                    }
                    return Ok(Value::Bool(true));
                }
            }
        }
        match api::lookup(name) {
            Some(def) => {
                if args.len() < def.min_args || args.len() > def.max_args {
                    return Err(ScriptError::new(
                        0,
                        format!(
                            "'{}' expects {} argument(s), got {}",
                            name,
                            def.min_args,
                            args.len()
                        ),
                    ));
                }
                if want_value && !def.returns_value {
                    return Err(ScriptError::new(
                        0,
                        format!("'{}' does not return a value", name),
                    ));
                }
                self.host
                    .call(name, args)
                    .map_err(|m| ScriptError::new(0, m))
            }
            None => Err(ScriptError::new(0, format!("unknown function '{}'", name))),
        }
    }

    fn eval(&mut self, expr: &Expr) -> Result<Value, ScriptError> {
        self.step()?;
        match expr {
            Expr::Number { value } => Ok(Value::Number(*value)),
            Expr::Bool { value } => Ok(Value::Bool(*value)),
            Expr::Str { value } => Ok(Value::Str(value.clone())),
            Expr::Ident { name } => self
                .lookup(name)
                .ok_or_else(|| ScriptError::new(0, format!("unknown variable '{}'", name))),
            Expr::List { items } => {
                let mut out = Vec::with_capacity(items.len());
                for item in items {
                    out.push(self.eval(item)?);
                }
                Ok(Value::List(out))
            }
            Expr::Unary { op, expr } => {
                let value = self.eval(expr)?;
                match op {
                    UnaryOp::Neg => Ok(Value::Number(
                        -value.as_number().map_err(|m| ScriptError::new(0, m))?,
                    )),
                    UnaryOp::Not => Ok(Value::Bool(!value.truthy())),
                }
            }
            Expr::Binary { op, left, right } => {
                if matches!(op, BinOp::And) {
                    let l = self.eval(left)?;
                    if !l.truthy() {
                        return Ok(Value::Bool(false));
                    }
                    let r = self.eval(right)?;
                    return Ok(Value::Bool(r.truthy()));
                }
                if matches!(op, BinOp::Or) {
                    let l = self.eval(left)?;
                    if l.truthy() {
                        return Ok(Value::Bool(true));
                    }
                    let r = self.eval(right)?;
                    return Ok(Value::Bool(r.truthy()));
                }
                let l = self.eval(left)?;
                let r = self.eval(right)?;
                match op {
                    BinOp::Add
                    | BinOp::Sub
                    | BinOp::Mul
                    | BinOp::Div
                    | BinOp::Mod => {
                        let a = l.as_number().map_err(|m| ScriptError::new(0, m))?;
                        let b = r.as_number().map_err(|m| ScriptError::new(0, m))?;
                        let value = match op {
                            BinOp::Add => a + b,
                            BinOp::Sub => a - b,
                            BinOp::Mul => a * b,
                            BinOp::Div => {
                                if b == 0.0 {
                                    return Err(ScriptError::new(0, "division by zero"));
                                }
                                a / b
                            }
                            BinOp::Mod => {
                                if b == 0.0 {
                                    return Err(ScriptError::new(0, "modulo by zero"));
                                }
                                a % b
                            }
                            _ => unreachable!(),
                        };
                        Ok(Value::Number(value))
                    }
                    BinOp::Eq => Ok(Value::Bool(values_equal(&l, &r))),
                    BinOp::Ne => Ok(Value::Bool(!values_equal(&l, &r))),
                    BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        let a = l.as_number().map_err(|m| ScriptError::new(0, m))?;
                        let b = r.as_number().map_err(|m| ScriptError::new(0, m))?;
                        let value = match op {
                            BinOp::Lt => a < b,
                            BinOp::Le => a <= b,
                            BinOp::Gt => a > b,
                            BinOp::Ge => a >= b,
                            _ => unreachable!(),
                        };
                        Ok(Value::Bool(value))
                    }
                    BinOp::And | BinOp::Or => unreachable!(),
                }
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                if self.eval(cond)?.truthy() {
                    self.eval(then_expr)
                } else {
                    self.eval(else_expr)
                }
            }
            Expr::Call { name, args } => {
                let values = self.eval_args(args)?;
                self.invoke_call(name, values, true)
            }
        }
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

/// Mock host used by the dry-run panel and tests. Deterministic: two enemies, fixed caster state
/// and a simple linear congruential RNG.
pub struct DryRunHost {
    pub actions: Vec<HostAction>,
    pub trace: Vec<String>,
    pub time: f64,
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub mp: f64,
    pub sp: f64,
    pub facing: f64,
    pub aim_angle: f64,
    rng: u64,
}

impl Default for DryRunHost {
    fn default() -> Self {
        Self {
            actions: Vec::new(),
            trace: Vec::new(),
            time: 0.0,
            x: 0.0,
            y: 0.0,
            hp: 100.0,
            mp: 50.0,
            sp: 50.0,
            facing: 1.0,
            aim_angle: 0.0,
            rng: 0x9E37_79B9_7F4A_7C15,
        }
    }
}

impl DryRunHost {
    fn next_rand(&mut self) -> f64 {
        self.rng = self
            .rng
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.rng >> 11) as f64) / ((1u64 << 53) as f64)
    }

    fn enemies(&self) -> [(i32, f64, f64, f64); 2] {
        [(1, 100.0, 0.0, 100.0), (2, -60.0, 20.0, 50.0)]
    }
}

impl Host for DryRunHost {
    fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, String> {
        let number = |index: usize| -> Result<f64, String> {
            args.get(index)
                .ok_or_else(|| "missing argument".to_string())?
                .as_number()
                .map_err(|_| "expected a number".to_string())
        };
        if let Some(def) = api::lookup(name) {
            if !def.returns_value {
                if name == "debug" {
                    let text = args
                        .first()
                        .map(|v| v.to_string())
                        .unwrap_or_else(|| "<none>".to_string());
                    self.trace.push(text);
                }
                self.actions.push(HostAction {
                    name: name.to_string(),
                    args: args.clone(),
                });
                return Ok(Value::Bool(true));
            }
        }
        let value = match name {
            "self_x" => Value::Number(self.x),
            "self_y" => Value::Number(self.y),
            "cast_x" => Value::Number(self.x),
            "cast_y" => Value::Number(self.y - 40.0),
            "self_hp" => Value::Number(self.hp),
            "self_mp" => Value::Number(self.mp),
            "self_sp" => Value::Number(self.sp),
            "self_facing" => Value::Number(self.facing),
            "aim_angle" => Value::Number(self.aim_angle),
            "time" => Value::Number(self.time),
            "hit_target" => Value::Number(-1.0),
            "rand" => {
                let (min, max) = (number(0)?, number(1)?);
                Value::Number(min + self.next_rand() * (max - min))
            }
            "rand_int" => {
                let (min, max) = (number(0)?, number(1)?);
                let lo = min.min(max);
                let hi = min.max(max);
                let span = (hi - lo + 1.0).floor().max(1.0);
                Value::Number(lo + (self.next_rand() * span).floor())
            }
            "abs" => Value::Number(number(0)?.abs()),
            "clamp" => {
                let (x, lo, hi) = (number(0)?, number(1)?, number(2)?);
                Value::Number(x.max(lo).min(hi))
            }
            "min" => Value::Number(number(0)?.min(number(1)?)),
            "max" => Value::Number(number(0)?.max(number(1)?)),
            "sin" => Value::Number(number(0)?.to_radians().sin()),
            "cos" => Value::Number(number(0)?.to_radians().cos()),
            "sqrt" => Value::Number(number(0)?.max(0.0).sqrt()),
            "dist" => {
                let (x1, y1, x2, y2) = (number(0)?, number(1)?, number(2)?, number(3)?);
                Value::Number(((x2 - x1).powi(2) + (y2 - y1).powi(2)).sqrt())
            }
            "angle_to" => {
                let (x1, y1, x2, y2) = (number(0)?, number(1)?, number(2)?, number(3)?);
                Value::Number((y2 - y1).atan2(x2 - x1).to_degrees())
            }
            "enemy_list" => Value::List(
                self.enemies()
                    .iter()
                    .map(|(id, _, _, _)| Value::Number(*id as f64))
                    .collect(),
            ),
            "enemy_alive" => {
                let id = number(0)? as i32;
                Value::Bool(self.enemies().iter().any(|(eid, _, _, hp)| *eid == id && *hp > 0.0))
            }
            "enemy_x" | "enemy_y" | "enemy_hp" => {
                let id = number(0)? as i32;
                let enemy = self
                    .enemies()
                    .into_iter()
                    .find(|(eid, _, _, _)| *eid == id)
                    .ok_or_else(|| format!("unknown enemy id {}", id))?;
                Value::Number(match name {
                    "enemy_x" => enemy.1,
                    "enemy_y" => enemy.2,
                    _ => enemy.3,
                })
            }
            "enemy_distance" => {
                let id = number(0)? as i32;
                let enemy = self
                    .enemies()
                    .into_iter()
                    .find(|(eid, _, _, _)| *eid == id)
                    .ok_or_else(|| format!("unknown enemy id {}", id))?;
                Value::Number(((enemy.1 - self.x).powi(2) + (enemy.2 - self.y).powi(2)).sqrt())
            }
            "list_len" => match args.first() {
                Some(Value::List(items)) => Value::Number(items.len() as f64),
                _ => return Err("list_len expects a list".to_string()),
            },
            "list_get" => {
                let Some(Value::List(items)) = args.first() else {
                    return Err("list_get expects a list".to_string());
                };
                let index = number(1)? as i64;
                if index < 0 || index as usize >= items.len() {
                    return Err(format!("list index {} out of range", index));
                }
                items[index as usize].clone()
            }
            _ => return Err(format!("unknown query '{}'", name)),
        };
        Ok(value)
    }

    fn wait(&mut self, seconds: f64) {
        let seconds = seconds.max(0.0);
        self.time += seconds;
        self.actions.push(HostAction {
            name: "wait".to_string(),
            args: vec![Value::Number(seconds)],
        });
    }
}

#[derive(Clone, Debug)]
pub struct DryRunResult {
    pub actions: Vec<HostAction>,
    pub trace: Vec<String>,
}

pub fn dry_run(
    script: &ScriptDef,
    event: &str,
    limits: &EvalLimits,
) -> Result<DryRunResult, ScriptError> {
    let errors = validate_script(script);
    if !errors.is_empty() {
        return Err(ScriptError::new(
            0,
            errors
                .iter()
                .map(|e| e.message.clone())
                .collect::<Vec<_>>()
                .join("; "),
        ));
    }
    let mut host = DryRunHost::default();
    run_event(script, event, &mut host, limits)?;
    Ok(DryRunResult {
        actions: host.actions,
        trace: host.trace,
    })
}
