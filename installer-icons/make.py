#!/usr/bin/env python3
"""Writes the installer's program icons as SVG: each program's own icon where one is
published as SVG, from dashboard-icons or the program's own repository. A program
without one gets a tile in a color of its own with a mark from Simple Icons (CC0) or a
symbol from Material Symbols (Apache 2.0).

    python3 installer-icons/make.py

Fetches from jsdelivr and GitLab, so it needs the network. The SVGs it writes are
committed.
"""

import json
import re
import urllib.request
from pathlib import Path

HERE = Path(__file__).resolve().parent
GH = "https://cdn.jsdelivr.net/gh/"
DASH = GH + "homarr-labs/dashboard-icons@main/svg/"
BREEZE = GH + "KDE/breeze-icons@master/icons/apps/48/"
SIMPLE = "https://cdn.jsdelivr.net/npm/simple-icons@16/"
SYMBOLS = "https://cdn.jsdelivr.net/npm/@material-symbols/svg-400@0.40/rounded/"

# where a program's own icon may be, the first that answers wins
ORIGINAL = {
    "steam": [DASH + "steam.svg"],
    "alacritty": [GH + "alacritty/alacritty@master/extra/logo/alacritty-term.svg"],
    "kitty": [GH + "kovidgoyal/kitty@master/logo/kitty.svg"],
    "ghostty": [DASH + "ghostty.svg"],
    "firefox": [DASH + "firefox.svg"],
    "chromium": [DASH + "chromium.svg"],
    "vivaldi": [DASH + "vivaldi.svg"],
    "librewolf": [DASH + "librewolf.svg"],
    "heroic": [
        GH + "Heroic-Games-Launcher/HeroicGamesLauncher@main/public/icon.svg",
        GH + "Heroic-Games-Launcher/HeroicGamesLauncher@main/src/frontend/assets/heroic-icon.svg",
    ],
    "lutris": [GH + "lutris/lutris@master/share/icons/hicolor/scalable/apps/net.lutris.Lutris.svg"],
    "prismlauncher": [GH + "PrismLauncher/PrismLauncher@develop/program_info/org.prismlauncher.PrismLauncher.svg"],
    "lact": [DASH + "lact.svg"],
    "discord": [DASH + "discord.svg"],
    "vesktop": [GH + "Vencord/Vesktop@main/static/icon.svg", GH + "Vencord/Vesktop@main/build/icon.svg"],
    "telegram": [DASH + "telegram.svg"],
    "signal": [DASH + "signal.svg"],
    "spotify": [DASH + "spotify.svg"],
    "mpv": [GH + "mpv-player/mpv@master/etc/mpv-gradient.svg", GH + "mpv-player/mpv@master/etc/mpv.svg"],
    "vlc": [
        GH + "videolan/vlc@master/share/icons/svg/vlc.svg",
        GH + "videolan/vlc@master/share/icons/scalable/vlc.svg",
        BREEZE + "vlc.svg",
    ],
    "obs": [
        GH + "obsproject/obs-studio@master/frontend/cmake/linux/icons/obs-logo-scalable.svg",
        GH + "obsproject/obs-studio@master/UI/cmake/linux/icons/obs-logo-scalable.svg",
    ],
    "easyeffects": [
        GH + "wwmm/easyeffects@master/data/com.github.wwmm.easyeffects.svg",
        GH + "wwmm/easyeffects@master/data/icons/com.github.wwmm.easyeffects.svg",
    ],
    "openrgb": [
        "https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/qt/OpenRGB.svg",
        "https://gitlab.com/CalcProgrammer1/OpenRGB/-/raw/master/qt/org.openrgb.OpenRGB.svg",
    ],
    "piper": [GH + "libratbag/piper@master/data/org.freedesktop.Piper.svg"],
    "libreoffice": [DASH + "libreoffice-light.svg"],
    "thunderbird": [DASH + "thunderbird.svg"],
    "obsidian": [DASH + "obsidian.svg"],
    "okular": [BREEZE + "okular.svg"],
    "keepassxc": [DASH + "keepassxc.svg"],
    "gimp": [DASH + "gimp.svg"],
    "krita": [BREEZE + "krita.svg", BREEZE + "calligrakrita.svg"],
    "inkscape": ["https://gitlab.com/inkscape/inkscape/-/raw/master/share/branding/inkscape.svg", BREEZE + "inkscape.svg"],
    "blender": [DASH + "blender.svg"],
    "kdenlive": [BREEZE + "kdenlive.svg"],
    "audacity": [DASH + "audacity.svg"],
    "handbrake": [DASH + "handbrake.svg"],
    "zed": [GH + "zed-industries/zed@main/crates/zed/resources/app-icon.svg"],
    "code": [DASH + "vscode.svg"],
    "intellij": [DASH + "intellij.svg"],
    "kate": [BREEZE + "kate.svg"],
    "helix": [DASH + "helix.svg"],
    "neovim": [DASH + "neovim.svg"],
    "emacs": [DASH + "emacs.svg"],
    "godot": [DASH + "godot.svg"],
    "git": [DASH + "git.svg"],
    "rust": [DASH + "rust-dark.svg", DASH + "rust.svg"],
    "java": [DASH + "java.svg"],
    "node": [DASH + "nodejs.svg"],
    "python": [DASH + "python.svg"],
    "go": [DASH + "go.svg"],
    "dotnet": [DASH + "dotnet.svg"],
    "php": [DASH + "php.svg"],
    "cpp": [DASH + "cpp.svg"],
    "deno": [DASH + "deno-light.svg", DASH + "deno.svg"],
    "lazygit": [GH + "jesseduffield/lazygit@master/assets/logo.svg"],
}

