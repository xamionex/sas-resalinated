//! Static validation of a spell script AST against the API registry and user functions.

use super::api;
use super::ast::*;
use super::parser::ScriptError;
use std::collections::{BTreeMap, BTreeSet};

pub fn validate_script(script: &ScriptDef) -> Vec<ScriptError> {
    let mut validator = Validator::new(script);
    validator.validate_all();
    validator.errors
}

struct Validator<'a> {
    script: &'a ScriptDef,
    functions: BTreeMap<String, usize>,
    errors: Vec<ScriptError>,
}

impl<'a> Validator<'a> {
    fn new(script: &'a ScriptDef) -> Self {
        let mut functions = BTreeMap::new();
        for (name, func) in &script.functions {
            functions.insert(name.clone(), func.params.len());
        }
        Self {
            script,
            functions,
            errors: Vec::new(),
        }
    }

    fn err(&mut self, context: &str, message: impl Into<String>) {
        self.errors
            .push(ScriptError::new(0, format!("{}: {}", context, message.into())));
    }

    fn validate_all(&mut self) {
        for (name, func) in &self.script.functions {
            if api::lookup(name).is_some() {
                self.err(
                    &format!("func {}", name),
                    "name conflicts with a built-in function",
                );
            }
            let context = format!("func {}", name);
            let mut scope: BTreeSet<String> = func.params.iter().cloned().collect();
            self.validate_block(&func.body, &mut scope, &context);
        }
        for event in EVENTS {
            let Some(stmts) = self.script.event(event) else {
                continue;
            };
            if stmts.is_empty() {
                continue;
            }
            let context = format!("event {}", event);
            let mut scope = BTreeSet::new();
            self.validate_block(stmts, &mut scope, &context);
        }
    }

    fn validate_block(&mut self, stmts: &[Stmt], scope: &mut BTreeSet<String>, context: &str) {
        for stmt in stmts {
            match stmt {
                Stmt::Let { name, value } => {
                    self.validate_expr(value, scope, context, true);
                    scope.insert(name.clone());
                }
                Stmt::Set { name, value } => {
                    self.validate_expr(value, scope, context, true);
                    if !scope.contains(name) {
                        self.err(context, format!("unknown variable '{}'", name));
                    }
                }
                Stmt::Change { name, value } => {
                    self.validate_expr(value, scope, context, true);
                    if !scope.contains(name) {
                        self.err(context, format!("unknown variable '{}'", name));
                    }
                }
                Stmt::Call { name, args } => {
                    self.validate_call(name, args, scope, context, false);
                }
                Stmt::If {
                    branches,
                    else_body,
                } => {
                    for branch in branches {
                        self.validate_expr(&branch.cond, scope, context, true);
                        let mut inner = scope.clone();
                        self.validate_block(&branch.body, &mut inner, context);
                    }
                    if !else_body.is_empty() {
                        let mut inner = scope.clone();
                        self.validate_block(else_body, &mut inner, context);
                    }
                }
                Stmt::Repeat { count, body } => {
                    self.validate_expr(count, scope, context, true);
                    let mut inner = scope.clone();
                    self.validate_block(body, &mut inner, context);
                }
                Stmt::While { cond, body } => {
                    self.validate_expr(cond, scope, context, true);
                    let mut inner = scope.clone();
                    self.validate_block(body, &mut inner, context);
                }
                Stmt::ForEach { var, list, body } => {
                    self.validate_expr(list, scope, context, true);
                    let mut inner = scope.clone();
                    inner.insert(var.clone());
                    self.validate_block(body, &mut inner, context);
                }
                Stmt::Wait { seconds } => {
                    self.validate_expr(seconds, scope, context, true);
                }
                Stmt::Break | Stmt::Continue => {}
                Stmt::Return { value } => {
                    if let Some(expr) = value {
                        self.validate_expr(expr, scope, context, true);
                    }
                }
            }
        }
    }

    fn validate_expr(
        &mut self,
        expr: &Expr,
        scope: &BTreeSet<String>,
        context: &str,
        need_value: bool,
    ) {
        match expr {
            Expr::Number { .. } | Expr::Bool { .. } | Expr::Str { .. } => {}
            Expr::Ident { name } => {
                if !scope.contains(name) {
                    self.err(context, format!("unknown variable '{}'", name));
                }
            }
            Expr::List { items } => {
                for item in items {
                    self.validate_expr(item, scope, context, true);
                }
            }
            Expr::Unary { expr, .. } => {
                self.validate_expr(expr, scope, context, true);
            }
            Expr::Binary { left, right, .. } => {
                self.validate_expr(left, scope, context, true);
                self.validate_expr(right, scope, context, true);
            }
            Expr::Ternary {
                cond,
                then_expr,
                else_expr,
            } => {
                self.validate_expr(cond, scope, context, true);
                self.validate_expr(then_expr, scope, context, true);
                self.validate_expr(else_expr, scope, context, true);
            }
            Expr::Call { name, args } => {
                self.validate_call(name, args, scope, context, need_value);
            }
        }
    }

    fn validate_call(
        &mut self,
        name: &str,
        args: &[Expr],
        scope: &BTreeSet<String>,
        context: &str,
        need_value: bool,
    ) {
        for arg in args {
            self.validate_expr(arg, scope, context, true);
        }
        if let Some(param_count) = self.functions.get(name) {
            if args.len() != *param_count {
                self.err(
                    context,
                    format!(
                        "func '{}' expects {} argument(s), got {}",
                        name,
                        param_count,
                        args.len()
                    ),
                );
            }
            return;
        }
        match api::lookup(name) {
            Some(def) => {
                if args.len() < def.min_args || args.len() > def.max_args {
                    self.err(
                        context,
                        format!(
                            "'{}' expects {} argument(s), got {}",
                            def.name,
                            def.min_args,
                            args.len()
                        ),
                    );
                }
                if need_value && !def.returns_value {
                    self.err(
                        context,
                        format!("'{}' does not return a value and cannot be used in an expression", name),
                    );
                }
                for (index, arg) in args.iter().enumerate() {
                    if let Expr::Str { value } = arg {
                        if let Some(message) = api::bad_literal_argument(name, index, value) {
                            self.err(context, message);
                        }
                    }
                }
            }
            None => {
                self.err(context, format!("unknown function '{}'", name));
            }
        }
    }
}
