# ACID2d-1 — 肥料の市場・原料の供給・過リン酸石灰工場

2026-11-29 / Worker（Antigravity、Gemini 4 Hydrogen）。ブランチ `acid2d1-fertmarket`。
設計：[acid2-acids-fertilizer.md](../design/acid2-acids-fertilizer.md)（「ACID2d の設計」決定 1〜5、画面の文言、および「ACID2d-1 の追加の決定」）。データ：[FERTMKT1a.md](FERTMKT1a.md)（表 5-A〜5-C、1.2・5.2・5.3）。中核：[ACID2b.md](ACID2b.md)（`superphosphate` の混合・固化・熟成）。先例：[CER1d.md](CER1d.md)、[fat1-soap.md](../design/fat1-soap.md)（FAT1d 決定 4）、[ECON1b.md](../economy/ECON1b.md)、[MET1d-3.md](MET1d-3.md)。

分類：**[史料]** 当時の統計・出典の数値、**[推算]** 式とデータから求めた値、**[暫定]** 今後の実測・設計で置き換える仮決め、**[簡略化]** モデル上の省略、**[設計判断]** コーディネーターの追加決定・境界の決め。

## 0. コーディネーターの追加決定（ACID2d-1）

| 項目 | 決定 |
|---|---|
| 1. 都市で買える原料 | 骨灰（`ACID2b` の `bone_ash` 組成）、量は `(骨 4.0 kg/人・年 − 在来の骨粉の分) × 0.6`、単価 `2.36 銀/kg`。画面の「骨」はすべて「骨灰」へ変更。生の骨と有機の窒素は後段階へ先送り。 |
| 2a. 肥料の市場と上限 | `B/p` は使わない。日ごとの受け入れ上限 `H`（日あたり）を超えた分の値打ちは `0` とし、売る量自体は拒否しない。 |
| 2b. 市場の開始日 | 新規ゲームでは 1 日目から開始（古いセーブは読み込み時に市場を開く）。 |
| 2c. 硝石 | `ACID2d-1` では N の在来供給における硝石は `0`。 |
| 3a. 工場規模と人員 | 連続入力（`0.1〜36 t/日`）。人員は `3.6 t/日` まで `4` 人、`36 t/日` で `12` 人の間を比例補間。 |
| 3b. 硫酸の配合比 | 原料ごとの固定の純 H₂SO₄ 比を `data/` に置き、画面には出さない。 |
| 3c. 硫酸の調達と停止 | その地域の鉛室硫酸（工場倉庫）と他地域からの輸送在庫（`depot["sulfuric_acid"]`）のみから取る。商人の硫酸は買わず、不足時は停止（`NoSulfuricAcid`）する。 |
| 3d. 立地の比較 | 「過リン酸石灰」の立地比較は `ACID2d-2` へ送る。 |
| 4. 売る窓の成分表示 | 倉庫品目（`works:superphosphate`）から採取した試料の最新分析記録を表示する。測った成分だけを `・` でつなぎ（`窒素 %s %%` / `リン酸 %s %%（%s）` / `カリ %s %%`）、未測定は出さず、`0` は `0 %`、記録なし時は「成分：まだ分析していません（値段は買い手が自分で量った成分で決まります）」を出す。 |
| 5a. 「施設を建てる」説明文 | `ACID2d-1.1` で `main`（FAT1d・FAT1d.1・elec 合流済み）をマージし、「石灰窯・石けん工場・過リン酸石灰工場」へ更新（凡例も `○ 石けん工場　◁ 過リン酸石灰工場` を併載）。 |
| 5b. 買い付けの窓 | `ACID2d-1` で Rust 側（在庫・注文 API・保存・試験）を実装し、`ACID2d-1.1` で `FAT1d` の買い付けの窓に統合：港 R2 に「リン鉱石（港への到着 %s t/年まで）」、各都市に「骨灰（買える量 %s t/年）」、釦「買い付けを設定する」、日次不足・資金不足通知を接続。 |

## 1. 実装

