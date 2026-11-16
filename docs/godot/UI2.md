# UI2 — 工場の詳細の物質の名前（排出・投入の行）

2026-11-17。コーディネーターの決定 1〜5 に従う。表示だけの変更で、保存・化学計算・経済計算は変えていない。`TODO` や仮文言はない。新しい外部アセット・画像生成はない。

## 1. 対応

| # | 内容 | 実装 |
|---|---|---|
| 1 | 表示形式を「{名前}（{慣用の式}）」にする | [regional_inventory.gd](../../game/scripts/regional_inventory.gd) の `SPECIES_KEYS` と `stream_name()` が [ja.csv](../../game/text/ja.csv) の確定文言を引き、`regional_inventory.refresh.label_3`（「原料 %s %s/日」）・`label_4`（「排出 %s %s/日」）へ渡す |
| 2 | 名前と式の対応を 1 か所の表にし、種の同一性（電荷・相）を Rust 境界から受け取る | [regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs) の `chemical_row()`（`formula_parts` / `conventional_formula` / `phase_code`）で `component`（慣用の式）・`charge`（整数電荷）・`phase`（`solid` / `liquid` / `gas` / `aqueous`）を DTO へ付与（真の組成の新たな開示はせず、既存の出力行の表示用情報のみ）。`regional_inventory.gd` の `SPECIES_KEYS` 1 か所で `formula\|charge` と `phase`（イオンは非負でない相のみ一致＝`aqueous` または省略時）を照合し、中性種（`Ca`, `HO`, `Na`, `CO₃` 等）とイオンを取り違えない |
| 3 | 確定 31 種（中性 20・イオン 11）と既存特別名 | [ja.csv](../../game/text/ja.csv) に `regional_inventory.species.*`（31 キー）を追加。既存の「硝石」（`regional_inventory.nitre`）・「焼鉱（酸化鉄）」（`regional_inventory.cinder`）および原料の材料名（`食塩`・`鹹水`・`石灰石`・`炭`・`水`・`硫酸`・`硫黄`・`アンモニア`・`二酸化炭素`・`黄鉄鉱（FeS₂）`）はそのまま維持。表にない種は `conventional_formula()` + `FormulaDisplay.format_formula()` で慣用の式（下付き・上付き付き）だけを表示 |
| 4 | 微量の行（1 日の量が 0.005 kg 未満）のまとめ | `regional_inventory.gd` の `TRACE_THRESHOLD_KG := 0.005` と `stream_rows()` で 0.005 kg/日 未満の投入・排出を個別行から除き、最後に `FactoryTraceStreams_{id}`（`NoteLabel`、`regional_inventory.refresh.trace_streams`＝「微量の成分（0.01 kg/日 未満）：%d 種」）として 1 行表示。0 種のときは出さない |
| 5 | 量の多い順・ポート間の同一種集約 | `regional_view.rs` の `input_rows()`（同一材料名の合算）と `emission_rows()`（非製品ポート横断で同一 `Chemical`（式＋相）の合算）で µg 降順に整列。`regional_inventory.gd` の `stream_rows()` でも `kg_per_day` 降順に整列して表示 |

## 2. 表にない種（実際に出現したもの・式のみで表示）

決定 3 に従い、名前を勝手に作らず慣用の式のみを表示している種の一覧：

| 化学種（内部表記 / 相） | 画面の表示式 | 出現する製法・ポート等 |
|---|---|---|
| `C` (`solid`) | `C` | 硫酸塩法 `cas-residue` |
| `HO4S^-` (`aqueous`) | `HSO₄⁻` | アンモニア法（精製あり・なし）の排水（通常倍率では微量枠、高倍率では単独行） |
| `N2` (`gas`) | `N₂` | 鉛室法 `exit-gas` |
| `O2` (`gas`) | `O₂` | 鉛室法 `exit-gas` |
| `HNaO4S` (`solid`) | `NaHSO₄` | 鉛室法 `residue` |
| `NO2` (`gas`) | `NO₂` | 鉛室法 `exit-gas` |
| `NO` (`gas`) | `NO` | 鉛室法 `exit-gas` |
| `N2O` (`gas`) | `N₂O` | 鉛室法 `exit-gas` |
| `FeS2` (`solid`) / `O2S` (`gas`) / `HNO5S` (`solid`) | `FeS₂` / `SO₂` / `NOHSO₄` | 鉛室法（黄鉄鉱原料・水不足時など条件により出現） |

## 3. 試験

- Rust 単体試験（[regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs)）：
  - `regional_view::tests::stock_rows_preserve_charge_phase_and_conventional_order`（Hill 式→慣用式、電荷・相の保持、`Formula::parse` との一致、降順整列）
  - `regional_view::tests::factory_streams_are_sorted_merged_and_never_leak_hill_formulas`（アンモニア法 精製あり/なし・硫酸塩法・鉛室法で Hill 式が漏れないこと、降順、同一種重複なし、電荷・相付与）
- Godot 煙試験（[ui2_smoke_test.gd](../../game/tests/ui2_smoke_test.gd)、[test-godot.sh](../../tools/test-godot.sh) に登録）：
  - 確定 31 種すべての `stream_name` 検証、特別名（`硝石`・`焼鉱（酸化鉄）`）維持、中性種とイオンの取り違え防止（`Ca` vs `Ca²⁺`、`HO` vs `OH⁻`、`Na` vs `Na⁺`、`CO₃` vs `CO₃²⁻`、非水溶液の `OH⁻`）、表外種のフォールバック（`HSO₄⁻`・`NaHSO₄`・`C`）、微量閾値（`0.00499` vs `0.005`）・0 種時の非表示。
  - 実シーン（`region_map`）でアンモニア法（精製あり・なし）と硫酸塩法の工場を建設・運転し、`CCaO`・`H₂MgO₂`・`O₄S`・`CHO₃`・`H₃N`・`H₄N`・`ClH`・`ClNa`・`CNa₂O₃`・`Na₂O₄S`・単独の `HO` / `Ca` / `Cl` / `Na`・`0.00 kg/日` が出ないこと、`名前（式）` の表示、量の降順、`FactoryTraceStreams_{id}`（`NoteLabel`・件数一致）、保存と再読み込み後の一致、表示文言に内部名・`TODO`・差し込み記号がないことを確認。

## 4. スクリーンショット（1280×720、目視確認済み）

| 内容 | ファイル |
|---|---|
| アンモニア法（精製あり）の工場詳細 | [ui2-ammonia-purified.png](screenshots/ui2-ammonia-purified.png) |
| アンモニア法（精製なし）の工場詳細 | [ui2-ammonia-bypass.png](screenshots/ui2-ammonia-bypass.png) |
| 硫酸塩法の工場詳細 | [ui2-sulfate.png](screenshots/ui2-sulfate.png) |

## 5. 残り

- 表にない種（第 2 節の `C`, `HSO₄⁻`, `N₂`, `O₂`, `NaHSO₄`, `NO₂`, `NO`, `N₂O` 等）の日本語名が必要であれば、第 2 節の一覧から名前を確定して追加する。
- 化学種は `(formula, phase)` 単位で合算しているため、相が異なる同一物質（例：アンモニア法の液相 `H₂O` と気相 `H₂O`、気相 `NH₃` と水溶液 `NH₃`、硫酸塩法の気相 `CO₂` と微量水相 `CO₂`）は別項目として扱われる。
- 鉛室法の工場詳細のスクリーンショット撮影は今回対象外のため未実施（データ層の検証のみ Rust 単体試験で実施）。
