use predicates::prelude::*;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn json_empty_graph_outputs_valid_node_link() {
    let exe = assert_cmd::cargo::cargo_bin!("networkx-cli");
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        stdin.write_all(b"{}\n").expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success());
    let output = String::from_utf8(out.stdout).expect("utf8");
    let v: serde_json::Value = serde_json::from_str(&output).expect("json parse");
    assert!(v.get("nodes").is_some());
    assert!(v.get("links").is_some());
    // default directed false when not provided
    assert_eq!(v.get("directed").and_then(|b| b.as_bool()), Some(false));
    assert_eq!(v["nodes"].as_array().unwrap().len(), 0);
    assert_eq!(v["links"].as_array().unwrap().len(), 0);
}

#[test]
fn json_add_node_and_edge() {
    let exe = assert_cmd::cargo::cargo_bin!("networkx-cli");
    let mut child = Command::new(exe)
        .args(["--add-node", "a", "--add-edge", "a,b"]) // default json I/O
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        stdin.write_all(b"{}\n").expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success());
    let output = String::from_utf8(out.stdout).expect("utf8");
    let v: serde_json::Value = serde_json::from_str(&output).expect("json parse");
    let nodes = v["nodes"].as_array().unwrap();
    assert!(nodes.iter().any(|n| n["id"].as_str() == Some("a")));
    // Edge should add implicit node 'b'
    assert!(nodes.iter().any(|n| n["id"].as_str() == Some("b")));
    let links = v["links"].as_array().unwrap();
    assert!(links.iter().any(|e| e["source"] == "a" && e["target"] == "b"));
}
#[test]
fn json_preserves_attributes() {
    let input = r#"{
        "directed": false,
        "multigraph": false,
        "graph": {"name":"g0"},
        "nodes": [
            {"id":"a","color":"red","weight":2},
            {"id":"b"}
        ],
        "links": [
            {"source":"a","target":"b","capacity":3}
        ]
    }"#;

    let exe = assert_cmd::cargo::cargo_bin!("networkx-cli");
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        stdin
            .write_all(format!("{}\n", input).as_bytes())
            .expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success());
    let output = String::from_utf8(out.stdout).expect("utf8");
    let v: serde_json::Value = serde_json::from_str(&output).expect("json parse");

    // node attributes
    let nodes = v["nodes"].as_array().unwrap();
    let a = nodes.iter().find(|n| n["id"] == "a").unwrap();
    assert_eq!(a["color"], "red");
    assert_eq!(a["weight"], 2);

    // edge attributes
    let links = v["links"].as_array().unwrap();
    let ab = links.iter().find(|e| e["source"] == "a" && e["target"] == "b").unwrap();
    assert_eq!(ab["capacity"], 3);
}

#[test]
fn json_set_attributes_via_flags() {
    // Start from empty and set attrs via flags
    let exe = assert_cmd::cargo::cargo_bin!("networkx-cli");
    let mut child = Command::new(exe)
        .args([
            "--set-node-attr", "a", "color=\"red\"",
            "--set-node-attr", "a", "weight=2",
            "--set-edge-attr", "a,b", "capacity=3",
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        stdin.write_all(b"{}\n").expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success());
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("json parse");

    let nodes = v["nodes"].as_array().unwrap();
    let a = nodes.iter().find(|n| n["id"] == "a").unwrap();
    assert_eq!(a["color"], "red");
    assert_eq!(a["weight"], 2);

    let links = v["links"].as_array().unwrap();
    let ab = links.iter().find(|e| e["source"] == "a" && e["target"] == "b").unwrap();
    assert_eq!(ab["capacity"], 3);
}


#[test]
fn edgelist_roundtrip_and_mutation() {
    let exe = assert_cmd::cargo::cargo_bin!("networkx-cli");
    let mut child = Command::new(exe)
        .args(["--input-format", "edgelist", "--output-format", "edgelist", "--add-edge", "c,d"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    {
        let stdin = child.stdin.as_mut().expect("stdin");
        stdin.write_all(b"a b\nb c\n").expect("write stdin");
    }
    let out = child.wait_with_output().expect("wait");
    assert!(out.status.success());
    let stdout = String::from_utf8(out.stdout).expect("utf8");
    assert!(predicate::str::contains("a b\n").eval(&stdout));
    assert!(predicate::str::contains("b c\n").eval(&stdout));
    assert!(predicate::str::contains("c d\n").eval(&stdout));
}