| 部分 | 場所 | 内容 |
|---|---|---|
| 設定データ | [fertilizer-market.toml](../../data/economy/fertilizer-market.toml)、[works.toml](../../data/economy/works.toml) | N/P₂O₅/K₂O の `P0`・`D0`・`cap_kg_per_ha_year`・不溶性リン酸係数 `0.5`、`ε = 0.5`、在来供給（厩肥・骨粉・木灰、硝石 `0`）、原料枠（R2 リン鉱石 `32% P2O5` / `0.90 銀/kg` / `1,000 t/年`、都市骨灰 `2.36 銀/kg` / 収率 `0.6`）、地質・`P/E` 比による不足重み係数表・耕地密度表（`[暫定]`）、`[superphosphate]` 固定硫酸比・規模・熟成日数・人員表。 |
| 肥料市場・土の計算 | [fertilizer_market.rs](../../crates/chemifacta-economy/src/fertilizer_market.rs)、[config.rs](../../crates/chemifacta-economy/src/config.rs)、[market.rs](../../crates/chemifacta-economy/src/market.rs)、[lib.rs](../../crates/chemifacta-economy/src/lib.rs) | 地質割合＋降水/蒸発比（`P/E`）から `[w_N, w_P2O5, w_K2O]` と耕地面積を算出し、地域別ハードコードなしで N・P₂O₅・K₂O の 3 市場を解決。ロット含有成分 × 形の効き目係数（可溶性 1.0、クエン酸可溶/不溶性 P₂O₅ `0.5`）× 日次上限 `H`（超過分価値 `0`）での積算見積・売却、`incumbent_capacity_kg` 出力、R2 リン鉱石・都市骨灰の日次購入プール・買付注文・余剰骨配分。 |
| 過リン酸石灰工場 | [superphosphate.rs](../../crates/chemifacta-economy/src/regional/works/superphosphate.rs)、[works.rs](../../crates/chemifacta-economy/src/regional/works.rs)、[regional.rs](../../crates/chemifacta-economy/src/regional.rs)、[saved.rs](../../crates/chemifacta-economy/src/saved.rs) | 施設種別 `SuperphosphateWorks`、`0.1〜36 t/日` の連続入力と比例人員（4〜12 人）、地域の鉛室倉庫＋輸送硫酸在庫からの酸引き当て（商人酸購入なし）、`ACID2b::superphosphate` 混合・固化・置き場（`den`、`curing_days` `1〜365` 日・既定 `14` 日）での熟成放出、ガス（`CO2` / `HF` / `H2O`）の大気排出、撤去時の置き場放出、元素・質量の `works_audit` 計上、`BENCH_ITEMS`（`phosphate_rock` / `bone_ash` / `superphosphate`）払い出し、日次原料到着処理。 |
| 惑星統合・保存移行 | [world.rs](../../crates/chemifacta-planet/src/world.rs)、[network.rs](../../crates/chemifacta-planet/src/network.rs) | 全地域の `soil_profile`（`config.slots` + `generation` `P/E`）計算、`World::new` で 1 日目から市場開設、旧セーブ（`schema_version < 4` 等・W4 レガシー書庫除く）読込時の市場自動開設、物流・地域間輸送の `phosphate_rock` / `bone_ash` / `superphosphate` 対応、`quote_fertilizer` / `sell_fertilizer` / `fertilizer_sale_freight` / `set_fertilizer_feed_order`。 |
| Godot 橋渡し | [works.rs (godot)](../../crates/chemifacta-godot/src/economy_session/works.rs)、[background.rs](../../crates/chemifacta-godot/src/economy_session/background.rs)、[economy_session.rs](../../crates/chemifacta-godot/src/economy_session.rs)、[fertilizer_session.rs](../../crates/chemifacta-godot/src/fertilizer_session.rs)、[planet_view.rs](../../crates/chemifacta-godot/src/planet_view.rs) | 過リン酸石灰工場の見積・建設・設定変更・肥料売却見積・売却・買付注文 API、トン単位買付ビュー項目、日次買付不足・資金不足通知、実験台からの倉庫試料分析結果（`warehouse_origins` / `warehouse_assays`）の永続追跡、地域間輸送 `ShipmentRequest` の `WorksItem` 在庫参照修正。 |
| 画面・文言・試験 | [works_panel.gd](../../game/scripts/works_panel.gd)、[regional_inventory.gd](../../game/scripts/regional_inventory.gd)、[region_map.gd](../../game/scripts/region_map.gd)、[planet.gd](../../game/scripts/planet.gd)、[metallurgy_panel.gd](../../game/scripts/metallurgy_panel.gd)、[saved_text.gd](../../game/scripts/saved_text.gd)、[ja.csv](../../game/text/ja.csv)、[acid2d1_smoke_test.gd](../../game/tests/acid2d1_smoke_test.gd)、[w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd)、[test-godot.sh](../../tools/test-godot.sh)、[capture-acid2d1.sh](../../tools/capture-acid2d1.sh) | 設計どおりの画面文言・地図マーク `◁` と凡例・停止理由・置き場と HF ガス表示・注記・肥料市場行・不足成分表示・`FAT1d` 共通買付行／買付設定ダイアログ（`リン鉱石`・`骨灰`）・売る窓（分析前/分析後・運賃）・倉庫品目の分析台連携。 |

