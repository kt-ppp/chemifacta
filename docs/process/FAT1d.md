# FAT1d — 石けん工場・石けんの市場・獣脂とヤシ油・ソーダ灰需要の置き換え・立地の比較

設計：[docs/design/fat1-soap.md](../design/fat1-soap.md)（FAT1d の設計・追加の決定 12 項・文言の追加）
中核：[FAT1b.md](FAT1b.md) / [docs/core/FAT1a.md](../core/FAT1a.md)（6 章）
市場データ：[SOAPMKT1a.md](SOAPMKT1a.md) / 形の先例：[CER1d.md](CER1d.md) / [ECON1b.md](../economy/ECON1b.md)（案 A）

---

## 1. 実装の概要

### 1.1 中核（`crates/chemifacta-core/src/soap/`）

- **[works.rs](../../crates/chemifacta-core/src/soap/works.rs)**（`run_batch`, `works_settings`）・**[data/fat/soap-works.toml](../../data/fat/soap-works.toml)**：
  - 4 日仕込み（`batch_days = 4`）の 1 釜バッチを FAT1b の物理・化学モデル（苛性化 → けん化・硬水 Ca/Mg 1:2 沈殿損失 → 煮沸蒸発 → 塩析 → 取り出し）そのままで解き、実験台と同一の組成・活性分・遊離アルカリ・泥とかす・廃液を返す。
  - 工業原料（生石灰中の `Larnite` / `Gehlenite` / 粘土 `SiO2` / `Al2O3`、焼成炉の `Periclase` / `Cristobalite` / `Pseudowollastonite` / `Magnetite` / `Wustite`、塩やソーダ灰の随伴不純物 `REAGENT_IMPURITY_RECORD`）を受け入れ、[kettle.rs](../../crates/chemifacta-core/src/soap/kettle.rs) と [view.rs](../../crates/chemifacta-core/src/soap/view.rs) で石けんカードに混ぜず泥とかす（`mud_scum`）側へ分離する。
  - [causticize.rs](../../crates/chemifacta-core/src/soap/causticize.rs)：入力電荷許容の数値下限を `bound.max(1e-8)` にし、低イオン強度での solver 境界誤拒否を防いだ。

### 1.2 地域操業・経済・惑星（`crates/chemifacta-economy/`, `crates/chemifacta-planet/`）

- **施設「石けん工場」**（[regional/works/soap.rs](../../crates/chemifacta-economy/src/regional/works/soap.rs), [regional/works.rs](../../crates/chemifacta-economy/src/regional/works.rs)）：
  - `WorksKind::SoapWorks`・`SoapInput { batch_fat_grams, tallow_percent, fuel }`・`SoapWorksState { input, in_batch }`・`SoapRecord`。
  - 仕込み開始日（1 日目）に全量原料（獣脂・ヤシ油・ソーダ灰・生石灰・塩・立地セルの川水 `water_node_at`）を消費して `in_batch`（釜の中身）へ移し、1 日ごとに必要燃料の 1/4 を燃焼する。途中で燃料切れになると一時停止し、燃料補充で残りの日から再開する（再組立て日数を壊さない）。
  - 4 日目の仕込み完了時に、`soap` と `mud_scum` を倉庫（`works_store`）へ、煮沸蒸気（`H2O`・`CO2`）を大気へ、廃液（水＋溶存イオン＋保存性溶質 `C3H8O3(aq)`）を川ノードへ排出する。
  - 元素・質量・電荷・エネルギー保存（`conservation_audit` および `works_audit`）が仕込み中（`in_batch` 保持中）・完了後ともに厳密に閉じる。
