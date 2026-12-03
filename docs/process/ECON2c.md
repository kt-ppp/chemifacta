# ECON2c 調査と改定案：商人の値段の見直しの続き（一次出典・不整合洗い出し・案 A/B）

> 方針の出典：[econ2-merchant-prices.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/design/econ2-merchant-prices.md)（「ECON2c の方針」）、前提調査：[ECON2a.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/economy/ECON2a.md)、前段実装：[ECON2b-1.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/economy/ECON2b-1.md)・[ECON2b-2.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/economy/ECON2b-2.md)。
>
> 記法：`[史料]`＝一次出典（原本・スキャン画像または OCR テキストで確認済み）、`[推算]`＝史料値や既存係数からの換算・算出、`[暫定]`＝出典不在または後続課題待ちで一時的に置く値、`[簡略化]`＝モデルの単純化、`[未確認]`＝一次出典未照合または今回実装で確認予定。

---

## 1. 一次出典の調査結果とライセンス

### 1.1 利用した公開史料と利用条件

| 文献 | Internet Archive ID / 確認範囲 | 権利・利用条件 |
|---|---|---|
| G. Lunge, *A Theoretical and Practical Treatise on the Manufacture of Sulphuric Acid and Alkali*, 2nd ed., Vol. I (1891) | `atheoreticaland10lunggoog` / pp. 17–18（IIIF leaf 51–52）、p. 76（leaf 110）、p. 838（leaf 888）を画像確認 | パブリックドメイン（Google 書籍スキャン：非商用利用・出典/透かし維持・自動大量取得禁止の Google 利用指針に準拠） |
| J. R. McCulloch, *A Dictionary, Practical, Theoretical, and Historical, of Commerce and Commercial Navigation* (1835 / 1850) | `dictionarypracti00mccu` / p. 1005（leaf 1047）、p. 1099（leaf 1141）を画像確認；`adictionaryprac01mccugoog` / `NITRATE OF SODA`, `SAL AMMONIAC` をテキスト確認（Google 側 IIIF は 403 のため本文テキスト照合） | パブリックドメイン（1850 年版は Google 利用指針に準拠、1835 年版は Internet Archive 公開） |
| T. Richardson & H. Watts, *Chemical Technology*, Vol. I, Part III / *Acids, Alkalies, and Salts* (1863) | `chemicaltechnol03richgoog` / pp. 230–231（IIIF leaf 258–259）を画像確認 | パブリックドメイン（Google 利用指針に準拠） |
| J. J. Griffin, *Chemical Handicraft: A Classified and Descriptive Catalogue of Chemical Apparatus* (1866) | `chemicalhandicra00grif` / pp. 162–163（leaf 178–179）、pp. 274–278（leaf 290–294）、p. 320（leaf 336）、No. 3040・3049 を画像・テキスト確認 | パブリックドメイン（Internet Archive 公開） |
| *The Chemist and Druggist* (1860-12-15) | `b19974760M0016` / ロンドン薬種競売・相場欄をテキスト確認 | パブリックドメイン（Wellcome / Internet Archive 公開） |
| *The British Journal of Photography* (1884) | `britishjournalof31unse` / 広告価格欄（Nitrate of Silver 3/1 per oz）をテキスト確認 | パブリックドメイン（Internet Archive 公開） |

> 注：本資料のゲーム内換算比率は既存 [CH1b-sources.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/economy/CH1b-sources.md) と統一している（`£1 = 20s = 240d = 800 銀`、`1s = 40 銀`、`1d = 3.3333 銀`、`1 LT = 1,016.0469 kg`、`1 fr / lira ≈ 32 銀`、`1 quintal = 100 lb = 45.3592 kg`）。

---

### 1.2 項目ごとの史料と現行値との比較

#### A. 硫黄（産地原価 vs 都市商人価格）

| 項目 | 現行コード・設定値 | 一次史料の値 `[史料]` / `[推算]` | 問題点 |
|---|---|---|---|
| 鉱床（産地）の硫黄 (`costs.toml: sulfur_per_kg`) | **`6.30 銀/kg`** | ・Lunge I pp. 17–18（画像確認）：シチリア鉱山元原価（Parodi 1875, calcarone 法）**6.15 frs / 100 kg = £2 8s. 3d. / LT** → **`1.90〜1.97 銀/kg`** `[史料]`（内訳：鉱石 700 kg = 4.00 fr、溶融費 0.47 fr、地主使用料 1.68 fr）<br>・同 p. 17：シチリア島内平均価格 1887 年 69 lire = **£2 15s / LT = `2.17 銀/kg`** `[史料]`、1882 年 105 lire = `3.36 銀/kg` `[史料]`、1881 年 115 lire = `3.68 銀/kg` `[史料]` | 現行の `6.30` は **1861 年ロンドン渡し粗硫黄（£8/LT）**。これを鉱床原価にしているため海運賃が二重になり、黄鉄鉱（`pyrite_per_kg = 1.8036` → S 換算 **`3.374 銀/kg-S`**）より鉱床時点で 1.87 倍高くなる逆転が起きている。 |
| 都市商人・ゴム工場の硫黄 (`rubber-works.toml: sulfur_silver_per_kg`) | **`6.30 銀/kg`** + 都市からの道路運賃 | ・同 Lunge I / `CH1b-sources.md`：1861 年ロンドン渡し £8/LT = `6.30 銀/kg` `[史料]`<br>・McCulloch 1835 p. 1099（画像確認）：1834 年 3 月ロンドン保税市場 £13〜£20/LT = `10.2〜15.7 銀/kg` `[史料]` | `rubber-works.toml` はロンドン渡し価格 `6.30` にさらに都市道路運賃を加算し、しかも自領の鉱山・製錬から掘った倉庫在庫の硫黄を無視して固定値で買う設計になっている。 |

