# POLY1d 再生セルロース・二硫化炭素と安全：出典調査と値の案（質問文書）

- 対象：`docs/design/pet1-petroleum-polymers.md` 末尾「POLY1d の方針」・決定 4・決定 5・決定 9
- 関連文書：[POLY1a.md](../core/POLY1a.md)、[POLY1c.md](POLY1c.md)、[POLY1c-1.md](../core/POLY1c-1.md)、[ACID2e.md](ACID2e.md)、[PET1a.md](PET1a.md)、[text-style.md](../design/text-style.md)
- 対象外（決定 4）：硝酸法の再生セルロース繊維は調べず・扱わない。

本書は、`POLY1d` 実装前の出典調査と、決めるべき仕様・値（案 A〔推奨〕・案 B）をコーディネーターへ質問するためにまとめた提案書である。

---

## 1. 出典の一覧（一次資料・利用条件確認済み）

すべて公的機関資料・米国特許・著作権保護期間満了（pre-1923、著者没後70年超を含む）の資料から取得した。

| 略号 | 出典（著者・年・題名・機関） | 利用条件の根拠（`permission`） | 確認した識別子・SHA-256・検査方法 |
|---|---|---|---|
| `WM20` | Witham, G.S. (1920), *Modern Pulp and Paper Making*, Chemical Catalog Co., New York | 1920年米国出版・パブリックドメイン | IA `cu31924004414318`, `_djvu.txt` sha256 `6df3e0a88bdc29b5300fd56d8748d2bf9248b78572a1d1fb778dd85ad1331d` |
| `USDA80` | Surface, H.E. (1914), *Effects of Varying Certain Cooking Conditions in Producing Soda Pulp from Aspen*, USDA Bulletin No. 80 | 米国連邦政府刊行物（17 U.S.C. § 105） | IA `effectsofvarying80surf`, PDF sha256 `5375df7c57ce6405adfcd2ed6b07e5bec9a8ef729edd09360fd22360364eb8ff`, `_djvu.txt` sha256 `48dacd781d84d979e67f4884da078237cff582d50aabc6b3977699d287759e44`; Table 10–11, 15, 16, 17 をページ画像で確認 |
| `USDA620` | Lunak, S.E. (1918), *Effect of Varying Certain Cooking Conditions in the Production of Sulphite Pulp from Spruce*, USDA Bulletin No. 620 | 米国連邦政府刊行物 | IA `effectofvaryingc620luna`, PDF sha256 `13a75ebdc680d1d27283b3c67a67536efbda30ed050c343120fc291387a12c5`, `_djvu.txt` sha256 `33fe693c5fdc27b4b73955d3fde2d231ffd73fe3f16d8e11b028a1c5697ff691`; pp. 8, 14–15, Plate I–II をページ画像で確認 |
| `TH12` | Thorpe, T.E. (ed., 1912), *A Dictionary of Applied Chemistry*, Vol. I (rev. ed.), Longmans, Green & Co.（Thorpe 1925没） | 1912年出版・パブリックドメイン（編者没後100年以上） | IA `dictionaryofappl01thorrich`, `_djvu.txt` sha256 `3dfd9fe219bd80eeba80480e14298b1b9b94321c2d19ada7f02022b6a259adbb`（Carbon disulphide pp. 673–682, Cellulose industries） |
| `TH13` | Thorpe, T.E. (ed., 1913), *A Dictionary of Applied Chemistry*, Vol. IV (rev. ed.), Longmans, Green & Co. | 1913年出版・パブリックドメイン | IA `dictionaryofappl04thorrich`, `_djvu.txt` sha256 `686516c57f8d56c39e455664b2dd1816abba72fe1f1ec9ffebcfdef520966a4a`（Silk, Artificial） |
| `RG21` | Rogers, A. (ed., 1921), *Industrial Chemistry: A Manual for the Student and Manufacturer* (3rd ed.), Van Nostrand | 1921年米国出版・パブリックドメイン | IA `industrialchemi00rogegoog`, `_djvu.txt` sha256 `31402d1fa36250b495e50975112977a7ff9bfc81f96f30cbcb0259db459543ea`（Carbon disulphide; Cellulose industries pp. 1054–1063） |
| `CB06` | Cross, C.F. & Bevan, E.J. (1906), *Researches on Cellulose II (1900–1905)*, Longmans, Green & Co.（Cross 1935没、Bevan 1921没） | 1906年出版・著者双方没後90年以上・パブリックドメイン | IA `cellresearcheson00crosrich`, `_djvu.txt` sha256 `7588cb0b1359fe59ab1cc95cb26525e2b38878a627301bd4cc45cdbc0bce4627` |
| `CB12` | Cross, C.F. & Bevan, E.J. (1912), *Researches on Cellulose III (1905–1910)*, Longmans, Green & Co. | 1912年出版・著者双方没後90年以上・パブリックドメイン | IA `cu31924031240447`, `_djvu.txt` sha256 `5de13fd46d6a81f37329d427c433b460069110737f6e76be021a4c069a5a6b17` |
| `BR04` | Bersch, J. / Brannt, W.T. tr. (1904), *Cellulose, Cellulose Products, and Artificial Rubber*, Henry Carey Baird（Bersch 1907没） | 1904年米国出版・パブリックドメイン | IA `cellulosecellulo00bersrich`, `_djvu.txt` sha256 `b25cbf324b994add2eb34bba8ec71adc4214aba2200a1439c13f548c5cefd2bf` |
| `PS20` | Posselt, E.A. (1920), *Fabric Analysis*, Textile Publishing Co.（Posselt 1921没） | 1920年米国出版・著者没後100年以上・パブリックドメイン | IA `fabricanalysisco00poss`, `_djvu.txt` sha256 `c264e5033bfd22b3d5c6dfb62ceddd5a144211c10b42feb66c3589313f19baca` |
| `US145` | Hinds, W.E. / Ewell, E.E. (1902), *Carbon Bisulphide as an Insecticide*, USDA Farmers' Bulletin No. 145 | 米国連邦政府刊行物 | IA `farmbul0145`, PDF sha256 `9a20bdb9bfd24c8da344110b1a98bf8a8bcdfaf96df95bc7f632e8dba2f4cff`, `_djvu.txt` sha256 `6adbc227c899734f5c3067ff3fb15f601c7b54e61d733762ad657359f89bcc15` |
| `BOM503` | Coward, H.F. & Jones, G.W. (1952), *Limits of Flammability of Gases and Vapors*, U.S. Bureau of Mines Bulletin 503 | 米国連邦政府刊行物 | IA `DTIC_AD0701575`, PDF sha256 `a68f5e2d3b2c21aa0d8e8b6fc6cff009ee053c87b5fca214c23b6729528c06aa`; pp. 29–30 (Table 9) をページ画像で確認 |
| `NIOSH77` | NIOSH (1977), *Criteria for a Recommended Standard: Occupational Exposure to Carbon Disulfide*, DHEW (NIOSH) Pub. No. 77-156 | 米国連邦政府刊行物 | CDC `cdc_19387_DS1.pdf`, sha256 `813cdd1863a37d19217f2cbbc84d98c1f9c66d674d95b12298d37bca5d459603`; Tables XIII-1, XIII-2 (pp. 184–185) をページ画像で確認 |
| `TC22` | U.S. Tariff Commission (1922), *Summary of Tariff Information, 1921*, Government Printing Office | 米国連邦政府刊行物 | IA `summaryoftariffi00unit`, `_djvu.txt` sha256 `ea31b1153338e4a66eac46638b4cab59f6d31334c836ec7aa483e15404bbc0e5`（Par. 1215 pp. 1040–1042, Par. 1610 wood pulp） |
| `CM29` | U.S. Bureau of the Census (1933), *Fifteenth Census of the United States: 1930, Manufactures: 1929, Vol. II* | 米国連邦政府刊行物 | `census.gov`: `ch06.pdf` sha256 `be1319556cd1ad5b241fed5d43013ae2a3e43d4cc300934767ee569e505edeb7`（Paper & Pulp pp. 543–553, Chemicals pp. 646–658）、`ch07.pdf` sha256 `85f63d158efc2d24a4ea92d3844746c760cf869ef8521957c3337ac10ff2b5ca`（Rayon pp. 729–730）; 各表をページ画像で確認 |
| `NBS361` | Hamm, H.A. & Cleveland, R.S. (1931), "Relation Between the Twist and Certain Properties of Rayon Yarns", *Bureau of Standards Journal of Research* Vol. 7 No. 4 (RP 361), pp. 617–620 | 米国連邦政府刊行物 | IA `relationbetweent74617hamm`, PDF sha256 `077af59a48d21882d59ceeb5e136f9c5a086369c78464ed298b9274db542e027`; pp. 617–620 をページ画像で確認 |
| `NBS821` | Mease, R.T. & Jessup, D.A. (1935), "Quantitative Analysis of Silk-Cotton-Rayon Mixtures", *Journal of Research of the NBS* Vol. 15 (RP 821) | 米国連邦政府刊行物 | IA `jresv15n2p189_A1b`, PDF sha256 `1a5d2a2fdcaa8ea3d4d4da4ef976e47f55a7049c538048ac280b52c4f6355687` |
| `USGS1330D` | Mussey, O.D. (1957), *Water Requirements of the Rayon- and Acetate-Fiber Industry*, USGS Water-Supply Paper 1330-D, pp. 141–179 | 米国連邦政府刊行物 | USGS `pubs.usgs.gov/wsp/1330d/report.pdf`, PDF sha256 `c526c4dce900bda5eb2a5ec0269c11a4fc74414b4cae97790d20b1bae36388cb` |
| `USP` | 米国特許公報群：<br>`US520770` (Cross, Bevan, Beadle 1894 ビスコース)、`US688364` / `US702117` (Taylor 1901/1902 CS2電気炉)、`US981368` / `US991267` / `US1548864` / `US1601289` (Brandenberger 1911–1926 連続セロハン・グリセリン浴)、`US1494841` (Hölken 1924)・`US1596086` (Elsaesser & Hartmann 1926)・`US1728565` (Hartmann 1929)・`US2322778` / `US2322801` (Furness 1943 銅アンモニア延伸紡糸・銅とアンモニアの回収)、`US2535044` (1950 高強力亜鉛紡糸浴) | 米国特許公報（権利期間満了・米国連邦政府公開文書） | PDF 各 sha256：`US520770` `7955585c...`、`US688364` `3a5b7bf0...`、`US702117` `08dfe456...`、`US981368` `958a661e...`（txt）、`US991267` `e8e9ba47...`、`US1548864` `e96fe231...`、`US1601289` `9b531f70...`、`US1494841` `6d70bce1...`、`US1596086` `2242c43d...`、`US1728565` `fbda04f2...`、`US2322778` `5879a13b...`、`US2322801` `50007967...`、`US2535044` `12a5676a...` |

