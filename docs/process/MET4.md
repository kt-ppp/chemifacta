# MET4 — 亜鉛の製錬と Parkes 法：出典、値の案、決めること、段階

調査日：2026-12-08。基準：main の e9f6c78（`git merge main` 済み）。方針：`docs/design/met3-lead-silver.md` 末尾「MET4」。つながる既存：MET3a（鉛）、MET3b（灰吹き・Pattinson・銀の精錬所）。画面の文言は作らない（鍵の一覧は実装の後に末尾へ足す）。

区分：**[史料]**（頁画像で読んだ）／**[史料・OCR]**（OCR の文字だけ）／**[推算]**／**[暫定]**／**[簡略化]**／**[未確認]**。

## 0. 結論（先に）

1. **亜鉛の還元は、USGS B2131 の範囲の中で平衡を計算できる。** ZnO＋C＝Zn(g)＋CO と C＋CO₂＝2CO から、気体の全圧が 1 bar になるのは約 1,180 K。レトルトの温度がこれより低ければ亜鉛は出てこない（失敗の原因が観測できる）。凝縮器の温度は亜鉛の蒸気圧で効く（高すぎれば蒸気が逃げ、融点 692.7 K より低ければ青い粉になる）。
2. **既存の方鉛鉱の鉱床には閃亜鉛鉱の随伴がない**（Ag₂S と脈石だけ）ので、鉱床を 1 つ足す（質問 1）。
3. **Parkes は史料の数値がそろう**：融けた鉛は亜鉛を約 0.7 % 溶かし込み、それを超えた亜鉛が銀を集める（Hofman p.528、頁画像）。必要な亜鉛の表（p.529、頁画像）、地殻の蒸留の物質収支（p.578 Table 142、頁画像）、脱亜鉛の浮き滓（p.553、OCR）。Pb–Zn–Ag の相平衡のデータはないので、**経験的な分配 [簡略化]** にする。
4. 亜鉛の値段は、McCulloch の 1834 年の値と鉛の値の比から出せる（質問 5）。

## 1. 出典

| 記号 | 資料 | 読んだ所 | 確認 |
|---|---|---|---|
| B | Robie & Hemingway, USGS Bulletin 2131（1995） | 亜鉛（結晶・液体・気体、298–1800 K）p.117、紅亜鉛鉱 ZnO（–1800 K）、菱亜鉛鉱 ZnCO₃（–1200 K）、閃亜鉛鉱（–1300 K、取込済み）、CO・CO₂・黒鉛（取込済み） | PDF の文字層（OCR）。内部の整合で確かめる |
| I | W. R. Ingalls, *The Metallurgy of Zinc and Cadmium*（1903）archive.org `metallurgyzinca00ingagoog` | 蒸留の原理（pp.198–205）、損失（ch. XII、pp.533–537）、焙焼の温度（p.47 頃）、青い粉 | **[史料・OCR]**（公有） |
| H | H. O. Hofman, *Metallurgy of Lead*（1918）`metallurgylead01hofmgoog` | Parkes §231–260：p.528・529・577・578 は**頁画像**、脱亜鉛 §250–251（pp.550–553）は OCR | 公有。数値だけを使う |
| M | McCulloch, *Dictionary of Commerce*（1835） | ZINC p.1269、鉛の値段の表 p.750（どちらも**頁画像**） | 公有 |

熱化学は B の範囲だけを使う。亜鉛の気体は、B の 1180.2 K の行（蒸発熱 115.3 kJ）から**理想単原子気体（Cp＝5R/2）**として 1180.2 K より下に下ろす [推算：理想気体の恒等式。経験式の外挿ではない]。下ろした 298.15 K の値（ΔfH 130.4 kJ/mol、S 160.9 J/(mol K)）は公有の NBS の値（130.7、160.98）と 0.3 kJ・0.1 J/K 以内で合う。

## 2. 値の案

