//! Canonical text formatter for the spell script AST.

use super::ast::*;

pub fn format_script(script: &ScriptDef) -> String {
    let mut out = String::new();
    let mut blocks: Vec<String> = Vec::new();
    for event in EVENTS {
        let Some(stmts) = script.event(event) else {
            continue;
        };
        if stmts.is_empty() {
            continue;
        }
        let mut text = format!("event {}:\n", event);
        format_block(stmts, 1, &mut text);
        blocks.push(text);
    }
    for (name, func) in &script.functions {
        let params = func.params.join(", ");
        let mut text = format!("func {}({}):\n", name, params);
        format_block(&func.body, 1, &mut text);
        blocks.push(text);
    }
    out.push_str(&blocks.join("\n"));
    out
}

fn format_block(stmts: &[Stmt], depth: usize, out: &mut String) {
    for stmt in stmts {
        format_stmt(stmt, depth, out);
    }
}

fn indent(depth: usize) -> String {
    "  ".repeat(depth)
}

fn format_stmt(stmt: &Stmt, depth: usize, out: &mut String) {
    let pad = indent(depth);
    match stmt {
        Stmt::Let { name, value } => {
            out.push_str(&format!("{}let {} = {}\n", pad, name, format_expr(value)));
        }
        Stmt::Set { name, value } => {
            out.push_str(&format!("{}set {} = {}\n", pad, name, format_expr(value)));
        }
        Stmt::Change { name, value } => {
            out.push_str(&format!("{}change {} by {}\n", pad, name, format_expr(value)));
        }
        Stmt::Call { name, args } => {
            let args_text = args
                .iter()
                .map(format_expr)
                .collect::<Vec<_>>()
                .join(", ");
            out.push_str(&format!("{}{}({})\n", pad, name, args_text));
        }
        Stmt::If {
            branches,
            else_body,
        } => {
            for (index, branch) in branches.iter().enumerate() {
                if index == 0 {
                    out.push_str(&format!("{}if {}:\n", pad, format_expr(&branch.cond)));
                } else {
                    out.push_str(&format!("{}else if {}:\n", pad, format_expr(&branch.cond)));
                }
                format_block(&branch.body, depth + 1, out);
            }
            if !else_body.is_empty() {
                out.push_str(&format!("{}else:\n", pad));
                format_block(else_body, depth + 1, out);
            }
        }
        Stmt::Repeat { count, body } => {
            out.push_str(&format!("{}repeat {}:\n", pad, format_expr(count)));
            format_block(body, depth + 1, out);
        }
        Stmt::While { cond, body } => {
            out.push_str(&format!("{}while {}:\n", pad, format_expr(cond)));
            format_block(body, depth + 1, out);
        }
        Stmt::ForEach { var, list, body } => {
            out.push_str(&format!(
                "{}for each {} in {}:\n",
                pad,
                var,
                format_expr(list)
            ));
            format_block(body, depth + 1, out);
        }
        Stmt::Wait { seconds } => {
            out.push_str(&format!("{}wait {}\n", pad, format_expr(seconds)));
        }
        Stmt::Break => out.push_str(&format!("{}break\n", pad)),
        Stmt::Continue => out.push_str(&format!("{}continue\n", pad)),
        Stmt::Return { value } => match value {
            Some(expr) => out.push_str(&format!("{}return {}\n", pad, format_expr(expr))),
            None => out.push_str(&format!("{}return\n", pad)),
        },
    }
}

fn precedence(expr: &Expr) -> u8 {
    match expr {
        Expr::Ternary { .. } => 1,
        Expr::Binary { op, .. } => match op {
            BinOp::Or => 2,
            BinOp::And => 3,
            BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 5,
            BinOp::Add | BinOp::Sub => 6,
            BinOp::Mul | BinOp::Div | BinOp::Mod => 7,
        },
        Expr::Unary { op, .. } => match op {
            UnaryOp::Not => 4,
            UnaryOp::Neg => 8,
        },
        _ => 9,
    }
}

fn wrap(expr: &Expr, needs_parens: bool) -> String {
    if needs_parens {
        format!("({})", format_expr(expr))
    } else {
        format_expr(expr)
    }
}

pub fn format_expr(expr: &Expr) -> String {
    match expr {
        Expr::Number { value } => format_number(*value),
        Expr::Bool { value } => value.to_string(),
        Expr::Str { value } => format_string(value),
        Expr::Ident { name } => name.clone(),
        Expr::List { items } => {
            let parts = items.iter().map(format_expr).collect::<Vec<_>>();
            format!("[{}]", parts.join(", "))
        }
        Expr::Unary { op, expr } => {
            let p = precedence(expr);
            match op {
                UnaryOp::Not => {
                    let operand = wrap(expr, p < 4);
                    format!("not {}", operand)
                }
                UnaryOp::Neg => {
                    let operand = wrap(expr, p < 8);
                    format!("-{}", operand)
                }
            }
        }
        Expr::Binary { op, left, right } => {
            let p = match op {
                BinOp::Or => 2,
                BinOp::And => 3,
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => 5,
                BinOp::Add | BinOp::Sub => 6,
                BinOp::Mul | BinOp::Div | BinOp::Mod => 7,
            };
            let symbol = match op {
                BinOp::Add => "+",
                BinOp::Sub => "-",
                BinOp::Mul => "*",
                BinOp::Div => "/",
                BinOp::Mod => "%",
                BinOp::Eq => "==",
                BinOp::Ne => "!=",
                BinOp::Lt => "<",
                BinOp::Le => "<=",
                BinOp::Gt => ">",
                BinOp::Ge => ">=",
                BinOp::And => "and",
                BinOp::Or => "or",
            };
            let lp = precedence(left);
            let rp = precedence(right);
            let l = wrap(left, lp < p);
            let r = wrap(right, rp <= p);
            format!("{} {} {}", l, symbol, r)
        }
        Expr::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            let c = wrap(cond, precedence(cond) <= 1);
            let t = format_expr(then_expr);
            let e = format_expr(else_expr);
            format!("{} ? {} : {}", c, t, e)
        }
        Expr::Call { name, args } => {
            let args_text = args.iter().map(format_expr).collect::<Vec<_>>().join(", ");
            format!("{}({})", name, args_text)
        }
    }
}

pub fn format_number(value: f64) -> String {
    if value == 0.0 {
        "0".to_string()
    } else if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{}", value)
    }
}

pub fn format_string(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('"');
    out
}
