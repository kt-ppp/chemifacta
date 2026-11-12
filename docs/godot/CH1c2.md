# CH1c-2 — 硫酸の立地・建設・倉庫・地図の画面（と立地の比較の残り）

2026-11-12。設計・文言は [phase4-sulfuric-acid.md](../design/phase4-sulfuric-acid.md)（「立地の比較・工場の建設」「倉庫・市場・帳簿・地図」）と指示書の確定文言に従う。API は [CH1b.md](../economy/CH1b.md) 6 章、研究の画面は [CH1c1.md](CH1c1.md)、立地の比較の規則は [LOC1.md](LOC1.md)。化学モデル（core・process）・経済（economy・industry・planet）は変えていない。lab と research に、パイロットの回収率の読み（CH1c1.md 10 章の残課題）の最小限を足した。新しい外部クレート・アセット・購入・画像生成はない。

## 1. 設計との対応

| 設計・指示書 | 実装 |
|---|---|
| 製法の選択肢「鉛室法（硫酸）」 | `location_study.gd` の「製法」に追加（サンドボックスのときだけ。デモには経済の世界がない）。選ぶと左の欄が鉛室法の欄に替わる |
| 製品の欄「製品：硫酸（{値}%）」 | 左の欄の最初の行。値は記録の「硫酸になる割合」で解いた計画の製品の濃度（費用と同じ計画、CH1b の `compare_lead_chamber_sites` の `recorded.2`）。記録がなければ「？」（仮の判断 1） |
| 欄の見出し「硫黄源」「鉛室の運転条件」「脱硝塔」「窒素酸化物の回収塔」、選択肢「使わない」「使う（{形式}）」 | 硫黄源＝自然硫黄／黄鉄鉱。回収塔＝「使わない」「使う（穴あき棚段）」「使う（泡鐘棚段）」「使う（充填塔）」＋段数／充填の高さ（`contactor_picker.gd` に `use_format` を足した）。脱硝塔＝「使わない」「使う」（文言は確定、4 章） |
| 運転条件「既定の条件（記録なし）」「研究ノートの検証済みの条件：{要約}」「パイロットの記録：第 {日} 日」 | `SulfuricSession.operating_choices(notebook)`（R1 の規則：既定、検証済み以上の主張の証拠にあるパイロットの条件、研究ノートに記録したパイロットの日）。文は R1 のキー（`RUST_RECOVERY_CONDITIONS_*`）。条件を選ぶと硫黄源・塔の欄がその条件になる |
| 記録がないとき「この条件で硫酸になる割合は、まだ測っていません。」／記録からの推定「あなたの記録からの推定：硫酸になる割合 {値}%（±{不確かさ}）、硝石の消費 硫黄 100 に対して {量}」 | CH1c-1 のカタログの文（`sulfuric_panel.prediction_*`）。左の欄、内訳の合計の下、建設の確認。範囲外は R2 の「この条件は、記録の範囲外です。推定できません。」 |
| 費用は記録からの推定だけ（地図は「？」） | `EconomySession.compare_lead_chamber_sites_in`（地域の物流の網＝建てた交通を含む）。記録がなければ全候補が「？」、内訳は「？ 銀/t」と上の文、凡例も上の文。記録があれば 1 t（H₂SO₄）あたりの費用、内訳の棒（`cost_groups` を足した）、調達の行 |
| 硫酸塩法の調達「硫酸：倉庫の硫酸を使います」「硫酸：{都市名} の商人から買います（{単価} 銀/kg）」「硫酸：他の地域から届いた硫酸を使います」 | 地域の画面の工場の詳細（`regional_inventory.gd`、`FactoryAcidSupply_{id}`）と建設の確認（原料の調達先の最後の行）。コードは `acid_supply`（工場の行は `factory_acid_supply`、見積りは `FactoryQuote.acid_supply`）、商人の単価は同梱の `Costs::sulfuric_acid_per_kg`（6 銀/kg）。鉛室法の工場も、硝石の鍋の酸の出どころとして同じ行が出る |
| 倉庫の品目「硫酸（{値}%）」「硝石」「焼鉱（酸化鉄）」 | 倉庫の行「硫酸（56.7%）  2,011.128 kg」（`h2so4_mass_fraction`）。「硝石」は工場の原料の行、「焼鉱（酸化鉄）」は排出の行の名前（仮の判断 7） |
| 硫酸を都市の市場で売る | 既存の「市場で売る」の確認と操作（`market_quote_component_in`・`sell_market_component_in`、液体の容器の規則は CH1b のまま） |
| 帳簿は既存の区分 | 変更なし（CH1b のまま） |
| 地図の環境「空気の二酸化硫黄」「空気の二酸化窒素」、地点「二酸化硫黄 {値} µg/m³（目安 {値}）」 | `region.gd` の環境の切り替えに 2 つ（塩化水素の右）。`region_map.gd` の地点の文と点の色（目安以下は accent、超えると warning、推定できない点は灰色）。目安を超えた点は既存の「目安を超えています。」 |
| 凡例の注記「目安の基準：…、空気の二酸化硫黄 {値} µg/m³（WHO 2021 の 24 時間値）、空気の二酸化窒素 {値} µg/m³（WHO 2021 の 24 時間値）。」 | 「目安の基準：飲み水の塩化物 250 mg/L（WHO の味の目安）、空気の塩化水素 20 µg/m³（米国 EPA の長期の目安）、空気の二酸化硫黄 40 µg/m³（WHO 2021 の 24 時間値）、空気の二酸化窒素 25 µg/m³（WHO 2021 の 24 時間値）。値は簡単な計算による推定です。」（値は CH1b の採用値。仮の判断 9） |
| 拒否「この条件では硫酸ができません。硝石と水蒸気の量を確かめてください。」 | `RUST_SULFURIC_ERROR_NO_ACID`（コード `no_acid`）。硝石 0 か水蒸気 0 の条件の見積り・建設・立地の比較（`makes_no_acid`）。以前は共通の「データに問題が…」だった |
| 研究ノート：操作名「鉛室法の工場の運転」、読み「硫酸になった割合」「硝石の消費」 | `research_notebook.gd` の操作名・計器名。工場の読みの容器名は「鉛室」。毎日の進行で `record_factory_acid` を呼び、生産した日の読みを研究ノートに取り込む（`sandbox_workspace.gd`。CH1b の API で、それまで呼ばれていなかった） |
| パイロットで回収塔の回収率を読む（回収塔の試験と同じ文と測定の流儀） | 2 章。結果の 6 行目「窒素酸化物の回収率 {値}%（±{不確かさ}）」 |
| 立地の比較の残り（LOC1 6 章）(a) 実際の画面に費用 | `IndustryState::evaluate_known` が、デモと同じ計算（`evaluate_at`：調べた供給元とプレイヤーの記録からの推定）で費用・最安・内訳・損益分岐・説明文を出す。運転条件がなければ既定の条件（スカラーの仮の回収率は使わない） |
| (b) 内訳の回収率の精度 | `RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE` を左の欄と同じ「{:.2}%（±{:.2}%）」に（「14.60%（±0.02%）」）。説明文・損益分岐の行も同じ文 |
| (c) 上限を超えたときの注記 | 段階の DTO に `above_operating_limit`（`solve_at_recovery` が `AboveOperatingLimit`）。内訳の回収率の行の下に warning 色で「推定の回収率が、この運転条件で届く上限を超えています。上限の値で計算しています。」 |

