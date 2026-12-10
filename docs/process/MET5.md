# MET5 — スズと水銀：出典、値の案、決めること、段階

調査日：2026-12-08。基準：main の d3078bd（`git merge main` 済み）。方針：`docs/design/met5-tin-mercury.md`。画面の文言は作らない（鍵の一覧は実装の後に末尾へ足す）。

区分：**[史料]**（頁画像で読んだ）／**[史料・OCR]**（OCR の文字だけ）／**[推算]**／**[暫定]**／**[簡略化]**／**[未確認]**。

## 0. 結論（先に）

1. **スズの還元と水銀の凝縮は、USGS B2131 の行で計算できる。** 錫石・スズ（結晶と液体、–1800 K）・水銀（液体と理想気体、–1800 K）の高温の行がある。水銀の蒸気圧は液体と気体の行から出る（298 K で 0.26 Pa）ので、**凝縮器の温度で逃げる水銀が決まる**。
2. **辰砂は 298 K の値だけ**（比熱の行がない）。原料は 298 K で入り、生成物（水銀の蒸気・SO₂・窒素）の熱は表から出るので、エネルギー収支は閉じる。**黄砒鉄鉱は生成熱がない**ので、ヒ素の焙焼の熱は入れられない [簡略化]。
3. **地質の筋**：地域 2（港）の海岸のモナザイト砂は後背地の花崗岩を意味するので、錫石の鉱脈をそこに置ける。地域 4（火山原）には温泉と自然硫黄があり、辰砂の産状（浅い熱水の鉱脈）に合う。どちらも鉱床の列の最後に専用の乱数で足し、FIX6 の「離して置く」規則を使う。
4. スズ（Tooke 1782–94）・水銀（Humboldt の 1777 年の王令の値）は基準年代の史料がある。ブリキは McCulloch 1834 年のスズとの比。

## 1. 出典

| 記号 | 資料 | 読んだ所 | 確認 |
|---|---|---|---|
| B | Robie & Hemingway, USGS Bulletin 2131（1995）。台帳と同じ SHA-256 | 水銀 p.90、スズ p.109、錫石 p.219、辰砂・黒色辰砂・黄砒鉄鉱（298 K の表） | PDF の文字層（OCR）。内部の整合で確かめる |
| L | H. Louis, *The Metallurgy of Tin*（1911）`metallurgyoftin00louiuoft` | コーンウォールの反射炉（pp.87–101、Pryce の 18 世紀の記述を含む）、Pulo Brani の物質収支（pp.122–127）、硬頭（pp.6–8）、ブリキ（pp.132–134） | **[史料・OCR]**（公有） |
| S | C. Schnabel（H. Louis 訳）, *Handbook of Metallurgy* II（1898）`handbookofmetall02schnuoft` | 水銀の抽出（pp.259–276）、朱の製造（pp.344–346） | **[史料・OCR]**（公有） |
| W | R. Watson, *Chemical Essays* IV（1786）`chemicalessays04watsuoft` | ブリキのスズの量 p.201（**頁画像**）、銅とスズの合金 | 公有 |
| P | S. Parkes, *Chemical Essays* II（1823）`chemicalessayspr02park` | ブリキの工程（酸洗い・獣脂・スズ鍋、pp.554–570） | **[史料・OCR]** |
| T | Tooke, *History of Prices* II | p.418 英国の棒スズ（**頁画像**） | 公有 |
| Hu | Humboldt（Black 訳）, *Political Essay on the Kingdom of New Spain* III（1811）`10912704bsb` | p.283 水銀の値段（1777 年の王令） | **[史料・OCR]** |
| M | McCulloch, *Dictionary of Commerce*（1835） | pp.1159–1160 スズの産出・輸出・1834 年 3 月のロンドンの値段、p.800 水銀の国内消費（すべて**頁画像**） | 公有 |

## 2. 値の案

