# PH3i 記録：原料の入手方法と、独立した「製法」の画面

設計：docs/design/ph3i-materials-and-tut3.md（1・2・4 章と 3.3）。TUT3（3.1・3.2・3.3 の手順）は docs/process/TUT3.md。

## 作ったもの

- **製法の画面**（`game/scenes/routes.tscn`、`routes_screen.gd`）：見出し「CHEMIFACTA／製法」、上の帯に「製法」ボタン（研究ノートと大事業の間）。本体は従来の `routes_panel.gd` で、重ねる板（Overlay）をやめて画面に入れた。ほかの画面から品を指定して開くと、見出しの右に「戻る」が出る（大事業の画面・方針のカード）。研究ノートの「製法」ボタンは外した。
- **左の一覧**は 3 つの組：「大事業の品」「ほかの品」「原料と燃料」。上に「品の名前で探す」。開いた品が一覧の見える所に来る。
- **図の行を押せる**（`mass_flow.gd`）：材料・副産物・目的の行は、ホバーで下線と手の形、キーボードでも押せる。押すとその品のページを開き、左の一覧でも選ぶ。「燃料」は「燃料」のページ（石炭・木炭・木材）を開く。図の上の「← 品名」で前のページへ戻る（最初のページでは出ない）。
- **品のページ**：製法のある品は製法の下に「ほかの手に入れ方」、製法のない品は名前（18 px）と行だけ。行は 左：種類（掘る・採る・作る・副産物・買う・引く）／中：文／右：ボタン（地図で探す・地図で建てる・製法を見る）。
- **入手方法のデータ**：`data/process/material-sources.toml`（掘る・採る・買う・引くの種類とキーだけ）。「作る」「副産物」は `routes.toml` から計算する（`crates/chemifacta-core/src/material_sources.rs`）。`routes_view`（`great_works.rs`）が品ごとの `sources`、原料の品、燃料のページ、商人の硫酸の今の値段を返す。上流の crate に日本語は入れていない。
- 大事業を受けたあと、チュートリアル中は、その大事業の最初の品の「製法」の画面が開く（TUT3 の 3.3）。
- 4 章の文言：`routes.screen.note` と `routes.records.empty` を削除、`routes.recipe.note` と `routes.screen.no_facility` を設計の文に。

## 検証

- Rust：`cargo test -p chemifacta-economy --test all ph3i_material_sources::`（3 件）。書いた入手方法が本当の `WorksKind`・鉱床・商人の品を指しているか、「作る」の施設が実在するか、入手方法のない品の一覧が下の一覧と一致するか。
- Godot：`ph3`（製法の画面、生石灰→石灰石→戻る、燃料→石炭、上の帯の幅）、`tut1s`（上の帯の幅 1280 px 以内、`great_works` の 6 手順を通して）、`tut2`。
- 上の帯の幅：「製法」ボタンを足すと、帯の最悪の場合が 1296 px になったので、ナビの間隔を 4 px から 2 px にした（最悪 1270 px）。

## PH3i.1 空のページをなくす（2026-12-23）

設計：docs/design/ph3i-materials-and-tut3.md 6 章。前の版の「入手方法が見つからない品 32 品」は、ゲームの中に手段があるものが多かった（前の記録の「ゲームに手段がない」は誤り）。コードで確かめて、種類を足した。`crates/chemifacta-core/src/material_sources.rs` に `Order` `Feed` `Auto` `Inside` `Pump` `Well` `Rock` `Recover` を足し、データは `data/process/material-sources.toml`。上流のクレートに日本語はない。

### 品ごとの根拠（32 品）

