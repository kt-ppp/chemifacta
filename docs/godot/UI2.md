# UI2 — 工場の詳細の物質の名前（排出・投入の行）

2026-11-17。コーディネーターの決定 1〜5 およびレビュー指摘（UI2.1：同物質・複数相の区別、表外種の確定命名）に従う。表示だけの変更で、保存・化学計算・経済計算は変えていない。`TODO` や仮文言はない。新しい外部アセット・画像生成はない。

## 1. 対応

| # | 内容 | 実装 |
|---|---|---|
| 1 | 表示形式を「{名前}（{慣用の式}）」にする | [regional_inventory.gd](../../game/scripts/regional_inventory.gd) の `SPECIES_KEYS` と `stream_name()` が [ja.csv](../../game/text/ja.csv) の確定文言を引き、`regional_inventory.refresh.label_3`（「原料 %s %s/日」）・`label_4`（「排出 %s %s/日」）へ渡す |
| 2 | 名前と式の対応を 1 か所の表にし、種の同一性（電荷・相）を Rust 境界から受け取る | [regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs) の `chemical_row()`（`formula_parts` / `conventional_formula` / `phase_code`）で `component`（慣用の式）・`charge`（整数電荷）・`phase`（`solid` / `liquid` / `gas` / `aqueous`）を DTO へ付与（真の組成の新たな開示はせず、既存の出力行の表示用情報のみ）。`regional_inventory.gd` の `SPECIES_KEYS` 1 か所で `formula\|charge` と `phase`（イオンは `aqueous` または省略時のみ一致）を照合し、中性種（`Ca`, `HO`, `Na`, `CO₃`, `HSO₄` 等）とイオンを取り違えない |
| 3 | 確定 41 種＋特別名＋複数相の区別（UI2.1） | [ja.csv](../../game/text/ja.csv) に当初の 31 種に加え、`炭素（C）`・`硫酸水素イオン（HSO₄⁻）`・`窒素（N₂）`・`酸素（O₂）`・`硫酸水素ナトリウム（NaHSO₄）`・`二酸化窒素（NO₂）`・`一酸化窒素（NO）`・`一酸化二窒素（N₂O）`・`二酸化硫黄（SO₂）`・`ニトロシル硫酸（NOHSO₄）`（10 キー）および相の語 4 キー（`regional_inventory.phase.{gas,liquid,aqueous,solid}`＝`気体`／`液体`／`水溶液`／`固体`）を追加。`FeS₂` は既存の `RUST_REGIONAL_MATERIAL_PYRITE`（「黄鉄鉱（FeS₂）」）を再利用し、「硝石」（`regional_inventory.nitre`）・「焼鉱（酸化鉄）」（`regional_inventory.cinder`）および原料の材料名は維持。`multi_phase_keys()` が同じ表示一覧内で 2 つ以上の相が出現する物質だけを抽出し、`stream_name(..., true)` で「水（H₂O・気体）」「水（H₂O・液体）」「アンモニア（NH₃・気体）」「アンモニア（NH₃・水溶液）」のように相を添える（1 つの相のみ表示される種には付けない）。未知種は慣用の式のみ |
| 4 | 微量の行（1 日の量が 0.005 kg 未満）のまとめ | `regional_inventory.gd` の `TRACE_THRESHOLD_KG := 0.005` と `stream_rows()` で 0.005 kg/日 未満の投入・排出を個別行から除き、最後に `FactoryTraceStreams_{id}`（`NoteLabel`、`regional_inventory.refresh.trace_streams`＝「微量の成分（0.01 kg/日 未満）：%d 種」）として 1 行表示。0 種のときは出さない |
| 5 | 量の多い順・ポート間の同一種集約 | `regional_view.rs` の `input_rows()`（同一材料名の合算）と `emission_rows()`（非製品ポート横断で同一 `Chemical`（式＋相）の合算）で µg 降順に整列。`regional_inventory.gd` の `stream_rows()` でも `kg_per_day` 降順に整列して表示 |