## 2. パイロットの回収塔の回収率（lab・research の最小限の追加）

- **lab**（`chemifacta-lab/src/sulfuric_acid.rs`）：パイロットの計器に、回収塔の入口の窒素酸化物の流量計 `lead-chamber-pilot-absorber-inlet-nox`（NO2 として kg/日。出口＝排ガスの窒素酸化物と同じ仕様、分解能 0.001・乱雑誤差 ±0.002 [暫定]）を足した。回収塔のある運転では、入口（工程の `chamber-gas` の NO＋NO2）を読み、回収率を **入口と出口（排ガス）の読みだけから** `1 − 出口/入口` で求め、最大誤差は読みの区間の端の組み合わせ（回収塔の試験と同じ流儀。流量なので担体の空気の仮定は要らない）。`lead-chamber-pilot-nox-recovery`（`derived_measurement`）。
  - **保存の互換**：計器はベンチの一部なので、この計器がない以前の記録（CH1c-1 の保存）は読みなしでそのまま再生される（テストで確認）。新しい読みは既存の 5 つの読みの後に乱数を引くので、既存の読みは同じ種で同じ値。
- **research**（`chemifacta-research/src/sulfuric_acid.rs`）：主張の基準の読みが回収塔の試験の回収率のとき、パイロットの証拠はパイロットの回収率の読み（`record_pilot` が選ぶ）。照合：その読みがあること、パイロットの回収塔が試験塔と同じ内部（形式、棚段なら段数）であること、比べる研究室の量が回収塔の試験の回収率であること。それ以外の規則（予測の順序・独立性・再現・予測との一致）は R1 と同じ共通のコード。硫酸の主張（滴定）の規則は変えていない。
- これで回収塔の主張は「試験 → 主張 → 予測 → 対照（窒素酸化物なしの空気）→ 検証 → 再現 → パイロットの予測 → 回収塔つきのパイロット」で **工業的に確立済み** まで進む（research のテストと Godot のスモークテストで確認）。

