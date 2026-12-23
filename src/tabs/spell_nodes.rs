//! Full-screen Blender-like graph editor for spell scripts (schema version 2).

use crate::app::ResalinatedApp;
use crate::script::api;
use crate::script::ast::{BinOp, Expr, UnaryOp};
use crate::script::eval::{EvalLimits, Value};
use crate::script::graph::*;
use crate::script::graph_eval::dry_run_graph;
use crate::script::graph_validate::validate_graph_script;
use crate::script::parse_expr_text;
use crate::tabs::spell_editor_support::{
    EditHistory, EditorVisuals, HistorySignature, NodePalette, editor_visuals,
};
use eframe::egui;
use egui::{Align2, Color32, FontId, Layout, Pos2, Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash, Hasher};

const NODE_WIDTH: f32 = 310.0;
const NODE_HEADER: f32 = 28.0;
const TOP_ROW_H: f32 = 18.0;
const INPUT_ROW_H: f32 = 24.0;
const OUTPUT_ROW_H: f32 = 20.0;
const NODE_PAD_X: f32 = 8.0;
const NODE_BOTTOM_PAD: f32 = 6.0;
const SOCKET_RADIUS: f32 = 5.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditorMode {
    Main,
    Functions,
}

#[derive(Clone, Debug)]
pub struct SpellEditorState {
    pub open: bool,
    pub snapshot: Option<GraphScript>,
    pub snapshot_for: Option<String>,
    pub mode: EditorMode,
    pub selected_function: Option<String>,
    pub selected_nodes: HashSet<String>,
    pub selected_links: HashSet<(String, String, String, String)>,
    pub pan: [f32; 2],
    pub zoom: f32,
    pub link_drag: Option<LinkDragState>,
    pub link_prompt: Option<LinkPromptState>,
    pub knife: Option<KnifeState>,
    pub quick_connect: Option<QuickConnectState>,
    pub box_select: Option<BoxSelectState>,
    pub add_menu: Option<AddMenuState>,
    pub buffers: HashMap<String, String>,
    pub field_errors: HashMap<String, String>,
    pub asset_warnings: Vec<String>,
    pub highlight_modified: bool,
    pub history: EditHistory,
    pub pending_undo: bool,
    pub pending_redo: bool,
    pub status: Option<String>,
    pub dry_event: String,
    pub dry_log: Vec<String>,
    pub frame_all_requested: bool,
    pub last_cursor_world: [f32; 2],
    pub last_canvas_center_world: [f32; 2],
    pub reference_search: String,
    pub function_settings_open: bool,
}

impl Default for SpellEditorState {
    fn default() -> Self {
        Self {
            open: false,
            snapshot: None,
            snapshot_for: None,
            mode: EditorMode::Main,
            selected_function: None,
            selected_nodes: HashSet::new(),
            selected_links: HashSet::new(),
            pan: [40.0, 40.0],
            zoom: 1.0,
            link_drag: None,
            link_prompt: None,
            knife: None,
            quick_connect: None,
            box_select: None,
            add_menu: None,
            buffers: HashMap::new(),
            field_errors: HashMap::new(),
            asset_warnings: Vec::new(),
            highlight_modified: true,
            history: EditHistory::default(),
            pending_undo: false,
            pending_redo: false,
            status: None,
            dry_event: "cast".to_string(),
            dry_log: Vec::new(),
            frame_all_requested: false,
            last_cursor_world: [0.0, 0.0],
            last_canvas_center_world: [0.0, 0.0],
            reference_search: String::new(),
            function_settings_open: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct LinkDragState {
    pub anchor: LinkAnchor,
    pub cursor: [f32; 2],
    pub start: [f32; 2],
    pub moved: bool,
    pub detached: Option<GraphLink>,
}

#[derive(Clone, Debug)]
pub enum LinkAnchor {
    Output { node: String, port: String },
    Input { node: String, port: String },
}

#[derive(Clone, Debug)]
pub struct KnifeState {
    pub start: [f32; 2],
    pub current: [f32; 2],
    pub active: bool,
}

#[derive(Clone, Debug)]
pub struct QuickConnectState {
    pub from_node: String,
    pub cursor: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct BoxSelectState {
    pub start: [f32; 2],
    pub current: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct LinkPromptState {
    pub anchor: LinkAnchor,
    pub detached: Option<GraphLink>,
    pub screen_pos: [f32; 2],
    pub world_pos: [f32; 2],
    pub search: String,
}

#[derive(Clone, Debug)]
pub struct AddMenuState {
    pub screen_pos: [f32; 2],
    pub world_pos: [f32; 2],
    pub search: String,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ConfigKind {
    FunctionPicker,
    Variable,
    ConstNumber,
    ConstBool,
    ConstString,
    UnaryOp,
    BinaryOp,
}

fn config_rows(kind: NodeKind) -> Vec<ConfigKind> {
    match kind {
        NodeKind::Call | NodeKind::Query | NodeKind::ValueCall => vec![ConfigKind::FunctionPicker],
        NodeKind::Let
        | NodeKind::Set
        | NodeKind::Change
        | NodeKind::Var
        | NodeKind::ForEach => vec![ConfigKind::Variable],
        NodeKind::ConstNumber => vec![ConfigKind::ConstNumber],
        NodeKind::ConstBool => vec![ConfigKind::ConstBool],
        NodeKind::ConstString => vec![ConfigKind::ConstString],
        NodeKind::Unary => vec![ConfigKind::UnaryOp],
        NodeKind::Binary => vec![ConfigKind::BinaryOp],
        _ => Vec::new(),
    }
}

fn node_color(kind: NodeKind, palette: &NodePalette) -> Color32 {
    if kind.is_event() {
        return palette.node_event;
    }
    match kind {
        NodeKind::EventCast
        | NodeKind::EventTick
        | NodeKind::EventHit
        | NodeKind::EventExpire => palette.node_event,
        NodeKind::FunctionEntry => palette.node_function,
        NodeKind::Call | NodeKind::Let | NodeKind::Set | NodeKind::Change => palette.node_call,
        NodeKind::If | NodeKind::Repeat | NodeKind::While | NodeKind::ForEach => palette.node_flow,
        NodeKind::Wait | NodeKind::Break | NodeKind::Continue | NodeKind::Return => {
            palette.node_control
        }
        NodeKind::ConstNumber
        | NodeKind::ConstBool
        | NodeKind::ConstString
        | NodeKind::Var
        | NodeKind::Unary
        | NodeKind::Binary
        | NodeKind::Ternary
        | NodeKind::Query
        | NodeKind::ValueCall => palette.node_value,
    }
}

fn port_color(kind: PortKind, palette: &NodePalette) -> Color32 {
    match kind {
        PortKind::Exec => palette.exec_port,
        PortKind::Value => palette.value_port,
    }
}

fn node_title(node: &GraphNode, functions: &BTreeMap<String, GraphFunctionDef>) -> String {
    match node.kind {
        NodeKind::Call => {
            if node.call_kind == CallKind::Function {
                let name = functions
                    .get(&node.function)
                    .map(|f| f.name.as_str())
                    .unwrap_or(&node.function);
                format!("Call {}", name)
            } else {
                format!("Call {}", node.function)
            }
        }
        NodeKind::Query => format!("Query {}", node.function),
        NodeKind::ValueCall => {
            let name = functions
                .get(&node.function)
                .map(|f| f.name.as_str())
                .unwrap_or(&node.function);
            format!("Value {}", name)
        }
        other => other.title().to_string(),
    }
}

fn scaled_style(base: &egui::Style, zoom: f32) -> egui::Style {
    let mut style = base.clone();
    for font in style.text_styles.values_mut() {
        font.size = (font.size * zoom).max(6.0);
    }
    style.spacing.item_spacing = Vec2::new(4.0 * zoom, 2.0 * zoom);
    style.spacing.button_padding = Vec2::new(4.0 * zoom, 2.0 * zoom);
    style.spacing.interact_size = Vec2::new(44.0 * zoom, 18.0 * zoom);
    style.spacing.indent = 10.0 * zoom;
    style
}

#[derive(Clone)]
enum RowSpec {
    Config(ConfigKind),
    Input { port: PortDef, connected: bool },
    Output { port: PortDef },
}

#[derive(Clone)]
enum RowKind {
    Config(ConfigKind),
    Input { port: PortDef, connected: bool },
    Output { port: PortDef },
}

#[derive(Clone)]
struct RowGeom {
    kind: RowKind,
    rect: Rect,
}

#[derive(Clone)]
struct SocketGeom {
    node_id: String,
    port_id: String,
    kind: PortKind,
    is_input: bool,
    screen: Pos2,
}

#[derive(Clone)]
struct NodeGeom {
    node_id: String,
    rect: Rect,
    header_rect: Rect,
    rows: Vec<RowGeom>,
    sockets: Vec<SocketGeom>,
}

fn row_height(kind: &RowSpec) -> f32 {
    match kind {
        RowSpec::Output { .. } => OUTPUT_ROW_H,
        _ => INPUT_ROW_H,
    }
}

fn build_node_geom(
    node_id: &str,
    node: &GraphNode,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
    graph: &NodeGraph,
    zoom: f32,
    pan: [f32; 2],
    canvas_min: Pos2,
) -> NodeGeom {
    let in_ports = input_ports(node, functions);
    let out_ports = output_ports_for_function(node, function_params);
    let exec_in = in_ports.iter().find(|p| p.id == "exec_in").cloned();
    let value_inputs: Vec<PortDef> = in_ports
        .iter()
        .filter(|p| p.id != "exec_in")
        .cloned()
        .collect();
    let exec_out = out_ports.iter().find(|p| p.id == "exec_out").cloned();
    let value_out = out_ports
        .iter()
        .find(|p| p.id == "out" && p.kind == PortKind::Value)
        .cloned();
    let output_rows: Vec<PortDef> = out_ports
        .iter()
        .filter(|p| {
            !(p.id == "exec_out" || (p.id == "out" && p.kind == PortKind::Value))
        })
        .cloned()
        .collect();
    let top_out = exec_out.clone().or(value_out.clone());

    let mut specs: Vec<RowSpec> = Vec::new();
    for config in config_rows(node.kind) {
        specs.push(RowSpec::Config(config));
    }
    for port in &value_inputs {
        let connected = graph.incoming_link(node_id, &port.id).is_some();
        specs.push(RowSpec::Input {
            port: port.clone(),
            connected,
        });
    }
    for port in &output_rows {
        specs.push(RowSpec::Output { port: port.clone() });
    }
    let has_top = exec_in.is_some() || top_out.is_some();
    let rows_height: f32 = specs.iter().map(row_height).sum();
    let height = (NODE_HEADER
        + if has_top { TOP_ROW_H } else { 0.0 }
        + rows_height
        + NODE_BOTTOM_PAD)
        .max(54.0);
    let pos = Pos2::from(node.pos);
    let top_left = canvas_min + Vec2::new(pan[0], pan[1]) + pos.to_vec2() * zoom;
    let rect = Rect::from_min_size(top_left, Vec2::new(NODE_WIDTH, height) * zoom);
    let header_rect = Rect::from_min_size(top_left, Vec2::new(NODE_WIDTH * zoom, NODE_HEADER * zoom));

    let mut sockets = Vec::new();
    if let Some(sock) = &exec_in {
        sockets.push(SocketGeom {
            node_id: node_id.to_string(),
            port_id: sock.id.clone(),
            kind: sock.kind,
            is_input: true,
            screen: Pos2::new(rect.left(), rect.top() + (NODE_HEADER + TOP_ROW_H * 0.5) * zoom),
        });
    }
    if let Some(sock) = &top_out {
        sockets.push(SocketGeom {
            node_id: node_id.to_string(),
            port_id: sock.id.clone(),
            kind: sock.kind,
            is_input: false,
            screen: Pos2::new(rect.right(), rect.top() + (NODE_HEADER + TOP_ROW_H * 0.5) * zoom),
        });
    }
    let mut y = NODE_HEADER + if has_top { TOP_ROW_H } else { 0.0 };
    let mut rows = Vec::new();
    for spec in specs {
        let h = row_height(&spec);
        let row_rect = Rect::from_min_size(
            Pos2::new(
                rect.left() + NODE_PAD_X * zoom,
                rect.top() + y * zoom,
            ),
            Vec2::new((NODE_WIDTH - NODE_PAD_X * 2.0) * zoom, h * zoom),
        );
        match &spec {
            RowSpec::Config(config) => rows.push(RowGeom {
                kind: RowKind::Config(*config),
                rect: row_rect,
            }),
            RowSpec::Input { port, connected } => {
                sockets.push(SocketGeom {
                    node_id: node_id.to_string(),
                    port_id: port.id.clone(),
                    kind: port.kind,
                    is_input: true,
                    screen: Pos2::new(
                        rect.left(),
                        rect.top() + (y + h * 0.5) * zoom,
                    ),
                });
                rows.push(RowGeom {
                    kind: RowKind::Input {
                        port: port.clone(),
                        connected: *connected,
                    },
                    rect: row_rect,
                });
            }
            RowSpec::Output { port } => {
                sockets.push(SocketGeom {
                    node_id: node_id.to_string(),
                    port_id: port.id.clone(),
                    kind: port.kind,
                    is_input: false,
                    screen: Pos2::new(
                        rect.right(),
                        rect.top() + (y + h * 0.5) * zoom,
                    ),
                });
                rows.push(RowGeom {
                    kind: RowKind::Output { port: port.clone() },
                    rect: row_rect,
                });
            }
        }
        y += h;
    }
    NodeGeom {
        node_id: node_id.to_string(),
        rect,
        header_rect,
        rows,
        sockets,
    }
}

fn bezier_points(from: Pos2, to: Pos2, zoom: f32) -> [Pos2; 4] {
    let dx = ((to.x - from.x).abs() * 0.5).max(50.0 * zoom);
    [
        from,
        Pos2::new(from.x + dx, from.y),
        Pos2::new(to.x - dx, to.y),
        to,
    ]
}

fn sample_bezier(points: [Pos2; 4]) -> Vec<Pos2> {
    let mut out = Vec::with_capacity(17);
    for i in 0..=16 {
        let t = i as f32 / 16.0;
        let mt = 1.0 - t;
        let p = Pos2::new(
            mt * mt * mt * points[0].x
                + 3.0 * mt * mt * t * points[1].x
                + 3.0 * mt * t * t * points[2].x
                + t * t * t * points[3].x,
            mt * mt * mt * points[0].y
                + 3.0 * mt * mt * t * points[1].y
                + 3.0 * mt * t * t * points[2].y
                + t * t * t * points[3].y,
        );
        out.push(p);
    }
    out
}

fn segment_intersects(a: Pos2, b: Pos2, c: Pos2, d: Pos2) -> bool {
    fn orient(p: Pos2, q: Pos2, r: Pos2) -> f32 {
        (q.x - p.x) * (r.y - p.y) - (q.y - p.y) * (r.x - p.x)
    }
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    ((o1 > 0.0) != (o2 > 0.0)) && ((o3 > 0.0) != (o4 > 0.0))
}

fn point_near_segment(p: Pos2, a: Pos2, b: Pos2, distance: f32) -> bool {
    let ab = b - a;
    let length_sq = ab.length_sq();
    if length_sq <= 0.0001 {
        return (p - a).length() <= distance;
    }
    let t = (((p - a).dot(ab)) / length_sq).clamp(0.0, 1.0);
    let closest = a + ab * t;
    (p - closest).length() <= distance
}

fn socket_lookup<'a>(
    geoms: &'a [NodeGeom],
    node_id: &str,
    port_id: &str,
    is_input: bool,
) -> Option<&'a SocketGeom> {
    geoms.iter().find(|g| g.node_id == node_id).and_then(|g| {
        g.sockets
            .iter()
            .find(|s| s.port_id == port_id && s.is_input == is_input)
    })
}

fn node_geom_at(geoms: &[NodeGeom], pointer: Pos2) -> Option<&NodeGeom> {
    geoms.iter().rev().find(|g| g.rect.contains(pointer))
}

fn socket_at(geoms: &[NodeGeom], pointer: Pos2, zoom: f32) -> Option<SocketGeom> {
    let radius = 11.0 * zoom;
    let mut best: Option<(f32, SocketGeom)> = None;
    for geom in geoms {
        for socket in &geom.sockets {
            let distance = (socket.screen - pointer).length();
            if distance <= radius {
                let better = match &best {
                    Some((best_d, _)) => distance < *best_d,
                    None => true,
                };
                if better {
                    best = Some((distance, socket.clone()));
                }
            }
        }
    }
    best.map(|(_, s)| s)
}

fn link_key(link: &GraphLink) -> (String, String, String, String) {
    (
        link.from.clone(),
        link.from_port.clone(),
        link.to.clone(),
        link.to_port.clone(),
    )
}

fn node_content_eq(a: &GraphNode, b: &GraphNode) -> bool {
    a.kind == b.kind
        && a.function == b.function
        && a.call_kind == b.call_kind
        && a.variable == b.variable
        && a.op_binary == b.op_binary
        && a.op_unary == b.op_unary
        && a.branches == b.branches
        && a.inputs == b.inputs
}

fn modified_sets(
    graph: &NodeGraph,
    snapshot: Option<&NodeGraph>,
) -> (HashSet<String>, HashSet<(String, String, String, String)>) {
    let mut nodes = HashSet::new();
    let mut links = HashSet::new();
    let Some(snapshot) = snapshot else {
        return (nodes, links);
    };
    for (id, node) in &graph.nodes {
        match snapshot.nodes.get(id) {
            Some(old) if node_content_eq(node, old) => {}
            _ => {
                nodes.insert(id.clone());
            }
        }
    }
    let old_links: HashSet<_> = snapshot.links.iter().map(link_key).collect();
    for link in &graph.links {
        if !old_links.contains(&link_key(link)) {
            links.insert(link_key(link));
        }
    }
    (nodes, links)
}

fn current_snapshot_graph<'a>(
    snapshot: Option<&'a GraphScript>,
    state: &SpellEditorState,
) -> Option<&'a NodeGraph> {
    let snapshot = snapshot?;
    match state.mode {
        EditorMode::Main => Some(&snapshot.graph),
        EditorMode::Functions => state
            .selected_function
            .as_ref()
            .and_then(|id| snapshot.functions.get(id))
            .map(|f| &f.graph),
    }
}

fn current_graph_mut<'a>(
    script: &'a mut GraphScript,
    state: &SpellEditorState,
) -> Option<(&'a mut NodeGraph, Vec<String>)> {
    match state.mode {
        EditorMode::Main => Some((&mut script.graph, Vec::new())),
        EditorMode::Functions => {
            let id = state.selected_function.clone()?;
            let func = script.functions.get_mut(&id)?;
            let params = func.params.clone();
            Some((&mut func.graph, params))
        }
    }
}

fn current_graph<'a>(script: &'a GraphScript, state: &SpellEditorState) -> Option<(&'a NodeGraph, Vec<String>)> {
    match state.mode {
        EditorMode::Main => Some((&script.graph, Vec::new())),
        EditorMode::Functions => {
            let id = state.selected_function.clone()?;
            let func = script.functions.get(&id)?;
            Some((&func.graph, func.params.clone()))
        }
    }
}