- **市場「石けん」・原料プール・ソーダ灰置き換え**（[soap_market.rs](../../crates/chemifacta-economy/src/soap_market.rs), [lib.rs](../../crates/chemifacta-economy/src/lib.rs), [world.rs](../../crates/chemifacta-planet/src/world.rs)）：
  - `AdoptSoapMarket` / `SetSoapFeedOrder` / `UpdateSoapHardness` / `SellSoap` コマンドと `SoapMarketSettings`（[data/economy/soap-market.toml](../../data/economy/soap-market.toml)）。
  - 開市前（最初の石けん工場建設・発注設定前）の旧セーブや通常進行では余分なコマンドや状態を書かず、`perf1` / `w4` の完全互換・バイト一致を保つ（`advance_day_reserving` は `!soap_market::adopted || reserved_silver == 0` 時に `Command::AdvanceDay` を維持し、開市時の `open_city_market_with_hardness` も開市前のみ `None`）。
  - 惑星上の初建設時は `build_soap_works_for_planet_in` → `World::ensure_soap_markets` の順に実行し、全開市都市へそれぞれ実測の都市取水河川硬度 `city_water_hardness_mg_l(n)` を初期基準 `opening_hardness_mg_l` として渡す。
  - 都市取水河の硬度表示は `city_water_analyzed(n)` で厳格に保護し、未分析時は `None`（UI は「この都市の水の硬さ：まだ分析していません」）としつつ販売自体は許可する（決定 9）。
  - 獣脂プール（都市人口あたり上限 `1.8 kg/人/年`）・ヤシ油プール（港 R2 のみ上限 `100 t/年`）から在来生産者の使用分を先に差し引き、残りから日次の買い付け設定（`set_soap_feed_order`）を実行し、不足時は `FeedBuyOutcome::ShortSupply` / `InsufficientFunds` 通知を出す。
  - 在来生産者のソーダ灰消費（`previous_incumbent_kg * 0.55 * 0.13539`）で都市ソーダ灰需要の一部を内生的に置き換える。
- **立地の比較「石けん」・輸送**（[soap_site.rs](../../crates/chemifacta-planet/src/soap_site.rs), [network.rs](../../crates/chemifacta-planet/src/network.rs), [bal5_play.rs](../../crates/chemifacta-planet/examples/bal5_play.rs)）：
  - `World::compare_soap_sites`：候補地点の水源（川または合流先の湖）の `CaCl2`・`MgCl2` 分析が両方揃うまでは `water_analyzed = false`（`unestimated_water = true`）とし、硬度の見積りを一切行わない。分析済み地点について入手可能な配合（獣脂 100% / 60% / 0%）・燃料（木材・木炭・石炭）を中核モデルで評価し、`total_cost_per_t` 昇順に順位付ける。
  - 地域間輸送に `tallow`, `coconut_oil`, `soap`, `quicklime`（`SHIPPABLE_WORKS_ITEMS` 及び `cargo_label` / `physical_cargo`）を追加。

### 1.3 Godot ブリッジ・画面・カタログ（`crates/chemifacta-godot/`, `game/`）

- [economy_session/works.rs](../../crates/chemifacta-godot/src/economy_session/works.rs), [background.rs](../../crates/chemifacta-godot/src/economy_session/background.rs), [planet_view.rs](../../crates/chemifacta-godot/src/planet_view.rs)：
  - `quote_soap_works_in`, `build_soap_works_in`, `set_soapworks_in`, `dispose_mud_scum_in`, `set_soap_feed_order_in`, `quote_soap_sale_in`, `sell_soap_in`, `start_compare_soap_in`。
  - 都市水質分析前マスクの単体テスト `fat1d_soapworks_and_market_views_enforce_water_analysis_privacy_and_codes`。
