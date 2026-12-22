fn main() -> vs_config_build::Result<()> {
    vs_config_build::compile_proto("proto/broker.proto")
}