---

## 2. 一次資料から確認した数値と反応

### 2.1 木材パルプ（亜硫酸法 vs ソーダ法）と溶解パルプ

1. **亜硫酸法（Sulfite process）** `[史料]`（`WM20`, `USDA620`, `USGS1330D`, `CM29`）：
   - **樹種**：主に針葉樹（トウヒ・ツガ・モミ等の低樹脂針葉樹。ゲーム内森林では地域 1, 3, 4, 6 の `wood_conifer` に対応。松類は樹脂が多く亜硫酸法に不向き `[史料]` `WM20`）。
   - **薬品と製液**：硫黄を燃焼して `SO2` を作り、石灰石塔または乳状石灰で吸収させて重亜硫酸カルシウム溶液（`Ca(HSO3)2`＋遊離 `SO2`）を得る。パルプ 1 short ton あたり **硫黄 232 lb**（116 kg/t）、**石灰石 300 lb**（150 kg/t）、**石炭 1,300–1,500 lb**（650–750 kg/t）`[史料]` `WM20 p. 3`。
   - **収率**：`USDA620` のトウヒ蒸解実験で精選未晒パルプ **43–47 %**（粗パルプ **49–53 %**、`WM20`）、晒粉（有効塩素 35–37 %）消費 **11–22 %**（通常 12–15 %）。
   - **レーヨン用溶解パルプへの精製** `[史料]` `USGS1330D pp. 145–146, 152`：製紙用亜硫酸パルプから低分子の β/γ-セルロースを除くため、**熱い希苛性ソーダで抽出・洗浄・多段漂白**して高 α-セルロース（〜88–92 % α）のシートに仕上げる。溶解パルプ工場の用水は約 **200,000 gal/ton（≒ 835 L/kg）** で、鉄（`Fe <= 0.05–0.25 ppm`）・マンガン（`Mn <= 0.03–0.05 ppm`）・硬度が極めて低い軟水を要する。

2. **ソーダ法（Soda process）** `[史料]`（`WM20`, `USDA80`, `CM29`）：
   - **樹種**：短繊維の広葉樹（ポプラ・アスペン・ブナ等。ゲーム内森林では地域 2, 5 の `wood_broadleaf` に対応）。
   - **条件と薬品**：苛性ソーダ溶液（5–10 % `NaOH`、苛性化率 88–95 %、`USDA80` Table 16–17）で約 110 psi（170 ℃前後）・5–10 時間蒸解。絶乾木に対し **NaOH 仕込み 20–25 %**。黒液を濃縮・焼成して **アルカリの 88–92 % を回収**（補充はソーダ灰 `Na2CO3` 10–12 % と生石灰 `CaO` 60 lb / 100 lb ソーダ灰、`WM20`）。
   - **収率**：`USDA80` Table 10–11・15 で精選未晒パルプ **46–55 %**（工業平均 40–48 %）、晒粉 **10–16 %**。

3. **価格・規模の史料値** `[史料]` `CM29 p. 553, p. 730`（`1 USD = 164.39 銀` で換算 `[推算]`）：
   - 1929年米国工場渡し単価：未晒亜硫酸パルプ `$48.50/ton`（**`8.8` 銀/kg**）、ソーダパルプ `$65.42/ton`（**`11.9` 銀/kg**）、晒亜硫酸パルプ（外販）`$84.18/ton`（**`15.3` 銀/kg**）、**レーヨン工場購入の溶解木材パルプ** `$112.02/ton`（**`20.3` 銀/kg**）、精製コットンリンター `$0.0956/lb`（**`34.6` 銀/kg**）。
   - パルプ工場労務（`CM29 p. 552`）：198工場で 24,729 賃金労働者、年間 4,937,235 ton → 約 **0.65 t/人・日** `[推算]`。

---

### 2.2 二硫化炭素（`CS2`）の製造と安全の性質

1. **製造法** `[史料]`（`TH12 pp. 673–678`, `RG21`, `NIOSH77`）：
   - 反応式：$\mathrm{C(s) + 2\,S(g) \rightarrow CS_2(g)}$（吸熱、赤熱温度〜800–900 ℃）。
   - **外熱レトルト法**（鋳鉄・耐火粘土の縦型レトルト、石炭焚き）：Gerard の 24時間運転実測（`TH12 p. 675`）で **硫黄 530 lb ＋ 木炭 242 lb → `CS2` 570 lb**（理論量：硫黄 480.1 lb、炭素 89.9 lb → **硫黄収率 90.6 %**、灰分や未反応損を含む **木炭歩留り 37.2 %**；`CS2` 1 kg あたり **硫黄 0.930 kg・木炭 0.425 kg**）。燃料の石炭消費量は `TH12` に直接記載がなく、同じ直火レトルト乾留との比較からの **推算・暫定** が必要。
   - **電気炉法**（Taylor 式連続電熱炉、`US688364`・`US702117`、`TH12 p. 677`, `RG21`）：電極間の炭・コークス抵抗発熱。Penn Yan 工場 660 kW で **14,000–25,000 lb / 24h** → **`1.40–2.49 kWh/kg CS2`** `[推算]`（水力発電の安価な地域に立地する利点がある）。

2. **安全上の物性と事故要因** `[史料]`（`TH12 pp. 679–682`, `US145 pp. 5–13`, `BOM503 pp. 29–30`, `NIOSH77 Table XIII-1`）：
   - **物理定数**：分子量 `76.14`、沸点 **`46.0–46.25 ℃`**（常温で極めて揮発しやすい）、液比重 **`1.26`（20 ℃）/ `1.29`（0 ℃）**（水より重く、水を張って蒸発を封じられる `[史料]` `US145`, `TH12`）、蒸気比重 **`2.63`（空気=1）**（床面に滞留して遠方の火源に達する）。
   - **着火・爆発**：閉鎖式引火点 **`-30 ℃`**、**自然発火点 `100 ℃`（`NIOSH77`; 文献により鉄面・蒸気管表面 `80–149 ℃`：`US145` 147.5 ℃、`TH12` 149 ℃、`NIOSH77` 80 ℃超の熱い蒸気管でも危険）**。空気中の爆発範囲 **`1.25–50.0 vol%`**（`BOM503` 上向き伝播 1.25–44.5 %、閉鎖管 1.06–50.0 %；`NIOSH77` 1.25–50 %）。最小着火エネルギーが極めて小さく、静電気・鉄製工具の火花・電球表面で着火する。
   - **毒性**：皮膚からも吸収される神経・心血管毒（頭痛・眩暈・記憶障害・末梢神経炎・精神症状・動脈硬化促進）。OSHA/ACGIH 許容濃度 **20 ppm**（1946–70s）、NIOSH 勧告 **1 ppm TWA / 10 ppm 上限**。
   - **保管**（`TH12 p. 678`, `US145`）：隔離された換気の良い別棟（あるいは水中タンク・鉄製ドラム）に保管し、裸火・高温蒸気管・火花発生機器を排する → **`ACID2e` の `IncidentRecord`・安全設備・法定離隔にそのまま適合**。

3. **市場規模・価格** `[史料]` `CM29 p. 655`（`1 USD = 164.39 銀`）：
   - 1925年：`39,874,700 lb`、`$1,935,594`（`$0.0485/lb` = **`17.6` 銀/kg**）
   - 1927年：`44,972,489 lb`、`$2,159,524`（`$0.0480/lb` = **`17.4` 銀/kg**）
   - 1929年：`71,009,798 lb`、`$2,859,584`（`$0.0403/lb` = **`14.6` 銀/kg**）

---

### 2.3 ビスコース法（レーヨン・セロハン）の反応・浴・収率