### 2.1 焙焼（閃亜鉛鉱）と煅焼（菱亜鉛鉱）
| 値 | 案 | 区分 |
|---|---|---|
| ZnS＋3/2 O₂＝ZnO＋SO₂、FeS₂ → Fe₂O₃ | 量論。熱は B の行から | [量論／B] |
| 焙焼の温度 | 約 900 ℃ が必要（I）。受け付ける範囲 1073–1273 K、外は断る | [史料・OCR]／範囲は [暫定] |
| 焼鉱に残る硫黄 | 良い焙焼でも約 1 %（質量）。空気が足りなければ ZnS が残る | [史料・OCR] I |
| 硫酸亜鉛 | 高温の ZnSO₄ の行がないので平衡を持たない。範囲の下限を上げて避ける | [簡略化] |
| 菱亜鉛鉱 ZnCO₃＝ZnO＋CO₂ | B の行から平衡圧。受け付ける範囲 673–1200 K | [B]／範囲は [暫定] |

### 2.2 レトルト蒸留（ベルギー式）
| 値 | 案 | 区分 |
|---|---|---|
| 還元が進む条件 | 平衡の全圧（Zn＋CO＋CO₂）≥ 1 bar | [B から計算] |
| ZnS は還元されず残る | 硫黄 1 で亜鉛約 2 が残渣に残る（I の経験則。量論 2.04 と同じ） | [史料・OCR] |
| 揮発し残る亜鉛 | 還元できる亜鉛の 6 %。残渣の亜鉛は 2–10 % | [史料・OCR] I p.533 を基に [暫定] |
| 壁への吸収・漏れ | 蒸気の 7 %（損失は全体で 10–25 %、揮発しない分と凝縮しない分がほぼ半々） | 同上 [暫定] |
| 凝縮器 | 液体で集める温度は 415–550 ℃（I）。蒸気圧の分は逃げる（B から計算）。融点より低ければ全部が青い粉 | [B]／[史料・OCR] |
| 青い粉 | 凝縮した亜鉛の 5–10 %（I p.525）。案は 7 %＋CO₂ による再酸化（B の平衡の CO₂ の分） | [史料・OCR]／7 % は [暫定] |
| ベルギー炉の操業（Engis） | 鉱石 1,300 kg（Zn 47–48 %）、還元炭 700 kg、加熱炭 2,000 kg、亜鉛 470–480 kg、損失 18 % | [史料・OCR] I p.535 |
| 熱 | 反応と昇温の熱は B から。炉の燃料は史料の比（鉱石 1 t に石炭 1.54 t） | [B]／[史料・OCR] |

### 2.3 Parkes 法
| 値 | 案 | 区分 |
|---|---|---|
| 鉛が溶かし込む亜鉛 | 0.7 %（0.6–0.8）。これを超えた分だけが銀を集める | [史料] H p.528 |
| 銀を取り切るのに要る亜鉛（鉛に対する %） | 粗鉛の Ag 28.09／111.56／148.16／245.00 oz/short ton（963／3,825／5,080／8,400 g/t）で 1.34／1.84／1.96／2.45 | [史料] H p.529 Table 127（Plattner） |
| 亜鉛が少ないとき | 0.7 % と必要量の間で、銀の除去を直線で内挿 | [簡略化] |
| 受け付ける銀の範囲 | 963–8,400 g/t（表の範囲）。外は断る | [史料の範囲] |
| 脱銀した鉛に残る銀 | 0.15 oz/ton（約 5 g/t） | [史料・OCR] H p.532 |
| 地殻に付く鉛 | 地殻の亜鉛 1 kg あたり鉛 2.8 kg（Table 142 の 4 例の平均 1.9–3.55） | [史料] H p.578 から [推算] |
| 地殻の蒸留の亜鉛の行き先 | 金属 79 %・青い粉 10 %・蒸留鉛 5 %・浮き滓 6 %（Table 142 の第 2 例。「普通は 80 %」） | [史料] H p.578 |
| 蒸留の温度・木炭 | 約 1,200 ℃、地殻に 1–3 % の木炭、6–8 h、地殻 1 t にコークス約 550 kg | [史料] H p.573（OCR）・p.578 |
| 脱亜鉛 | 脱銀した鉛の亜鉛を空気（蒸気）で酸化。浮き滓は鉛の約 5 %（鉛 90 %）、6–8 h | [史料・OCR] H p.553 |

