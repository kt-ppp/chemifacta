//! Save-data originals written by this crate.
//!
//! An inspection exported to the research notebook is stored as these fixed
//! originals, never as display wording: saves written before and after a
//! catalog rewrite keep the same notes. The screen shows each line through
//! `game/scripts/saved_text.gd`, which recognises every original and template
//! below and shows the catalog wording instead. Do not change these values;
//! add a new original (and its mapping) instead.

use crate::QualityFinding;

/// One notes line per exported inspection. `{fraction*}` are mass fractions
/// (kg/kg) and the masses are kg, rendered with Rust's shortest `Display`.
pub const INSPECTION_SUMMARY: &str = "依頼主検査 #{attempt}: 提出質量 {mass} kg（分解能 {mass_resolution} kg、標準不確かさ {mass_uncertainty} kg、最大誤差 ±{mass_error} kg）。{component}測定質量分率 {fraction}（乾燥物基準）（分解能 {fraction_resolution}、標準不確かさ {fraction_uncertainty}、最大誤差 ±{fraction_error}）。判定: {result}。不合格理由: {reasons}。";
pub const RESULT_PASS: &str = "合格";
pub const RESULT_FAIL: &str = "不合格";
/// Short failure reasons inside `{reasons}`, joined by [`REASON_SEPARATOR`].
pub const REASON_MASS: &str = "提出量不足";
pub const REASON_PURITY: &str = "{component}純度不足";
pub const REASON_SEPARATOR: &str = "、";
/// One notes line per merchant finding.
pub const QUALITY_LINE: &str = "商人の品質所見: {finding}。";

/// The stored original of a merchant finding (inside [`QUALITY_LINE`]).
pub fn finding(finding: QualityFinding) -> &'static str {
    match finding {
        QualityFinding::Bitter => "苦みがある",
        QualityFinding::Hygroscopic => "湿気を吸って固まりやすい",
        QualityFinding::CloudyWhenDissolved => "水に溶かすと濁る",
    }
}
