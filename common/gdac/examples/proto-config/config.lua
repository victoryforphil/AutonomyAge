-- Settings for the broker, using the field names in proto/broker.proto.
-- cargo run -p gdac-example-proto-config --features lua -- \
--   --config examples/proto-config/config.lua
local mib = 1024 * 1024

return {
    name = "field-robot",
    listen = { port = 7000 + 100 },
    queue = { max_bytes = 8 * mib },
    topics = { "pose", "battery" },
}