#### B. 硝石（産地鉱床 vs 欧州着 vs 都市商人）

| 項目 | 現行コード・設定値 | 一次史料の値 `[史料]` / `[推算]` | 問題点 |
|---|---|---|---|
| 鉱床（産地）の硝石 (`costs.toml: nitre_per_kg`) | **`7.2995 銀/kg`** (`£8 18s/LT ÷ 0.96`) | ・Lunge I p. 76（画像確認）：「**up to its reaching European ports, in 1871, amounted to £8 18s. per ton**」。つまり **欧州港到着原価（海運賃込み）** が `7.30 銀/kg` `[史料]`。<br>・南米西岸→欧州帆船運賃（概ね £1.5〜£1.8/LT）を差し引いた **チリ港 FOB / 鉱床精製原価は `~5.7〜6.0 銀/kg NaNO₃`** `[推算]`。<br>・McCulloch 1850 (`NITRATE OF SODA`)：1830–41 年 Iquique FOB（4% 出力税込み）`$2〜$2¼ / 100 lb qtl`（48d/$ 換算で `7.35〜8.27 銀/kg NaNO₃` `[史料]`、Shanks 法導入前）。 | 海運賃込みの欧州着価格 `7.2995` をそのまま鉱床（Tal）の原価にしているため、MINE1 で Tal→Gram へ運ぶと運賃が二重になる。 |
| 外輸入基準 (`costs.toml: nitre_remote_per_kg`)・都市商人価格 | **`9.8421 銀/kg`** (`£12/LT ÷ 0.96`) + `export_freight` + `1.0` → 実勢 **Seran `20.87`, Gram `25.86`, Tal `38.52`** | ・Lunge I p. 76（画像確認）：1871 年欧州平均市場価格 **£12 / LT**（最高 £16+）→ `9.8421 銀/kg` `[史料]`。<br>・McCulloch 1835 p. 1005（画像確認）：1824–33 年東インド硝石（KNO₃）ロンドン保税 10 年平均 **£1 15s / cwt = £35 / LT = `27.56 銀/kg`** `[史料]`。 | 実勢の 20.87〜38.52 銀/kg は 1820〜30 年代の東インド硝石（`27.6 銀/kg`）と釣り合っており、チリ硝石本格化前の遠隔輸入相場としては整合する。ただし基準の `9.8421` 自体がすでに海運賃を含んだ欧州相場である点は二重計上。 |

#### C. 研究室の試薬（`NaOH`・`AgNO₃`）

| 試薬 | 現行 (`config.toml`) | 一次史料・物理下限 `[史料]` / `[推算]` | 問題点 |
|---|---|---|---|
| **`AgNO₃`** | **`200 銀/mol`**（設定コメント：2 worker-days/mol） | ・**金属銀の地金下限**：スターリング銀 1 troy lb（373.2417 g, 品位 0.925 = 66s = 2,640 銀）→ **`7.6467 銀/g Ag`**。1 mol `AgNO₃`（107.8682 g Ag）には **銀地金だけで `824.83 銀`** `[史料+推算]`。<br>・Griffin 1866 pp. 276–277（画像確認）No. 2550 硝酸銀溶液（`0.34 gr/septem`, 20 fl oz = 0.1621 mol）：瓶 A `8s`（`1,974 銀/mol`）、同規格 No. 2559 NaCl 溶液 `1s 8d` 差し引きで **正味 `1,563 銀/mol`** `[史料+推算]`。<br>・Griffin 1866 No. 3049 規定液（UK 薬局方 0.1 M 換算）：Half-Gallon `12s` − No. 3040 Soda `6s` = 正味 `6s` / `0.2273 mol` = **`1,056 銀/mol`** `[推算]`。<br>・*British Journal of Photography* 1884：銀価下落後の商業価格で `3s 1d / oz`（常衡なら `739 銀/mol`、トロイなら `674 銀/mol` `[史料]`）。銀貨本位期の 1860 年前後なら **`~900〜1,100 銀/mol`** に相当。 | 現行 `200 銀/mol` は金属銀の地金価値 `824.83` の **約 1/4** しかなく、元素価値を大きく下回る。 |
| **`NaOH`** | **`0.79994 銀/mol`**（根拠コメント：`4.0 銀/kg × 0.04 × 5`） | ・Griffin 1866 pp. 276–277（画像確認）No. 2560 `Sodium, Hydrate`（`0.8 gr/septem`, 20 fl oz = 1.620 mol）：瓶 A `3s 4d`（`82.3 銀/mol`）、No. 2559 NaCl `1s 8d` 差し引き **正味 `41.15 銀/mol`** `[史料+推算]`。<br>・同 p. 278, 163（画像確認）固形 No. 2625 部分精製（10 fl oz 瓶 A `3s 6d` − 空瓶 No. 1576 `8d` = `113.3 銀`、約 8〜10 mol で **`~11〜14 銀/mol`**）、No. 2626 アルコール精製（`7s 1d − 8d = 256.7 銀` で **`~25〜30 銀/mol`** `[推算]`）。<br>・**ゲーム内の都市苛性ソーダ整合**：都市苛性ソーダ基準 `P0 = 106.68 銀/kg`（`1.472 × 70.74 + 2.5496`、`CH1b` 1780 年代ソーダ灰基準）に `BAL2` 試薬倍率 `×5` を掛けると **`21.34 銀/mol`** `[推算]`。<br>（※ *Chemist & Druggist* 1860-12 の工業用苛性ソーダ `10/6〜11/ per cwt` ≈ `8.3 銀/kg` はルブラン全盛の 1860 年価格であり、本ゲーム初期の 1780 年代ソーダ基準とは 70 年ずれる。） | `4.0 銀/kg` に一次出典がなく、`0.80 銀/mol` はゲーム内の工業苛性ソーダ（`21.34`）・1860 年代試薬溶液（`41.15`）より **27〜51 倍安すぎ**。 |

