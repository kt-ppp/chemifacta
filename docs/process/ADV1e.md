# ADV1e — 鉛蓄電池・写真・ケイ素の工場・市場・立地（段階 4）

2026-12-06。方針：[docs/design/adv1-advanced-materials.md](../design/adv1-advanced-materials.md) 末尾の「ADV1e 工場・市場・立地」。先例：[FERM2-3](../core/FERM2-3.md)（工場・市場・規格の検査・立地比較）、ELEC2d（動力所の電力）、`ammonia_site.rs`（蒸気 対 水車の立地比較）。中核は ADV1b〜d（[ADV1b](ADV1b.md)・[ADV1c](ADV1c.md)・[ADV1d](ADV1d.md)）。
画面の文言は作らない（鍵の一覧は最後の章に追記する）。

区分：**[史料]**＝原典の記載、**[現代値]**、**[推算]**＝式と入力を示した計算、**[暫定]**＝ゲーム用の仮の値、**[簡略化]**、**[未確認]**。

## 1. 今あるもの（コードで確かめた）

- **工場の型**：`WorksKind`（`regional/works.rs`）に種類を足し、日ごとの化学は `chemifacta-core` の `*/works.rs`（実験台の計算を倉庫のロットに写す `works_bridge.rs`）、経済の側は `regional/works/<名前>.rs`、設定は `data/economy/*.toml`、市場は `Ware`（`ceramics_market.rs`）と `MarketState` の欄（`Option`・`skip_serializing_if`）、売却は `planet/world.rs` の `ware_item`・`ware_goods`、立地比較は `planet/*_site.rs`。古いセーブは新しい欄が `None` で 1 バイトも変わらない（FERM2-3 の §5）。
- **電力**：動力所（`PowerPool::plan(cell, kw, hours)`）。同じ地形セル（250 m 角）の負荷にだけ直流を送る（送電なし）。水車（`Engine::WaterWheel`）と蒸気機関があり、水車は燃料なしで水の足りる所に限る。セルロース工場（`cellulose.rs:885`）が `kWh` を要求する先例。立地比較は `ammonia_site.rs` の `power_site_estimates`（蒸気 対 水車）。
- **中核の出力**：鉛蓄電池は `lead_acid::lots`（極板・酸のロット）と `AccumulatorCell`（形成・充放電）。写真は `photo::sheet::PhotoSheet`（乾板・紙の塗布と濃度）。ケイ素は `silicon::{furnace, chlorination, rectify}`（`Inv`＝在庫、`Inv::lot` で倉庫のロットに写せる）。
- **需要**：蓄電池・写真・ケイ素・クロロシランを買う市場は **今の世界にない**（ECON1b 型の市場は `Ware` の 28 品に鉛・リサージまで）。動力所の「蓄電・照明」の需要も実装にない（動力所は直流を作って負荷に送るだけ）。したがって買い手は新しく作る。

## 2. 設計の案（質問の前提）

**日ごとの形**（FERM2-3 と同じ）：1 日は同じ大きさの「桶・炉」n 基で、1 基の結果を n 倍する [簡略化：比例]。倉庫のロットを `Inv` やセルに取り出して中核の計算を回し、品と廃棄物（川・空気・土地）を倉庫に返す。商人から買う化学品は、その日の出力と入力の元素の差から量を決め、元素の収支で照合する。

| 工場 | 鍵（案） | 倉庫から取る | 作る | 中核 |
|---|---|---|---|---|
| 蓄電池工場 | `accumulator_works` | 鉛（鉛板・格子）、リサージ、硫酸、水 | 形成済みの蓄電池（セル）と廃酸 | `electro::lead_acid`（ペースト → 組み立て → 最初の充電＝形成） |
| 感光材料工場 | `photo_works` | 銀地金、硝酸、食塩 | 塩化銀の乾板（または印画紙）と廃液。定着液からの銀の回収 | `photo`（硝酸銀 → 塩化銀の乳剤 → 塗布・乾燥） |
| 電気炉工場 | `silicon_furnace_works` | 川砂（または石英）、コークス・木炭、電力 | 金属ケイ素・炭化ケイ素、シリカ煙、CO（炉口で燃える） | `silicon::furnace` |
| クロロシラン精留所 | `chlorosilane_works` | 金属ケイ素、塩酸（気体にして）または塩素 | 精留したトリクロロシラン・テトラクロロシラン、釜の残り、ベント | `silicon::{chlorination, rectify}` |

