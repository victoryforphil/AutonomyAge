local base_port = 8000

return {
    listen = { host = "127.0.0.1", port = base_port + 80 },
    workers = { min = 3, max = 12 },
}
