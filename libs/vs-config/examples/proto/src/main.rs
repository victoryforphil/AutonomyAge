//! Settings defined in `proto/broker.proto`.
//!
//! ```sh
//! cargo run -p vs-config-proto-example -- --help
//! PROTO_BROKER_NAME=dev cargo run -p vs-config-proto-example -- -p 9000 --retain=false
//! ```

include!(concat!(env!("OUT_DIR"), "/broker.rs"));

impl ListenConfig {
    /// Protobuf has no 16-bit integers, so check the range of a TCP port here.
    fn check(&self) -> Result<(), &'static str> {
        match self.port {
            1..=65535 => Ok(()),
            _ => Err("port must be from 1 to 65535"),
        }
    }
}

fn main() {
    let config: BrokerConfig = vs_config::parse();
    println!("{config:#?}");
}

#[cfg(test)]
mod tests;