# for programs without an icon of their own: ("si", slug) or ("ms", symbol, color)
TILE = {
    "millennium": ("ms", "brush", "8B5CF6"),
    "proton-ge": ("ms", "sports_esports", "C2410C"),
    "protontricks": ("ms", "build", "6B7280"),
    "spicetify": ("ms", "music_note", "1DB954"),
    "glint": ("ms", "wallpaper", "D946EF"),
    "goxlr": ("ms", "tune", "111827"),
    "channels": ("ms", "call_split", "14B8A6"),
    "pycharm": ("si", "pycharm"),
    "dbeaver": ("si", "dbeaver"),
    "bun": ("si", "bun"),
    "docker": ("si", "docker"),
    "zed": ("si", "zedindustries"),
    "lazygit": ("ms", "account_tree", "F05133"),
    "openrgb": ("ms", "lightbulb", "EC4899"),
    "easyeffects": ("ms", "graphic_eq", "0EA5E9"),
    "heroic": ("si", "heroicgameslauncher"),
    "vesktop": ("ms", "forum", "8C7AE6"),
    "wine": ("si", "wine"),
    "lapce": ("si", "lapce"),
    "vlc": ("si", "vlcmediaplayer"),
    "obs": ("si", "obsstudio"),
    "piper": ("ms", "mouse", "475569"),
    "krita": ("si", "krita"),
    "kate": ("ms", "edit_note", "2563EB"),
    "okular": ("ms", "picture_as_pdf", "DC2626"),
    "kdenlive": ("si", "kdenlive"),
    "inkscape": ("si", "inkscape"),
    "mpv": ("si", "mpv"),
    "prismlauncher": ("ms", "deployed_code", "3F8E3A"),
    "lutris": ("si", "lutris"),
    "kitty": ("si", "kitty"),
}

# black marks would vanish on the dark pages
BLACK = "26262B"


def fetch(url: str) -> str | None:
    for attempt in range(4):
        try:
            with urllib.request.urlopen(url, timeout=60) as response:
                return response.read().decode()
        except urllib.error.HTTPError:
            return None
        except OSError:
            if attempt == 3:
                raise
    return None


def raw(url: str) -> str | None:
    """The same file straight from GitHub, for a jsdelivr link."""
    match = re.match(re.escape(GH) + r"([^/]+/[^@]+)@([^/]+)/(.+)", url)
    if not match:
        return None
    repo, branch, path = match.groups()
    return f"https://raw.githubusercontent.com/{repo}/{branch}/{path}"


def is_svg(text: str | None) -> bool:
    return bool(text) and "<svg" in text[:2000] and "</svg>" in text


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


def made(id: str, data: dict) -> str:
    how = TILE[id]
    if how[0] == "si":
        view, body = inner(fetch(f"{SIMPLE}icons/{how[1]}.svg"))
        return tile(data[how[1]]["hex"], view, body)
    _, symbol, color = how
    view, body = inner(fetch(f"{SYMBOLS}{symbol}-fill.svg"))
    return tile(color, view, body)


def main() -> None:
    data = {icon["slug"]: icon for icon in json.loads(fetch(SIMPLE + "data/simple-icons.json"))}
    for old in HERE.glob("*.png"):
        old.unlink()
    ids = list(dict.fromkeys([*ORIGINAL, *TILE]))
    for id in ids:
        # jsdelivr first, GitHub itself when jsdelivr has no copy
        urls = [
            mirror
            for url in ORIGINAL.get(id, [])
            for mirror in (url, raw(url))
            if mirror
        ]
        found = next((text for url in urls if is_svg(text := fetch(url))), None)
        if found:
            (HERE / f"{id}.svg").write_text(found, encoding="utf-8")
            print(f"{id}: own")
        else:
            (HERE / f"{id}.svg").write_text(made(id, data), encoding="utf-8")
            print(f"{id}: tile")


if __name__ == "__main__":
    main()