### 2.1 スズ
| 値 | 案 | 区分 |
|---|---|---|
| 焙焼（鉱脈の精鉱だけ） | FeAsS → Fe₂O₃＋As₂O₃（煙）＋SO₂。受け付ける範囲 873–1073 K。ヒ素の 90 % が煙へ | 量論／範囲と割合は [暫定] |
| 反射炉の温度 | 「鋳鉄の融点ほど」。受け付ける範囲 1423–1673 K、外は断る | [史料・OCR] L p.95／範囲は [暫定] |
| 装入 | 鉱石に無煙炭 15–20 %。炭が足りなければ錫石が滓に残る。多すぎれば鉄が余分に還元される | [史料・OCR] L p.94／鉄の増え方は [簡略化] |
| 鉱石の製錬 | スズの 83 % が粗スズ（Sn 99.5 %）、17 % が富滓（Sn 20–40 %） | [史料・OCR] L pp.123–125 |
| 滓の製錬 | 富滓＋屑鉄（生産スズの 4.7 %）＋石灰＋炭 → 粗い金属（Sn 95.5 %、残りは鉄）。捨てる滓の Sn 約 5 %、全体の損失はスズの約 2 % | [史料・OCR] L pp.123–125 |
| 溶離とポーリング | 地金 100 → 精錬スズ 96.5＋滓 4.5–5（Sn 65 %、Fe 11.5 %）。滓は炉へ戻す。精錬スズの鉄 0.14 % | [史料・OCR] L pp.126–127 |
| 燃料と人 | 石炭は鉱石 1 t に約 1 t（Penzance、4 炉を 16 人、2 t 装入を 1 日 4 回） | [史料・OCR] L p.96 |
| 反応の熱・昇温 | B の行 | [B] |
| 青銅 | 銅を融かしてからスズを加える。1,357.8 K 以上、Sn 0–35 %（外は断る）。燃える損失はスズの 1 % | [B]／[暫定] |
| 青銅の区分 | 組成で鍵を返す：砲金（Sn 約 9–11 %、W）・鐘青銅（約 20 %、W）・鏡青銅（約 33 %） | [史料・OCR]／境は [暫定]。強さの数値は出さない |
| ブリキのスズの量 | スズ 1 lb が表面 28⅓ 平方フィート → 片面 172 g/m²。13¾×10 インチ 225 枚（112 lb の箱）でスズ約 6.9 kg（質量の約 14 %） | [史料] W p.201／箱は M p.1159 |
| ブリキの浴 | 酸洗いした黒板を獣脂の下のスズ鍋へ。513–603 K（融点 505 K より上、油が燃えない範囲） | [史料・OCR] P／範囲は [暫定] |

### 2.2 水銀と朱
| 値 | 案 | 区分 |
|---|---|---|
| 焙焼 | HgS＋O₂＝Hg(g)＋SO₂。空気が足りなければ辰砂が残る。受け付ける範囲 773–1073 K | 量論／[B]／範囲は [暫定] |
| 凝縮器 | 逃げる水銀＝その温度の蒸気圧の分（B から計算）。273–473 K、外は断る | [B] |
| 水銀の損失（蒸気以外） | 焼き滓に 1 %、炉と凝縮器の壁・漏れ 5 %、煤（stupp）に 10 % が入りそのうち 80 % を回収 | 全体で良い操業 6–8 %、アルマデンの古い炉 4.4–25 % [史料・OCR] S pp.263, 272。内訳は [暫定] |
| 石炭 | 鉱石 1 t に 62 kg（アルマデン：14.5 t に石炭 18 cwt） | [史料・OCR] S p.272 |
| 実験台の石灰レトルト | 4HgS＋4CaO＝4Hg＋3CaS＋CaSO₄（密閉）。辰砂の水銀の定量に使う | [史料・OCR] S p.260（式の OCR の係数は量論で直す） |
| 朱（乾式） | 水銀 84：硫黄 16（硫黄が余る）を練って黒い硫化水銀 → 熱して昇華させ赤い朱。余りの硫黄は燃えて SO₂ | [史料・OCR] S pp.344–346。黒・赤の熱は [B] |

