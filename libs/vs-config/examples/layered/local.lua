-- `defaults` is Rust userdata registered by main.rs.
return {
  listen = { port = defaults.port + 80 },
}
