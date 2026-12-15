//! Indentation based parser for the spell script text syntax.

use super::api;
use super::ast::*;
use std::collections::BTreeSet;
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptError {
    pub line: usize,
    pub message: String,
}

impl ScriptError {
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.line > 0 {
            write!(f, "line {}: {}", self.line, self.message)
        } else {
            write!(f, "{}", self.message)
        }
    }
}

impl std::error::Error for ScriptError {}

#[derive(Clone, Debug)]
struct Line {
    indent: usize,
    text: String,
    number: usize,
}

fn preprocess(source: &str) -> Vec<Line> {
    let mut out = Vec::new();
    for (index, raw) in source.lines().enumerate() {
        let raw = raw.trim_end_matches('\r');
        let mut indent = 0usize;
        let mut rest_start = 0usize;
        for ch in raw.chars() {
            match ch {
                ' ' => {
                    indent += 1;
                    rest_start += 1;
                }
                '\t' => {
                    indent += 4;
                    rest_start += 1;
                }
                _ => break,
            }
        }
        let text = raw[rest_start..].trim_end().to_string();
        if text.is_empty() || text.starts_with('#') || text.starts_with("//") {
            continue;
        }
        out.push(Line {
            indent,
            text,
            number: index + 1,
        });
    }
    out
}

pub fn parse_script(id: &str, name: &str, source: &str) -> Result<ScriptDef, ScriptError> {
    let lines = preprocess(source);
    let mut script = ScriptDef {
        id: id.to_string(),
        name: name.to_string(),
        ..Default::default()
    };
    let mut idx = 0usize;
    let mut seen_events = BTreeSet::new();
    while idx < lines.len() {
        let line = &lines[idx];
        if line.indent != 0 {
            return Err(ScriptError::new(
                line.number,
                "event and func declarations must start at column 0",
            ));
        }
        if let Some(rest) = line.text.strip_prefix("event ") {
            let event_name = rest.strip_suffix(':').ok_or_else(|| {
                ScriptError::new(line.number, "event declaration must end with ':'")
            })?;
            let event_name = event_name.trim();
            if !EVENTS.contains(&event_name) {
                return Err(ScriptError::new(
                    line.number,
                    format!(
                        "unknown event '{}', expected one of {}",
                        event_name,
                        EVENTS.join(", ")
                    ),
                ));
            }
            if !seen_events.insert(event_name.to_string()) {
                return Err(ScriptError::new(
                    line.number,
                    format!("event '{}' is defined more than once", event_name),
                ));
            }
            idx += 1;
            let (body, next) = parse_block(&lines, idx, 0)?;
            idx = next;
            if let Some(slot) = script.event_mut(event_name) {
                *slot = body;
            }
        } else if let Some(rest) = line.text.strip_prefix("func ") {
            let (name_part, params) = parse_func_header(rest, line.number)?;
            if api::lookup(&name_part).is_some() {
                return Err(ScriptError::new(
                    line.number,
                    format!("func '{}' conflicts with a built-in function", name_part),
                ));
            }
            if script.functions.contains_key(&name_part) {
                return Err(ScriptError::new(
                    line.number,
                    format!("func '{}' is defined more than once", name_part),
                ));
            }
            idx += 1;
            let (body, next) = parse_block(&lines, idx, 0)?;
            idx = next;
            script
                .functions
                .insert(name_part, FunctionDef { params, body });
        } else {
            return Err(ScriptError::new(
                line.number,
                "expected an 'event <name>:' or 'func <name>(...):' declaration",
            ));
        }
    }
    script.source = super::format::format_script(&script);
    Ok(script)
}