- [region_map.gd](../../game/scripts/region_map.gd)：`soap_works` の地図印 **`○`** と凡例 `works.legend`。
- [works_panel.gd](../../game/scripts/works_panel.gd)：建設フォーム（仕込み脂肪量 `step 0.01`・初期 `1.36 t`、獣脂割合 `%`、残りヤシ油注記、燃料選択）、稼働詳細（仕込み途中 `works.soap.in_batch` / `works.soap.next_end`、完了時 `soap_line` / `mud_line` / `hardness_loss` / `fuel_line`、注記 2 行、設定変更、`reason_lines`）。
- [regional_inventory.gd](../../game/scripts/regional_inventory.gd)：`C3H8O3|0`（グリセロール）、`mud_scum` 処分ボタン、`soap` 売却確認ウィンドウ（活性分・分析前後で分岐する硬度・洗う回数・運賃）、獣脂・ヤシ油買い付け行＆設定ダイアログ、在来の生産者（石けん）欄。
- [planet.gd](../../game/scripts/planet.gd)：`soap_feed_short` / `soap_feed_no_funds` 通知行。
- [location_study.gd](../../game/scripts/location_study.gd), [location_map.gd](../../game/scripts/location_map.gd)：製法 `石けん`、未分析時の注意文、分析後の硬度行 `工場の水の硬さ %s mg/L`・原料価格注記、`この場所に石けん工場を建てる` からの画面引き継ぎ。
- [ja.csv](../../game/text/ja.csv), [saved_text.gd](../../game/scripts/saved_text.gd), [docs/text/inline-exceptions.json](../../docs/text/inline-exceptions.json)：設計どおりの全翻訳キー。

---

## 2. 照らし合わせ（数値の実測）

### 2.1 `SOAPMKT1a` 確認条件との照らし合わせ

`chemifacta-economy::fat1d_soapworks::soap_market_wash_demand_active_content_and_soda_replacement` で、人口 `30,000`・倍率 `1.0` の都市（基準価格 `36 silver/kg`、70% オレイン酸ナトリウム換算）を確認した：

- 年間基準需要 $D_0$：`60.000 t/年`（`164.3836 kg/日`）
- 在来総能力 $K$（$2 \times D_0$）：`120.000 t/年`（`328.7671 kg/日`）
- 獣脂供給上限：`54.000 t/年`（`1.8 kg/人/年 × 30,000`）

### 2.2 `FAT1a` 6 章の原単位・燃料との照らし合わせ（非フィッティング実測）

`cargo test -p chemifacta-core --test all fat1d_works::report_fat1a_unit_ratios -- --ignored --nocapture`（バッチ油脂 `1,360 kg`・硬度 `0` 基準・1.15 倍過剰苛性化・反応熱未評価・窯壁放熱暫定 `20 MJ/日`）の直接出力：

| 条件 | 石けん収量 [kg] | 活性分 | 平均分子量 [kg/mol] | 油脂 [kg/t] | ソーダ灰 [kg/t] | NaOH 当量 [kg/t] | 生石灰 [kg/t] | 塩 [kg/t] | 石炭 [kg/t] | 木材 [kg/t] | 総熱量 [MJ] | 苛性化槽 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **FAT1a 6 章（参考）** | — | 0.70 | — | 約 679 | — | 約 92 | — | — | 約 180 | — | — | — |
| **獣脂 100%** | 2,209.54 | 0.6100 | 0.2925 | 615.51 | 147.72 | 111.49 | 83.09 | 153.88 | 174.42 | 188.42 | 7,793.00 | 2 |
| **獣脂 60% / ヤシ油 40%** | 2,215.54 | 0.6105 | 0.2635 | 613.84 | 147.32 | 111.19 | 82.87 | 153.46 | 173.95 | 187.91 | 7,793.00 | 2 |
| **ヤシ油 100%（獣脂 0%）** | 2,121.92 | 0.5635 | 0.2296 | 640.93 | 153.82 | 116.10 | 86.53 | 160.23 | 181.62 | 196.20 | 7,793.00 | 2 |

中核の塩析・けん化・蒸発の物理計算により活性分は 56〜61%（FAT1a 参考値の 70% より水分・塩・不純物を含む側）となるため、湿潤石けん 1 t あたりの油脂原単位は 614〜641 kg/t、石炭燃料原単位は 174〜182 kg/t となり、歴史的目標（約 679 kg/t、燃料 約 180 kg/t）と物理的に整合する範囲に収まる（数値合わせ込みは行っていない）。

