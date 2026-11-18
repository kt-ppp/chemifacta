# SALT1c — 製塩所の画面

設計仕様: [`docs/design/salt1-salt-works.md`](../design/salt1-salt-works.md)（「SALT1c 画面」の節）  
背景仕様: [`docs/process/SALT1b.md`](../process/SALT1b.md) / [`docs/godot/PROC5c.md`](PROC5c.md) / [`docs/godot/LOC2.md`](LOC2.md) / [`docs/godot/CH1c2.md`](CH1c2.md)

## 実装した画面・境界

### 1. 立地比較の「製塩所」（[`game/scripts/location_study.gd`](../../game/scripts/location_study.gd)）
- 製法の選択肢に `製塩所`（`saltworks`）を追加し、注記を `食塩（塩化ナトリウム）1 t あたり` に切り替えた。
- 左欄に **製塩の条件**（説明文、「在来の条件にする」ボタン、6 つの入力項目）を配置した。既定値は `SaltworksConditions::traditional()`（天日 `0` %・晶析 `85` %・にがり廃棄 `100` %・付着母液 `10` %・洗いの水 `0.00` kg/kg・乾燥 `0` %）、入力範囲は Rust 側の検証範囲に合わせた。
- 見積もりはプレイヤーが分析した鹹水（`DissolvedComponentMgPerWaterLiter` 記録）のみを参照する（`chemifacta-economy::regional::brine`）。未分析時は全候補の総費用を `？`、説明文を `製塩所の費用は、原料の鹹水を分析するまで見積もれません。` とし、湖水の真の組成・純度・日量は公開しない。
- `RegionalError::NoSalt` はプレイヤー向けエラー文 `RUST_REGIONAL_ERROR_NO_SALT`（`この水源と運転条件では、塩ができません。`）として表示する。
- 内訳欄には既存 4 区分（原料・燃料・処分・輸送）と `塩田の面積 %s m²`（PILOT・倍率 1.0 基準）を表示する。

![立地比較の製塩所](screenshots/salt1c-location-comparison.png)

### 2. 製塩所の建設の確認
- 左欄と同じ **製塩の条件**（6 項目＋「在来の条件にする」）を引き継ぎ、確認ダイアログ上でも再調整・即時再見積もりできるようにした（`EconomySession::quote_saltworks_in` / `build_saltworks_in`）。
- 分析済み鹹水では、建設費と以下の 3 行を表示する（純度は小数 1 桁 `%.1f%%`）:
  - `設計の生産量 %s/日（水分を含む量）`
  - `塩田の面積 %s m²`
  - `乾いた分の塩化ナトリウムの見積もり %s%%`
- 未分析鹹水では見積もり 3 行および建設費行を出さず、`鹹水を分析していないため、食塩の量と費用は見積もれません。` を表示して建設自体は通す。

![製塩所の建設の確認](screenshots/salt1c-saltworks-confirmation.png)

### 3. アンモニア法の建設の確認「原料の塩」
- アンモニア法の確認ダイアログに小見出し `原料の塩` と選択肢（`湖や海の鹹水を使う` 既定 / `塩を水に溶かして使う`）を追加し、後者選択時に説明文 `倉庫の食塩を使い、なければ都市の商人の食塩を買います。` を表示する。
- `塩を水に溶かして使う`（`dissolved_salt: true`）選択時は、湖が未分析でも `merchant_dissolved_salt_design` に基づいて見積もり（`quote_build_known_with_salt`）と建設（`build_with_purification_and_salt_in`）が通るようにした（SALT1b-3 に従い商人の塩品位は公開扱い）。

![アンモニア法の原料の塩](screenshots/salt1c-ammonia-raw-salt.png)

### 4. 工場の詳細・倉庫・市場の「食塩」（[`game/scripts/regional_inventory.gd`](../../game/scripts/regional_inventory.gd)）
- 工場一覧での製塩所表記を `製塩所`（`RUST_INDUSTRY_ROUTE_SALTWORKS`）にした。
- 製塩所の詳細は、未稼働時（`produced_days == 0`）に `塩田の面積 %s m²` のみを表示し、最初の稼働日以降に以下 3 行を追加表示する。純度と種ごとの排出内訳は出さない:
  - `食塩 %s/日（水分を含む量）`
  - `にがり %s/日`
  - `石膏の泥 %s/日`
  - `塩田の面積 %s m²`
