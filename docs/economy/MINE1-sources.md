# MINE1 付録 — 史料（出典・頁・確かめた方法）

2026-11-12 に確かめた。すべて公有の資料（19 世紀の刊行物の全文スキャン：archive.org。ほかに 19thcenturyscience.org の頁画像と、NMRS の公開 PDF）。有料の資料は使っていない。
換算は BAL2・BAL6 のとおり（賃金 1 日 ＝ 2s6d ＝ 100 銀、£1 ＝ 800 銀、long ton ＝ 1.016047 t）。

記号：**A**＝頁の画像（または版面の PDF）で値を確かめた。**A(OCR)**＝OCR の本文だけで読んだ（画像は確かめていない）。**D**＝確かめた値からの計算。**E**＝推算（方法を書く）。

## 1. 史料の一覧

| 番号 | 史料 | 識別子・URL | 使った頁 | 確かめ方 |
|---|---|---|---|---|
| **M1** | A. C. Ramsay, *The Physical Geology and Geography of Great Britain*, 5th ed., 1878 | <https://geology.19thcenturyscience.org/books/1878-Ramsay-Geology/PDFpages/1878-Ramsay-Geology-0598.pdf> | p.598 | A（頁の画像） |
| **M2** | D. C. Davies, *A Treatise on Earthy and Other Minerals and Mining*, London: Crosby Lockwood, 1884 | `treatiseonearthy00davirich` <https://archive.org/details/treatiseonearthy00davirich> | pp.33–34（画像 n54・n55） | A |
| **M3** | G. Lunge, *A Theoretical and Practical Treatise on the Manufacture of Sulphuric Acid and Alkali*, vol. I, 2nd ed., 1891（CH1b の L1） | `atheoreticaland10lunggoog` | pp.75–76 | A(OCR) |
| **M4** | H. W. Hughes, *A Text-Book of Coal-Mining*, London: Griffin, 1893 | `textbookofcoalmi00hughrich` <https://archive.org/details/textbookofcoalmi00hughrich> | p.126（画像 n147）、p.127 | p.126 A、p.127 A(OCR) |
| **M5** | W. W. Smyth, *A Rudimentary Treatise on Coal and Coal-Mining*, 1880 版 | `arudimentarytre00smytgoog` | pp.110–111 | A(OCR) |
| **M6** | N. A. Chapman, "The Cannock and Huntington Sinking", *British Mining* No.34 (NMRS, 1987), pp.35–43（**二次資料**。1873 年の目論見書と当時の業界紙を引く） | <https://www.nmrs.org.uk/assets/pdf/BM34/BM34-35-43-cannock.pdf> | 原本 pp.35–36（PDF 3–4 頁） | A（版面の PDF） |
| **M7** | C. Pamely, *The Colliery Manager's Handbook*, 1904 | `collierymanagers00pame` | p.177 | A(OCR) |
| — | PROC1 の値（Clark 1877・Rankine 1874） | `data/process/fuel.toml` | — | PROC1 で確認済み |

## 2. 値と頁

### 2.1 1 人 1 日に掘れる鉱石（t/人日）

- **炭層（坑道）0.8281（D）**：M1 p.598（A）「In 1875, the coal-pit population was 535,845, and in 1876, 515,845. The quantity of coal raised in 1875 was 133,306,485 tons, extracted from 4,445 collieries, and in 1876, 134,125,166 tons, from 4,329 collieries. These figures are taken from the annual statistics compiled by the Inspectors of Mines」。
  2 年の合計 267,431,651 long ton ÷ 1,051,690 人 ＝ 254.29 long ton/人年 ＝ 258.37 t。÷ 年 312 日（E：BAL6 と同じ 6 日×52 週。坑夫の実際の稼働日数の史料は見ていない）＝ 0.8281。
  坑内・坑外の全員を含む（M1 は "coal-pit population"）。同じ頁の 1870 年の値（350,894 人、約 1 億 1,000 万 t）は Hunt の推計の年が混ざるので使わない。
- **黄鉄鉱・自然硫黄（坑道）：炭層と同じ（E、類推）**。これらの鉱物の史料は探していない。
- **石灰岩（露天）5.506（D）**：M2 pp.33–34（A）北ウェールズの石灰の地方：「Price paid to men for getting stone, and loading it in waggons, from 7d. to 8½d. per ton, the men finding their own powder … This is after the rock is stripped of its loose covering. … The men earn from 3s. to 4s. per day.」。
  中央値 42d ÷ 7.75d ＝ 5.42 long ton ＝ 5.506 t/人日。
  - 注意：日給の文は、穴あけを下請けする者の段落の最後にある。採石夫の日給として読んだ（E）。
  - はぎ取り・穴あけの下請け・監督は含まない。このため人数は少なめ（楽観側）に出る。
  - OCR の本文は「*]d. to 8£tf.」「$s. to 4$.」と崩れていた。どちらも画像で確かめた。