**立地の比較（案）**：
- **ケイ素（主）**：1 t の金属ケイ素。電力は動力所の「蒸気（石炭）」と「水車」の比較（`ammonia_site.rs` と同じ作り）。ADV1d の電気炉は 1 kg あたり約 20〜23 kWh なので、石炭の原単位（POW1a：高圧蒸気機関 1.82〜2.43 kg/kWh）で割り戻すと 1 t のケイ素に石炭 約 36〜53 t（炭素の還元剤は別）。水車の地域が有利になることは、結果として出す（固定のボーナスにしない）。
- **蓄電池**：1 t の蓄電池。鉛の源（自分の鉛の工場の地金）と硫酸は都市の商人から。運ぶ重さが重いので買い手に近いか、鉛に近いかの比較。
- **感光材料**：銀が高価で軽いので、立地は銀の精錬所の近くか、買い手（都市）の近くか。運賃の差は小さいことを結果として出す。
- **クロロシラン精留所**：ケイ素の電気炉の近くか、塩酸（食塩電解）の近くか。

## 3. 決める必要のあること

**Q1 工場の分け方と作る範囲**
- **案 A（推奨）**：上の表の 4 工場（蓄電池・感光材料・電気炉・クロロシラン精留）をすべて作る。1 つの経済のモジュール（`regional/works/adv1.rs`）に共通の状態を持たせ、FERM2 と同じ型（設定の欄は `Option`）で、4 つの `WorksKind` を足す。
- 案 B：鉛蓄電池と電気炉・精留所の 3 工場。写真の工場と市場は ADV1f へ回す（銀の乳剤の工場は銀の量が小さく、工場の「遊び」が薄い）。

**Q2 買い手（新しい市場）の範囲**
- **案 A（推奨）**：新しい買い手を作る（すべて ECON1b 型の都市の市場。最初にその品を作る工場を建てた時にセーブへ取り込む）。品は 5 つ：蓄電池（電信局・灯台・電灯の所有者）、写真乾板（写真師）、金属ケイ素（製鋼・合金）、炭化ケイ素（研磨材）、精留したクロロシラン（化学品の買い手、純度の等級で値が変わる）。買い手の検査は FERM2 と同じ「実際の成分」で行う：蓄電池は形成済み（正極に PbO₂ があり、酸の比重が範囲内）、乾板は銀の被覆量と曇り（濃度）が範囲内、金属ケイ素はケイ素の質量分率の等級（鉄・アルミ・炭化物の量）、炭化ケイ素は SiC の分率、クロロシランは BCl₃・PCl₃ の残りの等級。規格外は「規格外」で断る（炭化ケイ素と金属ケイ素は等級の比で買う）。
- 案 B：金属ケイ素・炭化ケイ素・蓄電池の 3 品だけ。写真乾板とクロロシランは倉庫にためるだけで売れない（工場が回る意味が薄い）。

**Q3 値段と需要の根拠**
- **案 A（推奨）**：公有の史料で値段を確かめられたものは [史料]、確かめられなければ **[暫定]** とし、**値段は原料・電力・人員の原価の約 1.3〜2 倍のところ**（工場が成り立つ帯）に置く。需要（一人あたり・年）も [暫定]。値段の出典を探し、頁で確かめたものだけを `data/economy/adv1-markets.toml` の注記に書く（見つからなければ見つからなかったと記録する）。
- 案 B：値段と需要をすべて [暫定] とし、出典の探索はしない（コーディネーターが後で入れる）。

**Q4 ケイ素の電力の取り方**
- **案 A（推奨）**：電気炉の電力は既存の動力所の負荷（同じセルの動力所から `pool.plan`）。動力所が足りなければ、足りた分の時間だけ運転する（電気炉は止まる）。蒸気と水車のどちらの動力所に置くかで立地が変わる。
- 案 B：電気炉工場が自前の蒸気機関を持つ（動力所を要らなくする）。水車の立地の比較ができなくなるので、非推奨。

## 4. 暫定の判断（質問しない。違うなら言ってほしい）