## 2. 照らし合わせ（合わせ込みはしていない）

### 2.1 土の不足重み・耕地面積と `FERTMKT1a` 表 5-C

`data/economy/fertilizer-market.toml` の地質係数＋気候 `P/E` 線形勾配式による算出値と、`FERTMKT1a` 表 5-C の目標方向との比較（`cargo test -p chemifacta-planet --test all acid2d1_fertmarket:: -- --nocapture` 実測出力）。

| 地域 | `FERTMKT1a` 表 5-C `(w_N, w_P, w_K)` | モデル算出 `(w_N, w_P, w_K)` | 表 5-C 耕地 (ha/人) | モデル耕地 (ha/人) | 照合の所見 |
|---|---:|---:|---:|---:|---|
| R1 塩湖盆地 | `(1.20, 0.90, 0.55)` | `(1.21, 1.06, 0.59)` | 0.55 | 0.515 | 半乾燥・蒸発岩の影響で N 不足・K 余剰が一致。火山灰 28 % により P₂O₅ が `1.06` とやや高めに算出される。 |
| R2 海岸港湾 | `(1.05, 1.15, 1.35)` | `(1.14, 1.08, 1.16)` | 0.45 | 0.473 | 湿潤・砂岩質で P・K ともに不足する向きが一致。 |
| R3 炭鉄丘陵 | `(1.10, 1.00, 0.80)` | `(1.20, 0.94, 0.79)` | 0.50 | 0.504 | N 不足・P 中庸・K 余剰の大小関係が一致。 |
| R4 火山原野 | `(1.00, 1.50, 0.70)` | `(1.05, 1.46, 0.82)` | 0.55 | 0.552 | 火山灰 65 % による強いリン固定（P が最大不足成分 `1.46`）が一致。 |
| R5 大河平野 | `(1.00, 1.15, 1.10)` | `(0.99, 1.10, 1.10)` | 0.50 | 0.500 | 湿潤（`P/E = 0.90`）での P・K 不足と N 充足（`< 1`）が一致。 |
| R6 タル高原 | `(1.30, 0.75, 0.40)` | `(1.32, 0.94, 0.50)` | 0.25 | 0.232 | 乾燥域・蒸発岩での極端な N 不足と P/K 余剰、少ない耕地面積が一致。 |

### 2.2 `FERTMKT1a` 5.3 の検証条件

`acid2d1_fertmarket::fertmkt1a_5_3_verification_conditions_and_r5_superphosphate_profitability` および `acid2d1_superphosphate::` で以下を確認した：

1. **供給 0 時の需要有界性**：各地域の N・P₂O₅・K₂O とも、供給 `0` において日次受け入れ上限 `H` と弾力曲線により需要量・価格とも有限値に収まる（`D0` の有界性）。
2. **R5 大河平野での過リン酸石灰の採算**：R2 輸入リン鉱石（`0.90 銀/kg`）を海運・陸運で R5 へ送り、R5 の鉛室硫酸で過リン酸石灰工場 1 日バッチを製造・熟成した結果（実測：`6,455.4 kg`、有効 P₂O₅ `1,115.1 kg`）、R5 市場の見積り売却額は **`22,404 銀`（`3.47 銀/kg`）** となり、原料費・海運運賃・硫酸費・労務費を上回って黒字が成立した（海運 `R2 ↔ R5` は陸運に比べ大幅に安価なため大量輸送が成立）。
3. **骨粉上限を超える需要残余と原料競合**：基準価格・需要のもとで在来の骨粉（最大 `4.0 kg 乾骨/人・年` = `0.88 kg P2O5/人・年`）は需要の一部しか賄えず（基準 `2.50 kg P2O5/人・年 × w_P` の下で大半の商業需要が残る）、1 日目の都市骨灰枠は在来骨粉の `100 %` 稼働により `0` に競合圧迫されるため、リン鉱石＋鉛室硫酸の供給が不可欠になることを確認した。
4. **元素・質量保存則**：混合オフガス（`CO2`・`HF`・`H2O`）、熟成置き場（`den`）、熟成放出時オフガス（`HF`）、倉庫払出し、工場撤去時の未熟成バッチ強制放出を含め、工場・惑星監査ともに保存則誤差 `1e-9` 以内で一致した。

