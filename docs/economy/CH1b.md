# CH1b — 硫酸を経済・地域・惑星・環境に組み込む（鉛室法の工場）

2026-11-12。設計は [phase4-sulfuric-acid.md](../design/phase4-sulfuric-acid.md)（「経済・地域との結び付き」）。化学は CH1a（[CH1a.md](../core/CH1a.md)）の `ProcessModel::lead_chamber` と `LeadChamberSettings` をそのまま使い、化学モデル（core・process）は変えていない。研究室・パイロットは CH1c-1（[CH1c1.md](../godot/CH1c1.md)）。史料と計算は付録 [CH1b-sources.md](CH1b-sources.md)。
記号：**A**＝史料の値、**D**＝史料からの計算、**E**＝推算・ゲームの設定。数字はどこにも合わせていない。

## 1. 設計との対応

| 設計（経済・地域との結び付き／指示書） | 実装 |
|---|---|
| 工場は「何を作る工場か」を一般化 | `FactoryMethod::{Sulfate, Ammonia, LeadChamber}` と `FactoryProduct::{SodaAsh, SulfuricAcid}`（成分・M11 の貨物・製品の口）。設計の入口は `FactoryDesign::{Soda, LeadChamber}`。将来の製品は `FactoryProduct` と `FactoryMethod` に足す（AGENTS.md 8 章 10）。工場の工程は `SolvedDesign`（製法ごとの境界・需要・残差・熱）で、日々の生産・監査・キャッシュは共通 |
| 鉛室法の工場（1 日の入出力） | `chemifacta_industry::lead_chamber::LeadChamberPlan`（CH1a の流れ図を解き、工場の口に写す）。原料：硫黄源（`sulfur-feed:feed`、自然硫黄＝`Material::Sulfur`／黄鉄鉱＝新しい `Material::Pyrite`、地域の調査済みの鉱床から既存の採取）、硝石（`sulfur-feed:nitre`、新しい `Material::Nitre`：ソーダ硝石の鉱床か都市の商人）、硝石の鍋の酸（`nitre-pot-acid:feed`、H2SO4 だけ。下の 3）、水（`chamber:steam-water`、取水口）、燃料（ボイラーの蒸気の熱を外部熱として 10 銀/GJ）。製品：`product-acid`（濃度は工程の結果）→ 倉庫。副産物：`residue`（焼鉱＝Fe2O3＋燃え残りの FeS2、硝石かす＝NaHSO4）→ 固体の廃棄物として既存の処分（0.015 銀/kg、陸へ）。排ガス `exit-gas`（N2・O2・SO2・NO・NO2・N2O）→ M13 の空気 |
| 工場の口の写し方 [簡略化] | 工程の一つの口 `sulfur-feed:feed` を硫黄源と硝石の二つの口に分ける（調達先が違う）。鍋の酸の水は室の蒸気の水の口に移す（CH1a のモデルでも鍋の酸の水は同じガスに蒸発する）。どちらも物質量は変わらない |
| OPS1 の規則 | 維持費：鉛室法 **年 6.7 %**（D：1889 年の英国の工場の修繕 4s 4.1d/t ÷ Sorel の工場の建設費。範囲 2.7〜9.9 %。`operation.toml`）。班：硫黄の格付けに比例（BAL6 P6 と同じ規則、PILOT 倍率 1 で 2 人×3 交代）。止まった理由：既存のコード（原料ごと）がそのまま出る |
| 能力 | 硫黄の格付け：PILOT 倍率 1 で **1,000 kg S/日**（E：CH1a の既定の工場、普通の室 1 つ。`capacity.toml [lead_chamber]`）、INDUSTRY は 100 倍、倍率 0.1/0.25/0.5/1。製品（H2SO4 kg/日）はその硫黄で工程が出す量。室の容積は設計の「硫黄 10 kg/日あたり」の容積 × 格付け |
| 建設費 | `LeadChamberCapital`（`data/industry/lead_chamber.toml`）：Sorel の La Roseraie（1885）の項目別の原価（A）から、室（鉛＋室の建物）は容積に比例、炉・塔・共通部分は硫黄の量の 0.6 乗（E）。脱硝塔・回収塔は有無で足す |
| 硫酸の調達 | 硫酸の口（硫酸塩法の酸、鉛室法の鍋の酸）は **同じ地域の鉛室法の工場の倉庫（工場の番号順、自分の倉庫を含む）→ 地域間輸送で運んだ硫酸（地域の倉庫＝都市）→ 都市の商人（6 銀/kg）** の順。自分の酸は H2SO4 の量で必要な分を取り、同じ割合で水なども運ぶ（運賃は液の全量）。工場で水は蒸発させて捨て（空気へ水蒸気、熱は外部熱 2.4426 MJ/kg × 10 銀/GJ）、ほかの成分は固体の廃棄物。商人の酸は従来どおり純分（水なし） |
| 市場 | `config.toml`：H2SO4 6 銀/kg（純分、BAL2）、需要 **2.0 kg/人年**（D：英国 1878–83 年のアルカリと肥料以外の用途、1.5〜2.4 の中ほど）。BAL6 P7 の式（毎日の需要の平均が 6 銀/kg）がそのまま効く。買い手は液の全量を量り、H2SO4 の割合を読む（塩の依頼主と同じ誤差のモデル、`acid_assay`）。**特別発注は硫酸を出さない**（発注の検査は乾いた固体の検査で、乱数の引きも変えない）。地域の倍率は `planet.toml` の `sulfuric_acid_demand_multiplier`（E：グラム 2.0、大平原 1.2、セラン・港 1.0、火山帯・タル 0.5） |
| 価格 | 2 章 |
| 研究室とパイロットの課金 | `Economy::charge_sulfuric_reagents(&[(formula, mol)])`（試薬、銀/mol）、`Economy::charge_pilot_materials(&[(formula, mol)])`（パイロットの原料を kg で：S→`sulfur`、FeS2→`pyrite`、NaNO3→`nitre`、H2SO4→`sulfuric_acid`、H2O→`water`）。すべてか何もしないか。保存の設定にない単価は同梱の単価（帳簿は金額を記録するので再生は変わらない）。ブリッジ：`EconomySession.charge_sulfuric_reagents(used_json)`・`charge_lead_chamber_pilot(used_json)`（`used_json` は CH1c-1 の `reagents_used` の差） |
| 工場の記録を予測に足す | research：`PlayerOperation::RecordLeadChamberFactory`、`Notebook::insert_lead_chamber_factory`（読み：`factory-lead-chamber-conversion`・`factory-lead-chamber-nitre`）、`predict_lead_chamber` はパイロットと同じく点・一軸の補間の基にする。パイロットの証拠にはならない（R1 の工場の実績と同じ）。ブリッジ：生産した日だけ読み（分解能 0.001・0.0001、校正済み）、`factory_acid_history` に保存、`record_factory_acid(notebook)` で取り込む |
| 環境 | 排ガスはそのまま M13 の空気へ（HCl と同じ排出の仕組み。SO2 は既存の乾性・湿性沈着、NO2 は除去なし）。指標 `so2_air_indicator`（目安 40 µg/m³、WHO 2021 の 24 時間値）・`no2_air_indicator`（25 µg/m³）。日報の都市の指標は変えていない（環境の golden fixture のため）。ブリッジの環境の地図に `air_so2`・`air_no2` |
| 輸送 | 硫酸は既存の腐食性の液体の貨物（陶器のかめ・鉛張りの容器、管は腐食に耐える管だけ。M11）。黄鉄鉱 `pyrite`（ばら積み）、硝石 `sodium_nitrate`（袋）を工程の貨物に足した。CH1b より前の保存は、最初の鉛室法の工場を建てるときにこの二つの貨物を取り込む（それまで地図は変わらない） |
| 立地の比較（Rust 側） | `RegionalIndustry::compare_lead_chamber_sites`（`World::compare_lead_chamber_sites`）：LOC1 の規則。プレイヤーの記録の「硫酸になる割合」があるときだけ、同じ割合になる同等の室の容積（二分法）で計画を解いて、各候補の 1 t あたりの変動費（原料・熱・処分・運賃）を出す。記録がなければ位置だけ |

