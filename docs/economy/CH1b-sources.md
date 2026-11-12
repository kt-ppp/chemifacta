# CH1b 付録 — 史料・データ（出典・頁・確かめた方法）

2026-11-12。すべて公有の刊行物（archive.org の全文スキャン）か公的機関の公開資料。有料の資料は使っていない。
記号：**A**＝史料の本文で値を直接確かめた。**D**＝確かめた値からの計算。**E**＝推算（方法を書く）。換算は BAL2（£1＝20s＝240d、2s6d＝100 銀、£1＝800 銀、long ton＝1,016.0469 kg、銀/kg＝0.787365 ×（£/long ton））、1 フラン＝£1/25＝32 銀（BAL6）。

## 1. 史料の一覧

| 番号 | 史料 | 識別子・URL | 使った頁 | 確かめ方 |
|---|---|---|---|---|
| **L1** | Georg Lunge, *A Theoretical and Practical Treatise on the Manufacture of Sulphuric Acid and Alkali*, vol. I（Sulphuric acid）, 2nd ed., London 1891（BAL6 の H3 と同じ本） | `atheoreticaland10lunggoog` <https://archive.org/details/atheoreticaland10lunggoog> | p.76（硝石の費用と値段）、p.362（室の大きさ）、p.755（市販の硝石の純度）、pp.769–771（硫酸の原価・工場の建設費・1889 年の英国の原価）、pp.881–883（用途と統計） | p.76・p.770・p.771 は**ページの画像**で読んだ（IIIF：`https://iiif.archive.org/iiif/atheoreticaland10lunggoog$<n>/…`、p.76＝n110、p.770＝n820、p.771＝n821）。ほかは OCR 全文（`_djvu.txt`） |
| **L2** | 同書 vol. II, 1st ed., 1880（BAL6 の H1） | `atheoreticaland01lunggoog` | pp.584–585（Gossage の 1861 年 Lancashire の原料の値段） | BAL6 が画像で確認済み（BAL6-sources.md 2.1） |
| **S2・S4** | BAL2 の S2（*The Chemist and Druggist* 1861-07-15 の相場表）・S4（Heeren 1852、Wicklow の黄鉄鉱） | BAL2.md | — | BAL2 のまま |
| **C1** | 1881 年の英国の国勢調査（連合王国 34,884,848 人＝英国 29,710,012＋アイルランド 5,174,836） | <https://en.wikipedia.org/wiki/1881_United_Kingdom_census>、<https://visionofbritain.org.uk/census/EW1881GEN/11> | — | Web 検索の要約（二つの資料の表が同じ数で、和も合う） |
| **W1** | WHO global air quality guidelines（2021）, ISBN 9789240034228 | <https://www.who.int/publications/i/item/9789240034228> | 推奨値の表 | **一次資料の PDF は自動の取得が 403 で拒否**された。値は二次資料（<https://www.iqair.com/newsroom/2021-who-air-quality-guidelines>、<https://dieselnet.com/news/2021/09who.php>）の表で確かめた |
| **T1** | 水の蒸発熱：CODATA の標準生成エンタルピー H2O(l) −285.830、H2O(g) −241.826 kJ/mol → 44.004 kJ/mol（298.15 K） | CODATA Key Values for Thermodynamics（NIST WebBook の H2O と同じ値） | — | 既知の定数 |

## 2. 値（A）と頁

### 2.1 硝石（ソーダ硝石、チリ硝石）
- **L1 p.76（画像）**：「The total cost of sodium nitrate, up to its reaching European ports, in 1871, amounted to **£8 18s.** per ton, which leaves a good margin for profit at the average price of **£12** (it has reached £16 and more).」
  - OCR は「£8 ISs.」で 15s とも 18s とも読めた。**画像で 18s と確かめた**。
- **L2 pp.584–585（BAL6 が画像で確認）**：Gossage、1861 年の Lancashire の値段：nitrate 1 cwt 12s（＝£12/ton）。
- L1 pp.766–767・771：英国の工場の原価計算の硝石の単価：£15（年不明、Lunge 自身の工場）、£16、£12（1873）、£11（1876）、**£9 9s（1889）**。
- L1 p.755：「The consumption of nitre is stated … in percentages of commercial nitrate; and in the latter case either **95, 96, or 97** per cent. is assumed.」

### 2.2 硫酸工場の建設費（L1 pp.770–771、画像）
Sorel による La Roseraie（フランス）の装置の実際の原価、土地を除く（フラン）。

