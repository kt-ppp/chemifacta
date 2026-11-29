# ACID2d-2 — 硫安工場・塩酸の吸収塔・立地の比較

2026-11-29 / Worker（Antigravity、Gemini 4 Hydrogen）。ブランチ `acid2d2-ammsulfate`。  
設計：[acid2-acids-fertilizer.md](../design/acid2-acids-fertilizer.md)（「ACID2d の設計」決定 6〜8・「ACID2d-2 の画面」・「ACID2d-2 の追加の決定」）。データ：[FERTMKT1a.md](FERTMKT1a.md)（表 5-B・4.2・4.3 章）。中核：[ACID2b.md](ACID2b.md)（硫安の晶析・HCl の吸収・アンモニアの定量）。関連：[MET1d-1.md](MET1d-1.md)、[MET1d-2.md](MET1d-2.md)、[ACID2d-1.md](ACID2d-1.md)。

分類：**[史料]** 当時の統計・出典の数値、**[推算]** 式とデータから求めた値、**[暫定]** 今後の実測・設計で置き換える仮決め、**[簡略化]** モデル上の省略、**[設計判断]** コーディネーターの追加決定・境界の決め。

## 0. コーディネーターの追加決定（ACID2d-2）

| 項目 | 決定 |
|---|---|
| 1. コークス炉のガス洗浄塔と処分 | コークス炉に付け足し設備「ガスの洗浄塔」（建設費 `15,000 銀/(t/日)`、石炭 `1 t` あたり洗浄水 `0.05 t`、`[暫定]` 回収率 `90%` で遊離 `NH3(g)` をアンモニア水へ吸収）を追加。処分釦は「タールを処分する」「アンモニア水を処分する」へ分割し、アンモニア水は倉庫品目として残して売買不可とする。 |
| 2. 定量分析と売る窓の一般化 | `FertilizerPanel` の「硫安製造」「リンの分析」タブへ「アンモニアを定量する」（`AssayAmmonia`：石灰蒸留＋標準硫酸捕捉＋NaOH 逆滴定）を追加し、倉庫の `works:ammonia_liquor`・`works:ammonium_sulfate` を分析可能にする。売る窓 `works.fertilizer.sell_dialog` は品目名差し込み型へ一般化し、倉庫の `肥料（硫安）` へ売る釦を追加して窒素（N）成分で市場売却する。 |
| 3. 硫安工場（飽和槽法） | 歴史の Feldmann 蒸留塔＋硫酸飽和槽法を採用：`0.1〜50 t/日`、人員 `2〜6` 人（比例補間）、地図記号 `▷`。母液を飽和槽へ循環し、廃液（bottoms）のみ川へ排出する（液全体は煮詰めない）。倉庫に `quicklime`（`CaO`）があれば固定アンモニアも化学量論で遊離させる。蒸気用燃料はボイラ熱収支から計算し、設定へ `12 GJ/t` を強制合わせ込みしない。 |
| 4. ルブラン法の塩酸吸収塔 | ソーダ工場（ルブラン法、`Sulfate`）に後から付けられる吸収塔（建設費は食塩処理量に比例：`3.0 m³/(t NaCl/日) × 2,000 銀/m³`）。給水量の既定値 `1.43 kg H2O/kg 食塩`、許容範囲 `0〜5.0`、事後変更可。回収した塩酸は倉庫 `works_store["hydrochloric_acid"]`（「塩酸」）へ入れ、市場は作らない。未吸収 `HCl(g)` は大気（`hcl-emission`）へ排出し、処分費も未回収残余分のみに課す。 |
| 5. 立地の比較（「過リン酸石灰」「硫安」） | 分析記録のある原料だけで試算する（未分析時は `NoPhosphateAnalysis` / `NoLiquorAnalysis`、コークス炉未建設時は `NoCokeOvens`）。鉛室硫酸は表示都市の基準価格＋輸送で計上する。 |

## 1. 実装