pub fn clear_edit_state(state: &mut SpellEditorState) {
    state.selected_nodes.clear();
    state.selected_links.clear();
    state.link_drag = None;
    state.link_prompt = None;
    state.knife = None;
    state.quick_connect = None;
    state.box_select = None;
    state.add_menu = None;
    state.buffers.clear();
    state.field_errors.clear();
    state.pending_undo = false;
    state.pending_redo = false;
    state.history.break_coalesce();
}

pub fn clear_editor_for_new_script(state: &mut SpellEditorState) {
    clear_edit_state(state);
    state.dry_log.clear();
    state.status = None;
    state.selected_function = None;
    state.snapshot = None;
    state.snapshot_for = None;
    state.history.reset();
}

fn function_options(script: &GraphScript) -> Vec<(String, String)> {
    script
        .functions
        .values()
        .map(|f| (f.id.clone(), f.name.clone()))
        .collect()
}

fn prune_invalid_links(
    graph: &mut NodeGraph,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
) {
    let mut keep = Vec::new();
    let mut incoming: HashSet<(String, String)> = HashSet::new();
    for link in &graph.links {
        let Some(from_node) = graph.nodes.get(&link.from) else {
            continue;
        };
        let Some(to_node) = graph.nodes.get(&link.to) else {
            continue;
        };
        let Some(from_port) = output_port(from_node, &link.from_port, function_params) else {
            continue;
        };
        let Some(to_port) = input_port(to_node, &link.to_port, functions) else {
            continue;
        };
        if from_port.kind != to_port.kind {
            continue;
        }
        if !incoming.insert((link.to.clone(), link.to_port.clone())) {
            continue;
        }
        keep.push(link.clone());
    }
    graph.links = keep;
    if graph_has_cycle(graph) {
        let mut index = graph.links.len();
        while index > 0 {
            index -= 1;
            let removed = graph.links.remove(index);
            if !graph_has_cycle(graph) {
                break;
            }
            graph.links.insert(index, removed);
        }
    }
}

fn cleanup_after_function_change(
    graph: &mut NodeGraph,
    node_id: &str,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
) {
    if let Some(node) = graph.nodes.get_mut(node_id) {
        let count = target_params(node, functions).len();
        node.inputs
            .retain(|k, _| !k.starts_with("arg") || k[3..].parse::<usize>().map(|i| i < count).unwrap_or(false));
    }
    prune_invalid_links(graph, functions, function_params);
    graph.links.retain(|l| {
        if l.to != node_id {
            return true;
        }
        if let Some(index) = l.to_port.strip_prefix("arg").and_then(|s| s.parse::<usize>().ok()) {
            return graph
                .nodes
                .get(node_id)
                .and_then(|n| input_port(n, &l.to_port, functions).map(|_| index))
                .is_some();
        }
        true
    });
}

fn cleanup_function_param_links(script: &mut GraphScript, function_id: &str, keep_params: usize) {
    let functions = script.functions.clone();
    cleanup_param_links_in_graph(&mut script.graph, function_id, keep_params, &functions);
    for func in script.functions.values_mut() {
        cleanup_param_links_in_graph(&mut func.graph, function_id, keep_params, &functions);
    }
}

fn cleanup_param_links_in_graph(
    graph: &mut NodeGraph,
    function_id: &str,
    keep_params: usize,
    functions: &BTreeMap<String, GraphFunctionDef>,
) {
    let mut bad_nodes: Vec<String> = Vec::new();
    for (id, node) in graph.nodes.iter_mut() {
        let matches_call = (node.kind == NodeKind::Call
            && node.call_kind == CallKind::Function
            && node.function == function_id)
            || (node.kind == NodeKind::ValueCall && node.function == function_id);
        if matches_call {
            node.inputs.retain(|k, _| {
                !k.starts_with("arg")
                    || k[3..]
                        .parse::<usize>()
                        .map(|i| i < keep_params)
                        .unwrap_or(false)
            });
            bad_nodes.push(id.clone());
        }
    }
    let keep: HashSet<String> = bad_nodes.into_iter().collect();
    graph.links.retain(|l| {
        if !keep.contains(&l.to) {
            return true;
        }
        l.to_port
            .strip_prefix("arg")
            .and_then(|s| s.parse::<usize>().ok())
            .map(|i| i < keep_params)
            .unwrap_or(true)
    });
    // FunctionEntry output links beyond keep_params
    let entries: Vec<String> = graph
        .nodes
        .iter()
        .filter(|(_, n)| n.kind == NodeKind::FunctionEntry)
        .map(|(id, _)| id.clone())
        .collect();
    for entry in entries {
        graph.links.retain(|l| {
            if l.from != entry {
                return true;
            }
            l.from_port
                .strip_prefix("param")
                .and_then(|s| s.parse::<usize>().ok())
                .map(|i| i < keep_params)
                .unwrap_or(true)
        });
    }
    let _ = functions;
}

fn delete_nodes_in_graph(graph: &mut NodeGraph, node_ids: &HashSet<String>) {
    for id in node_ids {
        if let Some(node) = graph.nodes.get(id)
            && node.kind == NodeKind::FunctionEntry
        {
            continue;
        }
        graph.remove_node(id);
    }
}

fn duplicate_nodes_in_graph(
    graph: &mut NodeGraph,
    node_ids: &HashSet<String>,
    selected_new: &mut HashSet<String>,
) {
    let mut id_map: HashMap<String, String> = HashMap::new();
    let old_ids: Vec<String> = node_ids.iter().cloned().collect();
    for id in &old_ids {
        let Some(node) = graph.nodes.get(id).cloned() else {
            continue;
        };
        if node.kind == NodeKind::FunctionEntry {
            continue;
        }
        let mut copy = node;
        copy.pos = [copy.pos[0] + 40.0, copy.pos[1] + 40.0];
        let new_id = graph.add_node(copy);
        selected_new.insert(new_id.clone());
        id_map.insert(id.clone(), new_id);
    }
    let new_links: Vec<GraphLink> = graph
        .links
        .iter()
        .filter_map(|l| {
            let from = id_map.get(&l.from)?;
            let to = id_map.get(&l.to)?;
            Some(GraphLink {
                from: from.clone(),
                from_port: l.from_port.clone(),
                to: to.clone(),
                to_port: l.to_port.clone(),
            })
        })
        .collect();
    graph.links.extend(new_links);
}

fn frame_all(
    graph: &NodeGraph,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
    canvas_rect: Rect,
    state: &mut SpellEditorState,
) {
    if graph.nodes.is_empty() {
        state.pan = [40.0, 30.0];
        state.zoom = 1.0;
        return;
    }
    let mut min = Pos2::new(f32::MAX, f32::MAX);
    let mut max = Pos2::new(f32::MIN, f32::MIN);
    for (id, node) in &graph.nodes {
        let geom = build_node_geom(id, node, functions, function_params, graph, 1.0, [0.0, 0.0], Pos2::ZERO);
        min.x = min.x.min(node.pos[0]);
        min.y = min.y.min(node.pos[1]);
        max.x = max.x.max(node.pos[0] + geom.rect.width());
        max.y = max.y.max(node.pos[1] + geom.rect.height());
    }
    let width = (max.x - min.x).max(1.0);
    let height = (max.y - min.y).max(1.0);
    let margin = 60.0;
    let zoom_x = (canvas_rect.width() - margin * 2.0) / width;
    let zoom_y = (canvas_rect.height() - margin * 2.0) / height;
    let zoom = zoom_x.min(zoom_y).clamp(0.35, 1.4);
    let content_w = width * zoom;
    let content_h = height * zoom;
    state.zoom = zoom;
    state.pan[0] = (canvas_rect.width() - content_w) * 0.5 - min.x * zoom;
    state.pan[1] = (canvas_rect.height() - content_h) * 0.5 - min.y * zoom;
}