- **事故**：クロロシランの加水分解・火災・爆発（四日市 2014 の機構）は作らない。危険は鍵の警告のみ（ADV1d と同じ）。**事故の仕組みは後の段階**。
- **廃棄物**：炉口の CO は燃えて CO₂（空気）、シリカ煙は粉じん（空気）、炉の残渣・スラグ・釜の塩化物は土地、廃酸・定着液は川（既存の `Waste` の 3 経路）。
- **規模**：電気炉は 1 基 100 kW 級、n 基。精留・塩素化も 1 基ずつの桶に n 倍。日あたりの量・人員・建設費は `data/economy/adv1-works.toml` で [暫定]。
- **商人の外の品**：チオ硫酸ナトリウム（ADV1c）・グラファイト電極・ゼラチン等は、商人から買う品として値段つきで入れる [暫定]（原料の質量の元素は `resin_external_inputs` と同じ照合）。
- **文章**：何も書かない。鍵の一覧は実装の後に最後の章へ追記する。

---

## 5. 答え

コーディネーターの答え：**Q1〜Q4 はすべて案 A**。事故は今は作らない（クロロシランの漏れと電気炉の事故は後の候補、§9）。

## 6. 実装の記録

| 層 | 場所 | 内容 |
|---|---|---|
| 中核 | `chemifacta-core/src/adv1_works.rs` | 4 工場の 1 日の化学（蓄電池の形成まで・感光紙の塗布・電気炉・塩素化と精留）。倉庫のロットを元素の物質量で扱う。`furnace_reference`（立地比較の基準の桶） |
| 経済 | `regional/works/adv1.rs` | 日の流れ（準備 → 必要量 → 計画 → 二分探索 → 実行）。FERM2-3 の `FermState`/`FermRecord` を共有（`FermState.adv`、`FermRecord.electric_kwh`、どちらも既定値は書かない）。砂は砂場の倉庫のロットから `draw` で取り、その日の工場の元素の帳簿に入れる |
| 設定 | `data/economy/fermentation-works.toml` | 4 工場の大きさ・人員・建設費・水、商人の品（`salt`・`blank_paper`・`graphite_electrode`・`chlorine`）。すべて **[暫定]** |
| 市場 | `data/economy/adv1-markets.toml`、`ceramics_market.rs`、`market.rs`、`planet/world.rs` | 5 品の ECON1b 型の市場。最初にその品を作る工場を建てた時にセーブへ取り込む（古いセーブは欄が `None` で変わらない）。売る前の検査は中核の `*_meets_spec`（実際の成分） |
| 立地 | `planet/src/adv1_site.rs` | `compare_silicon_sites(number, mode)`：金属ケイ素 1 t の費用を、同じ地点で蒸気機関と水車に分けて比べる（ELEC2d の `power_site_estimates`）。石炭・人員・維持・建設（10 年）・製品の運賃の内訳つき |
| Godot | `economy_session/works.rs` | 市場の品の鍵の通過のみ（画面は作っていない） |

**電気炉の電力（Q4）**：同じ地形セルの動力所から `pool.plan` で取り、24 時間分をまかなえる量まで二分探索で減らす。動力所がなければ `no_power`、足りなければその日の量が減る。蒸気の動力所なら石炭と川の水を使い、水車なら燃料なし（水が足りる所のみ）。

**買い手の検査（Q2）**：蓄電池は正極の形成済みの割合（0.55 以上）、感光紙は塩化銀の被覆量（5〜40 g/m²）と塩化銀の割合（0.97 以上）、金属ケイ素は Si の質量分率、炭化ケイ素は SiC の分率、クロロシランは BCl₃・PCl₃ の残り（0.1 % 以下）。規格外は `off_specification` で断る。金属ケイ素・炭化ケイ素の等級による値段の比は **作っていない**（規格内か外かの 2 値、[簡略化]）。

**この世界の砂とコークスは B・P を含まない**ので、クロロシランの不純物の精留（BCl₃・PCl₃ を落とす分）は今は試されない（不純物の割合は 0）。ホウ素・リンを含む原料を入れた時に働く [記録]。

### 値段と需要の出典（Q3）

- **見つかった頁で確かめた [史料] はない。** 値段・需要はすべて **[暫定]**。
- 金属ケイ素 22・炭化ケイ素 18（銀/kg）は、立地比較（シード 8141：水車で 7.7〜17、石炭の近くの蒸気で 11〜16、遠い所で 50 以上 銀/kg）から、近くなら約 2 倍の帯に置いた。
- 蓄電池 25、感光紙 150、クロロシラン 45（銀/kg）は、原料の倉庫値（鉛 15.7・リサージ 16.9・硫酸 30.75、銀地金は通貨の平価）から約 1.4〜2 倍。感光紙は銀（約 7184 銀/kg）を含むので銀の費用を越える帯にした。
- 需要（一人あたり・年）は小さな [暫定]。