### 2.3 市場（基準年代：1782–94 年の英国、£1＝800 銀）
| 品 | P₀ | D₀（kg/人・年） | 区分 |
|---|---|---|---|
| スズ | **66.7 銀/kg**（棒スズ 1782–94 の中央値 84s8d/cwt） | 0.15（1826–31 年の英国の貨幣検印から輸出を引いた平均 2.5 kt ÷ 1,630 万人） | P は [史料] T／D は [推算] M |
| 水銀 | 質問 6 | 0.0054（1831 年の国内消費 192,310 lb） | D は [推算] M |
| 朱 | ECON4 の原価の式 | 0.001 | [推算]／[暫定] |
| ブリキ | 66.7×（38/77.5）＝**32.7 銀/kg**（1834 年 3 月：IC の箱 £1 18s、棒スズ £3 17s 6d/cwt） | 0.3 | P は [推算] M／D は [暫定] |
| 青銅 | 地金の原価（銅 64.6・スズ 66.7）に鋳造の手間 | 0.1 | [推算]／D は [暫定] |

## 3. 決めること（案 A・B）

1. **錫石の鉱床**
   - **A（推奨）**：地域 2（港）の砂岩（花崗岩のまわりの変成した地層とみなす [簡略化]）に鉱脈を 1 つ。SnO₂ 1.5–4 %、黄砒鉄鉱 2 %、赤鉄鉱 3 %、石英、0.5–2 Mt [暫定]。砂錫（きれいな精鉱）は実験台の試料だけ。
   - B：鉱脈に加えて、沖積地の砂鉱も足す。
2. **辰砂の鉱床**
   - **A（推奨）**：地域 4（火山原、温泉）の火山岩に 1 つ。HgS 2–9 %、黄鉄鉱 2 %、石英、0.1–0.5 Mt [暫定]。
   - B：地域 6（乾燥高原）の火山岩。
3. **錫鉱の選鉱**
   - **A（推奨）**：錫の製錬所の中で、搗き砕いて水で選ぶ。錫石の回収 70 %、精鉱 SnO₂ 80 %（L の Cornwall の 62–65 % Sn）、尾鉱は陸へ。回収率は [暫定]。
   - B：鉱床の品位を精鉱なみにして選鉱を省く。
4. **ヒ素**
   - **A（推奨）**：黄砒鉄鉱を持つ。焙焼でヒ素は As₂O₃ の煙になり大気の記録と警告へ。焙焼せずに製錬すると粗スズと硬頭に入る。焙焼の熱には入れない（生成熱がない）[簡略化]。
   - B：ヒ素を扱わない。
5. **銀のアマルガム法（パティオ法）**
   - **A（推奨）**：今回はやらない。角銀・自然銀の鉱床がなく、反応（塩・マジストラル・水銀）の平衡と速度のデータもないので、銀鉱石を足す段階でまとめる。
   - B：実験台だけの経験モデルを今回足す。
6. **水銀の値段**
   - **A（推奨）**：**157 銀/kg**。1777 年の王令でアルマデンの水銀をメキシコの鉱山に 100 ポンド（46.0 kg）41 ペソ 2 レアルで渡した値を、ペソの純銀 24.4 g で銀に直す [推算]。王室の独占の値で、英国の相場ではない。
   - B：1850 年代以後のロンドン相場とスズの比で出す。
7. **朱**
   - **A（推奨）**：実験台に加え、水銀の製錬所の設定「水銀のうち朱にする割合」（0 が既定）と市場。硫黄は倉庫の自家分を先に使い、足りなければ商人から買う。
   - B：実験台だけ。
8. **青銅とブリキの工場**
   - **A（推奨）**：「青銅の鋳造所」と「ブリキの工場」を別の工場の種類にする（スズと銅は地域間で運べるので立地を選べる）。銅は倉庫の分を先に使い、足りなければ商人から買う。ブリキの黒板（鉄の薄板）と獣脂・硫酸は商人から買う（圧延の鉄の品がまだない）。
   - B：錫の製錬所の設定にする。