## 3. 画面の構成

- **立地の比較（鉛室法）**：左＝製法、製品の欄、硫黄源、鉛室の運転条件、記録からの推定、脱硝塔、窒素酸化物の回収塔（塔の形式・段数／充填の高さ）。中央＝地図（費用か「？」）と凡例。右＝選択地点の費用内訳（合計、推定の行、棒、輸送費の注記、調達の行）。上の注記は H₂SO₄ の文（文言は確定、4 章）。研究前・研究後のタブ、経路のフィルター、研究前後の最適地の行は出さない（仮の判断 2）。
- **建設の確認（鉛室法）**：既存の文「鉛室法 の工場を、東…に建てます。建設費 …。」と原料の調達先、硫酸の調達の行、製品の欄、「硫黄源：…」「脱硝塔：…」「窒素酸化物の回収塔：…」「室の容積 {値} m³」、記録からの推定、規模の選択（文言は確定、4 章）、取水口。確認の窓は鉛室法のとき大きくした（760×660）。
- **地域の画面**：工場の行「鉛室法 · 運転中」、詳細に製品（H₂SO₄）・硫酸の調達の行・原料（「硝石」）・排出。倉庫の行「硫酸（{値}%）」と「市場で売る」。地図・3D の工場の札も「工場・鉛室法」。
- **地図の環境**：「川の塩化物」「空気の塩化水素」「空気の二酸化硫黄」「空気の二酸化窒素」「処分場」。

## 4. 文言

### 確定文言として足したキー（`game/text/ja.csv`）

`location_study.build_controls.lead_chamber`「鉛室法（硫酸）」、`location_study.lead_chamber.product`「製品：硫酸（%s%%）」、`location_study.lead_chamber.conditions`「鉛室の運転条件」、`location_study.lead_chamber.tower_used`「使う（%s）」、`location_study.render_stage.above_operating_limit`、`factory_operation.acid_supply.{warehouse,merchant,depot}`、`regional_inventory.{acid,nitre,cinder}`、`region.environment_modes.{air_so2,air_no2}`、`region_map.environment_text.{so2,no2}`、`RUST_SULFURIC_ERROR_NO_ACID`、`research_notebook.operation_text.lead_chamber_factory`、`sulfuric_panel.result_nox_recovery`「窒素酸化物の回収率 %s%%（±%s）」、`sulfuric_panel.instrument_nox_recovery`「窒素酸化物の回収率」。書き換え：`region_map.environment_note.environment_note`（凡例の注記）、`RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE`「{:.2}%（±{:.2}%）」（LOC1 6 章 2）。ほかは既存のキー（硫黄源・塔・推定の文・運転条件の候補・「目安を超えています。」など）。

### 確定した文言（CH1c-2.1、2026-11-12：コーディネーターの決定）

