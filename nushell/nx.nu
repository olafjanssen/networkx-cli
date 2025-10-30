
# Show help and examples for Nushell helpers
export def 'nx help' [] {
  let nl = (char nl)
  print $'Nushell helpers for NetworkX node_link JSON
$nl
Helpers for working with NetworkX node_link JSON via the networkx-cli binary.
$nl
Usage:
  > {pipeline} | nx <command> {args}
$nl
Commands:
  nx init
    Emit empty node_link JSON: {directed:false, multigraph:false, graph:{}, nodes:[], links:[]}

  nx add-node <ID> {attrs}
    Add or upsert a node; attrs is an optional Nushell record to merge.

  nx add-edge <U> <V> {attrs}
    Add or upsert an edge U->V; attrs is an optional Nushell record to merge.

  nx set-node-attr <ID> <KEY> <VALUE>
    Set a node attribute where VALUE is serialized as JSON.

  nx set-edge-attr <U> <V> <KEY> <VALUE>
    Set an edge attribute  where VALUE is serialized as JSON.

$nl
Signatures:
  <nothing> | nx init -> <any>
  <any> | nx add-node <string> {record} -> <any>
  <any> | nx add-edge <string> <string> {record} -> <any>
  <any> | nx set-node-attr <string> <string> <any> -> <any>
  <any> | nx set-edge-attr <string> <string> <string> <any> -> <any>
$nl
Examples:
  Start new graph, add node with attrs, add edge with attrs, normalize:
    > source nushell/nx.nu
    > nx init | nx add-node a {color: red, weight: 2} | nx add-edge a b {capacity: 3} | nx normalize

  Set a node attribute on existing JSON:
    > open graph.json | nx set-node-attr a role hub | save -f graph.json
'
}

# Ensure input is a valid node-link skeleton
export def --env 'nx init' [] {
  { directed: false, multigraph: false, graph: {}, nodes: [], links: [] }
}

export def 'nx add-node' [id: string, attrs?: record] {
  if ($attrs | is-empty) {
    $in | to json | ^networkx-cli --add-node $id | from json
  } else {
    let kvs = ($attrs | transpose key value)
    let base = ["--add-node", $id]
    let more = ($kvs | reduce -f [] {|it, acc| let v = ($it.value | to json -r); $acc | append ["--set-node-attr", $id, $"($it.key)=($v)"] } | flatten)
    let args = ($base | append $more)
    $in | to json | (^networkx-cli ...$args) | from json
  }
}

export def 'nx add-edge' [u: string, v: string, attrs?: record] {
  if ($attrs | is-empty) {
    $in | to json | ^networkx-cli --add-edge $"($u),($v)" | from json
  } else {
    let kvs = ($attrs | transpose key value)
    let base = ["--add-edge", $"($u),($v)"]
    let more = ($kvs | reduce -f [] {|it, acc| let w = ($it.value | to json -r); $acc | append ["--set-edge-attr", $"($u),($v)", $"($it.key)=($w)"] } | flatten)
    let args = ($base | append $more)
    $in | to json | (^networkx-cli ...$args) | from json
  }
}

export def 'nx set-node-attr' [id: string, key: string, value: any] {
  let v = ($value | to json -r)
  $in | to json | ^networkx-cli --set-node-attr $id $"($key)=($v)" | from json
}

export def 'nx set-edge-attr' [u: string, v: string, key: string, value: any] {
  let v = ($value | to json -r)
  $in | to json | ^networkx-cli --set-edge-attr $"($u),($v)" $"($key)=($v)" | from json
}


