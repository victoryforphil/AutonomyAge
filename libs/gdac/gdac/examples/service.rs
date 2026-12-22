use std::{collections::BTreeMap, env, ops::Range, path::PathBuf, process::ExitCode};

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Service {
    port_range: PortRange,
    #[serde(default)]
    workers: Vec<Worker>,
    #[serde(default)]
    labels: BTreeMap<String, String>,
    #[serde(default)]
    outputs: Vec<Output>,
}

#[derive(Deserialize)]
struct Worker {
    name: String,
    port: u16,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Output {
    Console,
    File {
        path: PathBuf,
        rotate_mb: Option<u32>,
    },
}

#[derive(Deserialize)]
#[serde(try_from = "Bounds")]
struct PortRange(Range<u16>);

#[derive(Deserialize)]
struct Bounds {
    start: u16,
    end: u16,
}

impl TryFrom<Bounds> for PortRange {
    type Error = &'static str;

    fn try_from(bounds: Bounds) -> Result<Self, Self::Error> {
        if bounds.start >= bounds.end {
            return Err("start must precede end");
        }
        Ok(Self(bounds.start..bounds.end))
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> gdac::Result<()> {
    let path = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/service.lua"));
    let service: Service = gdac::from_file(path)?;

    println!("worker ports: {:?}", service.port_range.0);
    println!("labels: {:?}", service.labels);
    for worker in service.workers {
        println!("{} listens on {}", worker.name, worker.port);
    }
    for output in service.outputs {
        match output {
            Output::Console => println!("logs: console"),
            Output::File { path, rotate_mb } => {
                println!("logs: {} (rotation MB: {rotate_mb:?})", path.display());
            }
        }
    }
    Ok(())
}