| 部分 | 場所 | 内容 |
|---|---|---|
| 設定データ | [works.toml](../../data/economy/works.toml) | `[coke_scrubber]`（`15,000 銀/(t/日)`、回収率 `0.90`、洗浄水 `0.05 kg/kg 石炭`）、`[ammonium_sulfate]`（`0.1〜50 t/日`、人員 `2〜6`、`still_overhead_water_share = 0.05`、`saturator_evaporate_water_share = 0.92`、`saturator_temperature_k = 303.15`、`saturator_contact_ntu = 6.0`、`boiler_efficiency = 0.6667`、`ambient_k = 298.15`、`boiling_k = 373.15`）、`[hcl_absorber]`（`3.0 m³/(t NaCl/日)`、`2,000 銀/m³`、既定水比 `1.43`、上限 `5.0`、`contact_ntu = 4.5`、`cooling_w_per_k_per_t_nacl_day = 600.0`）。 |
| 地域工場・倉庫 | [ammonium_sulfate.rs](../../crates/chemifacta-economy/src/regional/works/ammonium_sulfate.rs)、[works.rs](../../crates/chemifacta-economy/src/regional/works.rs)、[superphosphate.rs](../../crates/chemifacta-economy/src/regional/works/superphosphate.rs)、[regional.rs](../../crates/chemifacta-economy/src/regional.rs) | `HclAbsorberConfig`、`AmmoniumSulfateWorksSettings::still_duty_j_per_kg_liquor`、`build_ammonium_sulfate_works_in`、`set_ammonium_sulfate_works`、`liquor_free_nh3_mol`、一般化売却 `take_fertilizer_for_sale`、河川取水フォールバック付き洗浄塔・廃液排出、給水 `0`（回収率 `0 %`）対応および回収済み HCl の大気処分料免除（`split_water_bystanders`・`operation_charges_for`）、`feedstock_lot` 公開。 |
| 惑星統合・立地比較 | [fertilizer_site.rs](../../crates/chemifacta-planet/src/fertilizer_site.rs)、[world.rs](../../crates/chemifacta-planet/src/world.rs)、[lib.rs](../../crates/chemifacta-planet/src/lib.rs)、[bal5_play.rs](../../crates/chemifacta-planet/examples/bal5_play.rs) | `FertilizerProduct`、`FertilizerUnestimated`、`FertilizerComparison`、`compare_superphosphate_sites`、`compare_ammonium_sulfate_sites`、`steady_state_saturator`（定常飽和槽 8 サイクル反復）、`DeliveryGraph` による全 6 地域・地域間輸送評価、`World` への吸収塔・硫安工場・洗浄塔・分割処分・一般化肥料売却 API、`bal5_play fert_compare` 計測モード。 |
| Godot 橋渡し | [works.rs (godot)](../../crates/chemifacta-godot/src/economy_session/works.rs)、[mines.rs](../../crates/chemifacta-godot/src/economy_session/mines.rs)、[fertilizer_session.rs](../../crates/chemifacta-godot/src/fertilizer_session.rs)、[regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs)、[planet_view.rs](../../crates/chemifacta-godot/src/planet_view.rs) | 硫安工場見積・建設・燃料変更、コークス炉洗浄塔・分割処分、吸収塔確認用見積・装着・水量変更（`hcl_absorber_view`）、`analyzed_feedstock_keys`、一般化肥料売却見積・実行、`start_compare_fertilizer_in` / `fertilizer_stage_view`、惑星輸送荷物表示名 `hydrochloric_acid` / `ammonium_sulfate`。 |
| 画面・文言・試験 | [works_panel.gd](../../game/scripts/works_panel.gd)、[regional_inventory.gd](../../game/scripts/regional_inventory.gd)、[fertilizer_panel.gd](../../game/scripts/fertilizer_panel.gd)、[location_study.gd](../../game/scripts/location_study.gd)、[region_map.gd](../../game/scripts/region_map.gd)、[saved_text.gd](../../game/scripts/saved_text.gd)、[ja.csv](../../game/text/ja.csv)、[inline-exceptions.json](../../docs/text/inline-exceptions.json)、[acid2d2_smoke_test.gd](../../game/tests/acid2d2_smoke_test.gd)、[acid2d1_smoke_test.gd](../../game/tests/acid2d1_smoke_test.gd)、[w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd)、[test-godot.sh](../../tools/test-godot.sh) | `▷ 硫安工場` の建設・詳細行・地図凡例、コークス炉洗浄塔・分割処分釦、実験台 `FertilizerPanel` の表示中地域参照（`RegionWorkspace.region`）とバッチ液からの定量分析用試料分取（`20 g`）・`works:phosphate_rock` 酸分解分析、ルブラン工場の吸収塔ブロック配置（`lead_chamber` 外へ移動）・確認窓・給水量設定・倉庫 `塩酸`（売る釦なし）、立地比較「過リン酸石灰」「硫安」のゲート文言・結果表示。 |

## 2. 化学・熱収支・立地の検証（実測）