9. **しろめ（スズと鉛の合金）**
   - **A（推奨）**：今回はやらない（方針の「やること」は青銅とブリキ）。
   - B：青銅の鋳造所の合金の種類として足す。

## 4. 段階

| 段階 | 内容 |
|---|---|
| MET5a-1 | スズの中核と実験台：台帳、焙焼、反射炉の製錬と滓の製錬、溶離とポーリング、青銅、ブリキ、スズの定量 |
| MET5b-1 | 水銀の中核と実験台：焙焼と凝縮、石灰のレトルト（定量）、朱 |
| MET5a-2 | 錫石の鉱床、錫の製錬所（選鉱・焙焼・製錬・精錬）、青銅の鋳造所、ブリキの工場、市場、排出の記録 |
| MET5b-2 | 辰砂の鉱床、水銀の製錬所（朱の設定）、市場、水銀の排出の記録 |

確かめること（各段階）：元素・質量・エネルギーの保存、範囲の外は断る、決定論、古いセーブと実験の記録のバイト一致、種 8141 のほかの鉱床の位置が変わらないこと。

## 5. 危険の警告（鍵を作る）

水銀の蒸気（神経を冒す）、ヒ素を含む煙、SO₂、一酸化炭素。水銀の排出は環境の記録（大気・陸）に送る。

## 6. 実装の記録（MET5a-1・b-1・a-2・b-2）

コーディネーターの答えは 1〜9 すべて A（`docs/design/met5-tin-mercury.md` の末尾）。

### 6.1 中核と実験台
- 台帳 `data/ledger/met5.toml`、値 `data/metallurgy/tin.toml`・`mercury.toml`、中核 `chemifacta_core::metallurgy::{tin, mercury}`。
- 実験台は `chemifacta_lab::tin::tin_lab` と `chemifacta_lab::mercury::mercury_lab` の新しい台。**冶金の画面の棚（既存の台の試薬）には足していない**。既存の台のデータを変えないので、古い実験の記録はそのまま読める。画面の段階で棚に足す。
- **案から変えたこと**：凝縮器の受け付ける下限は 273 K ではなく **298.15 K**。USGS B2131 の水銀の行が 298.15 K から始まるため（表の外は断る）。
- 錫石の行は 1500 K まで。それより高い炉温では、反応は計算するが熱量は出さない（`heat_j` が空）。黄砒鉄鉱は生成熱がないので、焙焼炉は昇温の熱だけを返す [簡略化]。

### 6.2 鉱床
- 錫石：地域 2（港）の**砂岩** [簡略化：地質の種類に花崗岩がないので、花崗岩のまわりの変成した地層とみなす。花崗岩を足すときに見直す]。SnO₂ 1.5–4 %、黄砒鉄鉱 2 %、赤鉄鉱 3 %、0.5–2 Mt [暫定]。
- 辰砂：地域 4（火山原）の火山岩。HgS 2–9 %、黄鉄鉱 2 %、0.1–0.5 Mt [暫定]。
- どちらも地域の鉱床の末尾に、専用の乱数の流れで足し、ほかの鉱床から離して置く。ほかの鉱床は変わらない。

### 6.3 工場
| 種類 | 1 日の中身 | 商人から買うもの |
|---|---|---|
| `tin_smelter_works` | 鉱山の鉱石を搗いて水で選ぶ（錫石の回収 70 %、精鉱 SnO₂ 80 %、尾鉱は陸）→ 焙焼（As₂O₃ と SO₂ は大気）→ 反射炉（前日のかすも入れる）→ 富滓の製錬 → 溶離とポーリング。最後の滓は陸 | くず鉄・石灰（道がなければ滓の製錬は鉄と石灰なし） |
| `bronze_foundry` | 倉庫のスズと精製銅をるつぼで融かして砲金（Sn 10 %）。燃えたスズはかすの品目へ戻る | 足りない銅 |
| `tinplate_works` | 黒い鉄板を酸で洗い、スズの浴に浸ける。廃酸は川、水素は大気 | 黒い鉄板・硫酸・獣脂 |
| `mercury_works` | 鉱石を焙焼して凝縮。蒸気は大気、壁と煤の損失は陸、SO₂ は煙突。設定の割合（既定 0）の水銀を朱にする | 足りない硫黄（倉庫の自家硫黄が先） |