- 塩を消費する工場では既存の `FactorySupply_*` 行を共用して `食塩：倉庫の食塩を使います`（倉庫・他地域集積所とも共用）および `食塩：%s の商人から買います（%s 銀/kg）` を表示する。
- 品目名を既存の `食塩` に統一し、地域の `倉庫` 画面（`regional_view::industry_view`）には製塩所・集積所の `食塩`（`FactoryProduct::Salt`）を載せて全地域（第 1〜第 6 地域）の都市市場で `市場で売る` できるようにした（第 1 地域の旧実験台製品 `NaCl` は `facility.gd` 側に残し、地域の倉庫画面から分離した）。輸出（`sell_export`）での `NaCl` 非対応は維持している。

![製塩所の工場の詳細](screenshots/salt1c-factory-details.png)

## コーディネーター承認済みの本体修正

- **都市市場の査定（`chemifacta-economy::buyer_assay` 案 A）**: [`crates/chemifacta-economy/src/lib.rs`](../../crates/chemifacta-economy/src/lib.rs)
  - 理由: 在来条件（`SaltworksConditions::traditional()`）で生産される食塩そのものが水分・付着母液を含むため、市場が湿った食塩を一律に `NotDrySolid` で拒絶すると SALT1b の設定・倉庫売却仕様と整合しないため。
  - 直し方: `buyer_assay` の `"NaCl"` 枝で、乾燥査定が `NotDrySolid` を返したロットに水および溶存イオンを伴う固体ハライトが含まれる場合、硫酸の `acid_assay` と同様に総質量と固体 `NaCl`（`Phase::Solid`）質量分率を既存の `ErrorModel` 付きで測定し、含まれる `NaCl` 質量 × 基準価格を既存の需要・品質式へ渡す（水分には値段が付かない。液体のみ・固体 `NaCl` を含まないロットは引き続き `NotDrySolid` で拒絶）。
  - 非変更・境界: 特別発注・M6「苦みのない塩」の納品判定（`ChallengeSession::submit`）、`"Na2CO3"` 査定、セーブ形式は変更せず、既存の乾いた `NaCl` 売却結果とテスト fixture の一致を維持した。

## 変更ファイル一覧

- 設計文書: [`docs/design/salt1-salt-works.md`](../design/salt1-salt-works.md), [`docs/godot/SALT1c.md`](SALT1c.md)
- Rust（シミュレーション・境界）:
  - [`crates/chemifacta-industry/src/evaluation.rs`](../../crates/chemifacta-industry/src/evaluation.rs)
  - [`crates/chemifacta-economy/src/lib.rs`](../../crates/chemifacta-economy/src/lib.rs)
  - [`crates/chemifacta-economy/src/regional.rs`](../../crates/chemifacta-economy/src/regional.rs)
  - [`crates/chemifacta-economy/src/regional/brine.rs`](../../crates/chemifacta-economy/src/regional/brine.rs)
  - [`crates/chemifacta-economy/src/regional/salt.rs`](../../crates/chemifacta-economy/src/regional/salt.rs)
  - [`crates/chemifacta-economy/tests/all/salt1b2.rs`](../../crates/chemifacta-economy/tests/all/salt1b2.rs)
  - [`crates/chemifacta-planet/src/world.rs`](../../crates/chemifacta-planet/src/world.rs)
  - [`crates/chemifacta-godot/src/economy_session.rs`](../../crates/chemifacta-godot/src/economy_session.rs)
  - [`crates/chemifacta-godot/src/economy_session/salt.rs`](../../crates/chemifacta-godot/src/economy_session/salt.rs)（新規モジュール）
  - [`crates/chemifacta-godot/src/economy_session/purification.rs`](../../crates/chemifacta-godot/src/economy_session/purification.rs)
  - [`crates/chemifacta-godot/src/economy_session/regions.rs`](../../crates/chemifacta-godot/src/economy_session/regions.rs)
  - [`crates/chemifacta-godot/src/planet_view.rs`](../../crates/chemifacta-godot/src/planet_view.rs)
  - [`crates/chemifacta-godot/src/regional_view.rs`](../../crates/chemifacta-godot/src/regional_view.rs)