fn parse_func_header(rest: &str, line: usize) -> Result<(String, Vec<String>), ScriptError> {
    let without_colon = rest
        .trim()
        .strip_suffix(':')
        .ok_or_else(|| ScriptError::new(line, "func declaration must end with ':'"))?;
    let open = without_colon
        .find('(')
        .ok_or_else(|| ScriptError::new(line, "func declaration needs a parameter list"))?;
    let close = without_colon
        .rfind(')')
        .ok_or_else(|| ScriptError::new(line, "func declaration needs a closing ')'"))?;
    if close < open || !without_colon[close + 1..].trim().is_empty() {
        return Err(ScriptError::new(line, "malformed func declaration"));
    }
    let name = without_colon[..open].trim();
    if !is_ident(name) {
        return Err(ScriptError::new(line, "invalid func name"));
    }
    let params_text = without_colon[open + 1..close].trim();
    let mut params = Vec::new();
    if !params_text.is_empty() {
        for part in params_text.split(',') {
            let param = part.trim();
            if !is_ident(param) {
                return Err(ScriptError::new(
                    line,
                    format!("invalid parameter name '{}'", param),
                ));
            }
            if params.iter().any(|p| p == param) {
                return Err(ScriptError::new(
                    line,
                    format!("duplicate parameter '{}'", param),
                ));
            }
            params.push(param.to_string());
        }
    }
    Ok((name.to_string(), params))
}

fn parse_block(
    lines: &[Line],
    mut idx: usize,
    parent_indent: usize,
) -> Result<(Vec<Stmt>, usize), ScriptError> {
    let mut out = Vec::new();
    if idx >= lines.len() || lines[idx].indent <= parent_indent {
        return Ok((out, idx));
    }
    let block_indent = lines[idx].indent;
    while idx < lines.len() {
        let line = &lines[idx];
        if line.indent < block_indent {
            break;
        }
        if line.indent > block_indent {
            return Err(ScriptError::new(
                line.number,
                "unexpected indentation",
            ));
        }
        let (stmt, next) = parse_statement(lines, idx, block_indent)?;
        out.push(stmt);
        idx = next;
    }
    Ok((out, idx))
}

/// Parses one statement starting at `idx`. Nested block bodies use `block_indent` as their parent.
fn parse_statement(
    lines: &[Line],
    idx: usize,
    block_indent: usize,
) -> Result<(Stmt, usize), ScriptError> {
    let line = &lines[idx];
    let text = line.text.as_str();
    let number = line.number;

    if text.starts_with("if ") {
        let mut branches = Vec::new();
        let mut else_body = Vec::new();
        let mut cursor = idx;
        let cond_text = strip_block_colon(text, "if ", number)?;
        let cond = parse_expr_on_line(cond_text, number)?;
        let (body, next) = parse_block(lines, cursor + 1, block_indent)?;
        branches.push(Branch { cond, body });
        cursor = next;
        loop {
            if cursor >= lines.len() || lines[cursor].indent != block_indent {
                break;
            }
            let next_text = lines[cursor].text.as_str();
            if let Some(rest) = next_text.strip_prefix("else if ") {
                let cond_text = strip_block_colon(rest, "", lines[cursor].number)?;
                let cond = parse_expr_on_line(cond_text, lines[cursor].number)?;
                let (body, next) = parse_block(lines, cursor + 1, block_indent)?;
                branches.push(Branch { cond, body });
                cursor = next;
            } else if next_text == "else:" {
                let (body, next) = parse_block(lines, cursor + 1, block_indent)?;
                else_body = body;
                cursor = next;
                break;
            } else {
                break;
            }
        }
        return Ok((
            Stmt::If {
                branches,
                else_body,
            },
            cursor,
        ));
    }
    if text.starts_with("repeat ") {
        let count_text = strip_block_colon(text, "repeat ", number)?;
        let count = parse_expr_on_line(count_text, number)?;
        let (body, next) = parse_block(lines, idx + 1, block_indent)?;
        return Ok((Stmt::Repeat { count, body }, next));
    }
    if text.starts_with("while ") {
        let cond_text = strip_block_colon(text, "while ", number)?;
        let cond = parse_expr_on_line(cond_text, number)?;
        let (body, next) = parse_block(lines, idx + 1, block_indent)?;
        return Ok((Stmt::While { cond, body }, next));
    }
    if let Some(rest) = text.strip_prefix("for each ") {
        let (var_part, expr_part) = rest.split_once(" in ").ok_or_else(|| {
            ScriptError::new(number, "expected 'for each <name> in <list>:'")
        })?;
        let var = var_part.trim();
        if !is_ident(var) {
            return Err(ScriptError::new(number, "invalid loop variable name"));
        }
        let list_text = strip_block_colon(expr_part, "", number)?;
        let list = parse_expr_on_line(list_text, number)?;
        let (body, next) = parse_block(lines, idx + 1, block_indent)?;
        return Ok((
            Stmt::ForEach {
                var: var.to_string(),
                list,
                body,
            },
            next,
        ));
    }
    if let Some(rest) = text.strip_prefix("let ") {
        let (name, expr_text) = split_assignment(rest, number, "let")?;
        let value = parse_expr_on_line(expr_text, number)?;
        return Ok((Stmt::Let { name, value }, idx + 1));
    }
    if let Some(rest) = text.strip_prefix("set ") {
        let (name, expr_text) = split_assignment(rest, number, "set")?;
        let value = parse_expr_on_line(expr_text, number)?;
        return Ok((Stmt::Set { name, value }, idx + 1));
    }
    if let Some(rest) = text.strip_prefix("change ") {
        let (name_part, expr_part) = rest.split_once(" by ").ok_or_else(|| {
            ScriptError::new(number, "expected 'change <name> by <expr>'")
        })?;
        let name = name_part.trim();
        if !is_ident(name) {
            return Err(ScriptError::new(number, "invalid variable name"));
        }
        let value = parse_expr_on_line(expr_part.trim(), number)?;
        return Ok((
            Stmt::Change {
                name: name.to_string(),
                value,
            },
            idx + 1,
        ));
    }
    if let Some(rest) = text.strip_prefix("wait ") {
        let seconds = parse_expr_on_line(rest.trim(), number)?;
        return Ok((Stmt::Wait { seconds }, idx + 1));
    }
    if text == "break" {
        return Ok((Stmt::Break, idx + 1));
    }
    if text == "continue" {
        return Ok((Stmt::Continue, idx + 1));
    }
    if text == "return" {
        return Ok((Stmt::Return { value: None }, idx + 1));
    }
    if let Some(rest) = text.strip_prefix("return ") {
        let value = parse_expr_on_line(rest.trim(), number)?;
        return Ok((Stmt::Return { value: Some(value) }, idx + 1));
    }
    if text.ends_with(':') {
        return Err(ScriptError::new(
            number,
            format!("unexpected block statement '{}'", text),
        ));
    }
    let expr = parse_expr_on_line(text, number)?;
    match expr {
        Expr::Call { name, args } => Ok((Stmt::Call { name, args }, idx + 1)),
        _ => Err(ScriptError::new(
            number,
            "statement must be a block keyword or a function call",
        )),
    }
}

