//! Spell script AST shared between the editor (blocks and text views) and the loaders.
//!
//! The text syntax and the block editor are two views of this same AST. The loader only ever
//! executes serialized AST JSON; parsing text is an editor-side operation.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SCRIPT_SCHEMA_VERSION: u32 = 1;
pub const EVENTS: [&str; 4] = ["cast", "tick", "hit", "expire"];

/// One spell script. `id` is the key in `spell_scripts.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ScriptDef {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub cast: Vec<Stmt>,
    #[serde(default)]
    pub tick: Vec<Stmt>,
    #[serde(default)]
    pub hit: Vec<Stmt>,
    #[serde(default)]
    pub expire: Vec<Stmt>,
    #[serde(default)]
    pub functions: BTreeMap<String, FunctionDef>,
    /// Canonical text form for the code view. Optional: the AST is authoritative.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FunctionDef {
    pub params: Vec<String>,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Branch {
    pub cond: Expr,
    pub body: Vec<Stmt>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Stmt {
    Let { name: String, value: Expr },
    Set { name: String, value: Expr },
    Change { name: String, value: Expr },
    Call { name: String, args: Vec<Expr> },
    If {
        branches: Vec<Branch>,
        #[serde(default)]
        else_body: Vec<Stmt>,
    },
    Repeat { count: Expr, body: Vec<Stmt> },
    While { cond: Expr, body: Vec<Stmt> },
    ForEach { var: String, list: Expr, body: Vec<Stmt> },
    Wait { seconds: Expr },
    Break,
    Continue,
    Return {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        value: Option<Expr>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnaryOp {
    Neg,
    Not,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    And,
    Or,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Expr {
    Number { value: f64 },
    Bool { value: bool },
    Str { value: String },
    Ident { name: String },
    List { items: Vec<Expr> },
    Unary { op: UnaryOp, expr: Box<Expr> },
    Binary {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Ternary {
        cond: Box<Expr>,
        then_expr: Box<Expr>,
        else_expr: Box<Expr>,
    },
    Call { name: String, args: Vec<Expr> },
}

impl ScriptDef {
    pub fn event(&self, event: &str) -> Option<&Vec<Stmt>> {
        match event {
            "cast" => Some(&self.cast),
            "tick" => Some(&self.tick),
            "hit" => Some(&self.hit),
            "expire" => Some(&self.expire),
            _ => None,
        }
    }

    pub fn event_mut(&mut self, event: &str) -> Option<&mut Vec<Stmt>> {
        match event {
            "cast" => Some(&mut self.cast),
            "tick" => Some(&mut self.tick),
            "hit" => Some(&mut self.hit),
            "expire" => Some(&mut self.expire),
            _ => None,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.cast.is_empty()
            && self.tick.is_empty()
            && self.hit.is_empty()
            && self.expire.is_empty()
            && self.functions.is_empty()
    }
}

impl Stmt {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Stmt::Let { .. } => "let",
            Stmt::Set { .. } => "set",
            Stmt::Change { .. } => "change",
            Stmt::Call { .. } => "call",
            Stmt::If { .. } => "if",
            Stmt::Repeat { .. } => "repeat",
            Stmt::While { .. } => "while",
            Stmt::ForEach { .. } => "for each",
            Stmt::Wait { .. } => "wait",
            Stmt::Break => "break",
            Stmt::Continue => "continue",
            Stmt::Return { .. } => "return",
        }
    }

    /// Nested block bodies of this statement, if any, for block tree rendering.
    pub fn child_bodies(&self) -> Vec<&Vec<Stmt>> {
        match self {
            Stmt::If {
                branches,
                else_body,
            } => {
                let mut out: Vec<&Vec<Stmt>> = branches.iter().map(|b| &b.body).collect();
                out.push(else_body);
                out
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } | Stmt::ForEach { body, .. } => {
                vec![body]
            }
            _ => Vec::new(),
        }
    }

    pub fn child_bodies_mut(&mut self) -> Vec<&mut Vec<Stmt>> {
        match self {
            Stmt::If {
                branches,
                else_body,
            } => {
                let mut out: Vec<&mut Vec<Stmt>> = branches.iter_mut().map(|b| &mut b.body).collect();
                out.push(else_body);
                out
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } | Stmt::ForEach { body, .. } => {
                vec![body]
            }
            _ => Vec::new(),
        }
    }
}
