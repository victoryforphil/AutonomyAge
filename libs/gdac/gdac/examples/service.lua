local first_port = 8080
local workers = {}

for i = 1, 2 do
    workers[i] = { name = "worker-" .. i, port = first_port + i - 1 }
end

return {
    port_range = { start = first_port, ["end"] = first_port + #workers },
    workers = workers,
    labels = { region = "west" },
    outputs = {
        { kind = "console" },
        { kind = "file", path = "service.log", rotate_mb = 16 },
    },
}