1. **化学反応と工程** `[史料]`（`US520770`, `CB06 pp. 94–98`, `RG21 pp. 1061–1062`, `USGS1330D pp. 147–148`, `US1548864`, `US2535044`）：
   - **浸漬（マーセル化）**：パルプを **17–18 wt% `NaOH`**（20 ℃前後・2–4時間）に浸し、過剰液（溶出した β/γ-セルロースを含む → 透析回収へ）を圧搾。粉砕したアルカリセルロース（クラム）を温度管理して**老成**（空気酸化による重合度 DP 調整）。
   - **硫化（キサントゲン化）**：クラム 10 lb に **`CS2` 1 lb**（絶乾セルロース基準で **約 33–40 %**、`USGS1330D`, `US520770`, `BR04`）を加え、密閉ドラムで 2–3時間反応させて橙色の **セルロースキサントゲン酸ナトリウム**（理論置換度 DS=1.0 に対し工業は **DS ≈ 0.5** の $\mathrm{C_{12}}$ キサントゲン酸塩 `CB06 p. 96`）を生成。
   - **溶解・熟成**：希 `NaOH` に溶かし（典型ドープ：**セルロース 〜7.5 %、総 `NaOH` 〜6.5 %**）、濾過・真空脱泡しながら温度管理下で**熟成**。熟成に伴い結合キサントゲン酸基が徐々に脱離し（`C6 → C12 → C24`、`CB06`）、塩析凝固点（塩価 / アルコール沈殿数）が下がって紡糸適性域に入る（過熟成すると自然凝固＝ゲル化）。
   - **紡糸浴・凝固再生**：
     - 初期特許：Stearn の硫酸アンモニウム浴（`TH13`）、Brandenberger 初期セロハン浴（飽和 `(NH4)2SO4` → 飽和 `NaCl` → 希鉱酸、`US981368`）、Müller 浴（`NaHSO4`＋`H2SO4`、後に `H2SO4`＋`Na2SO4`＋`ZnSO4`＋グルコース）。
     - 標準工業浴（`USGS1330D p. 147`）：**`H2SO4` 8–12 %、`Na2SO4` 13–20 %、`ZnSO4` 1 %**（高強力品では `ZnSO4` 3–15 %、`US2535044`）、グルコース 4–10 %、温浴（40–50 ℃）。再生時に `CS2` 一部回収＋`H2S` 発生、浴中で過剰 `NaOH` が `H2SO4` で中和され `Na2SO4`（芒硝）が増えて水分も増える → 蒸発・冷却晶析で **芒硝（`Na2SO4`）を抜き出し `H2SO4` を補充**する。
     - 中和量論 `[推算]`：セルロース 1 kg（`NaOH` 0.867 kg を含む標準ドープ）あたり 中和に **`H2SO4` 1.06 kg** を要し、**`Na2SO4` 1.54 kg** を生じる（硫酸塩浴の循環維持で一部消費・結晶排出）。
   - **後処理**：脱硫（熱希 **`Na2S` または希 `NaOH`**）、水洗、漂白（**次亜塩素酸ナトリウム / 晒粉**＋希酸）、レーヨンは油剤・石けん仕上げ乾燥、**セロハン**（`US1548864`）は **グリセリン浴**（比重 `1.009–1.012`、約 4–5 wt% 水溶液でフィルム中 10–15 % 含浸）を通して柔軟性を与え乾燥する。
   - **原料から製品の総歩留り** `[史料]` `CM29 p. 730`：1929年米国実績で溶解木材パルプ `48,294 short tons` ＋ コットンリンター `61,135,520 lb`（合計 `157.7M lb`）から糸 `116.6M lb`＋シート・屑 `$8.70M` を生産 → **セルロース原料 約 1.2–1.25 kg / kg 製品**（工程ロス・水分差込みで約 80–85 %、`[推算]`）。
   - **用水・排水** `[史料]` `USGS1330D pp. 141, 150–156`：レーヨンもセロハンも工場用水 **中央値 110 gal/lb（≒ 918 L/kg）**（うち軟水工程水 **32 gal/lb ≒ 267 L/kg**）。90 % 以上が河川水。排水は強酸性・強アルカリ性・硫化物 BOD が高く、石灰乳中和と沈殿処理を要する。

---

### 2.4 銅アンモニア法（Cuprammonium / Bemberg 法）

1. **化学・工程** `[史料]`（`TH13`, `RG21 p. 1061`, `USGS1330D p. 149`, `US1494841`, `US1596086`, `US1728565`, `US2322778`, `US2322801`）：
   - **溶解**：純セルロース（コットンリンターまたは精製溶解パルプ）をシュバイツァー試薬（`Cu(OH)2` と濃アンモニア水）に溶解する。`US1728565`（Hartmann 1929）では **セルロース 100 kg に純 `Cu(OH)2` 59 kg（`Cu` 換算 `38.4 kg`、`Cu:Cellulose = 1 : 2.6`）・アンモニア水 `300 L`**（塩基性硫酸銅＋苛性ソーダ法では `1 : 2.3`）。
   - **漏斗延伸紡糸（Thiele–Bemberg 法）**：紡糸口金から **脱気した水** を流す漏斗へ紡出し（ここで `NH3` の大部分と `Cu` の約 1/3 が抜け、断面積約 1/5,000 まで細く延伸される）、続いて **希硫酸浴**（残留 `NH3` → `(NH4)2SO4`、残留 `Cu` → `CuSO4`）または **希苛性ソーダ浴（`25–45 g/L NaOH`）**＋酸洗で完全凝固・脱銅する（硝酸繊維も二硫化炭素も使わない）。
   - **銅とアンモニアの回収**：高価な `Cu` と `NH3` を回収しないと採算が合わない（`US1728565`, `US2322778`, `US2322801`）。苛性・酸洗浄液から `Cu(OH)2`／塩基性硫酸銅を沈殿させ、煮沸により `NH3` ガスを蒸留回収して循環再使用する（工業回収率はプロセス工夫で高回収を目標とするが、回収率の明確な単一％値は今回閲覧の一次特許には「実質的に全量（`NH3`）・相当部分（`Cu`）」の定性記述のみ → 数値化時は `[暫定]`）。
   - **用水・排水** `[史料]` `USGS1330D pp. 151, 153`：用水量は **45–80 gal/lb（≒ 375–667 L/kg）**（ビスコースの約半分〜7割）、**排水の BOD はビスコースの約 4 %** と非常に低い。極細マルチフィラメントが可能（`NBS361`: `149 denier` で `112本` vs ビスコース標準 `150 denier` で `24–60本`／150本）。

---

### 2.5 レーヨンとセロハンの物性測定・識別・市場価格

1. **繊維の物理測定・識別** `[史料]`（`TH13`, `NBS361 pp. 617–620`, `NBS821`, `PS20`）：
   - **比重**：再生セルロース繊維 **約 1.50**（`TH13`、セルロース本質 1.45–1.52）vs 天然絹 **1.36**。標準水分率 **約 10–11 %**。
   - **乾時・湿時強さと伸び**（`NBS361`: 65 % RH・70 °F、150本束引張；`TH13`）：
     - 通常ビスコース（150 denier）：乾強さ **1.0–1.6 g/denier**（`TH13` 1.0–1.4、`NBS361` 80 lb / 150 ends ≈ 1.61 g/denier）、伸び **16–23 %**；高配向・高強力品（`NBS361` 試料5）で **約 2.55 g/denier**・伸び 10–12 %。
     - 銅アンモニア（149 denier・112本、`NBS361`）：乾強さ **約 1.62 g/denier**（`TH13` 初期 Glanzstoff 1.4 g/denier 前後）、伸び **12–16 %**。
     - **湿潤強度の低下**：水中で **50–60 %（初期品で最大 70–84 %）低下** `[史料]` `TH13`（実在の絹 `2.0–2.5 g/denier` は湿潤低下がずっと小さい）。
     - **撚り（twist）の影響**（`NBS361`）：約 20 turns/inch までは強度不変、60 turns/inch で強度 40–70 % 低下・デニール増加・収縮。
   - **鑑別・分析試験** `[史料]`：
     - **硫酸呈色**（`TH13`）：濃 `H2SO4` で 銅アンモニアは**黄褐色**、ビスコースは**赤褐色**。
     - **チオシアン酸カルシウム `Ca(SCN)2` 溶解分離**（`NBS821`）：比重 `1.20` の `Ca(SCN)2` 70 ℃で生糸を溶解し、比重 `1.35–1.36` の `Ca(SCN)2` 70 ℃で**再生セルロース系レーヨン**を溶解し、木綿を残す。
     - **燃焼試験**（`PS20`）：植物・再生セルロース繊維は速やかに燃えて紙焦げ臭・灰少（蛋白繊維＝絹・羊毛の焦毛臭と区別）。

2. **市場規模と価格** `[史料]`（`TC22 pp. 1041–1042`, `CM29 pp. 729–730`, `PET1a.md`）：
   - **米国生産と輸入**（`TC22`, `CM29`）：1913年 `1,566,000 lb` → 1920年 `10,240,000 lb`（国内需要の88 %）→ 1925年 `51,902,491 lb` → 1927年 `75,555,439 lb` → **1929年 `116,632,378 lb`**（29工場、賃金労働者 39,106 人 = 1工場平均約 1,350 人・約 5.5 t/日）。
   - **市場価格**（`CM29 p. 730`、1 USD = 164.39 銀 `[推算]`）：
     - 1925年：`$1.696/lb`（`$3.74/kg` ＝ **`614.5` 銀/kg**）
     - 1927年：`$1.409/lb`（`$3.11/kg` ＝ **`510.7` 銀/kg**）
     - 1929年：`$1.208/lb`（`$2.66/kg` ＝ **`437.7` 銀/kg**；うち主流 125–150 denier は `$1.187/lb` ＝ `430.1` 銀/kg、細手 <125 denier `$1.653/lb` ＝ `599.1` 銀/kg）
     - 参考（[PET1a.md](PET1a.md) の 1913 年値）：英国ビスコース糸 150 d `463` 銀/kg（5s3d/lb）vs イタリア生糸 `1,880` 銀/kg・マーセル綿糸 `180` 銀/kg。**絹と高級綿の中間価格帯**に正確に収まっている。
   - **セロハン・シート類の市場規模**（`CM29 p. 730`）：「Allied products (sheets, waste, etc.)」として 1927年 `$3,419,584` → 1929年 `$8,699,512`（同年のレーヨン糸売上の **約 6.2 %** 規模。単独の kg あたり価格は `CM29` に非掲載で `[暫定]` を要する）。

---

## 3. 決めること・値の案（案 A〔推奨〕・案 B）

### Q1. パルプ製造の扱いと製法

**論点**：パルプは工場で作るか商人から買うか。亜硫酸法とソーダ法の両方を入れるか。既存の `wood_conifer` / `wood_broadleaf`（`POLY1c-2.1`）とどう結びつけるか。