### 2.4 市場
| 値 | 案 | 区分 |
|---|---|---|
| 亜鉛の値段 P₀ | 1834 年 4 月 £11 10s/ton ÷ 鉛 1829–32 年の平均 £13.94 ＝ 0.825。基準年代の鉛 15.7 × 0.825 ＝ **12.95 銀/kg**（はじめの案では 13.0 に丸めていた。価格の台帳の試験は積と一致することを求めるので 12.95 にした） | [推算] M |
| 需要 D₀ | 1831–32 年の国内向け 20,526・25,214 cwt（平均 1.16 kt）÷ 1,630 万人 ＝ **0.07 kg/人・年**（国内の製錬の分は含まない下限） | [推算] M |

## 3. 決めること（案 A・B）

1. **亜鉛の鉱石と鉱床**
   - **A（推奨）**：閃亜鉛鉱の鉱床を 1 つ、地域 3 の石灰岩の丘（方鉛鉱と同じ地質。ミシシッピ・バレー型の鉛亜鉛鉱の筋）に、鉱床の列の最後に足す（先例 ELEC4-4。既存の鉱床と古いセーブは変えない）。ZnS 50–70 %、黄鉄鉱少量、石英の脈石、0.5–1.5 Mt [暫定]。菱亜鉛鉱は実験台の試料だけ。
   - B：菱亜鉛鉱（カラミン）の鉱床も足す（焙焼の SO₂ が出ない選択肢）。
2. **レトルトの模型**
   - **A（推奨）**：進むかどうか・CO₂・凝縮器の蒸気圧・熱は B から計算し、損失（揮発し残り・壁と漏れ・青い粉）は史料の値。
   - B：史料の収率だけで決める。
3. **炉の型**
   - **A（推奨）**：ベルギー式の 1 つ（Engis の燃料と人の値）。シレジア式は後の段階。
   - B：ベルギー式とシレジア式を設定で選ぶ（燃料と損失が違う）。
4. **Parkes の模型**
   - **A（推奨）**：2.3 のとおり（0.7 % の飽和と Plattner の表、範囲の外は断る）。亜鉛の量はプレイヤーが決める。
   - B：亜鉛 2 %・銀の回収ほぼ 100 % の固定の収率。
5. **亜鉛の値段**
   - **A（推奨）**：13.0 銀/kg（鉛との比で基準年代に直す）。
   - B：1834 年の値を直に換算した 9.1 銀/kg。
6. **Parkes の工場**
   - **A（推奨）**：既存の「銀の精錬所」に脱銀の方法の設定（Pattinson／Parkes）を足す。既定は Pattinson で、古いセーブは変わらない。亜鉛は倉庫の自家の亜鉛を先に使い、なければ商人から市場の値段で買う。
   - B：「Parkes の精錬所」を別の工場にする。
7. **立地の比較「亜鉛」**
   - **A（推奨）**：今回は作らない（指示は工場まで）。画面の段階で足す。
   - B：今回、planet の比較も作る。

## 4. 段階

| 段階 | 内容 |
|---|---|
| MET4a-1 | 亜鉛の中核と実験台：台帳（亜鉛の気体・液体・菱亜鉛鉱の行と新しい材料）、焙焼・煅焼、レトルト蒸留、亜鉛の重量分析 |
| MET4b-1 | Parkes の中核と実験台：亜鉛の鍋、地殻の蒸留、亜鉛を含む蒸留鉛の灰吹き、脱亜鉛 |
| MET4a-2 | 閃亜鉛鉱の鉱床、亜鉛の製錬所（焙焼＋レトルト）、亜鉛の市場、SO₂・CO・亜鉛の粉じんの記録 |
| MET4b-2 | 銀の精錬所の Parkes の道 |

