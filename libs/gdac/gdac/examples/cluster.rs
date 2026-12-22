use std::{collections::BTreeMap, path::Path};

use serde::Deserialize;

#[derive(Deserialize)]
struct Cluster {
    nodes: Vec<Node>,
    labels: BTreeMap<String, String>,
}

#[derive(Deserialize)]
struct Node {
    name: String,
    ports: Vec<u16>,
}

fn main() -> gdac::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/cluster.lua");
    let cluster: Cluster = gdac::from_file(path)?;
    println!("{:?}", cluster.labels);
    for node in cluster.nodes {
        println!("{}: {:?}", node.name, node.ports);
    }
    Ok(())
}