- GDScript・翻訳・テスト:
  - [`game/scripts/location_study.gd`](../../game/scripts/location_study.gd)
  - [`game/scripts/location_map.gd`](../../game/scripts/location_map.gd)
  - [`game/scripts/regional_inventory.gd`](../../game/scripts/regional_inventory.gd)
  - [`game/scripts/sandbox_workspace.gd`](../../game/scripts/sandbox_workspace.gd)
  - [`game/scripts/sandbox_bar.gd`](../../game/scripts/sandbox_bar.gd)
  - [`game/scripts/region_world.gd`](../../game/scripts/region_world.gd)
  - [`game/scripts/location_test.gd`](../../game/scripts/location_test.gd)
  - [`game/tests/proc5c_smoke_test.gd`](../../game/tests/proc5c_smoke_test.gd)
  - [`game/tests/ui2_smoke_test.gd`](../../game/tests/ui2_smoke_test.gd)
  - [`game/text/ja.csv`](../../game/text/ja.csv), [`game/text/ja.ja.translation`](../../game/text/ja.ja.translation)
  - [`docs/godot/screenshots/salt1c-location-comparison.png`](screenshots/salt1c-location-comparison.png), [`docs/godot/screenshots/salt1c-saltworks-confirmation.png`](screenshots/salt1c-saltworks-confirmation.png), [`docs/godot/screenshots/salt1c-ammonia-raw-salt.png`](screenshots/salt1c-ammonia-raw-salt.png), [`docs/godot/screenshots/salt1c-factory-details.png`](screenshots/salt1c-factory-details.png)

## 試験と検証

- 追加した主な検証項目:
  - `chemifacta-economy`: `wet_traditional_and_dry_saltworks_sell_at_city_market_while_orders_stay_dry`（湿った在来食塩と乾いた食塩の市場見積もり・売却・水希釈時は正味ハライトのみで価格決定・水のみは `NotDrySolid` 拒絶・M6 `submit_order("salt", ...)` は引き続き `NotDrySolid`・決定論）、`loc2_saltworks_uses_analyzed_brine_and_dissolved_salt_quotes_unanalysed`（LOC2 未分析/分析済み鹹水と溶解塩見積もり）。
  - `chemifacta-godot`: `salt1c_warehouse_market_and_saltworks_details_preserve_knowledge_boundaries`（第 1〜第 2 地域の `倉庫` で製塩所 `食塩` を売買でき、未稼働時は純度・日次詳細を隠蔽することを確認）。
  - Godot 既存スイート追加分:
    - [`game/scripts/location_test.gd`](../../game/scripts/location_test.gd): 製塩所の未分析「？」と天日割合変更時の面積更新。
    - [`game/tests/proc5c_smoke_test.gd`](../../game/tests/proc5c_smoke_test.gd): 未分析時確認、在来の条件リセット、`NoSalt` 拒絶、確認見積もり 3 行、アンモニア法「塩を水に溶かして使う」の選択・建設、稼働前/稼働後の製塩所詳細、倉庫 `食塩` 市場売却、保存・読込の維持、スクリーンショット 4 枚撮影。
    - [`game/tests/ui2_smoke_test.gd`](../../game/tests/ui2_smoke_test.gd): 倉庫 `食塩` の市場見積・売却確認ダイアログと文言検査。
- 文言について: 今回追加した `game/text/ja.csv` の 24 キーはすべて [`docs/design/salt1-salt-works.md`](../design/salt1-salt-works.md) およびコーディネーター確定文言に準拠しており、画面上に `TODO` 表記や仮文は含めていない。

## SALT1c.1 修正（`sandbox_smoke_test.gd` 191 行 `warehouse_available`）

- 原因: コーディネーター決定（地域 1 の旧い施設製品 `State::product` は `facility.gd` のまま残し、地域の `倉庫` 画面には製塩所・集積所の食塩だけを出す）に合わせて `regional_view::industry_view` の `warehouse` 配列から旧製品を除いた際、`EconomySession::player_view`（[`crates/chemifacta-godot/src/economy_session.rs`](../../crates/chemifacta-godot/src/economy_session.rs)）が `view["warehouse_available"]` を `industry["warehouse"]` の空判定のみで上書きしていた。その結果、`facility.data` の日次生産が `State::product` に溜まっている状態で `sandbox.state().warehouse_available` が `false` になり、[`game/tests/sandbox_smoke_test.gd`](../../game/tests/sandbox_smoke_test.gd) 191 行が失敗していた。
- 直し方: `player_view_from` に切り出し、`view["warehouse"]` は地域産業の倉庫・集積所のみのまま、`view["warehouse_available"]` を `!state.product.inventory.is_empty() || !industry["warehouse"].as_array().is_none_or(Vec::is_empty)` とした。旧施設 `State::product` が溜まれば `true`、既存の `sell_market()` で出荷すると `false` に戻る従来仕様を維持したため、`sandbox_smoke_test.gd` の期待値は変更していない。
- 回帰確認: `salt1c_warehouse_market_and_saltworks_details_preserve_knowledge_boundaries` に `player_view_from` の前後比較アサーションを追加し、`tools/test-godot.sh --only sandbox` および関連スイート（`m14`・`sx1`・`ops1`・`w2`・`w3`・`mine1b`・`name1`・`location`・`ui2`・`proc5c`）と Rust / clippy / fmt / UI 文言検査を再実行して確認する対象とした。
