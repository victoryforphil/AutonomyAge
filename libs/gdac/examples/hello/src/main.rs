/// Say hello using a CLI flag or environment variable.
#[gdac::config(env_prefix = "HELLO_")]
pub struct HelloArgs {
    /// Name to greet.
    #[gdac::field(default = "world")]
    name: String,
}

fn main() {
    let args: HelloArgs = gdac::parse();
    println!("Hello, {}!", args.name);
}