#### D. 過リン酸石灰と硫安（市場価格・工場規模と費用・運賃）

| 項目 | 現行コード・設定値 | 一次史料・実測分析 `[史料]` / `[実測]` | 問題点 |
|---|---|---|---|
| **市場 `P0`** (`fertilizer-market.toml`) | `N: 55.0`、`P2O5: 14.0`、`K2O: 15.0`（1904 年米国 Wiley 評価値） | ・Richardson & Watts 1863 p. 230（画像確認）：英国農芸化学者の標準評価値 `[史料]`：<br>  - **可溶性リン酸** (`3CaO·P₂O₅` = 45.76% P₂O₅ 換算)：Way £32 13s (`56.2 銀/kg P₂O₅`)、Anderson / Voelcker £30 (`51.6`)、Hodges £25 (`43.0`)、Nisbet £24 (`41.3`)、North British Agriculturist £23 (`39.6`)。<br>  - 同 p. 231（画像確認）：**商業用過リン酸石灰 £7 / LT = `5.512 銀/kg`**（14–16% 可溶性 P₂O₅ なら **`P₂O₅ = 34.4〜39.4 銀/kg`** `[史料+推算]`）。<br>  - 同 p. 230：**アンモニア** £50（Way/Hodges = **`47.9 銀/kg N`**）、£56（N.B.A. = **`53.6 銀/kg N`**）、£60（Anderson/Nisbet/Voelcker = **`57.4 銀/kg N`**）。Nisbet N = £74/LT = **`58.3 銀/kg N`**。 | 1863 年と 1904 年では固定窒素（N）はほぼ同水準（`~55 銀/kg` で整合）だが、**リン酸（P₂O₅）だけが 1904 年フロリダ鉱石安の `14.0`（1863 年の 1/3 弱）** に置かれているため、16% 過リン酸石灰基準売価が `2,240 銀/t` に抑えられ、**自社鉛室酸（`2.9〜4.3 銀/kg`）で作っても R1 都市原価 `~2,520〜2,960 銀/t` を割って赤字** になる。 |
| **工場の費用と見積規模** (`fertilizer_site.rs`, `works.toml`) | `fertilizer_site.rs` L49, 51：<br>・`SUPERPHOSPHATE_DEFAULT_FEED_G_PER_DAY = 1_000_000` (1 t/day)<br>・`AMMONIUM_SULFATE_DEFAULT_LIQUOR_G_PER_DAY = 1_000_000` (1 t/day) | ・実測 `fert_compare`（2026-12-03 実行）：<br>  - R1 SSP 最良 `29,716.63 銀/t`（`raw_acid_t = 29,492.53` [= 骨灰 ~550 kg×2.36 + 買酸 ~333 kg×84.56], `fixed_t = 224.10`）。<br>  - R1 AS 最良 `56,356.57 銀/t`（`raw_acid_t = 44,964.01`, `fuel_t = 2,178.90`, `transport_t = 4,768.14`, **`fixed_t = 4,445.52`**）。 | `1 t/day` 安水は硫安を **日産 49 kg** しか出さないのに 2 人日 200 銀を割るため、**固定費だけで `4,446 銀/t`** に跳ね上がる。`works.toml` の PILOT（SSP `3.6 t/day`, AS `5 t/day`）または IND（`36 / 50 t/day`）で比べるべき。 |
| **運賃の効き方** (`acid2d1_fertmarket`) | 地域間輸送（海運・陸運） | ・実測 `acid2d1_fertmarket`：R5 へ R2 リン鉱石 12 t + R1 硫酸 12 t を送ると運賃だけで `514,530 銀`（約 `21.44 銀/kg`）、1 日バッチ売価 `22,404 銀`（`3.47 銀/kg`）。 | 他地域へ重い鉱石や酸を海送すると運賃で負ける。地元原料＋自社酸（R2 リン鉱石、R1 骨灰）が本来成り立つ設計であり、その現地生産が `P₂O₅ = 35〜40` で正しく黒字化する。 |