CH1c-2 では仮の文でカタログに置いていた 5 つのうち、2 〜 5 は仮の文のまま確定した。1（価格の注記）は BAL6 で価格・費用が史料からの換算になったので書き換えた。カタログに `TODO(仮)` の印は残っていない（`game/text/ja.csv` と `docs/text/catalog-review.md` に 0 件）。

| # | キー | 確定した文 |
|---|---|---|
| 1 | `location_study.build_ui.notice_acid`（ソーダ灰は `location_study.build_ui.notice`） | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 製品 1 t（H₂SO₄）あたり（ソーダ灰は「製品 1 t（Na₂CO₃）あたり」） |
| 2 | `location_study.lead_chamber.glover_used` | 使う |
| 3 | `location_study.request_construction.lead_chamber_scale` | 規模：基準の %s 倍（硫黄 %s kg/日） |
| 4 | `region_map.environment_text.so2_unavailable` | 二酸化硫黄は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 |
| 5 | `region_map.environment_text.no2_unavailable` | 二酸化窒素は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 |

### 配置・書式の仮の判断（確認が要る）

1. 製品の欄は、推定がないとき「製品：硫酸（？%）」（LOC1 の「？」にならった）。
2. 鉛室法の比較は選んだ条件 1 つ。研究前・研究後のタブ、経路のフィルター、研究前後の最適地の行、右の欄の説明文、損益分岐は出さない。推定がないときは下の状態の行も空。
3. 鉛室法の「？」の凡例は、LOC1 の「？：回収率をまだ測っていないため、見積もれない」ではなく、設計の「この条件で硫酸になる割合は、まだ測っていません。」。
4. 内訳の棒グラフは既存の 6 区分のまま（鉛室法では「アンモニア補給」は 0）。エネルギーの行は出さない（鉛室法の比較にエネルギーの帳簿がない）。
5. 建設の確認の設計の行は「{見出し}：{選択}」（既存の「原料の調達先」の行と同じ形）。回収塔が充填塔のときは「使う（充填塔 充填の高さ 2.0 m）」、棚段のときは「使う（穴あき棚段） 段数 8」。
6. 倉庫の硫酸の行は「硫酸（{値}%）  {量}」で、品質の欄は空（濃度が品目名に入るため）。
7. 「硝石」「焼鉱（酸化鉄）」は製品の倉庫には入らない（硝石は工場の原料の在庫、焼鉱は固体の廃棄物として処分。CH1b）。そこで、工場の詳細の原料の行（硝石）と排出の行（Fe₂O₃）の名前にした。
8. 地点の表示の「目安 {値}」の値は単位つき（「目安 40 µg/m³」。塩化水素の文「目安 20 µg/m³」と同じ）。
9. 凡例の注記は指示書の形「目安の基準：…」にそろえ、既存の 2 項目も同じ形（「…は」なし）に書き直した。
10. パイロットの回収率は結果の 6 行目（回収塔のある運転だけ）。入口の読みは研究ノートにだけ出る（名前は既存の「入口の窒素酸化物」）。
11. 「パイロットの記録：第 {日} 日」の候補は研究ノートに記録したパイロットの日だけ（R1 は記録していない運転も並べる）。
12. 硫酸の調達の行は工場の詳細と建設の確認に出す（工場の一覧の行には出さない）。

## 5. 直した既存の不具合（作業中に見つけたもの）

- 地図の数値の書式（`region_map.gd` `_number`）：0.01 未満と 100 万以上を `"%.3e"` で書いていたが、GDScript の書式に `e` はなく、エラーになっていた（二酸化硫黄の遠い点で発生。塩化水素でも起こり得た）。小さい値は有効数字 3 桁の小数、大きい値は桁区切りの整数にした。
- 鉛室法の工場が、地図・3D の札と地域の画面の工場の行で「硫酸塩法」と表示されていた → 「鉛室法」。
- 鉛室法の工場の詳細で、製品の酸が「排出 H₂O₄S …」と排出に並んでいた → 製品の口（`FactoryProduct::port`）を排出から除いた。成分の式を慣用の順に（H₂SO₄・NaHSO₄・NaNO₃・SO₂）。