## 7. 検証

- 中核：`cargo test -p chemifacta-core --test all adv1e_works::`（4 件。各日の元素の収支、許容 1e-9）。
- 経済：`cargo test -p chemifacta-economy --test all adv1e_works::`（6 件：蓄電池・感光紙・クロロシラン・電気炉の日、電力のない炉と空の倉庫の拒否、30 日の収支と再現）。
- 惑星：`cargo test -p chemifacta-planet --test all adv1e_site::`（立地比較。比べてもセーブが変わらない、内訳の和、安い順）。
- 触った既存の試験（ferm1_works・ferm2・city_markets・econ1b・planet の ferm2_works・markets・world、経済の lib）。
- **古いセーブのバイト一致**：作業前の HEAD 82eb7e7 の一時ワークツリー（`/dev/shm`）で FERM2-3 の 20 日のセーブを書き、現在の木で同じ操作の結果とバイトで比べて一致。古いセーブを読み込んで 1 日進むことも確認（その後、一時の試験とワークツリーは消した）。
- `cargo clippy -D warnings`（core・economy・planet・godot）、`cargo fmt --check`、`python3 tools/check-ui-text.py`、`tools/check-ledger.py`：通過。
- Godot：`tools/test-godot.sh --only w3`：W3 PASS / 647 checks。
- 惑星の `advance_day` は惑星全体の物質収支を検査するので、倉庫へ試験用に物を入れる試験は経済の層で行った（工場の元素の帳簿と地域の収支の検査は毎日通った）。

## 8. 画面の鍵の一覧（文言は書いていない）

- 工場の種類：`accumulator_works`・`photo_works`・`silicon_furnace_works`・`chlorosilane_works`
- 作り方（`FermState.adv`）：`accumulator`・`photo_paper`・`silicon_metal`・`silicon_carbide`・`chlorosilane_hcl`・`chlorosilane_chlorine`
- 倉庫の品・市場の品：`accumulator`・`photo_paper`・`silicon_metal`・`silicon_carbide`・`chlorosilane`（Godot の市場の鍵は `<品>_market`）
- 止まる理由（`WorksReason`）：`no_lead_feed`・`no_litharge_feed`・`no_silver_feed`・`no_nitric_acid_feed`・`no_carbon_feed`・`no_silicon_metal_feed`・`no_hydrochloric_acid_feed`（電気炉は既存の `no_power`・`no_sand`）
- 拒否（`WorksRefusal`）：`no_accumulator`・`no_photo_paper`・`no_silicon_metal_stock`・`no_silicon_carbide_stock`・`no_chlorosilane`、規格外は既存の `off_specification`
- 日の制限（`FermLimit`）：`lead`・`litharge`・`silver`・`nitric_acid`・`sand`・`carbon`・`silicon_metal`・`hydrochloric_acid`・`power`（既存の `fuel`・`water`・`funds` ほか）
- 商人の品：`salt`・`blank_paper`・`graphite_electrode`・`chlorine`（`sulfuric_acid` は既存）
- 廃棄物の口：`furnace-gas`・`furnace-residue`・`furnace-volatiles`・`silica-fume` ほか（`FermRecord.released_kg`）
- 立地比較の費用の内訳：`fuel:coal`・`transport:coal`・`transport:silicon_metal`・`wages`・`upkeep`・`capital`
- 危険の警告の鍵は作っていない（事故を作らないため）。

## 9. 後の候補・残したこと

- 事故：クロロシランの漏れ（加水分解・火災・爆発、四日市 2014 の機構）、電気炉の事故（電極・炉の破損・煙）。
- 立地比較は金属ケイ素のみ。蓄電池・感光紙・クロロシランの立地比較は後（運賃の差が小さいことが予想される）。
- 感光紙の定着液からの銀の回収、蓄電池の再生（廃鉛の回収）。
- 金属ケイ素・炭化ケイ素の等級による値段の比。
- Godot の工場の一覧・建設の画面に 4 工場を出す（今は鍵の通過のみ）。
- 砂の運賃は電気炉の費用比較に入れていない（砂は現地で採る [簡略化]）。
