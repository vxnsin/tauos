//! The boot menu: what each bootloader is told, and its look in the colors of the theme
//! that was picked. Limine and GRUB can be themed; systemd-boot draws plain text and has
//! nothing to set.

mod art;

use tau_theme::{Color, Tones};

/// The tones a boot menu is drawn in: the picked colors, the theme of that name, or the
/// default theme's when its file cannot be read.
pub fn tones(theme: &str, picks: Option<&tau_theme::Picks>) -> Tones {
    if let Some(picks) = picks {
        return tau_theme::Theme::custom(picks).tones;
    }
    tau_config::Paths::from_env()
        .and_then(|paths| tau_theme::Theme::find(&paths.theme_dirs(), theme).ok())
        .map_or_else(
            || tau_theme::Theme::custom(&tau_theme::Picks::default()).tones,
            |theme| theme.tones,
        )
}

/// `rrggbb`, the way Limine writes a color.
fn bare(color: Color) -> String {
    color.to_string().trim_start_matches('#').to_string()
}

/// Where Limine's wallpaper lives, seen from the installed system.
pub const LIMINE_WALLPAPER: &str = "/boot/limine/wallpaper.png";

/// Limine's wallpaper: the mark in a glow, which Limine puts in the middle of a screen
/// filled with the page color, under the entries.
pub fn limine_wallpaper(tones: &Tones) -> Vec<u8> {
    let picture = art::emblem(tones);
    png(picture.width, picture.height, &picture.rgba())
}

/// `/boot/limine.conf`: one entry, and the menu in the theme's colors over its wallpaper.
pub fn limine_conf(tones: &Tones, kernel: &str, cmdline: &str) -> String {
    let list = |colors: [Color; 8]| colors.map(bare).join(";");
    // black, red, green, brown, blue, magenta, cyan, grey; then the bright ones
    let palette = list([
        tones.page,
        tones.error,
        tones.ok,
        tones.tertiary,
        tones.secondary,
        tones.tertiary,
        tones.primary,
        tones.dim,
    ]);
    let bright = list([
        tones.high,
        tones.error,
        tones.ok,
        tones.tertiary,
        tones.secondary,
        tones.tertiary,
        tones.primary,
        tones.text,
    ]);
    format!(
        "timeout: 3\n\
         interface_branding: TauOS\n\
         interface_branding_colour: {primary}\n\
         interface_help_colour: {dim}\n\
         interface_help_colour_bright: {primary}\n\
         term_palette: {palette}\n\
         term_palette_bright: {bright}\n\
         wallpaper: boot():{wallpaper}\n\
         wallpaper_style: centered\n\
         backdrop: {page}\n\
         term_background: ff{page}\n\
         term_foreground: {text}\n\
         term_background_bright: {high}\n\
         term_foreground_bright: {primary}\n\
         term_margin: 48\n\
         term_margin_gradient: 0\n\
         \n\
         /TauOS\n    protocol: linux\n    path: boot():/vmlinuz-{kernel}\n    cmdline: {cmdline}\n    module_path: boot():/initramfs-{kernel}.img\n",
        primary = bare(tones.primary),
        dim = bare(tones.dim),
        page = bare(tones.page),
        text = bare(tones.text),
        high = bare(tones.high),
        wallpaper = LIMINE_WALLPAPER.trim_start_matches("/boot"),
    )
}

/// Where GRUB's theme lives, seen from the installed system.
pub const GRUB_THEME: &str = "/boot/grub/themes/tauos";

/// `/boot/grub/grub.cfg`: one entry, drawn with the theme. `/boot` is the partition GRUB
/// starts from, so paths are named from its top.
pub fn grub_cfg(kernel: &str, cmdline: &str) -> String {
    format!(
        "set timeout=3\n\
         set default=0\n\
         \n\
         insmod part_gpt\n\
         insmod fat\n\
         insmod all_video\n\
         insmod gfxterm\n\
         insmod gfxmenu\n\
         insmod png\n\
         loadfont $prefix/themes/tauos/title.pf2\n\
         loadfont $prefix/themes/tauos/text.pf2\n\
         loadfont $prefix/themes/tauos/small.pf2\n\
         set gfxmode=auto\n\
         terminal_output gfxterm\n\
         set theme=$prefix/themes/tauos/theme.txt\n\
         export theme\n\
         \n\
         menuentry \"TauOS\" {{\n    linux /vmlinuz-{kernel} {cmdline}\n    initrd /initramfs-{kernel}.img\n}}\n"
    )
}