- **案 A（推奨）：地域のパルプ工場で木材から製造（亜硫酸法＝針葉樹、ソーダ法＝広葉樹）＋溶解用アルカリ精製・漂白モードを持たせる**
  - **根拠**：`forest.toml` で乾いた地域（1, 3, 4, 6）は針葉樹（`wood_conifer`）、湿潤な地域（2, 5）は広葉樹（`wood_broadleaf`）が採れ、史料でも亜硫酸法は低樹脂針葉樹、ソーダ法は短繊維広葉樹を使う（`WM20`, `USDA80`, `USDA620`）。これにより**森の植生・硫黄・石灰石 vs 苛性ソーダ（電解・ソーダ灰）・清浄河川**で、地域ごとのパルプ立地の違いが自然に出る。
  - **設計**：`PulpMill`（パルプ工場）1施設種の中で方法選択（亜硫酸法／ソーダ法）または2種類のパルプ（未晒/製紙用は内部消費中心、**溶解パルプ**を倉庫品目 `dissolving_pulp` として出荷）。亜硫酸法は `native_sulfur`（または硫黄華）＋石灰石＋`wood_conifer`（`wood_broadleaf` も可だが収率/品質低下は簡略化して入力制限または品質差）、ソーダ法は `wood_broadleaf` ＋苛性ソーダ/ソーダ灰・生石灰回収サイクル（88–92 %回収、`[史料]` `WM20`, `USDA80`）＋晒粉（`Ware::BleachingPowder` / 倉庫 `BLEACHING_POWDER` 優先、不足時は商人）。さらにレーヨン向けは熱希 `NaOH` 精製で高 α-セルロース（`dissolving_pulp`）を得る。
- **案 B：パルプ製造は亜硫酸法のみ（または溶解パルプは外部商人から購入のみ）**
  - **利点**：品目と工場が 1 つ減り、実装量が小さい。
  - **欠点**：広葉樹と針葉樹の使い分けやソーダ回収（石灰・ソーダ灰・苛性ソーダ連携）が遊べず、`POLY1d` の立地変化が乏しくなる。

---

### Q2. `POLY1a` におけるセルロース・キサントゲン酸・再生セルロースの表現

**論点**：`data/ledger/poly1a.toml` の `polymer.cellulose` と `unit.beta_1_4_anhydroglucose`（3個の `hydroxyl` サイト保有）をどう拡張してキサントゲン化・熟成（DS 変化）・再生を表すか。`PolymerComponent` の `Link` は `formula.charge_number() == 0` を要求する（`crates/chemifacta-core/src/ledger/polymer.rs:152`）。

- **案 A（推奨）：`substituent.xanthic_acid`（`-C(=S)SH`, 式 `CHS2`）＋遊離 `sodium_hydroxide`／結合 `Na` 塩バランスで表現し、熟成・凝固の反応レコードを追加**
  - **根拠**：`FragmentRole::Substituent` は `hydroxyl` の H を1個奪う中性フラグメントを期待する。`-C(=S)SH`（`CHS2`）なら `Element` 表既存の `C, H, S` の共有結合原子価だけで厳密に検証が通る（`O-H` の H が抜けて `-O-C(=S)-SH`）。ナトリウム塩としての実態は、`NaOH` と反応して中和塩（`Na+` / `OH-` 解離または `PolymerComponent` と同居する `substance.sodium_hydroxide` / 生成 `water`）として `OrganicLot` 内の元素（C, H, O, S, Na）を完全保存する `[簡略化]`。
  - 置換度 `DS`（アンヒドログルコース単位あたりキサントゲン酸基数）は実験条件（`NaOH` 濃度・`CS2` 比・熟成時間・温度）で `0.0 → ~0.55（生キサントゲン酸）→ 0.25〜0.45（適正紡糸域）→ <0.15（過熟成ゲル化）→ 0.0（酸再生後の再生セルロース）` のように連続的に変化させ、`polymer.cellulose` の鎖長（老成での DP 低下：`[推算/暫定]`）と併せて保持する。
- **案 B：ナトリウム原子を共有結合 `S-Na` としてグラフに持つ `substituent.sodium_xanthate`（式 `CNaS2`）を追加し、あるいは `polymer.cellulose_xanthate` を別ポリマーとして定義**
  - **利点**：`PolymerComponent` 単体で `-O-C(=S)SNa` を表記できる。
  - **欠点**：イオン結合性の `Na` に共有結合価数 1 を仮置きする必要がある（または別ポリマー化すると置換度 DS の連続変化・再生活性の `POLY1a` 結合グラフの利点が薄れる）。

---

### Q3. ビスコース法の構成（浴の仕様・セロハンの扱い）

**論点**：
1. 紡糸浴の構成要素（硫酸・硫酸ナトリウム・硫酸亜鉛・糖類）をどう扱うか（既存の資源・倉庫に `zinc` は金属亜鉛・`zinc_sulfate_solution` として台帳にあるが鉱石・工場アイテムはない）。
2. セロハンを独立の工場工程・市場（または倉庫品目）にするか。

- **案 A（推奨）：ビスコース法に「繊維（レーヨン）」と「フィルム（セロハン）」の2工程を持たせ、実験室では両方＋実測試験ができ、工場ではビスコース工場の製品種別（または切替・兼業）として作る。市場は「再生セルロースの繊維」を独立市場として新設し、セロハンは市場（任意・小規模）または特別発注／倉庫品目とする**
  - **亜鉛の扱い**：`elec1b.toml` の `material.zinc_sulfate_solution` を参照し、工業のビスコース工場では **浴の主消費は `H2SO4`（中和分）と循環補填の `Na2SO4`（`NaOH`＋`H2SO4` 由来で自給可）＋ 少量の `ZnSO4` 触媒添加剤（商人購入：`CM29` 実績 `10.2` 銀/kg、`1 %` 浴補充で約 `0.03–0.05 kg/kg 製品` `[暫定]`）** として扱う。新たな亜鉛鉱山や亜鉛製錬は `POLY1d` の範囲外なので増やさない。
  - **セロハン**：`US1548864`（1925）に基づき、スリット押出＋硫酸・硫酸ナトリウム凝固浴＋脱硫（`Na2S`/`NaOH`）＋漂白＋**グリセリン浴**（既存の `GLYCERIN` / `Ware::Glycerin` 連携！）で作る。実験室では「スリットで流しグリセリン浴に通す」操作で透明膜になり、グリセリンの有無で「もろくて割れる膜 vs 柔軟な透明セロハン」が体験できる。市場については **Q7** で別途比較。
- **案 B：工場生産と市場は「再生セルロースの繊維（レーヨン）」のみとし、セロハンは実験室の観察・合成試験（および後日の商業化）にとどめる**
  - **利点**：`Ware` や市場パラメータで歴史上の単価データが乏しい初期セロハンの `[暫定]` 値を減らせる。
  - **欠点**：「POLY1d の方針」に明記された「セロハン」や既存の `GLYCERIN` との工業連携が弱くなる。

---

### Q4. 銅アンモニア法の有無・銅源と回収

**論点**：銅アンモニア法をどの範囲で実装するか。銅の供給元（`Atacamite` 鉱／`copper_sulfate`）と回収率。

- **案 A（推奨）：実験室＋工場の双方に銅アンモニア法（`Cuprammonium`）を実装する（ただし初期に作れる低回収版と、工程比較・研究で学べる高回収版の違いは数値・装置運転差で表現し、技術ロックはしない）**
  - **根拠**：`Atacamite`（`Cu2Cl(OH)3`）が既に惑星の鉱種にあり、液体アンモニア（`LIQUID_AMMONIA`）も既存倉庫にある。銅アンモニア法は **`CS2` の毒性と火災・爆発を完全に回避でき、排水 BOD もビスコースの約 4 %・用水量も約 60 %**（`USGS1330D`）という明確な化学的・立地的利点がある一方、**銅とアンモニアの回収率が利益を左右する**好対照になる。
  - **試薬と回収**（`US1728565`, `US2322778`, `USGS1330D`）：標準仕込み `Cu:セルロース ≒ 0.38:1`（`CuSO4·5H2O` 換算 `1.51 kg/kg`）、`NH3 ≒ 0.7–1.0 kg/kg`。銅・アンモニア源は倉庫の `LIQUID_AMMONIA`／将来製錬品または **商人の硫酸銅 `CuSO4·5H2O`（`CM29` 20.2 銀/kg）**＋苛性ソーダ（または直接水酸化銅）。工場での回収率は `Cu 85 %`・`NH3 75 %`（`[暫定]`、`US2322778` 方式の熱回収・沈殿の簡略表現；追加の回収槽設備／運転選択で `93 % / 85 %` へ改善なども可能）とする。
- **案 B：銅アンモニア法は実験室（合成・硫酸呈色・高細度観察）までとし、工場はビスコース法のみにする**
  - **利点**：工場種と物品バランスが簡素になる。
  - **欠点**：「CS2 危険物工場を建てるか、安全だが回収技術が要る銅アンモニア法を選ぶか」の工業上の選択がなくなる。

---

### Q5. 二硫化炭素（`CS2`）の製造と `ACID2e` 安全・事故システム

**論点**：`CS2` 製造は外熱レトルト法のみか、電気炉法も含めるか。`ACID2e` の事故・安全設備をどう適用するか。