## 2. 価格と出典（付録の 3 章）

| 品目 | 値（銀/kg、純分） | 根拠 | 分類 |
|---|---:|---|---|
| 自然硫黄（鉱床） | 6.30 | BAL2 S2：1861 年 London の粗硫黄 £8/t。産地の値は見つからず、運賃込みの上限のまま | A（境界は E） |
| 黄鉄鉱（鉱床、FeS2） | 1.8036 | BAL2 S4（Wicklow、硫黄 35 %、30s/t）を硫黄 1 単位あたりで純 FeS2 に | D |
| ソーダ硝石（鉱床） | 7.2995 | 1871 年の欧州の港までの総費用 £8 18s/t（L1 p.76、画像）÷ 0.96 | D＋E（上限） |
| ソーダ硝石（遠隔地の市場） | 9.8421 | 平均の値段 £12/t（L1 p.76；1861 Lancashire 12s/cwt）÷ 0.96 | D |
| ソーダ硝石（都市の商人） | 9.8421 ＋ 運賃 ＋ 1 | セラン 20.87、グラム 25.86、タル 38.52（海までの道と海路 1,000 km の運賃。BAL5 案 B を輸入に） | E |
| 硫酸（商人・市場、H2SO4） | 6.0 | BAL2 のまま | A/E |
| 試薬 S／NaNO3 | 1.00989／4.18263 銀/mol | 純分の単価 × kg/mol × 5 | E |