## 6. テスト

### Rust（追加・更新）

| 確かめたこと | テスト |
|---|---|
| 回収塔のあるパイロットは入口の読みと、入口・出口の読みだけからの回収率（区間が真値を含む）を持つ。回収塔がなければない。入口の計器のない以前の記録は読みなしで再生される | lab `sulfuric_acid::pilot_and_absorber_test_are_replayable_measurements` |
| 回収塔の主張が、同じ内部の回収塔つきのパイロットの回収率で工業的に確立済みになる。別の内部は ConditionsDiffer、回収塔のないパイロットは証拠にできない、保存の往復 | research `sulfuric_acid::the_absorber_claim_is_established_by_the_pilot_recovery` |
| 実際の画面（`evaluate_known`）は記録がなければ硫酸塩法だけの費用（アンモニア法は推定なし、損益分岐の数値なし）、スカラーの仮の回収率は効かない、条件がなければ既定の条件 | godot `industry_session::public_unknown_estimates_retain_sites_without_hidden_performance`（更新） |
| 実際の画面の費用・説明文・損益分岐・地図が、費用つきの比較（デモの形）と同じ | godot `industry_session::the_actual_screen_states_the_same_recovery_sentence`（更新）、`public_known_recovery_uses_only_the_recorded_measurement_basis`（更新） |
| 上限を超える記録（1.0）は `above_operating_limit`、範囲内は印なし。回収率の文の精度 | godot `industry_session::a_recovery_above_the_operating_limit_is_flagged` |
| 硝石 0・水蒸気 0 は硫酸ができない条件、商人の単価 | godot `economy_session::acid::conditions_without_acid_and_the_merchant_price` |

既存の LOC1 のテストは、回収率の文の精度（{:.2}）に合わせて期待値の作り方だけを変えた。

### Godot（`game/tests/ch1c2_smoke_test.gd`、`tools/test-godot.sh` に登録、撮影は `tools/capture-ch1c2.sh`）

新しいサンドボックスで供給元を調べた後：立地の比較に「鉛室法（硫酸）」→ 記録なし（欄の見出し・選択肢の文、上の注記、推定なしの文、製品「？」、全候補「？」、内訳「？ 銀/t」と文、凡例、研究前後のタブなし）→ 硝石 0・水蒸気 0 の見積り・比較・建設の拒否（コード `no_acid` と確定文言、資金不変、画面の DangerLabel）→ パイロットの日（室 4 m³）を記録 → 「パイロットの記録：第 {日} 日」を選ぶと推定の文・製品の濃度・費用・最安・内訳・調達の行 → 建設の確認（製品・硫黄源・脱硝塔・推定・規模の文）→ 建設（文・資金）→ 硫酸塩法の見積りは自分の酸がないうちは商人 → 4 日運転 → 地域の画面（工場の行の「鉛室法」、原料「硝石」、倉庫「硫酸（{値}%）」）→ 硫酸塩法の見積りと建設の確認は「硫酸：倉庫の硫酸を使います」→ 工場の日が研究ノートに入る → 硫酸を市場で売る（確認の文・売れる）→ 地図の二酸化硫黄・二酸化窒素（切り替え、点の文、目安 40・25、凡例の注記、工場の風下の二酸化硫黄）→ 研究ノートの名前 → 回収塔の主張を試験・対照・検証・再現 → 回収塔つきのパイロットの回収率の行 → パイロットの証拠で工業的に確立済み → 回収塔なしなら行なし → 実際の立地の画面の費用（両方比較）→ 上限の注記（warning 色）→ 回収率の文の精度。各画面で、表示中の文字に内部名・コード・TODO・差し込み記号が出ないことを確かめる。実際の画面が費用つきの比較と同じになったことに合わせて、既存のテストの確認を直した（確かめる内容は減らしていない）：
- P4B（`p4b_smoke_test.gd`）：実際の画面の説明文は、費用つきの比較と同じ文（記録なしは回収率の文＋「アンモニア法の費用は…」）、同じ最安の費用。回収率の書式（{:.2}）。
- M12UI（`location_test.gd`）：デモの画面は、記録なしでは硫酸塩法だけの最安・内訳（候補に「？」）、アンモニア法の代替案・損益分岐の数値なし。
- R2（`r2_smoke_test.gd`）：工場の実績を取り込んだ後の実際の画面は、記録からの推定の回収率で費用を出す（以前は「費用なし」を確かめていた）。
- W3（`w3_fixture.gd`）：港の比較からアンモニア法の工場の地点を選ぶ補助は、硫酸塩法の費用の横にアンモニア法の「？」がある候補も数える。