#### E. 外の供給の量の上限（`chemical-markets.toml`, `nitric-market.toml`）

| 物質 | 現行 (`chemical_market.rs`) | 一次史料の年間産出量 `[史料]` | 現行消費量との比較 |
|---|---|---|---|
| **緑礬法 `H₂SO₄`** | 数量上限なし（`outside = 84.56 銀/kg` で無制限供給） | ・Lunge I p. 838（画像確認）：1872 年時点で欧州ほぼ唯一の緑礬発煙硫酸供給元 J. D. Starck（ボヘミア 4 工場・120 炉）の vitriol stone 年産 **約 3,000 t** × 収率 40–50% = **年 `1,200〜1,500 t`**（`3,288〜4,110 kg/day` 世界計）`[史料]`。 | 都市ごとの 6 分割なら **`~250 t/yr`（`685 kg/day`）**。`Leblanc 0.25`（`103 kg/day`）は買えるが、`SSP PILOT`（`~730 t/yr`）や `硝酸 1 t/day`（`~568 t/yr`）は買酸だけでは足りず自社鉛室が必要になる。 |
| **輸入の硇砂 `NH₃`** | 数量上限なし（`outside = 692.4 銀/kg` で無制限供給） | ・McCulloch 1835/1850 (`SAL AMMONIAC`)：カルカッタからの 1824–25 年塩化アンモニウム輸出実績 **114 LT/yr**（115.8 t/yr NH₄Cl）→ `NH₃` 純換算 **年 `36.9 t`**（`101 kg/day` 世界計）`[史料]`。 | 都市ごとの 6 分割なら **`~6.15 t/yr`（`16.85 kg/day`）**。回収あり `Solvay after:p4`（`< 1.5 kg/day`）は賄えるが、未回収 `Solvay 0.25`（`~50 kg/day`）や硫安・アンモニア酸化は外供給だけでは回らない。 |
| **外の `HNO₃`** (`nitric-market.toml`) | 数量上限なし（`outside = 165.0 銀/kg`） | 初期工業期には遠距離バルク商業流通は事実上なく、実験室・小口用のみ `[暫定]`。 | 小規模試薬・試験用の月/日上限（例：都市あたり `50 kg/day` = `18.25 t/yr`）に留め、工業利用は硝酸工場建設を促す。 |

---

## 2. HP1e-2・PET1d・ORG1f・POLY1e の食い違い洗い出し

既存の [HP1e-2.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/HP1e-2.md)・[PET1d.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/PET1d.md)・[ORG1f.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/ORG1f.md)・[POLY1e.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/POLY1e.md) および対応するコード・データ定義を照合し、以下の食い違いを検出した。

### 2.1 実装上のバグ（見積りと実稼働の不一致）

