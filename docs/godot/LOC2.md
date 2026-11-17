# LOC2 — 精製の見積もりを、プレイヤーが分析した鹹水の組成から

[proc5-brine-purification.md](../design/proc5-brine-purification.md) の「LOC2」節およびコーディネーターの決定（2026-11-17）に基づき、立地の比較と建設確認の見積もりで使う鹹水精製（PROC5）の設計を、真の湖沼在庫・真の組成ではなく、**プレイヤーが分析した試料の報告（`SurveyReport`）** のみから求めるようにした。
工場を建てた後の運転・実際の建設費引落・物質収支（`build_*`／`RegionalIndustry` の日次処理）、硫酸塩法、鉛室法、地域 6（`AridPlateau`）は変更していない。

背景： [LOC1.md](./LOC1.md)（記録からの推定による立地計算）・[R3c.md](../core/R3c.md)・[PROC5b.md](../process/PROC5b.md)・[PROC5c.md](./PROC5c.md)。

---

## 1. 分析報告の選択・換算の式・欠測と仮定

実装：[`crates/chemifacta-economy/src/regional/brine.rs`](../../crates/chemifacta-economy/src/regional/brine.rs)（`AnalyzedBrine`・`design_from_knowledge`・`analyzed_brine_design`）。

### 1.1 使う分析報告の選択

1. 地域の種類が `AridPlateau`（地域 6）でないとき、水源の湖 `SurveyTarget::Lake(lake_id)` を対象とし、`Property::DissolvedComponentMgPerWaterLiter(_)` を 1 つ以上持つ `SurveyReport` を探す。
2. 該当報告のうち **`(r.day, r.id)` が最大** のもの（いちばん新しい日の分析、同日なら `id` が大きい報告）を採用する。真の湖在庫（`lake.stock`）・真の塩組成は見積もり経路で一切参照しない。
3. 必須 4 成分 **`NaCl`（> 0）・`MgCl2`・`CaCl2`・`Na2SO4`** がすべて同じ報告に含まれているときだけ `Some(AnalyzedBrine { design, day })` を返す。1 つでも欠けている（または `NaCl == 0`）ときは未分析と同じく `Ok(None)` とする。

### 1.2 分析値（mg / 水 1 L の塩の成分）から精製の入力（イオンの量）への換算式

分析の報告は水 1 L 当たりの溶存塩成分の質量濃度 $c_i$ [$\text{mg / L H}_2\text{O}$] の中心値 `estimate.value`（`FieldSample::analyse` により 100 mg/L 刻みで量子化、区間の中心値）を記録している。

1. **中性塩質量比**（$\text{kg } i / \text{kg NaCl}$）：
   $$r_i = \frac{c_i}{c_{\text{NaCl}}} \quad \left(i \in \{\text{MgCl}_2,\ \text{CaCl}_2,\ \text{Na}_2\text{SO}_4\} \text{、および報告に含まれていれば } \text{KCl}\right)$$
2. **モル流量への変換と完全電離**（`BrinePurificationDesign::raw_salt` → `chemifacta_core::brine_purification::ionize`）：
   流れ図基準の $\text{NaCl}$ モル流量 $n_{\text{NaCl}}$（`6.0 * flow_scale` mol/s）に対し、各塩の中性塩モル流量を
   $$n_i = n_{\text{NaCl}} \cdot \frac{M_{\text{NaCl}}}{M_i} \cdot r_i$$
   とし、水相強電解質として完全電離させる：
   - $\text{NaCl} \to \text{Na}^+ + \text{Cl}^-$
   - $\text{MgCl}_2 \to \text{Mg}^{2+} + 2\,\text{Cl}^-$
   - $\text{CaCl}_2 \to \text{Ca}^{2+} + 2\,\text{Cl}^-$
   - $\text{Na}_2\text{SO}_4 \to 2\,\text{Na}^+ + \text{SO}_4^{2-}$
   - （報告にある場合のみ）$\text{KCl} \to \text{K}^+ + \text{Cl}^-$

### 1.3 仮定・分析に含まれない成分の扱い

