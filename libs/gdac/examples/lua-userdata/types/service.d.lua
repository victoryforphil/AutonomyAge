---@meta

---@class ServiceConfig
---@field host? string Address to listen on.
---@field port? integer TCP port for service requests.
---@field health_port? integer TCP port for health checks.

---@class ServiceConfigDefaults
---@field host string Address to listen on.
local ServiceConfigDefaults = {}

---@param offset integer
---@return integer
function ServiceConfigDefaults:port_with_offset(offset) end

---@type ServiceConfigDefaults
defaults = nil