fn strip_block_colon<'a>(
    text: &'a str,
    prefix: &str,
    line: usize,
) -> Result<&'a str, ScriptError> {
    let rest = text.strip_prefix(prefix).unwrap_or(text);
    let inner = rest
        .trim()
        .strip_suffix(':')
        .ok_or_else(|| ScriptError::new(line, "block statement must end with ':'"))?
        .trim();
    if inner.is_empty() {
        return Err(ScriptError::new(line, "missing condition or count"));
    }
    Ok(inner)
}

fn split_assignment<'a>(
    rest: &'a str,
    line: usize,
    keyword: &str,
) -> Result<(String, &'a str), ScriptError> {
    let (name_part, expr_part) = rest
        .split_once('=')
        .ok_or_else(|| ScriptError::new(line, format!("expected '{} <name> = <expr>'", keyword)))?;
    let name = name_part.trim();
    if !is_ident(name) {
        return Err(ScriptError::new(line, "invalid variable name"));
    }
    let expr_text = expr_part.trim();
    if expr_text.is_empty() {
        return Err(ScriptError::new(line, "missing expression"));
    }
    Ok((name.to_string(), expr_text))
}

pub fn is_ident(text: &str) -> bool {
    let mut chars = text.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn parse_expr_text(text: &str) -> Result<Expr, ScriptError> {
    parse_expr_on_line(text, 0)
}

fn parse_expr_on_line(text: &str, line: usize) -> Result<Expr, ScriptError> {
    let tokens = tokenize(text, line)?;
    if tokens.is_empty() {
        return Err(ScriptError::new(line, "missing expression"));
    }
    let mut parser = ExprParser {
        tokens,
        pos: 0,
        line,
    };
    let expr = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err(ScriptError::new(
            line,
            format!(
                "unexpected token {}",
                parser.tokens[parser.pos].describe()
            ),
        ));
    }
    Ok(expr)
}