## 7. スクリーンショット（1280×720、`tools/capture-ch1c2.sh [--skip-build]`）

7 枚とも目で確かめた。

| 内容 | ファイル |
|---|---|
| 立地の比較・鉛室法・記録なし（全候補「？」、推定なしの文、製品「？」） | [ch1c2-location-unrecorded.png](screenshots/ch1c2-location-unrecorded.png) |
| 立地の比較・鉛室法・記録あり（パイロットの記録：第 3 日、推定 77.6%、製品 56.7%、最安 3,968 銀/t の内訳） | [ch1c2-location-recorded.png](screenshots/ch1c2-location-recorded.png) |
| 建設の確認（製品・硫黄源・塔・室の容積・推定・硫黄の格付け・取水口） | [ch1c2-construction.png](screenshots/ch1c2-construction.png) |
| 地域の画面の工場の詳細と倉庫の「硫酸（56.7%）」 | [ch1c2-warehouse-acid.png](screenshots/ch1c2-warehouse-acid.png) |
| 地図の「空気の二酸化硫黄」（工場の地点 280.44 µg/m³、目安を超えています、凡例の注記） | [ch1c2-map-so2.png](screenshots/ch1c2-map-so2.png) |
| パイロットの「窒素酸化物の回収率 65.1%（±0.32）」と工業的に確立済み | [ch1c2-pilot-recovery.png](screenshots/ch1c2-pilot-recovery.png) |
| 実際のサンドボックスの立地の画面の費用（両方比較、記録なし：硫酸塩法の費用と「？」） | [ch1c2-actual-costs.png](screenshots/ch1c2-actual-costs.png) |

撮影時の値（参考）：パイロット（自然硫黄・空気 2 倍・硝石 8・室 4 m³・50 ℃・水蒸気 4 倍、塔なし）の硫酸になった割合 77.6%。PILOT 倍率 0.25（硫黄 250 kg/日、室 100 m³）の建設費 794,865 銀。回収塔の試験（充填 2 m）と、脱硝塔＋充填 2 m の回収塔・硝石 4 のパイロットの回収率 65.1%。

## 8. 最終記録（2026-11-12、ブランチ ch1c2-acid-screens、a0cddc6 の上）

- `tools/test-rust.sh`：単体・統合 740 件成功・失敗 0（無視 1 件は既存の perf1 の記録用テスト）、文書 5 件成功、例の型確認成功（計 745 件）。
- `cargo clippy --workspace --all-targets -- -D warnings` 警告なし、`cargo fmt --all -- --check` 差分なし。
- `python3 tools/check-ui-text.py`：UI TEXT PASS（1898 キー、未登録の日本語 0）。
- `tools/test-godot.sh` 全スイート終了 0（通しで 1 回）：T1 TEXT、M2-G、M5 739、M5.2 536、M6-UI 730、M8 DATA 263／VIEW 75、M9 PROCESS 53／VIEW 23、M9.1 終了 5 ケース、M10G 91、M12UI 790、S SANDBOX 243、M14 121、SX1 73、OPS1 95、T1B 101、R1 263、R2 70、CH1C1 339、**CH1C2 2002**、P4A 204、P4B 257、W2 88、W3 201。SCRIPT ERROR / ERROR / FAIL は 0（WARNING は既存の拒否・改ざんの意図した診断）。
- `tools/capture-ch1c2.sh --skip-build`：CH1C2 PASS（撮影時 2010 件）、7 枚を目で確認。Godot 4.7.2 Compatibility／Mesa llvmpipe、1280×720。
- 撮り直していない既存の画像：R2・LOC1・P4b の立地の比較の画像は、実際の画面に費用が出る前の記録のまま（`r2-location-estimate.png`、`loc1-*.png`、`p4b-location-*.png`）。