- **案 A（推奨）：外熱レトルト法（硫黄＋木炭＋石炭燃料）を基本とし、工場の運転選択で電気炉法（Taylor 炉、`1.8–2.0 kWh/kg`・水力発電地域に有利）も選べるようにする。保管・事故は `ACID2e` の仕組み（`IncidentRecord`）へ `IncidentKind::CarbonDisulfideWorks` / `Cistern`（水中貯蔵・耐火建屋）として統合する**
  - **製造量論**（`TH12 p. 675` Gerard）：1 kg `CS2` あたり 硫黄 `0.93 kg`＋木炭 `0.425 kg`（レトルト法：レトルト加熱用の石炭 `0.8–1.2 kg/kg CS2` `[暫定]`。電気炉法：`US688364` / `TH12 p. 677` より `1.9 kWh/kg`、`[史料/推算]`）。
  - **安全モデル（`ACID2e` 連携）**：
    - `IncidentKind` に `Cs2Works`（または `Cs2Tank`）を追加し、`ACID2e` の `ExplosivesSettings` に相当する `Cs2SafetySettings` を設ける（`classification = "provisional"`、確率と被害割合はゲーム上の設定値である旨を UI 注記）。
    - **原因（`AccidentCause` 再利用）**：`EquipmentFailure`（配管漏れ・静電気／工具火花による蒸気爆発）、`ExternalFire`（加熱炉や高温蒸気管・雷からの引火：`NIOSH77` `100 ℃` 自然発火点）、`TransportAccident`（`CS2` ドラム輸送）。
    - **対策設備（`IncidentAdvice` 拡張または再利用）**：
      1. **水中タンク貯蔵（WaterSealTank）**：比重 `1.26 > 1` を利用し水封で蒸気漏洩を抑える（`US145`, `TH12`）。
      2. **隔離・換気棟＋非火花電気（VentilationIsolation / SeparateStorage）**：重い蒸気（空気の `2.63` 倍）が床に溜まって爆発濃度（`1.25–50 %`）になるのと、慢性中毒（神経毒）を防ぐ。
      3. **避雷針・蒸気遮断壁（LightningConductor / FireWall）**。
    - **元素保存**：火災時は $\mathrm{CS_2 + 3\,O_2 \rightarrow CO_2 + 2\,SO_2}$ の燃焼ガスとして大気排出量（`air_emitted_kg` と元素収支）、漏洩時は `land_emitted_kg` として厳密に保存する。
- **案 B：`CS2` 製造は外熱レトルト法のみとし、事故は既存の火薬庫・製油所と同じ枠に簡易相乗り（水中貯蔵は固定特性で追加設備UIなし）**
  - **利点**：UI・設定パラメータが減る。
  - **欠点**：水より重い液体の「水封貯蔵」や、電気炉法による「炭＋水力地域 vs 石炭地域」の立地比較という化学固有の面白さが薄れる。

---

### Q6. 実験室（LAB）での反応・分析・測定項目

**論点**：`POLY1a`・`POLY1c`・`ポリマー実験` 画面（`poly1b2-screens.md`）の中で、再生セルロース実験としてどの操作と測定を用意するか。

- **案 A（推奨）：以下の工程と定量・定性測定をすべて実装（すべてクリア出典で実測値あり）**
  1. **パルプ化**：針葉樹×亜硫酸（`Ca(HSO3)2`）／広葉樹×`NaOH` → 収率 %（`43–55 %`）、β/γ-セルロース除去精製（α-セルロース率向上 `[推算]`）。
  2. **ビスコース調製**：浸漬 `18 % NaOH` → 老成（日数・温度で鎖長低下）→ `CS2` 硫化（置換度 DS 測定）→ 希 `NaOH` 溶解・熟成（時間・温度で DS と**塩価／アルコール凝固指数**・**粘度**が変わる；過熟成で凝固失敗の観察）。
  3. **紡糸・成形**：
     - ビスコース紡糸（`H2SO4`/`Na2SO4`/`ZnSO4` 浴）→ 脱硫・乾燥 → **レーヨン糸**。
     - ビスコース膜キャスト → 酸凝固・脱硫 → **グリセリン浴の有無選択** → 無しは「透明だが脆く折れる膜」、有りは「しなやかな透明膜（セロハン）」。
     - 銅アンモニア溶解・漏斗水延伸・酸浴 → **銅アンモニア繊維**（極細・光沢）。
  4. **物性・識別試験**（`NBS361`, `TH13`, `PS20`, `NBS821`）：
     - **強さと伸び（乾燥・湿潤）**：`g/denier` と破断伸び `%`（湿潤時に **50–60 % 低下**する決定的弱点を発見でき、木綿や生糸・高配向品と比較できる）。
     - **比重測定**：`1.50` 前後（生糸 `1.36` との差）。
     - **鑑別試験**：濃硫酸呈色（銅アンモニア＝黄褐色 vs ビスコース＝赤褐色、`TH13`）、燃焼試験（紙焦げ臭・即燃、`PS20`）、`Ca(SCN)2` 溶解試験（比重 `1.20` 対 `1.35` で生糸・再生セルロース・木綿の判別、`NBS821`）。
- **案 B：実験室は「ビスコース作成→熟成→紡糸／製膜」「銅アンモニア」「乾湿強度と識別」に絞り、パルプ蒸解自体は工場／固定レシピ寄りに簡略化する**
  - **利点**：実験タブの手数が短く済む。
  - **欠点**：広葉樹と針葉樹の木の違いを実験台で確かめてから工場を建てる `CHEMIFACTA` のコアループ（仮説→実験→工業化）が欠ける。

---

### Q7. 市場・在来産業・工場規模・立地比較

**論点**：市場「再生セルロースの繊維」（およびセロハン）の基準価格 `P0`、需要 `D0`、在来産業の扱い（決定 5：地球の生物名・地名を使わない）、および立地の比較軸。

- **案 A（推奨）：**
  1. **市場 1「再生セルロースの繊維」（`Ware::RayonFiber`）**：
     - **`P0 = 510.0 銀/kg`**（1927年米国工場渡し `$1.409/lb = 510.7 銀/kg` `[史料]` `CM29`、1925年 `614.5`・1913年英国 `463` と整合）。
     - **`D0 = 0.15 kg/人・年`**（`[暫定]`：1925年米国 `0.20`〜1927年 `0.28` に向けた普及期として、既実装の樹脂 `0.055` や染料 `0.005` に比べ大きく生活繊維市場に食い込む規模）。
     - **弾性値 `elasticity = 1.2`**（`[暫定]`：価格が下がると綿・絹代替で大きく需要が伸びる史実に合わせる）。
     - **在来産業との位置づけ（決定 5 に従い架空名）**：在来帯は **「高値の在来の長繊維（仮名：絹様繊維＝`1,880 銀/kg` 級の希少品）＋中高級の精製植物繊維（マーセル化綿糸様＝`180–250 銀/kg` 級）」** の 2 帯または複合在来帯（基準帯 `0.55–1.50 P0`、`capacity_ratio = 1.8`、`[暫定]`）としてモデル化し、説明文で「在来の絹糸は高く、在来の綿糸より光沢があり、安くなるほど衣料へ広く売れる」ことを表現する。
  2. **市場 2「透明なセルロース膜（セロハン）」（`Ware::Cellophane`）**（Q3 案 A を採る場合）：
     - `CM29` 実績より糸市場の約 6 % 売上規模だが高単価の包装材（`P0 = 800.0 銀/kg`、`D0 = 0.008 kg/人・年`、`elasticity = 0.8`、在来帯＝ワックス紙・膀胱膜・高級箔 `[暫定]`）。
  3. **工場の規模・人員・建設費（`1 USD = 50 銀` 賃金/建設換算基準 `[推算/暫定]`）**：
     - `PulpMill`（パルプ工場）：規定 `10 t パルプ/日`（最小 1・最大 100）、労働 `0.65 t/人・日`（`CM29`）、用水 `200–800 kg/kg`（通常・溶解切替）、建設費 `80,000 銀/(t/日)` `[暫定]`。
     - `CarbonDisulfideWorks`（二硫化炭素工場）：規定 `2 t/日`（最小 0.2・最大 30）、労働 `0.50 t/人・日` `[暫定]`、建設費 `120,000 銀/(t/日)`（電気炉付は `200,000 銀/(t/日)`）`[暫定]`。
     - `ViscoseWorks`（ビスコース工場）& `CuprammoniumWorks`（銅アンモニア工場）：規定 `1 t 製品/日`（最小 0.05・最大 20）、労働 `0.025 t/人・日`（1 t/日 で 40人、紡糸・捲取・精練の集約反映；1929米国平均 `0.005` は現代より工程が分断されているため 5 倍で調整 `[暫定]`）、建設費 `350,000 銀/(t/日)` `[暫定]`。水要件：`Viscose` = 軟水工程 `267 L/kg`・冷却含む総取水 `920 L/kg`（河水質・容量を重視）、`Cuprammonium` = `450 L/kg`（`USGS1330D`）。
  4. **立地比較（`location_study` 拡張）**：
     - 「再生セルロースの繊維（1 t あたり）」で地域間比較でき、製法として **ビスコース（針葉樹＋硫黄・石炭）／ビスコース（広葉樹＋ソーダ）／銅アンモニア** を比べられ、項目別の内訳（木材・薬品・硫酸／`CS2`・水処理・電気／石炭・運賃）が見えるようにする。
- **案 B：市場は「再生セルロースの繊維」1つのみ（セロハン市場なし）、在来帯は既存樹脂と同じ単一帯（`0.7–1.3 P0`）にする**
  - **利点**：市場 UI やテストが最小限になる。
  - **欠点**：セロハンの商業化（グリセリン需給との接続）が消え、絹と綿の間という価格帯の味わいが薄くなる。

---

### Q8. 段階の分け方