#[derive(Clone, Debug, PartialEq)]
enum Tok {
    Num(f64),
    Str(String),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    LParen,
    RParen,
    LBracket,
    RBracket,
    Comma,
    Question,
    Colon,
    EqEq,
    NotEq,
    Lt,
    Le,
    Gt,
    Ge,
    AndAnd,
    OrOr,
    Bang,
    KwAnd,
    KwOr,
    KwNot,
    KwTrue,
    KwFalse,
}

impl Tok {
    fn describe(&self) -> String {
        match self {
            Tok::Num(n) => format!("number {}", n),
            Tok::Str(s) => format!("string \"{}\"", s),
            Tok::Ident(s) => format!("'{}'", s),
            Tok::Plus => "'+'".into(),
            Tok::Minus => "'-'".into(),
            Tok::Star => "'*'".into(),
            Tok::Slash => "'/'".into(),
            Tok::Percent => "'%'".into(),
            Tok::LParen => "'('".into(),
            Tok::RParen => "')'".into(),
            Tok::LBracket => "'['".into(),
            Tok::RBracket => "']'".into(),
            Tok::Comma => "','".into(),
            Tok::Question => "'?'".into(),
            Tok::Colon => "':'".into(),
            Tok::EqEq => "'=='".into(),
            Tok::NotEq => "'!='".into(),
            Tok::Lt => "'<'".into(),
            Tok::Le => "'<='".into(),
            Tok::Gt => "'>'".into(),
            Tok::Ge => "'>='".into(),
            Tok::AndAnd => "'&&'".into(),
            Tok::OrOr => "'||'".into(),
            Tok::Bang => "'!'".into(),
            Tok::KwAnd => "'and'".into(),
            Tok::KwOr => "'or'".into(),
            Tok::KwNot => "'not'".into(),
            Tok::KwTrue => "'true'".into(),
            Tok::KwFalse => "'false'".into(),
        }
    }
}