1. **`dyestuff_site.rs` L410 & `petroleum_site.rs` L384 の `caustic_price = 6.0` 問題**
   - [dyestuff_site.rs#L410](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/crates/chemifacta-planet/src/dyestuff_site.rs#L410) と [petroleum_site.rs#L384](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/crates/chemifacta-planet/src/petroleum_site.rs#L384) が、ともに `WareSettings::bundled(Ware::Caustic)?.reference_price_per_kg` を参照している。
   - [chlor-alkali-market.toml](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/data/economy/chlor-alkali-market.toml) の `reference_price_per_kg = 6.0` はソーダ灰市場が存在しない単体起動時のプレースホルダであり、実際の都市の苛性ソーダ（苛性化）基準価格は `1.472 × 70.74 + 2.5496 ≈ 106.68 銀/kg` である。
   - 実稼働側（[dyestuff.rs](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/crates/chemifacta-economy/src/regional/works/dyestuff.rs) 等）は倉庫の電解苛性がなければ都市価格ベースのソーダ灰と生石灰で苛性化するため **`~107 銀/kg`** 相当かかるが、立地比較見積りだけが **`6.0 銀/kg`**（約 1/18）で見積もっている。アリザリン工場では `1.429 kg NaOH / kg alizarin` を使うため、都市の苛性ソーダ費が **`8.57 銀/kg` と過少表示され（本来 `~152.5 銀/kg`、差 `-143.9 銀/kg`）**、電解苛性との優劣比較を歪めている。

### 2.2 文書・データ間の時代・運賃モデルの食い違い

| 対象 | 文書・設定の前提 | 食い違いの内容 |
|---|---|---|
| **HP1e-2** ([nitric-market.toml](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/data/economy/nitric-market.toml), [HP1e-2.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/HP1e-2.md)) | 硝酸 `P0 = 60.0`、`outside = 165.0`、硝石は `nitre_remote = 9.8421` + 輸出運賃 + `1.0` | `P0 = 60` は `H₂SO₄ 30.75 × 2` の `[簡略化]` で、同じ 1861 年 Mincing Lane 出典内の酸価格比（硝酸 3½–4d vs 硫酸 ¾–1d = 約 4〜5 倍）とは別規則。また硝石 `7.2995` / `9.8421` に海運賃が二重計上されている点（1.2 B）と、`outside = 165` が無制限な点（1.2 E）が未整理。 |
| **ORG1f** ([dyestuff-works.toml](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/data/economy/dyestuff-works.toml), [ORG1f.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/ORG1f.md)) | `potassium_dichromate = 69.8`, `potassium_chlorate = 75.3` (1861 年英)、`fuming_sulfuric_acid = 150.0` (`[暫定]`)、染料 `P0 = 2,000` (1870 年代) | ① **時代混在**：1861 年（硫酸 `~6 銀/kg` 期）の重クロム酸・塩素酸価格を、硫酸 `30.75`（1758 年）・ソーダ灰 `70.74`（1782–94 年）・染料 `2,000`（1870 年代）と混ぜている。② **運賃モデル不整合**：3 薬品とも港 R2 からの海運賃を加えない都市渡し固定価格＋道路運賃になっている。③ **発煙硫酸上限なし**：Starck 年産 1,200–1,500 t（1.2 E）の制約が反映されていない。 |
| **POLY1e** ([rubber-works.toml](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/data/economy/rubber-works.toml), [POLY1e.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/POLY1e.md)) | `sulfur = 6.3` (1861 年ロンドン)、`crude_rubber = 230`・`other_materials = 156`・製品 `P0 = 710` (1900 年米国 `$1=164`) | ① **為替・時代の 3 重混在**：製品と生ゴム・副資材が `$1 = 164 銀`（1900 年米国）、建設費・労賃が 1860 年代系（実質 `$1 ≈ 50 銀` 系）、硫黄だけが 1861 年ロンドン `6.3`。② **硫黄在庫・運賃不整合**：1861 年ロンドン着価格 `6.3` にさらに都市道路運賃を足し、自社鉱床の硫黄在庫を使えない。 |
| **PET1d** ([petroleum-markets.toml](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/data/economy/petroleum-markets.toml), [PET1d.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/PET1d.md)) | ナフサ `15`・灯油 `30`・蝋 `29`（油脂 `32–35` との均衡で `[暫定]` 設定、1880 年米国実価の約 8–10 倍）、建設費 `$1=50` | 上記 `petroleum_site.rs` の `caustic = 6.0` バグに加え、製品価格が史料値（灯油約 `3.6 銀/kg`）ではなく獣脂代替 `[暫定]` である点（[PET1d.md](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/docs/process/PET1d.md) でも明記）。 |

---

## 3. 決めること（案 A・案 B と推奨）

### Q1. 硫黄（鉱床原価 `costs.sulfur_per_kg` と都市商人・ゴム工場）
- **案 A（推奨）**:
  - `costs.toml: sulfur_per_kg` をシチリア島内価格 **1887 年 £2 15s / LT = `2.17 銀/kg`** `[史料]`（Lunge I p. 17）にする（参考：Parodi 1875 鉱山元 `1.97`、黄鉄鉱 S 換算 `3.374`）。
  - 都市商人硫黄（`rubber-works.toml` 等）は 1861 年ロンドン渡し **`6.30 銀/kg`** `[史料]` を都市購入価格として残し、自領に倉庫在庫の硫黄がある工場・地域では倉庫硫黄を優先使えるよう連動する（または倉庫未連動のまま都市価格を地域別輸送相当にするかは確認）。
- **案 B**: `costs.toml: sulfur_per_kg` を Parodi 1875 鉱山元 **`1.97 銀/kg`** `[史料]`（Lunge I p. 18）にし、`rubber-works.toml` は今回 `6.30` 据え置き（倉庫連携・産地輸送は別タスク送り）。

### Q2. 硝石（鉱床原価 `costs.nitre_per_kg` と外輸入基準 `nitre_remote_per_kg`）
- **案 A（推奨）**:
  - `costs.toml: nitre_per_kg`（鉱床原価）を 1871 年欧州着 `£8 18s` から南米→欧州海運賃相当を引いた **`5.80 銀/kg NaNO₃`** `[推算]`（`~£7.1/LT ÷ 0.96`）へ下げ、MINE1 での海運賃二重計上を解消する。
  - `costs.toml` / `config.toml` の `nitre_remote_per_kg` は 1871 年欧州着原価相当の **`7.30 銀/kg`** `[史料]`（`£8 18s / LT ÷ 0.96`、Lunge I p. 76）にする（または遠隔輸出基準 `5.80` にして海運をすべて `export_freight` に寄せる）。地域商人はこれに現行どおり `export_freight + 1.0` が載るため、Seran 約 `18.3`、Gram 約 `23.3`、Tal 約 `36.0 銀/kg` と 1824–33 年東インド硝石 `27.6` 前後を保てる。
- **案 B**: `nitre_per_kg` のみ **`5.80 銀/kg`** に下げ、`nitre_remote_per_kg = 9.8421`（£12/LT 欧州平均）は据え置く（`ch1b_economics`・`HP1e-2` の商人硝石価格を不変にする）。

### Q3. 研究室の試薬（`NaOH`・`AgNO₃`）
- **案 A（推奨）**:
  - `AgNO₃`: **`1,000 銀/mol`** `[史料+推算]`（金属銀地金下限 `824.83 銀/mol` ＋ 溶解・結晶・試薬調製分。Griffin 1866 `#3049` 標準液正味 `1,056 銀/mol` と整合）。
  - `NaOH`: **`21.34 銀/mol`** `[推算]`（ゲーム内の都市苛性ソーダ基準 `106.68 銀/kg × 0.04 kg/mol × BAL2 倍率 5`、現 `0.80` の 27 倍）。
  - 既存の `S = 1.01`, `NaNO₃ = 4.18` 等は少量の試薬瓶価格として据え置く（または Q1・Q2 に連動させる場合は `S = 0.35`, `NaNO₃ = 2.47〜3.10`）。
- **案 B**: Griffin 1866 の溶液試薬瓶正味価格をそのまま採り、**`AgNO₃ = 1,563 銀/mol`**（`#2550`）・**`NaOH = 41.15 銀/mol`**（`#2560`）とする `[史料+推算]`。
- ※試薬消費例（`salt_lake.rs`）：1 瓶（100 mL, 0.1 M = `0.01 mol AgNO₃`）は `2 銀 → 10 銀`（案 A）/ `15.6 銀`（案 B）、初期資金 50 万銀に対して十分許容内。

### Q4. 過リン酸石灰と硫安（`fertilizer-market.toml` P₀・`fertilizer_site.rs` 比較規模・運賃）
- **案 A（推奨）**:
  - `fertilizer-market.toml: p2o5.reference_price_per_kg` を `14.0`（1904 年米国）→ **`35.0 銀/kg`** `[史料+推算]`（Richardson & Watts 1863 p. 231 商業過リン酸石灰 `£7/LT = 5.512 銀/kg` ÷ 15.7% P₂O₅、`N P0 = 55.0` と同年代 UK へ揃える）に改定する。
  - `fertilizer_site.rs` L49, 51 の立地比較既定流量を `1 t/day` → **`works.toml` の PILOT 基準**（過リン酸石灰 鉱石 **`3.6 t/day`**、硫安 安水 **`5.0 t/day`**）に改め、硫安 `fixed_t = 4,445.5` 銀/t の歪みを直す（比較見積りの UI に前提規模が出るようにする）。
  - 自社酸のみ使用する現行仕様（`ECON2b-1`）と輸送運賃モデルはそのままとする。
- **案 B**: `p2o5.reference_price_per_kg = 40.0` `[史料]`（Richardson & Watts p. 230 North Brit. Agr. £23 / Nisbet £24 /LT `3CaO·P₂O₅` 相当 = `39.6〜41.3 銀/kg P₂O₅`）にし、`fertilizer_site.rs` の比較規模は実用工業規模（例：`18 t/day` / `25 t/day`、あるいは既定規模を変えず `works.toml` の人員最小値を見直す）。

### Q5. 外の供給の量の上限（`H₂SO₄`, `NH₃`, `HNO₃`）
- **案 A（推奨：都市ごとの日次/月次上限・超過時は購入不可）**:
  - 単位は既存 `chemical_market.rs` の都市市場ごとに管理し、日次（または月 30 日枠）で超過時は残枠までか拒否にする：
    - 緑礬法 `sulfuric_acid`: **各都市 `250 t/yr`（`~685 kg/day`、6 都市計 `1,500 t/yr`）** `[史料]`（Starck 1872 年産 1,200–1,500 t/yr）。
    - 輸入の硇砂 `ammonia`: **各都市 `6.15 t/yr`（`~16.85 kg/day`、6 都市計 `36.9 t/yr`）** `[史料]`（カルカッタ 1824–25 年輸出 114 LT/yr）。※注：未回収 `Solvay 0.25x` は約 `50 kg NH₃/day` 使うため、この上限では **回収なし 0.25x は維持できずアンモニア回収が必須** になる（`Solvay 0.1x` や回収後 `after:p4` は `0.5〜1.5 kg/day` のため通る）。
    - 外の `nitric_acid`: **各都市 `18.25 t/yr`（`50 kg/day`）** `[暫定]`（実験・小口用のみ、工業規模は硝酸工場が必要）。
- **案 B（惑星合計の日次/月次上限プール、または上限を少し広く取る）**:
  - 6 地域が同じ世界輸入枠を共有し、H₂SO₄ `4,100 kg/day`、NH₃ `101 kg/day`（カルカッタ全量）、HNO₃ `300 kg/day` とする。これだと `p1e`（未回収 `Solvay 0.25x` が 1 都市のとき約 `50 kg/day`）が途中で止まらず済む一方、1 都市で世界全量を独占できる。

### Q6. `HP1e-2`・`PET1d`・`ORG1f`・`POLY1e` の食い違いの整理
- **案 A（推奨：バグ修正＋基準整合のみ今回実施し、全面為替・時代統一は後続に分離）**:
  1) **[必須バグ修正]** `dyestuff_site.rs:410`・`petroleum_site.rs:384` の `caustic_price = 6.0` を、都市の苛性ソーダ（ソーダ灰 `P0` と生石灰からの苛性化原価 `~106.68 銀/kg`）算出へ直す。
  2) `ORG1f`：`fuming_sulfuric_acid = 150.0` に Starck 生産量上限（年 `1,500 t` 相当または都市 `250 t/yr`）の扱いを合わせるか、`potassium_dichromate` / `chlorate` は今回 `69.8 / 75.3` を `[暫定]` として維持（港 R2 輸送料や 1758 年硫酸整合は別タスク、あるいは今回港運賃を足すか確認）。
  3) `POLY1e`：Q1 と連動し都市硫黄価格整理（または倉庫硫黄連携）。`$1=164` と `$1=50` の全面見直しは `PET1d` の原油・灯油 `P0` 見直しと合わせて別タスクとする。
  4) `HP1e-2`：Q2 の硝石見直しと Q5 の外 `HNO₃` 上限のみ入れ、`nitric P0 = 60` は維持する。
