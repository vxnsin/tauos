//! How well a few typed letters fit a name.

/// Whether the letters of `query` occur in `text` in that order, whatever lies between
/// them, and how good the fit is: with the places of the letters that matched. Upper and
/// lower case are the same, spaces in the query are skipped.
///
/// A letter that matches counts 1; 3 more when it follows the one before it directly, 4
/// more at the start of a word. A long text loses a little.
pub fn fuzzy(query: &str, text: &str) -> Option<(f32, Vec<usize>)> {
    let letters: Vec<char> = text.chars().collect();
    let lower: Vec<char> = letters
        .iter()
        .flat_map(|letter| letter.to_lowercase().next())
        .collect();
    let mut score = 0.0;
    let mut places = Vec::new();
    let mut from = 0;
    for wanted in query.chars().filter(|letter| !letter.is_whitespace()) {
        let wanted = wanted.to_lowercase().next().unwrap_or(wanted);
        let found = (from..lower.len()).find(|at| lower[*at] == wanted)?;
        score += 1.0;
        if places.last().is_some_and(|last| *last + 1 == found) {
            score += 3.0;
        }
        if found == 0 || letters[found - 1] == ' ' {
            score += 4.0;
        }
        places.push(found);
        from = found + 1;
    }
    Some((score - 0.02 * letters.len() as f32, places))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_in_order_match_and_runs_and_word_starts_count_more() {
        let (score, places) = fuzzy("fi", "Firefox").unwrap();
        assert_eq!(places, [0, 1]);
        // 1 + 4 for the start, 1 + 3 for the run, less 7 letters
        assert!((score - (9.0 - 0.14)).abs() < 0.001);
        assert_eq!(fuzzy("ff", "Firefox").unwrap().1, [0, 4]);
        assert_eq!(fuzzy("xf", "Firefox"), None);
        assert_eq!(fuzzy("", "Firefox").unwrap().1, Vec::<usize>::new());
        // a space in what is typed is no letter to look for, and the first fit is taken
        assert_eq!(fuzzy("v s", "Visual Studio").unwrap().1, [0, 2]);
        assert_eq!(fuzzy("v st", "Visual Studio").unwrap().1, [0, 2, 8]);
        let start = fuzzy("st", "Steam").unwrap().0;
        let inside = fuzzy("st", "Lutris test").unwrap().0;
        assert!(start > inside);
    }
}