確かめること（各段階）：元素・質量・エネルギーの保存、範囲の外は断る、決定論、古いセーブと実験の記録のバイト一致。

## 5. 危険の警告（鍵を作る）
亜鉛の蒸気（金属熱）、一酸化炭素（レトルトの出口のガス）、鉛の蒸気・粉じん、SO₂。

## 6. 実装の記録（MET4a-1・b-1・a-2・b-2）

### 6.1 作ったもの
- **中核**：`metallurgy::zinc`（焙焼・煅焼・レトルト蒸留・亜鉛の重量分析）、`metallurgy::parkes`（鍋・地殻の蒸留・脱亜鉛）。灰吹き（`silver::cupel`・`silver_works::cupel_with_slime`）は金属亜鉛を含む鉛を受け、亜鉛が先に燃える。亜鉛を含まない入力の結果は変わらない。
- **台帳**：`data/ledger/met4.toml`（菱亜鉛鉱、亜鉛まわりの材料、USGS B2131 の行）。値は `data/metallurgy/zinc.toml`・`parkes.toml`。
- **実験台**：`chemifacta_lab::zinc`（操作 7 つ、危険の警告 4 つ）。研究ノート・再現性の確認に対応。
- **鉱床**：地域 3 に閃亜鉛鉱（番号 9、列の最後、専用の乱数の流れ）。既存の鉱床は変わらない。
- **亜鉛の製錬所**（`zinc_smelter_works`）：鉱山の鉱石 → 焙焼 → 前の日の青い粉と還元炭を混ぜて蒸留。亜鉛は倉庫へ、青い粉は次の装入へ。SO₂ とレトルトのガスの燃焼物は大気、蒸留滓と壁に吸われた亜鉛は陸、逃げた亜鉛の蒸気は酸化亜鉛の煙として大気に記録する。
- **亜鉛の市場**（`Ware::Zinc`）：`data/economy/zinc-market.toml`、出典と換算は `price-eras.toml` の `zinc` の行。亜鉛は地域間で運べる。
- **銀の精錬所の Parkes の道**：設定 `parkes.zinc_per_lead`（0 より大きく 4.5 % まで。なければ Pattinson で、保存の形は変わらない）。倉庫の亜鉛を先に使い、足りない分を商人から買う。地殻の蒸留はコークス、回収した亜鉛と青い粉は倉庫へ戻す。銀の量が表の外の粗鉛、コークスのない日は始めない。

### 6.2 工場の値

| 値 | 採用 | 区分 |
|---|---|---|
| 焙焼の石炭 | 原鉱の 22 %（Oberhausen の 20–23 %） | [史料・OCR] Ingalls 1903 |
| 還元炭・加熱の石炭 | 焙焼鉱 1 kg あたり 0.538・1.538 kg（Engis：鉱石 1,300 kg に 700 kg・2,000 kg） | [史料・OCR] |
| 製錬所の人 | 原鉱 0.4 t/人・日（Stolberg の焙焼と、レトルト 224 本の炉の 8 人から） | [推算] |
| 建設費 | 90,000 銀/(t/日) | [暫定] |
| Parkes の鍋の石炭 | 粗鉛 1 t に 65 kg（「以前は 130 lb/ton」） | [史料・OCR] Hofman §254 |
| 地殻の蒸留のコークス | 地殻 1 t に 550 kg | [史料] Hofman p.578 |
| Parkes の人 | 鉛 10 t/人・日 | [暫定] |