- 人員・建設費・商人の値段などの数値は `data/economy/works.toml`、市場は `data/economy/met5-markets.toml`、値段の出典は `data/economy/price-eras.toml`。
- **新しく決めた暫定値**（出典なし）：製錬所の 1 人あたり鉱石 1 t/日（搗きと水選が大半）、鋳造所 0.1 t、ブリキ 0.05 t、水銀 2 t。建設費は 3 万〜9 万銀/(t/日)。黒い鉄板 19.2 銀/kg（銑鉄の 3 倍）。くず鉄は銑鉄の値段。ブリキの酸 0.03・水 0.3・獣脂 0.03・石炭 0.5 kg/kg。鋳造の石炭 0.5 kg/kg と手間 1 銀/kg。朱の石炭 1 kg/kg と手間 5 銀/kg。滓の炉の石灰 0.1・石炭 0.2 kg/kg。
- 市場の値段：スズ 66.7、砲金 65.98（原価の式）、ブリキ 32.7、水銀 157（**王室の独占価格**。台帳の注に記録）、朱 142.33（原価の式）銀/kg。
- 地域間で運べる品目にスズと水銀を足した。

## 7. 画面の段階に渡す鍵の一覧

画面は作っていない。次の鍵と接続口を使う。

### 7.1 実験台
- 操作：`CalcineTinOre`、`SmeltTin`、`SmeltTinSlag`、`RefineTin`、`CastBronze`、`DipTinplate`、`AssayTin`、`CalculateTinFraction`、`RoastCinnabar`、`AssayMercury`、`CalculateMercuryFraction`、`GrindEthiops`、`SublimeVermilion`
- スズの試料と器具：`tin-stream`、`tin-lode`、`tin-charcoal`、`tin-scrap-iron`、`tin-lime`、`tin-copper`、`tin-black-plate`、`tin-pickle`、`tin-balance`
- スズの生成物：`tin-roasted`、`tin-crude`、`tin-slag`、`tin-rough`、`tin-waste-slag`、`tin-refined`、`tin-dross`、`tin-bronze`、`tin-skimmings`、`tin-plate`、`tin-pickle-spent`
- 水銀の試料と器具：`mercury-ore-rich`、`mercury-ore-poor`、`mercury-quicksilver-stock`、`mercury-sulfur`、`mercury-balance`
- 水銀の生成物：`mercury-quicksilver`、`mercury-soot`、`mercury-burnt-ore`、`mercury-ethiops`、`mercury-vermilion`、`mercury-distilled`、`mercury-retort-residue`
- 危険の警告（`PlayerNotice`）：**新規** `ArsenicFumeHazard`、`MercuryVapourHazard`（`research_notebook.gd` にまだ対応がない）。既存の `SulfurDioxideHazard`・`CarbonMonoxideHazard` も出る
- 青銅の区分：`bronze.gunmetal`、`bronze.bell_metal`、`bronze.speculum`、`bronze.other`
- 測定量・分析：`tin_fraction`、`mercury_fraction`、`met-tin-analysis`、`met-mercury-analysis`

