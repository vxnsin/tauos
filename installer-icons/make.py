#!/usr/bin/env python3
"""Writes the installer's program icons: a rounded tile in the program's color with its
mark on it. Marks come from Simple Icons (CC0) and, for programs it does not have, a
fitting symbol from Material Symbols (Apache 2.0).

    python3 installer-icons/make.py

Fetches from jsdelivr, so it needs the network. The SVGs it writes are committed.
"""

import json
import re
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
SIMPLE = "https://cdn.jsdelivr.net/npm/simple-icons@16/"
SYMBOLS = "https://cdn.jsdelivr.net/npm/@material-symbols/svg-400@0.40/rounded/"

# catalog id: ("si", slug) or ("ms", symbol, color)
ICONS = {
    "steam": ("si", "steam"),
    "alacritty": ("si", "alacritty"),
    "kitty": ("si", "kitty"),
    "ghostty": ("si", "ghostty"),
    "firefox": ("si", "firefox"),
    "chromium": ("ms", "public", "4C8BF5"),
    "vivaldi": ("si", "vivaldi"),
    "librewolf": ("si", "librewolf"),
    "heroic": ("si", "heroicgameslauncher"),
    "lutris": ("si", "lutris"),
    "prismlauncher": ("ms", "deployed_code", "3F8E3A"),
    "millennium": ("ms", "brush", "8B5CF6"),
    "lact": ("ms", "memory", "E2463C"),
    "proton-ge": ("ms", "sports_esports", "C2410C"),
    "protontricks": ("ms", "build", "6B7280"),
    "wine": ("si", "wine"),
    "discord": ("si", "discord"),
    "vesktop": ("ms", "forum", "8C7AE6"),
    "telegram": ("si", "telegram"),
    "signal": ("si", "signal"),
    "spotify": ("si", "spotify"),
    "spicetify": ("ms", "music_note", "1DB954"),
    "mpv": ("si", "mpv"),
    "vlc": ("si", "vlcmediaplayer"),
    "obs": ("si", "obsstudio"),
    "easyeffects": ("ms", "graphic_eq", "0EA5E9"),
    "glint": ("ms", "wallpaper", "D946EF"),
    "goxlr": ("ms", "tune", "111827"),
    "channels": ("ms", "call_split", "14B8A6"),
    "openrgb": ("ms", "lightbulb", "EC4899"),
    "piper": ("ms", "mouse", "475569"),
    "libreoffice": ("si", "libreoffice"),
    "thunderbird": ("si", "thunderbird"),
    "obsidian": ("si", "obsidian"),
    "okular": ("ms", "picture_as_pdf", "DC2626"),
    "keepassxc": ("si", "keepassxc"),
    "gimp": ("si", "gimp"),
    "krita": ("si", "krita"),
    "inkscape": ("si", "inkscape"),
    "blender": ("si", "blender"),
    "kdenlive": ("si", "kdenlive"),
    "audacity": ("si", "audacity"),
    "handbrake": ("ms", "movie", "B45309"),
    "zed": ("si", "zedindustries"),
    "code": ("si", "vscodium"),
    "intellij": ("si", "intellijidea"),
    "pycharm": ("si", "pycharm"),
    "kate": ("ms", "edit_note", "2563EB"),
    "helix": ("si", "helix"),
    "neovim": ("si", "neovim"),
    "emacs": ("si", "gnuemacs"),
    "lapce": ("si", "lapce"),
    "godot": ("si", "godotengine"),
    "dbeaver": ("si", "dbeaver"),
    "git": ("si", "git"),
    "rust": ("si", "rust"),
    "java": ("si", "openjdk"),
    "node": ("si", "nodedotjs"),
    "python": ("si", "python"),
    "go": ("si", "go"),
    "dotnet": ("si", "dotnet"),
    "php": ("si", "php"),
    "cpp": ("si", "cplusplus"),
    "bun": ("si", "bun"),
    "deno": ("si", "deno"),
    "docker": ("si", "docker"),
    "lazygit": ("ms", "account_tree", "F05133"),
}

# black marks would vanish on the dark pages
BLACK = "26262B"


def fetch(url: str) -> str:
    for attempt in range(5):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read().decode()
        except OSError:
            if attempt == 4:
                raise
    raise AssertionError


def light(hex_color: str) -> bool:
    r, g, b = (int(hex_color[i : i + 2], 16) / 255 for i in (0, 2, 4))
    return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.62


def inner(svg: str) -> tuple[str, str]:
    view = re.search(r'viewBox="([^"]+)"', svg).group(1)
    body = re.sub(r"^.*?<svg[^>]*>|</svg>\s*$", "", svg, flags=re.S)
    body = re.sub(r"<title>.*?</title>", "", body, flags=re.S)
    return view, body


def tile(color: str, view: str, body: str) -> str:
    color = BLACK if color.upper() == "000000" else color
    ink = "#1B1B1F" if light(color) else "#FFFFFF"
    return (
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 96 96">'
        f'<rect width="96" height="96" rx="24" fill="#{color}"/>'
        f'<svg x="22" y="22" width="52" height="52" viewBox="{view}" fill="{ink}">{body}</svg>'
        "</svg>\n"
    )


def main() -> None:
    data = {icon["slug"]: icon for icon in json.loads(fetch(SIMPLE + "data/simple-icons.json"))}
    for old in HERE.glob("*.png"):
        old.unlink()
    for id, how in ICONS.items():
        if how[0] == "si":
            slug = how[1]
            view, body = inner(fetch(f"{SIMPLE}icons/{slug}.svg"))
            color = data[slug]["hex"]
        else:
            _, symbol, color = how
            view, body = inner(fetch(f"{SYMBOLS}{symbol}-fill.svg"))
        (HERE / f"{id}.svg").write_text(tile(color, view, body), encoding="utf-8")
        print(id)


if __name__ == "__main__":
    main()
