local worker_count = 3
local nodes = {}

for i = 1, worker_count do
    nodes[i] = { name = "worker-" .. i, ports = { 8000 + i, 9000 + i } }
end

return { nodes = nodes, labels = { region = "west", stage = "dev" } }
