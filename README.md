# networkx-cli (Rust)

A Rust CLI that reads a graph from stdin, allows adding nodes/edges, and writes the updated graph to stdout using `networkx-rs`.

## Build

```bash
cargo build --release
```

Run without installing:

```bash
echo -e "a b\nb c" | cargo run --quiet -- \
  --add-node d --add-edge c,d
```

## Install (user)

```bash
cargo install --path .
nxcli --help
```

## Usage

- Default format is `json` (NetworkX node_link_data) for stdin/stdout.
- Pass `--input-format edgelist` to use edgelist.
- Pass `--directed` for directed graphs.

Examples:

```bash
echo '{"directed":true,"multigraph":false,"graph":{},"nodes":[{"id":"a"},{"id":"b"},{"id":"c"}],"links":[{"source":"a","target":"b"},{"source":"b","target":"c"}]}' | nxcli --add-node d --add-edge c,d
echo '{"directed":true,"multigraph":false,"graph":{},"nodes":[{"id":"a"},{"id":"b"},{"id":"c"}],"links":[{"source":"a","target":"b"},{"source":"b","target":"c"}]}' | nxcli add-node d add-edge "c d"

# Using edgelist I/O
echo -e "a b\nb c" | nxcli --input-format edgelist --output-format edgelist --add-node d --add-edge c,d
```

### JSON examples

- Start from an empty graph and emit node-link JSON:

```bash
echo '{}' | nxcli
# => {"graph":{},"directed":false,"multigraph":false,"nodes":[],"links":[]}
```

- Add nodes and an edge (default JSON I/O):

```bash
echo '{}' | nxcli --add-node a --add-edge a,b
# => {"graph":{},"directed":false,"multigraph":false,
#     "nodes":[{"id":"a"},{"id":"b"}],
#     "links":[{"source":"a","target":"b"}]}
```

- Provide custom metadata on nodes/edges (preserved round-trip):

```bash
echo '{
  "directed": false,
  "multigraph": false,
  "graph": {"project":"demo"},
  "nodes": [
    {"id": "a", "color": "red", "weight": 2},
    {"id": "b"}
  ],
  "links": [
    {"source": "a", "target": "b", "capacity": 3}
  ]
}' | nxcli
# => attributes like node.color, node.weight and link.capacity are preserved in output
```

- Set attributes via flags (from empty graph):

```bash
echo '{}' | nxcli \
  --set-node-attr a color=\"red\" \
  --set-node-attr a weight=2 \
  --set-edge-attr a,b capacity=3
# => node a has {"color":"red","weight":2}; edge a->b has {"capacity":3}
```

## Notes

- Supports `json` (NetworkX node_link_data, default) and `edgelist` formats for I/O.
- Uses [`networkx-rs`](https://github.com/d4rkart/networkx-rust) under the hood.

## Nushell wrapper (optional)

Convenience helpers live in `nushell/nx.nu` for ergonomic JSON edits:

```nu
source nushell/nx.nu

# Start an empty graph, add node with attr and edge with attr, normalize via CLI
nx init | from json \
| do { nx add-node a {color: red, weight: 2} } | from json \
| do { nx add-edge a b {capacity: 3} } \
| nx normalize
```

Or mutate a file in-place:

```nu
open graph.json | do { nx add-node c {role: hub} } | save -f graph.json
```

