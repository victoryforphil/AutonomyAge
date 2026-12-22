use std::path::Path;

use serde::Deserialize;

use gdac::mlua::{self, UserData, UserDataFields, UserDataMethods};

struct Defaults {
    host: &'static str,
    base_port: u16,
}

impl UserData for Defaults {
    fn add_fields<F: UserDataFields<Self>>(fields: &mut F) {
        fields.add_field_method_get("host", |_, defaults| Ok(defaults.host));
    }

    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("port", |_, defaults, offset: u16| {
            defaults
                .base_port
                .checked_add(offset)
                .ok_or_else(|| mlua::Error::runtime("requested port exceeds u16 range"))
        });
    }
}

#[derive(Deserialize)]
struct Service {
    host: String,
    port: u16,
    health_port: u16,
}

fn main() -> gdac::Result<()> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/defaults.lua");
    let defaults = Defaults {
        host: "127.0.0.1",
        base_port: 8000,
    };
    let service: Service =
        gdac::from_file_with(path, |lua| lua.globals().set("defaults", defaults))?;
    println!("service: {}:{}", service.host, service.port);
    println!("health: {}:{}", service.host, service.health_port);
    Ok(())
}