fn inline_text_row(
    ui: &mut Ui,
    label: &str,
    buffer: &mut String,
    error: bool,
    width: f32,
    monospace: bool,
    error_color: Color32,
) -> bool {
    ui.horizontal(|ui| {
        ui.label(label);
        let mut edit = egui::TextEdit::singleline(buffer).desired_width(width);
        if monospace {
            edit = edit.font(egui::TextStyle::Monospace);
        }
        if error {
            edit = edit.text_color(error_color);
        }
        ui.add(edit).changed()
    })
    .inner
}

fn input_width(ui: &Ui, zoom: f32, reserve: f32) -> f32 {
    (ui.available_width() - reserve * zoom).max(40.0)
}

fn argument_choices(
    graph: &NodeGraph,
    node_id: &str,
    param: &str,
) -> Option<&'static [&'static str]> {
    let node = graph.nodes.get(node_id)?;
    if node.call_kind != CallKind::Api {
        return None;
    }
    match node.kind {
        NodeKind::Call | NodeKind::Query | NodeKind::ValueCall => {
            api::arg_choices(&node.function, param)
        }
        _ => None,
    }
}

fn show_inline_rows(
    parent_ui: &mut Ui,
    graph: &mut NodeGraph,
    node_id: &str,
    rows: &[RowGeom],
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
    function_options: &[(String, String)],
    palette: &NodePalette,
    state: &mut SpellEditorState,
    zoom: f32,
    disabled: bool,
) -> bool {
    let mut changed = false;
    let style = std::sync::Arc::new(scaled_style(parent_ui.style().as_ref(), zoom));
    for (row_index, row) in rows.iter().enumerate() {
        let mut child = parent_ui.new_child(
            UiBuilder::new()
                .id_salt(("spell_row", node_id, row_index))
                .max_rect(row.rect)
                .layout(Layout::left_to_right(egui::Align::Center))
                .style(style.clone()),
        );
        child.set_clip_rect(row.rect);
        if disabled {
            child.disable();
        }
        match &row.kind {
            RowKind::Config(config) => {
                let node_kind = graph.nodes.get(node_id).map(|n| n.kind);
                match config {
                    ConfigKind::FunctionPicker => {
                        let Some(kind) = node_kind else { continue };
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let mut chosen: Option<(CallKind, String)> = None;
                        let (label, current) = match node.kind {
                            NodeKind::Call => (
                                "Function",
                                if node.function.is_empty() {
                                    "- pick -".to_string()
                                } else if node.call_kind == CallKind::Function {
                                    format!(
                                        "{}()",
                                        functions
                                            .get(&node.function)
                                            .map(|f| f.name.as_str())
                                            .unwrap_or(&node.function)
                                    )
                                } else {
                                    format!("{}()", node.function)
                                },
                            ),
                            NodeKind::Query => ("Query", format!("{}()", node.function)),
                            _ => (
                                "Function",
                                format!(
                                    "{}()",
                                    functions
                                        .get(&node.function)
                                        .map(|f| f.name.as_str())
                                        .unwrap_or(&node.function)
                                ),
                            ),
                        };
                        child.label(label);
                        egui::ComboBox::from_id_salt(("cfg_fn", node_id))
                            .selected_text(current)
                            .width(input_width(&child, zoom, 70.0))
                            .show_ui(&mut child, |ui| {
                                match kind {
                                    NodeKind::Call | NodeKind::Query => {
                                        for func in api::API.iter().filter(|f| {
                                            if kind == NodeKind::Query {
                                                f.returns_value
                                            } else {
                                                !f.returns_value
                                            }
                                        }) {
                                            if ui.selectable_label(false, func.signature).clicked() {
                                                chosen = Some((CallKind::Api, func.name.to_string()));
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                                if kind == NodeKind::Call || kind == NodeKind::ValueCall {
                                    for (fid, fname) in function_options {
                                        if ui.selectable_label(false, format!("{}()", fname)).clicked()
                                        {
                                            chosen = Some((CallKind::Function, fid.clone()));
                                        }
                                    }
                                }
                            });
                        if let Some((call_kind, function)) = chosen {
                            node.call_kind = call_kind;
                            node.function = function;
                            let _ = node;
                            cleanup_after_function_change(graph, node_id, functions, function_params);
                            state
                                .buffers
                                .retain(|k, _| !k.starts_with(&format!("{}:", node_id)));
                            state
                                .field_errors
                                .retain(|k, _| !k.starts_with(&format!("{}:", node_id)));
                            changed = true;
                        }
                    }
                    ConfigKind::Variable => {
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let key = format!("{}:var", node_id);
                        let current = node.variable.clone();
                        let buffer = state.buffers.entry(key.clone()).or_insert(current);
                        let error = state.field_errors.contains_key(&key);
                        child.label("Variable");
                        let width = input_width(&child, zoom, 70.0);
                        if inline_text_row(
                            &mut child,
                            "",
                            buffer,
                            error,
                            width,
                            false,
                            palette.error_text,
                        ) {
                            let trimmed = buffer.trim();
                            if crate::script::parser::is_ident(trimmed) {
                                state.field_errors.remove(&key);
                                node.variable = trimmed.to_string();
                                changed = true;
                            } else {
                                state
                                    .field_errors
                                    .insert(key.clone(), format!("Invalid name '{}'", trimmed));
                            }
                        }
                    }
                    ConfigKind::ConstNumber => {
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let entry = node
                            .inputs
                            .entry("value".to_string())
                            .or_insert(Expr::Number { value: 0.0 });
                        if !matches!(entry, Expr::Number { .. }) {
                            *entry = Expr::Number { value: 0.0 };
                        }
                        if let Expr::Number { value } = entry {
                            child.label("Value");
                            if child.add(egui::DragValue::new(value).speed(0.1)).changed() {
                                changed = true;
                            }
                        }
                    }
                    ConfigKind::ConstBool => {
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let entry = node
                            .inputs
                            .entry("value".to_string())
                            .or_insert(Expr::Bool { value: false });
                        if !matches!(entry, Expr::Bool { .. }) {
                            *entry = Expr::Bool { value: false };
                        }
                        if let Expr::Bool { value } = entry {
                            child.label("Value");
                            if child.checkbox(value, "true").changed() {
                                changed = true;
                            }
                        }
                    }
                    ConfigKind::ConstString => {
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let entry = node
                            .inputs
                            .entry("value".to_string())
                            .or_insert(Expr::Str {
                                value: String::new(),
                            });
                        if !matches!(entry, Expr::Str { .. }) {
                            *entry = Expr::Str {
                                value: String::new(),
                            };
                        }
                        if let Expr::Str { value } = entry {
                            child.label("Value");
                            let width = input_width(&child, zoom, 70.0);
                            if child
                                .add(egui::TextEdit::singleline(value).desired_width(width))
                                .changed()
                            {
                                changed = true;
                            }
                        }
                    }
                    ConfigKind::UnaryOp => {
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let op = node.op_unary.get_or_insert(UnaryOp::Neg);
                        child.label("Operator");
                        egui::ComboBox::from_id_salt(("cfg_unary", node_id))
                            .selected_text(match *op {
                                UnaryOp::Neg => "Negate",
                                UnaryOp::Not => "Not",
                            })
                            .show_ui(&mut child, |ui| {
                                if ui.selectable_label(*op == UnaryOp::Neg, "Negate").clicked() {
                                    *op = UnaryOp::Neg;
                                    changed = true;
                                }
                                if ui.selectable_label(*op == UnaryOp::Not, "Not").clicked() {
                                    *op = UnaryOp::Not;
                                    changed = true;
                                }
                            });
                    }
                    ConfigKind::BinaryOp => {
                        let Some(node) = graph.nodes.get_mut(node_id) else { continue };
                        let op = node.op_binary.get_or_insert(BinOp::Add);
                        child.label("Operator");
                        egui::ComboBox::from_id_salt(("cfg_binary", node_id))
                            .selected_text(binop_name(*op))
                            .width(input_width(&child, zoom, 70.0))
                            .show_ui(&mut child, |ui| {
                                for candidate in [
                                    BinOp::Add,
                                    BinOp::Sub,
                                    BinOp::Mul,
                                    BinOp::Div,
                                    BinOp::Mod,
                                    BinOp::Eq,
                                    BinOp::Ne,
                                    BinOp::Lt,
                                    BinOp::Le,
                                    BinOp::Gt,
                                    BinOp::Ge,
                                    BinOp::And,
                                    BinOp::Or,
                                ] {
                                    if ui
                                        .selectable_label(*op == candidate, binop_name(candidate))
                                        .clicked()
                                    {
                                        *op = candidate;
                                        changed = true;
                                    }
                                }
                            });
                    }
                }
            }
            RowKind::Input { port, connected } => {
                let key = format!("{}:{}", node_id, port.id);
                let Some(node) = graph.nodes.get(node_id) else { continue };
                let default_expr = default_input_expr(node, &port.id, functions);
                let text = state
                    .buffers
                    .entry(key.clone())
                    .or_insert_with(|| crate::script::format::format_expr(&default_expr));
                let error = state.field_errors.contains_key(&key);
                child.add_space(12.0 * zoom);
                let label = if port.label.is_empty() {
                    port.id.clone()
                } else {
                    port.label.clone()
                };
                let choices = argument_choices(graph, node_id, &label).unwrap_or(&[]);
                let reserve = if choices.is_empty() { 110.0 } else { 170.0 };
                let width = input_width(&child, zoom, reserve);
                let mut picked: Option<String> = None;
                let custom = if label == "kind" && !choices.is_empty() {
                    api::custom_projectiles()
                } else {
                    Vec::new()
                };
                let row_result = child.add_enabled_ui(!*connected, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(&label);
                        let mut text_edit = egui::TextEdit::singleline(&mut *text)
                            .desired_width(width)
                            .font(egui::TextStyle::Monospace);
                        if error {
                            text_edit = text_edit.text_color(palette.error_text);
                        }
                        let response = ui.add(text_edit);
                        if !choices.is_empty() {
                            egui::ComboBox::from_id_salt(("spell_arg_pick", node_id, &port.id))
                                .selected_text("pick")
                                .width(52.0 * zoom)
                                .show_ui(ui, |ui| {
                                    let names = custom.iter().map(String::as_str);
                                    for choice in choices.iter().copied().chain(names) {
                                        if ui.selectable_label(false, choice).clicked() {
                                            picked = Some(choice.to_string());
                                        }
                                    }
                                });
                        }
                        response.changed()
                    })
                    .inner
                });
                let changed_now = row_result.inner;
                if *connected {
                    row_result.response.on_hover_text(
                        "Connected input; disconnect the link to edit the default value",
                    );
                }
                if let Some(choice) = picked {
                    let expr = Expr::Str {
                        value: choice.to_string(),
                    };
                    *text = crate::script::format::format_expr(&expr);
                    if let Some(node) = graph.nodes.get_mut(node_id) {
                        node.inputs.insert(port.id.clone(), expr);
                    }
                    if let Some(focused) = parent_ui.memory(|memory| memory.focused()) {
                        parent_ui.memory_mut(|memory| memory.surrender_focus(focused));
                    }
                    state.field_errors.remove(&key);
                    changed = true;
                } else if changed_now && !*connected {
                    match parse_expr_text(text) {
                        Ok(expr) => {
                            state.field_errors.remove(&key);
                            if let Some(node) = graph.nodes.get_mut(node_id) {
                                node.inputs.insert(port.id.clone(), expr);
                                changed = true;
                            }
                        }
                        Err(err) => {
                            state.field_errors.insert(key.clone(), err.to_string());
                        }
                    }
                }
            }
            RowKind::Output { port } => {
                child.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.add_space(12.0 * zoom);
                    let label = if port.label.is_empty() {
                        port.id.clone()
                    } else {
                        port.label.clone()
                    };
                    ui.label(label);
                });
            }
        }
    }
    changed
}

fn binop_name(op: BinOp) -> &'static str {
    match op {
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
    }
}

struct PaletteEntry {
    category: &'static str,
    label: String,
    node: GraphNode,
}

fn palette_entries(
    mode: EditorMode,
    functions: &BTreeMap<String, GraphFunctionDef>,
) -> Vec<PaletteEntry> {
    let mut out = Vec::new();
    if mode == EditorMode::Main {
        for event in ["cast", "tick", "hit", "expire"] {
            let Some(kind) = NodeKind::from_event_name(event) else {
                continue;
            };
            out.push(PaletteEntry {
                category: "Events",
                label: kind.title().to_string(),
                node: default_node_for_kind(kind),
            });
        }
    }
    for kind in [
        NodeKind::Call,
        NodeKind::Let,
        NodeKind::Set,
        NodeKind::Change,
        NodeKind::If,
        NodeKind::Repeat,
        NodeKind::While,
        NodeKind::ForEach,
        NodeKind::Wait,
        NodeKind::Break,
        NodeKind::Continue,
        NodeKind::Return,
    ] {
        out.push(PaletteEntry {
            category: "Flow",
            label: kind.title().to_string(),
            node: default_node_for_kind(kind),
        });
    }
    for kind in [
        NodeKind::ConstNumber,
        NodeKind::ConstBool,
        NodeKind::ConstString,
        NodeKind::Var,
        NodeKind::Unary,
        NodeKind::Binary,
        NodeKind::Ternary,
        NodeKind::Query,
        NodeKind::ValueCall,
    ] {
        out.push(PaletteEntry {
            category: "Values",
            label: kind.title().to_string(),
            node: default_node_for_kind(kind),
        });
    }
    for func in functions.values() {
        let mut call = default_node_for_kind(NodeKind::Call);
        call.call_kind = CallKind::Function;
        call.function = func.id.clone();
        out.push(PaletteEntry {
            category: "Custom Functions",
            label: format!("Call {}()", func.name),
            node: call,
        });
        let mut value = default_node_for_kind(NodeKind::ValueCall);
        value.call_kind = CallKind::Function;
        value.function = func.id.clone();
        out.push(PaletteEntry {
            category: "Custom Functions",
            label: format!("Value {}()", func.name),
            node: value,
        });
    }
    out
}

