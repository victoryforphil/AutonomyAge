use std::collections::BTreeMap;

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
    let cluster: Cluster = gdac::from_str(
        r#"
        local nodes = {}
        for i = 1, 3 do
            nodes[i] = { name = 'worker-' .. i, ports = {8000+i, 9000+i} }
        end
        return { nodes = nodes, labels = { region = 'west', stage = 'dev' } }
    "#,
    )?;
    println!("{:?}", cluster.labels);
    for node in cluster.nodes {
        println!("{}: {:?}", node.name, node.ports);
    }
    Ok(())
}
