//! On-screen wording owned by the Godot catalog `game/text/ja.csv`.
//!
//! The adapter used to embed Japanese literals. They now live only in the
//! catalog under `RUST_*` keys, embedded at build time (`include_str!` makes
//! cargo rebuild when the CSV changes) and resolved here, so the adapter
//! returns exactly the text Godot would show for the same key.
//!
//! Lookup is locale-free: the `ja` column is the only one read. Supporting
//! another locale needs a locale selector here (see docs/text/validation.md).
//!
//! A key missing from the catalog resolves to the key itself so that tests,
//! and the screen, expose the omission instead of showing a blank.

use std::collections::HashMap;
use std::sync::OnceLock;

const CATALOG: &str = include_str!("../../../game/text/ja.csv");

/// Text the adapter writes into save data: research-notebook record metadata
/// and ledger descriptions. These are fixed originals, deliberately not
/// catalog wording, so saves, replays and the research rules that compare
/// record methods ("same method") do not change when the catalog is
/// rewritten. Screens show them through `game/scripts/saved_text.gd`, which
/// maps each original to its catalog key (`saved_text.*`).
pub(crate) mod saved {
    pub(crate) const RECOVERY_PURPOSE: &str = "アンモニアの回収";
    pub(crate) const RECOVERY_METHOD_TITRATION: &str = "滴定する";
    pub(crate) const RECOVERY_METHOD_TEST_TOWER: &str = "小型の試験塔";
    pub(crate) const SULFURIC_PURPOSE: &str = "硫酸の製造";
    pub(crate) const SULFURIC_METHOD_BELL_JAR: &str = "ガラス鐘の中で燃やす";
    pub(crate) const SULFURIC_METHOD_PILOT: &str = "鉛室法";
    pub(crate) const SULFURIC_METHOD_ABSORBER: &str = "回収塔の試験";
    pub(crate) const LEDGER_CONSTRUCTION: &str = "建設";
    pub(crate) const LEDGER_TRANSPORT: &str = "輸送";
    /// Appended to process-record notes before the calculation JSON.
    pub(crate) const PROCESS_NOTE_ESTIMATED: &str =
        "M9 工程定常計算。実測・校正済み分析ではありません。純度はM6規約の計算推定値です。\n";
}
const PREFIX: &str = "RUST_";

fn table() -> &'static HashMap<String, String> {
    static TABLE: OnceLock<HashMap<String, String>> = OnceLock::new();
    TABLE.get_or_init(|| {
        records(CATALOG)
            .into_iter()
            .skip(1)
            .filter_map(|mut row| {
                if row.len() != 2 || !row[0].starts_with(PREFIX) {
                    return None;
                }
                let text = unescape(&row.pop()?);
                Some((row.pop()?, text))
            })
            .collect()
    })
}

