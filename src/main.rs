use std::collections::{HashMap, HashSet};
use std::io::{self, Read};

use anyhow::{anyhow, Result};
use clap::{ArgAction, Parser, Subcommand, ValueEnum};
use networkx_rs::Graph;
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Value as JsonValue};

#[derive(Copy, Clone, Debug, ValueEnum, Eq, PartialEq)]
enum Format {
    Json,
    Edgelist,
}

#[derive(Parser, Debug)]
#[command(name = "nxcli", version, about = "NetworkX Rust CLI: read from stdin, mutate, write to stdout")]
struct Cli {
    /// Input format to read from stdin
    #[arg(long, value_enum, default_value_t = Format::Json)]
    input_format: Format,

    /// Output format to write to stdout (defaults to input format)
    #[arg(long, value_enum)]
    output_format: Option<Format>,

    /// Use a directed graph
    #[arg(long, action = ArgAction::SetTrue, default_value_t = false)]
    directed: bool,

    /// Add nodes inline (can be repeated)
    #[arg(long = "add-node", action = ArgAction::Append)]
    add_nodes: Vec<String>,

    /// Add edges inline as "u,v" or "u v" (can be repeated)
    #[arg(long = "add-edge", action = ArgAction::Append)]
    add_edges: Vec<String>,

    /// Set a node attribute: repeatable as: --set-node-attr ID KEY=VALUE
    #[arg(long = "set-node-attr", value_names = ["ID","KEY=VALUE"], num_args = 2, action = ArgAction::Append)]
    set_node_attrs: Vec<String>,

    /// Set an edge attribute: repeatable as: --set-edge-attr U,V KEY=VALUE
    #[arg(long = "set-edge-attr", value_names = ["U,V","KEY=VALUE"], num_args = 2, action = ArgAction::Append)]
    set_edge_attrs: Vec<String>,

    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Add one or more nodes
    AddNode { nodes: Vec<String> },
    /// Add one or more edges (each as "u,v" or "u v")
    AddEdge { edges: Vec<String> },
}

fn read_stdin() -> Result<String> {
    let mut buf = String::new();
    if atty::is(atty::Stream::Stdin) {
        return Ok(String::new());
    }
    io::stdin().read_to_string(&mut buf)?;
    Ok(buf)
}

fn parse_edge_specs(specs: &[String]) -> Result<Vec<(String, String)>> {
    let mut edges = Vec::new();
    for s in specs {
        let parts: Vec<_> = s.replace(',', " ").split_whitespace().map(|x| x.to_string()).collect();
        if parts.len() != 2 {
            return Err(anyhow!("edge must have exactly two endpoints: '{s}'"));
        }
        edges.push((parts[0].clone(), parts[1].clone()));
    }
    Ok(edges)
}

fn parse_key_value(kv: &str) -> Result<(String, serde_json::Value)> {
    let Some((k, v)) = kv.split_once('=') else {
        return Err(anyhow!("attribute must be KEY=VALUE: '{kv}'"));
    };
    // Try to parse VALUE as JSON; fall back to string
    let value = match serde_json::from_str::<serde_json::Value>(v) {
        Ok(val) => val,
        Err(_) => serde_json::Value::String(v.to_string()),
    };
    Ok((k.to_string(), value))
}

fn load_edgelist(
    input: &str,
    directed: bool,
) -> Result<(Graph<String, f64>, HashMap<String, usize>, HashSet<(String, String)>)> {
    let mut graph: Graph<String, f64> = Graph::new(directed);
    let mut label_to_id: HashMap<String, usize> = HashMap::new();
    let mut edges: HashSet<(String, String)> = HashSet::new();

    for line in input.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let parts: Vec<_> = line.split_whitespace().collect();
        if parts.len() < 2 { continue; }
        let (u, v) = (parts[0].to_string(), parts[1].to_string());
        let uid = *label_to_id.entry(u.clone()).or_insert_with(|| graph.add_node(u.clone()));
        let vid = *label_to_id.entry(v.clone()).or_insert_with(|| graph.add_node(v.clone()));
        graph.add_edge(uid, vid, 1.0);
        edges.insert((u, v));
    }
    Ok((graph, label_to_id, edges))
}

// NetworkX node-link format (subset we support)
#[derive(Debug, Serialize, Deserialize)]
struct NxNode {
    id: String,
    #[serde(flatten)]
    attrs: JsonMap<String, JsonValue>,
}

