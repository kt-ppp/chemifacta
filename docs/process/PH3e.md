# PH3e 製法の量の比（data と計算）

設計：[docs/design/ph3e-recipe-cards.md](../design/ph3e-recipe-cards.md) の 1 章。

画面（2 章）は作り直すことになったので、この変更には入れていない。製法の画面は PH3d のままで、量の比は出ない。

## 1. 入っているもの

- `data/process/routes.toml` の `[[recipes]]`：段ごとの施設の 1 日の入り・燃料・出（kg）。施設と条件（`conditions`）、日付（`date`）も同じ項目に残した。数を出せない段は `names_only`。
- 施設がない製法の材料の名前（`materials`）。
- `crates/chemifacta-core/src/routes.rs` の `RouteBook::card`：段ごとの材料・燃料・目的物・副産物を返す。目的物を 10 に合わせ、整数（1 より小さいものは小数 1 桁）、0.05 より小さいものは出さない。空気は出さず、水は目的物の半分以上のときだけ出す。
- セッションの `great_work_routes` の段に `card` と施設の種類 `kind`、施設がない製法に `card`。今の画面はまだ使わない。
- `crates/chemifacta-planet/tests/all/ph3e_recipes.rs`：同じ施設を同じ条件で動かし直し、data との差が 5 % を超えるか品の集まりが変わると落ちる。

## 2. main の設計の改め（57540d5f）との差

この作業の後で main の設計が改まり、画面の数は「建てる欄の既定の大きさの施設 1 つが 1 日に使う量と作る量（t）」になった。次の 2 つは作り直しの側で直す必要がある。

- `RouteBook::card` は目的物を 10 にそろえている（改める前の 1 章）。
- data の量は 1 日の kg なので元の数には使えるが、**大きさは建てる欄の既定に合わせて確かめていない**。比を出すために測ったので、次の 2 段はパイロットの大きさで測っている：`salt_evaporate`（製塩所）、`lead_chamber`（硫酸工場）。ほかの段も、`conditions` の大きさが建てる欄の既定と同じかを確かめてから使う。

## 3. 量の比の読み方で注意するもの

- 既定の条件は Rust の試験の中に写してある。**GDScript の建てる欄の既定だけを変えた場合は、この試験では気づけない。**
- 膠の工場は作る品を「膠」、デンプンの工場は前処理を「デンプン取り」にして測った（建てる欄の既定はそれぞれゼラチンと製麦）。
- 保存食は丸芋で測った。
- フッ化物の工場は氷晶石だけ（既定）。フッ化アルミニウムは設定の切り替えが要るので、この段の出には出ない。
- 高炉は第 3 地域の赤鉄鉱で測った。木炭高炉は赤熱脆性になるが、重さの比には影響しない。
- 原料でない水（保存食の洗い水、冷却水、酸化塔の水）は出さない。鉛室の水は酸の半分に満たないので出ない。
- 硝石の蒸留の硫酸は、製品の酸に含まれる分を差し引いた。陽極は戻る残端を、合成フェノールの軽油は戻る分を差し引いた。タール蒸留の自家燃料の重油は出さない。
- 浄化鹹水の製法の「鹹水の煮詰め」は、平釜と同じ段なので同じ数になる。

## 4. 数を出さず、名前だけにしたもの

施設の建てる欄の既定では動かない段、または施設と段が 1 対 1 でない段：

| 製法 | 段 | 理由 |
|---|---|---|
| salt_solar_pond | salt_evaporate | 製塩所の既定（在来の条件）には塩田がない |
| salt_purified | brine_purify | 浄化鹹水の製塩所 1 つが 2 段を行う |
| soda_leblanc | hcl_saltcake、black_ash | ソーダ工場 1 つが 2 段を行う |
| soda_solvay | ammonia_soda、ammonia_recover | ソーダ工場 1 つが 2 段を行う |
| soap_boiling | causticize、saponify | 石けん工場 1 つが 2 段を行う |
| bleach_electrolytic | salt_electrolysis、bleach | 食塩電解の工場が複数の段を行う |
| ammonia_haber_electrolysis | salt_electrolysis、hydrogen_electro、ammonia_synth_electrolysis | 同上。アンモニア工場はガス作りと合成を一緒に行う |
| ammonia_haber_coal | syngas_coal、ammonia_synth_coal | アンモニア工場が 2 段を行う |
| nitric_ostwald、amsulfate_synthetic | ammonia_synth | アンモニア工場がガス作りと合成を一緒に行う |
| amsulfate_synthetic | ammonium_sulfate | 硫安工場の既定の原料はガス液。名前は液体アンモニアにした |
| copper_smelt | copper_fire | 火の精製の施設はセメント銅だけを受ける（粗銅は受けない） |

施設がない製法は 8 件（設計の文書は「6 件」だが、`available = false` は 8 件ある）。材料の名前を `materials` に書いた（空気は card に出さない）：soda_plant_ash、bleach_manganese、bleach_deacon、sulfuric_contact、ammonia_cyanamide、nitric_arc、aluminium_sodium、alizarin_madder。今の「要るもの」の文から取り、接触法の「硫黄または硫化鉱」は硫黄だけ、ウェルドン法の生石灰（回収時）は入れた。

画面に出すには、品の名前がまだない 6 つ（`sea_plants`、`hydrogen_chloride`、`copper_catalyst`、`catalyst`、`sodium_metal`、`madder_root`）の文を ja.csv と `routes_text.gd` に足す必要がある。
