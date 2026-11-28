-- The canvas layout for Hyprland: windows float, and the keys send the view somewhere.
-- Load it with require("/usr/share/tau/hypr/tau/canvas"). The work is done by tau-canvas;
-- this file only makes windows float and binds the keys.
-- Not tried on a real session yet.

-- Windows that would tile float instead, at a comfortable size
hl.window_rule({
    name = "tau-canvas",
    match = { float = false },
    float = true,
    size = { "monitor_w*0.55", "monitor_h*0.65" },
    center = true,
})

local function canvas(args)
    return hl.dsp.exec_cmd("tau canvas " .. args)
end

-- Half a 1080p screen per press
local steps = { left = "-960 0", right = "960 0", up = "0 -540", down = "0 540" }
for name, step in pairs(steps) do
    hl.bind("SUPER + CTRL + " .. name, canvas("pan " .. step), { description = "canvas · look " .. name })
end

hl.bind("SUPER + CTRL + H", canvas("home"), { description = "canvas · back to the start" })
hl.bind("SUPER + CTRL + G", canvas("tidy"), { description = "canvas · tidy into a grid" })
