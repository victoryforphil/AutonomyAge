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
    let outputs: Vec<Output> = gdac::from_str(
        r#"
        return {
            { kind = 'console' },
            { kind = 'file', path = 'events.log', rotate_mb = 16 },
            { kind = 'file', path = 'audit.log' },
        }
    "#,
    )?;
    for output in outputs {
        match output {
            Output::Console => println!("console"),
            Output::File { path, rotate_mb } => println!("{path}: rotation in MB = {rotate_mb:?}"),
        }
    }
    Ok(())
}