## 3. 採算の確認（`cargo run -p chemifacta-planet --release --example ch1b_economics`）

条件：惑星シード 0x4348454d、各地域を単独で生成、全部の鉱床と水を調査済み、都市の点に PILOT 倍率 1（硫黄 1,000 kg/日）。費用＝見積りの 1 日の運転費（班・原料・運賃・処分・熱）＋維持費＋建設費 ÷ 10 年、それを真のモデルの H2SO4 で割る（設計の分析。プレイヤーの推定ではない）。「研究前」＝塔なし・硝石 8、「研究後」＝脱硝塔＋充填 10 m の回収塔・硝石 4（どちらも CH1a の既定）。

### 3.1 硫酸 1 t（H2SO4）あたり

| 地域 | 硫黄源 | 研究 | 硫酸 t/日 | 濃度 | 建設費 | **銀/t** | うち硝石 | 硝石を鉱床の値で（産地のそば）| 差（硝石の産地からの距離の分） |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|
| タル高原（6） | — | — | 建てられない | | | | | | |
| グラム丘陵（3） | 黄鉄鉱 | 前 | 2.998 | 64.5 % | 2,687,418 | **3,053** | 690 | 2,558 | 495 |
| グラム丘陵（3） | 黄鉄鉱 | 後 | 2.998 | 77.0 % | 3,420,863 | **2,720** | 345 | 2,473 | 247 |
| セラン盆地（1） | 自然硫黄 | 前 | 3.059 | 64.5 % | 2,687,418 | **4,058** | 546 | 3,703 | 355 |
| セラン盆地（1） | 自然硫黄 | 後 | 3.059 | 75.8 % | 3,420,863 | **3,675** | 273 | 3,497 | 178 |

内訳（銀/t、研究後）：グラム＝班 200、維持費 209、建設費 313、黄鉄鉱 1,126＋運賃 415、硝石 345、鍋の酸 92、水 0、処分と熱 20。セラン＝班 196、維持費 205、建設費 306、硫黄 2,059＋運賃 265、硝石 273、鍋の酸 91、水の運賃 265、処分と熱 14。

