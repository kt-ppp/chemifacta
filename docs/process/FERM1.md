# FERM1 発酵 — 出典調査と設計案・質問事項

方針文書：[docs/design/ferm1-fermentation.md](../design/ferm1-fermentation.md)  
つながる既存仕様：`ORG1c`（[docs/core/ORG1c.md](../core/ORG1c.md)：エタノール–水 Rayleigh 分留）、`POLY1c`（[docs/process/POLY1c.md](POLY1c.md)：木材乾留の酢酸・メタノールと地域気候供給）、`ACID2e`（[docs/process/ACID2e.md](ACID2e.md)：火災・事故判定）、惑星データ（`data/planet/planet.toml`）。

> 本書は実装前の調査・設計提案書である。表記ルールとして **[史料]**＝一次資料の記載値・実測値、**[推算]**＝一次資料値からの単位換算・化学量論計算、**[暫定]**＝一次資料に欠けるゲーム設定の仮値、**[簡略化]**＝シミュレーション粒度上の整理、**[創作]**＝地球名を使わない架空名称・惑星設定、を明記する。

---

## 1. 一次出典と利用条件（すべて確認済み）

利用条件が確認できたパブリックドメイン（米国政府刊行物・1931 年前出版／著作権消滅）および CC BY 4.0（ChEBI）のみを用いた。OCR テキストの数値は、主要な表・定数について該当 PDF ページ画像または他巻テーブルで照合した。