- **案 B**: `ORG1f`（重クロム酸・塩素酸に港 R2 海運賃付加）、`HP1e-2`（`nitric P0` を 1861 年比 `~120` へ引き上げ）、`POLY1e`（1900 年 `$1=164` → `$1=50` 系への再換算）もすべて今回 ECON2c 内で改定する。

---

## 4. 測り直しの見込み（推算表）

> いずれも今回のベースライン実測（2026-12-03 実行）および `ECON2b-1.md` の実測値からの `[推算]`。実装・答えの確定後に全項目を実測する。

### 4.1 無借入の道（`p1d〜p1g`, 1,095 日）

| 筋道 | ECON2b-1 実測（完走 / 最小現金 / D1095） | 案 A 見込み `[推算]` | 案 B 見込み `[推算]` |
|---|---|---|---|
| `p1d` 塩田 0.5 → アンモニア法 0.1 (510日) | ○ / `3,645` (511日) / `2,476,041` | 不変（`NH₃` 回収後または 0.1x なら上限内。未回収なら要注意） | 不変（世界プール `101 kg/day` 内） |
| `p1e` 塩田 0.5 → 同 0.25 (840日) | ○ / `11,095` (3日) / `2,376,452` | ※未回収 `0.25x` 運転だと都市別 `16.85 kg/day` 上限に抵触する可能性あり（要シナリオの回収設定確認） | 不変（1 工場 ~50 kg/day < 101 kg/day） |
| `p1f` 塩田 0.5 → 鉛室 0.1 (780日) → ルブラン 0.25 (930日) | × / `−312,215` (931日) / `675,768` | 硫黄 `6.30→2.17` で鉛室 +413 銀/日 → **D931 約 `−250,000`** / **D1095 約 `806,000`**（ルブラン可能日は ~D1,130） | 硫黄 `6.30→1.97` → **D931 約 `−247,000`** / **D1095 約 `812,000`** |
| `p1g` 塩田 0.25 → アンモニア法 0.1 (780日) | ○ / `760` (781日) / `1,180,354` | 不変 | 不変 |