| 区分 | 項目 | フラン |
|---|---|---:|
| 1. 建物 | Chamber-sheds（煉瓦） | 50,700.90 |
| | Furnace-shed | 15,147.15 |
| | Steamboiler-shed | 9,269.10 |
| | Foundations and timber-work for Glover and Gay Lussac | 14,604.35 |
| | Main flue | 3,940.55 |
| | Chimney（内径 2 m、高さ 40 m） | 13,088.35 |
| | 小計 | 106,750.40 |
| 2. 装置 | Pyrites-burners | 31,686.70 |
| | Glover tower | 26,188.75 |
| | Chambers（4,500 m³ ＝ 約 160,000 ft³） | 74,131.80 |
| | 2 Gay Lussacs, 20 m high | 22,804.10 |
| | Exit-gas tube | 6,157.15 |
| | Steam-pipes | 4,541.25 |
| | Acid-tanks and acid-eggs | 15,144.55 |
| | Tools | 943.05 |
| | 小計 | 181,597.35 |
| 3. ボイラー・機関 | 2 steam-boilers and setting 21,267.60、air-pump 9,167.15、water-pump 7,114.55、fan-blast 3,192.50 | 40,741.80 |
| | **合計** | **329,089.55** |

同頁：「This apparatus is capable of making **6000 tons of O.V. per annum**, with the "forced work" …, viz. a chamber-space of only 11 or 12 cubic feet per lb. of sulphur burnt. This is made possible by the extraordinarily great size (and cost) of the nitre-recovery apparatus. If this had been made of the usual dimensions, the cost would have been about **38,000 frcs. less**, but then the production, at the usual rate of 2·25 kg. per cubic metre (say about 21 cubic feet per lb. of sulphur), would have been only **3600 tons** per annum.」（O.V. は同じ頁で Lunge が「real O.V. (H2SO4)」と書くので H2SO4 と読んだ。）

### 2.3 硫酸の原価と修繕（L1 pp.769, 771）
- **p.771（画像）**、英国の一流のアルカリ工場、1889 年 12 月 31 日までの 12 か月、H2SO4 1 ton（148°Tw の酸）：黄鉄鉱 14.12 cwt（11.8s/ton）8s 4.0d、硝石 27.06 lb（£9 9s/ton）2s 3.4d、石炭 5.30 cwt 1s 3.9d、工程の賃金 3s 3.7d、**修繕（賃金込み）4s 4.1d**、一般経費と給料 2s 1.0d、雑 1s 4.4d、**計 £1 3s 0.5d**。黄鉄鉱は硫黄 49.55 %、収量は買った硫黄の 286 %、燃えた硫黄の 300 %、室は硫黄 1 lb あたり 16 ft³ 強。
- p.769（OCR）、ドイツの古い工場、1889 年、H2SO4 1 t：修繕（建物と装置）1.81 マルク、賃金 3.36 マルク、計 22.20 マルク＋償却約 3 マルク。

### 2.4 硫酸の用途と統計（L1 pp.881–883、OCR）
- 主な用途：硫酸塩（アルカリ）と人造肥料（過リン酸）で「probably consume **nine tenths** of all the sulphuric acid produced」。そのほか、硝酸・リン酸などの酸、硫酸塩、金属の精錬、鉄板の酸洗い（めっきの前）、染色・捺染・なめし、石油の精製など（p.881–882）。
- 連合王国の H2SO4（一水和物として）の生産・消費（Lunge が公的な資料から計算、Chem. Ind. 1884 p.213）：

| 年 | 黄鉄鉱から | 塩の分解に | 黄鉄鉱の酸のほかの用途 | 硫黄から | 計 |
|---|---:|---:|---:|---:|---:|
| 1878 | 747,900 | 417,406 | 330,494 | 124,271 | 872,171 |
| 1879 | 716,625 | 445,265 | 271,360 | 126,884 | 833,509 |
| 1880 | 771,771 | 501,612 | 270,159 | 133,653 | 905,427 |
| 1881 | 736,797 | 475,724 | 261,078 | 115,599 | 852,396 |
| 1882 | 806,793 | 472,151 | 334,642 | 134,742 | 941,535 |
| 1883 | 815,674 | 484,252 | 331,322 | 125,064 | 940,638 |

  （OCR の表を列ごとに並べ直した。各年で「黄鉄鉱から＝塩の分解＋ほかの用途」「計＝黄鉄鉱から＋硫黄から」が成り立つことを確かめた。）
- p.883：「硫黄からの酸」は多すぎる見積もり。1883 年の第 25 回 Alkali Report では酸に燃やした硫黄は 17,925 t で、H2SO4 約 51,300 t。「the quantity of brimstone acid in the foregoing table should be reduced by about **70,000 tons** per annum」。Lunge は「ほかの用途の酸は主に硫黄から」とみなした。