/// `/etc/default/grub`, for whoever makes the menu anew with `grub-mkconfig` later: the
/// same theme and the same kernel parameters.
pub fn grub_default(cmdline: &str) -> String {
    format!(
        "GRUB_DEFAULT=0\nGRUB_TIMEOUT=3\nGRUB_DISTRIBUTOR=\"TauOS\"\nGRUB_CMDLINE_LINUX=\"{}\"\nGRUB_CMDLINE_LINUX_DEFAULT=\"\"\nGRUB_GFXMODE=auto\nGRUB_TERMINAL_OUTPUT=gfxterm\nGRUB_THEME=\"{GRUB_THEME}/theme.txt\"\nGRUB_DISABLE_OS_PROBER=true\n",
        cmdline.replace('"', "\\\"")
    )
}

/// The three fonts the theme uses, as (file, the family it is made under, size, the font
/// file it is made from). GRUB knows each as "family Regular size".
pub const GRUB_FONTS: [(&str, &str, &str, &str); 3] = [
    (
        "title.pf2",
        "TauOS Title",
        "34",
        "/usr/share/fonts/TTF/Rubik-Regular.ttf",
    ),
    (
        "text.pf2",
        "TauOS Text",
        "18",
        "/usr/share/fonts/TTF/Rubik-Regular.ttf",
    ),
    (
        "small.pf2",
        "TauOS Small",
        "14",
        "/usr/share/fonts/TTF/Rubik-Regular.ttf",
    ),
];

/// The name GRUB has for one of [`GRUB_FONTS`].
fn grub_font(family: &str) -> String {
    let size = GRUB_FONTS
        .iter()
        .find(|(_, name, ..)| *name == family)
        .map_or("14", |(_, _, size, _)| size);
    format!("{family} Regular {size}")
}

/// How tall a line of GRUB's menu is; the pill behind the picked one is as tall.
const ITEM: u32 = 44;

/// How wide and tall the mark is on GRUB's screen.
const GRUB_MARK: u32 = 112;

/// GRUB's `theme.txt`: on a faint glow the mark and the name, the entries under them with
/// a pill on the picked one, and the seconds that are left. All of it is placed from the
/// middle of the screen, so it stays together on a small one.
pub fn grub_theme(tones: &Tones) -> String {
    format!(
        "desktop-color: \"{page}\"\n\
         desktop-image: \"background.png\"\n\
         desktop-image-scale-method: \"stretch\"\n\
         title-text: \"\"\n\
         terminal-font: \"{small}\"\n\
         \n\
         + image {{\n    left = 50%-{half_mark}\n    top = 50%-236\n    width = {GRUB_MARK}\n    height = {GRUB_MARK}\n    file = \"mark.png\"\n}}\n\
         \n\
         + label {{\n    left = 50%-240\n    top = 50%-112\n    width = 480\n    align = \"center\"\n    text = \"TauOS\"\n    font = \"{title}\"\n    color = \"{text_color}\"\n}}\n\
         \n\
         + boot_menu {{\n    left = 50%-240\n    top = 50%-40\n    width = 480\n    height = 156\n    item_font = \"{text}\"\n    item_color = \"{dim}\"\n    selected_item_color = \"{on_primary}\"\n    item_height = {ITEM}\n    item_padding = 0\n    item_spacing = 8\n    icon_width = 0\n    icon_height = 0\n    item_icon_space = 0\n    selected_item_pixmap_style = \"select_*.png\"\n    scrollbar = false\n}}\n\
         \n\
         + label {{\n    id = \"__timeout__\"\n    left = 50%-240\n    top = 50%+140\n    width = 480\n    align = \"center\"\n    text = \"starts in %d s\"\n    font = \"{small}\"\n    color = \"{primary}\"\n}}\n\
         \n\
         + label {{\n    left = 50%-240\n    top = 50%+168\n    width = 480\n    align = \"center\"\n    text = \"enter starts · e changes the entry · c opens a console\"\n    font = \"{small}\"\n    color = \"{dim}\"\n}}\n",
        page = tones.page,
        primary = tones.primary,
        text_color = tones.text,
        dim = tones.dim,
        half_mark = GRUB_MARK / 2,
        on_primary = tones.on_primary,
        title = grub_font("TauOS Title"),
        text = grub_font("TauOS Text"),
        small = grub_font("TauOS Small"),
    )
}

