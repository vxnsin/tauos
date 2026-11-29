//! The launcher's calculator: digits, `+ - * / % ^` and brackets.

/// The value of a calculation, or nothing when the text is not one. A comma is a decimal
/// point, `^` a power, `%` the remainder.
pub fn value(text: &str) -> Option<f64> {
    let letters: Vec<char> = text
        .chars()
        .filter(|letter| !letter.is_whitespace())
        .map(|letter| if letter == ',' { '.' } else { letter })
        .collect();
    if letters.is_empty() {
        return None;
    }
    let mut at = 0;
    let value = sum(&letters, &mut at)?;
    (at == letters.len() && value.is_finite()).then(|| (value * 1e10).round() / 1e10)
}

fn sum(letters: &[char], at: &mut usize) -> Option<f64> {
    let mut value = product(letters, at)?;
    while let Some(sign) = letters.get(*at).filter(|sign| matches!(sign, '+' | '-')) {
        *at += 1;
        let next = product(letters, at)?;
        value = if *sign == '+' { value + next } else { value - next };
    }
    Some(value)
}

fn product(letters: &[char], at: &mut usize) -> Option<f64> {
    let mut value = power(letters, at)?;
    while let Some(sign) = letters.get(*at).filter(|sign| matches!(sign, '*' | '/' | '%')) {
        *at += 1;
        let next = power(letters, at)?;
        value = match sign {
            '*' => value * next,
            '/' => value / next,
            _ => value % next,
        };
    }
    Some(value)
}

/// `2^3^2` is 2 to the power of 9: the right one first.
fn power(letters: &[char], at: &mut usize) -> Option<f64> {
    let base = signed(letters, at)?;
    if letters.get(*at) == Some(&'^') {
        *at += 1;
        return Some(base.powf(power(letters, at)?));
    }
    Some(base)
}

fn signed(letters: &[char], at: &mut usize) -> Option<f64> {
    match letters.get(*at)? {
        '-' => {
            *at += 1;
            Some(-signed(letters, at)?)
        }
        '+' => {
            *at += 1;
            signed(letters, at)
        }
        '(' => {
            *at += 1;
            let value = sum(letters, at)?;
            (letters.get(*at) == Some(&')')).then(|| *at += 1)?;
            Some(value)
        }
        _ => {
            let start = *at;
            while letters
                .get(*at)
                .is_some_and(|letter| letter.is_ascii_digit() || *letter == '.')
            {
                *at += 1;
            }
            letters[start..*at].iter().collect::<String>().parse().ok()
        }
    }
}

/// A value the way it is shown: whole numbers without a point.
pub fn shown(value: f64) -> String {
    if value == value.trunc() && value.abs() < 1e15 {
        format!("{value:.0}")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_calculates_what_a_pocket_calculator_does() {
        assert_eq!(value("1 + 2 * 3"), Some(7.0));
        assert_eq!(value("(1 + 2) * 3"), Some(9.0));
        assert_eq!(value("2^3^2"), Some(512.0));
        assert_eq!(value("-2^2"), Some(4.0));
        assert_eq!(value("10 % 4"), Some(2.0));
        assert_eq!(value("1,5 + 1.5"), Some(3.0));
        assert_eq!(value("0.1 + 0.2"), Some(0.3));
        assert_eq!(value("2 * (3 + 4) - 6 / 4"), Some(12.5));
        assert_eq!(shown(7.0), "7");
        assert_eq!(shown(12.5), "12.5");
    }

    #[test]
    fn what_is_no_calculation_has_no_value() {
        for text in ["", "hello", "1 +", "(1 + 2", "1 / 0", "1..2", "rm -rf"] {
            assert_eq!(value(text), None, "{text}");
        }
    }
}