- **案 A（推奨）：`POLY1c` と同じ 3 段階**
  1. **`POLY1d-1`（中核化学＋実験台）**：`data/ledger/poly1d.toml`（出典・新物質・`substituent.xanthic_acid`・反応・物性）、`chemifacta-core` にパルプ蒸解・精製、二硫化炭素反応、ビスコース調製・熟成・再生紡糸・セロハン製膜・銅アンモニア溶解紡糸、および物性・識別試験モデルと保存則・境界・決定論テストを追加。
  2. **`POLY1d-2`（工場・物流・市場・立地・安全・古いセーブ互換）**：`PulpMill` / `CarbonDisulfideWorks` / `ViscoseWorks` / `CuprammoniumWorks`、倉庫品目（`wood_broadleaf`/`wood_conifer` 活用、`dissolving_pulp`, `carbon_disulfide`, `rayon_fiber`, `cellophane` 等）、`CS2` の `ACID2e` 安全事故（`IncidentRecord`・水封貯蔵・換気隔離）、市場と立地比較、そして作業前 `main` コミットで作成した古いセーブの読み込み・日進行比較検証。
  3. **`POLY1d-3`（Godot 画面＋`game/text/ja.csv`）**：実験画面の「再生セルロース」タブ、工場設定・安全対策パネル、市場、立地比較 UI、確定した日本語文言の実装と Godot テスト。
- **案 B：2 段階（`POLY1d-1` 中核＋工場、市場＋安全 → `POLY1d-2` Godot 画面）**
  - **利点**：PR／マージ回数が 1 回減る。
  - **欠点**：実験台と工場・セーブ互換・事故モデルが 1 つに混ざり、差分の検証とレビューが重くなる。

---

## 4. 要る画面の文言の鍵の一覧（`TODO`・設計未確定のため仮文言は作らない）

コーディネーターからの回答時に文言を決定できるよう、`POLY1d-1`・`POLY1d-2` で確定した Rust 側の列挙型・品目・事故・拒否コードおよび既存の `game/text/ja.csv` 命名規則に合わせて、必要なキーの一覧を示す（実装・本訳は `POLY1d-3` で投入。未確定の日本語本文はここで確定させず内容のみ記載）。

1. **実験画面（`polymer_panel.tab.regenerated_cellulose`・`rayon_panel.*`）**
   - タブ：`polymer_panel.tab.regenerated_cellulose` = `TODO`（再生セルロースタブ名）
   - 操作名（`rayon_panel.op.*`）：`cook_sulfite`, `cook_soda`, `purify_pulp`, `make_cs2_retort`, `make_cs2_electric`, `steep_and_age`, `xanthate`, `dissolve_and_ripen`, `spin_viscose_rayon`, `cast_cellophane`, `prepare_cuprammonium`, `spin_cuprammonium`, `test_properties` (`TODO`)
   - 入力・設定ラベル（`rayon_panel.input.*`）：`wood_lot`, `sulfite_acid`, `limestone`, `naoh_wt_pct`, `steep_temp_c`, `aging_hours`, `cs2_charge_pct`, `ripen_hours`, `glycerin_bath`, `wash_temp_c`, `extra_recovery_vats`, `stretch_pct`, `wet_test` (`TODO`)
   - 見た目・結果・測定値（`rayon_panel.look.*`, `rayon_panel.read.*`）：パルプ色・粘調ビスコース・ゲル凝固・青色銅アンモニア液・光沢糸・透明膜・比重・乾湿強さ（g/d）・伸び・DS・H2SO4/Ca(SCN)2/燃焼鑑別結果 (`TODO`)
   - 断り・警告・予測（`rayon_panel.refusal.*`, `rayon_panel.note.*`, `rayon_panel.predict.*`）：木種不明（`wood_kind`）、過熟成ゲル化、温度・圧力範囲外、`CS2` の爆発範囲（1.25–50 vol%）・低い引火点（-30 ℃）・自己発火点（100 ℃）・水より重い密度（1.26）と神経毒性警告、銅・アンモニア回収が研究ではなく設備・温度依存である説明 (`TODO`)
   - 研究ノート（`saved_text.rayon.*`）：`TODO`

2. **工場（`WorksKind`）・詳細表示・停止／拒否理由**
   - 工場名・概要・地図凡例：`works.kind.pulp_mill`, `works.kind.carbon_disulfide_works`, `works.kind.viscose_works`, `works.kind.cuprammonium_works`, `works.desc.*`, `works.legend`（既存記号 `△□◆▲◎▽○◁▷☆❖◩■▤▦▼✚◐★` と重ならない 4 記号を同梱フォントで選定）(`TODO`)
   - 建設・設定フォーム：
     - `works.pulp_mill.method.sulfite`, `works.pulp_mill.method.soda`, `works.pulp_mill.dissolving`, `works.pulp_mill.unbleached` (`TODO`)
     - `works.cs2_works.route.retort`, `works.cs2_works.route.electric_furnace` (`TODO`)
     - `works.viscose_works.product.rayon`, `works.viscose_works.product.cellophane` (`TODO`)
     - `works.cuprammonium_works.extra_recovery_vats`, `works.cuprammonium_works.wash_temp_c`, `works.cuprammonium_works.recovery_summary`（Cu / NH3 回収率表示）(`TODO`)
   - 停止・減産理由（`WorksReason` / `CelluloseLimit`）：
     - `works.reason.no_charcoal`, `works.reason.no_dissolving_pulp`, `works.reason.no_carbon_disulfide`, `works.reason.wood_kind_unknown`（既存 `no_material`, `no_power`, `no_fuel`, `no_water`, `no_reagent_road`, `no_reagent_funds`, `operating_funds`, `damaged` は再利用可能）(`TODO`)
   - 建設・設定拒否（`WorksRefusal`）：
     - `works.refusal.invalid_cellulose_rate`, `works.refusal.invalid_cellulose_works`, `works.refusal.invalid_cellulose_conditions`, `works.refusal.invalid_cellulose_safeguard`, `works.refusal.no_rayon_fiber`, `works.refusal.no_cellophane` (`TODO`)

3. **倉庫・品目・市場**
   - 倉庫品目（`item.*`）：`item.unbleached_pulp`, `item.dissolving_pulp`, `item.carbon_disulfide`, `item.rayon_fiber`, `item.cellophane` (`TODO`：研究画面では仮称または外観記述、台帳名称確定後は正規名)
   - 市場名・在来帯（`Ware::RayonFiber`, `Ware::Cellophane`, `regional_inventory.*`）：
     - `ware.rayon_fiber`, `ware.cellophane` (`TODO`)
     - `market.incumbent.fine_plant_fiber`（精製された植物の長繊維）, `market.incumbent.lustrous_long_filament`（高値の光沢ある長繊維 ※地球種名「絹」「蚕」不使用）, `market.incumbent.waxed_paper_membrane_and_foil`（蠟引き紙と高級包装膜箔）(`TODO`)

4. **安全・事故（`ACID2e` 連携）**
   - 施設種別：`incident.kind.cs2_works` (`TODO`)
   - 安全対策・設置ボタン：`works.cs2_works.safeguard.water_seal_tank`（水封貯蔵槽）, `works.cs2_works.safeguard.ventilation_isolation`（換気・火気隔離）, `works.cs2_works.safeguard.lightning_conductor`（避雷針）(`TODO`)
   - 対策提案：`incident.advice.water_seal_tank`, `incident.advice.ventilation_isolation`（既存 `lightning_conductor`, `reduce_stock` は再利用）(`TODO`)
   - 通知・記録：`incident_log.cs2_works.summary`, `planet.notice.incident_cs2_works` (`TODO`)

5. **立地比較（`location_study`）**
   - 製法選択肢：`location_study.cellulose.viscose_sulfite`, `location_study.cellulose.viscose_soda`, `location_study.cellulose.cuprammonium_plain`, `location_study.cellulose.cuprammonium_vats` (`TODO`)
   - 見積不能／地点不足：`location_study.cellulose.unestimated.no_wood`, `location_study.cellulose.unestimated.no_coal`, `location_study.cellulose.shortage.river_water`, `location_study.cellulose.shortage.road`, `location_study.cellulose.shortage.no_place` (`TODO`)
   - 原価内訳・電源表示：`location_study.cost.water_treatment`, `location_study.cellulose.uses_water_wheel`, `location_study.cellulose.cs2_route` (`TODO`)

---

## 5. `POLY1d-2` 実装・照合・検証の記録（2026-12-03）

### 5.1 実装した構成（`core` / `economy` / `planet` / `data`）

1. **`chemifacta-core::cellulose::works`**（[works.rs](../../crates/chemifacta-core/src/cellulose/works.rs)・[data/poly1d/cellulose-works.toml](../../data/poly1d/cellulose-works.toml)）
   - パルプ工場（亜硫酸法・ソーダ法、未漂白／溶解パルプ切替、黒液アルカリ 90% 回収 `[史料: WM20/USDA80]`）、`CS2` 工場（炭化炉レトルト・電気炉）、ビスコース工場（レーヨン・セロハン＋グリセリン浴）、銅アンモニア工場（追加回収槽 `extra_recovery_vats` と洗浄温度のみによる Cu/NH3 回収、研究解放なし `[採用方針]`）。
   - 投入された木材・木炭の `ash_components`（`Chemical` 酸化物＋残余灰 `WOOD_ASH_REMAINDER_RECORD`）を取り込み時に一旦無機灰質量へまとめ、工程後に元の酸化物成分ごと廃液・残渣へ戻すことで、全元素・未同定物質ともに `1e-9` 以内で厳密保存する。