- **カリーチェ（露天）2.241（E）**：M3 pp.75–76（A(OCR)）「The nitre-bearing rock, called caliche, is found in layers of from 10 inches to 5 feet depth … The overlying rock, called costra, is 18 inches to 7 feet thick」。
  中央値の層 35 in・コストラ 51 in → カリーチェ 1 t につき掘る岩 (35＋51)/35 ＝ 2.457 t。石灰岩の値 ÷ 2.457 ＝ 2.241。
  カリーチェの採掘の人数の史料は見つからなかった（Semper & Michels 1904 などは探していない）。

### 2.2 建設費

- **立坑 2 本 35,026 銀/m（D）**
  - M4 p.126（A）：「At Sandwell Park Colliery, the contract price for sinking and walling the No. 3 shaft, 15 ft. diam. in the clear, was £8 12s. 6d. per running yard, equal to 6.82 shillings per cub. yard of excavation. The above price rose at the same percentage as colliers' wages, which at that time were 3s. 4d. per day … The company found engine power, enginemen, sinking kibbles, lining material, and sharpened all tools. No allowance was to be made for water until the quantity exceeded such as could be raised by tipping barrels.」
  - M4 p.127（A(OCR)）：Harris Navigation 炭鉱の 18 in の巻き立て、深さ 50 yd あたりの平均で、労務 £4 7s 11.4d・消耗品 17s 10.7d・材料（煉瓦・石灰・石炭）£6 2s 0d。計 £11 7s 10.1d/yd。
  - 1 本 £8.625＋£11.392 ＝ £20.02/yd ＝ £21.89/m。立坑 2 本を掘る（M5 pp.110–111、A(OCR)：Hartley の事故の後、二つ目の出口がない炭鉱は期限内に二つ目の立坑を掘ることが法で求められた）ので、×2×800 ＝ 35,026 銀/m。
  - 範囲：Sandwell Park は普通の炭層・水の少ない場合の請負。M4 p.126 の同じ表の Harris Navigation は、頁岩で £11 19s 6.8d〜£13 2s 8.9d/yd、硬い Pennant 砂岩で £34 3s 0d〜£44 13s 2.9d/yd（どちらも巻き立てを除く、A）。
  - 深さの範囲：**深さで単価が変わることの記載はない**。浅い立坑（100 m より浅い）の単価は見つからなかった。直径 15 ft の深い立坑の値なので、浅い鉱床（2〜40 m）では過大の可能性がある（MINE1.md 残課題）。
  - 承認前に見積った M5 の「極端な場合、深さ約 300 尋の立坑 1 本で約 £60,000」（£109/m）は、コーディネーターの指摘で使わないことにした（M5 は極端な例と明記）。
- **地上設備 45,656 銀/(t/日)（D＋E）**
  - M6 原本 p.35（A）：「The company hoped to raise at least 1,000 tons of coal per day with an expected profit of £52,000 per year. The winning of the colliery was estimated to cost between £70,000 to £80,000.」
  - 同頁：炭層は 400〜450 yd の深さと見込まれていた。
  - 中央 £75,000 − 立坑 2 本 × 388.6 m × £21.89（£17,015）＝ £57,985 ÷ 1,016.05 t/日 ＝ £57.07 ＝ 45,656 銀。
  - 二次資料で、目論見書の見積り（実際の工事は失敗し、資本 £100,000 をすべて失った：同 PDF 7 頁、1885 年の Mining Journal の引用）。坑道の地上設備の値として使い、露天の採石場にも同じ値を使った（E：採石場の設備費の史料は見つからなかった）。

### 2.3 動力（坑道）

- **排水 3.490 t/鉱石 t（D）**：M7 p.177（A(OCR)）Risca 炭鉱（Monmouthshire）：「In 1881, the average daily output was 1,200 tons … A pumping-engine lifts from 600 to 700 gallons of water per minute in this shaft」。深さ 284 yd。650 gal × 4.54609 L × 1,440 分 ÷ (1,200 × 1,016.05 kg) ＝ 3.490。炭鉱 1 つの値。
- **ポンプ効率 0.75（A）、巻き上げ効率 0.75（E）**：PROC1（Clark 1877 p.944）。巻き上げの効率の史料は見ていない。
- **機関の蒸気とボイラー**：PROC1 の値（`fuel.toml` の `[engine]` 24 lb/図示馬力・時、`boiler_efficiency` 0.6667）。蒸気 1 kg の熱は 25 °C の水から 100 °C の飽和蒸気まで 2,570.8 kJ/kg（蒸気表：h_g(100 °C) 2,675.6 − h_f(25 °C) 104.8）。

### 2.4 その他の設定値

| 値 | 内容 | 分類 |
|---|---|---|
| 維持費 年 2 % | 採掘所の修繕の史料はない。設計の暫定値 | E |
| 掘る量の上限 500 t/日 | ゲームの上限。道の容量の方が先に効く | E |
| 年 312 日 | BAL6 と同じ | E |

## 3. 探して見つからなかったもの

- 採石場の設備費（石灰岩・カリーチェ）。
- カリーチェの採掘の 1 人 1 日の量（チリの硝石の工場の人数）。
- 黄鉄鉱・自然硫黄の鉱山の労働生産性。
- 浅い立坑の 1 m あたりの単価。
- 坑道の維持・修繕の率。
- 巻き上げ機関の効率。