### 7.2 世界と工場
- 鉱物と資源：`cassiterite`、`cinnabar`、`tin_ore`、`mercury_ore`
- 工場の種類：`tin_smelter_works`、`bronze_foundry`、`tinplate_works`、`mercury_works`（`works_panel.gd` の KINDS・地図の印・建てる画面には入れていない）
- 1 日の記録：`tin_smelter`、`bronze_foundry`、`tinplate`、`mercury`（欄は `regional/works/tin_works.rs`・`mercury_works.rs` の `*Record` と同じ名前）
- 朱の割合：`set_mercury_works_in(world, region, works_id, vermilion_share)`（0〜1）
- 倉庫の品目：`tin`、`tin_dross`、`bronze`、`tinplate`、`mercury`、`vermilion`
- 市場：品目コード `tin`、`bronze`、`tinplate`、`mercury`、`vermilion`、読み出し `<コード>_market`
- 断りの鍵：`no_tin`、`no_bronze`、`no_tinplate`、`no_mercury`、`no_vermilion`、`invalid_mercury_works`
- 止まった理由：**新規** `no_tin`。ほかは既存の `no_ore`、`no_fuel`、`operating_funds`、`no_reagent_road`（鋳造所の銅・ブリキの黒い鉄板などが運べない）、`no_sulfur_road`
- 帳簿の原文：「くず鉄と石灰」「銅」「黒い鉄板と酸と獣脂」（硫黄は既存の「硫黄」）

### 7.3 仮の文（TODO。文を決めてほしいもの）
`planet.resource.tin_ore`、`planet.resource.mercury_ore`、`RUST_WORLD_MINERAL_CASSITERITE`、`RUST_WORLD_MINERAL_CINNABAR`、`works.item.tin`、`works.item.tin_dross`、`works.item.bronze`、`works.item.tinplate`、`works.item.mercury`、`works.item.vermilion`、`saved_text.ledger.scrap_and_lime`、`saved_text.ledger.copper`、`saved_text.ledger.tinplate_materials`

帳簿の原文（上の 3 つの日本語）はセーブに残る値なので、画面で工場を建てられるようにする前に確定してほしい。止まった理由と断りの鍵の文は、画面の段階で足す。

## 8. 確かめたこと（2026-12-10、再開した Worker）

前の Worker の変更をコミットして main（17dd7c7a、FIX7 まで）を取り込んだ。衝突は 3 か所（`SHIPPABLE_WORKS_ITEMS` の個数、`works::ITEMS`、`works_panel.gd` の `ITEM_KEYS`）で、両方の追加を残して個数を 58・125 に直した。

| 確かめ | 結果 |
|---|---|
| `cargo check --workspace --all-targets`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check` | 通った |
| `python3 tools/check-ui-text.py` | 通った（未登録の日本語リテラル 0） |
| core `met5_tin`・`met5_mercury`（16 件）、lab `met5_tin_mercury`（3 件）、economy `met5_works`（5 件）、planet `met5_deposits`（3 件） | 通った |
| 古い鉱床の位置 | 基準（d3078bd8）と今で、種 8141・0x4348454d・7・12345・u64::MAX の全地域の鉱床の記録を比べ、錫石と辰砂の行を除いて**同一**。種 8141 は試験に固定（`the_older_deposits_of_the_default_seed_stay_where_they_were`、24 件のハッシュ） |
| 古いセーブ | 基準の版で作った（亜鉛の製錬所つき、5 日目）セーブ a を今の版で読み込み、再保存して同じ、30 日進めて基準の版の 35 日目のセーブ b と**バイト一致**（台帳の内容のハッシュだけ置き換え。基準 `fnv1a64:f782e0ed1289caad`、今 `fnv1a64:24cba353fc03f0c7`） |
| 古い実験の記録 | 基準の版の亜鉛の台の記録（焙焼と蒸留）を今の版で再生して、記録のバイトも最後の状態も一致 |

**試験の直し**（前の Worker の試験の誤り）：
- `the_older_deposits_do_not_depend_on_the_new_ones` は、台の資源の一覧から錫・水銀を外しても鉱床の生成規則は外れず、比べる相手が正しくなかった。基準の版の記録のハッシュとの比較に置き換えた。
- `the_dug_ore_is_what_the_cores_take` は、全成分を測る「試料分析」の報告を入れて分析済みの鉱石の品にする形に直した（`fully_surveyed_knowledge` は主成分だけ）。

触ったクレートの試験（world 53 件、economy 49＋312 件、research 3＋158 件、lab の metallurgy 5 件）と Godot の w3（647 件）も通った。`cargo test --workspace` と `tools/test-rust.sh` 全体は決まりにより流していない（コーディネーターがまとめて行う）。