読み取れること：
- **タル高原には硫黄も黄鉄鉱もない**（資源は鹹水・ソーダ硝石・ホウ砂・銅鉱）。硫黄を他の地域から運ぶ道筋（採掘所）もないので、硝石の産地に硫酸工場は建てられない（石灰石もないので硫酸塩法も建たない）。タルの商人の硝石は 38.52 銀/kg と最も高い（内陸で港から遠い）。
- **黄鉄鉱（グラム）は自然硫黄（セラン）より 1 t あたり約 1,000 銀安い**：硫黄 1 単位あたりの値段が黄鉄鉱の方が低い（史料の傾向と同じ向き：黄鉄鉱が硫黄に取って代わった）。
- **回収塔の研究の後、硝石の産地からの距離への依存は半分になる**（グラム 495 → 247、セラン 355 → 178 銀/t）。硝石の消費が 8 → 4 に下がるため。建設費は塔の分 73 万銀増えるが、1 t あたりの費用は両地域で下がる。CH1a のモデルでは塔があれば硝石 0.13 でも足りる（CH1a §5、史料は 2〜3）ので、プレイヤーが記録を見て硝石を減らせば依存はさらに小さくなる。
- 史料の英国の工場（1889）の H2SO4 1 t の原価は £1 3s 0.5d ＝ 921 銀（L1 p.771）。モデルは 3〜4 倍：小さな工場（3 t/日。史料の工場は数十 t/日）の班・建設費・維持費、商人の硝石、硫黄の値段（産地の値が見つからず London の相場）。運賃と班が史料より重い向きは BAL6 と同じ。

### 3.2 硫酸塩法の工場が自分の硫酸を使ったとき（同じ都市の点、運賃なし）

| 地域 | 酸 kg/t Na2CO3 | 商人の酸（6 銀/kg） | 自分の酸（研究後の工場の 1 t あたりの費用） | 変化 |
|---|---:|---:|---:|---:|
| グラム丘陵（3） | 995.3 | 12,035 銀/t | 8,778 銀/t（2,720 銀/t H2SO4） | **−3,257** |
| セラン盆地（1） | 995.3 | 11,471 銀/t | 9,165 銀/t（3,675 銀/t H2SO4） | **−2,307** |

（自分の酸の水を蒸発させる熱は 1 t あたり 7〜8 銀で含めた。硫酸工場の建設費・班・維持費は酸の 1 t あたりの費用に入っている。硫酸工場 1 基（約 3 t/日）で硫酸塩法の PILOT（0.4 t Na2CO3/日、酸 0.4 t/日）約 7 基分。）
BAL6 の食い違い B（硫酸を小売の相場で買う、＋4,600〜5,000 銀/t）の大半がこれで埋まる。残りは史料の工場の規模（数十 t/日）との差。

## 4. 保存の互換

