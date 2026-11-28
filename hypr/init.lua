-- The TauOS desktop on Hyprland. ~/.config/hypr/hyprland.lua loads this file first, so
-- everything here is a default the user can override.

hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })

hl.config({
    general = {
        gaps_in = 4,
        gaps_out = 8,
        border_size = 2,
        layout = "dwindle",
    },
    decoration = {
        rounding = 12,
        shadow = { enabled = true, range = 12, render_power = 3 },
        blur = { enabled = true, size = 6, passes = 2 },
    },
    dwindle = { preserve_split = true },
    input = {
        follow_mouse = 1,
        touchpad = { natural_scroll = true },
    },
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        force_default_wallpaper = 0,
    },
})

-- The keyboard layout the installer chose. systemd keeps it in vconsole.conf.
local function vconsole(key)
    local file = io.open("/etc/vconsole.conf")
    if not file then return nil end
    local found
    for line in file:lines() do
        local value = line:match("^" .. key .. "=\"?([^\"]*)\"?$")
        if value and value ~= "" then found = value end
    end
    file:close()
    return found
end

local layout = vconsole("XKBLAYOUT")
if layout then
    hl.config({ input = { kb_layout = layout, kb_variant = vconsole("XKBVARIANT") or "" } })
end

-- Border and background colors, written by `tau theme` into ~/.config/hypr/tau/colors.lua
pcall(require, "tau.colors")

-- The terminal the settings name. They are TOML, of which one line is read here.
local function setting(key)
    local config = os.getenv("XDG_CONFIG_HOME") or ((os.getenv("HOME") or "") .. "/.config")
    local file = io.open(config .. "/tau/tau.toml")
    if not file then return nil end
    local found
    for line in file:lines() do
        -- top-level keys only: a table header ends the part of the file they are in
        if line:match("^%s*%[") then break end
        local value = line:match("^%s*" .. key .. "%s*=%s*\"([^\"]*)\"")
        if value and value ~= "" then found = value end
    end
    file:close()
    return found
end

local terminal = setting("terminal") or "alacritty"

hl.bind("SUPER + Return", hl.dsp.exec_cmd(terminal), { description = "terminal" })
hl.bind("SUPER + Q", hl.dsp.window.close(), { description = "close the window" })
hl.bind("SUPER + F", hl.dsp.window.fullscreen({ mode = "fullscreen" }), { description = "fullscreen" })
hl.bind("SUPER + M", hl.dsp.window.fullscreen({ mode = "maximized" }), { description = "maximize" })
hl.bind("SUPER + V", hl.dsp.window.float({ action = "toggle" }), { description = "float or tile" })
hl.bind("SUPER + Space", hl.dsp.exec_cmd("tau-shell launcher"), { description = "launcher" })
hl.bind("SUPER + SHIFT + E", hl.dsp.exit(), { description = "log out" })

for _, direction in ipairs({ "left", "right", "up", "down" }) do
    hl.bind("SUPER + " .. direction, hl.dsp.focus({ direction = direction }))
    hl.bind("SUPER + SHIFT + " .. direction, hl.dsp.window.move({ direction = direction }))
end

for i = 1, 10 do
    local key = i % 10
    hl.bind("SUPER + " .. key, hl.dsp.focus({ workspace = i }))
    hl.bind("SUPER + SHIFT + " .. key, hl.dsp.window.move({ workspace = i }))
end

hl.bind("SUPER + mouse:272", hl.dsp.window.drag(), { mouse = true })
hl.bind("SUPER + mouse:273", hl.dsp.window.resize(), { mouse = true })

local volume = "wpctl set-volume -l 1 @DEFAULT_AUDIO_SINK@ "
hl.bind("XF86AudioRaiseVolume", hl.dsp.exec_cmd(volume .. "5%+"), { locked = true, repeating = true })
hl.bind("XF86AudioLowerVolume", hl.dsp.exec_cmd(volume .. "5%-"), { locked = true, repeating = true })
hl.bind("XF86AudioMute", hl.dsp.exec_cmd("wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle"), { locked = true })

-- Whether a program is installed.
local function has(path)
    local file = io.open(path)
    if file then file:close() end
    return file ~= nil
end

hl.on("hyprland.start", function()
    hl.exec_cmd("taud")
    hl.exec_cmd("tau-shell")
    -- A GoXLR does nothing until its daemon has loaded a profile into it
    if has("/usr/bin/goxlr-daemon") then hl.exec_cmd("goxlr-daemon") end
end)
