/// Start a service using a Lua file, environment variables, and CLI overrides.
#[gdac::config(env_prefix = "APP_")]
struct Server {
    /// Address to listen on.
    host: String,
    /// TCP port to listen on.
    port: u16,
    /// Enable TLS. Use --tls=false to override a Lua true value.
    #[serde(default)]
    tls: bool,
}

fn main() {
    let args: Server = gdac::parse_with_file(None);
    let protocol = if args.tls { "https" } else { "http" };
    println!("{protocol}://{}:{}", args.host, args.port);
}