- **中心値のみ使用**：見積もりは報告の中心値 `estimate.value` のみから計算し、`absolute_uncertainty` による幅や電荷誤差余裕（`charge_uncertainty_c_per_mol_nacl = 0.0`）は見込まない。
- **中性塩への一意割り当ての仮定**：`SurveyReport` は主要中性塩（`NaCl`・`MgCl2`・`CaCl2`・`Na2SO4` および存在時の `KCl`）の質量濃度のみを保持し、これら以外の溶存種・錯体・pH・懸濁固相・汚染物質（`extra_components_kg_per_kg_nacl`）は空とする。
- **分析に含まれない成分の除外**：報告に含まれない `KCl`（現行の `extract_surface_water`／`validate_samples` が非対応の場合を含む）や汚染物質は `impurities_kg_per_kg_nacl`／`extra_components_kg_per_kg_nacl` に補わず入力に含めない。
- **立地の比較の精製条件**：`PurificationSettings::bundled()` の既定値（`lime_soda`、石灰比 1.05、ソーダ灰比 1.05、沈降 6 時間など）で統一計算する。

---

## 2. 未分析・分析あり時の振る舞い（立地比較・建設確認）

### 2.1 状態の区別

| 湖の調査・分析状態 | 立地の比較（アンモニア法 / 両方） | 建設確認ダイアログ（`lime_soda` / `bypass` とも） |
|---|---|---|
| 完全に未調査（`BulkSalt`・`NaCl` ppm なし） | 従来どおり供給元なし（候補なし・`MissingSource(Brine)`） | 従来どおり供給元不足 |
| 未分析（`BulkSalt` ＋ `NaCl` ppm はあるが 4 塩の分析が欠如） | 候補を「？」（両方比較では硫酸塩法の横に「？」）、`unestimated = true`、`missing_estimates` に `"brine"`、`brine_analysis_day = null`。内訳に確定文言「アンモニア法の費用は、原料の鹹水を分析するまで見積もれません。」、凡例に「？：回収率・石灰石の量・鹹水の組成のどれかをまだ測っていないため、見積もれない」、損益分岐は「？」銀/kg。硫酸塩法単独・鉛室法は不変。 | `KnownFactoryQuote::UnanalysedBrine`（`ok: true`, `brine_estimated: false`, `construction_cost: null`, `product_kg_per_day: null`, `water_m3_per_day: null`, `upkeep_per_day: null`, `intakes: []`, `intake_index: null`）。規模は「規模：基準の %s 倍」のみ、建設費は「？」 銀、取水口比較なし、警告文「鹹水を分析していないため、精製の薬剤の量と日量は見積もれません。」を表示。**確定建設は可能**（実湖沼在庫＋選択中の `PurificationSettings`＋デフォルト取水口で建つ）。 |
| 分析あり（4 塩そろった最新分析あり） | 分析日と中心値から精製設計を作って計算。アンモニア法候補の内訳注記 `LocationBrineAnalysisNote` に「鹹水の組成は、第 %d 日の分析の値で計算しています。」を表示（未回収で費用が出ない候補では表示しない）。 | 分析値から `construction_cost`・`product_kg_per_day`・`intakes`・`water_m3_per_day` を計算（薬剤量の新規行は追加しない）。 |

実装：[`crates/chemifacta-economy/src/regional.rs`](../../crates/chemifacta-economy/src/regional.rs)（`KnownFactoryQuote`・`UnanalysedBrineQuote`・`RegionalIndustry::quote_build_known`）、[`crates/chemifacta-planet/src/world.rs`](../../crates/chemifacta-planet/src/world.rs)（`World::quote_factory_known`）、[`crates/chemifacta-godot/src/regional_view.rs`](../../crates/chemifacta-godot/src/regional_view.rs)（`known_quote_view`）、[`crates/chemifacta-godot/src/economy_session.rs`](../../crates/chemifacta-godot/src/economy_session.rs)・[`regions.rs`](../../crates/chemifacta-godot/src/economy_session/regions.rs)、[`crates/chemifacta-godot/src/industry_session.rs`](../../crates/chemifacta-godot/src/industry_session.rs)、[`game/scripts/location_study.gd`](../../game/scripts/location_study.gd)、[`game/text/ja.csv`](../../game/text/ja.csv)。

---

## 3. R3c 予熱部つき記録の由来ごとの扱い（Q2 案 A）