### 2.5 鉛室の大きさ（L1 p.362、OCR）
- 普通の室の容積は「ranging from **25,000 to 70,000 cubic feet**」（710〜1,980 m³）。「Smaller chambers cost much more, comparatively, than large ones」。

## 3. 計算（D・E）

| 値 | 計算 | 分類 |
|---|---|---|
| 硝石（産地、`nitre_per_kg`）7.2995 銀/kg NaNO3 | £8 18s × 0.787365 ＝ 7.0076 銀/kg（商品）÷ 0.96 | D＋E（欧州の港までの費用は海の運賃と輸出の費用を含むので、産地の値はこれ以下。純度 0.96 は Lunge の 95・96・97 の中ほど） |
| 硝石（遠隔地の市場、`nitre_remote_per_kg`）9.8421 | £12 × 0.787365 ＝ 9.4484 ÷ 0.96 | D（1861 Lancashire と 1871 の平均が同じ £12） |
| 商人の硝石 | 9.8421 ＋ 地域の運賃（`InterRegionNetwork::export_freight`）＋ 1 | E（BAL5 案 B を輸入に逆に当てた。取り分 1 銀/kg は SX1 の輸出の取り分と同じ） |
| 黄鉄鉱（`pyrite_per_kg`）1.8036 銀/kg FeS2 | BAL2 の 1.18105 銀/kg 鉱石（硫黄 35 %）× 0.53449 ÷ 0.35 | D（黄鉄鉱は硫黄 1 単位あたりで売られた：L1 p.49） |
| 試薬 S 1.00989 銀/mol、NaNO3 4.18263 銀/mol | 6.30 × 0.03206 × 5、9.8421 × 0.0849947 × 5 | BAL2 の試薬の流儀（×5 は E） |
| 都市の硫酸の需要 2.0 kg/人年 | 1878–83 の計の平均 890,946 t − 70,000 ＝ 820,946 t の 1/10 ＝ 82,095 t ÷ 34.88 百万人 ＝ 2.35；硫黄からの酸 51,300〜55,000 t ÷ 34.88 百万 ＝ 1.47〜1.58 | D の範囲 1.5〜2.4 の中ほどを E として採用。**史料は 1878–83 年で、指示書の「19 世紀中ごろ」の値は見つからなかった** |
| 鉛室法の維持費 年 6.7 % | 173.6 銀/t（4s 4.1d）÷（Sorel の普通の速さの工場 329,089.55 − 38,000 ＝ 291,089.55 フラン × 32 ÷ 3,600 t ＝ 2,587 銀/(t/年)） | D（別々の工場の値の組み合わせ）。範囲 2.7 %（ドイツ 1889 の 1.81 マルク≒71 銀/t）〜9.9 %（Sorel の強行の 6,000 t/年） |
| 建設費の規模 | 室：容積に比例（4,500 m³ あたり 124,832.70 フラン）。炉・塔・共通部分：硫黄の量の 0.6 乗。基準の硫黄 5,479 kg/日（6,000 t ÷ 3.00 ÷ 365） | D＋E（0.6 乗は M7 の規則。塔の高さ・段数によらない。硫黄と黄鉄鉱の炉を同じとした） |
| 鉛室法の PILOT（倍率 1）の格付け 1,000 kg S/日 | CH1a の既定の工場（1,200 m³、硫黄 1 kg/日あたり 1.2 m³ ≒ 19 ft³/lb）。L1 p.362 の普通の室 1 つの大きさ | E |
| 水の蒸発熱 2.4426e-3 GJ/kg | 44.004 kJ/mol ÷ 18.015 g/mol | T1（298.15 K。酸の希釈熱は無視） |

## 4. 使わなかったもの・確かめられなかったもの
- 硫黄の産地（Sicily）の 1860 年ごろの値段：見つからなかった。L1 p.17 の 1887 年 69 リラ（£2 15s）は後年の不況の値、p.764 の Marseilles 1867（1,000 kg 170 フラン＝5.44 銀/kg）は輸入先の値段。**硫黄は BAL2 の London の相場 6.30 銀/kg（運賃込みの上限）のまま**。
- チリ・ペルーの積み出し港（Iquique など）の硝石の値段と、南米から欧州への運賃：見つからなかった。
- L1 p.49 の Liverpool の黄鉄鉱の値段（硫黄 1 単位あたり、1861 年 10.85d など）は OCR が崩れていて年との対応が確かめられないので、比べただけ（BAL2 の 30s/ton・35 % は 10.29d/単位で、同じ大きさ）。
- 硫酸の需要の「19 世紀中ごろ」の値：見つからなかった。York 大学の化学工業史（二次資料）の「1830 年に 5 万 t 以上、主に織物」は確かめていないので使っていない。
- WHO の 2021 年の指針の一次資料の PDF（自動の取得が拒否された）。