### 2.1 硫安工場の熱収支と `FERTMKT1a` 4.2（`12 GJ/t` 目安）
- `AmmoniumSulfateWorksSettings::still_duty_j_per_kg_liquor` は液加熱の顕熱 `4184.0 × (373.15 - 298.15) = 313,800 J/kg` と塔頂追い出し蒸気潜熱 `0.05 × 2,257,000 = 112,850 J/kg` の合計 `426,650 J/kg` 液を算出し、`boiler_efficiency = 0.6667` で割って石炭・木炭・薪の必要量へ換算する。
- **実測**（`crates/chemifacta-economy/tests/all/acid2d2_ammsulfate.rs::coke_scrubber_split_disposal_and_ammonium_sulfate_heat_conservation`）：ガス洗浄塔付きコークス炉からの実液＋生石灰併用・4 日連続運転（母液循環あり）において、`still_heat_gj / (total_as_kg / 1000)` は目標 **`< 12.0 GJ/t`** を満たして合格し、`acid2d2-as-works.png` の R3 実運転（`0.5 t/日` 系、洗浄塔液＋R1 鉛室酸）でも **硫安 `0.058 t/日`・石炭 `0.023 t/日`（硫安 1 t あたり石炭 `0.396 t`）** となった。
- 洗浄塔なし（固定アンモニアのみ）で稼働させた場合、生石灰なしでは固定アンモニアはそのまま廃液へ抜け、生石灰投入時のみ化学量論（`2 CaO : 2 NH4+` 相当）で遊離化されること、および元素（N・S・C・H・O・Ca）・質量保存を確認した。

### 2.2 塩酸の吸収塔と `FERTMKT1a` 4.3（1863 年アルカリ法）
- ルブラン法（`0.1x` Pilot と `1.0x` の比率検証 `ratio ≈ 10x ± 0.25`）で吸収塔建設費が装置容積に比例し、既定給水比が `1.43 kg H2O/kg NaCl`（許容上限 `5.0`、範囲外拒否）であることを確認した。
- **実測**（`acid2d2-hcl-absorber-rows.png`）：R1 ルブラン工場において、装着前の大気排出 `305.48 kg HCl/日` から、装着後（水 `0.711 t/日`）に **回収塩酸 `1.07 t/日`（濃度 `28.2 %`）・大気残余 `3.39 kg/日`（回収率 `98.9 %`）** を達成し、1863 年アルカリ法（`≥ 95 %`）・英国平均実績水準と一致した。地域質量監査 `conservation_audit`・施設元素監査 `works_audit`・惑星監査 `planet_audit` がいずれも `balanced == true` で一致し、塩酸ロット内の陽陰イオン電荷均衡（`|h_plus - cl_minus| < 1e-3`）および `0.1x` Pilot ↔ `1.0x` のスケール不変性（回収率・濃度差 `< 0.005`）・給水 `0` での大気全量放出・決定論的スナップショット再現も確認した。

### 2.3 立地の比較：`過リン酸石灰` vs `硫安` と日送り性能（`bal5_play fert_compare --release`）
シード `8141`・全 6 地域の立地比較および 1 地域／惑星日送り実測：

| 地域 | 過リン酸石灰 最安地点 `(x, z km)` | 費用 (`銀/t`) | 硫安 最安地点 `(x, z km)` | 費用 (`銀/t`) | 立地が分かれる理由 |
|---:|---|---:|---|---:|---|
| R1 | `#19400` `(20.0, 30.0)` | `30,179.92` | `#160` `(40.0, 0.0)` | `74,114.12` | 過リン酸は港輸入リン鉱・都市硫酸近接で最小、硫安は希薄アンモニア水の運搬量が大きいためコークス炉（燃料・アンモニア源）近傍が最安になる。 |
| R2 | `#13769` `(21.0, 21.2)` | `34,630.20` | `#0` `(0.0, 0.0)` | `84,505.69` | 同上（R2 港・都市拠点と端部のコークス炉側で分岐）。 |
| R3 | `#19400` `(20.0, 30.0)` | `30,179.92` | `#160` `(40.0, 0.0)` | `72,953.59` | 同上（R3 炭鉄丘陵は燃料調達運賃が軽く硫安総費用が下がる）。 |
| R4 | `#19400` `(20.0, 30.0)` | `30,179.92` | `#160` `(40.0, 0.0)` | `72,800.56` | 同上。 |
| R5 | `#14575` `(21.2, 22.5)` | `35,381.82` | `#0` `(0.0, 0.0)` | `83,661.41` | 同上。 |
| R6 | `#19400` `(20.0, 30.0)` | `39,793.08` | `#160` `(40.0, 0.0)` | `94,369.84` | 同上。 |

- **日送り性能（`--release`）**：1 地域 **`8.018 ms`**（基準 `≤ 20 ms`）、惑星 6 地域合計 **`30.796 ms`**（基準 `≤ 150 ms`）。

## 3. [暫定] と [簡略化]

