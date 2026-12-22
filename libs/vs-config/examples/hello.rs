//! cargo run -p vs-config --example hello -- --name Rust
//! HELLO_NAME=Ada cargo run -p vs-config --example hello

/// Greet someone
#[vs_config::config]
struct Args {
    /// Name to greet
    #[vs_config::field(short, default = "world")]
    name: String,
}

fn main() {
    let args: Args = vs_config::parse();
    println!("Hello, {}!", args.name);
}