### 6.3 簡略化と限界
- 蒸留の熱の計算は、焙焼で残った ZnS の熱を含めない（印刷された行が 1,300 K まで）。工場の石炭は熱収支ではなく史料の比。
- 焙焼の粉じん、割れたレトルト、蒸留滓の再処理は扱わない。
- Parkes の鍋の平衡は扱わず、必要な亜鉛は Plattner の表（銀 963–8,400 g/t の外は断る）。
- 商人の亜鉛は市場の基準の値段（12.95 銀/kg）で買う。その日の都市の値段は読まず、購入で市場は動かない。
- 銀の立地の比較は Pattinson の道だけ。亜鉛の立地の比較は作っていない（決めること 7 の A）。

## 7. 画面の段階に渡す鍵の一覧

画面は作っていない。次の鍵と接続口を使う。

### 7.1 実験台（`chemifacta_lab::zinc::zinc_lab`）
- 操作：`RoastZincOre`、`DistilZinc`、`AssayZinc`、`CalculateZincFraction`、`ParkesDesilver`、`DistilZincCrust`、`DezincLead`
- 試料と器具：`zinc-blende`、`zinc-blende-poor`、`zinc-calamine`、`zinc-charcoal`、`zinc-spelter-stock`、`zinc-parkes-bullion`（銀 0.3 %）、`zinc-balance`
- 生成物：`zinc-roasted`、`zinc-spelter`、`zinc-blue-powder`、`zinc-retort-residue`、`zinc-parkes-zinc`、`zinc-parkes-crust`、`zinc-desilvered-lead`、`zinc-recovered`、`zinc-recovered-powder`、`zinc-retort-bullion`、`zinc-retort-dross`、`zinc-refined-lead`、`zinc-skimmings`
- 危険の警告（`PlayerNotice`）：`ZincVapourHazard`、`CarbonMonoxideHazard`、`LeadFumeHazard`、`SulfurDioxideHazard`
- 測定量・分析：`zinc_fraction`、`met-zinc-analysis`
- 材料の記録：`material.zinc_blende_ore`、`material.calamine_ore`、`material.roasted_zinc_ore`、`material.spelter`、`material.zinc_blue_powder`、`material.zinc_retort_residue`、`material.parkes_zinc_crust`、`material.desilvered_lead`、`material.parkes_retort_bullion`、`material.dezincing_skimmings`、`substance.smithsonite`

### 7.2 世界と工場
- 鉱物と資源：`sphalerite`、`zinc_ore`
- 工場の種類：`zinc_smelter_works`（`works_panel.gd` の KINDS には入れていない）
- 製錬所の 1 日：記録の `zinc_smelter`（`ore_kg`、`zinc_in_kg`、`roasted_kg`、`powder_charged_kg`、`spelter_kg`、`blue_powder_kg`、`residue_kg`、`residue_zinc_kg`、`so2_kg`、`co_kg`、`fume_kg`、`roasting_coal_kg`、`reducing_coal_kg`、`heating_coal_kg`、`recovery`）
- 倉庫の品目：`zinc`、`zinc_blue_powder`
- 市場：品目コード `zinc`、読み出し `zinc_market`、断りの鍵 `no_zinc`
- Parkes の切り替え：`set_silver_desilvering_in(world, region, works_id, parkes_zinc_per_lead)`（0 で Pattinson）。既存の `set_silver_refinery_in` は道の設定を保つ
- Parkes の 1 日：記録の `silver_refinery.parkes`（`zinc_own_kg`、`zinc_bought_kg`、`zinc_silver`、`zinc_per_lead`、`zinc_needed`、`silver_to_crust`、`crust_kg`、`zinc_recovered_kg`、`blue_powder_kg`、`coke_kg`）
- 止まった理由：`no_zinc`、`parkes_silver_range`、`no_coke`
- 帳簿の原文：「亜鉛」（`saved_text.gd` で `works.item.zinc` に対応）

### 7.3 仮の文（TODO。文を決めてほしいもの）
`planet.resource.zinc_ore`、`RUST_WORLD_MINERAL_SPHALERITE`、`works.item.zinc`、`works.item.zinc_blue_powder`、`works.silver.reason.no_zinc`、`works.silver.reason.parkes_silver_range`
