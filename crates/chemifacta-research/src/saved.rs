//! Save-data originals written by the ammonia-recovery study.
//!
//! Evidence rationales and prediction statements are stored in the research
//! notebook. They are fixed originals, never display wording, so saves keep
//! the same records when the catalog is rewritten. The screen shows them
//! through `game/scripts/saved_text.gd`, which maps every original and
//! template below to catalog wording. Do not change these values.

pub const RATIONALE_TOWER: &str = "試験塔の入口と出口の濃度から性能を求めた";
pub const RATIONALE_TITRATION: &str = "吸収液を逆滴定して回収率を測った";
pub const RATIONALE_INDEPENDENT_SAMPLE: &str = "事前の予測と、別の試料で測った値を比べた";
pub const RATIONALE_REPLICATION: &str = "同じ条件で独立に行った再実験と比べた";
pub const RATIONALE_PILOT: &str = "物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた";
pub const PREDICTION_RECOVERY: &str = "選んだ運転条件での回収率を、測る前に予測した";
/// `{center}` and `{half}` are rendered with four decimals (`{:.4}`).
pub const PREDICTION_HETP: &str = "等価段の高さ {center} m（±{half}）";
pub const PREDICTION_EFFICIENCY: &str = "段効率 {center}（±{half}）";

/// A tower prediction statement: the interval centre and half-width.
pub fn tower_prediction(template: &str, low: f64, high: f64) -> String {
    chemifacta_core::saved_text::fill(
        template,
        &[
            ("center", &format!("{:.4}", 0.5 * (low + high))),
            ("half", &format!("{:.4}", 0.5 * (high - low))),
        ],
    )
}

// CH1c-1 sulfuric acid (docs/design/phase4-sulfuric-acid.md, 研究ノートの自動記入).
pub const RATIONALE_BELL_JAR: &str = "鐘の中で硫黄を燃やし、水に溶けた酸を滴定した";
pub const RATIONALE_PRECIPITATE: &str = "塩化バリウムの沈殿が希塩酸に溶けるかを確かめた";
pub const PREDICTION_SULFATE: &str = "選んだ条件で硫酸になる割合を、測る前に予測した";
pub const RATIONALE_LEAD_CHAMBER_PILOT: &str = "パイロットの鉛室の運転と、研究室の記録を比べた";
pub const RATIONALE_NITROUS_ABSORBER: &str = "回収塔の入口と出口の窒素酸化物から回収率を求めた";