- 旧保存の工場は `method` が `Sulfate`/`Ammonia` のまま、`lead_chamber` の欄がない＝ソーダ灰の工場として読む。新しい欄（`Factory.lead_chamber`、`Feed.silver_per_kg`、ブリッジの `factory_acid_history`、惑星の `sulfuric_acid_demand_multiplier`）はすべて空なら書かないので、旧保存は byte が変わらない。
- 経済の設定は保存に入る：旧保存は硫酸の市場・新しい試薬と原料の単価を持たない（市場で硫酸は売れない。課金は同梱の単価）。都市の需要の倍率がない製品（硫酸）は倍率 1。
- 旧保存の地域の貨物の表に黄鉄鉱・硝石がないときは、最初の鉛室法の工場を建てる（見積もる）ときにだけ取り込む（`transport_is_current` は取り込んでいない工程の貨物を古さに数えない）。
- fixture（承認済みの作り直し）：
  - **PERF1**（`chemifacta-economy/tests/fixtures/perf1/`、`tools/profile-bal2.py` と同じく `regional_day … legacy` で書き、`docs/perf/pack_fixture.py` で詰めた）：変わったのは経済の設定の 4 欄（`market.products`・`market_prices`・`operating_prices`・`reagent_prices`）と `state.market.supply.H2SO4`（新）、実行時の `logistics.state.catalog.cargo`（2 つ追加で並びがずれた）だけ。世界・帳簿・資金・命令・環境・物流は同じ。
  - **W4**（`chemifacta-planet/tests/fixtures/w4/pre-w4-6-regions.json`）：7d2e1dc＋bal3・ops1・t1・t1b・t1b1・t1c・bal6・proc1 の 8 つのパッチ＋[**ch1b-pre-w4.patch**](ch1b-pre-w4.patch)（旧 revision の経済の市場の検証と発注の候補、惑星の倍率、産業の貨物と黄鉄鉱・硝石の端点、設定のデータ）で作り直した。旧 revision の保存は 24,485,081 bytes、SHA-256 `f46ac9c0778d1f1a65e3ee2cd2119553c3cb45aca6971c47fb0ea032e999aea0`（別プロセスで 2 回同じ）。部分の数 1,289 → 1,307、変わった最も深い部分 31：惑星の `config.slots`、経済の `commands`（都市を開く命令の倍率）・設定の 4 欄・都市 2〜6 の `demand_multipliers`・`supply.H2SO4`（新）・創設の市場の `supply.H2SO4`（新）、各地域の `catalog.cargo`、**地域 3（グラム）の `network.nodes`・`network.links`（調査済みの黄鉄鉱の鉱床の点と道）**。帳簿・資金・調達・工場・環境は変わらない。

## 5. TODO(仮)（設計書にない文。画面は CH1c-2）

ブリッジに足したカタログのキーは設計書の確定文言だけ：`RUST_INDUSTRY_ROUTE_LEAD_CHAMBER`「鉛室法」、`RUST_REGIONAL_MATERIAL_PYRITE`「黄鉄鉱（FeS₂）」、`RUST_REGIONAL_MATERIAL_NITRE`「硝石（ソーダ硝石、NaNO₃）」。帳簿の原文「黄鉄鉱」「硝石」は既存のキー（`planet.resource.pyrite`「黄鉄鉱」、`sulfuric_panel.reagent_nitre`「硝石（ソーダ硝石）」）に対応付けた（`saved_text.gd`、`inline-exceptions.json`。承認済み）。設計書にない文：

1. 他の地域から運んだ硫酸を使うときの調達の表示（`acid_supply.kind == "depot"`）：TODO(仮)「硫酸：他の地域から運んだ硫酸を使います」。
2. 地図の環境の二酸化窒素（`air_no2`）：設計書は二酸化硫黄だけ。TODO(仮)「空気の二酸化窒素」「二酸化窒素 {値} µg/m³（目安 {値}）」と凡例の指針の名前（WHO 2021 の 24 時間値 25 µg/m³）。
3. 硝石を入れない（または硫酸にならない）条件の見積りの拒否：今は共通の入力エラー。TODO(仮)「この条件では硫酸ができません。」
4. 研究ノートの画面：新しい操作 `RecordLeadChamberFactory` と読み `factory-lead-chamber-conversion`・`factory-lead-chamber-nitre` の表示名。TODO(仮)「鉛室法の工場の運転」（読みは設計の「硫酸になった割合」「硝石の消費」が使える）。
5. 倉庫の行「硫酸（%s%%）」は設計書の文。ブリッジは `h2so4_mass_fraction` を返す（文は CH1c-2）。

## 6. CH1c-2 が使う API