/// Catalog wording for `key`, or `key` itself when it is not catalogued.
pub(crate) fn source(key: &'static str) -> &'static str {
    table().get(key).map_or(key, String::as_str)
}

/// Catalog wording of any key, for names the data gives (a region's name) and
/// the templates the screens share with them (「原油（%s）」), or the key itself.
pub(crate) fn lookup(key: &str) -> String {
    static ALL: OnceLock<HashMap<String, String>> = OnceLock::new();
    ALL.get_or_init(|| {
        records(CATALOG)
            .into_iter()
            .skip(1)
            .filter_map(|mut row| {
                (row.len() == 2).then(|| {
                    let text = unescape(&row.pop()?);
                    Some((row.pop()?, text))
                })?
            })
            .collect()
    })
    .get(key)
    .map_or(key, String::as_str)
    .to_owned()
}

/// Catalog wording with Rust `format!`-style placeholders filled in.
///
/// `arguments` pairs each placeholder as written in the catalog (`{}`,
/// `{:.2}`, `{name}`) with its rendered value. Positional placeholders take
/// the positional arguments in order; a named placeholder takes the argument
/// written with the same name, as `format!` does. `{{` and `}}` are literal
/// braces. A placeholder without a matching argument is left as written.
pub(crate) fn format_source(key: &'static str, arguments: &[(&str, String)]) -> String {
    fill(source(key), arguments)
}

/// The fixed wording before the first placeholder of `key`, for recognising
/// adapter messages by their start (`format_source` output begins with it).
pub(crate) fn lead(key: &'static str) -> &'static str {
    let text = source(key);
    text.find('{').map_or(text, |index| &text[..index])
}

/// Developer-facing detail of a failure whose on-screen text is a catalog
/// message: written to the Godot log (`push_warning`), never to the screen.
/// Unit tests run without the engine, so they only drop the detail.
pub(crate) fn diagnostic(context: &str, detail: &dyn std::fmt::Display) {
    #[cfg(not(test))]
    godot::global::godot_warn!("{context}: {detail}");
    #[cfg(test)]
    let _ = (context, detail.to_string());
}

/// Fixed wording between the placeholders of `key` (empty pieces omitted).
#[cfg(test)]
pub(crate) fn segments(key: &'static str) -> Vec<&'static str> {
    let mut pieces = Vec::new();
    let mut rest = source(key);
    while let Some(start) = rest.find('{') {
        pieces.push(&rest[..start]);
        let end = rest[start..]
            .find('}')
            .map_or(rest.len(), |end| start + end + 1);
        rest = &rest[end..];
    }
    pieces.push(rest);
    pieces.retain(|piece| !piece.is_empty());
    pieces
}

fn fill(template: &str, arguments: &[(&str, String)]) -> String {
    let mut positional = arguments
        .iter()
        .filter(|(placeholder, _)| name(placeholder).is_empty());
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(index) = rest.find(['{', '}']) {
        output.push_str(&rest[..index]);
        rest = &rest[index..];
        if rest.starts_with("{{") || rest.starts_with("}}") {
            output.push_str(&rest[..1]);
            rest = &rest[2..];
            continue;
        }
        let Some(end) = rest.starts_with('{').then(|| rest.find('}')).flatten() else {
            output.push_str(&rest[..1]);
            rest = &rest[1..];
            continue;
        };
        let placeholder = &rest[..=end];
        let named = name(placeholder);
        let value = if named.is_empty() {
            positional.next()
        } else {
            arguments.iter().find(|(written, _)| name(written) == named)
        };
        output.push_str(value.map_or(placeholder, |(_, value)| value.as_str()));
        rest = &rest[end + 1..];
    }
    output.push_str(rest);
    output
}

/// The argument name of `{name}` / `{name:.2}`; empty for `{}` / `{:.2}`.
fn name(placeholder: &str) -> &str {
    let inner = placeholder.trim_start_matches('{').trim_end_matches('}');
    inner.split(':').next().unwrap_or_default()
}

/// RFC 4180 records: quoted fields may hold commas, `""` and newlines.
fn records(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                chars.next();
                field.push('"');
            }
            (true, '"') => quoted = false,
            (true, c) => field.push(c),
            (false, '"') => quoted = true,
            (false, ',') => row.push(std::mem::take(&mut field)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
            }
            (false, c) => field.push(c),
        }
    }
    if !field.is_empty() || !row.is_empty() {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// Godot imports this CSV with `unescape_translations=true`, which applies
/// `String::c_unescape`; mirror the escapes it accepts so both sides agree.
fn unescape(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            output.push(c);
            continue;
        }
        match chars.next() {
            Some('a') => output.push('\u{7}'),
            Some('b') => output.push('\u{8}'),
            Some('f') => output.push('\u{c}'),
            Some('n') => output.push('\n'),
            Some('r') => output.push('\r'),
            Some('t') => output.push('\t'),
            Some('v') => output.push('\u{b}'),
            Some(other @ ('\'' | '"' | '?' | '\\')) => output.push(other),
            Some(other) => {
                output.push('\\');
                output.push(other);
            }
            None => output.push('\\'),
        }
    }
    output
}

