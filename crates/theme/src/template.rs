use std::collections::BTreeMap;
use std::fmt;

use crate::Color;

/// What is wrong with a template, and on which line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TemplateError {
    UnknownKey {
        line: usize,
        key: String,
    },
    BadFilter {
        line: usize,
        key: String,
        filter: String,
    },
}

impl fmt::Display for TemplateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TemplateError::UnknownKey { line, key } => write!(f, "line {line}: unknown key {key}"),
            TemplateError::BadFilter { line, key, filter } => {
                write!(f, "line {line}: bad filter \"{filter}\" on {key}")
            }
        }
    }
}

impl std::error::Error for TemplateError {}

/// Fills in every `{{key}}` and `{{key|filter|filter}}` from `palette`.
///
/// Filters change a color, left to right: `lighten:N` and `darken:N` mix in N percent of
/// white or black, `mix:<key>:N` N percent of another palette color. The last one may pick a
/// format instead: `bare` (d0bcff), `rgb` (208,188,255), `argb` (#ffd0bcff) or `alpha:XX`
/// (#d0bcffXX). Braces that hold anything else are left alone, they belong to the file.
pub fn render(template: &str, palette: &BTreeMap<String, String>) -> Result<String, TemplateError> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    let mut line = 1;

    while let Some(start) = rest.find("{{") {
        let (before, tag) = rest.split_at(start);
        line += before.matches('\n').count();
        out.push_str(before);

        let parsed = tag[2..]
            .find("}}")
            .and_then(|end| Some((end, parse_tag(&tag[2..2 + end])?)));
        let Some((end, (key, filters))) = parsed else {
            out.push_str("{{");
            rest = &tag[2..];
            continue;
        };

        let value = palette.get(key).ok_or_else(|| TemplateError::UnknownKey {
            line,
            key: key.to_string(),
        })?;
        let mut value = value.clone();
        for filter in filters {
            value = apply(&value, filter, palette).ok_or_else(|| TemplateError::BadFilter {
                line,
                key: key.to_string(),
                filter: filter.to_string(),
            })?;
        }
        out.push_str(&value);
        rest = &tag[2 + end + 2..];
    }

    out.push_str(rest);
    Ok(out)
}

// "key" or "key | filter | filter", spaces allowed around each part
fn parse_tag(inner: &str) -> Option<(&str, Vec<&str>)> {
    let mut parts = inner.split('|').map(str::trim);
    let key = parts.next()?;
    let word = |s: &str, extra: &str| {
        !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || extra.contains(c))
    };
    if !word(key, "_.") {
        return None;
    }
    let filters: Vec<&str> = parts.collect();
    filters.iter().all(|f| word(f, ":._")).then_some((key, filters))
}

fn apply(value: &str, filter: &str, palette: &BTreeMap<String, String>) -> Option<String> {
    let color: Color = value.parse().ok()?;
    let percent = |n: &str| n.parse::<u8>().ok().filter(|n| *n <= 100);

    let (name, arg) = filter.split_once(':').unwrap_or((filter, ""));
    Some(match (name, arg) {
        ("bare", "") => color.to_string()[1..].to_string(),
        ("rgb", "") => format!("{},{},{}", color.r, color.g, color.b),
        // a terminal's truecolor foreground, as fastfetch takes its colors
        ("ansi", "") => format!("38;2;{};{};{}", color.r, color.g, color.b),
        ("argb", "") => format!("#ff{}", &color.to_string()[1..]),
        ("alpha", a) if a.len() == 2 && a.bytes().all(|b| b.is_ascii_hexdigit()) => format!("{color}{a}"),
        ("lighten", n) => color.lighten(percent(n)?).to_string(),
        ("darken", n) => color.darken(percent(n)?).to_string(),
        ("mix", rest) => {
            let (key, n) = rest.rsplit_once(':')?;
            let other: Color = palette.get(key)?.parse().ok()?;
            color.mix(other, percent(n)?).to_string()
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette() -> BTreeMap<String, String> {
        [
            ("name", "Test"),
            ("colors.primary", "#6464c8"),
            ("colors.bg", "#000000"),
            ("tones.text", "#ffffff"),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect()
    }

    #[test]
    fn fills_in_keys() {
        let out = render("# {{name}}\nprimary = {{ colors.primary }}\n", &palette()).unwrap();
        assert_eq!(out, "# Test\nprimary = #6464c8\n");
    }

    #[test]
    fn formats() {
        let p = palette();
        assert_eq!(render("{{colors.primary|bare}}", &p).unwrap(), "6464c8");
        assert_eq!(render("{{colors.primary|rgb}}", &p).unwrap(), "100,100,200");
        assert_eq!(render("{{colors.primary|ansi}}", &p).unwrap(), "38;2;100;100;200");
        assert_eq!(render("{{colors.primary|argb}}", &p).unwrap(), "#ff6464c8");
        assert_eq!(render("{{colors.primary|alpha:80}}", &p).unwrap(), "#6464c880");
    }

    #[test]
    fn filters_chain_left_to_right() {
        let p = palette();
        assert_eq!(render("{{colors.primary|darken:50}}", &p).unwrap(), "#323264");
        assert_eq!(
            render("{{colors.primary | mix:tones.text:50 | bare}}", &p).unwrap(),
            "b2b2e4"
        );
        assert_eq!(
            render("{{colors.bg|lighten:100|rgb}}", &p).unwrap(),
            "255,255,255"
        );
    }

    #[test]
    fn leaves_foreign_braces_alone() {
        let p = palette();
        for text in [
            "{{ range .Items }}",
            "a {{ b",
            "{{}}",
            "{{ $x }} and }}",
            "{{name}",
        ] {
            assert_eq!(render(text, &p).unwrap(), text);
        }
        assert_eq!(
            render("{{ if }}{{name}}", &p).unwrap_err(),
            TemplateError::UnknownKey {
                line: 1,
                key: "if".into()
            }
        );
    }

    #[test]
    fn errors_name_the_line() {
        let p = palette();
        let err = render("a\nb {{name}}\nc {{colors.nope}}", &p).unwrap_err();
        assert_eq!(
            err,
            TemplateError::UnknownKey {
                line: 3,
                key: "colors.nope".into()
            }
        );
        assert_eq!(err.to_string(), "line 3: unknown key colors.nope");

        for filter in [
            "lighten:101",
            "lighten:x",
            "alpha:8",
            "alpha:zz",
            "mix:colors.nope:10",
            "mix:10",
            "shout",
            "bare:1",
        ] {
            let err = render(&format!("\n{{{{colors.primary|{filter}}}}}"), &p).unwrap_err();
            assert_eq!(
                err,
                TemplateError::BadFilter {
                    line: 2,
                    key: "colors.primary".into(),
                    filter: filter.into()
                },
                "{filter}"
            );
        }
        // a format leaves no color behind for the next filter
        assert!(render("{{colors.primary|bare|darken:10}}", &p).is_err());
        // and a filter on something that is not a color fails too
        assert!(render("{{name|darken:10}}", &p).is_err());
    }
}