fn tokenize(text: &str, line: usize) -> Result<Vec<Tok>, ScriptError> {
    let bytes = text.as_bytes();
    let mut pos = 0usize;
    let mut out = Vec::new();
    while pos < bytes.len() {
        let ch = bytes[pos] as char;
        if ch.is_whitespace() {
            pos += 1;
            continue;
        }
        if ch.is_ascii_digit() {
            let start = pos;
            let mut seen_dot = false;
            while pos < bytes.len() {
                let c = bytes[pos] as char;
                if c.is_ascii_digit() {
                    pos += 1;
                } else if c == '.' && !seen_dot {
                    seen_dot = true;
                    pos += 1;
                } else {
                    break;
                }
            }
            let lit = &text[start..pos];
            let value: f64 = lit
                .parse()
                .map_err(|_| ScriptError::new(line, format!("invalid number '{}'", lit)))?;
            out.push(Tok::Num(value));
            continue;
        }
        if ch == '"' {
            pos += 1;
            let mut value = String::new();
            let mut closed = false;
            while pos < bytes.len() {
                let c = bytes[pos] as char;
                pos += 1;
                if c == '"' {
                    closed = true;
                    break;
                }
                if c == '\\' {
                    if pos >= bytes.len() {
                        break;
                    }
                    let esc = bytes[pos] as char;
                    pos += 1;
                    match esc {
                        'n' => value.push('\n'),
                        'r' => value.push('\r'),
                        't' => value.push('\t'),
                        '\\' => value.push('\\'),
                        '"' => value.push('"'),
                        other => {
                            return Err(ScriptError::new(
                                line,
                                format!("unknown string escape '\\{}'", other),
                            ));
                        }
                    }
                } else {
                    // Copy the full UTF-8 character, not just one byte.
                    let start = pos - c.len_utf8();
                    let mut end = pos;
                    while end < bytes.len() && (bytes[end] & 0b1100_0000) == 0b1000_0000 {
                        end += 1;
                    }
                    value.push_str(&text[start..end]);
                    pos = end;
                }
            }
            if !closed {
                return Err(ScriptError::new(line, "unterminated string literal"));
            }
            out.push(Tok::Str(value));
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = pos;
            pos += 1;
            while pos < bytes.len() {
                let c = bytes[pos] as char;
                if c.is_ascii_alphanumeric() || c == '_' {
                    pos += 1;
                } else if c == '.' {
                    let next_start = pos + 1;
                    let next_ok = bytes
                        .get(next_start)
                        .is_some_and(|b| {
                            let n = *b as char;
                            n.is_ascii_alphabetic() || n == '_'
                        });
                    if next_ok {
                        pos += 1;
                    } else {
                        break;
                    }
                } else {
                    break;
                }
            }
            let ident = &text[start..pos];
            let tok = match ident {
                "and" => Tok::KwAnd,
                "or" => Tok::KwOr,
                "not" => Tok::KwNot,
                "true" => Tok::KwTrue,
                "false" => Tok::KwFalse,
                _ => Tok::Ident(ident.to_string()),
            };
            out.push(tok);
            continue;
        }
        let next = bytes.get(pos + 1).copied().map(|b| b as char);
        match (ch, next) {
            ('=', Some('=')) => {
                out.push(Tok::EqEq);
                pos += 2;
            }
            ('=', _) => {
                return Err(ScriptError::new(
                    line,
                    "use '==' for comparison, single '=' is only for let/set",
                ));
            }
            ('!', Some('=')) => {
                out.push(Tok::NotEq);
                pos += 2;
            }
            ('!', _) => {
                out.push(Tok::Bang);
                pos += 1;
            }
            ('<', Some('=')) => {
                out.push(Tok::Le);
                pos += 2;
            }
            ('<', _) => {
                out.push(Tok::Lt);
                pos += 1;
            }
            ('>', Some('=')) => {
                out.push(Tok::Ge);
                pos += 2;
            }
            ('>', _) => {
                out.push(Tok::Gt);
                pos += 1;
            }
            ('&', Some('&')) => {
                out.push(Tok::AndAnd);
                pos += 2;
            }
            ('|', Some('|')) => {
                out.push(Tok::OrOr);
                pos += 2;
            }
            ('+', _) => {
                out.push(Tok::Plus);
                pos += 1;
            }
            ('-', _) => {
                out.push(Tok::Minus);
                pos += 1;
            }
            ('*', _) => {
                out.push(Tok::Star);
                pos += 1;
            }
            ('/', _) => {
                out.push(Tok::Slash);
                pos += 1;
            }
            ('%', _) => {
                out.push(Tok::Percent);
                pos += 1;
            }
            ('(', _) => {
                out.push(Tok::LParen);
                pos += 1;
            }
            (')', _) => {
                out.push(Tok::RParen);
                pos += 1;
            }
            ('[', _) => {
                out.push(Tok::LBracket);
                pos += 1;
            }
            (']', _) => {
                out.push(Tok::RBracket);
                pos += 1;
            }
            (',', _) => {
                out.push(Tok::Comma);
                pos += 1;
            }
            ('?', _) => {
                out.push(Tok::Question);
                pos += 1;
            }
            (':', _) => {
                out.push(Tok::Colon);
                pos += 1;
            }
            _ => {
                return Err(ScriptError::new(
                    line,
                    format!("unexpected character '{}'", ch),
                ));
            }
        }
    }
    Ok(out)
}

struct ExprParser {
    tokens: Vec<Tok>,
    pos: usize,
    line: usize,
}

impl ExprParser {
    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn eat(&mut self, want: &Tok) -> bool {
        if self.peek() == Some(want) {
            self.pos += 1;
            true
        } else {
            false
        }
    }