/// A mass in kg as the screens show it (docs/godot/MINE1b.md): 10 or more is a
/// whole number with thousands separators ("1,234"), under 10 has two
/// decimals ("3.25"). The GDScript twin is `sandbox_bar.gd` `mass_number`.
pub(crate) fn mass_number(kg: f64) -> String {
    if kg.abs() < 10.0 {
        return format!("{kg:.2}");
    }
    let digits = format!("{:.0}", kg.abs());
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    if kg < 0.0 {
        format!("-{grouped}")
    } else {
        grouped
    }
}

/// The decimals at which a standard uncertainty shows its first significant
/// digit (UI1): at least 2 and at most 4, so a small `±` never rounds to 0.
/// The value beside it keeps its own decimals. The GDScript twin is
/// `uncertainty_text.gd` `decimals`.
pub(crate) fn uncertainty_decimals(uncertainty: f64) -> usize {
    if !uncertainty.is_finite() || uncertainty <= 0.0 {
        return 2;
    }
    (-uncertainty.log10().floor()).clamp(2.0, 4.0) as usize
}

/// A standard uncertainty (in the unit shown) at `uncertainty_decimals`.
pub(crate) fn uncertainty_number(uncertainty: f64) -> String {
    format!("{:.*}", uncertainty_decimals(uncertainty), uncertainty)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn sources(dir: &std::path::Path, files: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                sources(&path, files);
            } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }

    fn referenced_keys() -> BTreeSet<String> {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/src");
        let mut keys = BTreeSet::new();
        let mut files = Vec::new();
        sources(std::path::Path::new(dir), &mut files);
        files.sort();
        for path in files {
            if path.file_name().and_then(|n| n.to_str()) == Some("translation.rs") {
                continue;
            }
            // Every `"RUST_…"` literal is a key passed to source/format_source.
            let text = std::fs::read_to_string(&path).unwrap();
            for (index, _) in text.match_indices("\"RUST_") {
                let start = index + 1;
                let end = start + text[start..].find('"').unwrap();
                keys.insert(text[start..end].to_string());
            }
        }
        keys
    }

    #[test]
    fn referenced_keys_and_catalogue_agree() {
        let keys = referenced_keys();
        let missing: Vec<_> = keys.iter().filter(|k| !table().contains_key(*k)).collect();
        assert!(missing.is_empty(), "missing catalog keys: {missing:?}");
        let unused: Vec<_> = table().keys().filter(|k| !keys.contains(*k)).collect();
        assert!(
            unused.is_empty(),
            "catalog keys without a Rust use: {unused:?}"
        );
        for key in &keys {
            assert!(!table()[key].is_empty(), "{key} is empty");
        }
    }

    #[test]
    fn lead_and_segments_split_at_placeholders() {
        assert_eq!(lead("RUST_ECONOMY_ERROR_FUNDS"), "資金が足りません（必要 ");
        assert_eq!(
            segments("RUST_ECONOMY_ERROR_FUNDS"),
            ["資金が足りません（必要 ", " 銀 ／ 現在 ", " 銀）。"]
        );
        assert_eq!(
            lead("RUST_LAB_ERROR_SCENARIO_MISSING"),
            source("RUST_LAB_ERROR_SCENARIO_MISSING")
        );
    }

    #[test]
    fn data_named_texts_resolve() {
        let config = chemifacta_planet::PlanetConfig::bundled().unwrap();
        for slot in &config.slots {
            assert_ne!(lookup(&slot.name_key), slot.name_key);
        }
        assert!(lookup("works.item.crude_from").contains("%s"));
        let numbered = lookup("works.item.crude_from_numbered");
        assert!(numbered.contains("%s") && numbered.contains("%d"));
    }

    #[test]
    fn missing_keys_resolve_to_the_key() {
        // Deliberately absent from the catalog (a variable, so the catalog
        // check does not report it as a missing key).
        let key = "RUST_TEST_NOT_CATALOGUED";
        assert_eq!(source(key), key);
        assert_eq!(format_source(key, &[("{}", "x".into())]), key);
    }

    #[test]
    fn catalogued_wording_matches_the_csv() {
        // Read the CSV line directly (independent of `records`) so the test
        // follows catalog rewrites instead of pinning the wording here.
        let line = CATALOG
            .lines()
            .find_map(|line| line.strip_prefix("RUST_LAB_ERROR_SCENARIO_MISSING,"))
            .unwrap();
        assert_eq!(source("RUST_LAB_ERROR_SCENARIO_MISSING"), line);
        let pieces = segments("RUST_ECONOMY_RECOVERY_HISTORY");
        assert_eq!(pieces.len(), 4, "{pieces:?}");
        assert_eq!(
            format_source(
                "RUST_ECONOMY_RECOVERY_HISTORY",
                &[
                    ("{:.2}", format!("{:.2}", 12.345)),
                    ("{}", "3".into()),
                    ("{}", "4".into())
                ]
            ),
            format!(
                "{}12.35{}3{}4{}",
                pieces[0], pieces[1], pieces[2], pieces[3]
            )
        );
    }

    #[test]
    fn placeholders_follow_format_semantics() {
        let args = [
            ("{}", "B".to_string()),
            ("{name}", "A".to_string()),
            ("{:.2}", "C".to_string()),
        ];
        assert_eq!(fill("{name}={} {:.2} {{x}} {name}", &args), "A=B C {x} A");
        assert_eq!(fill("{} {}", &[("{}", "1".to_string())]), "1 {}");
        assert_eq!(fill("a}b{", &[]), "a}b{");
    }

    #[test]
    fn csv_records_and_escapes() {
        let rows = records("keys,ja\nA,\"x, \"\"y\"\"\nz\"\nB,plain\n");
        assert_eq!(rows[1], ["A", "x, \"y\"\nz"]);
        assert_eq!(rows[2], ["B", "plain"]);
        assert_eq!(unescape(r"a\nb\\c\q"), "a\nb\\c\\q");
    }

    #[test]
    fn masses_are_whole_from_ten_kg_and_two_decimals_below() {
        assert_eq!(mass_number(1234.6), "1,235");
        assert_eq!(mass_number(593.4), "593");
        assert_eq!(mass_number(10.0), "10");
        assert_eq!(mass_number(3.249), "3.25");
        assert_eq!(mass_number(0.0), "0.00");
        assert_eq!(mass_number(0.000_01), "0.00");
        assert_eq!(mass_number(1_234_567.0), "1,234,567");
    }

    #[test]
    fn uncertainties_keep_their_first_significant_digit_in_two_to_four_decimals() {
        assert_eq!(uncertainty_decimals(0.02), 2);
        assert_eq!(uncertainty_decimals(0.5), 2);
        assert_eq!(uncertainty_decimals(12.0), 2);
        assert_eq!(uncertainty_decimals(0.01), 2);
        assert_eq!(uncertainty_decimals(0.009), 3);
        assert_eq!(uncertainty_decimals(0.0025), 3);
        assert_eq!(uncertainty_decimals(0.0004), 4);
        assert_eq!(uncertainty_decimals(0.000_000_3), 4);
        assert_eq!(uncertainty_decimals(0.0), 2);
        assert_eq!(uncertainty_decimals(f64::NAN), 2);
        assert_eq!(uncertainty_decimals(-1.0), 2);
        assert_eq!(uncertainty_number(0.0025), "0.003");
        assert_eq!(uncertainty_number(0.0004), "0.0004");
        assert_eq!(uncertainty_number(0.0000003), "0.0000");
        assert_eq!(uncertainty_number(0.02), "0.02");
        assert_eq!(uncertainty_number(1.234), "1.23");
    }
}