[`crates/chemifacta-research/src/preheater.rs`](../../crates/chemifacta-research/src/preheater.rs) の `Notebook::predict_works_limestone_with_basis` と [`crates/chemifacta-industry/src/recorded.rs`](../../crates/chemifacta-industry/src/recorded.rs) の `ProcessPlan::solve_at_estimates_with_basis` で、記録の由来（`LimestoneBasis`）ごとに以下を使い分ける：

- **工場の実績（`Works` → `LimestoneBasis::TotalPlant`）**：
  工場の窯実績（`recorded_feed_and_scale`）は **蒸留器側の石灰 ＋ 精製の石灰** を合わせた総窯 $\text{CaCO}_3$ であり、正味輸出製品 1 t（`metrics.product_kg_s`）当たりの値として記録される。`LimestoneMeter` は従来どおり総石灰 `lime + additional_lime_mol_s` と `gas` の最大値を `metrics.product_kg_s` で割った値に対し、予熱部の等価段効率を二分法で合わせる。
- **母液のパイロット（`MotherLiquorPilot` → `LimestoneBasis::StillOnly`）**：
  母液パイロットは純 $\text{NaCl}$ 基準の炭酸化塔母液 10 mL から **蒸留器側の $\text{CaCO}_3$ だけ** を、精製用ソーダ灰抜き取りを考慮しない粗塔ソーダ 1 t 当たりで測っている。そのため二分法で予熱部段効率を合わせる段階（`LimestoneMeter`）では：
  1. 精製用の石灰 `additional_lime_mol_s = 0.0` とし、
  2. 分母に正味製品ではなく抜き取り前の粗塔ソーダ流 `"gross-product"`（無精製流れ図では `metrics.product_kg_s`）を用いて、
     $$\text{LimestoneMeter}_{\text{still}}(\eta) = \frac{\max(\text{still lime}(\eta),\ \text{CO}_2\text{ shortfall}(\eta)) / \text{decomposed} \times M_{\text{CaCO}_3}}{\dot{m}_{\text{gross-product}}}$$
     をパイロット記録値に一致させる（精製ソーダ循環による総負荷増加や精製石灰をパイロット値と直接比べて範囲外誤判定になるのを防ぐ）。
  3. その後、得られた $\eta$ のまま分析鹹水の `brine_purification` を有効にして流れ図全体を解き直す。結果の計画（正味輸出製品 1 t 当たり）は、循環ソーダ灰比 $1 + \text{soda\_recycled}/1000$ に応じた蒸留器分と精製の石灰 `additional_lime_mol_s`（およびキルン分解 $\text{CO}_2$ による補給抑制を反映）を上に足した総窯 $\text{CaCO}_3$ を与える。

実測（[`r3c_smoke_test.gd`](../../game/tests/r3c_smoke_test.gd)）：地域 1 鹹水下でパイロット値 `982.4 kg/t`（粗塔ソーダ基準）に対して範囲外注記なし（`limit_note.visible == false`・`limestone_outside_range == false`）となり、候補の総石灰石投入量は `2610.8 kg/t`（正味製品基準・精製込み）となる。

---

## 4. 見積もりと実建設費の誤差根拠（M14・W3 実測）

建設確認の見積もりは `FieldSample::analyse` による **100 mg/L 単位の量子化（±50 mg/L）** および **未分析／非収録の微量成分（`KCl`）** を含まない分析値から計算される一方、実際の建設時の引落・運転設計は真の湖沼在庫から計算される。

| 試験 | 条件 | 見積 `quote.construction_cost` | 実引落 `paid` | 実測差 `paid - quoted` | 相対差 | 設定した許容式 |
|---|---|---|---|---|---|---|
| [`m14_smoke_test.gd`](../../game/tests/m14_smoke_test.gd) L116 | 地域 1・0.25 倍・`lime_soda` | `667,113 銀` | `667,111 銀` | `-2 銀` | `-0.0003%` | `abs(paid - quoted) <= maxi(20, int(ceil(float(quoted) * 0.001)))`（≤ `668 銀`） |
| [`w3_smoke_test.gd`](../../game/tests/w3_smoke_test.gd) L299 | 地域 2 海水・1.0 倍・`lime_soda` | `4,378,138 銀` | `4,377,846 銀` | `-292 銀` | `-0.0067%` | 同式（0.1%、≤ `4,379 銀`） |