## 2. 表にない種（確認した全工場での出現状況）

- アンモニア法（精製あり・なし）、硫酸塩法、鉛室法の工場詳細で実出現する種は、UI2.1 の追加 10 種＋`FeS₂` の反映によりすべて表に収録済み。

## 3. 試験

- Rust 単体試験（[regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs)）：
  - `regional_view::tests::stock_rows_preserve_charge_phase_and_conventional_order`（Hill 式→慣用式、`SO₂`・`NOHSO₄`・`NaHSO₄`・`FeS₂`・`C`・`HSO₄⁻` 等の変換、同一物質の異なる相 `H₂O` liquid/gas の保持、電荷・相の付与、降順整列）
  - `regional_view::tests::factory_streams_are_sorted_merged_and_never_leak_hill_formulas`（アンモニア法 精製あり/なし・硫酸塩法・鉛室法で Hill 式（`HNO5S` 含む）が漏れないこと、アンモニア法で `H₂O` の `liquid`/`gas` と `NH₃` の `gas`/`aqueous` が保持されること、鉛室法で `N₂`・`O₂`・`NaHSO₄`・`NO₂`・`NO`・`N₂O` が出ること、降順、同一 `(component, charge, phase)` 重複なし）
- Godot 煙試験（[ui2_smoke_test.gd](../../game/tests/ui2_smoke_test.gd)、[test-godot.sh](../../tools/test-godot.sh) に登録）：
  - 確定 41 種＋`FeS₂` すべての `stream_name` 検証、特別名（`硝石`・`焼鉱（酸化鉄）`）維持、中性種とイオンの取り違え防止（`Ca` vs `Ca²⁺`、`HO` vs `OH⁻`、`Na` vs `Na⁺`、`CO₃` vs `CO₃²⁻`、`HSO₄` vs `HSO₄⁻`、非水溶液の `OH⁻`）、未知種のフォールバック、4 相の表記（`気体`／`液体`／`水溶液`／`固体`）、`multi_phase_keys`、微量閾値（`0.00499` vs `0.005`）・0 種時の非表示。
  - 実シーン（`region_map`）でアンモニア法（精製あり・なし）と硫酸塩法の工場を建設・運転し、内部式・単独 `HO`/`Ca`/`Cl`/`Na`・`0.00 kg/日` が出ないこと、アンモニア法で「水（H₂O・液体）」「水（H₂O・気体）」「アンモニア（NH₃・気体）」「アンモニア（NH₃・水溶液）」が出て単一相の種（`炭酸カルシウム（CaCO₃）` 等）には相が付かないこと、硫酸塩法で「炭素（C）」が出て単一可視相の「二酸化炭素（CO₂）」等には相が付かないこと、排出行の名前の重複がないこと、量の降順、`FactoryTraceStreams_{id}`（`NoteLabel`・件数一致）、保存と再読み込み後の一致、表示文言に内部名・`TODO`・差し込み記号がないことを確認。

## 4. スクリーンショット（1280×720、UI2.1 反映後に撮り直し・目視確認済み）

| 内容 | ファイル |
|---|---|
| アンモニア法（精製あり）の工場詳細（水・アンモニアの相表記あり、単一相は表記なし） | [ui2-ammonia-purified.png](screenshots/ui2-ammonia-purified.png) |
| アンモニア法（精製なし）の工場詳細（同上＋非精製文言） | [ui2-ammonia-bypass.png](screenshots/ui2-ammonia-bypass.png) |
| 硫酸塩法の工場詳細（「炭素（C）」表記、単一相のみのため相表記なし） | [ui2-sulfate.png](screenshots/ui2-sulfate.png) |

## 5. 残り

- 鉛室法の工場詳細のスクリーンショット撮影は今回対象外のため未実施（データ層・種名テーブルの検証は Rust 単体試験および `ui2_smoke_test.gd` の単体検証で実施）。
