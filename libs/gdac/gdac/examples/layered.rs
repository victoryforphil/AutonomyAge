/// Start a service using a config file, environment variables, and CLI overrides.
#[gdac::config(env_prefix = "APP_")]
pub struct Server {
    /// Address to listen on.
    host: String,
    /// TCP port to listen on.
    port: u16,
    /// Enable TLS. Use APP_TLS=false to override a true value in the file.
    tls: bool,
}

fn main() {
    let args: Server = gdac::parse_with_file(None);
    let protocol = if args.tls { "https" } else { "http" };
    println!("{protocol}://{}:{}", args.host, args.port);
}