#[derive(Debug, Serialize, Deserialize)]
struct NxLink {
    source: String,
    target: String,
    #[serde(flatten)]
    attrs: JsonMap<String, JsonValue>,
}

#[derive(Debug, Serialize, Deserialize)]
struct NxNodeLinkData {
    #[serde(default)]
    graph: serde_json::Value,
    #[serde(default)]
    directed: Option<bool>,
    #[serde(default)]
    multigraph: Option<bool>,
    #[serde(default)]
    nodes: Vec<NxNode>,
    #[serde(rename = "links")]
    #[serde(default)]
    links: Vec<NxLink>,
}

fn load_json(
    input: &str,
    directed: bool,
) -> Result<(
    Graph<String, f64>,
    HashMap<String, usize>,
    HashSet<(String, String)>,
    bool,
    HashMap<String, JsonMap<String, JsonValue>>, // node attrs by id
    HashMap<(String, String), JsonMap<String, JsonValue>>, // edge attrs by (u,v)
)> {
    let parsed: Option<NxNodeLinkData> = if input.trim().is_empty() {
        None
    } else {
        Some(serde_json::from_str(input)?)
    };

    // If JSON specifies directed, prefer that; otherwise use CLI flag
    let is_directed = parsed.as_ref().and_then(|d| d.directed).unwrap_or(directed);

    let mut graph: Graph<String, f64> = Graph::new(is_directed);
    let mut label_to_id: HashMap<String, usize> = HashMap::new();
    let mut edges: HashSet<(String, String)> = HashSet::new();
    let mut node_attrs: HashMap<String, JsonMap<String, JsonValue>> = HashMap::new();
    let mut edge_attrs: HashMap<(String, String), JsonMap<String, JsonValue>> = HashMap::new();

    if let Some(data) = parsed {
        for n in data.nodes {
            let id = graph.add_node(n.id.clone());
            node_attrs.insert(n.id.clone(), n.attrs);
            label_to_id.insert(n.id, id);
        }
        for e in data.links {
            let u = e.source;
            let v = e.target;
            let attrs = e.attrs;
            let uid = *label_to_id.entry(u.clone()).or_insert_with(|| graph.add_node(u.clone()));
            let vid = *label_to_id.entry(v.clone()).or_insert_with(|| graph.add_node(v.clone()));
            graph.add_edge(uid, vid, 1.0);
            edges.insert((u.clone(), v.clone()));
            edge_attrs.insert((u, v), attrs);
        }
    }
    Ok((graph, label_to_id, edges, is_directed, node_attrs, edge_attrs))
}