## 9. 残課題

1. ~~ソーダ灰の立地の比較の輸送費と注記の食い違い~~ → **解消（CH1c-2.1、11 章）**。実際のサンドボックスの画面は、地域の物流の網（建てた交通を含む）で輸送費を計算する。
2. ~~鉛室法の比較は地図に調達の経路の線を出さない~~ → **解消（P4c、[P4c.md](P4c.md) 3 章）**。
3. ~~鉛室法の推定が上限を超えたときの注記~~ → **解消（CH1c-2.1、11 章）**。
4. デモ（サンドボックスでない）の立地の画面には鉛室法がない。
5. 焼鉱は黄鉄鉱の工場でだけ出る。撮影はセラン盆地の自然硫黄の工場なので、「焼鉱（酸化鉄）」は画面では未確認（名前の対応はテストで確認）。
6. ~~鉛室法の工場の詳細に、運転条件・室の容積・工場の読みの履歴は出していない~~ → **解消（P4c、[P4c.md](P4c.md) 2 章）**。
7. 建設の後の状態の行の文（「…の工場を建てました。」）は、直後の比較の更新で消える（ソーダ灰でも同じ既存の挙動）。
8. 地図の空気のモードは 2 km の格子の点で、工場の真北・真南の列は大気のモデルが値を出さない（灰色）。既存の塩化水素と同じ。
9. パイロットの入口の計器は [暫定] の仮定（出口と同じ仕様）。
10. Windows・Web/Wasm・実 GPU は未確認。

## 10. 変更ファイル

- godot（Rust）：`src/industry_session.rs`（実際の画面の費用、精度、上限の印、`cost_groups` の公開）、`src/economy_session/acid.rs`（拒否、`cost_groups`・製品の濃度・調達先の単価、輸送の kg/t）、`src/economy_session.rs`（拒否のコード、見積りの `acid_supply`）、`src/regional_view.rs`（見積り・工場の `acid_supply`、製品の成分、原料のコード、排出から製品を除く、成分の式）、`src/sulfuric_session.rs`（`operating_choices`、パイロットの `nox_recovery`）。
- lab：`src/sulfuric_acid.rs`（入口の計器と回収率）、`tests/all/sulfuric_acid.rs`。research：`src/sulfuric_acid.rs`（回収塔の主張のパイロットの証拠）、`tests/all/sulfuric_acid.rs`。
- game：`scripts/location_study.gd`、`scripts/contactor_picker.gd`、`scripts/regional_inventory.gd`、`scripts/region.gd`、`scripts/region_map.gd`、`scripts/region_world.gd`、`scripts/research_notebook.gd`、`scripts/sandbox_workspace.gd`、`scripts/sulfuric_panel.gd`、`text/ja.csv`（24 キー追加・2 キー書き換え）、`text/ja.ja.translation`（取り込み）、`tests/ch1c2_smoke_test.gd`（新規）、`tests/p4b_smoke_test.gd`・`scripts/location_test.gd`・`tests/r2_smoke_test.gd`・`tests/w3_fixture.gd`（実際の画面の費用に追従）。
- tools：`capture-ch1c2.sh`（新規）、`test-godot.sh`（登録）。
- docs：本書、`godot/screenshots/ch1c2-*.png`（7 枚）、`text/inline-exceptions.json`（差し込み名 2 つ）、`text/catalog-review.md`（再生成）。

## 11. CH1c-2.1 — 立地の比較の輸送費を実際の網で計算する／文言の確定（2026-11-12）

### 変更

