// mlua's registration macros expand an inventory cfg for QNX on other targets.
#![allow(unexpected_cfgs)]

use std::env;

use serde::Deserialize;

use gdac::mlua;

#[derive(mlua::UserData)]
struct Defaults {
    #[lua(get)]
    host: &'static str,
    #[lua(skip)]
    base_port: u16,
}

#[mlua::userdata_impl]
impl Defaults {
    fn port(&self, offset: u16) -> mlua::Result<u16> {
        self.base_port
            .checked_add(offset)
            .ok_or_else(|| mlua::Error::runtime("requested port exceeds u16 range"))
    }
}

#[derive(Deserialize)]
struct Service {
    host: String,
    port: u16,
    health_port: u16,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = env::args_os().nth(1).ok_or("pass a Lua config file path")?;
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