### 4.2 肥料の比較（`fert_compare` 都市見積りと実工場見込み）

| 対象 | 現行実測（`bal5_play fert_compare` / 買酸 `84.56`・1 t/day） | 案 A 見込み（PILOT 3.6/5 t/day、`P₂O₅ P₀ = 35`）`[推算]` | 自社鉛室酸 (`~2.94〜4.3 銀/kg`) 接続時の実工場見込み `[推算]` |
|---|---|---|---|
| R1 過リン酸石灰（都市・骨灰） | 原価 **`29,716.63 銀/t`** (`fixed 224.10`) / 基準売価 `2,240 銀/t`（赤字） | 原価 **`~29,560 銀/t`** (`fixed ~70〜80`) / 基準売価 **`~5,600 銀/t`**（買酸は赤字維持） | 原価 **`~2,570〜2,960 銀/t`** vs 売価 `5,600+ 銀/t` → **黒字化** |
| R2 過リン酸石灰（リン鉱石現地） | 原価 **`33,937.46 銀/t`** (`fixed 221.21`) / 基準売価 `~2,240 銀/t`（赤字） | 原価 **`~33,790 銀/t`**（買酸・上限で制約） | 原価 **`~2,000 銀/t`**（鉱石 `0.90` + 自社酸）vs 売価 `5,600+ 銀/t` → **大幅黒字** |
| R1 硫安（コークス炉・未回収安水） | 原価 **`56,356.57 銀/t`** (`raw 44,964`, `tr 4,768`, **`fixed 4,445.52`**) | 原価 **`~52,800 銀/t`**（`fixed` が `4,446 → ~890 銀/t` へ低下） | スクラバ 2% 安水＋自社酸なら原価 **`~5,000〜6,000 銀/t`** vs 売価 `11,275 銀/t` → **黒字化** |
| R3 硫安（コークス炉・未回収安水） | 原価 **`38,350.75 銀/t`** (`raw 27,777`, `fixed 4,445.52`) | 原価 **`~34,800 銀/t`** (`fixed ~890 銀/t`) | 同上、石炭産地立地のため R1 より輸送有利 |

### 4.3 主な工場の順位（`ch1b_economics`, `rank`, `alizarin`, `refinery`, `nitric`, `rubber`）

