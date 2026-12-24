// mlua's registration macros expand an inventory cfg for QNX on other targets.
#![allow(unexpected_cfgs)]

mod args;

use gdac::Config;

use args::ServiceConfig;

fn main() {
    let service = ServiceConfig::builder()
        .setup(|lua| lua.globals().set("defaults", ServiceConfig::default()))
        .parse();
    println!("service: {}:{}", service.host, service.port);
    println!("health: {}:{}", service.host, service.health_port);
}