### 2.3 立地の比較と 28 日運用 `rank`（`bal5_play`）

`cargo run -p chemifacta-planet --release --example bal5_play`（seed `8141`、初バッチ開始後 28 日、`wood` 燃料）の実測：

| 条件（配合） | 順位・最適立地 | 生産量 | 燃料原単位 [t/t] | 実績総単価 [銀/t] | 見積単価 [銀/t] | 立地の要因 |
|---|---|---:|---:|---:|---:|---|
| **獣脂 60% / ヤシ油 40%** | 1 位 R1 (site 19400) > 2 位 R3 (19440) > 3 位 R2 (13769) | R1: 9.975 t (5 回) / R3: 8.853 t (5 回) / R2: 2.034 t (1 回) | R1: 0.209 / R3: 0.236 | R1: **78,824.24** / R3: 109,761.54 / R2: 378,472.95 | R1: 31,696.69 / R3: 33,312.38 / R2: 32,252.14 | R1 は塩湖・木材近接、R2 は在来生産者が獣脂を多く消費し 1 仕込みのみ |
| **獣脂 100%** | 1 位 R3 (site 19440) > 2 位 R1 (19400)（R2 は 0 回） | R3: 9.055 t (5 回) / R1: 6.173 t (3 回) | R3: 0.231 / R1: 0.203 | R3: **90,858.41** / R1: 102,756.40 | R3: 33,312.38 / R1: 31,696.69 | 獣脂比率増により自給石灰のある R3 が R1 を逆転 |
| **ヤシ油 100%（獣脂 0%）** | 1 位 **R2** (site 13769) > 2 位 R1 (19400) > 3 位 R3 (19440) | R2: 9.763 t (5 回) / R1: 3.833 t (2 回) / R3: 3.435 t (2 回) | R2: 0.222 / R1: 0.218 / R3: 0.243 | R2: **77,978.08** / R1: 187,038.80 / R3: 252,551.06 | R2: 32,252.14 / R1: 31,696.69 / R3: 33,312.38 | 輸入港 R2 にヤシ油が直接供給され長距離陸送が不要になるため R2 が最安へ逆転 |

また `soap_compare`（事前見積）でも未分析水系の候補はすべて `unanalyzed` となり、分析済み候補では水硬度と最寄り輸送で単価が分かれることを確認した（R1 site 19400 `21.49 mg/L` で `31,696.69 銀/t`、R5 site 14575 `18.78 mg/L` で `32,379.37 銀/t` 等）。

### 2.4 PERF3 日送り性能（`regional_day --release`）

| 条件 | `mean_ms` | `steady_day_ms` | 基準 | 保存則 |
|---|---:|---:|---:|---|
| `1` 地域（`works=false`） | 13.663 ms | 13.060 ms | <= 20 ms | `conservation_balanced=true`, `works_balanced=true` |
| `1` 地域（`works=true`） | 19.962 ms | 19.064 ms | <= 20 ms | `conservation_balanced=true`, `works_balanced=true` |
| `10` 工場（`works=false`） | 20.766 ms | 20.091 ms | <= 100 ms | `conservation_balanced=true`, `works_balanced=true` |

---

## 3. `[暫定]` と `[簡略化]`