| 分野・比較指標 | 現行実測 | 案 A 見込み `[推算]` | 備考 |
|---|---|---|---|
| **鉛室硫酸 3 t/day 塔付き** (`ch1b_economics`) | ・Seran (1) 硫黄：**`4,322 銀/t`**<br>・Gram (3) 黄鉄鉱：**`3,306 銀/t`** | ・Seran 硫黄：**`~2,939 銀/t`**<br>・Gram 黄鉄鉱：**`~3,272 銀/t`** | 硫黄鉱床の地域（Seran）が黄鉄鉱（Gram）に対し本来の優位を回復する（案 B なら Seran `~2,853`）。 |
| **ソーダ 0.25x 都市** (`bal5_play rank`) | ・ルブラン（買酸）：`84,780.8 銀/t`<br>・ルブラン（自社酸）：Seran `13,811`<br>・アンモニア法 `r1default`：`398,086.6 銀/t` | ・ルブラン（買酸）：都市枠 `685 kg/day` 内なら不変、超過なら停止<br>・ルブラン（自社酸）：Seran **`~12,400 銀/t`**<br>・アンモニア法：回収なし 0.25x は都市 `NH₃` 上限で制限 | 緑礬酸の上限により大規模・複数工場のルブランは自社鉛室が必須になり、未回収アンモニア法も制限される。 |
| **アリザリン工場** (`dyestuff_site`) | サイト比較の NaOH 費 `8.57 銀/kg`（`6.0` バグ） | サイト比較の NaOH 費 **`~152.5 銀/kg`**（実稼働苛性化と一致、計 `+144 銀/kg`） | 電解苛性工場との正しい立地・原料比較が働くようになる（目標 751 との差の見直しは Q6）。 |
| **製油所** (`petroleum_site`) | アルカリ洗浄 NaOH 費が `6.0 銀/kg` で見積り | **`~106.68 銀/kg`** で見積り | 実稼働との見積り不一致を解消。 |
| **硝酸工場** (`nitric_works`) | レトルト法：商人硝石 `20.87〜38.52 銀/kg` | 案 A (`nitre_remote = 7.30`) なら HNO₃ 原価 **`約 -3.4 銀/kg`**；外 HNO₃ は上限付き | 外の硝酸に数量上限が付くため、商業生産には硝酸工場（レトルトまたはアンモニア酸化）が必須化。 |
| **ゴム工場** (`rubber_works`) | 硫黄 `6.30` + 都市道路運賃 | 倉庫硫黄連携なら産地側は約 `2.17〜3.0` + 運賃、都市買は `6.30` 相当 | 硫黄配合比が数%のため総原価（数百銀/kg）への影響は 1% 未満。 |

---

## 5. コーディネーターに書いてもらう画面の文言一覧

設計外の文言を勝手に出さないよう、今回の実装で画面・エラー表示に必要になる文言スロットを以下に並べる（キー名は既存の `translation.rs` / `ECON2b-2.md` の形式に合わせる想定）。

1. **化学薬品市場の「外の供給」上限・残量表示**（対象：[regions.rs](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/crates/chemifacta-godot/src/economy_session/regions.rs) ほか、都市市場パネル）：
   - 日次または月次の上限値と残り枠を示すラベル（例：「外の供給の上限」「今日の残り」に相当する確定文言と単位書式）。
   - `sulfuric_acid`（緑礬法）、`ammonia`（輸入の硇砂）、`nitric_acid`（外の硝酸）の上限到達時に購入が拒否・縮小されたときの拒否メッセージ / 理由ラベル（`RUST_ECONOMY_ERROR_...` 用）。
2. **肥料の立地比較見積りの基準規模注記**（対象：肥料工場建設・比較パネル）：
   - `fertilizer_site.rs` を PILOT 基準（過リン酸石灰 `3.6 t/day`・硫安 `5.0 t/day`）に変えた場合、画面の見積り条件欄に「試作規模（〜t/日）での試算」や「ガス洗浄前安水前提」等の注記文言を出すか（既存の数値表示だけなら不要）。
3. **アリザリン・製油所の苛性ソーダ見積り単価のラベル**（対象：[dyestuff_site.rs](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/crates/chemifacta-planet/src/dyestuff_site.rs)・[petroleum_site.rs](file:///home/ktppp/orca/workspaces/chemifacta/pet1a-petroleum/crates/chemifacta-planet/src/petroleum_site.rs)）：
   - `6.0` バグ修正後、画面上の「都市からの苛性ソーダ」費目が実態（ソーダ灰と生石灰からの苛性化基準）を表すため、既存ラベル（「苛性ソーダ」等）をそのまま使うか「苛性ソーダ（苛性化換算）」等に改めるか。
4. **古いセーブ互換 (`adopt_*`) に関する表示**：
   - ECON2b と同様に既存の画面ボタン／更新確認で足りるか、新たな項目名（例：商人の価格・上限の引き継ぎ文言）が要るか。
5. **`docs/design/econ2-merchant-prices.md` の更新箇所**：
   - 上記 Q1〜Q6 の採用案と確定した画面文言の追記。