fn draw_add_menu(
    ctx: &egui::Context,
    graph: &mut NodeGraph,
    functions: &BTreeMap<String, GraphFunctionDef>,
    state: &mut SpellEditorState,
    mode: EditorMode,
    theme: &EditorVisuals,
) -> bool {
    let Some(menu) = state.add_menu.clone() else {
        return false;
    };
    let entries = palette_entries(mode, functions);
    let mut chosen: Option<GraphNode> = None;
    let mut close = false;
    let area = egui::Area::new(egui::Id::new("spell_add_menu"))
        .order(egui::Order::Foreground)
        .fixed_pos(egui::pos2(menu.screen_pos[0], menu.screen_pos[1]))
        .show(ctx, |ui| {
            ui.set_style(theme.style.clone());
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(300.0);
                ui.label(RichText::new("Add Node").strong());
                if let Some(m) = state.add_menu.as_mut() {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut m.search)
                            .hint_text("search nodes...")
                            .desired_width(280.0),
                    );
                    if !response.has_focus() {
                        response.request_focus();
                    }
                }
                let filter = state
                    .add_menu
                    .as_ref()
                    .map(|m| m.search.trim().to_lowercase())
                    .unwrap_or_default();
                egui::ScrollArea::vertical()
                    .id_salt("spell_add_menu_list")
                    .max_height(360.0)
                    .show(ui, |ui| {
                        let mut last_category = "";
                        for entry in &entries {
                            let hay = format!("{} {}", entry.category, entry.label).to_lowercase();
                            if !filter.is_empty() && !hay.contains(&filter) {
                                continue;
                            }
                            if entry.category != last_category {
                                last_category = entry.category;
                                ui.label(RichText::new(entry.category).strong());
                            }
                            if ui.button(format!("  {}", entry.label)).clicked() {
                                chosen = Some(entry.node.clone());
                            }
                        }
                    });
                if ui.button("Close").clicked() {
                    close = true;
                }
            });
        });
    if let Some(mut node) = chosen {
        node.pos = menu.world_pos;
        let id = graph.add_node(node);
        state.selected_nodes.clear();
        state.selected_links.clear();
        state.selected_nodes.insert(id);
        state.buffers.clear();
        state.field_errors.clear();
        state.add_menu = None;
        return true;
    }
    if close
        || (ctx.input(|i| i.pointer.primary_clicked())
            && ctx
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| !area.response.rect.contains(p)))
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
    {
        state.add_menu = None;
    }
    false
}

fn editor_columns(usable_width: f32, gap: f32) -> (f32, f32) {
    let usable = usable_width.max(120.0);
    let desired_sidebar = (usable * 0.30).clamp(170.0, 340.0);
    let max_sidebar = (usable - gap - 120.0).max(80.0);
    let sidebar_w = desired_sidebar.min(max_sidebar);
    let main_w = (usable - sidebar_w - gap).max(0.0);
    (main_w, sidebar_w)
}