2. **`chemifacta-economy`**（[cellulose.rs](../../crates/chemifacta-economy/src/regional/works/cellulose.rs)・[explosives.rs](../../crates/chemifacta-economy/src/regional/works/explosives.rs)・[resin_own.rs](../../crates/chemifacta-economy/src/regional/works/resin_own.rs)・[data/economy/cellulose-works.toml](../../data/economy/cellulose-works.toml)・[data/economy/cellulose-market.toml](../../data/economy/cellulose-market.toml)）
   - 薬品は自前倉庫（鉛室硫酸・苛性ソーダ/苛性液・ソーダ灰＋生石灰苛性化・堆積硫黄・石灰石・さらし粉・液体アンモニア・グリセリン）を優先消費し、不足分のみ都市商人から購入する（`POLY1c-2.1` と同じ方針）。
   - 木材は `WOOD_CONIFER` / `WOOD_BROADLEAF` を樹種に応じて選び、樹種不明の混合材のみが残る場合は `WorksReason::WoodKindUnknown` で停止する。
   - **用水量のスケール整理 `[簡略化/暫定]`**：当初 `USGS WSP 1330-D` の総通水量（溶解パルプ `800 L/kg`・ビスコース `920 L/kg`・10 t/日規模）をそのまま河川取水量としたところ、半乾燥の第1地域の最大河川流量（約 `69–70 t/日`）を超過して運転不能になった。そのため、`data/economy/cellulose-works.toml` は白水循環・密閉浴冷却を前提とした **正味淡水補給量**（未漂白 `20`・溶解 `30`・`CS2` `10`・ビスコース `60`・銅アンモニア `220 kg/kg`）および標準規模（パルプ `500 kg/日`・`CS2` `250 kg/日`・紡糸 `200 kg/日`）として定義し、総通水量との差を同ファイルに明記した。
   - **`CS2` の安全と `ACID2e` 事故**：`IncidentKind::Cs2Works` を追加。防護策は `water_seal_tank`（水封貯蔵槽）・`ventilation_isolation`（換気隔離）・`lightning_conductor`（避雷針）。事故時は在庫に比例した確率で発生し、`CS2 + 3 O2 -> CO2 + 2 SO2` の燃焼排出を大気へ、未燃焼分を土壌へ放出して元素・質量を保存し、復旧と助言更新（`outstanding_advice`）を行う。
   - **市場**：`Ware::RayonFiber`（最初の紡糸工場建設時に開市、二帯在来品 `[暫定]`）・`Ware::Cellophane`（最初のビスコース工場建設時に開市 `[暫定]`）。
3. **`chemifacta-planet`**（[cellulose_site.rs](../../crates/chemifacta-planet/src/cellulose_site.rs)・[world.rs](../../crates/chemifacta-planet/src/world.rs)・[network.rs](../../crates/chemifacta-planet/src/network.rs)）
   - 地域間輸送品目・貨物規則、施設見積・建設・設定・安全投資 API、および地域別立地比較 `compare_cellulose_sites`（針葉樹＋硫黄／広葉樹＋ソーダ／水量豊富な地域の銅アンモニア＋水車・蒸気電源自動比較）を実装。

---

### 5.2 史料との照らし合わせ表（合わせ込みは行わない）

| 項目 | 史料値（出典） | 本実装の実測・計算値 | 備考・差異の要因 |
|---|---|---|---|
| 針葉樹・亜硫酸未漂白パルプ乾燥収率 | `43–47 %`（`USDA Bull. 620`, Table 31） | 目標 1,000 kg 設計で範囲 `[0.43, 0.47]` 内（検証済） | `core` 試験で厳密検証 |
| 広葉樹・ソーダ未漂白パルプ乾燥収率 | `46–55 %`（`USDA Bull. 80`） | 範囲 `[0.46, 0.55]` 内、黒液アルカリ回収 `90 %`（`WM20` `88–92 %`） | `core` 試験で厳密検証 |
| 二硫化炭素 `S` 収率・`C` 効率 | レトルト `82 %` / 電炉 `~90 %`（`Thorpe 1912`, `CM29`） | レトルト `0.82 / 0.78`、電炉 `0.90 / 0.88`（1 kg 単位保存） | 電気炉は `PowerPool`（水車/蒸気）を直接駆動 |
| 銅アンモニア Cu / NH3 回収率 | 連続回収で Cu `~90–95 %`・NH3 `~80–85 %`（`US 1,728,565`, `US 2,322,778`） | 標準槽 `Cu 72 %` / 追加回収槽+45℃洗浄 `Cu 87 %`・`NH3 83 %` | 薬品代が明瞭に低下（研究解放なし） |
| レーヨン原価（第1地域・亜硫酸ビスコース） | 1929年米国工場価格 `$1.09/lb`（`CM29`, 賃金換算約 `120 銀/kg` `[推算]`） | **`168.18 銀/kg`**（`168,178.4 銀/t`） | **差異の理由**：既存の経済設定（`ECON2`）では硫酸 `30.75 銀/kg`・苛性ソーダ `106.69 銀/kg` と19世紀中葉基準の高値を用いており、酸・苛性ソーダ代だけで約 `142 銀/kg` を占めるため（1929年実勢への合わせ込みは行っていない） |
| 銅アンモニア原価（第5地域・回収槽なし vs あり） | 高級品としてビスコースより高価（高濃度の銅・アンモニア損失） | 回収槽なし `294.06 銀/kg` → 回収槽あり `230.00 銀/kg`（`-64.06 銀/kg`） | 既存アンモニア基準価（`692.4 銀/kg`）が高く、回収槽の効果が大きい |

### 5.3 立地比較の結果（`compare_cellulose_sites`、合わせ込みなし実測）

| 地域・製法（代表最安地点） | 総原価（銀/t レーヨン） | 木材費（銀/t） | 硫黄費（銀/t） | 用水（t/日） | 所見（史料と経済条件の一致点） |
|---|---|---|---|---|---|
| 第1地域（針葉樹＋天然硫黄）：亜硫酸ビスコース | **168,178.4** | 241.1 | 191.8（鉱床＋精製） | ~28 t/日 | 針葉樹の優位（α-セルロース回収 `0.93`）＋天然硫黄鉱床でソーダ法（`172,302.2`）より **`-4,124 銀/t` 有利** |
| 第2地域（広葉樹＋沿岸）：ソーダビスコース | 175,141.0 | **219.6** | 1,723.1（`CS2` のみ） | ~27 t/日 | 広葉樹で木材消費が亜硫酸より少なく硫黄も `CS2` 分だけだが、現行 `NaOH`（`106.69 銀/kg`）と `S`（`6.3 銀/kg`）の価格差により総原価では第2地域亜硫酸（`171,664.0`）がわずかに下回る（実直に報告） |
| 第5地域（広葉樹＋湿潤多水）：銅アンモニア（回収槽あり） | 229,998.2（なし `294,059.6`） | 259.7 | 534.1（酸原料分） | **55.1 t/日** | 高水量地域で安定運転し、追加回収槽が原価を約 `22 %` 削減 |

---

### 5.4 検証記録

1. **`chemifacta-core`**：`cargo test -p chemifacta-core --lib --test all` — 単体 `10 passed`・統合 `431 passed`（`ignored 13`, `0 failed`）。4工場・全反応・保存則（`< 1e-9`）・範囲外拒否を検証。
2. **`chemifacta-economy`**：`cargo test -p chemifacta-economy --lib --test all` — 単体 `43 passed`・統合 `196 passed`（`0 failed`）。
3. **`chemifacta-planet`**：`cargo test -p chemifacta-planet --lib --test all` — 単体 `1 passed`・統合 `164 passed`（`0 failed`）。新規 `poly1d2_cellulose` 4試験で4工場全鎖、倉庫薬品優先消費、研究不要での銅アンモニア回収、`RayonFiber`/`Cellophane` 市場売却、`CS2` 事故（`SO2`/`CO2` 大気放出＋土壌流出＋復旧＋助言）、決定論（セーブ完全一致）、第1/第2/第5地域立地比較を検証。
4. **`chemifacta-godot` / 文言検査 / 静的検査**：`cargo test -p chemifacta-godot --lib`（`157 passed`, `4 ignored`, `0 failed`）、`python3 tools/check-ui-text.py`（`UI TEXT PASS: 4656 keys; 0 uncatalogued Japanese literals`）、`cargo clippy --workspace --all-targets -- -D warnings`（警告・エラーなし）。
5. **古いセーブのバイト一致（作業前 `e581efc` を `/dev/shm` に展開して比較）**：
   - `e581efc` で書き出した `measure_w1` セーブ（`2,707,937` バイト）を現版で読み込み再保存：`loaded 2707937 bytes; resaved equal: true`。
   - 基準版・現版の `measure_w1 3 3` 出力 JSON バイト列比較：`BYTES_IDENTICAL=0`（完全一致）。
   - `econ2c_oldsave` で旧セーブを40日進行：`balanced`, `reload equal: true` を確認し、`/dev/shm` の一時ツリーは削除した。
6. **日送りの性能（`measure_w1 3 3`、`--release` 3回中央値）**：
   - 基準版（`e581efc`）：`34.919 ms/day`（全3回 `[85.316, 34.919, 34.764]`、`planet audit 0.105 ms`）。
   - 現版（`POLY1d-2`）：`36.427 ms/day`（全3回 `[91.015, 35.535, 36.427]`、`planet audit 0.100 ms`）。既存工場への影響は誤差範囲内（`+1.5 ms`）。


---

## 6. `POLY1d-3` 画面の実装・検証の記録（2026-12-04）

前任の Worker（Gemini 4 Hydrogen、5 時間の上限で中断。途中のコミット `cfe1e75`）の作業を引き継ぎ、検証して直した。画面の文言は設計書 `docs/design/pet1-petroleum-polymers.md` 末尾「POLY1d-3 の文言」のとおり。設計に無い文は仮文言にして 6.3 に挙げる（Claude が確定する）。

### 6.1 作ったもの

1. **「高分子の実験」の「再生セルロース」タブ**（`game/scripts/rayon_view.gd`、`polymer_panel.gd`）。3 列（試料と配合／操作／研究ノート）。研究ノートの列は N2d の共通部品 `StudyColumn` を使う。
   - 実験台の本体は新しい `CelluloseLabSession`（`crates/chemifacta-godot/src/cellulose_lab_session.rs`）。操作は 蒸解（亜硫酸法・ソーダ法）、パルプの精製、二硫化炭素の製造（レトルト・電気炉）、アルカリ浸漬と老成、キサントゲン化、溶解と熟成、ビスコースの紡糸、セロハンの流し込み、銅アンモニア液の調製と紡糸、糸と膜の試験（乾・ぬれ）、観察、量る。
   - 空試験は分析の操作に含まれる（ぬれた強さの試験は、同じ作業のなかで糸を測る）。
   - 保存は `notebook_workspace.gd` の `cellulose_json`。古いセーブには無いので、無ければ実験台なしで始まる。