/// The pill behind the picked entry, in the three pieces GRUB puts together: a round left
/// end, a middle it stretches, a round right end.
fn grub_pill(tones: &Tones) -> [(&'static str, Vec<u8>); 3] {
    let radius = ITEM as f32 / 2.0;
    let color = tones.primary;
    // how much of a pixel lies inside the circle around (center, radius), from 0 to 255
    let covered = |x: u32, y: u32, center: f32| -> u8 {
        let mut inside = 0;
        for sub_y in 0..4 {
            for sub_x in 0..4 {
                let dx = x as f32 + (sub_x as f32 + 0.5) / 4.0 - center;
                let dy = y as f32 + (sub_y as f32 + 0.5) / 4.0 - radius;
                if dx * dx + dy * dy <= radius * radius {
                    inside += 1;
                }
            }
        }
        (inside * 255 / 16) as u8
    };
    let end = |center: f32| {
        let half = ITEM / 2;
        let mut pixels = Vec::with_capacity((half * ITEM * 4) as usize);
        for y in 0..ITEM {
            for x in 0..half {
                pixels.extend([color.r, color.g, color.b, covered(x, y, center)]);
            }
        }
        png(half, ITEM, &pixels)
    };
    let middle: Vec<u8> = (0..ITEM).flat_map(|_| [color.r, color.g, color.b, 255]).collect();
    [
        ("select_w.png", end(radius)),
        ("select_c.png", png(1, ITEM, &middle)),
        ("select_e.png", end(0.0)),
    ]
}

/// Every picture GRUB's theme names: the pill, the glow behind everything, the mark.
pub fn grub_pictures(tones: &Tones) -> Vec<(&'static str, Vec<u8>)> {
    let backdrop = art::backdrop(tones);
    let mark = art::mark(tones, GRUB_MARK);
    let mut pictures = grub_pill(tones).to_vec();
    pictures.push((
        "background.png",
        png(backdrop.width, backdrop.height, &backdrop.rgba()),
    ));
    pictures.push(("mark.png", png(mark.width, mark.height, &mark.rgba())));
    pictures
}

/// `/boot/loader/loader.conf` for systemd-boot.
pub fn loader_conf() -> String {
    "default tauos.conf\ntimeout 3\nconsole-mode max\neditor no\n".to_string()
}

/// `/boot/loader/entries/tauos.conf` for systemd-boot.
pub fn loader_entry(kernel: &str, cmdline: &str) -> String {
    format!("title   TauOS\nlinux   /vmlinuz-{kernel}\ninitrd  /initramfs-{kernel}.img\noptions {cmdline}\n")
}

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xedb8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in bytes {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

/// A PNG file of `width` by `height` pixels given as red, green, blue, alpha. Not
/// compressed: the pictures made here are a few thousand bytes.
pub fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    assert_eq!(rgba.len(), (width * height * 4) as usize);
    // every row starts with a byte that says it is not filtered
    let mut rows = Vec::with_capacity(rgba.len() + height as usize);
    for row in rgba.chunks((width * 4) as usize) {
        rows.push(0);
        rows.extend_from_slice(row);
    }
    // zlib around stored blocks of at most 65535 bytes
    let mut packed = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = rows.chunks(65535).collect();
    for (index, block) in blocks.iter().enumerate() {
        packed.push(u8::from(index + 1 == blocks.len()));
        packed.extend((block.len() as u16).to_le_bytes());
        packed.extend((!(block.len() as u16)).to_le_bytes());
        packed.extend_from_slice(block);
    }
    packed.extend(adler32(&rows).to_be_bytes());

    let mut file = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut chunk = |kind: &[u8; 4], data: &[u8]| {
        file.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        file.extend_from_slice(&body);
        file.extend(crc32(&body).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend(width.to_be_bytes());
    header.extend(height.to_be_bytes());
    // eight bits a channel, with alpha, nothing special
    header.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &packed);
    chunk(b"IEND", &[]);
    file
}

/// Bytes as base64, for a file that is written through a command's input.
pub fn base64(bytes: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let all = u32::from(group[0]) << 16
            | u32::from(group.get(1).copied().unwrap_or(0)) << 8
            | u32::from(group.get(2).copied().unwrap_or(0));
        for place in 0..4 {
            if place <= group.len() {
                out.push(LETTERS[(all >> (18 - 6 * place) & 63) as usize] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nebula() -> Tones {
        tau_theme::Theme::custom(&tau_theme::Picks::default()).tones
    }

    #[test]
    fn checksums_and_base64_are_the_known_ones() {
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn a_png_has_its_three_parts_and_the_pixels_in_it() {
        let file = png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]);
        assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&file[12..16], b"IHDR");
        assert_eq!(&file[16..24], &[0, 0, 0, 2, 0, 0, 0, 1]);
        let at = |kind: &[u8]| file.windows(4).position(|window| window == kind);
        let (data, end) = (at(b"IDAT").unwrap(), at(b"IEND").unwrap());
        assert!(data < end);
        // zlib header, one last stored block of nine bytes, then the row
        assert_eq!(&file[data + 4..data + 11], &[0x78, 0x01, 1, 9, 0, 0xf6, 0xff]);
        assert_eq!(&file[data + 11..data + 20], &[0, 255, 0, 0, 255, 0, 0, 255, 128]);
        assert_eq!(file.len(), end + 8);
    }

    #[test]
    fn the_pill_is_round_at_its_ends_and_full_in_the_middle() {
        let tones = nebula();
        let [left, middle, right] = grub_pill(&tones);
        assert_eq!(
            (left.0, middle.0, right.0),
            ("select_w.png", "select_c.png", "select_e.png")
        );
        // 22 by 44 pixels and 1 by 44, uncompressed
        assert_eq!(&left.1[16..24], &[0, 0, 0, 22, 0, 0, 0, 44]);
        assert_eq!(&middle.1[16..24], &[0, 0, 0, 1, 0, 0, 0, 44]);
        assert_eq!(left.1.len(), right.1.len());
        assert_ne!(left.1, right.1);
    }

    #[test]
    fn the_pictures_are_the_ones_the_menus_name() {
        let tones = nebula();
        let size = |file: &[u8]| {
            assert_eq!(&file[..8], b"\x89PNG\r\n\x1a\n");
            let number = |at: usize| u32::from_be_bytes(file[at..at + 4].try_into().unwrap());
            (number(16), number(20))
        };
        let theme = grub_theme(&tones);
        let pictures = grub_pictures(&tones);
        let names: Vec<&str> = pictures.iter().map(|(name, _)| *name).collect();
        assert_eq!(
            names,
            [
                "select_w.png",
                "select_c.png",
                "select_e.png",
                "background.png",
                "mark.png"
            ]
        );
        for (name, _) in &pictures[3..] {
            assert!(theme.contains(&format!("\"{name}\"")), "{name} is named");
        }
        assert_eq!(size(&pictures[3].1), (480, 270));
        assert_eq!(size(&pictures[4].1), (GRUB_MARK, GRUB_MARK));
        assert_eq!(size(&limine_wallpaper(&tones)), (360, 360));
        // another theme, other pictures
        let ember = tau_theme::Theme::custom(&tau_theme::Picks {
            primary: "#f08a3c".parse().unwrap(),
            ..tau_theme::Picks::default()
        })
        .tones;
        assert_ne!(limine_wallpaper(&ember), limine_wallpaper(&tones));
    }

    #[test]
    fn each_menu_is_told_the_kernel_and_drawn_in_the_theme() {
        let tones = nebula();
        let limine = limine_conf(&tones, "linux", "root=PARTUUID=abc rw quiet");
        assert!(limine.starts_with("timeout: 3\ninterface_branding: TauOS\n"));
        assert!(limine.contains(&format!("term_foreground: {}\n", bare(tones.text))));
        assert!(limine.contains(&format!(
            "wallpaper: boot():/limine/wallpaper.png\nwallpaper_style: centered\nbackdrop: {page}\nterm_background: ff{page}\n",
            page = bare(tones.page)
        )));
        assert!(limine.contains("term_margin_gradient: 0\n"));
        assert_eq!(limine.matches(';').count(), 14, "two palettes of eight colors");
        assert!(limine.ends_with(
            "/TauOS\n    protocol: linux\n    path: boot():/vmlinuz-linux\n    cmdline: root=PARTUUID=abc rw quiet\n    module_path: boot():/initramfs-linux.img\n"
        ));

        let grub = grub_cfg("linux-zen", "root=PARTUUID=abc rw");
        assert!(grub.contains("menuentry \"TauOS\" {\n    linux /vmlinuz-linux-zen root=PARTUUID=abc rw\n    initrd /initramfs-linux-zen.img\n}\n"));
        assert!(grub.contains("set theme=$prefix/themes/tauos/theme.txt\n"));
        let theme = grub_theme(&tones);
        assert!(theme.starts_with(&format!("desktop-color: \"{}\"\n", tones.page)));
        assert!(theme.contains("selected_item_pixmap_style = \"select_*.png\""));
        for (_, name, size, _) in GRUB_FONTS {
            assert!(
                theme.contains(&format!("\"{name} Regular {size}\"")),
                "{name} is used"
            );
        }
        assert!(theme.contains("id = \"__timeout__\""));
        assert!(theme.contains("desktop-image: \"background.png\"\n"));
        assert!(theme.contains("    left = 50%-56\n    top = 50%-236\n    width = 112\n    height = 112\n    file = \"mark.png\"\n"));
        assert!(grub_default("a \"b\"").contains("GRUB_CMDLINE_LINUX=\"a \\\"b\\\"\"\n"));

        assert_eq!(
            loader_entry("linux", "root=PARTUUID=abc rw"),
            "title   TauOS\nlinux   /vmlinuz-linux\ninitrd  /initramfs-linux.img\noptions root=PARTUUID=abc rw\n"
        );
        assert!(loader_conf().starts_with("default tauos.conf\n"));
    }
}
