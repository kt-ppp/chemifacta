//! Filling of save-data originals.
//!
//! Some crates write fixed Japanese originals into save data (research
//! notebook notes, evidence rationales, ledger descriptions, generated
//! orders). Those originals live in each crate's `saved` module and never
//! change, so old saves and new records stay comparable; the game shows them
//! through `game/scripts/saved_text.gd`, which maps every original (and every
//! `{name}` template here) to catalog wording. Templates use named
//! placeholders so the same literal can be recognised on the display side.

/// Replace each `{name}` of `template` with its value, in one pass.
///
/// Values are inserted as given (never re-scanned), and a placeholder without
/// a value is kept as written.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find('{') {
        output.push_str(&rest[..start]);
        rest = &rest[start..];
        let Some(end) = rest.find('}') else { break };
        let name = &rest[1..end];
        match values.iter().find(|(written, _)| *written == name) {
            Some((_, value)) => output.push_str(value),
            None => output.push_str(&rest[..=end]),
        }
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    output
}

#[cfg(test)]
mod tests {
    use super::fill;

    #[test]
    fn fills_named_placeholders_once() {
        assert_eq!(
            fill("{a} and {b} and {a}", &[("a", "{b}"), ("b", "2")]),
            "{b} and 2 and {b}"
        );
        assert_eq!(fill("{missing} x", &[]), "{missing} x");
        assert_eq!(fill("no braces", &[("a", "1")]), "no braces");
        assert_eq!(fill("open { brace", &[]), "open { brace");
    }
}
