//! Graph script model (schema version 2). Stores independent nodes, links, multiple event
//! roots, custom function graphs and value links. The legacy linear AST is kept in `ast.rs`
//! for v1 migration and tests only.

use super::api;
use super::ast::{BinOp, Expr, ScriptDef as LegacyScriptDef, Stmt, UnaryOp};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const GRAPH_SCHEMA_VERSION: u32 = 2;

fn default_schema_version() -> u32 {
    GRAPH_SCHEMA_VERSION
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeGraph {
    #[serde(default)]
    pub nodes: BTreeMap<String, GraphNode>,
    #[serde(default)]
    pub links: Vec<GraphLink>,
    #[serde(default)]
    pub next_id: u64,
}

impl Default for NodeGraph {
    fn default() -> Self {
        Self {
            nodes: BTreeMap::new(),
            links: Vec::new(),
            next_id: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphLink {
    pub from: String,
    pub from_port: String,
    pub to: String,
    pub to_port: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallKind {
    #[default]
    Api,
    Function,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKind {
    #[default]
    EventCast,
    EventTick,
    EventHit,
    EventExpire,
    FunctionEntry,
    Call,
    Let,
    Set,
    Change,
    If,
    Repeat,
    While,
    ForEach,
    Wait,
    Break,
    Continue,
    Return,
    ConstNumber,
    ConstBool,
    ConstString,
    Var,
    Unary,
    Binary,
    Ternary,
    Query,
    ValueCall,
}

impl NodeKind {
    pub fn title(self) -> &'static str {
        match self {
            NodeKind::EventCast => "On Cast",
            NodeKind::EventTick => "On Tick",
            NodeKind::EventHit => "On Hit",
            NodeKind::EventExpire => "On Expire",
            NodeKind::FunctionEntry => "Function Entry",
            NodeKind::Call => "Call",
            NodeKind::Let => "Let",
            NodeKind::Set => "Set",
            NodeKind::Change => "Change",
            NodeKind::If => "If",
            NodeKind::Repeat => "Repeat",
            NodeKind::While => "While",
            NodeKind::ForEach => "For Each",
            NodeKind::Wait => "Wait",
            NodeKind::Break => "Break",
            NodeKind::Continue => "Continue",
            NodeKind::Return => "Return",
            NodeKind::ConstNumber => "Number",
            NodeKind::ConstBool => "Boolean",
            NodeKind::ConstString => "String",
            NodeKind::Var => "Variable",
            NodeKind::Unary => "Unary Op",
            NodeKind::Binary => "Binary Op",
            NodeKind::Ternary => "If Value",
            NodeKind::Query => "Query",
            NodeKind::ValueCall => "Function Value",
        }
    }

    pub fn event_name(self) -> Option<&'static str> {
        match self {
            NodeKind::EventCast => Some("cast"),
            NodeKind::EventTick => Some("tick"),
            NodeKind::EventHit => Some("hit"),
            NodeKind::EventExpire => Some("expire"),
            _ => None,
        }
    }

    pub fn from_event_name(name: &str) -> Option<NodeKind> {
        match name {
            "cast" => Some(NodeKind::EventCast),
            "tick" => Some(NodeKind::EventTick),
            "hit" => Some(NodeKind::EventHit),
            "expire" => Some(NodeKind::EventExpire),
            _ => None,
        }
    }

    pub fn is_event(self) -> bool {
        self.event_name().is_some()
    }

    pub fn is_value_node(self) -> bool {
        matches!(
            self,
            NodeKind::ConstNumber
                | NodeKind::ConstBool
                | NodeKind::ConstString
                | NodeKind::Var
                | NodeKind::Unary
                | NodeKind::Binary
                | NodeKind::Ternary
                | NodeKind::Query
                | NodeKind::ValueCall
        )
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphNode {
    #[serde(default)]
    pub kind: NodeKind,
    #[serde(default)]
    pub pos: [f32; 2],
    /// API function name or custom function id, depending on `call_kind`.
    #[serde(default)]
    pub function: String,
    #[serde(default)]
    pub call_kind: CallKind,
    #[serde(default)]
    pub variable: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op_binary: Option<BinOp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub op_unary: Option<UnaryOp>,
    /// Number of conditions on an If node (always at least 1 at runtime).
    #[serde(default)]
    pub branches: u32,
    /// Inline default expressions for value input ports, keyed by port id.
    #[serde(default)]
    pub inputs: BTreeMap<String, Expr>,
}

impl Default for GraphNode {
    fn default() -> Self {
        Self {
            kind: NodeKind::EventCast,
            pos: [0.0, 0.0],
            function: String::new(),
            call_kind: CallKind::Api,
            variable: String::new(),
            op_binary: None,
            op_unary: None,
            branches: 0,
            inputs: BTreeMap::new(),
        }
    }
}

impl GraphNode {
    pub fn branch_count(&self) -> usize {
        self.branches.max(1) as usize
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphFunctionDef {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub params: Vec<String>,
    #[serde(default)]
    pub graph: NodeGraph,
}

impl Default for GraphFunctionDef {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            params: Vec::new(),
            graph: NodeGraph::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphScript {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub graph: NodeGraph,
    #[serde(default)]
    pub functions: BTreeMap<String, GraphFunctionDef>,
}

impl Default for GraphScript {
    fn default() -> Self {
        Self {
            schema_version: GRAPH_SCHEMA_VERSION,
            id: String::new(),
            name: String::new(),
            graph: NodeGraph::default(),
            functions: BTreeMap::new(),
        }
    }
}

impl GraphScript {
    pub fn is_empty(&self) -> bool {
        self.graph.nodes.is_empty()
            && self.graph.links.is_empty()
            && self.functions.is_empty()
    }

    pub fn function_by_name(&self, name: &str) -> Option<&GraphFunctionDef> {
        self.functions
            .values()
            .find(|f| f.name == name && !name.is_empty())
    }

    pub fn function_by_id_or_name(&self, key: &str) -> Option<&GraphFunctionDef> {
        self.functions
            .get(key)
            .or_else(|| self.function_by_name(key))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortKind {
    Exec,
    Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PortDef {
    pub id: String,
    pub label: String,
    pub kind: PortKind,
}

impl PortDef {
    pub fn exec(id: &str, label: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            kind: PortKind::Exec,
        }
    }

    pub fn value(id: &str, label: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            kind: PortKind::Value,
        }
    }
}

pub fn target_params(
    node: &GraphNode,
    functions: &BTreeMap<String, GraphFunctionDef>,
) -> Vec<String> {
    match node.kind {
        NodeKind::Call if node.call_kind == CallKind::Api => api::lookup(&node.function)
            .map(|f| api::param_names(f).into_iter().map(str::to_string).collect())
            .unwrap_or_default(),
        NodeKind::Query => api::lookup(&node.function)
            .map(|f| api::param_names(f).into_iter().map(str::to_string).collect())
            .unwrap_or_default(),
        NodeKind::Call if node.call_kind == CallKind::Function => functions
            .get(&node.function)
            .map(|f| f.params.clone())
            .unwrap_or_default(),
        NodeKind::ValueCall => functions
            .get(&node.function)
            .map(|f| f.params.clone())
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

pub fn input_ports(node: &GraphNode, functions: &BTreeMap<String, GraphFunctionDef>) -> Vec<PortDef> {
    let mut ports = Vec::new();
    let has_exec_in = matches!(
        node.kind,
        NodeKind::Call
            | NodeKind::Let
            | NodeKind::Set
            | NodeKind::Change
            | NodeKind::If
            | NodeKind::Repeat
            | NodeKind::While
            | NodeKind::ForEach
            | NodeKind::Wait
            | NodeKind::Break
            | NodeKind::Continue
            | NodeKind::Return
    );
    if has_exec_in {
        ports.push(PortDef::exec("exec_in", "In"));
    }
    match node.kind {
        NodeKind::Call | NodeKind::Query | NodeKind::ValueCall => {
            for (index, name) in target_params(node, functions).into_iter().enumerate() {
                let label = if name.is_empty() {
                    format!("Arg {}", index + 1)
                } else {
                    name
                };
                ports.push(PortDef::value(&format!("arg{}", index), &label));
            }
        }
        NodeKind::Let | NodeKind::Set | NodeKind::Change | NodeKind::Unary => {
            ports.push(PortDef::value("value", "Value"));
        }
        NodeKind::Binary => {
            ports.push(PortDef::value("left", "A"));
            ports.push(PortDef::value("right", "B"));
        }
        NodeKind::Ternary => {
            ports.push(PortDef::value("cond", "If"));
            ports.push(PortDef::value("then", "Then"));
            ports.push(PortDef::value("else", "Else"));
        }
        NodeKind::If => {
            let count = node.branch_count();
            for i in 0..count {
                let label = if i == 0 {
                    "Condition".to_string()
                } else {
                    format!("Else if {}", i)
                };
                ports.push(PortDef::value(&format!("cond{}", i), &label));
            }
        }
        NodeKind::Repeat => ports.push(PortDef::value("count", "Count")),
        NodeKind::While => ports.push(PortDef::value("cond", "Condition")),
        NodeKind::ForEach => ports.push(PortDef::value("list", "List")),
        NodeKind::Wait => ports.push(PortDef::value("seconds", "Seconds")),
        NodeKind::Return => ports.push(PortDef::value("value", "Value")),
        _ => {}
    }
    ports
}

pub fn output_ports_for_function(node: &GraphNode, function_params: &[String]) -> Vec<PortDef> {
    let mut ports = Vec::new();
    let has_exec_out = matches!(
        node.kind,
        NodeKind::EventCast
            | NodeKind::EventTick
            | NodeKind::EventHit
            | NodeKind::EventExpire
            | NodeKind::FunctionEntry
            | NodeKind::Call
            | NodeKind::Let
            | NodeKind::Set
            | NodeKind::Change
            | NodeKind::If
            | NodeKind::Repeat
            | NodeKind::While
            | NodeKind::ForEach
            | NodeKind::Wait
    );
    if has_exec_out {
        ports.push(PortDef::exec("exec_out", "Out"));
    }
    match node.kind {
        NodeKind::FunctionEntry => {
            for (index, name) in function_params.iter().enumerate() {
                let label = if name.is_empty() {
                    format!("Param {}", index + 1)
                } else {
                    name.clone()
                };
                ports.push(PortDef::value(&format!("param{}", index), &label));
            }
        }
        NodeKind::If => {
            let count = node.branch_count();
            for i in 0..count {
                let label = if i == 0 {
                    "Then".to_string()
                } else {
                    format!("Else if {}", i)
                };
                ports.push(PortDef::exec(&format!("then{}", i), &label));
            }
            ports.push(PortDef::exec("else", "Else"));
        }
        NodeKind::Repeat | NodeKind::While | NodeKind::ForEach => {
            ports.push(PortDef::exec("body", "Body"));
        }
        NodeKind::ConstNumber
        | NodeKind::ConstBool
        | NodeKind::ConstString
        | NodeKind::Var
        | NodeKind::Unary
        | NodeKind::Binary
        | NodeKind::Ternary
        | NodeKind::Query
        | NodeKind::ValueCall => {
            ports.push(PortDef::value("out", "Out"));
        }
        _ => {}
    }
    ports
}

pub fn output_ports(node: &GraphNode) -> Vec<PortDef> {
    output_ports_for_function(node, &[])
}

pub fn input_port(node: &GraphNode, port_id: &str, functions: &BTreeMap<String, GraphFunctionDef>) -> Option<PortDef> {
    input_ports(node, functions).into_iter().find(|p| p.id == port_id)
}

pub fn output_port(
    node: &GraphNode,
    port_id: &str,
    function_params: &[String],
) -> Option<PortDef> {
    output_ports_for_function(node, function_params)
        .into_iter()
        .find(|p| p.id == port_id)
}

fn param_default(name: &str) -> Expr {
    match name {
        "kind" | "element" | "sound" | "name" => Expr::Str {
            value: String::new(),
        },
        _ => Expr::Number { value: 0.0 },
    }
}

pub fn default_input_expr(
    node: &GraphNode,
    port_id: &str,
    functions: &BTreeMap<String, GraphFunctionDef>,
) -> Expr {
    if let Some(expr) = node.inputs.get(port_id) {
        return expr.clone();
    }
    match node.kind {
        NodeKind::Call | NodeKind::Query | NodeKind::ValueCall => {
            if let Some(index) = port_id.strip_prefix("arg").and_then(|s| s.parse::<usize>().ok())
            {
                let params = target_params(node, functions);
                if let Some(name) = params.get(index) {
                    return param_default(name);
                }
            }
            Expr::Number { value: 0.0 }
        }
        NodeKind::ConstNumber => Expr::Number { value: 0.0 },
        NodeKind::ConstBool => Expr::Bool { value: false },
        NodeKind::ConstString => Expr::Str {
            value: String::new(),
        },
        NodeKind::Unary => Expr::Number { value: 0.0 },
        NodeKind::Binary => Expr::Number { value: 0.0 },
        NodeKind::Ternary => match port_id {
            "cond" => Expr::Bool { value: true },
            _ => Expr::Number { value: 0.0 },
        },
        NodeKind::If => Expr::Bool { value: true },
        NodeKind::Repeat => Expr::Number { value: 3.0 },
        NodeKind::While => Expr::Bool { value: true },
        NodeKind::ForEach => Expr::Call {
            name: "enemy_list".to_string(),
            args: Vec::new(),
        },
        NodeKind::Wait => Expr::Number { value: 1.0 },
        _ => Expr::Number { value: 0.0 },
    }
}

impl NodeGraph {
    pub fn sync_next_id(&mut self) {
        let mut max = self.next_id;
        for id in self.nodes.keys() {
            if let Some(num) = id.strip_prefix('n').and_then(|s| s.parse::<u64>().ok()) {
                max = max.max(num);
            }
        }
        self.next_id = max;
    }

    pub fn new_node_id(&mut self) -> String {
        self.sync_next_id();
        self.next_id += 1;
        format!("n{:04}", self.next_id)
    }

    pub fn add_node(&mut self, node: GraphNode) -> String {
        let id = self.new_node_id();
        self.nodes.insert(id.clone(), node);
        id
    }

    pub fn remove_node(&mut self, id: &str) -> bool {
        let removed = self.nodes.remove(id).is_some();
        if removed {
            self.links
                .retain(|l| l.from != id && l.to != id);
        }
        removed
    }

    pub fn has_link_from(&self, from: &str, from_port: &str) -> bool {
        self.links
            .iter()
            .any(|l| l.from == from && l.from_port == from_port)
    }

    pub fn incoming_link(&self, to: &str, to_port: &str) -> Option<&GraphLink> {
        self.links
            .iter()
            .find(|l| l.to == to && l.to_port == to_port)
    }

    pub fn remove_incoming(&mut self, to: &str, to_port: &str) {
        self.links.retain(|l| !(l.to == to && l.to_port == to_port));
    }

    /// Connect two existing ports. Replaces any existing link into the target input.
    pub fn connect(
        &mut self,
        from: &str,
        from_port: &str,
        to: &str,
        to_port: &str,
        functions: &BTreeMap<String, GraphFunctionDef>,
        function_params: &[String],
    ) -> Result<(), String> {
        if from == to {
            return Err("Cannot link a node to itself".to_string());
        }
        let from_node = self
            .nodes
            .get(from)
            .ok_or_else(|| "Source node not found".to_string())?;
        let to_node = self
            .nodes
            .get(to)
            .ok_or_else(|| "Target node not found".to_string())?;
        let from_port_def = output_port(from_node, from_port, function_params)
            .ok_or_else(|| "Source port not found".to_string())?;
        let to_port_def = input_port(to_node, to_port, functions)
            .ok_or_else(|| "Target port not found".to_string())?;
        if from_port_def.kind != to_port_def.kind {
            return Err("Ports have different types".to_string());
        }
        self.remove_incoming(to, to_port);
        self.links.push(GraphLink {
            from: from.to_string(),
            from_port: from_port.to_string(),
            to: to.to_string(),
            to_port: to_port.to_string(),
        });
        if graph_has_cycle(self) {
            self.links.pop();
            return Err("Link would create a cycle".to_string());
        }
        Ok(())
    }
}

pub fn graph_has_cycle(graph: &NodeGraph) -> bool {
    let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for link in &graph.links {
        adjacency
            .entry(link.from.as_str())
            .or_default()
            .push(link.to.as_str());
    }
    let mut visiting = BTreeSet::new();
    let mut visited = BTreeSet::new();
    fn dfs<'a>(
        node: &'a str,
        adjacency: &BTreeMap<&'a str, Vec<&'a str>>,
        visiting: &mut BTreeSet<&'a str>,
        visited: &mut BTreeSet<&'a str>,
    ) -> bool {
        if visited.contains(node) {
            return false;
        }
        if !visiting.insert(node) {
            return true;
        }
        if let Some(neighbors) = adjacency.get(node) {
            for &next in neighbors {
                if dfs(next, adjacency, visiting, visited) {
                    return true;
                }
            }
        }
        visiting.remove(node);
        visited.insert(node);
        false
    }
    for node in graph.nodes.keys() {
        if dfs(node, &adjacency, &mut visiting, &mut visited) {
            return true;
        }
    }
    false
}

/// Convert a schema version 1 linear script into a schema version 2 graph script.
pub fn migrate_legacy_script(id: &str, name: &str, legacy: &LegacyScriptDef) -> GraphScript {
    let mut script = GraphScript {
        schema_version: GRAPH_SCHEMA_VERSION,
        id: id.to_string(),
        name: name.to_string(),
        graph: NodeGraph::default(),
        functions: BTreeMap::new(),
    };
    let function_ids: BTreeSet<String> = legacy.functions.keys().cloned().collect();
    for (fn_name, fn_def) in &legacy.functions {
        let mut graph = NodeGraph::default();
        let entry_id = graph.add_node(GraphNode {
            kind: NodeKind::FunctionEntry,
            pos: [40.0, 40.0],
            ..Default::default()
        });
        build_legacy_chain(
            &mut graph,
            &fn_def.body,
            &function_ids,
            [330.0, 40.0],
            Some((&entry_id, "exec_out")),
            0,
        );
        let function_id = fn_name.clone();
        script.functions.insert(
            function_id.clone(),
            GraphFunctionDef {
                id: function_id,
                name: fn_name.clone(),
                params: fn_def.params.clone(),
                graph,
            },
        );
    }
    let mut event_y = 40.0f32;
    for (event_index, event) in super::ast::EVENTS.iter().enumerate() {
        let Some(stmts) = legacy.event(event) else {
            continue;
        };
        if stmts.is_empty() {
            continue;
        }
        let Some(kind) = NodeKind::from_event_name(event) else {
            continue;
        };
        let event_id = script.graph.add_node(GraphNode {
            kind,
            pos: [40.0, event_y],
            ..Default::default()
        });
        build_legacy_chain(
            &mut script.graph,
            stmts,
            &function_ids,
            [330.0, event_y],
            Some((&event_id, "exec_out")),
            0,
        );
        event_y += 240.0 + event_index as f32 * 20.0;
    }
    script
}

fn legacy_expr_to_graph(expr: &Expr) -> Expr {
    expr.clone()
}

fn build_legacy_chain(
    graph: &mut NodeGraph,
    stmts: &[Stmt],
    function_ids: &BTreeSet<String>,
    start_pos: [f32; 2],
    parent_link: Option<(&str, &str)>,
    depth: usize,
) {
    let mut previous: Option<String> = None;
    for (index, stmt) in stmts.iter().enumerate() {
        let pos = [
            start_pos[0] + index as f32 * 320.0,
            start_pos[1],
        ];
        let mut node = legacy_stmt_to_node(stmt, function_ids);
        node.pos = pos;
        let body_sockets = legacy_body_sockets(stmt);
        let node_id = graph.add_node(node.clone());
        if index == 0 {
            if let Some((pk, pp)) = parent_link {
                graph.links.push(GraphLink {
                    from: pk.to_string(),
                    from_port: pp.to_string(),
                    to: node_id.clone(),
                    to_port: "exec_in".to_string(),
                });
            }
        } else if let Some(prev) = &previous {
            graph.links.push(GraphLink {
                from: prev.clone(),
                from_port: "exec_out".to_string(),
                to: node_id.clone(),
                to_port: "exec_in".to_string(),
            });
        }
        previous = Some(node_id.clone());
        match stmt {
            Stmt::If {
                branches,
                else_body,
            } => {
                let mut y = pos[1] + 180.0 + depth as f32 * 160.0;
                for (bi, branch) in branches.iter().enumerate() {
                    let sock = body_sockets
                        .get(bi)
                        .cloned()
                        .unwrap_or_else(|| format!("then{}", bi));
                    build_legacy_chain(
                        graph,
                        &branch.body,
                        function_ids,
                        [pos[0], y],
                        Some((&node_id, &sock)),
                        depth + 1,
                    );
                    y += 180.0;
                }
                if !else_body.is_empty() {
                    build_legacy_chain(
                        graph,
                        else_body,
                        function_ids,
                        [pos[0], y],
                        Some((&node_id, "else")),
                        depth + 1,
                    );
                }
            }
            Stmt::Repeat { body, .. } | Stmt::While { body, .. } | Stmt::ForEach { body, .. } => {
                if !body.is_empty() {
                    build_legacy_chain(
                        graph,
                        body,
                        function_ids,
                        [pos[0], pos[1] + 180.0],
                        Some((&node_id, "body")),
                        depth + 1,
                    );
                }
            }
            _ => {}
        }
    }
}

fn legacy_body_sockets(stmt: &Stmt) -> Vec<String> {
    match stmt {
        Stmt::If { branches, .. } => {
            let mut out = Vec::new();
            for bi in 0..branches.len() {
                out.push(format!("then{}", bi));
            }
            out.push("else".to_string());
            out
        }
        Stmt::Repeat { .. } | Stmt::While { .. } | Stmt::ForEach { .. } => {
            vec!["body".to_string()]
        }
        _ => Vec::new(),
    }
}

fn legacy_stmt_to_node(stmt: &Stmt, function_ids: &BTreeSet<String>) -> GraphNode {
    let mut node = GraphNode::default();
    match stmt {
        Stmt::Let { name, value } => {
            node.kind = NodeKind::Let;
            node.variable = name.clone();
            node.inputs
                .insert("value".to_string(), legacy_expr_to_graph(value));
        }
        Stmt::Set { name, value } => {
            node.kind = NodeKind::Set;
            node.variable = name.clone();
            node.inputs
                .insert("value".to_string(), legacy_expr_to_graph(value));
        }
        Stmt::Change { name, value } => {
            node.kind = NodeKind::Change;
            node.variable = name.clone();
            node.inputs
                .insert("value".to_string(), legacy_expr_to_graph(value));
        }
        Stmt::Call { name, args } => {
            node.kind = NodeKind::Call;
            if function_ids.contains(name) {
                node.call_kind = CallKind::Function;
            } else {
                node.call_kind = CallKind::Api;
            }
            node.function = name.clone();
            for (i, arg) in args.iter().enumerate() {
                node.inputs
                    .insert(format!("arg{}", i), legacy_expr_to_graph(arg));
            }
        }
        Stmt::If { branches, .. } => {
            node.kind = NodeKind::If;
            node.branches = branches.len().max(1) as u32;
            for (i, branch) in branches.iter().enumerate() {
                node.inputs.insert(
                    format!("cond{}", i),
                    legacy_expr_to_graph(&branch.cond),
                );
            }
        }
        Stmt::Repeat { count, .. } => {
            node.kind = NodeKind::Repeat;
            node.inputs
                .insert("count".to_string(), legacy_expr_to_graph(count));
        }
        Stmt::While { cond, .. } => {
            node.kind = NodeKind::While;
            node.inputs
                .insert("cond".to_string(), legacy_expr_to_graph(cond));
        }
        Stmt::ForEach { var, list, .. } => {
            node.kind = NodeKind::ForEach;
            node.variable = var.clone();
            node.inputs
                .insert("list".to_string(), legacy_expr_to_graph(list));
        }
        Stmt::Wait { seconds } => {
            node.kind = NodeKind::Wait;
            node.inputs
                .insert("seconds".to_string(), legacy_expr_to_graph(seconds));
        }
        Stmt::Break => node.kind = NodeKind::Break,
        Stmt::Continue => node.kind = NodeKind::Continue,
        Stmt::Return { value } => {
            node.kind = NodeKind::Return;
            node.inputs.insert(
                "value".to_string(),
                value
                    .as_ref()
                    .map(legacy_expr_to_graph)
                    .unwrap_or(Expr::Number { value: 0.0 }),
            );
        }
    }
    let _ = legacy_expr_to_graph;
    node
}

pub fn default_node_for_kind(kind: NodeKind) -> GraphNode {
    let mut node = GraphNode {
        kind,
        ..Default::default()
    };
    match kind {
        NodeKind::Call => {
            node.function = "play_sound".to_string();
            node.call_kind = CallKind::Api;
            node.inputs.insert(
                "arg0".to_string(),
                Expr::Str {
                    value: String::new(),
                },
            );
        }
        NodeKind::Query => {
            node.function = "self_x".to_string();
        }
        NodeKind::ValueCall => {}
        NodeKind::Let | NodeKind::Set | NodeKind::Change => {
            node.variable = "x".to_string();
            node.inputs
                .insert("value".to_string(), Expr::Number { value: 0.0 });
        }
        NodeKind::If => {
            node.branches = 1;
            node.inputs
                .insert("cond0".to_string(), Expr::Bool { value: true });
        }
        NodeKind::Repeat => {
            node.inputs
                .insert("count".to_string(), Expr::Number { value: 3.0 });
        }
        NodeKind::While => {
            node.inputs
                .insert("cond".to_string(), Expr::Bool { value: true });
        }
        NodeKind::ForEach => {
            node.variable = "id".to_string();
            node.inputs.insert(
                "list".to_string(),
                Expr::Call {
                    name: "enemy_list".to_string(),
                    args: Vec::new(),
                },
            );
        }
        NodeKind::Wait => {
            node.inputs
                .insert("seconds".to_string(), Expr::Number { value: 1.0 });
        }
        NodeKind::Return => {
            node.inputs
                .insert("value".to_string(), Expr::Number { value: 0.0 });
        }
        NodeKind::ConstNumber => {
            node.inputs
                .insert("value".to_string(), Expr::Number { value: 0.0 });
        }
        NodeKind::ConstBool => {
            node.inputs
                .insert("value".to_string(), Expr::Bool { value: false });
        }
        NodeKind::ConstString => {
            node.inputs.insert(
                "value".to_string(),
                Expr::Str {
                    value: String::new(),
                },
            );
        }
        NodeKind::Var => {
            node.variable = "x".to_string();
        }
        NodeKind::Unary => {
            node.op_unary = Some(UnaryOp::Neg);
            node.inputs
                .insert("value".to_string(), Expr::Number { value: 0.0 });
        }
        NodeKind::Binary => {
            node.op_binary = Some(BinOp::Add);
            node.inputs
                .insert("left".to_string(), Expr::Number { value: 0.0 });
            node.inputs
                .insert("right".to_string(), Expr::Number { value: 0.0 });
        }
        NodeKind::Ternary => {
            node.inputs
                .insert("cond".to_string(), Expr::Bool { value: true });
            node.inputs
                .insert("then".to_string(), Expr::Number { value: 0.0 });
            node.inputs
                .insert("else".to_string(), Expr::Number { value: 0.0 });
        }
        _ => {}
    }
    node
}

pub fn new_function_graph(entry_pos: [f32; 2]) -> NodeGraph {
    let mut graph = NodeGraph::default();
    graph.add_node(GraphNode {
        kind: NodeKind::FunctionEntry,
        pos: entry_pos,
        ..Default::default()
    });
    graph
}

pub fn starter_graph_script(id: &str, name: &str) -> GraphScript {
    let mut script = GraphScript {
        schema_version: GRAPH_SCHEMA_VERSION,
        id: id.to_string(),
        name: name.to_string(),
        graph: NodeGraph::default(),
        functions: BTreeMap::new(),
    };
    let event_id = script.graph.add_node(GraphNode {
        kind: NodeKind::EventCast,
        pos: [40.0, 40.0],
        ..Default::default()
    });
    let mut call = default_node_for_kind(NodeKind::Call);
    call.function = "spawn_projectile".to_string();
    call.call_kind = CallKind::Api;
    call.pos = [360.0, 40.0];
    call.inputs.insert(
        "arg0".to_string(),
        Expr::Str {
            value: "fire_orb".to_string(),
        },
    );
    call.inputs.insert(
        "arg1".to_string(),
        Expr::Call {
            name: "cast_x".to_string(),
            args: Vec::new(),
        },
    );
    call.inputs.insert(
        "arg2".to_string(),
        Expr::Call {
            name: "cast_y".to_string(),
            args: Vec::new(),
        },
    );
    call.inputs.insert(
        "arg3".to_string(),
        Expr::Call {
            name: "aim_angle".to_string(),
            args: Vec::new(),
        },
    );
    call.inputs
        .insert("arg4".to_string(), Expr::Number { value: 600.0 });
    call.inputs
        .insert("arg5".to_string(), Expr::Number { value: 10.0 });
    call.inputs.insert(
        "arg6".to_string(),
        Expr::Str {
            value: "fire".to_string(),
        },
    );
    let call_id = script.graph.add_node(call);
    script.graph.links.push(GraphLink {
        from: event_id,
        from_port: "exec_out".to_string(),
        to: call_id,
        to_port: "exec_in".to_string(),
    });
    script
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::parse_script;

    #[test]
    fn api_param_names_match_signatures() {
        let spawn = api::lookup("spawn_projectile").unwrap();
        assert_eq!(
            api::param_names(spawn),
            vec!["kind", "x", "y", "angle", "speed", "damage", "element"]
        );
        assert!(api::param_names(api::lookup("self_x").unwrap()).is_empty());
    }

    #[test]
    fn migration_creates_graph_events_functions_and_links() {
        let source = "event cast:\n  let angle = aim_angle()\n  repeat 2:\n    play_sound(\"a\")\n  if self_hp() < 10:\n    heal(1)\n  else:\n    call_me(2)\n\nfunc call_me(x):\n  return x + 1\n";
        let legacy = parse_script("s", "S", source).unwrap();
        let graph = migrate_legacy_script("s", "S", &legacy);
        assert_eq!(graph.schema_version, GRAPH_SCHEMA_VERSION);
        assert!(graph
            .graph
            .nodes
            .values()
            .any(|n| n.kind == NodeKind::EventCast));
        assert!(graph
            .graph
            .nodes
            .values()
            .any(|n| n.kind == NodeKind::Call && n.call_kind == CallKind::Function));
        assert!(graph.functions.contains_key("call_me"));
        assert!(graph.functions["call_me"]
            .graph
            .nodes
            .values()
            .any(|n| n.kind == NodeKind::FunctionEntry));
        assert!(graph.functions["call_me"]
            .graph
            .nodes
            .values()
            .any(|n| n.kind == NodeKind::Return));
        assert!(!graph.graph.links.is_empty());
        assert!(!graph.functions["call_me"].graph.links.is_empty());
    }

    #[test]
    fn connect_replaces_input_and_rejects_cycle_and_type_mismatch() {
        let mut graph = NodeGraph::default();
        let a = graph.add_node(default_node_for_kind(NodeKind::EventCast));
        let b = graph.add_node(default_node_for_kind(NodeKind::Wait));
        let c = graph.add_node(default_node_for_kind(NodeKind::Wait));
        let value = graph.add_node(default_node_for_kind(NodeKind::ConstNumber));
        let functions = BTreeMap::new();
        graph
            .connect(&a, "exec_out", &b, "exec_in", &functions, &[])
            .unwrap();
        graph
            .connect(&a, "exec_out", &c, "exec_in", &functions, &[])
            .unwrap();
        assert!(graph
            .connect(&b, "exec_out", &a, "exec_in", &functions, &[])
            .is_err());
        assert!(graph
            .connect(&value, "out", &b, "exec_in", &functions, &[])
            .is_err());
        graph
            .connect(&a, "exec_out", &c, "exec_in", &functions, &[])
            .unwrap();
        assert_eq!(
            graph
                .links
                .iter()
                .filter(|l| l.from == a && l.from_port == "exec_out")
                .count(),
            2
        );
    }
}