## 3. [暫定] と [簡略化]

### [暫定]
- **土壌欠乏重み・耕地面積係数**（[fertilizer-market.toml](../../data/economy/fertilizer-market.toml)）：地質 6 種の N/P₂O₅/K₂O 係数、気候 `P/E` 比切片・傾き、および耕地 `ha/人` 係数。`FERTMKT1a` §1.2 の方向に基づく仮設定。
- **不溶性リン酸の効き目係数**：`insoluble_p2o5_efficacy = 0.5`（クエン酸不溶 / 未反応 P₂O₅ に対し可溶性比の約半値、`FERTMKT1a` §5.2）。
- **市場パラメータと受け入れ上限**：`P0 = (55, 14, 15) 銀/kg`、`D0 = (1.10, 2.50, 0.70) kg/人・年`、`cap = (25, 40, 25) kg/ha・年`、`ε = 0.5`。
- **原料供給上限・価格**：ポート R2 のリン鉱石到着上限 `1,000 t/年`（`0.90 銀/kg`、`32% P2O5`）、都市骨灰 `2.36 銀/kg`・乾骨基準の収率 `0.60`。
- **過リン酸石灰工場の規模・建設費・人員・配合比**（[works.toml](../../data/economy/works.toml)）：`0.1〜36 t/日`、建設費 `15,000 銀 / (t/日)`、人員 `3.6 t/日` まで `4` 人〜`36 t/日` で `12` 人比例補間。リン鉱石の純 H₂SO₄ 比 `0.622302 kg/kg`、骨灰 `0.610900 kg/kg`（決定 3b により画面非表示）。

### [簡略化]
- **混合動力の省略**（ACID2d 決定 5）：過リン酸石灰工場の混合に要する動力・燃料は計上しない（施設詳細注記「混ぜるときの動力は数えていません。」）。
- **大気放出ガス**：混合・固化・熟成時に発生する `CO2`・`HF`・水蒸気は大気（地域環境排出）へ直接出し、スクラバー回収は扱わない（注記「出るふっ素の化合物は大気へ出しています。」）。
- **クエン酸可溶・水溶の市場評価統合**：`P2O5` の可給態（水溶＋クエン酸可溶）は効き目係数 `1.0`、不溶分は `0.5` の 2 段で評価する。
- **日次硫酸使用量の工場単位表示**：詳細行の `硫酸 %s t/日` は倉庫から引き当てた希硫酸全重量を表示し、消費純 H₂SO₄ 量とは別に表示行を増やしていない。
- **在来肥料のまとめ表示**：市場「肥料」の小見出し「在来の肥料（厩肥・骨粉・木灰）」の下では、3 成分合計の在来供給と合算能力比を既存の書式「前日の在来の生産 %s kg（能力の %d%%）」で表示している。

## 4. 試験と性能

### 4.1 Rust 試験（`ACID2d-1.1`：`main` `ce1a0f4` マージ後）
- `bash tools/test-rust.sh`：`1147` 単体・統合テスト＋`5` 文書テスト（計 **`1152` passed, `0` failed**、`16` ignored PERF 等）。`proc5/economy-{1,10}.json.pf1` は `ECON1b` と同様に 1 日目肥料市場状態 `fertilizer` の追加分のみ更新、それ以外の全フィールドと `world` / `runtime` / `legacy` / `w4` / `migration` は一致。
- `acid2d1_superphosphate::`：骨灰・リン鉱石枠と取り合い、人員境界と範囲外拒否、原料/鉛室硫酸不足での停止と商人酸非購入、置き場熟成・HF 排出・撤去回収を含む保存則。
- `acid2d1_fertmarket::`：旧 schema セーブ読込での市場開始・決定論、`FERTMKT1a` 5.3 条件と R5 採算、地質・気候式の網羅検証。
- `chemifacta-godot` 単体試験：`acid2d1_superphosphate_and_fertilizer_views_keep_numbers_only_and_sort_deficiencies`・`fat1d_soapworks_and_market_views_enforce_water_analysis_privacy_and_codes`・`soapworks_fuel_per_t_uses_daily_soap_output` 等が合格。
- `cargo clippy --workspace --all-targets -- -D warnings`・`cargo fmt --all -- --check`：警告・差分なし。
- `python3 tools/check-ledger.py`・`python3 tools/check-ui-text.py`：合格（`3035 keys; 0 uncatalogued Japanese literals; 252 documented non-UI exceptions`）。

