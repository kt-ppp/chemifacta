# FERM1-1 糖・デンプン・発酵（中核と実験台）

FERM1（`docs/process/FERM1.md`、方針 `docs/design/ferm1-fermentation.md`、質問 Q1〜Q7 はすべて案 A）のうち、中核モデル・実験台・研究ノートの第 1 段階。工場・市場・立地・安全（FERM1-2）と Godot 画面・`ja.csv` の文言（FERM1-3）は含めない。

## 区分の凡例

[史料]＝出典のある実測値、[推算]＝実測値からの換算・補間、[暫定]＝仮の値（`fermentation.toml` に明記）、[簡略化]＝モデル上の割り切り、[創作]＝惑星固有の設定。

## データと台帳

- **物質台帳 `data/ledger/ferm1.toml`**（`packs.rs` に登録）：
  - 物質：果糖・ショ糖・麦芽糖・コハク酸・イソアミルアルコール（フーゼル油の代表）・アセトアルデヒド（`substance.glucose` は POLY1d の既存）。
  - 単位 `unit.alpha_1_4_anhydroglucose` とデンプン `polymer.starch`（C6H10O5 単位、末端は無視する既存の方式）。そのため `poly1a_polymers.rs` の断片の数の検査を 32 → 33 にした。
  - 材料 13 種（穀粒・麦芽・糖根・塊茎・搾汁・かす・糖化もろみ・発酵もろみ・酢・蒸留かす・糖化の沈殿・発酵ガス・木精）と物性 14 件（`model="parameters"`）。
  - 出典 6 件（Wiley 1910 Bull. 130、AOAC 1912 Bull. 107、Thorpe 1912 第 1・2 巻と 1913 第 5 巻、Rogers 1921）は利用条件を確認済みで SHA-256 を記録。`tests/all/ledger.rs` の許可一覧に加えた。
- **実測値の表 `data/ferm1/fermentation-tables.toml` [史料]**：作物のデンプン・ショ糖分、旋光度（ショ糖 +66.502、ブドウ糖の濃度式、果糖 −92、麦芽糖）、Fehling 比（ブドウ糖 0.475 g に対し果糖 0.513、麦芽糖 0.619〜0.625）、Clerget の 142.66 − T/2、ジアスターゼの温度（液化 70 ℃、糖化 50〜55 ℃、63 ℃ から低下、80 ℃ で失活、麦芽糖:デキストリン ≒ 80:20）、Pasteur の収支（ブドウ糖 105.36 に対しエタノール 51.11、CO2 49.42、グリセリン 3.16、コハク酸 0.67、菌体 1.00）、Bouffard の発熱 23.5 kcal/mol、Slator の温度係数、酢酸発酵（Orléans と Schützenbach）、酸糖化の収量（デンプン 92〜94 部で糖 100 部）、メタノールの Riche-Bardy・屈折計（47.2 対 25.4）。起動時に台帳の物性と一致を検査する（`fermentation::data`）。
- **暫定値 `data/ferm1/fermentation.toml` [暫定][簡略化]**：反応速度、菌株ごとの耐性（醸し菌 1 号 12.5 %、2 号 11 %、野生株は単糖だけ）、酢づくり菌の温度・酸の限界、搾汁のかすの保水量、実験台の在庫・計測器の分解能と乱数幅・所要時間。`deny_unknown_fields` で未知の項目を拒否する。

## 中核 (`chemifacta-core::fermentation`)

- **ロットの扱い**：`Parts` がロットを分解して戻す。デンプンは重合体（`dp_square_sum` を保持して平均重合度を追う）、ジアスターゼ・変性たんぱく・菌体・作物のかす・糖の分解物は未同定成分に C/H/O/N の元素で持つ。すべての工程が `audit` で元素 C・H・O・N・S・Ca を保存することを確かめる。
- **原料**：穂実（`grain_lot`）・芽出し穂実（`malt_lot`、ジアスターゼ 1 %）・甘根（`root_lot`）・丸芋（`tuber_lot`）・木精・木酢液（タール入り）。
- **工程**：
  1. `extract_juice`：水を加えて搾る。かすは固体 1 kg あたり一定の液を保つので、水を増やすほどショ糖を洗い出せる。
  2. `saccharify_malt`：糊化（330〜343 K）→ 液化 → 糖化休止。ジアスターゼの失活は温度の表と時間から求め、熱すぎると糖化は進まない。麦芽糖とデキストリンの比は 80:20 を上限とする。
  3. `saccharify_acid`：希硫酸の加圧蒸煮（Arrhenius）。再重合（短いデキストリン）と糖の分解で収量が下がり、デンプン 92〜94 部で糖 100 部の実測範囲に入る。白亜で中和し硫酸カルシウムと CO2 を出す。
  4. `ferment_alcohol`：醸し菌 3 株。速度は Slator の温度係数、アルコールによる抑制、基質飽和で決める。収支は Pasteur の副生成物の比を固定し、エタノール・CO2・水を C・H・O の収支から**厳密に解く**（`pasteur_split`）。フーゼル油は温度で増える。発熱は 23.5 kcal/mol。糖化後のジアスターゼが残るとデキストリンも発酵中に糖化される。
  5. `ferment_acetic`：酢づくり菌 2 株と方式 2 種（樽・塔）。タール、エタノール 10〜14 %、酸の限界で止まる。塔は損失約 6 %（アセトアルデヒドとして逃げる）、樽は約 2 %。空気の酸素は `fed_reagent_elements` に記録。
  6. `strip_beer`：発酵もろみの 1 段の蒸留（Rayleigh の式を ORG1c の実測の気液平衡で積分）。留出液は `material.ethanol_water_mixture`（エタノールと水だけ）で、**そのまま ORG1c の `binary::distill` に渡せる**（テストで確認）。グリセリン・フーゼル油・菌体などは蒸留かすに残る。メタノールやアセトアルデヒドが入ったもろみは断る。