fn write_graph(
    fmt: Format,
    nodes: &HashMap<String, usize>,
    edges: &HashSet<(String, String)>,
    is_directed: bool,
    node_attrs: &HashMap<String, JsonMap<String, JsonValue>>,
    edge_attrs: &HashMap<(String, String), JsonMap<String, JsonValue>>,
) -> Result<()> {
    match fmt {
        Format::Edgelist => {
            let mut out: Vec<_> = edges.iter().cloned().collect();
            out.sort();
            for (u, v) in out {
                println!("{} {}", u, v);
            }
            Ok(())
        }
        Format::Json => {
            let mut node_ids: Vec<_> = nodes.keys().cloned().collect();
            node_ids.sort();
            let node_objs: Vec<NxNode> = node_ids
                .into_iter()
                .map(|id| NxNode { id: id.clone(), attrs: node_attrs.get(&id).cloned().unwrap_or_default() })
                .collect();
            let mut link_list: Vec<NxLink> = edges
                .iter()
                .cloned()
                .map(|(u, v)| NxLink { source: u.clone(), target: v.clone(), attrs: edge_attrs.get(&(u, v)).cloned().unwrap_or_default() })
                .collect();
            link_list.sort_by(|a, b| a.source.cmp(&b.source).then(a.target.cmp(&b.target)));
            let payload = NxNodeLinkData {
                graph: serde_json::json!({}),
                directed: Some(is_directed),
                multigraph: Some(false),
                nodes: node_objs,
                links: link_list,
            };
            println!("{}", serde_json::to_string(&payload)?);
            Ok(())
        }
    }
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    // Start with stdin graph
    let stdin_text = read_stdin()?;
    let out_fmt = cli.output_format.unwrap_or(cli.input_format);

    let (
        mut graph,
        mut label_to_id,
        mut edges,
        is_directed,
        mut node_attrs,
        mut edge_attrs,
    ) = match cli.input_format {
        Format::Edgelist => {
            let (g, n, e) = load_edgelist(&stdin_text, cli.directed)?;
            (g, n, e, cli.directed, HashMap::new(), HashMap::new())
        }
        Format::Json => load_json(&stdin_text, cli.directed)?,
    };

    // Inline mutations
    for n in cli.add_nodes {
        if !label_to_id.contains_key(&n) {
            let id = graph.add_node(n.clone());
            label_to_id.insert(n.clone(), id);
            node_attrs.entry(n.clone()).or_insert_with(Default::default);
        }
    }
    for (u, v) in parse_edge_specs(&cli.add_edges)? {
        let uid = *label_to_id.entry(u.clone()).or_insert_with(|| graph.add_node(u.clone()));
        let vid = *label_to_id.entry(v.clone()).or_insert_with(|| graph.add_node(v.clone()));
        graph.add_edge(uid, vid, 1.0);
        let key = (u.clone(), v.clone());
        edges.insert(key.clone());
        edge_attrs.entry(key).or_insert_with(Default::default);
    }

    // Subcommands
    match cli.command {
        Some(Commands::AddNode { nodes }) => {
            for n in nodes {
                if !label_to_id.contains_key(&n) {
                    let id = graph.add_node(n.clone());
                    label_to_id.insert(n.clone(), id);
                    node_attrs.entry(n.clone()).or_insert_with(Default::default);
                }
            }
        }
        Some(Commands::AddEdge { edges: add_edges }) => {
            for (u, v) in parse_edge_specs(&add_edges)? {
                let uid = *label_to_id.entry(u.clone()).or_insert_with(|| graph.add_node(u.clone()));
                let vid = *label_to_id.entry(v.clone()).or_insert_with(|| graph.add_node(v.clone()));
                graph.add_edge(uid, vid, 1.0);
                let key = (u.clone(), v.clone());
                edges.insert(key.clone());
                edge_attrs.entry(key).or_insert_with(Default::default);
            }
        }
        None => {}
    }

    // Attribute mutations
    if !cli.set_node_attrs.is_empty() {
        // Each occurrence appends two values; the Vec contains a flat sequence
        if cli.set_node_attrs.len() % 2 != 0 {
            return Err(anyhow!("--set-node-attr expects pairs: ID KEY=VALUE"));
        }
        let mut it = cli.set_node_attrs.chunks_exact(2);
        for pair in &mut it {
            let id = pair[0].clone();
            let (k, v) = parse_key_value(&pair[1])?;
            // Ensure node exists
            if !label_to_id.contains_key(&id) {
                let nid = graph.add_node(id.clone());
                label_to_id.insert(id.clone(), nid);
            }
            node_attrs.entry(id.clone()).or_insert_with(Default::default).insert(k, v);
        }
    }
    if !cli.set_edge_attrs.is_empty() {
        if cli.set_edge_attrs.len() % 2 != 0 {
            return Err(anyhow!("--set-edge-attr expects pairs: U,V KEY=VALUE"));
        }
        let mut it = cli.set_edge_attrs.chunks_exact(2);
        for pair in &mut it {
            let endpoints = &pair[0];
            let (u, v) = {
                let replaced = endpoints.replace(',', " ");
                let parts: Vec<&str> = replaced.split_whitespace().collect();
                if parts.len() != 2 {
                    return Err(anyhow!("edge must be U,V or 'U V': '{endpoints}'"));
                }
                (parts[0].to_string(), parts[1].to_string())
            };
            let (k, val) = parse_key_value(&pair[1])?;
            let uid = *label_to_id.entry(u.clone()).or_insert_with(|| graph.add_node(u.clone()));
            let vid = *label_to_id.entry(v.clone()).or_insert_with(|| graph.add_node(v.clone()));
            graph.add_edge(uid, vid, 1.0);
            let key = (u.clone(), v.clone());
            edges.insert(key.clone());
            edge_attrs.entry(key).or_insert_with(Default::default).insert(k, val);
        }
    }

    // Output
    write_graph(out_fmt, &label_to_id, &edges, is_directed, &node_attrs, &edge_attrs)
}

