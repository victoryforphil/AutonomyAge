use std::path::Path;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Output {
    Console,
    File {
        path: String,
        rotate_mb: Option<u32>,
    },
}

fn main() -> gdac::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/outputs.lua");
    let outputs: Vec<Output> = gdac::from_file(path)?;
    for output in outputs {
        match output {
            Output::Console => println!("console"),
            Output::File { path, rotate_mb } => println!("{path}: rotation in MB = {rotate_mb:?}"),
        }
    }
    Ok(())
}