- **注意して見る点**：`pour_onto` は液体どうしを混ぜられる（木精を発酵もろみに注ぐ事故が起こせる）。固体は混ぜられない。
- **分析 (`view`)**：旋光計（Clerget の酸転化つき）、Fehling 滴定、Barfoed、ヨウ素（重合度で青・紫・赤褐・無色）、比重と Balling、総酸・揮発酸（N/10 水酸化ナトリウム）、鉱酸（バリウム）、メタノールの色と屈折計。どれも真の組成から数値か判定を出し、組成そのものは開示しない。溶液の体積は部分比容から求める。

## 実験台と研究ノート

- `chemifacta_lab::fermentation`：`standard_bench()`、`ferm_lab(seed)`、`Operation::*Ferm`（注ぐ・量る・搾る・麦芽糖化・酸糖化・アルコール発酵・酢酸発酵・蒸留・分析・観察の 10 種）、校正済み計測器 8 種、`Unit::Degree` を追加。外から入れた水・酸・白亜・空気は `Warning::Ferm` に隔離し、`player_view()` で秘匿、元素保存と決定論的な `Lab::replay()` に対応。拒否は `LabError::Invalid("ferm:<コード>")`。
- `chemifacta_research`：`PlayerOperation` に同じ 10 種を追加、`operation_facts`、計測量（旋光度・糖度・屈折計示度・発熱ほか）、観察の文脈（試験名と判定）、`PANELS` に `"fermentation"`（20 → 21）、`QuantityUnit::Degree`。
- **Q2 の「仮説と測定」**：中核は菌株の性質を `Strain` / `AceticStrain` の設定として持つだけで、仮説の記録（ノートの UI）は FERM1-3 とする。測定側は実験台の読み（収率・温度・発熱・酸）で足りる。

## 実装して確かめたこと

- 中核 15 件（台帳と表の一致、作物の組成、Pasteur の収支とフーゼル油の温度依存、搾汁、麦芽・酸糖化、アルコール限界、温度の限界、酢の損失・限界・タール、ORG1c への引き渡し、各分析、決定論）、実験台 2 件（元素保存・秘匿・再生）、研究 2 件（パネルの受付・来歴）。
- 旧セーブ：基底コミット（f744631）で作った POLY1d の実験記録（`Lab::record()` と状態）を、現在のビルドで `Lab::replay()` し、台帳の内容ハッシュだけを置き換えて状態・記録がバイト単位で一致することを確かめた（一時の worktree は削除済み）。惑星・経済側の保存形式は変えていない。新しい物質・材料・単位の追加だけで既存のロットの形式は変えていない（`lots_saved_before_polymers_keep_their_bytes` が通る）。

## 簡略化・未実装

- 酸糖化は塩酸経路を持たない（硫酸と白亜だけ）。菌体は CHO だけで窒素は追わない。フーゼル油は蒸留かすに残り、後段の分離はしない。糖の分解物は一つの未同定成分にまとめる。
- FERM1-2：工場（アルコール蒸留所・酢の醸造所・デンプン糖所）、市場、立地比較、エタノールの火災とメタノール混入の事故、旧セーブ互換の確認。
- FERM1-3：Godot の画面と `ja.csv`。**画面の文言はすべて TODO**（`docs/process/FERM1.md` 第 5 節）。実験台が返す次のコードに文言が要る。
  - 外観：`cereal_grain`、`malted_cereal_grain`、`fresh_root`、`fresh_tuber`、`sweet_juice`、`pressed_pulp`、`pale_mash`、`cloudy_beer`、`clear_sour_liquid`、`dark_stillage`、`white_sludge`、`clear_spirit`、`gas`、`wood_spirit`、`dark_wood_vinegar`。
  - 判定：`no_reduction`、`barfoed_quick_red`、`barfoed_slow_red`、`barfoed_none`、`iodine_blue`、`iodine_violet`、`iodine_red_brown`、`iodine_colourless`、`barium_precipitate`、`barium_clear`、`methanol_red`、`methanol_reddish_violet`、`methanol_violet`。
  - 拒否：`charge_out_of_range`、`water_out_of_range`、`temperature_out_of_range`、`hours_out_of_range`、`insufficient_material`、`wrong_material`、`container`、`missing`、`pour`、`too_thick`、`too_dry`、`methanol_present`、`no_alcohol`、`too_strong`、`not_a_solution`、`dilution`、`titre_out_of_range`、`balance`、`no_enrichment`、`instrument`。