- **`[暫定]` 熱の収支と釜の放熱**：バッチ必要熱量に釜表面からの放熱暫定値を含め、けん化反応熱・溶解熱は未評価（画面注記 `works.soap.note_heat` で明示）。
- **`[暫定]` 苛性化槽と過剰率**：3 m³ 槽の本数見積とソーダ灰 1.15 倍過剰投入、工業試薬不純物の `REAGENT_IMPURITY_RECORD` 経由の `mud_scum` 分離。
- **`[暫定]` 石けん市場パラメータ**：[data/economy/soap-market.toml](../../data/economy/soap-market.toml) の基準価格 `36 銀/kg`、基準洗浄 15 g/20 L、獣脂 `32 銀/kg`・ヤシ油 `35 銀/kg`、人口あたり獣脂上限 `1.8 kg/人/年`、R2 ヤシ油年上限 `100 t/年`、ソーダ灰代替率 `0.55 × 0.13539`。
- **`[簡略化]` 川でのグリセロール分解**：`C3H8O3(aq)` は保存性溶質として川へ放流し、微生物分解や BOD 消費は未実装（画面注記 `works.soap.note_glycerin`）。炭酸塩混入時に川の pH 指標が欠測（`None`）になる既存環境モデルの挙動も決定 2 に従い維持。
- **`[簡略化]` 開市時の硬度基準**：初建設時・新都市開市時の都市取水硬度を `opening_hardness_mg_l` として保存し、上流工場排水による硬度上昇時のみ在来使用量が増加する（案 A + 決定 6）。

---

## 4. 試験

最終状態での検証結果（実行順序・対象）：

