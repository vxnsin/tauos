//! Lua source for `eval`, put together safely.

/// A Lua string literal with that content, whatever the content is.
pub fn string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\0' => out.push_str("\\0"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A window by its address, the way dispatchers want it named.
pub fn window(address: &str) -> String {
    string(&format!("address:{address}"))
}

/// Moves a window to a place on the screen, or by a step with `relative`.
pub fn move_window(address: &str, x: i64, y: i64, relative: bool) -> String {
    format!(
        "hl.dispatch(hl.dsp.window.move({{ x = {x}, y = {y}, relative = {relative}, window = {} }}))",
        window(address)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_cannot_break_out() {
        assert_eq!(string("plain"), "\"plain\"");
        assert_eq!(string("a \"b\" \\ c\n"), "\"a \\\"b\\\" \\\\ c\\n\"");
        assert_eq!(string("]] os.exit() --"), "\"]] os.exit() --\"");
    }

    #[test]
    fn moves() {
        assert_eq!(
            move_window("0x55d0", -960, 0, true),
            "hl.dispatch(hl.dsp.window.move({ x = -960, y = 0, relative = true, window = \"address:0x55d0\" }))"
        );
    }
}