`0.1%`（最低 `20 銀`）は、100 mg/L 量子化誤差（海水約 36 g/L に対して ±50 mg/L ≈ 0.14% 濃度の設備容量寄与）と KCl 差分（実測 −0.0067%）をカバーしつつ過大な許容にならない幅として選んだ。

---

## 5. B3・R3c に伴う既存試験の調整一覧（Q1・Q2 案 A）

地域 1 の単機比較で硫酸塩法が最安（`4,365 銀/t`）に留まるのは [PROC5b.md](../process/PROC5b.md) 15.2（B3）に沿ったモデルの正しい結果であり、`Stage::evaluate` は変えていない。更新した既存試験と理由は次のとおり：

| ファイル | 対象試験・箇所 | 変更内容と理由 |
|---|---|---|
| [`industry_session.rs`](../../crates/chemifacta-godot/src/industry_session.rs) | `explanation_break_even_and_grouping_follow_the_same_evaluations` | 地域 1 では `route: "solvay"` で研究による費用低下を確認し、さらに不純物の少ない地域 2（`CoastalPort` 海水）を生成して `route: "both"` で研究前後の最適製法が `leblanc -> solvay` へ逆転し最適地が移ることを検証（Q1 案 A）。 |
| [`industry_session.rs`](../../crates/chemifacta-godot/src/industry_session.rs) | `research_and_a_short_brine_pipe_at_the_shore_site` | 海岸サイトが `before`・`after` ともアンモニア法を比較対象としているため、`gap_before` を `at(&before, Solvay) - b0.total_cost_per_t` に揃え、研究による岸側費用低下と最安差縮小を検証。 |
| [`industry_session.rs`](../../crates/chemifacta-godot/src/industry_session.rs) | `recorded_costs_follow_the_estimate_not_the_model` | `demo()` が分析済み `demo_brine` を使うようになったため、期待値を求める `SodaSettings` にも同じ `demo_brine_design()` を渡して一致を検証。 |
| [`industry_session.rs`](../../crates/chemifacta-godot/src/industry_session.rs) | `a_pre_heater_needs_the_recovery_and_the_limestone` | `add_factory_limestone` の投入値を `demo_brine` 込みの予熱部範囲内（総窯 $\text{CaCO}_3$）に変更。 |
| [`industry_session.rs`](../../crates/chemifacta-godot/src/industry_session.rs) | `pre_heater_costs_follow_the_records_not_the_model` | 母液パイロット節で `limestone_outside_range == false` と `LimestoneBasis::StillOnly` による精製上乗せ後 $\text{CaCO}_3$ の一致を検証し、工場実績節でも `demo_brine_design()` を反映（Q2 案 A）。 |
| [`location_test.gd`](../../game/scripts/location_test.gd) | L27–35・L92–100（M12UI） | 地域 1 `"both"` が硫酸塩法維持であることを確認しつつ `"route": "solvay"` で研究による費用低下を検証。`operating` は岸側 `#13281` の `"solvay"` 代替案費用低下と最安とのギャップ縮小を検証（Q1 案 A）。 |
| [`r3c_smoke_test.gd`](../../game/tests/r3c_smoke_test.gd) | L169 | 範囲外の注記が出ないこと（`not view.limit_note.visible`・`not after.limestone_outside_range`）と、サイト消費石灰石がパイロット単体の蒸留器値に精製分を上乗せした値であることを検証（Q2 案 A）。 |
| [`m14_smoke_test.gd`](../../game/tests/m14_smoke_test.gd) / [`w3_smoke_test.gd`](../../game/tests/w3_smoke_test.gd) | L116 / L299 | 見積と実建設引落の厳密 `==` を上記 0.1%（最低 20 銀）許容検査に変更。 |

---

## 6. スクリーンショット（1280×720、`RenderingServer.frame_post_draw` で確認）