### 4.2 性能（PERF3 基準・`--release` Thin LTO、`FAT1d.1` 合流後再計測）
- `regional_day 1`（地域 1・1 基 `1.0×` スカラー）：mean **`6.51 ms/day`**（`6.508 ms`）、steady **`5.91 ms/day`**（目標 `< 20 ms/day` 達成／マージ前 `20.05 ms/day`）。
- `regional_day 10`（地域 1・10 基 `0.1×` スカラー）：mean **`11.39 ms/day`**（`11.390 ms`）、steady **`10.69 ms/day`**（目標 `≤ 100 ms/day` 達成／マージ前 `23.46 ms/day`）。
- `measure_w1 3 6`（6 地域惑星）：98.748 / 47.579 / 45.170 ms/day、中央値 **`47.58 ms/day`**（`47.579 ms`、目標 `≤ 150 ms/day` 達成／マージ前 `104.467 ms/day`）。

### 4.3 Godot スイート
- `bash tools/test-godot.sh --only acid2d1,w3,text`：`text`（3035 messages）、`w3`（535 checks、`fat1d_soapworks` 含む）、`acid2d1`（218 checks、施設説明文・R1 骨灰/R2 リン鉱石買い付け設定・日送りと輸送・保存監査・未分析/分析後売却確認含む）すべて合格。

## 5. 画面と撮影

`tools/capture-acid2d1.sh` により `1280×720` で以下 6 枚を [docs/godot/](../godot/) に保存し、全画像を視覚確認して地図記号・凡例（`○ 石けん工場　◁ 過リン酸石灰工場`）・詳細・買付設定ダイアログ・市場行収まり・売る窓を確認した。

- [acid2d1-map.png](../godot/acid2d1-map.png)：`資源の調査` での `◁` 地図マークと凡例 `○ 石けん工場　◁ 過リン酸石灰工場`、建設後メッセージ。
- [acid2d1-works-detail.png](../godot/acid2d1-works-detail.png)：過リン酸石灰工場の詳細（`過リン酸石灰`・`硫酸`・`熟成中 %s t（%d 日後から倉庫へ）`・`出るガス（ふっ素の化合物） %s kg/日`・動力/大気注記）。
- [acid2d1-feed-dialog.png](../godot/acid2d1-feed-dialog.png)：`ACID2d-1.1` で追加した `FAT1d` 共通の買付設定の窓（`リン鉱石を買う（オルデ港）`・毎日買う量 `10.0 t`・値段 `0.9 銀/kg`・今日買える量・届け先）。
- [acid2d1-market.png](../godot/acid2d1-market.png)：倉庫・市場 `肥料` の N/P₂O₅/K₂O 単価・`この地域の土に足りないもの：窒素・リン酸`・注記・買付行 `骨灰（買える量 105 t/年）`＋`買い付けを設定する`・`在来の肥料（厩肥・骨粉・木灰）`。
- [acid2d1-sell-unassayed.png](../godot/acid2d1-sell-unassayed.png)：分析前の売る窓（`成分：まだ分析していません（値段は買い手が自分で量った成分で決まります）` と運賃行）。
- [acid2d1-sell-assayed.png](../godot/acid2d1-sell-assayed.png)：実験台で倉庫の過リン酸石灰を水抽出・リン分析した後の売る窓（`成分：リン酸 16.7 %（水に溶ける分）` のみ表示）。

## 6. 残りと TODO

- **ACID2d-2**：硫安工場（コークス炉のアンモニア水＋硫酸）、ルブラン法ソーダ工場の HCl 吸収塔、立地の比較（「過リン酸石灰」「硫安」）。
- **生の骨・有機の窒素**：都市での生の骨の扱いと有機性窒素の分解・供給モデル（決定 1）。
- **在来肥料の源泉別内訳行**：厩肥・骨粉・木灰それぞれの日量内訳を表示するかは未設計のため未実装（`TODO`）。
- **海成リン鉱床の現地調査・採掘**：世界地質へのリン鉱床の配置と採掘（ACID2d 設計 4 の後段階）。