- **[暫定] ガスの洗浄塔の回収率・洗浄水比**：[works.toml](../../data/economy/works.toml) `[coke_scrubber]` の `capture_fraction = 0.90`・`water_per_kg_coal = 0.05` は、既存の `ammonia_recovery`（ソーダ工業向けアンモニア＋CO₂塩水吸収系）とは組成が異なるため暫定値として分離した。
- **[暫定] 濃い塩酸の気液平衡と吸収塔寸法定数**：[works.toml](../../data/economy/works.toml) `[hcl_absorber]` の `tower_m3_per_t_nacl_per_day = 3.0`・`contact_ntu = 4.5`・`cooling_w_per_k_per_t_nacl_day = 600.0`、および画面注記「吸収塔の回収率は、水の量・冷やし方・接触の強さから計算しています。濃い塩酸の気液平衡は暫定です。」に基づく。
- **[暫定] 硫安工場・定常飽和槽設定**：[works.toml](../../data/economy/works.toml) `[ammonium_sulfate]` の塔頂蒸気水比 `0.05`・飽和槽蒸発率 `0.92`・晶析温度 `303.15 K`。
- **[簡略化] 塩酸の輸送・倉庫保持と非市場扱い**：回収した `hydrochloric_acid` は地域倉庫 `works_store` へ保持し、実験台および地域間輸送で扱える一方、販売市場と取引相手は未設定。
- **[簡略化] アンモニア定量ボタン（硫安製造タブ）の分取**：`FertilizerPanel` の「硫安製造」タブで供給量スピンボックス（既定 `800 g`）のまま「アンモニアを定量する」を押した際、`20 g` を分析試料として分取する（「リンの分析」タブ側では入力値 `0.5〜250 g` の範囲検査をそのまま維持）。

## 4. 画面と撮影

`1280×720` で以下 5 枚を [docs/godot/](../godot/) に保存し、全画像を視覚確認した。

- [acid2d2-as-works.png](../godot/acid2d2-as-works.png)：グラム丘陵（R3）の硫安工場詳細（`硫安 0.058 t/日`・`硫酸`・`燃料 0.023 t/日（硫安 1 t あたり 0.396 t）`・大気アンモニア・飽和槽母液・川への廃液・1 日の費用・熱収支注記）。
- [acid2d2-hcl-absorber-confirm.png](../godot/acid2d2-hcl-absorber-confirm.png)：セラン盆地（R1）ルブラン法ソーダ工場の「塩酸の吸収塔を付ける（建設費 2,982 銀）」と確認ダイアログ（「塩酸の吸収塔を付けます。建設費 2,982 銀。よろしいですか？」）。
- [acid2d2-hcl-absorber-rows.png](../godot/acid2d2-hcl-absorber-rows.png)：吸収塔装着後の詳細行（`回収した塩酸 1.07 t/日（濃さ 28.2 %）`、`大気へ出る塩化水素 3.39 kg/日（回収率 98.9 %）`、`吸収塔の水 0.711 t/日`＋`変更する`＋暫定注記）。
- [acid2d2-compare-ssp.png](../godot/acid2d2-compare-ssp.png)：立地比較「過リン酸石灰」（候補 `#19400`、`33,626 銀/t`、都市硫酸基準価格注記）。
- [acid2d2-compare-as.png](../godot/acid2d2-compare-as.png)：立地比較「硫安」（候補 `#0`、`72,315 銀/t`、コークス炉側へ最適立地が移動、`燃料`・`輸送` 内訳）。

## 5. 試験結果

最終検証として以下を実施し、コミット前にすべての合格を確認した：
- `bash tools/test-rust.sh`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `cargo fmt --all -- --check`
- `python3 tools/check-ui-text.py`
- `python3 tools/check-ledger.py`
- `bash tools/test-godot.sh --only check-ui-text,text,acid2d1,acid2d2,w3`

## 6. 残りと TODO

- **TODO（設計待ち・範囲外）**：回収した「塩酸」の需要・市場価格体系（塩化亜鉛・精製塩酸需要等の後続フェーズ）。
- **TODO（`LocationStudy` 製法切替時の選択地点維持）**：`location_study.gd` は研究前後比較（`before`/`after`）で選択中地点を保つため、製法を別ルートへ切り替えた際も同一 `candidate_id` が存在すれば自動移動しない（黄枠 `#1` をクリック、またはテスト側で `_best_id` を選択して確認；挙動変更が必要なら後続 UI 設計で判断）。
- **TODO（古いセーブ後方互換）**：新設フィールドは `#[serde(default)]` で読み込み検証済みだが、`ACID2d-2` 以前の全シナリオアーカイブ全体の追加回帰は各リリース前確認で実施。