| ファイル | 確認内容 |
|---|---|
| `loc2-comparison-unanalysed.png` | 回収率記録あり・鹹水未分析（`BulkSalt` + `NaCl` ppm のみ、アンモニア法）：地図全候補「？」、合計「？ 銀/t」、建設費「？ 銀」、内訳・説明文に確定文言「アンモニア法の費用は、原料の鹹水を分析するまで見積もれません。」、凡例に「？：回収率・石灰石の量・鹹水の組成のどれかをまだ測っていないため、見積もれない」。 |
| `loc2-comparison-analysed.png` | 分析あり（第 2 日）の比較：右欄上部に注記「鹹水の組成は、第 2 日の分析の値で計算しています。」、全候補の費用と内訳を表示。 |
| `loc2-confirm-unanalysed.png` | 鹹水未分析時の建設確認モーダル：建設費「？ 銀」、規模「規模：基準の 1.0 倍」（`kg/日` なし）、取水口欄なし、黄色の警告「鹹水を分析していないため、精製の薬剤の量と日量は見積もれません。」、「この場所に建てる」は有効で確定建設可能。 |
| `loc2-confirm-analysed.png` | 分析あり時の建設確認モーダル：建設費 `407,099 銀`、規模「規模：基準の 0.1 倍（設計能力 28 kg/日）」、取水口選択あり、未分析警告なし。 |

![unanalysed comparison](screenshots/loc2-comparison-unanalysed.png)
![analysed comparison](screenshots/loc2-comparison-analysed.png)
![unanalysed confirmation](screenshots/loc2-confirm-unanalysed.png)
![analysed confirmation](screenshots/loc2-confirm-analysed.png)

---

## 7. 残課題・限界

1. **分析の組成範囲の限界**：`RegionalIndustry::extract_surface_water`／`WorldSession::validate_samples` が現在 `KCl` や汚染物質の試料報告を扱っていないため、見積もりの `BrinePurificationDesign` には `KCl` やその他微量・汚染成分が入らない（4 塩中心値＋量子化による微小差の要因）。
2. **分析中心値の量子化誤差**：`FieldSample::analyse` は 100 mg/L 単位で量子化するため、実建設費・実運転とはわずかな差（M14 実測 `-2 銀`、W3 実測 `-292 銀`）が生じる。不確かさ幅（`absolute_uncertainty`）を使った感度・上限見積もりは対象外。
3. **B3 の製法非対称性**：[LOC1.md](./LOC1.md) §6.6 のとおり、地域 1 の比較では硫酸塩法が純 NaCl 価格・アンモニア法が原水全成分精製のままである（別タスク B1 で扱う）。

---

## 8. 変更範囲と検証

- Rust：`crates/chemifacta-economy/src/regional/brine.rs`・`crates/chemifacta-economy/src/regional.rs`、`crates/chemifacta-planet/src/world.rs`、`crates/chemifacta-industry/src/recorded.rs`・`crates/chemifacta-industry/tests/all/r3c_recorded.rs`、`crates/chemifacta-research/src/preheater.rs`、`crates/chemifacta-godot/src/{regional_view.rs, economy_session.rs, economy_session/regions.rs, industry_session.rs}`
- UI・文言：`game/scripts/location_study.gd`、`game/text/ja.csv`、`game/text/ja.ja.translation`、`docs/text/catalog-review.md`
- Godot 試験：`game/scripts/location_test.gd`、`game/tests/{p4b_smoke_test.gd, proc5c_smoke_test.gd, r3c_smoke_test.gd, m14_smoke_test.gd, w3_smoke_test.gd}`
- 文書・画像：本書、`docs/godot/screenshots/loc2-*.png`（4 枚）

### 検証コマンドと結果

- `cargo fmt --all -- --check`：通過
- `cargo clippy --workspace --all-targets -- -D warnings`：通過（警告 0 件）
- `python3 tools/check-ui-text.py`：`UI TEXT PASS: 2090 keys; 0 uncatalogued Japanese literals; 197 documented non-UI exceptions`
- `tools/test-rust.sh`：単体・統合 `850 passed, 0 failed, 1 ignored`（既存の無視 1 件）、doc テスト `5 passed, 0 failed`（合計 `855` 件）、examples チェック通過
- `tools/test-godot.sh --only check-ui-text,text,location,p4a,p4b,p4c,r3c,m14,w3,proc5c,ui1`（触れた画面スイートすべて）：全 11 スイート通過（`text`: 2090 messages, `location`: 799 checks, `m14`: 110, `r3c`: 149, `p4a`: 82, `p4b`: 270, `p4c`: 59, `w3`: 204, `ui1`: 420, `proc5c`: 266 checks）。全スイート通しはコーディネーターのマージ時に実施。