1. **ソーダ灰の比較の輸送費（9 章の 1）**。実際のサンドボックスの立地の画面のソーダ灰の比較は、公開の地図（建てた交通を含まない）で輸送費を計算していた。いまは、その地域の物流の網（`RegionalIndustry::freight_network`：今日の公開の地図＋プレイヤーが建てたパイプライン・馬車軌道、今日の水に沈む道を除く。建設の見積り・既存の工場・市場の荷が通る網と同じ）で計算する。注記「輸送費は、いまの交通（建設済みのパイプライン・馬車軌道を含む）で計算しています。」は変えていない（この変更で、注記のとおりになった）。デモの画面（サンドボックスでない）は公開の地図のまま。
   - Rust：`IndustryState` に `actual_network`（なければ公開の地図）。`IndustrySession::synchronize_transport(economy, world, region)` が `EconomySession::region_freight_network` から網を取り込む（`synchronize_world` は取り込んだ網を捨てる。古い網が残らない）。比較の候補・端子・岸の点が網になければ、孤立した点として足す（`PublicScenario::routed_over`）。地図の表示（`map`）は公開の地図のまま。
   - GDScript：`location_study.gd` の `refresh()` が、サンドボックスのとき `SandboxWorkspace.synchronize_comparison_transport` を呼ぶ。
   - 鉛室法の比較は、もともと地域の網（`compare_lead_chamber_sites_in`）。
2. **価格の注記**（4 章の 1）：「19 世紀の史料から換算した推定です」に確定。
3. **TODO(仮) の確定**（4 章の 2〜5）：仮の文のまま確定。
4. **鉛室法の推定が上限を超えたときの注記（9 章の 3）**：`compare_lead_chamber_sites_in` の結果に `above_operating_limit`（`RecordedConversion::AboveOperatingLimit`）を足し、アンモニア法の上限の注記と同じ場所・同じ見た目（`limit_note`、warning 色、内訳の推定の行の下）に「推定の割合が、この運転条件で届く上限を超えています。上限の値で計算しています。」（キー `location_study.render_stage.above_operating_limit_lead`）。

### テスト

| 確かめたこと | テスト |
|---|---|
| 網に線がないとき公開の地図と同じ輸送費。同じ地域に塩水のパイプラインを建てる前と後で、岸の工場の候補地の輸送費が下がる。比較の塩水の運賃は、建設の見積り（`quote_build_intake`）の塩水の運賃と一致（各区間の丸め以内） | godot `industry_session::the_soda_comparison_routes_over_the_regions_network_with_its_lines` |
| サンドボックスの画面：ソーダ灰・硫酸の注記の確定文、輸送費の注記、馬車軌道を建てる前と後で岸の候補地の（硫酸塩法の）輸送費が下がる（網の取り込みをやめると失敗することを確認）、鉛室法の上限の注記（warning 色。範囲内では出ない）。表示中の文字に内部名・TODO・差し込み記号がない | `game/tests/ch1c2_1_smoke_test.gd`（`tools/test-godot.sh` に登録、撮影は `tools/capture-ch1c2_1.sh`） |

鉛室法の上限の注記は、研究室の実験では「届く上限を超える割合」を記録できないので、画面のテストでは本物の段階（パイロットの記録からの推定）に印だけ付けて描き直している。DTO の `above_operating_limit` が `AboveOperatingLimit` から出ることは Rust 側の型で保証される（`matches!`）。

### スクリーンショット（1280×720、目で確認）

| 内容 | ファイル |
|---|---|
| ソーダ灰・硫酸塩法・岸の候補地（#13605）、馬車軌道の前：輸送 4,139 銀/t、合計 7,136 銀/t。上の注記は史料からの換算 | [ch1c2_1-soda-before.png](screenshots/ch1c2_1-soda-before.png) |
| 同じ候補地、湖岸の点から候補地へ馬車軌道を建てた後：輸送 3,984 銀/t、合計 6,980 銀/t | [ch1c2_1-soda-with-line.png](screenshots/ch1c2_1-soda-with-line.png) |
| 鉛室法・パイロットの記録：第 3 日（推定 77.6%）に、上限の注記（warning 色）。上の注記は H₂SO₄ の文 | [ch1c2_1-lead-limit.png](screenshots/ch1c2_1-lead-limit.png)（印は画面のテストが付けたもの） |

### 残課題

- 鉛室法の上限の注記を、実際に上限を超える記録で出す手順は、研究室で作れない（上の注記）。
- 前の章の 2・4〜10 は変わらない。
