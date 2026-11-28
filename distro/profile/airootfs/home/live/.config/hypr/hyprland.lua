-- The live system: one window, the installer, and nothing around it.

hl.monitor({ output = "", mode = "preferred", position = "auto", scale = "auto" })

hl.config({
    general = { gaps_in = 0, gaps_out = 0, border_size = 0, layout = "dwindle" },
    decoration = { rounding = 0, shadow = { enabled = false }, blur = { enabled = false } },
    animations = { enabled = false },
    misc = {
        disable_hyprland_logo = true,
        disable_splash_rendering = true,
        force_default_wallpaper = 0,
        background_color = "rgb(0e0d11)",
    },
})

-- A terminal for what the installer has no page for, like Wi-Fi: sudo nmtui
hl.bind("SUPER + Return", hl.dsp.exec_cmd("alacritty"), { description = "terminal" })
hl.bind("SUPER + Q", hl.dsp.window.close(), { description = "close the window" })

-- Closed by accident, it comes back. What it complains about is kept for a look.
hl.on("hyprland.start", function()
    hl.exec_cmd("sh -c 'while true; do tauos-install 2>>/tmp/tauos-install.log; sleep 1; done'")
end)
