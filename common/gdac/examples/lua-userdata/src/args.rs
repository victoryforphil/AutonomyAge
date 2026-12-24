use gdac::mlua;

/// Configure service addresses from flags, environment variables, or Lua.
#[gdac::config(env_prefix = "SERVICE_", defaults)]
#[derive(mlua::UserData)]
pub struct ServiceConfig {
    /// Address to listen on.
    #[gdac::field(lua(get))]
    pub host: String,
    /// TCP port for service requests.
    #[gdac::field(lua(skip))]
    pub port: u16,
    /// TCP port for health checks.
    #[gdac::field(lua(skip))]
    pub health_port: u16,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".into(),
            port: 8000,
            health_port: 8001,
        }
    }
}

#[mlua::userdata_impl]
impl ServiceConfig {
    fn port_with_offset(&self, offset: u16) -> mlua::Result<u16> {
        self.port
            .checked_add(offset)
            .ok_or_else(|| mlua::Error::runtime("requested port exceeds u16 range"))
    }
}