fn show_reference_sidebar(ui: &mut Ui, state: &mut SpellEditorState) {
    let width = ui.available_width().max(120.0);
    ui.set_width(width);
    ui.set_max_width(width);
    ui.heading("Reference");
    ui.add(
        egui::TextEdit::singleline(&mut state.reference_search)
            .hint_text("search reference...")
            .desired_width((width - 8.0).max(80.0)),
    );
    ui.separator();
    egui::ScrollArea::vertical()
        .id_salt("spell_reference_scroll")
        .auto_shrink([false, false])
        .max_width(width)
        .show(ui, |ui| {
            ui.set_max_width((width - 14.0).max(80.0));
            // Node Editor help stays at the top of the reference list.
            ui.label(RichText::new("Node Editor").strong());
            for tip in [
                "Drag from an output or input socket to link.\nDrop on empty canvas to add a linked node.\nCancel an add prompt to restore a picked up link.",
                "Ctrl + drag: knife tool cuts links crossed by the line. A short Ctrl + click does not cut.",
                "Ctrl+Z undoes and Ctrl+Y or Ctrl+Shift+Z redoes graph edits. Undo steps are set in Settings -> Configure.",
                "Shift + right drag between nodes: quick connect.",
                "Middle mouse: pan. Wheel: zoom. Primary drag on empty canvas: box select.",
                "Shift + drag selects multiple nodes.\nShift+D duplicates.\nDelete removes selected items or links.\nRight click a link to delete it.\nHome frames all.",
                "Argument pickers fill known values such as kind and element. Connected inputs are locked until disconnected.",
            ] {
                ui.add(
                    egui::Label::new(RichText::new(tip).small())
                        .wrap_mode(egui::TextWrapMode::Wrap),
                );
            }
            ui.separator();
            let filter = state.reference_search.trim().to_lowercase();
            for category in api::CATEGORIES {
                let mut printed_category = false;
                for func in api::API.iter().filter(|f| f.category == *category) {
                    let hay = format!("{} {} {}", func.signature, func.doc, func.name).to_lowercase();
                    if !filter.is_empty() && !hay.contains(&filter) {
                        continue;
                    }
                    if !printed_category {
                        printed_category = true;
                        ui.label(RichText::new(*category).strong());
                    }
                    ui.add(
                        egui::Label::new(format!("  {}", func.signature))
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                    ui.add(
                        egui::Label::new(RichText::new(func.doc).small())
                            .wrap_mode(egui::TextWrapMode::Wrap),
                    );
                }
            }
        });
}

fn screen_to_world(pos: Pos2, canvas_min: Pos2, pan: [f32; 2], zoom: f32) -> [f32; 2] {
    let rel = (pos - canvas_min - Vec2::new(pan[0], pan[1])) / zoom;
    [rel.x, rel.y]
}

fn link_geoms(
    graph: &NodeGraph,
    geoms: &[NodeGeom],
    zoom: f32,
    visible: &HashSet<String>,
) -> Vec<(GraphLink, [Pos2; 4], PortKind)> {
    let mut out = Vec::new();
    for link in &graph.links {
        if !visible.contains(&link.from) || !visible.contains(&link.to) {
            continue;
        }
        let Some(from_socket) = socket_lookup(geoms, &link.from, &link.from_port, false) else {
            continue;
        };
        let Some(to_socket) = socket_lookup(geoms, &link.to, &link.to_port, true) else {
            continue;
        };
        let points = bezier_points(from_socket.screen, to_socket.screen, zoom);
        let kind = if from_socket.kind == to_socket.kind {
            from_socket.kind
        } else {
            from_socket.kind
        };
        let _ = &link;
        out.push((link.clone(), points, kind));
    }
    out
}

fn find_link_at(
    links: &[(GraphLink, [Pos2; 4], PortKind)],
    pointer: Pos2,
    zoom: f32,
) -> Option<GraphLink> {
    let distance = 6.0 * zoom;
    for (link, points, _) in links.iter().rev() {
        let samples = sample_bezier(*points);
        for pair in samples.windows(2) {
            if point_near_segment(pointer, pair[0], pair[1], distance) {
                return Some(link.clone());
            }
        }
    }
    None
}

fn cut_links_by_knife(
    graph: &mut NodeGraph,
    links: &[(GraphLink, [Pos2; 4], PortKind)],
    knife: &KnifeState,
) -> usize {
    let a = Pos2::new(knife.start[0], knife.start[1]);
    let b = Pos2::new(knife.current[0], knife.current[1]);
    let mut to_remove: HashSet<(String, String, String, String)> = HashSet::new();
    for (link, points, _) in links {
        let samples = sample_bezier(*points);
        if samples
            .windows(2)
            .any(|pair| segment_intersects(a, b, pair[0], pair[1]))
        {
            to_remove.insert(link_key(link));
        }
    }
    let count = to_remove.len();
    graph.links.retain(|l| !to_remove.contains(&link_key(l)));
    count
}

fn advance_knife_gesture(
    state: &mut Option<KnifeState>,
    pointer: Option<Pos2>,
    primary_down: bool,
    primary_released: bool,
    ctrl: bool,
) -> Option<KnifeState> {
    let knife = state.as_mut()?;
    if let Some(point) = pointer {
        knife.current = [point.x, point.y];
    }
    if !knife.active {
        let dx = knife.current[0] - knife.start[0];
        let dy = knife.current[1] - knife.start[1];
        if dx * dx + dy * dy > 6.0 * 6.0 {
            knife.active = true;
        } else if !ctrl {
            *state = None;
            return None;
        }
    }
    if primary_released || !primary_down {
        let finished = state.take();
        return finished.filter(|knife| knife.active);
    }
    None
}

fn select_toggle(set: &mut HashSet<String>, id: &str, additive: bool) {
    if additive {
        if !set.remove(id) {
            set.insert(id.to_string());
        }
    } else {
        set.clear();
        set.insert(id.to_string());
    }
}

#[allow(clippy::too_many_arguments)]
fn best_input_for_kind(
    node: &GraphNode,
    kind: PortKind,
    functions: &BTreeMap<String, GraphFunctionDef>,
) -> Option<PortDef> {
    let ports: Vec<PortDef> = input_ports(node, functions)
        .into_iter()
        .filter(|p| p.kind == kind)
        .collect();
    if kind == PortKind::Exec {
        ports
            .iter()
            .find(|p| p.id == "exec_in")
            .cloned()
            .or_else(|| ports.first().cloned())
    } else {
        ports.into_iter().next()
    }
}

fn best_output_for_kind(
    node: &GraphNode,
    kind: PortKind,
    function_params: &[String],
) -> Option<PortDef> {
    let ports: Vec<PortDef> = output_ports_for_function(node, function_params)
        .into_iter()
        .filter(|p| p.kind == kind)
        .collect();
    let preferred = match kind {
        PortKind::Exec => "exec_out",
        PortKind::Value => "out",
    };
    ports
        .iter()
        .find(|p| p.id == preferred)
        .cloned()
        .or_else(|| ports.into_iter().next())
}

fn anchor_kind(
    graph: &NodeGraph,
    anchor: &LinkAnchor,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
) -> Option<PortKind> {
    match anchor {
        LinkAnchor::Output { node, port } => graph
            .nodes
            .get(node)
            .and_then(|n| output_port(n, port, function_params))
            .map(|p| p.kind),
        LinkAnchor::Input { node, port } => graph
            .nodes
            .get(node)
            .and_then(|n| input_port(n, port, functions))
            .map(|p| p.kind),
    }
}

fn add_linked_node_at(
    graph: &mut NodeGraph,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
    anchor: &LinkAnchor,
    mut node: GraphNode,
    world_pos: [f32; 2],
) -> Result<(String, Option<String>), String> {
    let kind = anchor_kind(graph, anchor, functions, function_params)
        .ok_or_else(|| "Source port not found".to_string())?;
    let target_port = match anchor {
        LinkAnchor::Output { .. } => best_input_for_kind(&node, kind, functions).map(|p| p.id),
        LinkAnchor::Input { .. } => {
            best_output_for_kind(&node, kind, function_params).map(|p| p.id)
        }
    };
    node.pos = world_pos;
    let new_id = graph.add_node(node);
    if let Some(port_id) = target_port {
        let result = match anchor {
            LinkAnchor::Output { node: from, port } => {
                graph.connect(from, port, &new_id, &port_id, functions, function_params)
            }
            LinkAnchor::Input { node: to, port } => {
                graph.connect(&new_id, &port_id, to, port, functions, function_params)
            }
        };
        match result {
            Ok(()) => Ok((new_id, None)),
            Err(error) => {
                graph.remove_node(&new_id);
                Err(error)
            }
        }
    } else {
        Ok((
            new_id,
            Some("Added node without a compatible port".to_string()),
        ))
    }
}

fn cancel_link_prompt(graph: &mut NodeGraph, state: &mut SpellEditorState) -> bool {
    if let Some(prompt) = state.link_prompt.take() {
        if let Some(link) = prompt.detached {
            graph.remove_incoming(&link.to, &link.to_port);
            graph.links.push(link);
            return true;
        }
    }
    false
}

fn draw_link_prompt(
    ctx: &egui::Context,
    graph: &mut NodeGraph,
    functions: &BTreeMap<String, GraphFunctionDef>,
    function_params: &[String],
    state: &mut SpellEditorState,
    mode: EditorMode,
    theme: &EditorVisuals,
) -> bool {
    let Some(prompt) = state.link_prompt.clone() else {
        return false;
    };
    let Some(kind) = anchor_kind(graph, &prompt.anchor, functions, function_params) else {
        state.link_prompt = None;
        return false;
    };
    let entries: Vec<PaletteEntry> = palette_entries(mode, functions)
        .into_iter()
        .filter(|entry| match &prompt.anchor {
            LinkAnchor::Output { .. } => {
                best_input_for_kind(&entry.node, kind, functions).is_some()
            }
            LinkAnchor::Input { .. } => {
                best_output_for_kind(&entry.node, kind, function_params).is_some()
            }
        })
        .collect();
    let mut chosen: Option<GraphNode> = None;
    let mut cancel = false;
    let screen_rect = ctx.content_rect();
    let pos = egui::pos2(
        prompt
            .screen_pos[0]
            .min(screen_rect.right() - 330.0)
            .max(screen_rect.left() + 4.0),
        prompt
            .screen_pos[1]
            .min(screen_rect.bottom() - 360.0)
            .max(screen_rect.top() + 4.0),
    );
    let area = egui::Area::new(egui::Id::new("spell_link_prompt"))
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .constrain_to(screen_rect)
        .show(ctx, |ui| {
            ui.set_style(theme.style.clone());
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(300.0);
                ui.label(RichText::new("Add Linked Node").strong());
                let anchor_desc = match &prompt.anchor {
                    LinkAnchor::Output { node, port } => format!("From output {} / {}", node, port),
                    LinkAnchor::Input { node, port } => format!("To input {} / {}", node, port),
                };
                ui.small(anchor_desc);
                if let Some(p) = state.link_prompt.as_mut() {
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut p.search)
                            .hint_text("search nodes...")
                            .desired_width(280.0),
                    );
                    if !response.has_focus() {
                        response.request_focus();
                    }
                }
                let filter = state
                    .link_prompt
                    .as_ref()
                    .map(|p| p.search.trim().to_lowercase())
                    .unwrap_or_default();
                egui::ScrollArea::vertical()
                    .id_salt("spell_link_prompt_list")
                    .max_height(320.0)
                    .show(ui, |ui| {
                        let mut last_category = "";
                        for entry in &entries {
                            let hay = format!("{} {}", entry.category, entry.label).to_lowercase();
                            if !filter.is_empty() && !hay.contains(&filter) {
                                continue;
                            }
                            if entry.category != last_category {
                                last_category = entry.category;
                                ui.label(RichText::new(entry.category).strong());
                            }
                            if ui.button(format!("  {}", entry.label)).clicked() {
                                chosen = Some(entry.node.clone());
                            }
                        }
                    });
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if let Some(node) = chosen {
        if let Some(prompt) = state.link_prompt.take() {
            match add_linked_node_at(
                graph,
                functions,
                function_params,
                &prompt.anchor,
                node,
                prompt.world_pos,
            ) {
                Ok((new_id, warning)) => {
                    state.selected_nodes.clear();
                    state.selected_links.clear();
                    state.selected_nodes.insert(new_id);
                    state.buffers.clear();
                    state.field_errors.clear();
                    state.status = warning;
                    return true;
                }
                Err(error) => {
                    state.status = Some(error);
                    if let Some(link) = prompt.detached {
                        graph.remove_incoming(&link.to, &link.to_port);
                        graph.links.push(link);
                        return true;
                    }
                }
            }
        }
        return false;
    }
    if cancel
        || ctx.input(|i| i.key_pressed(egui::Key::Escape))
        || (ctx.input(|i| i.pointer.primary_clicked())
            && ctx
                .input(|i| i.pointer.hover_pos())
                .is_some_and(|p| !area.response.rect.contains(p)))
    {
        return cancel_link_prompt(graph, state);
    }
    false
}

fn show_canvas(
    ui: &mut Ui,
    script: &mut GraphScript,
    state: &mut SpellEditorState,
    modified_nodes: &HashSet<String>,
    modified_links: &HashSet<(String, String, String, String)>,
    theme: &EditorVisuals,
) -> bool {
    let mut changed = false;
    let palette = &theme.palette;
    let functions = script.functions.clone();
    let function_options = function_options(script);
    let context_key = match state.mode {
        EditorMode::Main => "main".to_string(),
        EditorMode::Functions => {
            format!("fn:{}", state.selected_function.clone().unwrap_or_default())
        }
    };
    let Some((graph, function_params)) = current_graph_mut(script, state) else {
        ui.label("No graph selected.");
        return false;
    };
    let zoom = state.zoom;

    let canvas_size = ui.available_size().max(Vec2::new(200.0, 200.0));
    let (canvas_rect, _canvas_resp) = ui.allocate_exact_size(canvas_size, Sense::hover());
    let painter = ui.painter_at(canvas_rect);
    let layer_id = ui.layer_id();
    let ctx = ui.ctx().clone();

    let pointer = ctx.input(|i| i.pointer.hover_pos());
    let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
    let primary_down = ctx.input(|i| i.pointer.primary_down());
    let primary_released = ctx.input(|i| i.pointer.primary_released());
    let secondary_pressed = ctx.input(|i| i.pointer.secondary_pressed());
    let secondary_down = ctx.input(|i| i.pointer.secondary_down());
    let secondary_released = ctx.input(|i| i.pointer.secondary_released());
    let middle_down = ctx.input(|i| i.pointer.middle_down());
    let modifiers = ctx.input(|i| i.modifiers);
    let ctrl = modifiers.ctrl || modifiers.command;
    let shift = modifiers.shift;
    let pointer_on_canvas = pointer.is_some_and(|p| {
        canvas_rect.contains(p)
            && ctx
                .layer_id_at(p)
                .is_some_and(|layer| layer == layer_id)
    });

    if pointer_on_canvas && let Some(p) = pointer {
        let world = screen_to_world(p, canvas_rect.min, state.pan, zoom);
        state.last_cursor_world = world;
    }
    state.last_canvas_center_world = screen_to_world(canvas_rect.center(), canvas_rect.min, state.pan, zoom);

    if ui.input(|i| !i.pointer.any_down()) {
        // keep states stable; no-op placeholder
    }

    // Keyboard shortcuts
    if !ctx.egui_wants_keyboard_input() {
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::Z)) {
            if shift {
                state.pending_redo = true;
            } else {
                state.pending_undo = true;
            }
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::Y)) {
            state.pending_redo = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
            let selected = state.selected_nodes.clone();
            if !selected.is_empty() {
                delete_nodes_in_graph(graph, &selected);
                state.selected_nodes.clear();
                state.buffers.clear();
                state.field_errors.clear();
                changed = true;
            }
            if !state.selected_links.is_empty() {
                graph.links.retain(|l| !state.selected_links.contains(&link_key(l)));
                state.selected_links.clear();
                changed = true;
            }
        }
        if ctx.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::D)) {
            let selected = state.selected_nodes.clone();
            if !selected.is_empty() {
                let mut new_sel = HashSet::new();
                duplicate_nodes_in_graph(graph, &selected, &mut new_sel);
                state.selected_nodes = new_sel;
                state.buffers.clear();
                state.field_errors.clear();
                changed = true;
            }
        }
        if ctx.input(|i| i.modifiers.shift && i.key_pressed(egui::Key::A)) {
            let screen_pos = pointer
                .map(|p| [p.x, p.y])
                .unwrap_or([canvas_rect.center().x, canvas_rect.center().y]);
            let world = pointer
                .map(|p| screen_to_world(p, canvas_rect.min, state.pan, zoom))
                .unwrap_or(state.last_canvas_center_world);
            state.add_menu = Some(AddMenuState {
                screen_pos,
                world_pos: world,
                search: String::new(),
            });
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Home)) {
            state.frame_all_requested = true;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if let Some(drag) = state.link_drag.take() {
                if let Some(link) = drag.detached {
                    graph.remove_incoming(&link.to, &link.to_port);
                    graph.links.push(link);
                    changed = true;
                }
            }
            state.knife = None;
            state.quick_connect = None;
            state.box_select = None;
            state.add_menu = None;
        }
    }

    if state.frame_all_requested {
        frame_all(graph, &functions, &function_params, canvas_rect, state);
        state.frame_all_requested = false;
    }

    // Wheel zoom and middle pan only when pointer is over the canvas layer (not popups/sidebar/toolbar)
    if pointer_on_canvas && let Some(p) = pointer {
        let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
        if scroll.abs() > 0.01 && state.add_menu.is_none() {
            let old_zoom = state.zoom;
            let new_zoom = (old_zoom * (1.0 + scroll * 0.0015)).clamp(0.3, 2.0);
            let world = screen_to_world(p, canvas_rect.min, state.pan, old_zoom);
            state.pan[0] = p.x - canvas_rect.min.x - world[0] * new_zoom;
            state.pan[1] = p.y - canvas_rect.min.y - world[1] * new_zoom;
            state.zoom = new_zoom;
        }
        if middle_down {
            let delta = ctx.input(|i| i.pointer.delta());
            state.pan[0] += delta.x;
            state.pan[1] += delta.y;
        }
    }
    let zoom = state.zoom;

    // Visible geometry
    let visible: HashSet<String> = graph.nodes.keys().cloned().collect();
    let mut geoms: Vec<NodeGeom> = Vec::new();
    for (id, node) in &graph.nodes {
        if !visible.contains(id) {
            continue;
        }
        geoms.push(build_node_geom(
            id,
            node,
            &functions,
            &function_params,
            graph,
            zoom,
            state.pan,
            canvas_rect.min,
        ));
    }
    let link_geoms_now = link_geoms(graph, &geoms, zoom, &visible);

    // Draw background and grid
    painter.rect_filled(canvas_rect, 0.0, palette.canvas_bg);
    let spacing = 50.0 * zoom;
    let origin_x = canvas_rect.left() + state.pan[0].rem_euclid(spacing);
    let origin_y = canvas_rect.top() + state.pan[1].rem_euclid(spacing);
    let grid_stroke = Stroke::new(1.0, palette.grid);
    let mut x = origin_x - spacing;
    let mut count = 0;
    while x < canvas_rect.right() && count < 200 {
        if x >= canvas_rect.left() {
            painter.line_segment(
                [Pos2::new(x, canvas_rect.top()), Pos2::new(x, canvas_rect.bottom())],
                grid_stroke,
            );
        }
        x += spacing;
        count += 1;
    }
    let mut y = origin_y - spacing;
    count = 0;
    while y < canvas_rect.bottom() && count < 200 {
        if y >= canvas_rect.top() {
            painter.line_segment(
                [Pos2::new(canvas_rect.left(), y), Pos2::new(canvas_rect.right(), y)],
                grid_stroke,
            );
        }
        y += spacing;
        count += 1;
    }

    // Precompute node under pointer / socket under pointer
    let node_under = pointer.and_then(|p| node_geom_at(&geoms, p).cloned());
    let socket_under = pointer.and_then(|p| socket_at(&geoms, p, zoom));

    // Start primary interactions (knife, quick connect, socket link drag, node select, link select, box select)
    let pointer_over_row = pointer.is_some_and(|p| {
        geoms
            .iter()
            .any(|geom| geom.rows.iter().any(|row| row.rect.contains(p)))
    });
    if pointer_on_canvas {
        if ctrl && primary_pressed {
            if !pointer_over_row
                && socket_under.is_none()
                && let Some(p) = pointer
            {
                state.knife = Some(KnifeState {
                    start: [p.x, p.y],
                    current: [p.x, p.y],
                    active: false,
                });
            }
        } else if shift && secondary_pressed {
            if let Some(node) = &node_under {
                if let Some(p) = pointer {
                    state.quick_connect = Some(QuickConnectState {
                        from_node: node.node_id.clone(),
                        cursor: [p.x, p.y],
                    });
                }
            }
        } else if secondary_pressed && !shift {
            if let Some(p) = pointer
                && let Some(link) = find_link_at(&link_geoms_now, p, zoom)
            {
                let key = link_key(&link);
                graph.links.retain(|l| link_key(l) != key);
                state.selected_links.remove(&key);
                changed = true;
                state.status = Some("Link deleted".to_string());
            }
        } else if primary_pressed && state.link_drag.is_none() && state.knife.is_none() {
            if let Some(socket) = &socket_under {
                if let Some(p) = pointer {
                    state.selected_nodes.clear();
                    state.selected_links.clear();
                    if socket.is_input {
                        if let Some(link) =
                            graph.incoming_link(&socket.node_id, &socket.port_id).cloned()
                        {
                            graph.remove_incoming(&link.to, &link.to_port);
                            state.link_drag = Some(LinkDragState {
                                anchor: LinkAnchor::Output {
                                    node: link.from.clone(),
                                    port: link.from_port.clone(),
                                },
                                cursor: [p.x, p.y],
                                start: [p.x, p.y],
                                moved: false,
                                detached: Some(link),
                            });
                            changed = true;
                        } else {
                            state.link_drag = Some(LinkDragState {
                                anchor: LinkAnchor::Input {
                                    node: socket.node_id.clone(),
                                    port: socket.port_id.clone(),
                                },
                                cursor: [p.x, p.y],
                                start: [p.x, p.y],
                                moved: false,
                                detached: None,
                            });
                        }
                    } else {
                        state.link_drag = Some(LinkDragState {
                            anchor: LinkAnchor::Output {
                                node: socket.node_id.clone(),
                                port: socket.port_id.clone(),
                            },
                            cursor: [p.x, p.y],
                            start: [p.x, p.y],
                            moved: false,
                            detached: None,
                        });
                    }
                }
            } else if let Some(node) = &node_under {
                let before = state.selected_nodes.clone();
                select_toggle(&mut state.selected_nodes, &node.node_id, shift);
                if !shift {
                    state.selected_links.clear();
                }
                if state.selected_nodes != before {
                    state.buffers.clear();
                    state.field_errors.clear();
                }
            } else if let Some(p) = pointer {
                let link_hit = find_link_at(&link_geoms_now, p, zoom);
                if let Some(link) = link_hit {
                    state.selected_links.clear();
                    state.selected_links.insert(link_key(&link));
                    state.selected_nodes.clear();
                } else {
                    if !shift {
                        state.selected_nodes.clear();
                        state.selected_links.clear();
                    }
                    state.box_select = Some(BoxSelectState {
                        start: [p.x, p.y],
                        current: [p.x, p.y],
                    });
                }
            }
        }
    }

    // Update active link drag
    let mut finished_link_drag: Option<LinkDragState> = None;
    if let Some(drag) = state.link_drag.as_mut() {
        if let Some(p) = pointer {
            drag.cursor = [p.x, p.y];
            let dx = p.x - drag.start[0];
            let dy = p.y - drag.start[1];
            if (dx * dx + dy * dy).sqrt() > 6.0 {
                drag.moved = true;
            }
        }
        if primary_released || !primary_down {
            finished_link_drag = state.link_drag.take();
        }
    }
    if let Some(drag) = finished_link_drag {
        let target_socket = pointer.and_then(|p| socket_at(&geoms, p, zoom));
        let mut handled = false;
        match (&drag.anchor, target_socket) {
            (LinkAnchor::Output { node, port }, Some(target)) => {
                handled = true;
                if target.is_input {
                    if let Err(error) = graph.connect(
                        node,
                        port,
                        &target.node_id,
                        &target.port_id,
                        &functions,
                        &function_params,
                    ) {
                        state.status = Some(error);
                        if let Some(link) = &drag.detached {
                            graph.remove_incoming(&link.to, &link.to_port);
                            graph.links.push(link.clone());
                            changed = true;
                        }
                    } else {
                        state.status = None;
                        changed = true;
                    }
                } else {
                    state.status = Some("Drop a link on an input socket".to_string());
                    if let Some(link) = &drag.detached {
                        graph.remove_incoming(&link.to, &link.to_port);
                        graph.links.push(link.clone());
                        changed = true;
                    }
                }
            }
            (LinkAnchor::Input { node, port }, Some(target)) => {
                handled = true;
                if !target.is_input {
                    if let Err(error) = graph.connect(
                        &target.node_id,
                        &target.port_id,
                        node,
                        port,
                        &functions,
                        &function_params,
                    ) {
                        state.status = Some(error);
                    } else {
                        state.status = None;
                        changed = true;
                    }
                } else {
                    state.status = Some("Drop a link on an output socket".to_string());
                }
            }
            (_, None) => {}
        }
        if !handled {
            if drag.moved {
                let cursor = pointer.unwrap_or(Pos2::new(drag.cursor[0], drag.cursor[1]));
                let world = screen_to_world(cursor, canvas_rect.min, state.pan, zoom);
                state.link_prompt = Some(LinkPromptState {
                    anchor: drag.anchor,
                    detached: drag.detached,
                    screen_pos: [cursor.x, cursor.y],
                    world_pos: world,
                    search: String::new(),
                });
                state.status = None;
            } else if let Some(link) = drag.detached {
                graph.remove_incoming(&link.to, &link.to_port);
                graph.links.push(link);
                changed = true;
            }
        }
    }

    // Update knife
    if let Some(knife) = advance_knife_gesture(
        &mut state.knife,
        pointer,
        primary_down,
        primary_released,
        ctrl,
    ) {
        let cut = cut_links_by_knife(graph, &link_geoms_now, &knife);
        if cut > 0 {
            changed = true;
            state
                .selected_links
                .retain(|k| graph.links.iter().any(|l| &link_key(l) == k));
            state.status = Some(format!(
                "Cut {} link{}",
                cut,
                if cut == 1 { "" } else { "s" }
            ));
        }
    }

    // Update quick connect
    let mut finish_quick = false;
    if let Some(qc) = state.quick_connect.as_mut() {
        if let Some(p) = pointer {
            qc.cursor = [p.x, p.y];
        }
        if secondary_released || !secondary_down {
            finish_quick = true;
        }
    }
    if finish_quick {
        if let Some(qc) = state.quick_connect.take() {
            let target_node = pointer.and_then(|p| node_geom_at(&geoms, p)).cloned();
            if let Some(target) = target_node
                && target.node_id != qc.from_node
                && let Some(source) = graph.nodes.get(&qc.from_node).cloned()
            {
                let source_outputs = output_ports_for_function(&source, &function_params);
                let preferred = source_outputs
                    .iter()
                    .find(|p| p.id == "exec_out")
                    .or_else(|| source_outputs.iter().find(|p| p.kind == PortKind::Exec))
                    .or_else(|| source_outputs.iter().find(|p| p.kind == PortKind::Value));
                if let Some(source_port) = preferred {
                    let target_inputs: Vec<SocketGeom> = target
                        .sockets
                        .iter()
                        .filter(|s| s.is_input && s.kind == source_port.kind)
                        .cloned()
                        .collect();
                    let chosen = if source_port.kind == PortKind::Exec {
                        target_inputs
                            .iter()
                            .find(|s| s.port_id == "exec_in")
                            .cloned()
                    } else {
                        let cursor_pos = pointer.unwrap_or(target.rect.center());
                        target_inputs
                            .into_iter()
                            .min_by(|a, b| {
                                let da = (a.screen.y - cursor_pos.y).abs();
                                let db = (b.screen.y - cursor_pos.y).abs();
                                da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                            })
                    };
                    if let Some(input) = chosen {
                        if let Err(error) = graph.connect(
                            &qc.from_node,
                            &source_port.id,
                            &target.node_id,
                            &input.port_id,
                            &functions,
                            &function_params,
                        ) {
                            state.status = Some(error);
                        } else {
                            state.status = None;
                            changed = true;
                        }
                    } else {
                        let target_title = graph
                            .nodes
                            .get(&target.node_id)
                            .map(|n| node_title(n, &functions))
                            .unwrap_or_else(|| target.node_id.clone());
                        state.status = Some(format!("No matching input on {}", target_title));
                    }
                }
            }
        }
    }

    // Update box select
    let mut finish_box = false;
    if let Some(rect_state) = state.box_select.as_mut() {
        if let Some(p) = pointer {
            rect_state.current = [p.x, p.y];
        }
        if primary_released || !primary_down {
            finish_box = true;
        }
    }
    if finish_box {
        if let Some(rect_state) = state.box_select.take() {
            let min = Pos2::new(
                rect_state.start[0].min(rect_state.current[0]),
                rect_state.start[1].min(rect_state.current[1]),
            );
            let max = Pos2::new(
                rect_state.start[0].max(rect_state.current[0]),
                rect_state.start[1].max(rect_state.current[1]),
            );
            if (max.x - min.x) > 4.0 || (max.y - min.y) > 4.0 {
                let selection_rect = Rect::from_min_max(min, max);
                if !shift {
                    state.selected_nodes.clear();
                }
                for geom in &geoms {
                    if selection_rect.intersects(geom.rect) {
                        state.selected_nodes.insert(geom.node_id.clone());
                    }
                }
                state.buffers.clear();
                state.field_errors.clear();
            }
        }
    }

    // Draw links
    for (link, points, kind) in &link_geoms_now {
        let key = link_key(link);
        let selected = state.selected_links.contains(&key);
        let modified = modified_links.contains(&key) && state.highlight_modified;
        let base_color = match kind {
            PortKind::Exec => palette.exec_link,
            PortKind::Value => palette.value_link,
        };
        let color = if selected {
            palette.selected
        } else if modified {
            palette.modified
        } else {
            base_color
        };
        let width = if selected { 3.0 } else if modified { 2.6 } else { 2.0 } * zoom;
        painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
            *points,
            false,
            Color32::TRANSPARENT,
            Stroke::new(width, color),
        ));
    }

    // Draw temp link / quick connect / knife / box select overlays under nodes
    if let Some(drag) = &state.link_drag {
        let cursor = Pos2::new(drag.cursor[0], drag.cursor[1]);
        let from_pt = match &drag.anchor {
            LinkAnchor::Output { node, port } => {
                socket_lookup(&geoms, node, port, false).map(|s| s.screen)
            }
            LinkAnchor::Input { node, port } => {
                socket_lookup(&geoms, node, port, true).map(|s| s.screen)
            }
        };
        if let Some(from) = from_pt {
            let (p0, p1) = match &drag.anchor {
                LinkAnchor::Output { .. } => (from, cursor),
                LinkAnchor::Input { .. } => (cursor, from),
            };
            let points = bezier_points(p0, p1, zoom);
            painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                points,
                false,
                Color32::TRANSPARENT,
                Stroke::new(2.5 * zoom, palette.temp_link),
            ));
            painter.circle_filled(cursor, 4.0 * zoom, palette.temp_link);
        }
    }
    if let Some(qc) = &state.quick_connect {
        if let Some(from_node) = graph.nodes.get(&qc.from_node) {
            let outs = output_ports_for_function(from_node, &function_params);
            let preferred = outs
                .iter()
                .find(|p| p.id == "exec_out")
                .or_else(|| outs.iter().find(|p| p.kind == PortKind::Exec))
                .or_else(|| outs.iter().find(|p| p.kind == PortKind::Value));
            if let Some(out) = preferred
                && let Some(socket) = socket_lookup(&geoms, &qc.from_node, &out.id, false)
            {
                let cursor = Pos2::new(qc.cursor[0], qc.cursor[1]);
                let points = bezier_points(socket.screen, cursor, zoom);
                painter.add(egui::epaint::CubicBezierShape::from_points_stroke(
                    points,
                    false,
                    Color32::TRANSPARENT,
                    Stroke::new(2.5 * zoom, palette.quick_connect),
                ));
                painter.circle_filled(cursor, 4.0 * zoom, palette.quick_connect);
            }
        }
    }
    if let Some(knife) = &state.knife
        && knife.active
    {
        painter.line_segment(
            [
                Pos2::new(knife.start[0], knife.start[1]),
                Pos2::new(knife.current[0], knife.current[1]),
            ],
            Stroke::new(2.5 * zoom, palette.knife),
        );
    }
    if let Some(rect_state) = &state.box_select {
        let rect = Rect::from_two_pos(
            Pos2::new(rect_state.start[0], rect_state.start[1]),
            Pos2::new(rect_state.current[0], rect_state.current[1]),
        );
        painter.rect_filled(rect, 0.0, palette.box_fill);
        painter.rect_stroke(
            rect,
            0.0,
            Stroke::new(1.5 * zoom, palette.box_stroke),
            egui::StrokeKind::Inside,
        );
    }

    let disable_widgets = state.knife.as_ref().is_some_and(|knife| knife.active)
        || state.link_drag.is_some()
        || state.box_select.is_some()
        || state.quick_connect.is_some()
        || (shift && secondary_down);
    let scaled_ui_style = std::sync::Arc::new(scaled_style(ui.style().as_ref(), zoom));

    // Draw and interact with nodes
    let mut dragged_nodes: Option<Vec2> = None;
    for geom in &geoms {
        let Some(node) = graph.nodes.get(&geom.node_id) else {
            continue;
        };
        let selected = state.selected_nodes.contains(&geom.node_id);
        let modified = modified_nodes.contains(&geom.node_id) && state.highlight_modified;
        painter.rect_filled(geom.rect, 7.0 * zoom, palette.node_body);
        painter.rect_filled(geom.header_rect, 7.0 * zoom, node_color(node.kind, palette));
        let border_color = if selected {
            palette.selected
        } else if modified {
            palette.modified
        } else {
            palette.node_border
        };
        painter.rect_stroke(
            geom.rect,
            7.0 * zoom,
            Stroke::new(
                if selected { 2.0 } else { 1.0 } * zoom,
                border_color,
            ),
            egui::StrokeKind::Inside,
        );
        painter.text(
            geom.header_rect.min + Vec2::new(10.0 * zoom, NODE_HEADER * 0.5 * zoom),
            Align2::LEFT_CENTER,
            node_title(node, &functions),
            FontId::proportional(13.0 * zoom),
            palette.header_text,
        );
        for socket in &geom.sockets {
            let color = port_color(socket.kind, palette);
            let connected_input = socket.is_input
                && graph.incoming_link(&socket.node_id, &socket.port_id).is_some();
            painter.circle(
                socket.screen,
                SOCKET_RADIUS * zoom,
                if connected_input {
                    color
                } else {
                    palette.socket_empty
                },
                Stroke::new(1.8 * zoom, color),
            );
        }

        let header_resp = ui.interact(
            geom.header_rect,
            ui.id().with(("spell_header", &context_key, &geom.node_id)),
            Sense::click_and_drag(),
        );
        if !disable_widgets && header_resp.dragged_by(egui::PointerButton::Primary) {
            let delta = header_resp.drag_delta();
            if delta != Vec2::ZERO {
                dragged_nodes = Some(delta);
            }
        }
        let cursor = if header_resp.dragged() {
            egui::CursorIcon::Grabbing
        } else if header_resp.hovered() {
            egui::CursorIcon::Grab
        } else {
            egui::CursorIcon::Default
        };
        header_resp.on_hover_cursor(cursor);

        if !geom.rows.is_empty() {
            let row_changed = show_inline_rows(
                ui,
                graph,
                &geom.node_id,
                &geom.rows,
                &functions,
                &function_params,
                &function_options,
                palette,
                state,
                zoom,
                disable_widgets,
            );
            if row_changed {
                changed = true;
            }
        }
    }
    if let Some(delta) = dragged_nodes {
        let selected: Vec<String> = state.selected_nodes.iter().cloned().collect();
        for id in selected {
            if let Some(node) = graph.nodes.get_mut(&id) {
                node.pos[0] += delta.x / zoom;
                node.pos[1] += delta.y / zoom;
            }
        }
        changed = true;
    }

    // Draw add node and link prompt menus
    let mode = state.mode;
    if draw_add_menu(&ctx, graph, &functions, state, mode, theme) {
        changed = true;
    }
    if draw_link_prompt(&ctx, graph, &functions, &function_params, state, mode, theme) {
        changed = true;
    }

    let _ = scaled_ui_style;
    changed
}

