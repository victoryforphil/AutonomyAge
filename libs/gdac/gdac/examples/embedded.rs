use serde::Deserialize;

#[derive(Deserialize)]
struct Config {
    port: u16,
}

fn main() -> gdac::Result<()> {
    let config: Config = gdac::from_str("local base = 8000; return { port = base + 80 }")?;
    println!("port: {}", config.port);
    Ok(())
}