    fn expect(&mut self, want: Tok, what: &str) -> Result<(), ScriptError> {
        if self.eat(&want) {
            Ok(())
        } else {
            Err(ScriptError::new(
                self.line,
                format!("expected {}", what),
            ))
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, ScriptError> {
        self.parse_ternary()
    }

    fn parse_ternary(&mut self) -> Result<Expr, ScriptError> {
        let cond = self.parse_or()?;
        if self.eat(&Tok::Question) {
            let then_expr = self.parse_expr()?;
            self.expect(Tok::Colon, "':' in ternary expression")?;
            let else_expr = self.parse_ternary()?;
            Ok(Expr::Ternary {
                cond: Box::new(cond),
                then_expr: Box::new(then_expr),
                else_expr: Box::new(else_expr),
            })
        } else {
            Ok(cond)
        }
    }

    fn parse_or(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_and()?;
        while self.eat(&Tok::OrOr) || self.eat(&Tok::KwOr) {
            let right = self.parse_and()?;
            left = Expr::Binary {
                op: BinOp::Or,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_not()?;
        while self.eat(&Tok::AndAnd) || self.eat(&Tok::KwAnd) {
            let right = self.parse_not()?;
            left = Expr::Binary {
                op: BinOp::And,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> Result<Expr, ScriptError> {
        if self.eat(&Tok::KwNot) || self.eat(&Tok::Bang) {
            let expr = self.parse_not()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Not,
                expr: Box::new(expr),
            });
        }
        self.parse_cmp()
    }

    fn parse_cmp(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_add()?;
        loop {
            let op = match self.peek() {
                Some(Tok::EqEq) => BinOp::Eq,
                Some(Tok::NotEq) => BinOp::Ne,
                Some(Tok::Lt) => BinOp::Lt,
                Some(Tok::Le) => BinOp::Le,
                Some(Tok::Gt) => BinOp::Gt,
                Some(Tok::Ge) => BinOp::Ge,
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_add()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_add(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_mul()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Plus) => BinOp::Add,
                Some(Tok::Minus) => BinOp::Sub,
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_mul()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_mul(&mut self) -> Result<Expr, ScriptError> {
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Some(Tok::Star) => BinOp::Mul,
                Some(Tok::Slash) => BinOp::Div,
                Some(Tok::Percent) => BinOp::Mod,
                _ => break,
            };
            self.pos += 1;
            let right = self.parse_unary()?;
            left = Expr::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            };
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expr, ScriptError> {
        if self.eat(&Tok::Minus) {
            let expr = self.parse_unary()?;
            return Ok(Expr::Unary {
                op: UnaryOp::Neg,
                expr: Box::new(expr),
            });
        }
        self.parse_primary()
    }

    fn parse_primary(&mut self) -> Result<Expr, ScriptError> {
        let tok = self
            .peek()
            .cloned()
            .ok_or_else(|| ScriptError::new(self.line, "unexpected end of expression"))?;
        match tok {
            Tok::Num(value) => {
                self.pos += 1;
                Ok(Expr::Number { value })
            }
            Tok::Str(value) => {
                self.pos += 1;
                Ok(Expr::Str { value })
            }
            Tok::KwTrue => {
                self.pos += 1;
                Ok(Expr::Bool { value: true })
            }
            Tok::KwFalse => {
                self.pos += 1;
                Ok(Expr::Bool { value: false })
            }
            Tok::Ident(name) => {
                self.pos += 1;
                if self.eat(&Tok::LParen) {
                    let mut args = Vec::new();
                    if !self.eat(&Tok::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if self.eat(&Tok::Comma) {
                                continue;
                            }
                            self.expect(Tok::RParen, "')' after function arguments")?;
                            break;
                        }
                    }
                    Ok(Expr::Call { name, args })
                } else {
                    if !is_dotted_ident(&name) {
                        return Err(ScriptError::new(
                            self.line,
                            format!("invalid identifier '{}'", name),
                        ));
                    }
                    Ok(Expr::Ident { name })
                }
            }
            Tok::LParen => {
                self.pos += 1;
                let expr = self.parse_expr()?;
                self.expect(Tok::RParen, "')'")?;
                Ok(expr)
            }
            Tok::LBracket => {
                self.pos += 1;
                let mut items = Vec::new();
                if !self.eat(&Tok::RBracket) {
                    loop {
                        items.push(self.parse_expr()?);
                        if self.eat(&Tok::Comma) {
                            continue;
                        }
                        self.expect(Tok::RBracket, "']' after list items")?;
                        break;
                    }
                }
                Ok(Expr::List { items })
            }
            other => Err(ScriptError::new(
                self.line,
                format!("unexpected token {}", other.describe()),
            )),
        }
    }
}

fn is_dotted_ident(name: &str) -> bool {
    let mut parts = name.split('.');
    match parts.next() {
        Some(first) if is_ident(first) => {}
        _ => return false,
    }
    parts.all(is_ident)
}