- `cargo test -p chemifacta-core --test all fat1d_works::`（2 passed, 1 ignored; 比率出力 `--ignored` も別実行で合格）
- `cargo test -p chemifacta-environment --test all fat1d_water::`（2 passed）
- `cargo test -p chemifacta-economy --test all fat1d_soapworks::`（3 passed）
- `cargo test -p chemifacta-economy --test all perf1::`（3 passed：開市前セーブのバイト一致確認）
- `cargo test -p chemifacta-planet --test all fat1d_soapworks::`（4 passed：4 日サイクル保存則・途中燃料切れ停止/再開・都市水分析前非開示・R2/R3 連携・旧セーブ互換＋範囲外拒否）
- `cargo test -p chemifacta-planet --test all w4::`（2 passed）
- `cargo test -p chemifacta-godot --lib economy_session::works::tests`（4 passed）
- 全体ゲート（最終編集後に実行）：
  - `tools/test-rust.sh`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo fmt --all -- --check`
  - `python3 tools/check-ui-text.py`
  - `python3 tools/check-ledger.py`
  - `./tools/test-godot.sh --only check-ui-text,text,location,w2,w3`（`w3` 597 checks 含む全スイート合格、内部名検出 0 件）

---

## 5. 画面と撮影（`docs/godot/`）

1280×720 で撮影し、全 9 枚の文字切れ・重なり・折り返し・非開示条件を目視確認した：

| 画像 | 確認内容 |
|---|---|
| [fat1d-location-unestimated.png](../godot/fat1d-location-unestimated.png) | 未分析河川の地域 3（グラム丘陵）における立地比較 `石けん`：全候補 `？`、注意文「石けんの費用は、工場の地点の水を分析するまで見積もれません。」 |
| [fat1d-build-soap.png](../godot/fat1d-build-soap.png) | 地域 2（オルデ湾）の建設フォーム：初期値 `1.36 t（4 日ごと）`（`step 0.01`）、`獣脂の割合 60 %`、`残りはヤシ油です。`、燃料 `木材` |
| [fat1d-map.png](../godot/fat1d-map.png) | 地図上の石けん工場マーク `○` と更新後の凡例 `… ▽ 石灰窯 ○ 石けん工場` |
| [fat1d-feed-dialog.png](../godot/fat1d-feed-dialog.png) | オルデ港の `ヤシ油を買う（オルデ港）` 買い付け設定ダイアログ（日量・停止注記・単価・本日買える量・届け先） |
| [fat1d-soapworks.png](../godot/fat1d-soapworks.png) | 4 日仕込み完了後の施設詳細（活性分 `%`・苛性化槽数・`泥とかす`・硬度損失・燃料原単位・暫定注記 2 行） |
| [fat1d-warehouse.png](../godot/fat1d-warehouse.png) | 倉庫・市場欄（`石けん` 販売ボタン、獣脂年上限、R2 ヤシ油到着上限、`在来の生産者（石けん）` と利用実績） |
| [fat1d-soap-sale.png](../godot/fat1d-soap-sale.png) | `市場で売る` 確認ウィンドウ（活性分基準比 70%・分析済み都市水硬度と洗う回数見込み・運賃） |
| [fat1d-location-soap.png](../godot/fat1d-location-soap.png) | 河川 2 本の分析後における立地比較 `石けん`：未分析川は `？` のまま、分析済み川のみ費用比較・内訳・工場水硬度を表示 |
| [fat1d-build-from-study.png](../godot/fat1d-build-from-study.png) | `この場所に石けん工場を建てる` から建設フォームへ候補地・最適獣脂割合 `100 %` を引き継ぎ |

---

## 6. 残り（TODO）

- 設計書 [fat1-soap.md](../design/fat1-soap.md) の決定範囲外の将来項目：
  - 川におけるグリセロールの分解速度・溶存酸素への影響モデル。
  - けん化反応熱・中和熱の熱収支への組み込み（現在は窯壁放熱の暫定値のみ）。
  - 都市水道以外の複数取水や、立地比較画面での混合配合比率の任意条件比較 UI（現段階は既定 3 配合と燃料の自動最安比較のみ表示し、設計にない新設文言は追加していない）。

---

## 7. FAT1d.1（レビュー対応）

設計書 [fat1-soap.md](../design/fat1-soap.md) の「FAT1d.1（レビュー、2026-11-28）」全 5 項目と画像撮り直しを完了した：

1. **売る窓の都市水硬度 `2635.4 mg/L`（オルデ港）の原因特定と試験**：
   - **原因**：シード `8141` の地域 2（オルデ港）では、W3 で建設したソルベイ式ソーダ工場（`city_node`＝`(21000, 21250)`）の `cacl2-effluent` 排水先が、オルデ港の都市取水点（川ノード `13769`・保有水量 `251,712.3 kg`）と同一流路（0 ホップ上流〜同区間）になっているため。
   - `CaCO₃` 当量換算（`0.100086 kg/mol`・溶存 Ca/Mg のみ対象）および取水点選定に誤りはなく、自然河川のバックグラウンド硬度約 `41.3 mg/L` に対しソーダ工場稼働で取水河硬度が `> 2,000 mg/L`（`improved_conditions` 設定で `2635.4 mg/L`）へ上昇し、同量の石けんで洗える回数（`washes`）が大きく低下する物理通りの挙動であることを確認した。
   - [fat1d_soapworks.rs](../../crates/chemifacta-planet/tests/all/fat1d_soapworks.rs) に `solvay_effluent_hardens_olde_port_intake_and_reduces_soap_washes` を追加（自然硬度 `10〜80 mg/L` → ソーダ工場稼働時 `> 2,000 mg/L`・見積硬度反映 → 停止 20 日で `< 100 mg/L` へ回復、硬水時 `q_hard.washes * 2.0 < q_soft.washes`・全保存則成立を検証）。
2. **燃料行の「石けん 1 t あたり」の算出修正**：
   - [economy_session/works.rs](../../crates/chemifacta-godot/src/economy_session/works.rs) の `fuel_t_per_t` を「1 日の燃料 ÷ 1 日あたりの石けん（`soap_kg / days_total`）」へ修正し、単体テスト `soapworks_fuel_per_t_uses_daily_soap_output` と [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) での表示値検証（`0.036 t/日（石けん 1 t あたり 0.19 t）`）を追加。
3. **文言の設計準拠**：
   - [ja.csv](../../game/text/ja.csv) を「水の硬さで失われる石けん %s kg/仕込み」「活性分 %s %%（在来品 70 %%）」「この都市の水の硬さ %s mg/L（CaCO₃ として）」「この量で洗える回数 %s 回」へ更新。
   - [regional_inventory.gd](../../game/scripts/regional_inventory.gd) で `soap_sale_dialog` を分析済み時は硬度と洗える回数の 2 行表示、未分析時は洗える回数非表示に分岐し、[w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) で両方を確認。
4. **地図の凡例折り返し確認**：
   - [region.gd](../../game/scripts/region.gd) の `legend`（`AUTOWRAP_WORD_SMART`）で `△ 伐採所 □ 炭焼き窯 ◆ コークス炉 ▲ 高炉` と `◎ ガラス工房 ▽ 石灰窯 ○ 石けん工場` が 2 行へ切れ・重なりなく折り返されることを [fat1d-map.png](../godot/fat1d-map.png) 目視および `w3_smoke_test.gd` の行数・非クリップ検査で確認。
5. **日送り・工場・市場計算の軽量化（実測）**：
   - `RegionalIndustry::intake_floor_mm` / `water_intakes_with`（[regional.rs](../../crates/chemifacta-economy/src/regional.rs)）の毎工場 `water_nodes()` 構築を `water_node_stock()`・`tributary_min_daily_flow()` へ置換し、熱点での `.entries()` を `.items_slice()` へ変更。
   - `Environment`（[lib.rs](../../crates/chemifacta-environment/src/lib.rs), [material.rs](../../crates/chemifacta-environment/src/material.rs), [indicators.rs](../../crates/chemifacta-environment/src/indicators.rs), [save.rs](../../crates/chemifacta-environment/src/save.rs), [world.rs](../../crates/chemifacta-environment/src/world.rs)）の `nodes` と `25,921` セル `land` を `Arc<Vec<Stock>>` + `Routing` メタ配列＋遅延 `BTreeMap` キャッシュへ分離し、`works=true` 時の大気沈着での `BTreeMap<u32, LandCell>` 複製を解消。線形 `mix_reach_fast`・オープンアドレス `MixCache`・`advance_day_in_place`・硬度 `CaCO3` モル質量キャッシュを導入。
   - `Terrain` の大きな不変配列を `Arc<Vec<_>>` 化し、`preview_extract_ore` / `apply_ore_debit`（[simulation.rs](../../crates/chemifacta-world/src/simulation.rs)）で採掘試算の `Region` 複製を除去。
   - 石けん・石灰窯仕込み開始時（[regional/works/soap.rs](../../crates/chemifacta-economy/src/regional/works/soap.rs), [works.rs](../../crates/chemifacta-economy/src/regional/works.rs), [kilns.rs](../../crates/chemifacta-economy/src/regional/works/kilns.rs)）の `run_batch` 二重呼び出しを `dry_store_take` / `dry_take_product_depot` で 1 回へ統合（`debug_assert_eq!`・`perf1` / `w4` バイト一致・保存則維持）。
   - 同一環境（同 VM CPU）での `73c2208` 対比実測（`regional_day --release`）：
     - `1` 地域（`works=false`）：`mean_ms` `18.041 ms → 7.289 ms`（`steady_day_ms` `17.178 ms → 6.588 ms`）
     - `1` 地域（`works=true`）：`mean_ms` `20.662 ms → 10.435 ms`（`steady_day_ms` `19.720 ms → 9.474 ms`、基準 `<= 20 ms` に対し約半分へ短縮。参考：FAT1d 当初の別環境計測 `19.962 ms`）
     - `10` 工場（`works=false`）：`mean_ms` `23.050 ms → 16.724 ms`（`steady_day_ms` `22.229 ms → 15.542 ms`、基準 `<= 100 ms`）
6. **撮り直し**：
   - `./tools/capture-w3.sh`（`W3 PASS / 601 checks`）後、[fat1d-map.png](../godot/fat1d-map.png)・[fat1d-soapworks.png](../godot/fat1d-soapworks.png)・[fat1d-soap-sale.png](../godot/fat1d-soap-sale.png) を更新し、全文字の表示・折り返し・`0.19 t`・`2635.4 mg/L（CaCO₃ として）`・`1,388 回` を目視確認した。