| 品 | 手段（種類） | 根拠のコード |
|---|---|---|
| 芋（tuber）・甘根（sweet_root） | 注文（order） | `crates/chemifacta-planet/src/standing_orders.rs`（"tuber" "root"）、`game/scripts/regional_inventory.gd` `crop_order_rows`（作物の注文）。使う施設：`works/ferm.rs` `order_codes` |
| 獣皮のくず（hide_pieces）・骨（bone）・肉（meat） | 注文（order） | 同 standing_orders.rs（"hide" "bone" "meat"）、regional_inventory.gd `animal_order_rows` |
| 獣脂（tallow）・やし油（coconut_oil） | 買い付け（feed）。使う施設：石けん工場 | standing_orders.rs（"tallow" "coconut_oil"）、regional_inventory.gd `soap_market_rows`・`_add_feedstock_row`（やし油は港の地域だけ） |
| リン鉱石（phosphate_rock）・骨灰（bone_ash） | 買い付け（feed）。過リン酸石灰工場 | standing_orders.rs、regional_inventory.gd `fertilizer_market_rows`（リン鉱石は港だけ `phosphate_rock_port`） |
| 硝石（nitre） | 買い付け（feed）＋掘る（チリ硝石の鉱床）。硫酸工場のレトルト・硝石の鍋 | regional_inventory.gd `nitre_purchase_rows`、`works/nitric.rs`（`max_nitre_order_grams_per_day`）、`regional/mine.rs` `mineral_material`（Nitratine → Nitre） |
| 生ゴム（crude_rubber） | 買い付け（feed）。ゴム工場 | regional_inventory.gd `rubber_import_rows`、standing_orders.rs（"rubber"） |
| 苛性ソーダ（caustic_soda） | 作る：食塩電解（chlor_alkali_works）／買う：アルミナ工場・タールのフェノール工場・合成フェノール工場 | `works/chlor_alkali.rs`（`CAUSTIC_SODA_MATERIAL`）、`core/src/bayer/works.rs`（`merchant_naoh_kg`）、`works/resin.rs` 冒頭（商人の苛性ソーダ）。製油所・アリザリン工場は倉庫の苛性ソーダを先に使い、足りなければ自分で苛性化する（`works/refining.rs`、`works/dyestuff.rs` 冒頭）ので「買う」には入れていない |
| 消石灰（slaked_lime） | 買う：合成フェノール工場 | `works/resin.rs`（`SLAKED_LIME`、`slaked_lime_silver_per_kg`） |
| 塩酸（hydrochloric_acid） | 副産物：ソーダ工場（硫酸塩法）に吸収塔を付ける／買う：にかわ工場 | `regional.rs` `add_hcl_absorber`（`FactoryMethod::Sulfate`）、`godot/src/regional_view.rs` `hcl_absorber_view`、`works/ferm2.rs`（にかわ工場の `merchants`） |
| 重クロム酸カリウム・塩素酸カリウム・発煙硫酸 | 買う：アリザリン工場（毎日商人から） | `works/dyestuff.rs` 冒頭と `MerchantChemicalPrices`、`planet/src/dyestuff_site.rs` |
| 蛍石（fluorspar） | 買う：フッ化物工場 | `works/adv1.rs`（「蛍石は商人のもの、足りなくならない」）、`data/economy/fermentation-works.toml` `ferm2_merchant.fluorspar` |
| フッ化アルミニウム（aluminium_fluoride） | 作る：フッ化物工場（蛍石から）／買う：アルミニウム工場 | `works/ferm.rs`（`AluminiumFluoride`、`FluorideWorks`）、`planet/src/aluminium_site.rs`（商人の四つ） |
| アンモニアのガス（ammonia_gas） | 中で作る：ソーダ工場（塩化アンモニウムから石灰蒸留で回収。不足分は補給） | `process/src/soda.rs`（`ammonia-makeup` と回収） |
| 鹹水（brine） | 汲む：製塩所の取水口 | `economy/src/regional/salt.rs`（`lake_brine`）、`regional.rs` `ocean_inflow`（港の地域は海が湖の節点） |
| 原油（crude_oil） | 掘る：油の兆しの調査と試掘、井戸 | `world/src/petroleum.rs`（`WellRules`、`petroleum_system`）、`game/scripts/petroleum_panel.gd` |
| 油母頁岩（oil_shale）・燭炭（cannel_coal） | 掘る：地表の層の調査 | `world/src/petroleum.rs`（`BedKind::OilShale`・`CannelCoal`、`OrganicBed`）、petroleum_panel.gd（`BED_KEYS`） |
| 塩生植物・海藻・茜の根・金属ナトリウム・触媒・銅の触媒・塩素・塩化水素 | **ページを出さない** | 施設がまだない製法（`available = false`）にしか出てこない品（`material_sources::unbuilt_only`）。図の行は押せず、左の一覧にもない。塩素は塩素電解の工場が実際にあるが、製法の画面に出る箇所がまだない製法だけなので、今は出さない |

