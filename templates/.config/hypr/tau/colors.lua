-- {{name}}: window borders and the empty desktop. Written by `tau theme`, edit the template.

hl.config({
    general = {
        col = {
            active_border = "rgb({{tones.primary|bare}})",
            inactive_border = "rgb({{tones.outline|bare}})",
        },
    },
    group = {
        col = {
            border_active = "rgb({{tones.primary|bare}})",
            border_inactive = "rgb({{tones.outline|bare}})",
        },
    },
    misc = {
        background_color = "rgb({{tones.page|bare}})",
    },
})