### Rust
- `RegionalIndustry::quote_build_design(region, candidate, FactoryDesign::LeadChamber(LeadChamberPilotConditions), size, factor, intake, Some(MerchantPrices))`、`build_design_in(...)`。惑星：`World::quote_factory_design`・`build_factory_design`（地域の商人の値段は `World::merchant_prices(n)`）。
- `FactoryQuote.lead_chamber`（`LeadChamberDesign { conditions, sulfur_kg_per_day }`、`chamber_volume_m3()`）、`FactoryQuote.acid_supply`（`AcidSupply::{Warehouse{factory}, Depot, Merchant}`）。
- `RegionalIndustry::factory_acid_supply(id)`、`FeedDay.acid_supply`（その日に頼んだ酸の出どころ）。
- `World::compare_lead_chamber_sites(n, conditions, size, factor, conversion)`（`LeadChamberComparison`）。
- `Environment::so2_air_indicator(point)`・`no2_air_indicator(point)`。
- `Notebook::insert_lead_chamber_factory`・`lead_chamber_factory(record)`、`predict_lead_chamber(&LeadChamberQuery::pilot(&conditions))`（工場の条件は設計の「硫黄 10 kg/日あたり」の形）。
- `Economy::charge_sulfuric_reagents`・`charge_pilot_materials`・`market_components()`。

### Godot（`EconomySession`、数値とコードだけ）
- `quote_lead_chamber_in(world, region, candidate, conditions_json, capacity_factor, notebook, intake)`：建設費・規模・班・硫黄の格付け・室の容積・原料の出どころ・商人の硝石の単価・酸の出どころ（`acid_supply`）・取水口・記録からの推定（`prediction`：`status`＝unmeasured／unsupported／estimate、`conversion`・`maximum_error`・`nitre_per_100_sulfur`・`acid_kg_per_day_estimate`）。**真のモデルの製品量は返さない**（許可した欄だけ）。
- `build_lead_chamber_in(world, region, candidate, conditions_json, capacity_factor, intake)`。
- `compare_lead_chamber_sites_in(world, region, conditions_json, capacity_factor, notebook)`：候補ごとに `unestimated` か `total_cost_per_t`・`costs`・`nitre_from_merchant`・`transport`。
- `acid_state_in(world, region)`：鉛室法の工場（条件・格付け・室・倉庫の量と H2SO4）、酸を使う工場ごとの酸の出どころ、地域の倉庫の酸、工場の読みの履歴。
- `record_factory_acid(notebook)`、`charge_sulfuric_reagents(used_json)`、`charge_lead_chamber_pilot(used_json)`。
- 市場：`market_quote_component_in(region, "H2SO4")`・`sell_market_component_in(region, "H2SO4")`（地域の鉛室法の倉庫と運んだ酸の全量を都市へ）。ソーダ灰の売却・発注は酸の倉庫を含めなくなった。倉庫の一覧に硫酸の行（`component` H2SO4、`h2so4_mass_fraction`）。
- 環境の地図：`environment_view(_in)(…, "air_so2" | "air_no2")`（`ug_m3`・`reference_ug_m3`・`reference_source`・`outside_reference`）。
- 工場の行の `method_code` は `lead_chamber`。

## 7. テスト

| 確かめたこと | テスト |
|---|---|
| 鉛室法の工場の見積り（格付け・班・原料の出どころ・商人の硝石の単価・維持費の率）、運転、倉庫の酸の濃度、保存則、NO2・SO2 の指標、保存の往復 | economy `ch1b::a_lead_chamber_works_makes_acid_from_surveyed_sulfur_and_bought_nitre` |
| 硫酸の口が自分の酸を商人より先に使う（硫酸塩法・鍋の酸）、水の蒸発、保存則、切り替えの後は購入がない | economy `ch1b::acid_ports_take_own_acid_before_the_merchant` |
| 硫酸の市場（需要・買い手の読み・6 銀/kg・売却）、硫酸の特別発注は出ない、再生 | economy `ch1b::the_acid_market_prices_h2so4_and_raises_no_orders` |
| CH1b より前の設定：硫酸は売れない、新しい試薬・原料は同梱の単価で課金、再生 | economy `ch1b::a_save_before_ch1b_trades_no_acid_but_charges_the_new_reagents` |
| 立地の比較：記録なしは費用なし、記録の割合に応じて費用が変わる | economy `ch1b::site_costs_come_from_the_recorded_conversion_only` |
| 工場の記録は予測の基になるがパイロットの証拠にならない、規模によらない、塔の違いは基にならない、保存の往復 | research `sulfuric_acid::works_days_are_prediction_bases_like_pilot_records` |
| 生産した日だけの読み、保存の検証、一度だけの取り込み、食い違いの拒否 | godot `economy_session::acid::tests::works_days_become_prediction_bases` |
| PERF1・W4 の作り直した fixture と全部分で一致 | economy `perf1::*`、planet `w4::*` |