fn buffered_edit(
    ui: &mut Ui,
    state: &mut SpellEditorState,
    key: &str,
    initial: &str,
    width: f32,
    error: bool,
) -> bool {
    let mut text = state
        .buffers
        .remove(key)
        .unwrap_or_else(|| initial.to_string());
    let mut response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(width));
    if error {
        response = response.on_hover_text("Invalid value");
    }
    let changed = response.changed();
    state.buffers.insert(key.to_string(), text);
    changed
}

fn format_graph_dry_run(script: &GraphScript, event: &str) -> Vec<String> {
    let mut lines = Vec::new();
    match dry_run_graph(script, event, &EvalLimits::default()) {
        Ok(result) => {
            for action in result.actions {
                let args = action
                    .args
                    .iter()
                    .map(|v| match v {
                        Value::Str(s) => format!("\"{}\"", s),
                        other => other.to_string(),
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(format!("{}({})", action.name, args));
            }
            for item in result.trace {
                lines.push(format!("trace: {}", item));
            }
        }
        Err(error) => lines.push(format!("error: {}", error)),
    }
    lines
}

fn remove_function_references(script: &mut GraphScript, function_id: &str) {
    let ids_main: Vec<String> = script
        .graph
        .nodes
        .iter()
        .filter(|(_, n)| {
            (n.kind == NodeKind::Call
                && n.call_kind == CallKind::Function
                && n.function == function_id)
                || (n.kind == NodeKind::ValueCall && n.function == function_id)
        })
        .map(|(id, _)| id.clone())
        .collect();
    for id in ids_main {
        script.graph.remove_node(&id);
    }
    for func in script.functions.values_mut() {
        let ids: Vec<String> = func
            .graph
            .nodes
            .iter()
            .filter(|(_, n)| {
                (n.kind == NodeKind::Call
                    && n.call_kind == CallKind::Function
                    && n.function == function_id)
                    || (n.kind == NodeKind::ValueCall && n.function == function_id)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            func.graph.remove_node(&id);
        }
    }
}

fn overlay_ui(
    ui: &mut Ui,
    script: &mut GraphScript,
    state: &mut SpellEditorState,
    spell_name: &str,
    theme: &EditorVisuals,
) -> (bool, bool) {
    let mut changed = false;
    let mut close = false;
    let palette = &theme.palette;

    // Mode tabs row
    ui.horizontal(|ui| {
        if ui.button("Back").clicked() {
            close = true;
        }
        ui.separator();
        ui.heading(format!("Spell script: {}", spell_name));
        ui.separator();
        let old_mode = state.mode;
        ui.selectable_value(&mut state.mode, EditorMode::Main, "Node Editor");
        ui.selectable_value(&mut state.mode, EditorMode::Functions, "Custom Functions");
        if state.mode != old_mode {
            clear_edit_state(state);
            state.status = None;
        }
    });
    ui.separator();

    // Custom Functions management row
    let mut pending_param_cleanup: Option<(String, usize)> = None;
    if state.mode == EditorMode::Functions {
        let mut options = function_options(script);
        options.sort_by(|a, b| a.1.cmp(&b.1));
        if state
            .selected_function
            .as_ref()
            .is_none_or(|id| !script.functions.contains_key(id))
        {
            state.selected_function = options.first().map(|(id, _)| id.clone());
            clear_edit_state(state);
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Function:");
            let current_name = state
                .selected_function
                .as_ref()
                .and_then(|id| script.functions.get(id))
                .map(|f| f.name.clone())
                .unwrap_or_else(|| "- none -".to_string());
            let mut chosen: Option<String> = None;
            egui::ComboBox::from_id_salt("spell_function_select")
                .selected_text(current_name)
                .width(160.0)
                .show_ui(ui, |ui| {
                    for (id, name) in &options {
                        if ui
                            .selectable_label(
                                state.selected_function.as_deref() == Some(id.as_str()),
                                name,
                            )
                            .clicked()
                        {
                            chosen = Some(id.clone());
                        }
                    }
                });
            if let Some(id) = chosen {
                state.selected_function = Some(id);
                clear_edit_state(state);
            }
            if ui.button("New Function").clicked() {
                let mut n = 1usize;
                let id = loop {
                    let candidate = format!("fn{}", n);
                    if !script.functions.contains_key(&candidate) {
                        break candidate;
                    }
                    n += 1;
                };
                let mut n2 = 1usize;
                let name = loop {
                    let candidate = format!("function{}", n2);
                    if script.function_by_name(&candidate).is_none() {
                        break candidate;
                    }
                    n2 += 1;
                };
                script.functions.insert(
                    id.clone(),
                    GraphFunctionDef {
                        id: id.clone(),
                        name,
                        params: Vec::new(),
                        graph: new_function_graph([40.0, 40.0]),
                    },
                );
                state.selected_function = Some(id.clone());
                clear_edit_state(state);
                state.status = Some("Created function".to_string());
                changed = true;
            }
            if let Some(fid) = state.selected_function.clone() {
                if ui.button("Delete Function").clicked() {
                    script.functions.remove(&fid);
                    remove_function_references(script, &fid);
                    let next = function_options(script)
                        .into_iter()
                        .min_by(|a, b| a.1.cmp(&b.1))
                        .map(|(id, _)| id);
                    state.selected_function = next;
                    clear_edit_state(state);
                    state.status = Some("Deleted function and its call nodes".to_string());
                    changed = true;
                } else {
                    let (old_name, old_params) = script
                        .functions
                        .get(&fid)
                        .map(|f| (f.name.clone(), f.params.clone()))
                        .unwrap_or_default();
                    ui.separator();
                    ui.label("Name:");
                    let name_key = format!("func:{}:name", fid);
                    let name_error = state.field_errors.contains_key(&name_key);
                    let name_changed = buffered_edit(
                        ui,
                        state,
                        &name_key,
                        &old_name,
                        130.0,
                        name_error,
                    );
                    let new_name = state
                        .buffers
                        .get(&name_key)
                        .cloned()
                        .unwrap_or_else(|| old_name.clone());
                    if name_changed {
                        if new_name.trim().is_empty() {
                            state
                                .field_errors
                                .insert(name_key.clone(), "Function name is empty".to_string());
                        } else {
                            state.field_errors.remove(&name_key);
                            if let Some(func) = script.functions.get_mut(&fid) {
                                func.name = new_name.trim().to_string();
                                changed = true;
                            }
                        }
                    }
                    ui.separator();
                    ui.label("Params:");
                    let mut params = old_params.clone();
                    let mut remove_index: Option<usize> = None;
                    let mut add_param = false;
                    for (index, param) in old_params.iter().enumerate() {
                        let key = format!("func:{}:param{}", fid, index);
                        let error = state.field_errors.contains_key(&key);
                        let width = 80.0;
                        if buffered_edit(ui, state, &key, param, width, error) {
                            let text = state.buffers.get(&key).cloned().unwrap_or_default();
                            let trimmed = text.trim();
                            let duplicate = old_params
                                .iter()
                                .enumerate()
                                .any(|(other_i, other)| other_i != index && other == trimmed);
                            if crate::script::parser::is_ident(trimmed) && !duplicate {
                                state.field_errors.remove(&key);
                                if index < params.len() {
                                    params[index] = trimmed.to_string();
                                }
                            } else {
                                state.field_errors.insert(
                                    key.clone(),
                                    format!("Invalid parameter '{}'", trimmed),
                                );
                            }
                        }
                        if ui.small_button("x").clicked() {
                            remove_index = Some(index);
                        }
                    }
                    if ui.button("+ Param").clicked() {
                        let mut n = params.len() + 1;
                        let new_param = loop {
                            let candidate = format!("param{}", n);
                            if !params.iter().any(|p| p == &candidate) {
                                break candidate;
                            }
                            n += 1;
                        };
                        params.push(new_param);
                        add_param = true;
                    }
                    if let Some(index) = remove_index {
                        if index < params.len() {
                            params.remove(index);
                        }
                        for i in index..old_params.len() {
                            state.buffers.remove(&format!("func:{}:param{}", fid, i));
                            state.field_errors.remove(&format!("func:{}:param{}", fid, i));
                        }
                        pending_param_cleanup = Some((fid.clone(), params.len()));
                    }
                    if params != old_params {
                        if let Some(func) = script.functions.get_mut(&fid) {
                            func.params = params;
                        }
                        changed = true;
                    }
                    let _ = add_param;
                }
            }
        });
        if let Some((fid, keep)) = pending_param_cleanup.take() {
            cleanup_function_param_links(script, &fid, keep);
            state.buffers.retain(|k, _| !k.starts_with(&format!("func:{}:param", fid)));
            state.field_errors.retain(|k, _| !k.starts_with(&format!("func:{}:param", fid)));
            changed = true;
        }
        ui.separator();
    }

    // Main node actions toolbar
    let mut action_add = false;
    let mut action_duplicate = false;
    let mut action_delete = false;
    let mut action_revert_script = false;
    let mut action_revert_node = false;
    let mut action_dry_run = false;
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(state.history.can_undo(), egui::Button::new("Undo"))
            .on_hover_text("Undo (Ctrl+Z)")
            .clicked()
        {
            state.pending_undo = true;
        }
        if ui
            .add_enabled(state.history.can_redo(), egui::Button::new("Redo"))
            .on_hover_text("Redo (Ctrl+Y or Ctrl+Shift+Z)")
            .clicked()
        {
            state.pending_redo = true;
        }
        ui.separator();
        if ui.button("Add Node").clicked() {
            action_add = true;
        }
        if ui.button("Duplicate").clicked() {
            action_duplicate = true;
        }
        if ui.button("Delete").clicked() {
            action_delete = true;
        }
        if ui.button("Revert Node").clicked() {
            action_revert_node = true;
        }
        if ui.button("Revert Script").clicked() {
            action_revert_script = true;
        }
        if ui.button("Frame All").clicked() {
            state.frame_all_requested = true;
        }
        ui.separator();
        ui.label("Dry run:");
        egui::ComboBox::from_id_salt("spell_dry_event")
            .selected_text(&state.dry_event)
            .width(70.0)
            .show_ui(ui, |ui| {
                for event in ["cast", "tick", "hit", "expire"] {
                    ui.selectable_value(&mut state.dry_event, event.to_string(), event);
                }
            });
        if ui.button("Run").clicked() {
            action_dry_run = true;
        }
        if let Some(status) = &state.status {
            ui.separator();
            ui.label(RichText::new(status).color(palette.status));
        }
    });
    if action_add {
        let pointer_pos = ui.ctx().input(|i| i.pointer.hover_pos());
        let screen_pos = pointer_pos
            .map(|p| [p.x.min(ui.ctx().content_rect().right() - 330.0), p.y])
            .unwrap_or([200.0, 160.0]);
        let world_pos = state.last_cursor_world;
        state.add_menu = Some(AddMenuState {
            screen_pos,
            world_pos,
            search: String::new(),
        });
    }
    if action_revert_script {
        if let Some(snapshot) = state.snapshot.clone() {
            *script = snapshot;
            clear_edit_state(state);
            if let Some(fid) = &state.selected_function
                && !script.functions.contains_key(fid)
            {
                state.selected_function = function_options(script)
                    .into_iter()
                    .min_by(|a, b| a.1.cmp(&b.1))
                    .map(|(id, _)| id);
            }
            state.status = Some("Reverted script".to_string());
            changed = true;
        }
    }
    if action_dry_run {
        state.dry_log = format_graph_dry_run(script, &state.dry_event);
    }

    // Graph-based actions
    let functions_snapshot = script.functions.clone();
    let snapshot_graph = current_snapshot_graph(state.snapshot.as_ref(), state).cloned();
    if action_delete || action_duplicate || action_revert_node {
        if let Some((graph, function_params)) = current_graph_mut(script, state) {
            if action_delete {
                let selected = state.selected_nodes.clone();
                delete_nodes_in_graph(graph, &selected);
                if !state.selected_links.is_empty() {
                    graph
                        .links
                        .retain(|l| !state.selected_links.contains(&link_key(l)));
                }
                state.selected_nodes.clear();
                state.selected_links.clear();
                state.buffers.clear();
                state.field_errors.clear();
                prune_invalid_links(graph, &functions_snapshot, &function_params);
                changed = true;
            }
            if action_duplicate && !state.selected_nodes.is_empty() {
                let selected = state.selected_nodes.clone();
                let mut new_selected = HashSet::new();
                duplicate_nodes_in_graph(graph, &selected, &mut new_selected);
                state.selected_nodes = new_selected;
                state.buffers.clear();
                state.field_errors.clear();
                changed = true;
            }
            if action_revert_node && !state.selected_nodes.is_empty() {
                if let Some(snap_graph) = &snapshot_graph {
                    let selected: Vec<String> = state.selected_nodes.iter().cloned().collect();
                    for id in selected {
                        if let Some(old) = snap_graph.nodes.get(&id) {
                            if let Some(node) = graph.nodes.get_mut(&id) {
                                let pos = node.pos;
                                let mut replacement = old.clone();
                                replacement.pos = pos;
                                *node = replacement;
                            }
                        } else {
                            graph.remove_node(&id);
                        }
                    }
                    prune_invalid_links(graph, &functions_snapshot, &function_params);
                    state.buffers.clear();
                    state.field_errors.clear();
                    state.status = Some("Reverted selected node(s)".to_string());
                    changed = true;
                }
            }
        }
    }

    let validation = validate_graph_script(script);
    let mut error_lines: Vec<String> = validation.iter().map(|e| e.message.clone()).collect();
    error_lines.extend(state.field_errors.values().cloned());
    error_lines.extend(state.asset_warnings.iter().cloned());
    let modified = {
        let snapshot_graph = current_snapshot_graph(state.snapshot.as_ref(), state);
        if let Some((graph, _)) = current_graph(script, state) {
            modified_sets(graph, snapshot_graph)
        } else {
            (HashSet::new(), HashSet::new())
        }
    };

    let area_rect = ui.available_rect_before_wrap();
    let errors_h = if error_lines.is_empty() {
        0.0
    } else {
        (error_lines.len().min(4) as f32 * 17.0 + 34.0).min(105.0)
    };
    let dry_h = if state.dry_log.is_empty() { 0.0 } else { 145.0 };
    let bottom_h = if errors_h + dry_h > 0.0 {
        errors_h + dry_h + 8.0
    } else {
        0.0
    };
    let content_h = (area_rect.height() - bottom_h).max(160.0);
    let gap = 10.0;
    let (main_w, sidebar_w) = editor_columns(area_rect.width(), gap);
    let main_rect = Rect::from_min_size(area_rect.min, Vec2::new(main_w, content_h));
    let mut main_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("spell_editor_main_col")
            .max_rect(main_rect)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    main_ui.set_clip_rect(main_rect.intersect(ui.clip_rect()));
    let canvas_changed = show_canvas(
        &mut main_ui,
        script,
        state,
        &modified.0,
        &modified.1,
        theme,
    );
    if canvas_changed {
        changed = true;
    }
    let sidebar_rect = Rect::from_min_size(
        Pos2::new(area_rect.left() + main_w + gap, area_rect.top()),
        Vec2::new(sidebar_w, content_h),
    );
    ui.painter().line_segment(
        [
            Pos2::new(
                area_rect.left() + main_w + gap * 0.5,
                area_rect.top(),
            ),
            Pos2::new(
                area_rect.left() + main_w + gap * 0.5,
                area_rect.top() + content_h,
            ),
        ],
        Stroke::new(1.0, palette.separator),
    );
    let mut sidebar_ui = ui.new_child(
        UiBuilder::new()
            .id_salt("spell_editor_sidebar_col")
            .max_rect(sidebar_rect)
            .layout(Layout::top_down(egui::Align::Min)),
    );
    sidebar_ui.set_clip_rect(sidebar_rect.intersect(ui.clip_rect()));
    show_reference_sidebar(&mut sidebar_ui, state);
    ui.advance_cursor_after_rect(Rect::from_min_size(
        area_rect.min,
        Vec2::new(area_rect.width(), content_h),
    ));

    if !error_lines.is_empty() {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!("Validation ({} issue(s))", error_lines.len()))
                    .color(palette.validation_title),
            );
        });
        egui::ScrollArea::vertical()
            .id_salt("spell_validation_panel")
            .max_height(errors_h - 24.0)
            .show(ui, |ui| {
                for line in error_lines.iter().take(30) {
                    ui.colored_label(palette.validation_line, line);
                }
            });
    }
    if !state.dry_log.is_empty() {
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new("Dry run").strong());
            if ui.small_button("Clear").clicked() {
                state.dry_log.clear();
            }
        });
        egui::ScrollArea::vertical()
            .id_salt("spell_dry_run_panel")
            .max_height(dry_h - 28.0)
            .show(ui, |ui| {
                for line in &state.dry_log {
                    ui.monospace(line);
                }
            });
    }

    (changed, close)
}

