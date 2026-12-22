-- cargo run -p vs-config-proto-example --features lua -- --config libs/vs-config/examples/proto/config.lua
return {
    name = "field-robot",
    listen = { port = 7000 + 100 },
    topics = { "pose", "battery" },
    retain = false,
}