既存のテストで変えたのは API の型の追従だけ（`ops1.rs` の維持費の引数を `FactoryMethod` に、`t1b1.rs` の `FeedDay` に新しい欄）。

## 8. 残課題

- **地域間で硝石・硫黄を運ぶ道筋がない**：鉱床から採る仕組みは工場の原料の調達だけで、採った鉱石を倉庫に置いて他の地域へ送る施設（採掘所）がない。他の地域の硫酸工場は商人から硝石を買うしかなく、硫黄も黄鉄鉱もないタル高原には硫酸工場が建たない。採掘所の施設は後の設計。
- 回収塔の効果は「硝石の量を減らせる」ことで、工場の硝石の量は設計の選択（プレイヤーが記録を見て決める）。モデルの最少の硝石は史料より 1 桁小さい（CH1a の残課題）。
- 硫黄の産地の値段、チリの積み出しの値段は見つからなかった（付録 4 章）。需要の史料は 1878–83 年（19 世紀中ごろではない）。WHO の指針の一次資料の PDF は自動の取得で読めなかった。
- 自分の酸の水は捨てる（鍋の酸・硫酸塩の炉で使う分を差し引かない）。濃い酸の不足（脱硝塔の酸を鍋に回すなど）は扱わない。
- 建設費は室の容積と硫黄の量だけによる（塔の高さ・段数、硫黄と黄鉄鉱の炉の違いはない）。維持費の率は別々の工場の値の組み合わせ。
- 硫酸の輸出商はない（市場だけ）。
- 立地の比較の同等の室の二分法は、回収塔のある構成では 1 回あたり release で数十 ms × 48 回かかる（候補の数によらず 1 回）。

## 9. 変更ファイル

- industry：`src/lead_chamber.rs`（新規）、`src/evaluation.rs`（`Material::{Pyrite, Nitre}`、運賃の共通化、`evaluate_lead_chamber`）、`src/public.rs`（貨物、端点、`with_process_cargo`）、`src/lib.rs`（`Costs` の 4 欄）。
- economy：`src/regional.rs`（製法・製品・設計、`SolvedDesign`、見積り・建設・検証の一般化、自分の酸の調達、酸の水の蒸発、倉庫・輸送の製品ごと、立地の比較）、`src/regional/{capacity,operation}.rs`、`src/{lib,config,market,saved}.rs`、`tests/all/ch1b.rs`（新規）、`tests/all/{ops1,t1b1}.rs`（追従）、`tests/fixtures/perf1/*`。
- planet：`src/{config,world}.rs`、`Cargo.toml`（開発用に lab）、`examples/ch1b_economics.rs`（新規）、`tests/fixtures/w4/pre-w4-6-regions.json`。
- environment：`src/indicators.rs`。research：`src/{operation,procedure,sulfuric_acid}.rs`、`tests/all/sulfuric_acid.rs`。
- godot：`src/economy_session/acid.rs`（新規）、`src/economy_session.rs`・`economy_session/regions.rs`・`regional_view.rs`・`industry_session.rs`。
- data：`industry/{costs,capacity,lead_chamber}.toml`、`economy/{config,operation}.toml`、`planet/planet.toml`。
- game：`text/ja.csv`（3 キー）、`text/ja.ja.translation`（取り込み）、`scripts/saved_text.gd`（2 行）。docs：本書、`CH1b-sources.md`、`ch1b-pre-w4.patch`、`docs/text/inline-exceptions.json`。