2. **4 つの工場の画面**（`works_panel.gd`、`economy_session/cellulose_works.rs`）：パルプ工場・二硫化炭素工場・ビスコース工場・銅アンモニア工場。設定、日の行、止まる理由、日の途中で減った理由、断り、安全の工夫の釦（水封の貯蔵槽・換気と火気の隔離・避雷針・回収の槽）。二硫化炭素の注意は、工場を選ぶ建設の形にも出す。
3. **市場** 「再生セルロースの繊維」「セロハン」と在来の品（`regional_inventory.gd`）。
4. **立地の比較** 4 つの製法（ビスコース・亜硫酸法／ソーダ法、銅アンモニア、回収の槽つき）、「この場所に…を建てる」の釦、内訳の「水の処理」、見積もれない理由、水車と二硫化炭素の製法の注記（`location_study.gd`、`location_cost_chart.gd`）。
5. **事故の知らせと記録**（`planet.gd`、`incident_panel.gd`）：二硫化炭素工場の事故と提案 2 つ。
6. **地図の印** 4 つ：◑ パルプ工場、◒ 二硫化炭素工場、◓ ビスコース工場、▩ 銅アンモニア工場。同梱の字体（Noto Sans JP）にあり、既存の印と重ならないことを確かめた。凡例の末尾に足した。

### 6.2 前任の作業の誤りと直したこと

| 内容 | 直し方 |
|---|---|
| **引張強さの単位換算が 1000 倍小さかった**（`crates/chemifacta-lab/src/cellulose.rs` の `GF_PER_DENIER_TO_PA_PER_SG`）。g/d から Pa への式に ×1000 が抜けていて、2 g/d の糸が約 0.26 MPa になっていた（実際は約 260 MPa）。 | 定数に ×1000 を足した。画面の試験（`poly1d3` 試験）で、乾いた強さが数百 MPa、約 1〜4 g/d の範囲に入ることを確かめる。main の `e581efc` にあった誤りで、画面のなかった時期のため、この定数で作られた保存データは無い。 |
| `works_panel.gd` の定数の並びが崩れていた（`, ,`、`""` の連結）。 | 直した。 |
| 実験台の作業の「時間」の表示が、すべての操作で「蒸解の時間」になっていた（老成・熟成も）。 | 操作の種類で「老成」「熟成」「蒸解」を使い分ける。 |
| 型の推論の警告（`location_study.gd`）。 | 型を明示した。 |

### 6.3 設計に無い文言（仮文言。Claude が確定する）

| 場所 | 仮の文 | 理由 |
|---|---|---|
| 見た目（実験台） | 「木材の塊」「透明で揮発しやすい液」「ほぐれた白っぽい塊」「橙色のほぐれた塊」「使い終わった液」 | 設計の見た目の一覧に無い物 |
| 中間物の名前 | 「アルカリセルロース」「キサントゲン酸セルロース」「ビスコース」「銅アンモニアのセルロース液」 | 設計に無い |
| 読み | 「塩析の値 %s」 | 設計は 5 つの読みのみ |
| 入力 | 「蒸解の時間 %d 時間」 | 設計に蒸解の時間が無い |
| 鑑別 | 「濃硫酸で色づかない」 | 設計は 2 色のみ |
| 断り | 「熟成が足りず、まだ紡げません。」 | 設計は熟成しすぎのみ |
| 止まる理由 | 「動力が足りないため、止まっています。」（電気炉） | 設計に無い |
| 工場の行 | 「木 %s kg/日」「溶解用のパルプ %s kg/日」「未晒しのパルプ %s kg/日」「二硫化炭素 %s kg/日」「レーヨンの糸 %s kg/日」「セロハン %s kg/日」「電力 %s kWh/日」 | 設計は 1 つの行のみ |
| 工場の大きさ | 「1 日につくるパルプ %s kg」ほか 4 つ | 設計に無い |
| 安全の釦の動作・結果 | 「水封の貯蔵槽を付けます」「水封の貯蔵槽を付けました（%s 銀）。」ほか | 釦は「%s を付ける（%s 銀）」の形のみ指定 |
| 注意 | 「工場の人数・建設費・熱・水・商人の薬品代は暫定の値です。」 | 設計に無い（ほかの工場と同じ形） |
| 市場の注 | 「在来の品は、在来のつやのある植物の糸と、在来の光沢のある長い糸です。」「在来の品は、在来の蠟引きの紙と包みの膜です。」 | 設計は在来の品の名前のみ |
| 立地の比較の釦 | 「この場所にビスコース工場を建てる」「この場所に銅アンモニア工場を建てる」 | 設計に無い |

設計の文言からの違い：
- 「熟成 %d 時間」は、共通の数の表示が文字列なので `%s` にした（見え方は同じ）。
- 「濃硫酸で %s に色づく」は、2 つの完全な文にした（「濃硫酸で赤褐色に色づく」「濃硫酸で黄褐色に色づく」）。
- **「燃やすと毛の焦げるにおい」は実装していない**。実験台の判定に対応する結果の符号が無く、画面から到達できない（レーヨンは紙のにおい）。
- 糸と膜の試験の操作が出す鑑別は、濃硫酸・チオシアン酸カルシウム・炎とにおいの 3 つ。実験台の判定にある「燃えない液」「しなやかな膜」「折ると割れる」と、ビスコースの粘度の判定は、画面の操作から出さない（見た目の文は外見のみ）。画面で見えない判定に文は作っていない。

### 6.4 簡略化（正直な区別）

- 糸の強さ g/d は、**比重 1.50（再生セルロースの代表値）で換算**した表示（簡略化）。保存される読みは Pa のまま。
- 蒸解の硫黄・ソーダの量は、設計に数値が無いため導出値（`core` の収支に従う。画面の入力範囲は `limits()`）。
- 銅とアンモニアの回収は、**回収の槽と洗いの温度という設備と操作だけ**で決まる（研究済みフラグでは変わらない。AGENTS.md 3.2）。
- 化学の数値は POLY1d-2 の記録（5.2）のとおり。工場の人数・建設費・熱・水・薬品代は暫定。

### 6.5 検証

1. `cargo fmt --all -- --check`（問題なし）、`cargo clippy --workspace --all-targets -- -D warnings`（問題なし）。
2. `cargo test -p chemifacta-lab --lib --test all`：`6 passed`、`147 passed`（`1 ignored`）。`-p chemifacta-research`：`3 passed`、`110 passed`（`1 ignored`）。`-p chemifacta-godot --lib`：`162 passed`（`4 ignored`）。新規の `CelluloseLabSession` の試験 3 つ（粘度の経路、熟成しすぎてゲルになり紡げない、パルプ・銅アンモニア・セロハンの経路と断り）を含む。
3. `python3 tools/check-ui-text.py`：問題なし（`ja.csv` の新しい鍵は 166、`docs/text/inline-exceptions.json` に原文の対応 8 件、`docs/text/catalog-review.md` と `ja.ja.translation` を作り直した）。
4. Godot の試験（`tools/test-godot.sh --only <suite>`）：新規 `poly1d3`（実験台。画面の操作だけで、ぬれた強さの主張を予測し、同じ条件でもう一度つくって「検証済み」まで進む。熟成しすぎの断り、保存・読込、`cellulose_json` の無い古いセーブ、別の実験台で同じ作業が同じ読みになること）、`poly1d3w`（工場・市場・比較・地図の印・事故の文）。既存の `w3`・`acid2d2` は、工場の一覧と凡例に 4 つが増えたので試験を直した。そのほかに、`text`・`txt2`・`txt3`・`n2d`・`poly1c3`・`poly1c3w`・`acid2d1`・`acid2d2`・`acid2e`・`elec2d`・`hp1d`・`hp1e2`・`hp1f22`・`org1f2`・`pet1d`・`poly1e`・`location`・`region`・`ops1`・`sandbox-1`〜`sandbox-3`・`ui2`・`w2` を 1 つずつ実行し、すべて通った。凡例の末尾を比べる 8 つの試験（`acid2d1`・`acid2d2`・`hp1d`・`elec2d`・`hp1e2`・`pet1d`・`poly1e`・`w3`）と `txt2` の印の数（25→29）は、4 つの印が増えた分だけ直した。
5. 画面の確認（目で確かめた）：`tools/capture-poly1d3.sh` が `docs/godot/poly1d3-*.png` を 13 枚書き出す（実験台 4、工場の形 2、工場 4、比較 2、地図 1）。

### 6.6 古いセーブ（6.5 の続き。未実施の項目を含む）

- 今回の差分（`HEAD` との比較）は `chemifacta-godot` と `chemifacta-lab` のみで、シミュレーションの核（`core`・`economy`・`planet`・`research`）は変わらない。したがって世界のセーブは、読み込んで日を進めた結果が基準版とバイト単位で同じになる作りになっている（保存の形は変えていない）。
- 保存の形の変更は、実験台の保存の追加（`cellulose_json`）だけ。`poly1d3` の試験で、この鍵のないセーブを読み込めることと、実験台なしで始まることを確かめた。
- 実験台の定数の直し（6.2）は、main に再生セルロースの画面が無かったため、この実験台で作られた保存データが存在しない。ほかの実験台（ゴム・樹脂・有機など）の `lab` の計算は触っていない。
- 基準版の作業ツリーを作ってのバイト比較は、ソースが同一のため行っていない（未実施であることを明示する）。