fn current_history_signature(ctx: &egui::Context) -> HistorySignature {
    let pointer_down = ctx.input(|i| i.pointer.any_down());
    let focused = if pointer_down {
        0
    } else {
        ctx.memory(|memory| {
            memory.focused().map_or(0, |id| {
                let mut hasher = DefaultHasher::new();
                id.hash(&mut hasher);
                hasher.finish()
            })
        })
    };
    HistorySignature {
        continuous: pointer_down || focused != 0,
        pointer_down,
        focused,
    }
}

pub fn show_overlay(app: &mut ResalinatedApp, ctx: &egui::Context) {
    if !app.spell_editor.open {
        return;
    }
    // The Projectiles tab binds a custom projectile's script, the Spells tab the selected spell's.
    let projectile = (app.active_tab == crate::tabs::Tab::Projectiles)
        .then(|| app.projectile_rules.editing_script.clone())
        .flatten();
    let is_projectile = projectile.is_some();
    let Some(spell_name) = projectile.or_else(|| app.spells_ui.selected.clone()) else {
        app.spell_editor.open = false;
        return;
    };
    let script_id = if is_projectile {
        app.projectile_rules
            .file
            .custom
            .get(&spell_name)
            .map(|d| d.script_id.clone())
    } else {
        app.spell_defs
            .spells
            .get(&spell_name)
            .map(|d| d.script_id.clone())
    }
    .unwrap_or_default();
    if script_id.is_empty() {
        app.spell_editor.open = false;
        return;
    }
    let Some(mut script) = app.spell_scripts.scripts.get(&script_id).cloned() else {
        app.spells_ui.status = Some(format!("Script '{}' not found", script_id));
        app.spell_editor.open = false;
        return;
    };
    if app.spell_editor.snapshot_for.as_deref() != Some(script_id.as_str())
        || app.spell_editor.snapshot.is_none()
    {
        app.spell_editor.snapshot = Some(script.clone());
        app.spell_editor.snapshot_for = Some(script_id.clone());
        clear_edit_state(&mut app.spell_editor);
        app.spell_editor.history.reset();
        app.spell_editor.pan = [40.0, 30.0];
        app.spell_editor.zoom = 1.0;
        app.spell_editor.dry_log.clear();
        app.spell_editor.status = None;
    }
    app.spell_editor.asset_warnings =
        crate::script::graph_validate::asset_reference_warnings(&script, &app.spell_assets);
    app.spell_editor
        .history
        .set_limit(app.config.spell_editor_history_limit);
    let editor_theme = editor_visuals(&ctx.global_style(), app.config.node_editor_theme.as_ref());

    let screen = ctx.content_rect();
    let mut changed = false;
    let mut close = false;
    let editor = &mut app.spell_editor;
    let before_script = script.clone();
    let history_signature = current_history_signature(ctx);
    if !history_signature.continuous {
        editor.history.break_coalesce();
    }
    let history_time = ctx.input(|i| i.time);
    egui::Area::new(egui::Id::new("spell_editor_overlay"))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .constrain_to(screen)
        .show(ctx, |ui| {
            ui.set_style(editor_theme.style.clone());
            let _blocker = ui.interact(
                Rect::from_min_size(screen.min, screen.size()),
                ui.id().with("spell_editor_blocker"),
                Sense::click_and_drag(),
            );
            egui::Frame::new()
                .fill(editor_theme.palette.overlay_bg)
                .inner_margin(egui::Margin::same(8))
                .show(ui, |ui| {
                    let inner = (screen.size() - Vec2::splat(16.0)).max(Vec2::new(200.0, 160.0));
                    ui.set_min_size(inner);
                    ui.set_max_size(inner);
                    ui.set_width(inner.x);
                    ui.set_height(inner.y);
                    if is_projectile {
                        ui.label(
                            "Projectile behavior: Cast runs on spawn, Tick in flight, Hit on hit, Expire on expiry.",
                        );
                    }
                    let (c, cl) =
                        overlay_ui(ui, &mut script, editor, &spell_name, &editor_theme);
                    changed = c;
                    close = cl;
                });
        });

    let mut history_message: Option<&'static str> = None;
    if editor.pending_undo {
        editor.pending_undo = false;
        if let Some(previous) = editor.history.undo(&script) {
            script = previous;
            history_message = Some("Undid change");
        }
    } else if editor.pending_redo {
        editor.pending_redo = false;
        if let Some(next) = editor.history.redo(&script) {
            script = next;
            history_message = Some("Redid change");
        }
    }
    if let Some(message) = history_message {
        clear_edit_state(editor);
        if editor.mode == EditorMode::Functions
            && editor
                .selected_function
                .as_ref()
                .is_none_or(|id| !script.functions.contains_key(id))
        {
            editor.selected_function = function_options(&script)
                .into_iter()
                .min_by(|a, b| a.1.cmp(&b.1))
                .map(|(id, _)| id);
        }
        editor.status = Some(message.to_string());
        changed = true;
    } else if script != before_script {
        editor
            .history
            .record(before_script, history_signature, history_time);
    }

    if changed {
        app.spell_scripts.scripts.insert(script_id.clone(), script);
    }
    if close {
        app.spell_editor.open = false;
        clear_edit_state(&mut app.spell_editor);
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_columns_always_fit_usable_width() {
        for width in [200.0f32, 320.0, 500.0, 800.0, 1280.0, 1920.0] {
            let gap = 10.0;
            let (main_w, sidebar_w) = editor_columns(width, gap);
            assert!(main_w > 0.0, "width {width}");
            assert!(sidebar_w > 0.0, "width {width}");
            assert!(
                main_w + sidebar_w + gap <= width + 0.01,
                "width {width}: main {main_w} sidebar {sidebar_w}"
            );
        }
    }

    #[test]
    fn link_prompt_inserts_and_connects_from_output() {
        let mut script = GraphScript::default();
        let event = script
            .graph
            .add_node(default_node_for_kind(NodeKind::EventCast));
        let wait = default_node_for_kind(NodeKind::Wait);
        let functions = script.functions.clone();
        let (new_id, warning) = add_linked_node_at(
            &mut script.graph,
            &functions,
            &[],
            &LinkAnchor::Output {
                node: event.clone(),
                port: "exec_out".to_string(),
            },
            wait,
            [120.0, 40.0],
        )
        .unwrap();
        assert!(warning.is_none());
        assert_eq!(script.graph.nodes[&new_id].kind, NodeKind::Wait);
        assert_eq!(script.graph.nodes[&new_id].pos, [120.0, 40.0]);
        assert!(script.graph.links.iter().any(|l| {
            l.from == event && l.from_port == "exec_out" && l.to == new_id && l.to_port == "exec_in"
        }));
    }

    #[test]
    fn link_prompt_inserts_and_connects_from_input() {
        let mut script = GraphScript::default();
        let wait = script
            .graph
            .add_node(default_node_for_kind(NodeKind::Wait));
        let call = default_node_for_kind(NodeKind::Call);
        let functions = script.functions.clone();
        let (new_id, warning) = add_linked_node_at(
            &mut script.graph,
            &functions,
            &[],
            &LinkAnchor::Input {
                node: wait.clone(),
                port: "exec_in".to_string(),
            },
            call,
            [20.0, 80.0],
        )
        .unwrap();
        assert!(warning.is_none());
        assert!(script.graph.links.iter().any(|l| {
            l.from == new_id && l.from_port == "exec_out" && l.to == wait && l.to_port == "exec_in"
        }));
    }

    #[test]
    fn knife_needs_ctrl_drag_and_cancels_without_holding_ctrl() {
        let start = KnifeState {
            start: [0.0, 0.0],
            current: [0.0, 0.0],
            active: false,
        };
        let mut state = Some(start);
        assert!(
            advance_knife_gesture(
                &mut state,
                Some(Pos2::new(2.0, 2.0)),
                true,
                false,
                true
            )
            .is_none()
        );
        assert!(state.as_ref().is_some_and(|knife| !knife.active));
        assert!(
            advance_knife_gesture(
                &mut state,
                Some(Pos2::new(20.0, 0.0)),
                true,
                false,
                true
            )
            .is_none()
        );
        assert!(state.as_ref().is_some_and(|knife| knife.active));
        let finished = advance_knife_gesture(
            &mut state,
            Some(Pos2::new(24.0, 0.0)),
            true,
            true,
            true,
        )
        .expect("active knife finishes");
        assert_eq!(finished.current, [24.0, 0.0]);
        assert!(state.is_none());

        let mut pending = Some(KnifeState {
            start: [0.0, 0.0],
            current: [0.0, 0.0],
            active: false,
        });
        assert!(
            advance_knife_gesture(
                &mut pending,
                Some(Pos2::new(1.0, 1.0)),
                true,
                false,
                false
            )
            .is_none()
        );
        assert!(pending.is_none());
    }

    #[test]
    fn argument_choices_only_apply_to_known_api_arguments() {
        let mut node = default_node_for_kind(NodeKind::Call);
        node.call_kind = CallKind::Api;
        node.function = "spawn_projectile".to_string();
        let mut graph = NodeGraph::default();
        let id = graph.add_node(node);
        assert!(argument_choices(&graph, &id, "kind").is_some());
        assert_eq!(argument_choices(&graph, &id, "element"), Some(api::elements()));
        assert!(argument_choices(&graph, &id, "speed").is_none());

        let format_string = crate::script::format::format_expr(&Expr::Str {
            value: "fire_orb".to_string(),
        });
        assert_eq!(format_string, "\"fire_orb\"");
    }

    #[test]
    fn cancelling_detached_link_restores_it() {
        let mut graph = NodeGraph::default();
        let a = graph.add_node(default_node_for_kind(NodeKind::EventCast));
        let b = graph.add_node(default_node_for_kind(NodeKind::Wait));
        let link = GraphLink {
            from: a,
            from_port: "exec_out".to_string(),
            to: b,
            to_port: "exec_in".to_string(),
        };
        graph.links.push(link.clone());
        graph.remove_incoming(&link.to, &link.to_port);
        let mut state = SpellEditorState::default();
        state.link_prompt = Some(LinkPromptState {
            anchor: LinkAnchor::Output {
                node: link.from.clone(),
                port: link.from_port.clone(),
            },
            detached: Some(link.clone()),
            screen_pos: [100.0, 100.0],
            world_pos: [0.0, 0.0],
            search: String::new(),
        });
        assert!(cancel_link_prompt(&mut graph, &mut state));
        assert_eq!(graph.links, vec![link]);
        assert!(state.link_prompt.is_none());
    }
}