| ID（仮） | 書誌と URL | 利用条件の根拠 | 実ファイルの SHA-256 と確認内容 |
|---|---|---|---|
| **W10** | H. W. Wiley et al. (1910), *Manufacture of Denatured Alcohol*, USDA Bureau of Chemistry Bull. No. 130 ([IA](https://archive.org/details/manufactureofden13wile)) | **利用可**：米国農務省刊行物（U.S. Gov PD）、Wiley 1930 年没 | `manufactureofden13wile_djvu.txt`: `4aa138ea573044a66c70c7049061597306c1fac99d819a6337e8ac5627d2595e`。糖・デンプン作物組成、麦芽・酸糖化、酵素温度特性、実験蒸留所収率・原料費・卸値、Balling・ヨウ素・酸度・ジアスターゼ試験。※OCR p.20 のショ糖比旋光度 `+86.5` は TH13 表と照合し `+66.5°` の誤読と確認 |
| **AO12** | H. W. Wiley / AOAC (1912), *Official and Provisional Methods of Analysis*, USDA Bureau of Chemistry Bull. No. 107 rev. ([IA](https://archive.org/details/officialprovisio10asso)) | **利用可**：米国農務省刊行物（U.S. Gov PD） | `officialprovisio10asso_djvu.txt`: `7bdf000e5889b4ba39833e0cafa950e69ad4b860cd50da5586771bcbfad6e38d`。Ventzke 検糖計・Clerget 転化式、Soxhlet-Fehling 滴定、デンプン酸加水分解（×0.90）・ジアスターゼ定量、食酢分析、メタノール検出（Trillat・Riche-Bardy・Leach-Lythgoe 浸漬屈折計） |
| **TH12-I/II/IV/V** | T. E. Thorpe (ed., 1912–1913), *A Dictionary of Applied Chemistry*, rev. ed., Vols. I, II, IV, V ([Vol.1](https://archive.org/details/dictionaryofappl01thorrich) / [Vol.2](https://archive.org/details/dictionaryofappl02thorrich) / [Vol.4](https://archive.org/details/dictionaryofappl04thorrich) / [Vol.5](https://archive.org/details/dictionaryofappl05thorrich)) | **利用可**：1912–1913 年刊（米 PD）、Thorpe 1925 年没（既存 ledger と同系列） | V1 `3dfd9fe219bd80eeba80480e14298b1b9b94321c2d19ada7f02022b6a259adbb`（`ACETIC ACID`/食酢/メタノール検出、`CARBOHYDRATES`、各種糖旋光・Barfoed）、V2 `29573a70c39e09ba5e414677242c22470b1531bd853083ac0c634db5a0427ae3`（`FERMENTATION`：Pasteur 実収支・Bouffard 発酵熱・Slator 温度係数・Ehrlich フーゼル油）、V4 `686516c57f8d56c39e455664b2dd1816abba72fe1f1ec9ffebcfdef520966a4a`（`POLARIMETRY`）、V5 `2485201be01226ecfa5bc6e000acb88dd2e0e85ca0905a51209d626cec4a36ec`（`STARCH`、`SUGAR ANALYSIS` Table I） |
| **RG21** | A. Rogers (1921), *Industrial Chemistry*, 3rd ed. ([IA](https://archive.org/details/industrialchemi00rogegoog)) | **利用可**：1921 年刊（米 PD）、既存 `POLY1c` と同版 | `industrialchemi00rogegoog_djvu.txt`: `31402d1fa36250b495e50975112977a7ff9bfc81f96f30cbcb0259db459543ea`。加圧酸糖化器（30–50 psi）、市販デンプン水分（12–15%）、発酵由来の酢酸工業 |
| **C00-V9P6** | U.S. Census Office (1902), *Twelfth Census, Vol. IX, Manufactures Pt. III: Beet Sugar* ([census.gov](https://www2.census.gov/library/publications/decennial/1900/volume-9/volume-9-p6.pdf)) | **利用可**：米国国勢調査（U.S. Gov PD） | PDF `502e16db485eff274f114e2e9430cb46bb89380c1027048e9c73587d7799bacd`。Table 3・9（pp. 546, 548）を PNG 画像で確認（テンサイ製糖 日産能力当り資本・石炭比・糖価格） |
| **C00-V9P7** | U.S. Census Office (1902), *Twelfth Census, Vol. IX, Manufactures Pt. III: Starch & Alcoholic Liquors* ([census.gov](https://www2.census.gov/library/publications/decennial/1900/volume-9/volume-9-p7.pdf)) | **利用可**：米国国勢調査（U.S. Gov PD） | PDF `c47f47e439990c7987ada5022932d1b5e0f263cb1941635004b5c3286ba0e9fc`。Table 1, 5, 6, 7（pp. 573, 576, 580）、Alcoholic Liquors Table 1, 10, 11, 13（pp. 597, 612, 614–615）を PNG 画像で確認 |
| **C00-V7P7** | U.S. Census Office (1902), *Twelfth Census, Vol. VII, Manufactures Pt. I: Vinegar and Cider* ([census.gov](https://www2.census.gov/library/publications/decennial/1900/volume-7/volume-7-p7.pdf)) | **利用可**：米国国勢調査（U.S. Gov PD） | PDF `81f09123304de470dcae5b08ba7b4ddcbf5561daad754efa3f3c6ab158dd60e7`。Table 1 p.16（Vinegar and cider 1900 工場数・資本・賃金・原料費・出荷額）を PNG 画像で確認 |
| **MN02** | C. E. Munroe / U.S. Census Office (1902), *Twelfth Census, Chemicals and Allied Products* ([IA](https://archive.org/details/chemicalsalliedp00munruoft)) | **利用可**：米国国勢調査特別報告（U.S. Gov PD） | PDF `077d12223f28f996d5160e9fcc2a4c99b658f79f746d1091b849249063df7ed0`。p.15（Acids, Other than Sulfuric：酢酸生産量と金額）・p.34（木材乾留粗木精・酢酸石灰）を PNG 画像で確認 |
| **BM503** | H. F. Coward & G. W. Jones (1952), *Limits of Flammability of Gases and Vapors*, U.S. Bureau of Mines Bull. 503 ([IA](https://archive.org/details/DTIC_AD0701575)) | **利用可**：米国鉱山局（U.S. Gov PD、既存 `poly1d.toml` と同一 PDF） | PDF `a68f5e2d3b2c21aa0d8e8b6fc6cff009ee053c87b5fca214c23b6729528c06aa`。pp. 85–86 Table 29（エタノール爆発限界・下限飽和温度 10.6 °C・水分 85% 不燃閾値・CO₂ 36% 消炎）を PNG 画像で確認 |
| **ChEBI** | EMBL-EBI ChEBI API（CC BY 4.0、既存 `org1b`/`org1c` と同枠組） | **利用可**：CC BY 4.0（構造・ID・化学式・InChIKey） | D-グルコース `CHEBI:17634` (`3dba8846...`)、D-フルクトース `CHEBI:15824` (`e78b7f77...`)、スクロース `CHEBI:17992` (`ac5aa8fe...`, InChIKey `CZMRCDWAGMRECN-UGDNZRGBSA-N`)、マルトース `CHEBI:17306` (`99b06c3a...`, InChIKey `GUBGYTABKSRVRQ-PICCSMPSSA-N`)、デンプン `CHEBI:28017` (`5a025411...`)。※既存 `substance.glucose` (`poly1d.toml`)・`substance.ethanol` (`org1c.toml`)・`substance.acetic_acid` (`org1b.toml`)・`substance.methanol` (`org1b.toml`) と整合 |

---

## 2. 調査した現実の化学・工程・経済データ

### 2.1 糖とデンプンの組成・物性・19〜20 世紀初頭の分析法 **[史料]**

1. **主要糖質と基本定数**（`TH12-I CARBOHYDRATES`、`TH13-V SUGAR/STARCH`、`AO12`、`W10`）
   - **D-グルコース** $\text{C}_6\text{H}_{12}\text{O}_6$：比旋光度 $[\alpha]_D^{20} = +106^\circ$（溶解直後）→ 平衡 $+52.5^\circ$（Tollens 式 $+52.5 + 0.018796 P + 0.00051683 P^2$、10% 水溶液で $+52.7^\circ$）、10% 水溶液比重 $1.0385$（$15.5^\circ\text{C}$）。Fehling 液を還元（100 mL Soxhlet-Fehling ＝ 無水グルコース $0.475\text{ g}$）、Barfoed 酢酸銅試薬を冷時/微温で還元。
   - **D-フルクトース（果糖）** $\text{C}_6\text{H}_{12}\text{O}_6$：平衡比旋光度 $[\alpha]_D^{20} = -92^\circ$（Parkus & Tollens、標準値 $-93.8^\circ$）、温度係数が極めて大きく $-0.6385^\circ/\text{K}$（$87.3^\circ\text{C}$ でグルコースと大きさが等しく逆符号）。Soxhlet 2 分煮沸での還元力はグルコース比 $475:513$（30 分長時間煮沸の Allihn 法では等値）。
   - **スクロース（ショ糖）** $\text{C}_{12}\text{H}_{22}\text{O}_{11}$：比旋光度 $[\alpha]_D^{20} = +66.502^\circ$（$26\text{ g}/100\text{ mL}$、`TH13-V` Table I）。**非還元糖**（Fehling 液を直接還元しない）。希酸またはインベルターゼで転化糖（等モル D-グルコース＋D-フルクトース）へ加水分解し、還元糖量 $\times 0.95$ で定量。Clerget 式（$20^\circ\text{C}$・200 mm・Ventzke 基準 $26.000\text{ g}/100\text{ mL}$）：
     $$S = \frac{100 (P - I)}{142.66 - T/2}$$
     （$P$：転化前度、$I$：68–70 °C 塩酸転化後の度、$T$：測定温度 °C、`AO12` pp. 40–41）。
   - **マルトース（麦芽糖）** $\text{C}_{12}\text{H}_{22}\text{O}_{11}$：平衡比旋光度 $[\alpha]_D = +137.93^\circ$（Brown-Morris-Millar、Meissel 式 $140.375^\circ - 0.01837 P - 0.095 T$）、10% 溶液比重 $1.0393$（$15.5^\circ\text{C}$）。Fehling 還元力はグルコースの **61.9–62.5%**、**Barfoed 試薬は加熱しないと還元しない**（単糖と二糖の識別点、`W10`・`TH12-I` p. 651）。
   - **デンプン（アミロース／高分子 $\text{(C}_6\text{H}_{10}\text{O}_5)_n$）とデキストリン**：水に不溶、希塩酸加熱・加圧で完全加水分解するとグルコースを与え、理論換算係数 $162.14 / 180.16 = 0.90$（`AO12` p. 53）。**ヨウ素呈色試験**（`W10` p. 71）：デンプン＝濃青色 → 中間体＝紫色 → エリスロデキストリン＝赤褐色 → アクロデキストリン・マルトース＝無色。非発酵性デキストリンは過量の濃厚アルコール（3〜4 倍容、>80%）で沈殿（`TH12-I` `VINEGAR`・`AO12` p. 105）。
2. **原料作物・副産物の現実組成**（`W10` pp. 25–31、`RG21` p. 904）：
   - 高デンプン穀粒（トウモロコシ/大麦型）：デンプン＋少糖 **約 65%**（トウモロコシ ≥65%、大麦 ~65%、ライ麦 >60%）、市販風乾デンプン水分 **12–15%**（`RG21`）。
   - 高水分塊茎（ジャガイモ/キャッサバ型）：ジャガイモ平均デンプン **18%**（粗悪品実測 15.9%）、キャッサバ **23%**（水分 65%）。工業澱粉収率実測（1900 米国ジャガイモ澱粉工場 `C00-V9P7` Table 6）：**14.31%**。
   - 糖質根菜（テンサイ型）：平均スクロース **14%**（範囲 10–25%、実地工場平均 13–16%）、廃糖蜜（ビート糖蜜）約 **50%** スクロース、サトウキビ廃蜜（ブラックストラップ）**55–60%** 全糖（転化糖基準）。
3. **酢およびメタノール混入の古典的分析法**（`AO12` pp. 99–105、`TH12-I` pp. 8–14, 63–64）：
   - **酢酸濃度**：水溶液の比重は **77–80 wt% 付近で極大 `1.0748`（15°C）**をとるため 43 wt% と 100 wt% がほぼ同比重になり、**比重計だけでは定量できない**（Oudemans 表）。**N/10 NaOH 滴定**（$1\text{ mL} = 0.0060\text{ g CH}_3\text{COOH}$、フェノールフタレイン指示薬）と水蒸気蒸留による揮発酸・不揮発酸（硫酸などの偽和鉱酸、メチルバイオレット呈色・$\text{BaCl}_2$ 沈殿・灰分アルカリ度）の分離が定法。
   - **メタノール混入判定**：発酵エタノール自体はメタノールを含まないが、木材乾留の木精や変性アルコールが混入すると **ORG1c の比重計のみでは区別が困難**（メタノールとエタノールの密度が近接）。**Riche-Bardy 法**（ヨウ素＋赤リンでヨウ化アルキル化→アニリン反応→酸化でメチルアニリン紫、純エタノールは赤色・1% メタノールで紫色）、**Trillat 法**（重クロム酸塩酸化→ジメチルアニリン＋$\text{PbO}_2$ 青呈色）、**Leach-Lythgoe 法**（$20^\circ\text{C}$ 浸漬屈折計、同一比重でメタノールは屈折が著しく低い、例：18.38 wt% において EtOH 47.2 vs MeOH 25.4）。

### 2.2 デンプン糖化・アルコール発酵・酢酸発酵の反応・速度・温度条件 **[史料]**

1. **麦芽製造とジアスターゼ糖化**（`W10` pp. 32–48、`TH13-V` pp. 161–162）：
   - 麦芽（大麦相当）：100 kg 穀粒 → 緑麦芽 **140 kg**（含水 42%、ジアスターゼ最大）または乾燥麦芽 **76–78 kg**（50 °C 乾燥で酵素活性 82%、60 °C で 78%、70 °C で 53% へ低下）。穀物仕込みに対し乾燥麦芽 **8–15%**（ジャガイモ等には緑麦芽 3% で可）。
   - ジアスターゼの温度特性：液化最適 **70 °C**（93 °C で完全失活）、糖化最適 **50–55 °C**（63 °C 以上で急減、**80 °C で完全失活**）。回分糖化は **約 80% マルトース＋20% デキストリン** の平衡で止まるが、糖化時に 63 °C 以下を保ち酵素を残せば発酵中に酵母の消費と並行してデキストリンが漸次マルトース化し完全利用できる。
   - 酵母のマルターゼ最適 **40 °C**（55 °C 失活）、インベルターゼ最適 **55 °C**（75 °C 失活）、チマーゼは **41 °C で失活**。野生酵母や一部菌株（例 `S. apiculatus`）はインベルターゼもマルターゼも欠き単糖しか発酵できない（`W10` p. 33）。
2. **酸糖化**（`W10` p. 22、`RG21` pp. 905–910）：
   - 希塩酸または希硫酸で加圧蒸煮（**30–50 psi**、約 135–148 °C）するとデンプンを直接グルコースへ変換（理論 90 部に対し実地 **92–94 部デンプン**から 100 部グルコース生成）。その後炭酸カルシウム等で中和（硫酸カルシウム沈殿・デキストリン残存）。
3. **アルコール発酵**（`TH12-II` `FERMENTATION`、`W10` pp. 50–52, 127–133）：
   - 主反応（Gay-Lussac）：$\text{C}_6\text{H}_{12}\text{O}_6 \to 2\,\text{C}_2\text{H}_5\text{OH} + 2\,\text{CO}_2$（理論エタノール収率：グルコースの **51.11 wt%**、スクロースの **53.80 wt%**）。
   - Pasteur の精密物質収支（スクロース 100 部 ＝ 転化糖 105.36 部あたり実測）：**エタノール 51.11**、**$\text{CO}_2$ 49.42**、**グリセリン 3.16**、**コハク酸 0.67**、**酵母菌体・抽出分 1.00**（理論の **~95.0%** がエタノール、約 4–5% が副生物・菌体）。他にアミノ酸（Ehrlich 経路）由来の **フーゼル油がアルコールに対し 0.1–0.7%**。**メタノールは生成しない**。
   - 発酵熱（Bouffard 1895）：**23.5 kcal / mol グルコース**（$98.3\text{ kJ/mol} \approx 546\text{ kJ/kg}$ グルコース **[推算]**）。
   - 温度・時間：通常 **3〜4 日間（48–96 h）**、仕込み開始温度 **17–23 °C**、反応熱で **30–32.5 °C** まで上昇。Slator の速度測定では 5 °C 付近 $Q_{10}=5.6$、30 °C 付近 $Q_{10}=1.6$ と昇温で急加速するが、32.5–35 °C を超えると酵母衰弱・酢酸菌等の汚染が進む。もろみ最終アルコール濃度は通常 **5–12 wt%**（Balling 見かけ減衰 1° ≈ 糖 0.8% → 約 0.5 vol% アルコール）。
4. **酢酸発酵**（`TH12-I` `ACETIC ACID`、`TH12-II` `FERMENTATION`）：
   - 反応：$\text{C}_2\text{H}_5\text{OH} + \text{O}_2 \to \text{CH}_3\text{COOH} + \text{H}_2\text{O}$（理論：エタノール 1 kg → 酢酸 **1.304 kg** **[推算]**）。空気不足だと揮発性アセトアルデヒド（沸点 20.8 °C）が逃げ収率悪化。
   - **Orleans 緩速法**：木樽（50–100 gal）、約 **25 °C**、仕込みアルコール **3–10%**（10% 超は希釈、3% 未満は遅い）、8–14 日周期／年間樽容量の約 2 倍出荷、製品酢酸 **6–12 wt%**（`B. aceti` の多くは ~6.6% で止まるが管理下では 12% まで、`TH12-II`・`TH12-I`）。
   - **Schützenbach 速醸法**：ブナ削り屑・粒状木炭を詰めた通気塔（高さ 6–13 ft × 径 3–15 ft）、内部温度約 **37 °C**（室温 38 °C）、**4% 以下**のアルコール液なら 1 回通過で全酸化、反復通液で最大 **12 wt%** 酢酸。80 gal 塔 1 基で **15 gal/日** 生産（作業員 1 名で 10 塔担当）。適切運転でも蒸発・アルデヒド揮散による **約 6% の損失**（実収率 ~94% 相当、温度過昇で損失増）。**木材乾留の木酢液に含まれるタール分は極微量でも酢酸菌の働きを完全に阻害する**（`TH12-I` p. 12）。
5. **引火・安全境界**（`BM503` pp. 85–86 Table 29）：
   - エタノール蒸気の空気中爆発範囲：**3.28–18.95 vol%**、純エタノールの下限飽和温度 **10.6 °C**。
   - **水の消炎効果**：水分 **80 wt%** 以上で 105 °C でも着火困難、**水分 85 wt% 以上（エタノール ≤15 wt%）では実質不燃**。したがって発酵もろみ・食酢は火災対象外だが、蒸留後の濃厚エタノール（>15 wt%、特に 50–96 wt%）は強い引火危険を持つ。また **$\text{CO}_2$ > 36%** の雰囲気では火炎伝播しない（一方で発酵室の底部 CO₂ 滞留は酸欠要因）。

### 2.3 工場規模・建設費・市場価格（史料値とゲーム通貨「銀」への換算）

既存設定（`docs/design/econ2-merchant-prices.md`）に基づき、製品・原料価格には **金平価 `$1 = 164.39 銀`**、建設費・労賃には **賃金基準 `$1 = 50 銀`** を適用して換算した **[推算]**。

| 項目 | 一次出典の記載値 **[史料]** | 換算基準・式 **[推算]** | 銀換算値 **[推算]** | 備考 |
|---|---|---|---|---|
| デンプン質穀物原料（トウモロコシ等） | `C00-V9P7` 澱粉工場買入: `462.2M lb = $2.723M` (`$0.01299/kg`); `W10` `$0.70/56 lb = $0.0276/kg` | ×164.39 銀/$ | **2.14〜4.53 銀/kg** | 地域気候により供給差 |
| 高水分塊茎・糖質根菜（イモ／テンサイ） | `C00-V9P7` 馬鈴薯 `237.1M lb = $0.700M` (`$0.00651/kg`); `W10` cull potato `$4/ton`・sugar beet `$4.75–5/ton` (`$0.0044–0.0055/kg`) | ×164.39 銀/$ | **0.72〜1.07 銀/kg** | 75–80% が水のため長距離輸送に不利 |
| ジャガイモ澱粉（工業用前処理品） | `C00-V9P7` Table 6: `33.94M lb = $1.129M` (`$0.07334/kg`) | ×164.39 銀/$ | **12.06 銀/kg** | 原料生イモ 1.07 / 収率 14.3% ≒ 7.5 銀＋加工費 |
| 精製糖／粗糖 | `C00-V9P6` Table 9 テンサイ精白糖 `115.7M lb = $5.581M` (`$0.1063/kg`)、粗糖 `47.8M lb = $1.642M` (`$0.0758/kg`) | ×164.39 銀/$ | 粗糖 **12.46 銀/kg** / 精白糖 **17.48 銀/kg** | ― |
| 工業用変性エタノール（純 $\text{C}_2\text{H}_5\text{OH}$ 相当） | `W10` pp. 86, 101: 95% 変性酒精 卸予想 25–40 c/gal（実績小売 45–60 c/gal、Corn 原料費のみで 25 c/gal）。`1 US gal 95% EtOH ≈ 3.089 kg`（`25–40 c/gal`＝`$0.0809–0.1295/kg`、純 100% 換算 `$0.085–0.136/kg`） | ×164.39 銀/$ | **14.0〜22.4 銀/kg**（中央 **18.0 銀/kg**） | ※`C00-V9P7` 蒸留酒価格 `$1.15/proof gal` は酒税 $1.10/gal を含むため使わない |
| 工業用酢酸（純 $\text{CH}_3\text{COOH}$ 換算） | `MN02` p.15: 米国 1900 市販酢酸（28–90%）`26.60M lb = $426,892`（`$0.03538/kg`、標準 28% 換算 `$0.1264/kg`）、輸入精製酢酸/木酢酸 `292,891 lb = $19,189`（`$0.1444/kg`）。酢酸石灰 `$0.0249/kg`（`4.10 銀/kg` ≒ 酢酸分 `6.7 銀/kg`） | ×164.39 銀/$ | 28% 換算 **20.8 銀/kg**／輸入 **23.7 銀/kg**（目安 **22.0 銀/kg**） | `POLY1c` 木材乾留酢酸と同一物質 |
| アルコール蒸留所（建設費・労働） | `W10` pp. 62–64（実験所 35–40 bu/日 ≒ 0.9 t 穀物/日、50 HP ボイラ；商業所 1,000 bu/日 ≒ 25.4 t 穀物/日 ≒ 9.5 t/日 エタノール、600 HP ボイラ）。`C00-V9P7` 967 所 資本 `$32.55M`（土地・建屋・機械 約 `$16.49M`、実働 3,722 人） | 50 銀/$（例：機械建屋資本 ≒ 6〜12 万円/$50 等価） | **60,000 銀/(原料 t/日)** **[暫定]**（大工場 1〜4 t 原料/人・日） | 小規模〜大規模まで設備選択可 |
| 食酢工場（建設費・労働） | `C00-V7P7` p.16: 1,152 所、平均資本 **`$5,371/所`**（うち運転資金除くと ~$3k–4k）、平均 1.56 人/所（通常期 1 人/所、`TH12-I` 速醸 1 人で 10 塔＝150 gal/日 ≒ **0.57 t 食酢液/日**） | `$5,371 × 50` | **約 270,000 銀/所**（または **40,000 銀/(溶液 t/日)** **[暫定]**） | 小資本でも成立する軽工業 |
| テンサイ製糖／澱粉工場（前処理） | `C00-V9P6` Table 3: 平均日産 616 short ton（559 t/日）、資本 **`$1,097 / (short ton/日)` = `$1,209/(t/日)`**（土地 36・建屋 204・機械 754・運転 103）。`C00-V9P7` 馬鈴薯澱粉 73 所平均 `$11,515/所` | `$1,209 × 50` | **約 60,000 銀/(原料 t/日)** | 高含水作物の産地前処理に向く |

---

## 3. 決めること（案 A・案 B と推奨）

コーディネーターのご判断を仰ぐ論点を 6 点に整理する。原則として **いずれも案 A を推奨** する。

### Q1. 惑星の原料作物（種類・気候依存・名前）[創作]
`docs/design/ferm1-fermentation.md` より、地球の作物名を出さず、実在作物の組成を持つ惑星作物を設ける。
- **案 A（推奨）：気候連動の 3 作物群（`POLY1c` 脱脂乳と同じ気候テーブル＋地域能力方式）＋製糖副生の糖蜜**
  1. **穀粒系（仮称 `stargrain`、組成は乾穀物準拠）**：デンプン **65 wt%**・水 **12 wt%**・蛋白/繊維残渣 **23 wt%**。発芽させて **麦芽（ジアスターゼ源）** も作れる。`semi_arid`〜`humid` で広く供給（特に地域 1・2・3・5）。
  2. **糖質根系（仮称 `sweetroot`、組成はテンサイ準拠）**：スクロース **14 wt%**・水 **78 wt%**・パルプ **8 wt%**。麦芽なしで発酵できるが 78% が水で輸送効率が悪い（産地工場と都市工場の立地差を作る）。温暖〜冷涼の `humid`・`dry_subhumid`・`semi_arid` で豊富（地域 2・4・5 が主力、地域 1・3 は少量高価）。
  3. **塊茎系（仮称 `starchy_tuber`、組成は馬鈴薯準拠）**：デンプン **18 wt%**・水 **75 wt%**・繊維 **7 wt%**。蒸煮＋麦芽または酸糖化が必要だが、乾燥〜高地（地域 3・4・6）を含め気候適応が広い。
  4. **廃糖蜜（粗糖製造時の副生物または港湾輸入 50–55 wt% 糖分）**[任意：FERM1-2 で工場副生にするか検討]。
- **案 B**：穀粒系（デンプン 65%）と糖質根系（スクロース 14%）の **2 種のみ** に簡素化し、塊茎系を省く。
- **推奨の理由（案 A）**：糖化操作（穀粒・塊茎）と直接転化（糖質根）の両方が自然に出て、かつ「生作物の 75–78% 水分を産地で乾燥デンプン・粗糖に減量してから運ぶか、現地で酒にしてから運ぶか」という **立地の変化**（`AGENTS.md` 1 章）が最も綺麗に成立するため。
- **合わせて決めたい点**：上記 3 作物および各微生物の **日本語の表示名（架空名）**（第 5 節の TODO リスト参照）。

### Q2. 惑星の微生物と「仮説と測定の分離」（研究ノート設計）[創作＋研究システム]
`docs/design/ferm1-fermentation.md` より、代謝の化学量論と収率・速度は史料値に準拠しつつ、微生物自体は惑星の生物とし、「仮説」と「測定」を研究ノートで分ける。
- **案 A（推奨）：性格の異なる 2 系統・計 4–5 株を実験試料として用意し、実験で代謝能を特定する**
  - **アルコール発酵菌（酵母群 [創作]）**：
    - ① **標準醸造酵母**：グルコース・フルクトース・スクロース・マルトースを発酵（インベルターゼ・マルターゼ保有）、最適 25–30 °C（41 °C 超で失活）、最大耐性 ~12–14 wt% EtOH、Pasteur 収支（95% 収率＋グリセリン・コハク酸・菌体・微量フーゼル油）。
    - ② **低温発酵酵母**：15–22 °C で安定（最高 28 °C、低温でも `Slator` 曲線に沿って進むが日数は長め）、汚染にやや強い。
    - ③ **野生分離株（単糖限定型、`W10` の *S. apiculatus* 相当 [史料]）**：グルコース・フルクトースは発酵するが、マルターゼ・インベルターゼを持たず **スクロースやマルトース溶液では止まる**（酸転化や麦芽だけでは分解しきれない条件がある理由になる）。
  - **酢酸酸化菌（酢酸菌群 [創作]）**：
    - ① **緩速菌（Orleans 相当）**：20–26 °C 最適、生成酢酸 ~6–7 wt% で頭打ち。
    - ② **速醸菌（Schützenbach 相当）**：30–37 °C 最適、~12 wt% 酢酸まで耐性。**木酢タール存在下で完全失活**。
  - **仮説と測定の分離**：研究ノート上で、菌株ごとにプレイヤーが **仮説項目**（例：利用可能な糖の種類［単糖のみ / 二糖含む / デンプン直接］、適温・失活温度、到達アルコール/酢酸濃度、メタノール生成の有無、木酢液耐性）を立て、実際の実験操作（旋光・Fehling・Barfoed・ヨウ素・蒸留後の Riche-Bardy 検査・滴定）で得た **実測値** と突き合わせて「未検証 → 検証済み」に進める。**メタノールが発酵では一切出ない**ことも実験と Riche-Bardy 試験でプレイヤー自身が確かめる設計とする。
- **案 B**：酵母 1 株＋酢酸菌 1 株のみとし、糖種別や温度違いの比較研究は省く。
- **推奨の理由（案 A）**：単糖・二糖・多糖の分析法（Fehling・Barfoed・Clerget 転化・ヨウ素反応）が単なるフレーバーではなく「どの菌・どの酵素が何を切れるか」を解明する道具として生きるため。

### Q3. 実験台の分析手法（古典分析セット）
- **案 A（推奨）：以下の 6 手法を実験台（`fermentation` パネル）に実装**
  1. **検糖・旋光計（200 mm, 20 °C）＋ Clerget 酸転化**（スクロース転化前後の旋光度変化から非還元二糖を定量）
  2. **Fehling 還元糖滴定** ＋ **Barfoed 試験**（還元糖量測定と単糖 vs マルトース識別）
  3. **ヨウ素呈色反応**（デンプン＝青 / デキストリン＝赤紫〜赤 / 糖化完了＝無色）
  4. **Balling 比重計**（仕込み糖度・発酵見かけ減衰の観察）
  5. **酸度滴定（N/10 NaOH）＋水蒸気蒸留＋塩化バリウム / 灰分試験**（酢酸 % と偽和硫酸・固定酸の判別。高濃度酢酸は Oudemans 比重逆転があるため滴定が不可欠なことも体感できる）
  6. **メタノール検出試験（Riche-Bardy 呈色法 および 浸漬屈折計 20 °C）**（`ORG1c` の比重計との対比で木精混入の有無を 1% 未満まで判定）
- **案 B**：旋光計（転化なし）・Fehling・ヨウ素・アルカリ滴定・Riche-Bardy の 5 種に絞る（Barfoed と屈折計を省略）。
- **推奨の理由（案 A）**：いずれも `AO12` / `TH12-I` で条件・数値が確定しており、実装工数の増分は小さい一方で「分析手法それぞれの盲点と補完関係」が明確になる。

### Q4. 糖化・発酵の物理化学モデルと既存（`ORG1c` / `POLY1c`）との接続
- **案 A（推奨）：Pasteur 実収支・酵素温度活性・タール被毒・`ORG1c` 分留渡しを最初から厳密実装**
  - **糖化**：麦芽（70 °C 液化、50–62 °C で 80:20 マルトース:デキストリン、80 °C 超で不可逆失活）と酸（HCl/H₂SO₄ 加圧加熱で 92–94/100 デンプン収率でグルコース、中和塩残存）。
  - **アルコール発酵**：C/H/O 原子保存＋質量保存（エタノール 51.11、CO₂ 49.42、グリセリン 3.16、コハク酸 0.67、菌体 1.00 / 105.36 転化糖 + 微量フーゼル油）、発熱 `546 kJ/kg グルコース`。出典の温度（15–35 °C、41 °C 失活）・濃度（<14% EtOH）外は進まない／失敗として根拠を返す。
  - **ORG1c との接続**：発酵液をろ過したエタノール–水液を `chemifacta_core::organic_still` と互換な `material.ethanol_water_mixture` ロット（純エタノール＋水）としてそのまま既存 `ORG1c` 単蒸留／精留台へ送れるようにする（フーゼル油・不揮発分を分離した濾液・初留として接続）。
  - **酢酸発酵と `POLY1c` との接続**：エタノール $\to$ 酢酸（最大 12%、蒸発損失 ~6%、木材乾留の粗木酢液 `material.pyroligneous_acid` を混ぜるとタール成分で即失活）。精製酢酸は `POLY1c` と同じ `substance.acetic_acid` として扱う一方、出荷品質上「発酵食酢（抽出物・灰分あり）」と「純酢酸」を見分けられる分析項目を持たせる。
  - **酵母回収**：発酵底滓（lees / 圧搾酵母）を副産物として分離・回収し、次バッチ種菌や出荷品（`yeast`）として計上。
- **案 B**：副生物（グリセリン・コハク酸・フーゼル油）は当面「不揮発残渣」にまとめ、Pasteur の詳細副生物表は後回しにする。
- **推奨の理由（案 A）**：材料収支が完全に閉じ、「なぜ理論値 51.1% に届かないのか」をグリセリンや菌体生成の観測から研究できる。

### Q5. 安全モデル（`ACID2e` エタノール火災 ＋ メタノール混入）[安全]
- **案 A（推奨）：エタノール濃度による火災判定統合 ＋ メタノール汚染ガードを最初から中核・工場仕様に組込む**
  - **火災危険（`BM503` p. 86 準拠）**：水分 **85 wt% 以上**（エタノール ≤15 wt%、発酵もろみ・食酢・希薄アルコール）は `ACID2e` 火災対象外。蒸留後の高濃度エタノール在庫（>15 wt%、特に 67–96 wt% 精留酒精）を `ACID2e` の日次火災対象へ加え、引火点 ~11 °C の危険性として防液堤・避雷針で低減する（重みはナフサ同様 `[暫定]` 設定）。
  - **メタノール混入事故／警告**：発酵工程ではメタノールは生じないが、変性用途で `POLY1c` の木精（`substance.methanol`）を意図せず混ぜたり試薬混同したりしたロットは、食用・発酵製品・一般出荷として不適合（Riche-Bardy / 屈折計で検知、工場出荷前に警告・拒否）。
- **案 B**：火災モデルは `FERM1-2`、メタノール混入による市場ペナルティは将来の特需拡張時に回す。
- **推奨の理由（案 A）**：`docs/design/ferm1-fermentation.md` の安全要件を中核 API 設計段階から型として持っておく方が、後戻りがなく安全なため。

### Q6. 工場の種類・市場・特別発注（`FERM1-2` 向けの事前設計合意）
- **工場構成の案 A（推奨）：3 種類の工場**
  1. **アルコール蒸留所（仮称 `alcohol_distillery`）**：穀粒・塊茎・糖質根（または乾燥デンプン・粗糖）から糖化→発酵→連続精留で高濃度エタノールと副生酵母（および CO₂・蒸留粕）を生産。`default 20 t原料/日`, 建設費 ~`60,000 銀/(原料 t/日)` **[暫定]**。
  2. **食酢醸造所（仮称 `vinegar_works`）**：希釈エタノール（または発酵液）から緩速法／速醸塔を選択して酢酸（溶液・濃縮酢酸）を生産。`default 2 t溶液/日`, 建設費 ~`40,000 銀/(溶液 t/日)` **[暫定]**。
  3. **デンプン・製糖前処理所（仮称 `starch_sugar_works`）**：高水分（75–78% 水）の塊茎・糖質根を産地で乾燥デンプン（13% 水分）または粗糖へ前処理し、運賃を 1/4〜1/6 に圧縮する工場。建設費 ~`60,000 銀/(原料 t/日)` **[推算/暫定]**。
- **案 B**：`alcohol_distillery` と `vinegar_works` の **2 工場のみ**（乾燥デンプン・粗糖の中間加工工場は置かない）。
- **推奨の理由（案 A）**：`starch_sugar_works` があることで、高含水作物の地域と燃料豊富な都市を結ぶ分業・立地選択が生きる。
- **市場の枠組み（案 A 推奨）**：
  - `ethanol`：都市市場（燃料・溶剤需要、`P0 ≈ 18.0 銀/kg` **[推算]**、外市場とも整合、`ECON1b Model A`）
  - `acetic_acid`：既存の `POLY1c` 由来 `acetic_acid` と **同じ `acetic_acid` 市場**（`P0 ≈ 22.0 銀/kg` **[推算]**）へ合流し、木材乾留（広葉樹森林立地）と発酵酢（作物立地）が市場で競合する構造にする。
  - `yeast`（圧搾酵母）：発酵蒸留所の副生＋都市パン醸造向け特別発注／地域需要（案 A：特別発注または小口地域需要、案 B：倉庫在庫＋自家種菌用途のみ）。

---

## 4. 段階の分け方の案（推奨：**案 A：3 段階**）

方針文書およびご指示（「最初は中核と実験台まで」）に合わせ、既存マイルストーン（`ORG1` / `POLY1`）と同じ 3 段階分割を提案する。

- **案 A（推奨）：3 段階分割**
  1. **`FERM1-1`（今回実装・中核と実験台まで）**：
     - 調査出典の台帳追加（`data/ledger/ferm1.toml`、`sources.toml` または新規台帳、ChEBI 糖 4 種＋デンプン、作物・発酵定数・分析テーブル、架空名スロット）
     - `chemifacta-core::fermentation`（糖/デンプン溶液モデル、旋光/Clerget・Fehling・Barfoed・ヨウ素・Balling・酸度滴定・Riche-Bardy/屈折計、麦芽・酸糖化、酵母アルコール発酵＋Pasteur 副生物＋発熱、酢酸発酵＋タール被毒、`ORG1c` 分留渡し互換変換、C/H/O 原子・質量・エネルギー保存則と決定論テスト）
     - `chemifacta-lab::fermentation` 実験台と `chemifacta-research` (`PANELS` への `"fermentation"` 追加、仮説設定・実測照合・研究ノート記録テスト)
  2. **`FERM1-2`（工場・市場・立地・安全・古いセーブ互換）**：
     - `data/economy/fermentation-works.toml`・`fermentation-markets.toml`・惑星気候別の作物供給（`CropSupply`）
     - `chemifacta-core::fermentation::works` と `chemifacta-economy` 工場（蒸留所・食酢所・前処理所）、エタノール・酢酸（POLY1c 合流）・酵母の市場、立地見積り
     - `ACID2e` へのエタノール在庫火災判定とメタノール混入警告の組み込み
     - 古いセーブ読み込み＋日送りバイト列比較テスト
  3. **`FERM1-3`（Godot UI・研究ノート・工場画面・総合検証）**：
     - 実験台 2D UI（糖化・発酵・各種分析・`ORG1c` 連絡）、研究ノート「仮説と測定」比較 UI
     - 地域工場パネル・立地比較画面・倉庫・火災/混入警告表示・`game/text/ja.csv` 翻訳実装
     - `tools/test-godot.sh` スモークテスト

- **案 B（2 段階分割）**：`FERM1-1`（中核・実験台・研究ノート）と `FERM1-2`（工場・市場・立地・Godot UI をすべて一括実装）。
- **推奨の理由（案 A）**：工場・経済層のセーブ互換テスト（`FERM1-2`）と Godot 画面・CSV 文言反映（`FERM1-3`）を分けることで、`cargo test`・古いセーブ検証・UI テストの切り分けが明確になるため。

---

## 5. 要る画面の文言の一覧（すべて `TODO`：答えと一緒に確定）

`AGENTS.md` およびご指示により、未確定の UI 表示文言は仮決めせず `TODO` として一覧化する。地球の作物名（トウモロコシ・大麦・ジャガイモ・テンサイ等）および地球の種名（*S. cerevisiae* 等）は画面に出さない。

### 5.1 原料作物・微生物・材料・製品名（`ferm_panel.material.*` / `works.item.*`）

| キー（仮） | 用途 | 仮の内容（すべて `TODO`） |
|---|---|---|
| `ferm_panel.material.crop_grain` / `works.item.crop_grain` | 高デンプン穀粒作物 | TODO：[創作] 惑星の穀粒作物の表示名（例：粉実、乾穂 など） |
| `ferm_panel.material.crop_sugar_root` / `works.item.crop_sugar_root` | 糖質根菜作物 | TODO：[創作] 惑星の糖質根菜の表示名（例：甘根、蜜塊 など） |
| `ferm_panel.material.crop_starch_tuber` / `works.item.crop_starch_tuber` | 高デンプン塊茎作物 | TODO：[創作] 惑星の塊茎作物の表示名（例：澱芋に代わる架空名） |
| `ferm_panel.material.malt` | 発芽処理した麦芽相当 | TODO：発芽穀粒（ジアスターゼ源）の呼び名 |
| `ferm_panel.material.yeast_standard` / `yeast_cool` / `yeast_wild` | 酵母株 3 種 | TODO：[創作] 惑星のアルコール発酵菌株 3 種の名前（標準株・低温株・単糖限定野生株） |
| `ferm_panel.material.acetobacter_slow` / `acetobacter_fast` | 酢酸菌 2 種 | TODO：[創作] 惑星の酢酸菌 2 種の名前（緩速菌・速醸菌） |
| `ferm_panel.material.glucose` / `fructose` / `sucrose` / `maltose` / `starch` / `dextrin` | 糖・多糖成分名 | TODO：実験台・分析表上の糖名（研究前「未知の還元糖」「未同定糖」等の表現含む） |
| `ferm_panel.material.mash` / `fermented_beer` / `fusel_oil` / `vinegar` | 中間液・副生物・食酢 | TODO：糖化もろみ・発酵もろみ・フーゼル油・食酢の呼び名 |
| `works.item.ethanol` / `works.item.acetic_acid` / `works.item.yeast` / `works.item.dried_starch` / `works.item.raw_sugar` | 工場倉庫・市場品目名 | TODO：エタノール（既存）・酢酸（既存）・圧搾酵母・乾燥デンプン・粗糖の品目名 |

### 5.2 実験台・研究ノート・分析・警告（`ferm_panel.*` / `saved_text.ferm.*`）

| キー（仮） | 用途 | 仮の内容（すべて `TODO`） |
|---|---|---|
| `ferm_panel.title` | 実験台パネル見出し | TODO：発酵・糖質の実験台タイトル |
| `ferm_panel.op.extract_juice` / `saccharify_malt` / `saccharify_acid` | 前処理・糖化ボタン | TODO：搾汁する / 発芽穀粒で糖化する / 酸と加圧で糖化する |
| `ferm_panel.op.ferment_alcohol` / `ferment_acetic` / `send_to_still` | 発酵・蒸留連絡ボタン | TODO：アルコール発酵する / 酢酸発酵する / ろ過してアルコール分留台へ送る |
| `ferm_panel.op.polarimeter` / `clerget` / `fehling` / `barfoed` / `iodine` / `balling` | 糖・デンプン分析ボタン | TODO：旋光計を測る / 酸転化して再測定（Clerget） / フェーリング滴定 / バーフォード試験 / ヨウ素反応 / 糖度計（Balling） |
| `ferm_panel.op.acid_titrate` / `barium_ash` / `methanol_test` | 酸・安全性検査ボタン | TODO：アルカリ滴定（総酸・揮発酸） / 鉱酸・灰分試験 / メタノール混入試験（Riche-Bardy・屈折計） |
| `ferm_panel.look.*` | 外観・ヨウ素/試験色 | TODO：濃青色・赤褐色・無色（ヨウ素）、赤色酸化銅沈殿（Fehling）、赤〜紫色（Riche-Bardy）など |
| `ferm_panel.reading.*` | 測定値フォーマット | TODO：比旋光度 / 還元糖 g/100mL / 糖度 °Balling / 酢酸 wt% / エタノール wt% / 屈折計示度 |
| `ferm_panel.hypothesis.*` | 研究ノートの仮説 UI | TODO：「仮説を立てる」（利用可能な糖・最適温度範囲・メタノール生成の有無・タール耐性）と「実測値との対照」文言 |
| `ferm_panel.note.*` / `refusal.*` | 注記・実験拒否・安全警告 | TODO：温度超過による酵素/菌失活、エタノール耐性上限超過、木酢液タール被毒、水溶液比重逆転の注記、範囲外エラー |
| `saved_text.ferm.*` | 研究ノート保存履歴文 | TODO：記録される操作名・条件・仮説判定ログ文 |

### 5.3 工場・地域供給・立地比較・事故（`works.ferm.*` / `regional_inventory.*` / `location_study.*`）

| キー（仮） | 用途 | 仮の内容（すべて `TODO`） |
|---|---|---|
| `works.name.alcohol_distillery` / `vinegar_works` / `starch_sugar_works` | 工場名 3 種 | TODO：アルコール蒸留所 / 食酢醸造所 / デンプン・製糖所（各説明文 `works.ferm.description.*` 含む） |
| `works.ferm.method.*` | 運転方式選択 | TODO：麦芽糖化 vs 酸糖化、Orleans 緩速法 vs Schützenbach 速醸法、生作物仕込み vs 前処理品仕込み |
| `works.ferm.row.*` / `reason.*` / `limit.*` | 日次収支・停止理由・減産理由 | TODO：作物・酵母・石炭・水・硫酸/消石灰・硫安（発酵栄養）・停止理由（作物不足、タール混入、メタノール汚染出荷停止等） |
| `works.ferm.hazard.ethanol_fire` / `methanol_adulteration` | 安全警告表示 | TODO：高濃度エタノール在庫の引火危険（ACID2e 防液堤・避雷針）、メタノール混入警報 |
| `regional_inventory.crop.*` / `ferm_market.*` | 地域作物発注・市場説明 | TODO：気候別の作物供給上限・注文 UI、在来品（醸造酒・伝統酢）との市場説明 |
| `location_study.*ferm*` | 立地比較画面の項目・注記 | TODO：1 t あたり建設費・原料費（生作物 vs 乾燥デンプン・粗糖）・輸送費比較注記 |

---

## 6. FERM1-2 実装報告（工場・作物供給・市場・安全・立地比較）

方針：`docs/design/ferm1-fermentation.md` 末尾「FERM1-2 の方針」。範囲は中核・経済・惑星・セーブ。画面と確定の文言は FERM1-3。

### 6.1 作ったもの

| 層 | 内容 |
|---|---|
| 中核 `fermentation/works.rs` | 倉庫の材料（`Lot`）と実験台の材料（`OrganicLot`）の相互変換、前処理所の 3 方式（麦芽・甘根の搾汁と煮詰め・丸芋のデンプン洗い出し）、蒸留所（仕込み → 糖化 → 発酵 → 酵母の圧搾 → 単式蒸留）、酢の工場（酢づくり菌の酸化、樽式／塔式）、出荷の検査（メタノール）、火災の対象（強い酒精）。どの工程も入口と出口の元素を 1e-9 の相対誤差で照合する。1 日分が実験台の上限（5 t）を超えるときは、同じ大きさの桶（3 t）を並べて数倍する（モデルは比例）。設定は `data/ferm1/works.toml`。 |
| 経済 `regional/works/ferm.rs` | 工場 3 種（`StarchSugarWorks`「前処理所」・`AlcoholDistillery`「蒸留所」・`VinegarWorks`「酢の工場」）。大きさ・人員・建設費は `data/economy/fermentation-works.toml`。倉庫から作物・麦芽・乾燥デンプン・糖蜜・酒精を取り、不足する分だけ石炭（熱）・川の水・商人の硫酸とチョークを使う。廃棄は 蒸留かす→川、搾りかす・汚泥→土地、発酵ガス・蒸気→大気。硫酸は POLY1c-2.1 と同じく倉庫の分を先に使い、足りない分を商人から買う。 |
| 経済 `crop_supply.rs` | 作物の地域供給（穂実 `grain`・甘根 `root`・丸芋 `tuber`）。乳の供給と同じ仕組み：地域の気候帯ごとに年の上限と値段の段階、常設の注文（`Command::SetCropOrder`）、毎日の配達（`DayReport.crop_deliveries`）、元帳の行 `LEDGER_CROPS`。 |
| 市場 | `Ware::Ethanol`（純エタノール）、`Ware::AceticAcid`（純酢酸）、`Ware::PressedYeast`。ECON1b モデル A（`data/economy/fermentation-markets.toml`）。 |
| 安全 | 蒸留所に防油堤・避雷針（ACID2e の精製所と同じ価格）。倉庫の強い酒精（エタノール 15 質量% 超）が火災の対象（重みは精製所の灯油と同じ。理由は 6.3）。火災・延焼・都市への補償・助言は ACID2e の仕組みを `IncidentKind::Distillery` として使う。出荷の検査：メタノールが 0.01 質量%（`inspection.methanol_limit_fraction`）を超える酒精は売れず、酢の工場も止まる。 |
| 惑星 | 建設・見積り・設定変更・防油堤・避雷針（`World::build_ferm_works` ほか）、作物の注文と地域の供給の表（`set_crop_order` / `crop_supply_view`）、3 品の売却（`ware_item` / `ware_goods`）、地域間輸送の荷の種類（`network.rs`）、立地比較 2 種（`ferm_site.rs`）。 |
| セーブ | 新しい項目はすべて `Option` で、無いときは書き出さない。古いセーブのバイト一致は 6.5。 |

### 6.2 コーディネーターから任された判断

1. **圧搾した醸し菌（酵母）の形**：生の湿った塊（水 70%、`pressed_moisture`）として出荷する。乾燥酵母は作らない。出口は小さな市場 `Ware::PressedYeast`（特別発注にはしない）。理由は、蒸留所の副産物に買い手がないと倉庫に溜まり続けるため。値段と需要は [暫定]（出典を読んでいない）。
2. **酢酸の P₀ 22 銀/kg の扱い**：POLY1c の木材乾留の酢酸と酢の工場の酢酸を **同じ品目 `acetic_acid`・同じ市場 `Ware::AceticAcid`** にした（元の POLY1c に酢酸の市場は無く、倉庫に貯めるだけだったので、新しい市場を作って合流させた）。純酢酸の質量で売る（P₀ 22 銀/kg は 28% 酢酸 20.8・輸入精製酢酸 23.7 の間 [推算]）。市場は最初の木材乾留所または酢の工場で始まる。木材乾留所の酢酸もこの市場で売れるようになる。
3. **作物ごとの気候の向き不向き [暫定]**：穂実は乾いた半湿潤の平野が最良（上限 1.5 倍・値段 0.85 倍）、湿潤は 1.2 倍、半乾燥は 1.0 倍、乾燥は 0.3 倍、極乾燥は 0.03 倍。甘根は水を要する（湿潤 1.5 倍・乾燥 0.1 倍）。丸芋は最も広い範囲で育つ（湿潤 1.3、半乾燥でも 0.8）。基準の値段は穂実 3.0・甘根 0.85・丸芋 0.95 銀/kg（Wiley 1910・Census 1900 の換算、2.3 節）。年の上限は基準 120/200/200 kg/人・年。気候帯ごとの倍率は出典が無く [暫定]。

### 6.3 判断した点（報告）

- **火災の重み**：エタノールを精製所の「灯油」と同じ重み（1 kg あたり）にした。`refinery_reference_stock_kg`＝50 t を超えると確率が上がり、上限は 5 倍。エタノール蒸気の爆発範囲は 3.28–18.95 vol%（BM503、2.2 節 5）で、灯油より引火しやすい側だが、重みを変える数値の出典は読んでいない [簡略化]。
- **15 質量%**：BM503 の記載（15 質量%以下は引火対象外）。ビール（約 12 質量%）は火災の対象外で、蒸留した酒精（一回の単式蒸留で約 23 質量%）は対象。
- **単式蒸留だけ**：蒸留所は 1 回の単式蒸留（「低酒精」）までで、精留塔による 95% 近くへの濃縮は作らない。酢の工場はこの酒精を薄めて使う。
- **メタノールが酒精に入る経路**：今のゲームには、発酵で酒精にメタノールが入る経路が無い（ペクチンからの微量のメタノールは作っていない）。検査は、外から倉庫に入った酒精（試験ではその注入）で動く。実際に混入する経路は、木精を酒精に混ぜる設計（FERM2 以降）が入ったときに意味を持つ。
- **作物の輸送**：地域間では、根・塊茎は石炭と同じ荷、穀・麦芽・乾燥デンプン・酵母は袋、糖蜜・酒精は樽として運ぶ（M11 の荷に食品の種類が無いため [簡略化]）。
- **前処理所の経路の比較**：立地比較「エタノール」は、前処理を要しない「穂実＋酸糖化」の 1 通りだけを比べる（麦芽・デンプン・糖蜜の経路は前処理所が先に要るため、比較に含めていない [簡略化]）。

### 6.4 出典との照らし合わせ（合わせ込んでいない）

| 項目 | ゲームの値 | 出典 | 判定 |
|---|---|---|---|
| 麦芽の収量 | 穀 1000 kg から乾麦芽 740–800 kg の範囲（試験の判定幅）。呼吸で失うデンプンは 23% [暫定] | 2.2 節 1：穀 100 kg → 乾燥麦芽 76–78 kg（Wiley 1910） | 範囲内（呼吸損失率 23% はこの収量に合う値として置いた [暫定]。出典に呼吸損失率の記載は読んでいない） |
| 穀からのエタノール収量 | 穂実（デンプン 65%）20 t → 酒精中の純エタノール 約 5.7 t（**0.287 kg/kg 穀**） | 理論：デンプン 1 kg → グルコース 1.111 kg → エタノール 0.5111 倍＝0.568 kg/kg デンプン → 穀 0.369 kg/kg（2.2 節 3 の 51.11%）。Pasteur の収支は理論の約 95%（2.2 節 3） | ゲームは理論の **78%**。差は、糖化で残るデキストリン、酵母・副生物（Pasteur の約 5%）、蒸留の損失による。実際の蒸留所の収率の出典は読んでいないので、実測との優劣は判定しない（合わせ込んでいない） |
| ビールの濃さ | 発酵後 11.8 質量% | もろみ最終アルコール濃度は通常 5–12 wt%（2.2 節 3） | 範囲内 |
| 酒精の濃さ | 約 23 質量%（単式蒸留 1 回、`still_efficiency` 0.7） | 出典は読んでいない。ORG1c の Rayleigh 分留の考え方を単段で使った [簡略化] | 判定しない |
| 食酢の収量 | 理論 1.304 kg 酢酸/kg エタノール（試験は 1.0–1.304 の範囲）、塔式は 6% 損失 | 2.2 節 4：理論 1.304、塔式の損失 約 6% | 一致 |
| 建設費・人員 | 蒸留所 60,000 銀/(t/日)、酢 40,000 銀/(t/日) | 2.3 節 | 出典から換算した [推算] |
| 製造原価 | エタノール 11,434–12,096 銀/t（市場の中心 18,000）、酢酸 10,921 銀/t（22,000） | 市場の P₀（2.3 節） | 原価＜市場価格（利ざやは残る）。値は合わせ込みではない |

### 6.5 確かめたこと

| 項目 | 結果 |
|---|---|
| 保存則 | 中核：全バッチの元素照合（1e-9）。経済・惑星：日ごとの works 元素収支とプラネットの質量収支が毎日閉じる（`ferm1_works` 惑星 5 件・経済 4 件・中核 8 件の試験）。 |
| 決定論 | 同じ初期状態から 2 つの世界を 6 日進めて `save_json` がバイト一致（`ferm_works_save_load_and_replay_identically_and_stay_quick`）。火災の判定は日・シードで決まる乱数。 |
| 日送りの性能 | 3 工場が動く 1 日（デバッグビルド、世界 2 つ）0.17 秒（上限 5 秒）。 |
| 立地比較 | エタノール（1 t あたり）：地域 2 で 11,434 銀（穂実 9,412）、地域 3 で 12,096 銀（穂実 10,457）。穂実の値段・石炭・輸送費で順位が変わる。酢酸：蒸留所の酒精を使って 10,921 銀/t。蒸留所が無いと `NoSpiritSource`、気候が穂実を供給できないと `NoCropSupply`。 |
| 古いセーブのバイト一致 | 6.6 |
| 全体の検証 | `tools/test-rust.sh`：1582 件＋文書 5 件が通った（失敗 0）。`cargo clippy --workspace --all-targets -- -D warnings` 警告なし。`cargo fmt --all -- --check` 差分なし。Godot `tools/test-godot.sh --only w3`：647 チェック PASS。 |

### 6.6 古いセーブ

- 変更の前（`b417a46`）の worktree を `/dev/shm` に作り、樹脂の鎖（木材乾留所・ホルマリン・フェノール 2 種・フェノール樹脂・カゼイン樹脂、乳の注文）の 8 日目のセーブ A と、さらに 6 日進めたセーブ B を書いた。
- 現在のビルドで A を読み直して書き出すと、A とバイト列で同じ。そのまま 6 日進めると B とバイト列で同じ（台帳の内容のハッシュも同じで、置き換え不要だった。新しい項目はすべて `Option` で、無いときは書き出さないため）。
- 一時のテスト・worktree・ターゲットは消した。

### 6.7 FERM1-3 向けの文言キー（すべて TODO。5.3 に追加するもの）

| キー（仮） | 用途 |
|---|---|
| `works.name.starch_sugar_works` / `alcohol_distillery` / `vinegar_works` | 工場の名前（方針の仮称：前処理所・蒸留所・酢の工場） |
| `works.ferm.method.pre.malting` / `sugar_press` / `starch_extraction` | 前処理所の方式（麦芽・搾汁・デンプン洗い出し） |
| `works.ferm.method.saccharify.malt` / `acid` | 蒸留所の糖化方式 |
| `works.ferm.method.base.grain` / `dried_starch` / `syrup` | 蒸留所の仕込みの材料 |
| `works.ferm.strain.brewing_1` / `brewing_2_cold` / `wild_monosaccharide` | 醸し菌の株（1 号・2 号（低温）・野生） |
| `works.ferm.strain.acetic_slow_cask` / `acetic_fast_tower`、`works.ferm.method.acetic.cask` / `tower` | 酢の工場の株と方式（樽式・塔式） |
| `works.ferm.safeguard.bund` / `lightning` | 蒸留所の防油堤・避雷針 |
| `works.ferm.reason.*`（`no_grain` `no_sugar_root` `no_tuber` `no_malt` `no_dried_starch` `no_sugar_syrup` `no_spirit` `methanol_in_spirit` と既存の `no_fuel` `no_water` `no_reagent_funds` `no_reagent_road` `operating_funds` `damaged`） | 止まっている理由 |
| `works.ferm.limit.*`（`grain` `sugar_root` `tuber` `malt` `dried_starch` `sugar_syrup` `spirit` `methanol_in_spirit` `fuel` `water` `reagent_road` `reagent_funds` `funds`） | 減産の理由 |
| `works.ferm.row.*` | 日の記録の行（feed_kg・used_kg・coal_kg・water_t・released_kg・reagent_silver・strength・beer_ethanol_fraction） |
| `works.ferm.released.kiln_gas` / `evaporator_vapour` / `press_pulp` / `dryer_vapour` / `starch_pulp` / `starch_effluent` / `vat_gas` / `stillage` / `saccharification_sludge` / `acetic_gas` | 廃棄の出口の名前 |
| `works.item.ferm_grain` / `ferm_sugar_root` / `ferm_tuber` / `malt` / `dried_starch` / `sugar_syrup` / `ethanol` / `pressed_yeast` | 倉庫の品目名（酢酸は既存 `acetic_acid`） |
| `works.refusal.invalid_ferm_rate` / `invalid_ferm_works` / `invalid_ferm_safeguard` / `no_ethanol` / `no_acetic_acid` / `no_pressed_yeast` / `methanol_in_spirit` | 拒否の文 |
| `incident.kind.distillery` | 事故の施設名（蒸留所） |
| `ware.ethanol` / `ware.acetic_acid` / `ware.pressed_yeast` | 市場の品目名 |
| `regional_inventory.crop.*`（`grain` `root` `tuber`、注文・上限・値段・今日の買える量） | 作物の地域注文の画面 |
| `saved_text.ledger.crops`（現在の仮の元帳の行は `LEDGER_CROPS`＝「作物（穂実・甘根・丸芋）」） | 元帳の行 |
| `location_study.ethanol` / `location_study.acetic_ferm`、費目 `raw:grain` `raw:sulfuric_acid` `raw:chalk` `raw:ethanol` `transport:ethanol` `transport:acetic_acid` `transport:ferm_grain` `transport:chalk`、未見積り `no_crop_supply` `no_spirit_source` | 立地比較（「エタノール」「酢酸（発酵）」） |

### 6.8 できていないこと・限界

- 画面と確定の文言は FERM1-3（6.7 のキーはすべて TODO。`LEDGER_CROPS` の元帳の行だけ仮の文言「作物（穂実・甘根・丸芋）」を入れてある）。Godot 側は、今ある画面を壊さないよう `ferm: None` を通しただけで、新しい工場の画面は無い。
- 蒸留所は単式蒸留 1 回まで（強い酒精 95% への精留は無い）。メタノールが酒精に入る経路は、外から倉庫に入った酒精だけ（6.3）。
- 立地比較「エタノール」は穂実＋酸糖化の経路 1 通りだけ。酢酸（発酵）は蒸留所の酒精の原価（作物・薬品・人員・建設・償却、石炭は含まない）を使う。
- 圧搾酵母の市場・エタノールの需要（1 kg/人・年）・作物の気候倍率・火災の重みは [暫定]（出典を読んでいない）。

---

## 7. FERM1-3 実装報告（画面・文言・検証・`main` 取り込み）

### 7.1 実装したもの

- **「発酵と糖の実験」画面**（[fermentation_panel.gd](../../game/scripts/fermentation_panel.gd)・[ferm_lab_session.rs](../../crates/chemifacta-godot/src/ferm_lab_session.rs)）：実験台の「実験の画面 ▾」（[lab_bench.gd](../../game/scripts/lab_bench.gd)）から開く 3 列構成。
  - 左列：容器・在庫一覧（組成や正体は非表示）、観察する、量る（作業に含めず確認可能）、注ぐ。
  - 中央列：作業の下書き（「搾る」「芽出し穂実で糖化する」「酸と熱で糖化する」「醸し菌で発酵させる」「酢づくり菌で発酵させる」「こして蒸留へ回す」「旋光を測る」「酸で転化して旋光を測り直す」「フェーリング液で滴定する」「バーフォードの試験をする」「ヨウ素で調べる」「糖度計で測る」「アルカリで滴定する（全酸・揮発する酸）」「鉱酸と灰分を調べる」「メタノールの混入を調べる」）、結果・異常通知（高温停止・高エタノール停止・タール中毒・定常前注意など）。
  - 右列：N2d 共通部品 `StudyColumn`（[fermentation.rs](../../crates/chemifacta-lab/src/fermentation.rs) の `ETHANOL_FRACTION`・`ACETIC_FRACTION`・`REDUCING_SUGAR` と [measurands.rs](../../crates/chemifacta-research/src/verification/measurands.rs)・[work/panel.rs](../../crates/chemifacta-research/src/work/panel.rs) を接続し、エタノール濃さ等を主張・事前予測・再現で検証済みまで進められる）。下部で菌株ごとの「**仮説：**」（使える糖・よく育つ温度・メタノールをつくるか・タールに耐えるか、「仮説を記録する」）と「**測定：**」（実験記録からの実測要約）を明確に分離して表示。
  - 保存・復元：[notebook_workspace.gd](../../game/scripts/notebook_workspace.gd) に任意の `"fermentation_json"` を追加（未使用時は `null` で書き出さず、古いセーブ互換性を維持）。
- **3 工場・作物注文・市場・立地の比較・事故**（[ferm_works.rs](../../crates/chemifacta-godot/src/economy_session/ferm_works.rs)・[works_panel.gd](../../game/scripts/works_panel.gd)・[regional_inventory.gd](../../game/scripts/regional_inventory.gd)・[location_study.gd](../../game/scripts/location_study.gd)・[incident_panel.gd](../../game/scripts/incident_panel.gd)・[planet.gd](../../game/scripts/planet.gd)）：
  - **前処理所**（`starch_sugar_works`）・**蒸留所**（`alcohol_distillery`）・**酢の工場**（`vinegar_works`）の建設見積り・建設・1 日の処理量・方式（麦芽/搾汁/デンプン、穂実/デンプン/シロップ・糖化・酵母株、樽式/塔式）と安全の工夫（蒸留所の防油堤・避雷針）、停止・減産理由、日次行（使用量・産出物・蒸留所の麦芽ビール酒精・最終酒精・石炭・水・排出・薬品代）、拒否メッセージを実装。
  - **作物の注文**：地域倉庫欄に「作物の注文」（穂実・甘根・丸芋の気候・1 日の注文・値段・上限・今日買える量・変更結果を実装）。
  - **市場と事故**：エタノール・酢酸・圧搾した醸し菌の在来生産者欄と市場売却（メタノール混入時の出荷拒否を含む）、蒸留所火災の地域ログ・惑星通知を追加。
  - **立地の比較**：「エタノール（蒸留所）」「酢酸（発酵）」の比較、「この場所に蒸留所／酢の工場を建てる」遷移、未見積り理由を実装。
- **地図の印と凡例**（[region_map.gd](../../game/scripts/region_map.gd)・[ja.csv](../../game/text/ja.csv)）：同梱フォント（`NotoSansJP.ttf` / `JetBrainsMono.ttf`）に存在し既存・POLY1d-3 と重複しない 3 記号を採用（前処理所 `◧` U+25E7・蒸留所 `◨` U+25E8・酢の工場 `◪` U+25EA）し、凡例末尾（POLY1d の 4 工場の直前、全 32 工場）へ配置。

### 7.2 文言・TODO と `main`（POLY1d-2・POLY1d-3・ELEC3）マージ解決

- `docs/design/ferm1-fermentation.md` の「FERM1-3 の文言」に沿って `game/text/ja.csv` へ全文言（194 キー）を登録し、既存 `FERTILIZER_TITRATION`（「酸の滴定」）と重複する手法名・`LEDGER_CROPS`（「作物（穂実・甘根・丸芋）」→ `saved_text.ledger.crops`「作物」）を [saved_text.gd](../../game/scripts/saved_text.gd)・[inline-exceptions.json](../../docs/text/inline-exceptions.json) へ接続した。
- **設計に無く仮に置いた UI 文言・キー**（TODO：名称調整の余地あり）：
  - `ferm_panel.input.*`（操作入力欄の短い見出し：`ferm_panel.input.root`・`water`・`strain`・`temperature`・`hours`・`method`・`pour_to` 等）
  - `ferm_panel.target.*`・`ferm_panel.strain.section_title`（「菌の性質」）・`ferm_panel.strain.measured.*`（実測要約行）・`ferm_panel.look.*`（「泡立つ液」以外の汎用・色見出し）・`location_study.build_ui.notice_ferm_*`（既存帯＋単位の連結）。
- **`main`（`df2c4e0`）マージと不具合修正**：
  - `chemifacta-economy`（`lib.rs`・`market.rs`・`ceramics_market.rs`・`regional/works.rs`・`kilns.rs`・`ammonium_sulfate.rs`・`superphosphate.rs`・`soap.rs`・`explosives.rs`）、`chemifacta-planet/src/world.rs`、`chemifacta-research/src/work/panel.rs`、`chemifacta-godot`（`economy_session/works.rs`・`planet_view.rs`）、GDScript（`works_panel.gd`・`location_study.gd`・`regional_inventory.gd`・`region_map.gd`・`incident_panel.gd`・`planet.gd`・`research_notebook.gd`・`sandbox_workspace.gd`）、`ja.csv`・`inline-exceptions.json`・`tools/test-godot.sh`・凡例スモークテスト（`txt2` 含む）の競合を、FERM1-2/3 と POLY1d-2/3・ELEC3 の双方を残す形で解消し、`ja.ja.translation` を `--import` で再生成した。
  - `ferm13w` 実行で見つかった水収支不整合（[ferm.rs](../../crates/chemifacta-economy/src/regional/works/ferm.rs) の `ferm_need` が蒸留所の発酵熱冷却水量 `batch.ferment_heat_kj / (4.18 * 10.0)` を含めず `draw_river` が河川残量を超過していた点）を修正し、`ferm_need` と `step_ferm_works` の水量を一致させた。

### 7.3 検証結果・撮影

- **UI テキスト・フォント**：`python3 tools/check-ui-text.py` が PASS（5,219 キー、未登録の日本語リテラル 0、例外 341 件）。`text`（5,219 件）・`txt2`（280 チェック、278 ファイル・6,568 文字で欠字 0・32 工場凡例重複なし）・`txt3`（101 チェック、32 ルート）がすべて PASS。
- **FERM1-3 専用スモークテストと撮影**（[tools/capture-ferm13.sh](../../tools/capture-ferm13.sh)）：
  - `ferm13`（[ferm13_smoke_test.gd](../../game/tests/ferm13_smoke_test.gd)）：画面操作のみで甘根の搾汁・麦芽/醸し菌発酵・単式蒸留・糖度計/メタノール試験を行い、エタノール濃度の主張・事前予測・独立試料による再実験で `Verified`（検証済み）到達、菌の仮説・測定分離、高温/タール中毒通知、メタノール混入検出、保存・旧セーブ互換・決定論を検証（ヘッドレス 435 チェック／撮影時 440 チェック PASS）。
  - `ferm13w`（[ferm13w_smoke_test.gd](../../game/tests/ferm13w_smoke_test.gd)）：立地比較・蒸留所/前処理所/酢の工場の建設・作物注文・日次行・防油堤/避雷針・株/糖化変更での防油堤保持・市場売却・地図凡例を検証（ヘッドレス 232 チェック／撮影時 242 チェック PASS）。
  - 撮影：[`docs/godot/ferm13-*.png`](../godot/) 計 14 枚を生成し、研究ノート検証済み・菌の仮説と測定・蒸留所設定と防油堤・作物注文・市場・地図記号を目視確認した。
- **マージ後の周辺スイート（Godot）**：`w3`（647）・`poly1d3`（420）・`poly1d3w`（342）・`n2d`（635）・`acid2d1`（212）・`acid2d2`（189）・`acid2e`（134）・`elec2d`（266）・`hp1d`（292）・`hp1e2`（302）・`pet1d`（643）・`org1f2`（411）・`poly1e`（310）・`poly1c3`（438）・`poly1c3w`（425）がすべて PASS。
- **Rust**：`cargo test -p chemifacta-lab --lib --test all`（6 + 150 passed）、`cargo test -p chemifacta-economy --lib --test all`（43 + 200 passed）、`cargo test -p chemifacta-planet --lib --test all`（1 + 169 passed）、`cargo test -p chemifacta-research --lib --test all`（3 + 112 passed, 1 ignored）、`cargo test -p chemifacta-godot --lib`（164 passed, 4 ignored）、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check` がすべて通過。
- **古いセーブ**：`/dev/shm` 上に基準コミット `df2c4e0`（`main`）の一時作業ツリーを構築し、地域 3 に採炭・伐採所・炭焼き窯・コークス炉を建て 5 日進めたセーブを現行版で読み込んで再保存および 10 日進行（`planet_audit().balanced == true`）を比較。台帳の内容ハッシュ変更（`fnv1a64:3b3062cd3e271c97` → `fnv1a64:3dbc97af42e1d90e`）を置換すると再保存（`RESAVE_NORMALIZED_BYTES_EQ=True`）・10 日後（`AFTER10_NORMALIZED_BYTES_EQ=True`）ともバイト列が完全一致し、一時作業ツリーと生成物を削除した。
