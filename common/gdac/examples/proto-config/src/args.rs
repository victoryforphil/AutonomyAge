// Structs, defaults, help, and option names come from proto/broker.proto.
include!(concat!(env!("OUT_DIR"), "/broker.rs"));

impl ListenConfig {
    /// Protobuf has no 16-bit integers, so check the range of a TCP port here.
    fn validate(&self) -> Result<(), &'static str> {
        if !(1..=u32::from(u16::MAX)).contains(&self.port) {
            return Err("expected 1 <= listen.port <= 65535");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