数え方：32 品＝上の 24 品に手段を足し、8 品（塩生植物・海藻・茜の根・金属ナトリウム・触媒・銅の触媒・塩素・塩化水素）は出さなくした。マンガン鉱石も施設のない製法にしか出ないが、掘れるのでページを残した。

### そのほかの直し（6.2）

- 副産物の文を「「%s」で%sを作ると一緒に出ます。」にした（その品のページにすでに同じ施設の製法があるときは出さない）。名前の前後の空白を除いた（「石灰石が」）。
- 並び：自分で掘る・汲む・作る → 副産物・回収 → 中で作る → 注文・買い付け・買う。
- 値段を出す「買う」は、`ferm2_price`（商人の今の値段）がある品だけ：苛性ソーダ（アルミナ工場）・塩酸（にかわ工場）・蛍石・フッ化アルミニウム。ほかは値段の文なし（ほかの表の値段や、値段の決まらない品）。`World::works_merchant_price_per_kg`。
- チュートリアル「材料の手に入れ方」：材料の行（入る側の全部）を 1 つの枠（`RouteInputs`）で囲み、吹き出しは枠の下に出る。

### 確かめた文と質問（コーディネーターの答え）

- feed の文は「倉庫の欄で、毎日買う量を決めます。」（施設名を使わない）、ボタンは「買い付ける」。
- 「海水」は残す（港の地域の取水口は海水）。
- 仮の判断（TODO）：ammonia_gas の「中で作る」の元は「塩化アンモニウム」（`routes.material.ammonium_chloride` を足した）。文は設計の「「%s」の中で%sから作るので、用意は要りません。」のまま。補給アンモニアは買うが、その文は足していない。

## スクリーンショット（1280×720）

`.private/shots/ph3i/` に保存：ph3i-routes.png（製法の画面）、ph3i-limestone.png（石灰石のページ）、ph3i-fuel.png（燃料のページ）、ph3i-byproduct.png と ph3i-byproduct-below.png（製法があり副産物でもある品：木炭）、ph3i-tut-choose.png・ph3i-tut-flow.png・ph3i-tut-material.png・ph3i-tut-route.png・ph3i-tut-route-on-material-page.png（チュートリアルの新しい 3 手順）。

## PH3i.1 の検証と写し

- Rust：`cargo test -p chemifacta-economy --test all ph3i_material_sources::`（5 件。書いた手段が本物の施設・鉱床・商人を指す、空のページが 0、出さない品の一覧、副産物の施設名と重複の除去）、clippy（core・planet・godot・economy の試験まで）、fmt。
- Godot：`ph3`（268 checks：一覧の材料のすべてに手段と名前がある、出さない 8 品は一覧にない、種類ごとの行）、`tut1s`（材料の枠が入る側の全部を囲み、吹き出しが材料にかぶらない）、`tut2`、`ph1d`、`perf4`、`text`、check-ui-text。
- 古いセーブの突き合わせは、シミュレーションのコードを変えていない（読み取りだけの `World::works_merchant_price_per_kg` を足しただけ）ので、今回は作っていない。
- 写し（1280×720、`.private/shots/ph3i1/`）：brine-list.png（鹹水）、caustic-soda.png、hydrochloric-acid.png、tuber.png（丸芋）、crude-oil.png、tut-material.png（チュートリアルの「材料の手に入れ方」）、brine.png（鹹水を押した後。手順 6 の吹き出しが行の一部にかぶる）。`game/tests/ph3i1_shots_probe.gd` で作り直せる。

### デザイン調整の一覧へ（致命的でない）

- 手順 6「製法を選ぶ」の吹き出しが、材料のページの入手方法の行にかぶる（「戻る」の下に出るため）。
- 一覧で選んだ品が見える所に来ないことがある（原油：一覧は上のまま。`_reveal` が配置の前に動く）。
