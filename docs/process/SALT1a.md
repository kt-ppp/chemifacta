# SALT1a — 採塩（天日・平釜・岩塩・鹹水）：史料調査・現状コード監査・モデル案

> **目的**：ルブラン法・アンモニア法（および研究・特別発注・他地域取引）が共有する「塩」の採取・濃縮・晶析・洗浄・乾燥・供給を、現実の物理化学・気候・地域鹹水組成に基づいてモデル化するため、公開史料調査（1章）・現行コード監査（2章）・モデル案と影響比較（3章）・実装前決定事項（4章）をまとめる。  
> **状態**：**SALT1a 調査完了・設計方針決定済み（SALT1b 実装は別指示待ち）**。本体の Rust / GDScript / データ係数・既定値は未変更。  
> **表記**：[採用方針](../design/salt1-salt-works.md) および [出典記録の流儀](../economy/BAL6-sources.md) に従い、性質を **確認済み事実 [A=頁画像確認 / A(OCR)=OCRのみ]**・**未確認/欠落 [未読]**・**データに基づく推算 [D]**・**ゲーム上の簡略化 [簡略化]**・**暫定係数 [暫定]** に区別し、史料の数値に合わせて係数を逆算しない。

---

## 1. 公開史料の調査（19世紀末までの製塩・ソーダ原料塩）

一次確認に用いた公開文献はすべて Internet Archive 収蔵のパブリックドメイン書籍である。頁番号の誤認を防ぐため、数値表・主要記述はスキャン頁画像（`A`）で目視確認した。

### 1.1 参照文献一覧と確認範囲

| 略号 | 書誌（著者・書名・刊年） | 確認方式 | 確認範囲・欠落注記 |
|---|---|---|---|
| **F1900** | F. A. Fürer, *Salzbergbau- und Salinenkunde*, Braunschweig, 1900 (`salzbergbauunds00frgoog`) | **A**（頁画像 `leaf=page+28`） | p. 93–94, 96–97, 99–100（沸騰塩の結晶・洗浄・不純物害）, p. 176–177（Usiglio 表）, p. 573–574（枝条架・溶解費）, p. 591–601, 606–609（天日塩田：南仏 Giraud・西 Torrevieja・アドリア海・成分表）, p. 703–704, 708–710（燃料・Pfanne 能力・熱計算）。p. 705–707 のみ `A(OCR)` |
| **L2-1880** | G. Lunge, *A Theoretical and Practical Treatise on the Manufacture of Sulphuric Acid and Alkali*, Vol. II, London, 1880 (`atheoreticaland01lunggoog`) | **A**（頁画像）＋ **A(OCR)** | p. 40–43（leaf 61–63, 68：ルブラン法の塩種選好・不純物害・英国/独価格）。**欠落**：p. 42 対向の Common salt 分析折込表（p. 43 付表相当）は Google スキャン `leaf 64–67` が白紙・重複頁で **[未読]** |
| **L2-1894** | G. Lunge, *Handbuch der Soda-Industrie*, 2. Aufl., Bd. II, 1894 (`handbuchdersoda00lunggoog`) | **A**（頁画像） | p. 10–13（leaf 29–32：上記欠落の補完として岩塩・塩湖・英国/独/米/白の工業用平釜塩分析表、税・価格）。同一著者の後年版として区別 |
| **L3-1880** | G. Lunge, 同上 Vol. III, 1880 (`atheoreticaland03lunggoog`) | **A**（頁画像）＋ **A(OCR)** | p. 4（leaf 25）, p. 8（leaf 29：Dombasle / Northwich 鹹水費・岩塩溶解）, p. 34（leaf 55：1874年南仏 Solvay 原価）。p. 35–36 ほか一部は `A(OCR)` |
| **S1906** | H. Schreib (tr. L. Gautier), *Traité de la fabrication de la soude d'après le procédé à l'ammoniaque*, Paris, 1906 (`traitdelafabric00gautgoog`) | **A**（頁画像） | p. 69–71（leaf 81–83：ボイラー炭換算・鹹水/岩塩/精製塩の価格とアンモニア法適否）, p. 80–82（leaf 92–94：岩塩溶解槽と精製）。p. 66–68, 72–74 は `A(OCR)`（表72頁の数値列は文字崩れが多いため引用を控える） |
| **P1851 / P1877** | A. Payen, *Précis de chimie industrielle*, 1851 t.1 (`prcisdechimiein01payegoog`) / 1877 t.2 | **A**（leaf 194, 196–197 = p.172, 175–176）＋ **A(OCR)** | p. 176（石灰+芒硝による塩水事前清澄、*Schlottage* 初析石膏・芒硝除去）、p. 165–170, 175 `A(OCR)`（Balard 夏冬作業・商業塩比較） |
| **C1915** | A. F. Calvert, *Salt in Cheshire*, London, 1915 (`cu31924030692697`) | **A**（p. 942 leaf 975）＋ **A(OCR)** | p. 942（1773年 15 cwt/t vs 1914年 1.5–2 t塩/t炭、26%鹹水と結晶・スケール）。p. 944–946 水分滴下損は `A(OCR)` |
| **T1913** | T. E. Thorpe, *Dictionary of Applied Chemistry*, Vol. V (1913) (`dictionaryofappl05thorrich`) | **A(OCR)**（scandata XML 未提供） | "Sodium Chloride" 項（開放平釜 2–2.5 t塩/t炭、多重効用真空缶 5–6 t塩/t炭・500–720 t/日、枝条架 60 kg/(ft²·日)） |

---

### 1.2 海水濃縮・析出順序（Usiglio 1849）

J. Usiglio（*Ann. Chim. Phys.* [3] **27**, 92, 172 (1849)）による地中海 Cette 沖海水 1 L（`1,025.8 g`, `3.5° Bé`, `d=1.0258`）の自然蒸発実験の原表を **F1900 p. 177 [A]** より整理する。

| 比重 °Bé | 密度 `d` | 残存体積割合 | `Fe2O3` (g) | `CaCO3` (g) | 石膏 `CaSO4·2H2O` (g) | `NaCl` (g) | `MgSO4` (g) | `MgCl2` (g) | `NaBr` (g) | 化学的意味 |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| 3.5 | 1.0258 | 1.000 | — | — | — | — | — | — | — | 原海水（注1） |
| 7.1–14.0 | — | 0.533→0.245 | 0.0030 | 0.0642+痕跡 | — | — | — | — | — | 鉄・炭酸塩先行沈殿 |
| **16.75** | 1.1290 | **0.190** | — | 0.0530 | **0.5600** | — | — | — | — | **石膏析出開始**（体積約 1/5） |
| 20.60–25.00 | →1.217 | 0.1445→**0.112** | — | — | **0.9060** | — | — | — | — | **累計石膏 1.4660 g（全 CaSO4 の 83.8%）が NaCl 前に析出** |
| **26.25** | 1.218 | **0.095** | — | — | 0.0508 | **3.2614** | 0.0040 | 0.0078 | — | **NaCl 析出開始**（25° Bé 超） |
| 27.00 | 1.225 | 0.064 | — | — | 0.1476 | **9.6500** | 0.0130 | 0.0356 | — | 主採塩域 |
| **28.50** | 1.241 | **0.039** | — | — | 0.0700 | **7.8960** | 0.0262 | 0.0434 | 0.0728 | ここまでで **NaCl 累計 20.807 g（全量の 70.1%）** |
| 30.20 | 1.259 | 0.0302 | — | — | 0.0144 | 2.6240 | 0.0174 | 0.0150 | 0.0358 | — |
| **32.40** | — | **0.023** | — | — | — | 2.2720 | 0.0254 | 0.0240 | 0.0518 | ここまでで **NaCl 累計 25.703 g（86.6%）** |
| 35.00 | 1.3177 | **0.0162** | — | — | — | 1.4040 | **0.5382** | 0.0274 | 0.0620 | **MgSO4 共析が急増** |
| 35° Bé 残母液 | 1.3177 | 16.2 cm³ | — | — | — | 2.5885 | 1.8545 | 3.1640 | 0.3300 | ＋ `KCl 0.5339 g`（`Mutterlauge`） |

> 注1：F1900 p. 176 [A] 自身、Usiglio 試料は白亜紀石灰岸近傍の地中海水で外洋より `CaCO3` と `MgSO4:NaCl`（1:11.98 vs 外洋 1:13.55）が高い点を注記する。また脚注 `1,7488 Gyps = 1,3828 CaSO4` 相当、合計析出＋母液塩分は `29.696 g NaCl/L` 等の原分析（29.424 g/L）と微小差がある。

---

### 1.3 天日製塩（面積・蒸発量・工程分離・純度・にがり扱い）

| 項目 | 史料値・観察事実 | 出典 |
|---|---|---|
| **南仏 Giraud の塩田面積構成** | 保有地 20,000 ha のうち実蒸発・結晶面積：**予熱ラグーン（Étang de la Galère）250 ha ＋ 同心濃縮池（*partenements/chauffoirs*）1,250 ha ＝ 計 1,500 ha**。この上に 1等結晶池（*tables salantes*, 140 m 四方・深さ 30 cm × 32面）**60 ha**、さらに 27–35° Bé 処理池（2・3・4等＋*sels mixtes*）計 **60 ha**（15+27+10+7 ha 等）＋冬期池 2 ha（深 4 m）。 | F1900 p. 593–595 [A] |
| **Giraud の蒸発・収率** | 3.6° Bé→25° Bé まで 1 m³ 海水を **102 L** へ濃縮（~90% の水を濃縮池で除去）。16° Bé から石膏が池底に落ち、数年ごとに除去。ミストラル＋高温（液温最高 40°C）下で最大 **1 cm/日**（1,500 ha で 150,000 m³/日）、5–6か月（150日）運転。結晶池（60 ha）では平均蒸発 **6–7 mm/日** で毎日 1 mm の塩層が析出、50日の結晶期で層厚 30–55 mm、**1等塩 50,000 t（結晶池あたり 800 t/ha；全蒸発・結晶面積 1,620 ha 基準では 1等塩のみで約 31 t/ha/年）**。 | F1900 p. 593–595 [A] |
| **地中海・アドリア海の操作差** | **Torrevieja（西）**：1,600 ha ラグーン（塩床 42 cm 上に液深 30–35 cm）。年 5–7 cm 晶出し生産力記述は p. 597 に「1050000 t」とあるが（同書の 1600 ha×5–7 cm 物理規模に対し一桁大きい可能性があり原文表記のまま記録 `[sic: 1050000 t]`）、収穫前洗浄を実施。原価（I等）**3.68 ペセタ(=fr)/t**（労務1.346+資材0.097+管理0.877+運搬1.000+野積減耗0.160+雑0.200）、輸出価格 **8.50 fr/t（未洗 7 fr/t）**。Cadiz 原価 **2.37 fr/t**。<br>**Pirano 等アドリア海**：1 ha（100×100 m）内に 6段階池（6→5→4→3→2→*cavedini*）。結晶床 11.68×6.49 m に **5 mm** の薄層供給で好天時 **0.5–1.0 kg/(m²·日)** を毎日収穫、雨水対策の深溜め（`f`, 面積の 1/152・深 760 mm）を並設。粘土混入を抑えるため藻類マット（*feutre Dol*, 1.5 mm, Giraud）または 3年硬化粘土床（Pirano）を用いる。 | F1900 p. 594–600 [A] |
| **切り上げ点とにがり・結晶洗浄** | **30° Bé で母液を必ず抜き去る**（F1900 p. 606 [A]）。30–35° Bé へ続けると昼に NaCl・夜間冷却で苦汁塩（`MgSO4` 等）が混晶化するため（p. 607）。収穫塩は堤上または貯塩山（*gerbes/vaches/camelles*, Giraud は幅 18 m×高 7.5 m の無蓋山）に積み数か月〜2年放置し、吸湿性の `MgCl2` を空気中の湿気や雨（塩の約 7% を溶出するが純度向上、p. 595）で流下・滴下除去する。東インド等では遠心分離も使用（p. 592）。 | F1900 p. 592, 595, 601, 606–607 [A] |
| **Giraud 比重別天日塩純度（%）** | ・1等食塩（–27° Bé）：`NaCl 97.100, KCl -, MgCl2 0.100, CaSO4 1.115, MgSO4 0.221, 不溶 0.050, H2O 1.400`<br>・**工場用塩（*Salz für die Fabriken*, 27–29° Bé）**：`NaCl 94.212, KCl 痕跡, MgCl2 0.377, CaSO4 0.621, MgSO4 0.506, 不溶 0.030, H2O 4.201`<br>・塩蔵用（29–32.5° Bé）：`NaCl 91.217, KCl 0.122, MgCl2 1.300, CaSO4 0.440, MgSO4 0.612, 不溶 0.050, H2O 5.758`<br>・32.5–35° Bé（7 ha）：ほぼ等量の `NaCl + MgSO4` 複塩（*Sels mixtes*）→ 隣接化学工場へ。残母液（1 m³ 海水から 16 L）を冬期冷却し `<12°C` でカーナライト、`>12°C` でエプソマイト回収（Balard 法：**P1851 p. 166–170 [A(OCR)]**, **F1900 p. 595–596 [A]**）。 | F1900 p. 595 [A] |
| **その他天日塩分析例（%）** | St. Felice（ヴェネツィア）`NaCl 95.91, MgCl2 0.46, CaSO4 0.49, Na2SO4 0.40, H2O 2.58` / Trapani `NaCl 96.35, MgCl2 0.50, CaSO4 0.45, Na2SO4 0.51, H2O 2.12` / Marennes `NaCl 97.20, MgSO4 0.50, MgCl2 0.40, CaSO4 1.20` / 仏灰塩 Croisic `NaCl 87.97, MgSO4 0.50, MgCl2 1.58, CaSO4 1.65, H2O 7.50` / 露未洗 St. Ubes 3等 `NaCl 80.09, MgSO4 7.27, CaSO4 3.57, H2O 8.36`（1等 `96.50`）/ **比較**：スコットランド海水煮詰塩（Henry）`NaCl 93.55, MgSO4 1.75, MgCl2 2.80, CaSO4 1.50`。 | F1900 p. 608 [A] |

---

### 1.4 平釜・煎熬製塩（燃料・釜面積・枝条架・スケール・洗浄）

#### 1.4.1 燃料消費・熱効率・原水濃度の影響

1. **英国チェシャー開放平釜（*open pan*）**：
   - **T1913 [A(OCR)]**：「普通開放平釜では燃料（灰分 15–20% の粉炭 *slack*）**1 t で塩 2–2.5 t**（＝**石炭 0.40–0.50 t / t 塩**）、良好な三重効用真空缶では **1 t で塩 5–6 t**（＝**0.17–0.20 t / t 塩**）。大型直火釜の産出量は **15 t/24h**、多重効用缶 1 組は **500–720 t/24h**」。
   - **C1915 p. 942 [A]**：飽和鹹水（約 `26%`, 比重 `1.205`, 沸点 `226°F ≈ 107.8°C`, L2-1880 p. 42 では `109.7°C`）について、1773 年改良前で `15 cwt coal / 20 cwt salt`（`0.75 t/t`）、1914 年でも開放釜の多くは **石炭 1 t あたり塩 1.5–2 t（＝0.50–0.67 t/t）**。
2. **独墺 *Salinen* の実測燃料消費（F1900 p. 703–704 [A]；塩 100 kg あたり）**：

| 製塩所 | 鹹水濃度（%） | 燃料（100 kg 塩あたり） | 換算（t 燃料 / t 塩） | 備考 |
|---|---:|---|---:|---|
| Rappenau | 26.00 | **43.10 kg Steinkohle（瀝青炭）** | **0.431** | ほぼ飽和 |
| Königsborn | 22.68 | **50.10 kg Steinkohle** | **0.501** | — |
| Wimpfen | 26.00 | **50–75 kg Steinkohle** | **0.50–0.75** | — |
| Neusalzwerk | 17.98 | **55.94 kg Steinkohle** | **0.559** | 希薄鹹水 |
| Münster am Stein | 18.11 | **55.05 kg Steinkohle** | **0.551** | 希薄鹹水 |
| Schönebeck / Dürrenberg / Staßfurt | 24.13 / 24.76 / 23.55 | 128.18 / 158.92 / 168.15 kg Braunkohle | 1.28–1.68（褐炭） | 褐炭発熱量約 2,434 kcal/kg (p.708) |
| Halle / Artern | 20.83 / 25.00 | 181.05 / 191.51 kg Braunkohle | 1.81–1.92（褐炭） | — |
| アルプス諸所 (Hall, Ebensee, Ischl, Aussee 等) | 24.36–25.00 | 0.152–0.188 m³ 軟木（2,800 kcal/kg） | — | Ischl 近代化 0.367(1778)→0.208 m³/100kg(1863) |

3. **理論熱量・濃度別蒸発水量・熱効率（F1900 p. 707–710 [A]）**：
   - `18.75°C` 飽和鹹水（`26.626%`, `342 kg 塩/m³`, `861 kg 水/m³`, 沸騰塩の比熱 `Cp ≈ 0.8771 kcal/(kg·K)`, `bp = 108.75°C`）から 1 kg 塩を得るには **2.514 kg 水の蒸発＋昇温で理論 `1,604 kcal/kg`（6.71 MJ/kg）**（オーストリア実務基準 `1,766 kcal/kg = 7.39 MJ/kg`）。
   - 熱利用効率 `N = 176,600 / (c × m)` は通常蒸気ボイラー `65–70%`、平釜ではさらに 10–12% 低いことが多いが良好な炉で **Dürrenberg 64.5%〜Ischl 83.6%**（F1900 p. 707–708 [A]）。
   - **F1900 p. 710 [A]** より、初濃度による必要蒸発水量・理論熱量（1 kg 塩あたり）：`26.626%` で `2.52 kg 水 / 1,608 kcal`、`20%` で `3.67 kg / 2,319 kcal`、`15%` で `5.23 kg / 3,283 kcal`（さらに Dürrenberg 経験式 `C = 0.630 W/K` hl 褐炭/100 kg 塩：水塩比 `W/K` にほぼ比例）。
   - **希薄鹹水対策**：天然塩水 `3–12%`（例：Sooden `10%`, Schönebeck/独諸源泉 **S1906 p. 69 [A]**）は直接煮詰めると燃料が膨大になるため、① **枝条架（Gradierwerk）** による風力濃縮（Sooden 例 **F1900 p. 573 [A]**：片面壁面積 `6,894 m²`, 6,101 時間で `107.7 kg/m³ → 288.59 kg/m³` へ濃縮し `4.03 m³/m²` 蒸発；ただし飛散・*Dornstein* 石膏スケール等により **粗塩 18.48% を損失**）、または ② **岩塩溶解による増強**（F1900 p. 574 [A]：`95 → 295 kg/m³` に 10 個×`4 m²` 溶解槽・設備費僅か `6,000 Mk` で達成）を用いた。

#### 1.4.2 釜床面積・操作温度・不純物分離・洗浄・品質

- **釜面積と日産量**：**F1900 p. 704–705 [A, A(OCR)]**：飽和級鹹水（21–26%）の平釜 1 m²・24時間あたり産塩量は **55.8–119.3 kg/(m²·日)**（Schönebeck `75.6`, Staßfurt `82.4`, Dürrenberg `87.1`, Hallein `95.0`, Hallstatt `119.3`；水蒸発量 `0.181–0.280 m³/(m²·日)`）、一方希薄鹹水 Neusalzwerk（18%）は **17.2 kg/(m²·日)**。`100 m²` 細粒塩釜 1 基あたり **10,000 kg/日（10 t/日）** に約 8–9 人、釜板修繕に `0.486 kg 鉄板/t 塩`（Dürrenberg, p. 707 `A(OCR)`）。
- **操作温度と粒度（L2-1880 p. 41 [A], C1915 p. 942 A(OCR), F1900 p. 93–94 [A]）**：
  - 沸騰（`~108–110°C`）で速く掻き出す細粒 *butter salt / Feinsalz*（1日 2–3 回掻出）に対し、**沸点以下（`160–170°F = 71–77°C`, 1日 1回または2日に1回掻出）で晶出する粗粒 *common pan-salt*** は多孔質・粗大結晶となる。
- **不純物の挙動と釜スケール・洗浄**：
  - **石膏（`CaSO4`）**：高温で溶解度が下がる無水物・半水化物を含め微細泥状および釜底硬着（*Pfannenstein / pan-scale*：`Na2SO4 + CaSO4 + NaCl` 複塩や石膏。**F1900 p. 96, 98–99 [A], L2-1880 p. 20–21 [A(OCR)], C1915 p. 942 [A]**）として析出し伝熱阻害・釜板焼損・塩塊固化（乾燥で無水石膏化しセメント状に固結）を起こす。*Schlottage*（最初の沸騰析出塩＋石膏を鋤き取る事前清澄、**P1851 p. 176 [A]**）や石灰＋芒硝事前精製で低減できる。
  - **塩化マグネシウム・芒硝・付着母液（F1900 p. 96–100 [A]）**：`0.2% MgCl2` でも吸湿性で固結・潮解を起こし、高温乾燥で `MgCl2 + H2O → MgO + 2HCl` と塩酸を発生させる（p. 97）。滴下のみの湿塩（付着母液 10–12%）から母液中の副塩の約 `1/10` が製品へ混入する（例：母液 `20%` 副塩→製品 `~2.5%`、p. 96）。遠心分離（残水分 `~4%`）や **飽和 NaCl 鹹水による洗浄** で `MgCl2` は **約 1/5**（`0.482% → 0.0962%`）、アルカリ硫酸塩は約 1/2、石膏は 約 7/10 へ減少する（Schönebeck 試験, F1900 p. 99 [A]）。
- **平釜塩の実測成分（L2-1894 p. 11–13 [A]）**：
  - **Cheshire（乾燥）**：`NaCl 98.250, CaCl2 0.025, MgCl2 0.075, CaSO4 1.550`
  - **Cheshire（Brown, 商業湿塩）**：`NaCl 93.16, MgCl2 0.11, CaSO4 1.01, MgSO4 0.13, CaCO3 0.15, 水分 5.44`
  - Schönebeck `NaCl 97.141, CaCl2 0.564, MgCl2 1.466, CaSO4 0.817` / Halle `98.356` / Friedrichshall 粗 `97.48, H2O 1.80` / 細 `97.55, H2O 1.49` / Königsborn `95.90, MgCl2 1.10, CaCl2 0.27` / Neusalzwerk `91.35, H2O 6.68, CaSO4 1.00, MgCl2 0.57, CaCl2 0.39`。

---

### 1.5 ルブラン法・アンモニア法が使った塩の質・形・値段

> [BAL6-sources.md](../economy/BAL6-sources.md) 換算基準：`£1 = 20s = 800 銀`（`1s = 40 銀`, `1d = 10/3 銀`）、`1 fr ≈ 32 銀`、`1 long ton = 1,016.0469 kg`、`1 t = 1,000 kg`。

1. **ルブラン法（硫酸塩炉・*salt-cake furnace*）**：
   - **使う形・粒度**：**固体の普通平釜塩（*common pan-salt*, 沸点以下晶出の粗粒）が最良**（**L2-1880 p. 40–42 [A]**）。岩塩は表面がガラス状で硫酸に溶けにくく粗砕が必須（細粉や細粒 *butter salt* は酸が浸透せず釜底で固結し割れの原因）。
   - **不純物害**：`CaSO4`（岩塩では時に **8%** に達する）は反応せず黒灰炉を経てソーダ灰品質を落とす。`MgCl2・CaCl2` は硫酸を無駄に消費する。`Fe2O3・Al2O3` は重大障害（このためチェシャー岩塩は硫酸塩法に不適）。**水分**は過多だと HCl 凝縮を妨げ、貯蔵中の乾燥で酸配合比が変動する（L2-1880 p. 41–42 [A]）。
   - **価格（L2-1880 p. 42 [A]）**：
     - ランカシャー工場着チェシャー普通塩：**6s–8s / long ton** ＝ **0.236–0.315 銀/kg**（[costs.toml](../../data/industry/costs.toml) の `salt_per_kg = 0.25` は 6s/t を純度 0.95 で割った値）。
     - スコットランド / タインサイド（チェシャー移入）：1869年 **14s 6d / ton** ＝ **0.571 銀/kg**。
     - 独ヴュルテンベルク製塩所 **15s/t（0.591 銀/kg）**、ザクセン **17–28s/t（0.669–1.102 銀/kg）**、Staßfurt 岩塩山元 **3s/t（0.118 銀/kg）** → ライン川化学工場鉄道輸送後 **15–16s/t（0.591–0.630 銀/kg）**。
2. **アンモニア法（Solvay 法）**：
   - **使う形と理由**：反応塔では濃厚鹹水（約 **38–40° Tw, 約 260–310 g/L**；飽和 `42° Tw` だと NH3 吸収時に `NaCl` が析出するため少し薄める：**L3-1880 p. 8 [A]**）が必要。**天然飽和鹹水（岩塩層の地下水を揚水）または岩塩溶解鹹水**を用い、**精製煮詰塩（*sel raffiné*, 乾燥純度 `97–98% NaCl`）は燃料費が高すぎるため使わない**（**L3-1880 p. 8 [A], S1906 p. 70–71 [A]**）。岩塩や天日/工場塩を使う場合は、シャンクス式多槽溶解槽（4〜6区画）で水に溶かすか（**L3-1880 p. 8 [A], S1906 p. 81–82 [A]**）、希薄天然鹹水を固体塩で補強する（Varangéville で鹹水塩 5 t あたり岩塩 1 t, L3-1880 p. 8 [A]；または **S1906 p. 66–67, 81 [A(OCR)/A]** の手法 2–5）。
   - **不純物要件**：天然鹹水は岩塩ボーリング鹹水より `Mg・Ca` が多く（S1906 p. 70–73 [A]）、アンモニア・炭酸アンモニウムや石灰乳＋ソーダによる事前精製が必須（L3-1880 p. 8 [A], S1906 p. 73–74, 80 [A(OCR)/A]）。`SO4^2-` は石灰と蒸留時に `CaSO4` スケールを増やす（S1906 p. 73 fn [A(OCR)]）。
   - **価格**：
     - **天然鹹水中塩**：Northwich **6d / long ton** ＝ **0.0197 銀/kg**、Dombasle **1s / long ton** ＝ **0.0394 銀/kg**（**L3-1880 p. 8 [A]**；`BAL6` `brine_salt_per_kg = 0.0394` の原典）。Schreib **p. 69–70 [A]** でも好条件井戸 `2.5–6.25 c/100 kg`（0.008–0.020 銀/kg）、平均 `12.5 c`（0.040 銀/kg）、工場買上 `25–50 c/100 kg`（0.080–0.160 銀/kg）、これに対し石炭消費相当の平釜塩基準値 `1.52 fr/100 kg`（0.486 銀/kg）、独ライン輸入岩塩 `1.25–1.75 fr/100 kg`（0.400–0.560 銀/kg）。
     - **固体岩塩使用時**：1874 年南仏 Solvay 試算（**L3-1880 p. 34 [A]**）でソーダ 1,000 kg あたり岩塩 `1,942 kg @ 21 fr/t (= 0.672 銀/kg)` ＝ **40.78 fr（全原価 180.56 fr の 22.6%）**。

---

## 2. 現行コードの確認（SALT1a 監査結果）

本リポジトリ現時点（`salt1-works` ブランチ）の実コードと、本体クレート群（[crates](../../crates)）を参照してワークスペース外（`/dev/shm/salt1-target` ビルド）から実行した診断プローブによる計測結果を記録する（本体コードは無変更）。

### 2.1 「完全に分ける」旧塩近似が残っている箇所

| モジュール / ファイル | 現行の挙動 | 問題点（[設計文書](../design/salt1-salt-works.md) との乖離） |
|---|---|---|
| [evaluation.rs:259-263](../../crates/chemifacta-industry/src/evaluation.rs#L259-L263) (`classify`) | `"salt-intake:feed"` を `Solvay => Material::Brine`, `Leblanc => Material::Salt` へ分岐。`quantity_costs` (`696–700`) で前者に `brine_salt_per_kg=0.0394`, 後者に `salt_per_kg=0.25` を純 `NaCl` kg に対して課金 | ルブラン法とアンモニア法で別原価体系の簡略化が非対称（[PROC5b 14章](PROC5b.md)）。アンモニア法には固体 `Material::Salt` 溶解経路がない |
| [regional.rs:3666-3678, 3832-3903](../../crates/chemifacta-economy/src/regional.rs#L3666-L3678) (`procure`) | `raw_brine == false`（**全地域のルブラン法** と **第6地域/未精製のアンモニア法**）で、湖水 `liters` から **`NaCl`（要求組成成分のみ）を抽出し、残りの水＋全 `MgCl2/CaCl2/Na2SO4/KCl` を `upstream` へ戻して液処分費 `0.002 銀/kg` のみ課金**。`purchase_cost` (`5320-5342`) で `0.25`（Salt）または `0.0394`（Brine 溶質）を課金 | 地域ごとの塩水濃度差・気候蒸発差・平釜石炭費・塩田面積・石膏/にがり分離損失・製品塩不純物・製塩設備費が**すべてゼロ** |
| [scenario.rs:132-161](../../crates/chemifacta-industry/src/scenario.rs#L132-L161) / [public.rs:307-331](../../crates/chemifacta-industry/src/public.rs#L307-L331) | 全地域の湖中心に `Material::Brine`、最寄り湖岸セル `shore` に `Material::Salt` ターミナルを無条件生成。なお **`Mineral` に岩塩鉱床（`Halite`）は存在しない**（`scenario.rs:99-124`） | 淡水湖（第5地域 `0.04 g/L`）や高 Mg 火山湖（第4地域）にも湖岸に 0.25 銀/kg の純 NaCl 市場が擬似出現する |
| [regional.rs:1082-1087, 4132-4226](../../crates/chemifacta-economy/src/regional.rs#L1082-L1087) | `depot_feed` は `!matches!(Water \| Brine \| SulfuricAcid)` のため `Material::Salt` の地域間輸送受け入れ枠はあるが、`procure_own_acid` に相当する**自社製塩工場調達（`procure_own_salt`）は未実装** | プレイヤーが製塩工場を建ててもソーダ工場原料・特需・都市市場へ一貫接続されない |
| Godot / fixture 等 | [industry_session.rs](../../crates/chemifacta-godot/src/industry_session.rs#L649)、[mines.rs](../../crates/chemifacta-godot/src/economy_session/mines.rs#L193)、[regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs#L282)、[bal1.rs](../../crates/chemifacta-economy/tests/support/bal1.rs#L106-L113)、[bal5_play.rs](../../crates/chemifacta-planet/examples/bal5_play.rs#L1555)、[proc5b1-inputs.csv](proc5b1-inputs.csv) が上記単価・純 NaCl 供給を前提とする | — |

### 2.2 下流ソーダ工程での不純塩の扱い（`soda.rs`）

- **ルブラン法**（[soda.rs:506-675](../../crates/chemifacta-process/src/soda.rs#L506-L675)）：
  - `feed("salt", &[("NaCl", s, 2.1)])` のみ想定。
  - `salt-cake-furnace` は `NaCl + H2SO4` しか反応式を持たない。`MgCl2` / `CaCl2` の H2SO4 消費・`HCl` 発生、`H2O(l)` の蒸発（HCl 凝縮負荷）が未実装。
  - `residue-separator`（`655–667`）は `C::Select` で `["CaS", "CaCO3", "C", "Na2SO4", "NaCl", "Na2CO3"]` のみ `1.0` 分離し `otherwise: 0.0` としている。したがって**塩中の `CaSO4(s)` や `MgO(s)` がこのまま黒灰炉を通ると、抽出液側（`soda-liquor`）へ抜けてしまう**（`PhaseSplit` 化または不溶性固相の明示、あるいは `CaSO4 + 2C → CaS + 2CO2` の要否判断が必要）。
- **アンモニア法**（[soda.rs:728-765](../../crates/chemifacta-process/src/soda.rs#L728-L765)）：
  - `raw-brine-intake:feed`（`PROC5b` 精製あり）または `salt-intake:feed`（旧無精製、常に `Material::Brine`）のみで、**固体 `Material::Salt`＋`Water` の溶解・増強経路がない**。

### 2.3 M6 実験台と M7 製塩工程モデル

1. **M6 実験台**（[salt_lake.rs](../../crates/chemifacta-lab/src/salt_lake.rs), [salt_operations.rs](../../crates/chemifacta-lab/src/salt_operations.rs)）：
   - `equilibrium_settings` は 9 固相 `["halite", "sylvite", "gypsum", "anhydrite", "epsomite", "carnallite", "mirabilite", "thenardite", "calcite"]` を有効化。
   - `evaporate_for` は `1,000 W` 上限ヒーターで潜熱除算により液相 `H2O` 質量を引き去り、`PrescribedEvaporationNoGasEquilibrium` で毎回 `brine::equilibrate` を呼ぶ。気液物質移動係数・沸点上昇はなく、**熱伝達の時間積算と平衡分配が厳密分離**されている。
   - `filter_wet`（固相 100% 捕捉＋均一液保持割合 `retained`）と `wash_crystals`（`replace_kg = (held_kg * displacement).min(dose_kg)` の凍結置換＋洗浄後再平衡）が実装済み。
2. **M7 製塩フローシート**（[salt.rs](../../crates/chemifacta-process/src/salt.rs), [M7.md](M7.md), [pilot.rs](../../crates/chemifacta-economy/tests/support/pilot.rs)）：
   - `intake → clarifier → preconcentrator(Evaporate) → precrystallizer(Crystallize) → gypsum-separator(Separate) → recycle-mixer → evaporator → crystallizer → separator → wash → dryer → product`（＋`purge → bittern`）。
   - **現状の制約**：
     1. 原料が [feed.toml](../../data/process/feed.toml) の `reference_brine` 固定で、地域湖水・気候・海水を受けない。
     2. `Evaporate / Crystallize` が `BrineOptions::default()` 固定のため **4 固相**（`halite, sylvite, gypsum, anhydrite`）しか使えず、`mirabilite / thenardite / epsomite / carnallite` が有効になっていない。
     3. M7 既定値 `SaltSettings::default()`（`fresh_water_kg_s = 0.001`, `fuel_kg_s = 0.0003 wood × 2基`）は水に対し火力が過大で比エネルギー `617.7 MJ/kg`（`wash` 併用でも `439.7 MJ/kg`）となり、`fresh_water_kg_s` を `0.005` へ増やすと乾燥熱不足で `salt_assay` が `"salt assay requires dry residue without free water, liquid or gas"` エラーを出す（実測確認済；一方 `pilot.rs` の改良条件 `fw=0.04, coal 0.00505 kg/s` は適切に収束）。
     4. 天日蒸発モード（気候 `E_net` と池面積による無燃料蒸発）および第6地域の半固体湖水取込を持たない。

### 2.4 M3a Pitzer 平衡モデルで扱える相と限界

- **登録済み相**：[brine-equilibria.toml](../../data/brine-equilibria.toml) には `halite`, `sylvite`, `gypsum`, `anhydrite`, `mirabilite`, `thenardite`, `epsomite`, `carnallite`, `nahcolite`, `natron`, `calcite` の 11 相のみ。
- **未登録だが [pitzer.dat](../../data/pitzer.dat) に既に存在する主要蒸発岩・苦汁鉱物**：`Bischofite` (`MgCl2:6H2O`), `Hexahydrite` (`MgSO4:6H2O`), `Kieserite` (`MgSO4:H2O`), `Bloedite` (`Na2Mg(SO4)2:4H2O`), `Glauberite` (`Na2Ca(SO4)2`), `Polyhalite` (`K2MgCa2(SO4)4:2H2O`), `Kainite` (`KMgClSO4:3H2O`), `Schoenite`, `Glaserite`, `Syngenite`, `Burkeite` 等。高濃縮域の Na-Mg-Ca-SO4-Cl 相分配を忠実に追う場合は特に `bloedite / glauberite / bischofite / hexahydrite` が重要。
- **数値・有効範囲制約**（[pitzer.rs:16-20, 315-347](../../crates/chemifacta-core/src/pitzer.rs#L16-L20)）：
  - **温度 `273.15..=373.15 K`**：実測通り、飽和鹹水の常圧沸点 `382.15 K`（109°C）を渡すと **`temperature outside 273.15..373.15 K`** でエラー停止する。一方、史実の工業用「並塩 *common pan-salt*」の蒸発温度 **`71–77°C (344–350 K)`**（L2-1880 p. 41）および真空低温缶・天日塩田はこの有効温度範囲内に収まる。
  - **イオン強度 `I ≤ 12.0 mol/kg`・全重量モル濃度 `Σm ≤ 24.0 mol/kg`**：実測上、**MgCl2 等が高濃縮された最終にがり域（およそ 30–32° Bé 超、Usiglio 最終段相当）で `I > 12` となりハードエラーになる**（2.5節参照）。また、結晶水を持つ固相（石膏・芒硝・エプソマイト等）が大量に析出する組成では残液 `H2O` が急減し、`I` が急上昇またはニュートン反復が収束しないケースがある。

### 2.5 全6地域の鹹水・気候・蒸発曲線・第6地域の在庫実態（seed 8141）

`PlanetConfig::bundled()`（`seed = 8141`）生成時の各地域の環境データ（[planet.toml](../../data/planet/planet.toml)、[environment/world.rs](../../crates/chemifacta-environment/src/world.rs#L261-L270) に格納される気候 `annual_rain_mm` / `annual_evaporation_mm` / `mean_temperature_millikelvin`）および M6 の 9 固相による `brine::equilibrate` 蒸発試験結果を示す：

| 地域 | 平均気温 (°C ±振幅) | 降水 / 蒸発 / 純蒸発 (mm/yr) | 湖面積 (km²)・水深 | 原液組成 (g/kg H2O) | M3a 蒸発試験（年平均気温, 9固相）実測 |
|---|---:|---:|---:|---|---|
| **1 塩湖盆地** | 19.0 (±9) | 280 / 1250 / **970** | 3.62 / 0.31 m | `NaCl 52.63, MgCl2 17.84, CaCl2 8.92, Na2SO4 15.16`（計 94.55, 4.81 wt%） | 0%で既に石膏飽和(`6.48 g/kg`)。**~75%蒸発**で halite 開始、90%(`I=9.00`)で `NaCl 48.6 g`(`92.3%`回収・石膏混在比78%)、92%(`I=9.86`)で `55.2 g`、**94% で `I=14.25 > 12` エラー**（96%〜不収束） |
| **2 海岸港湾** | 14.0 (±7) | 700 / 1000 / **300** | 582.06 / 40.1 m | `NaCl 24.80, MgCl2 5.21, CaCl2 1.18, Na2SO4 4.16, KCl 0.79`（計 36.14, 2.39 wt%） | 70%で石膏開始→90%までに `1.62 g/kg`(全Caの約90%)沈殿。**~90.5%蒸発**で halite 開始、96%(`I=8.78`) `NaCl 19.3 g`(77.6%回収)、97%(`I=9.72`) `22.7 g`(91.7%回収)、**98% で `I=14.07 > 12` エラー** |
| **3 石炭鉄丘陵** | 12.0 (±9) | 420 / 1000 / **580** | 13.69 / 0.58 m | `NaCl 4.67, MgCl2 0.36, CaCl2 0.88, Na2SO4 1.02`（計 6.93, 0.46 wt%） | 80%で石膏開始、**~98.3%蒸発**で halite 開始(`I=6.53`)、99%で `2.54 g` (54.4%回収, `I=6.69`)。石炭 deposit→湖岸 `15.5 km` (`384 銀/t`) |
| **4 火山地帯** | 13.0 (±9) | 600 / 1000 / **400** | 35.19 / 1.58 m | `NaCl 0.349, MgCl2 0.358, CaCl2 0.042, Na2SO4 0.042`（計 0.79） | **MgCl2 > NaCl**。99.8%蒸発でやっと `0.074 g NaCl` (21.2%, `I=8.53`)、**99.9% で `I=14.87 > 12`**（石炭・石灰石なし） |
| **5 沖積平野** | 16.0 (±9) | 900 / 1000 / **100** | 3.62 / 2.81 m | `NaCl 0.040, MgCl2 0.005, CaCl2 0.014, Na2SO4 0.005`（計 0.065） | **99.9%蒸発**でも `I=1.27`・`NaCl` 未飽和（石炭・石灰石なし、非実用塩源） |
| **6 タル高原** | 11.0 (±9) | 120 / 1800 / **1680** | 0.88 / 0.06 m (`5.48e7 kg H2O`) | `NaCl 7864, Na2SO4 2236, MgCl2 1388, CaCl2 385`（**計 11,873 g/kg H2O**；seed `0x4348454d` では `6,971 g/kg H2O`） | **直接平衡は全温度でニュートン不収束エラー**。加水テストで `1/12` 水準 (`I=9.24`) に `halite + gypsum + mirabilite`、`1/8` (`I=10.67`) でさらに **`epsomite`** 析出・液 `NaCl` 残量減、**`1/5` 以上ですでに不収束** |

> **第6地域（タル高原）の構造的診断**：`world::generation::basin_lake` が一定の塩在庫（`6.50×10^8 kg`）を極浅水（`5.48×10^7 kg`）に `Phase::Aqueous` のみで押し込めているため、物理的には **約95%以上が固体塩床（halite + 芒硝 mirabilite/thenardite + 石膏 + 苦汁塩層）として湖底にあり、その上を飽和〜高Mg苦汁鹹水が僅か数 cm 覆う乾湖プラヤ** になっている。このまま全量を Pitzer 単相溶液として平衡化する設計は成立しない。

---

## 3. モデル案の比較

共通設計原則として、**「研究済みフラグで純度や燃料効率を解放しない」「LAB・PILOT・工場で同一の化学・分離式を連続運転する」「地域1〜6で特別ルールを設けない」** を全案で守る。

### 案A：最小核 — M3a 直結・地域鹹水仕様への M7 工程拡張（独立工場なし／調達置換）

- **概要**：既存の `RegionalIndustry::procure`（`0.25 銀/kg` 純 NaCl 近似と第6地域未精製鹹水近似）を廃止し、M7 `salt.rs` の 2 段工程（前濃縮→石膏分離→晶析→分離→洗浄→乾燥）を `BrineOptions` 9 固相＋気候蒸発 `E_net`（または直火加熱）で解く共通モデルへ置き換える。製塩は依然「ソーダ工場調達／サイト別評価の裏側で計算される単位操作」に留め、独立工場 `Factory` 型としては建てない。
- **主な式**：
  - 天日蒸発必要面積：$A_{\mathrm{solar}} = \dot{m}_{\mathrm{H_2O,evap,solar}} / (\rho_w \cdot \dot{e}_{\mathrm{net}})$、$\dot{e}_{\mathrm{net}} = \max(E - P, 0) / 365\ [\mathrm{m/日}]$（[簡略化・暫定]）。
  - 平釜加熱負荷：$Q_{\mathrm{pan}} = \left(\dot{m}_{\mathrm{feed}} c_p (T_{\mathrm{op}} - T_{\mathrm{in}}) + \dot{m}_{\mathrm{H_2O,evap,pan}} \Delta H_{\mathrm{vap}}\right) / \eta_{\mathrm{pan}}$（$T_{\mathrm{op}} \le 373.15\ \mathrm{K}$：並塩域 `344–350 K` を含む M3a 有効範囲内）。
  - 結晶品質：石膏・芒硝・結晶母液保持率 $\alpha$・向流洗浄置換効率と、Pitzer イオン強度上限 $I_{\mathrm{liquor}} \le I_{\mathrm{cut}} \le 11.5\text{–}12.0$ でカットされたパージ（にがり）分配から実在成分として決まる。
- **利点**：差分が小さく M7・M3a の資産を即座に活かせる。**欠点**：① プレイヤーが製塩所を独立建設して副業販売・他地域輸出・特別発注納品へ直結しにくい、② ルブラン／アンモニア法が「どの塩グレードを買うか・自製するか」の産業配置（港に塩田、内陸に乾燥塩輸送、炭鉱近くに溶解ソーダ等）を自由に組めない。

### 案B（推奨）：気候連動「天日＋平釜連続パラメータ」独立製塩所（`LeadChamber` 型 `FactoryDesign::Saltworks`）＋両ソーダ法への実在塩供給

`CH1b` の鉛室法硫酸工場（`FactoryDesign::LeadChamber` → `FactoryProduct::SulfuricAcid` → `procure_own_acid`）と同型の設計を採り、製塩を独立の化学工場種別 `Saltworks` として地域・惑星経済へ統合する。

1. **同一モデルと連続操作変数（LAB / PILOT / 工場共通）**：
   - 全ての規模で単一の工程グラフ `SaltSettings`（M7 拡張）を共有する（`Scale::Lab / Pilot / Industry` の寸法・流量・滞留・熱交換面積のみスケール）。
   - **プレイヤー／研究者が調整する物理変数**（解放フラグなし）：
     - `intake_mode`：**湖水採取（Brine）** か **固相塩殻採取（Evaporite Crust, 第6地域等で自然に有効）** か（あるいは地域に固有ではない一般の「溶存＋底泥/結晶層」採取規定として統一）。
     - `solar_preconc_water_frac` / `solar_cryst_water_frac`（気候 `E_net` を駆動力とし**石炭ゼロ**・**池面積 $A_{\mathrm{pond}}$ に応じた建設/粘土床維持費・ポンプ揚水動力**を払う天日比率 `0..1`）、および `pan_evap_water_frac` + `pan_temperature_k`（$\le 373.15\ \mathrm{K}$、並塩 `348 K` と沸騰近傍 `372 K` の選択で石膏溶解度・熱負荷が変化）。これにより**「純天日塩田 (R1/R2/R6)」⇔「天日/枝条架前濃縮＋石炭平釜仕上げ (R3 等)」⇔「全平釜 (実験/小規模)」**が連続空間で現れる。
     - `gypsum_purge_cut`（石膏沈殿池を分ける前濃縮点：例 75–90% 蒸発点）、`bittern_purge_fraction`（$I \le 11.5$ の範囲での濃縮限界＝史実 28–32° Bé カットに相当）、`retained_liquid_fraction α`（自然滴下 `0.10` vs 遠心脱水 `0.02–0.04`）、`wash_water_ratio`（純鹹水/清水による `MgCl2` 洗浄：F1900 p. 99 相当）、`dryer_temperature_k`（自然風乾 vs 加熱乾燥）。
2. **第6地域（タル高原）の実体対応**：
   - `Environment` / `Region` 生成側の在庫表現（または `Region` 境界の取水アダプタ）を拡張し、第6地域のように溶解限界を超える湖盆は **「飽和平衡母液（$I \approx 10\text{–}11$）＋湖底固相蒸発岩（halite + mirabilite/thenardite + gypsum + epsomite の平衡分配値）」** として保持する（生成時の塩元素総量は不変・完全保存）。
   - これにより第6地域では：① 塩殻採取なら膨大な蒸発水や面積なしに粗塩を採取でき（ただし `Na2SO4/MgCl2` 混入が高いので洗浄・再結晶の研究価値が高い）、② 液体鹹水のみを取る場合は高 Mg/SO4 飽和にがりになるため、**魔法の「0.0394 銀/kg の純 NaCl 鹹水」が消滅する**。
3. **下流ソーダ法と経済・特別発注との接続**：
   - **ルブラン法**（`soda.rs`）：塩ケーキ炉へ `H2O(l)→H2O(g)`、`MgCl2/CaCl2 + H2SO4 → MgSO4/CaSO4 + 2HCl`、黒灰炉／抽出残渣フィルタ `PhaseSplit`（または `CaSO4/MgO` 固相捕集）を追加。**塩中の不純物・水分がそのまま硫酸過剰消費・HCl低下・黒灰負荷・ソーダ純度低下として自動計算される**。
   - **アンモニア法**（`soda.rs`）：従来の `raw-brine-intake` に加え、オプションの **`solid-salt-dissolve`（`Material::Salt` + 現地河川 `Water` → 飽和前 `~260–290 g/L` 鹹水）** を設ける（同一 `BrinePurificationDesign` を通す）。これにより、**Mg リッチな塩湖生鹹水（R1）をそのまま石灰・ソーダで化学精製するか、一度太陽晶析＋洗浄して MgCl2 をにがりへ捨てた高純度塩（95–98%）を溶かして使うか**を立地・研究判断できる。
   - **工場・市場・特需・他地域交易**：`FactoryDesign::Saltworks` の製品（結晶組成入りの固体 `Stock`）は倉庫に入り、`NaCl` 都市市場・特別発注（品位制約つき食塩/工業塩）・他地域移出 `depot`・自社ソーダ工場 `procure_own_salt` のすべてにそのまま流れる。

### 案C：案B ＋ 高イオン強度 Pitzer 拡張（にがり回収・冬期晶析）＋ 岩塩鉱床

- **拡張内容**：
  1. `data/brine-equilibria.toml` へ `data/pitzer.dat` の `bischofite`, `hexahydrite`, `kieserite`, `bloedite`, `glauberite`, `polyhalite`, `kainite`, `schoenite` を追加し、HMW データの有効範囲精査の上でイオン強度上限・温度多項式（沸点 `~382 K` まで含め根拠確認可能な場合のみ）を検証拡張する。
  2. 季節振幅 `seasonal_temperature_amplitude_millikelvin`（`±7–9 K`）と日次蒸発/降水を連結し、**夏期蒸発→冬期冷却（`T < 12°C`）によるにがりからの芒硝 `Na2SO4·10H2O` 回収（Balard 法）→ ルブラン黒灰炉等への直接投入**やカリ・マグネシウム副産物利用を解く。
  3. 世界生成に `Mineral::Halite`（地下岩塩鉱床／採掘および注入溶解井）を追加する。
- **評価**：化学・歴史の奥行きは最大だが、M3a データ検証面と地域環境・季節動的在庫の検証負荷が大きく、`PERF1`・`W4` への影響も広がるため、**案B の定常採塩所＋分別晶析を確立した後の次段（SALT1c/d）** とする方が安全かつ最小検証核の原則（AGENTS.md §0 / [salt1-salt-works.md](../design/salt1-salt-works.md)）に合う。

### 3.1 案 A / B / C 比較サマリ

| 観点 | 案A（工程置換のみ） | 案B（推奨：独立製塩所＋ソーダ接続） | 案C（案B＋高I/にがり/季節/岩塩） |
|---|---|---|---|
| **LAB / PILOT / 工場の統一性** | ○ 同一平衡・分離式 | ◎ 同一工程＋実験/試作/量産の操作変数一致 | ◎ 同じ |
| **独立事業・市場・特需・地域間取引** | × 調達裏計算のみ | ◎ 塩販売・他地域輸出・自社供給が完結 | ◎ 副産物塩も商品化可能 |
| **第6地域の整合性** | △ 飽和擬似鹹水に制限 | ◎ 固液平衡在庫＋採取形態選択 | ◎ ＋にがり/芒硝分離まで厳密化 |
| **データ追加・M3a 有効範囲** | 既存 M3a（9固相・`I≤12`, `T≤373K`） | 既存 9固相（`I_cut≤11.5`）＋必要なら `glauberite/bloedite` 吟味 | `pitzer.dat` 8相追加・`I>12` と高温域の別途妥当性検証が必須 |
| **推奨段階** | 案B 内の先行パッチ相当 | **SALT1b（コア平衡・製塩所・ソーダ置換）＋ SALT1c（地域間/UI整備）** | **SALT1d（にがり・季節・岩塩拡張）** |

---

### 3.2 定量試算：地域ごとの採塩コスト・面積・燃料・純度とソーダ原価への影響

以下は 1.3–1.4 節の史料物理係数および 2.5 節・`probe` のコード計測値からの **[推算 D]** である（既存の固定価格パラメータのみ使用：`coal = 0.08/kg@鉱山 + 地域運賃` または `costs.toml` 相当 `0.22/kg@基準炭`, LHV `25.8 MJ/kg`, 釜効率 `η_pan = 0.70`、蒸発潜熱 `2.442 MJ/kg`、`brine_salt_per_kg` 旧価格計算は含まず純粋な水・熱・面積・化学量論を評価。**土地賃料・新規池建設単価は未確定のため [暫定] として燃料/面積を分離提示**）。

#### (1) 塩 `1 t NaCl` 採取あたりの地域別比較（案B 物理境界）

| 地域 | 採取法想定 | 所要蒸発水 `(t/t NaCl)` | 純天日所要面積 `(m² / (t/年))` [eff=1.0 / 0.7] | 全量平釜石炭 `(t炭/t)` | ハイブリッド/仕上げ石炭 `(t炭/t)` | 燃料費試算 `(銀/kg NaCl)`（`0.22+炭運賃`） | 期待 NaCl 純度目安（乾燥基準） |
|---|---|---:|---:|---:|---:|---:|---|
| **1 塩湖盆地** (`970 mm/yr`) | 天日塩田（石膏池+結晶池+洗浄） / ハイブリッド | 18.53 (90%濃縮時) | 19.1 / **27.3** (`366–524 t/ha/年`) | 2.51 | 0–0.43 | **0.00（天日）/ 0.31（仕上釜）/ 1.83（全釜）** | 未洗~89–93% → **分離+洗~97–98%** |
| **2 海岸港湾** (`300 mm/yr`) | 天日塩田 / 天日+釜（R2 は湿潤で面積大） | 42.67 (97%濃縮時) | 142 / **203** (`49–70 t/ha/年`) | 5.77 | 0–0.43 | **0.00（天日）/ 0.28（仕上釜）/ 3.76（全釜）** | 石膏前置で~94–97%、洗後 **~97–98%** |
| **3 石炭鉄丘陵** (`580 mm/yr`) | 枝条架・天日前濃縮＋**地元炭平釜** | ~240 (99.4%推定) | 414 / **591** (`17–24 t/ha/年`) | 32.5 | 0.43 | **0.26（仕上釜; 炭運賃 384/t）/ 19.6（全釜非現実）** | `CaSO4` 主体・`Mg` 低く **~96–98%** |
| **4 火山地帯** (`400 mm/yr`) | 非経済的（`MgCl2 > NaCl`） | ~2,860 | ~7,150+ | ~387 | — | 採塩不適（Mg資源用途別） | 共晶・MgCl2 過多 |
| **5 沖積平野** (`100 mm/yr`) | 実質不可（淡水平野） | ~25,000 | ~250,000 | — | — | 輸入必須（海路港湾 `region 2→5`） | — |
| **6 タル高原** (`1680 mm/yr`) | **湖底蒸発岩塩殻採取＋洗浄/再結晶** | 0〜数t（洗浄再晶分） | 極小（乾燥床） | ~0 | 0〜0.2 | **精製水/輸送依存**（石炭鉱山なし） | 原殻は `Na2SO4/Mg` 多 → **洗浄で96%+** |

> 歴史的参照との整合性（調整なしの物理帰結）：R2 海岸天日の `49–70 t/ha/年`（`300 mm/yr` 気候）は、より乾燥した南仏 Giraud の総面積あたり 1等塩 `~31 t/ha/年`（全グレード合算数 10 t/ha/年規模）と同一桁にあり、R3 希薄源泉で全量沸騰させると 32 t炭/t で破綻する事実も独 Salinen が枝条架または岩塩溶解を必須とした歴史（F1900 p. 545–579）と一致する。

#### (2) ルブラン法・アンモニア法 `1 t Na2CO3` あたり原価・立地順位への影響見込み（seed 8141, `probe2` 実測起点）

`probe2` で現行コードから直接得た `1 t Na2CO3` 原価構造（パイロット基準・自己硫酸工場付き `Leblanc(onsite-acid)` と `Solvay(PROC5b)`）を土台に見込みを整理する：

- **現行ベースライン（`salt1a_probe` 実測）**：
  - **R1**：`Leblanc(onsite) @city = 4,451 銀/t`（内 `raw:salt = 311` + `tx:Salt = 527`）、`@shore = 5,474 銀/t`（`raw:salt = 311 + tx:Salt = 25`）。対する `Solvay(PROC5b raw) @shore = 10,058 銀/t`（`cap = 367 kg/日`、高 Mg で内部ソーダ `1,009 kg/t`・石灰/NH3 補給費膨大）、`@city = 13,022 銀/t`（内 `tx:Brine = 6,348 銀/t`）。
  - **R2**：`Solvay(PROC5b raw) @city = 12,955`、`@shore = 13,523 銀/t`（`cap = 535 kg/日`、内部ソーダ `478 kg/t`）。
  - **R3**：`Solvay(PROC5b raw) @city = 7,369 銀/t`（`cap = 613 kg/日`）。
- **SALT1（案B）導入による定量的変化の見込み [推算 D]**：
  1. **アンモニア法における「天日精製塩＋オンサイト溶解」の破壊的効果（`probe2` 実測）**：  
     F1900 p. 595 の Giraud 1等天日塩（`NaCl 97.1%, CaSO4 1.115%, MgCl2 0.100%, MgSO4 0.221%`）を溶かして飽和鹹水化すると、アンモニア法の必要設備能力は **R1 で `367 → 946 kg/日`（2.58 倍、純基線 964 の 98%）**、**R2 で `535 → 946 kg/日`（1.77 倍）** へ回復し、内部ソーダ循環消費は `1,009 → 18.8 kg/t`（98% 減）、石灰は `477 → 3.4 kg/t` へ激減する。`probe2` の都市工場試算では、天日塩（`~1,480 kg/t`）を固体貨物として岸→都市（R1 423 銀/t）で運べば、都市輸送費だけで `tx:Brine = 6,348` → **`tx:Salt ≈ 626 銀/t`**（**-5,722 銀/t**）、精製材料費も `-3,000〜-4,000 銀/t` 以上減少し、R1/R2 都市でのアンモニア法コストは概算 **~3,500–4,200 銀/t 級** へ低下して `Leblanc(onsite) @city (4,451)` と真っ向から逆転・競争可能になる！  
     （※R2 は海岸天日面積が R1 の約 7.4 倍と広く高価なため、**「R1 で天日塩田を営んで都市/R3/R5 へ移出する」** か **「R2 で大きな沿岸天日塩田を設営するか」** という立地差別化が自然に生まれる。）
  2. **ルブラン法の現実化**：  
     従来の一律 `raw:salt = 311 銀/t`（`0.25/kg`）が、R1 天日塩田なら操業燃料 0 ながら池資本費・洗浄水・労務を払い（例えば歴史的安価帯 `~0.10–0.20 銀/kg` なら `-60〜-190 銀/t Na2CO3`）、逆に R3 で高価な地元煮詰塩や石炭仕上げ塩を使えば `~0.30–0.60 銀/kg` へ上昇、R5 では海路輸入が必須になる。さらに洗浄不十分な塩（`CaSO4 1.5–3%, MgCl2 0.5–1%`）を投入すれば硫酸・石灰石増と製品純度低下が直接ペナルティになる。
  3. **第6地域（タル高原）の適正化**：  
     `brine_salt_per_kg = 0.0394` の無精製アンモニア法天国（`2,362 銀/t` 材料費・`964 kg/日` 仮説値）が消滅し、乾燥高原特有の「固相塩殻採取＋不純物（硫酸塩/Mg）分離＋水不足・遠距離燃料」という正しい困難と強みへ切り替わる。

---

### 3.3 旧保存・fixture への影響

**SALT1a（本文書の作成・コミット）では既存のコード・保存・fixture は一切変更しない。** SALT1b 実装時には以下へ影響する（`rg` 確認済み）：

1. **`RegionalIndustry` 保存形式（version 3 維持）**：[regional.rs:4900-5004](../../crates/chemifacta-economy/src/regional.rs#L4900-L5004) と同じく `version == 3` を保ち、新規フィールド（例：`FactoryDesign::Saltworks`, `Factory.saltworks`, あるいはソーダ工場の `salt_dissolution` 条件）に `#[serde(default, skip_serializing_if = "Option::is_none")]` を付与し、`validate()` (`4766–4876`) が既存の未移行保存を落とさないよう明示的移行ルール（旧調達中の塩荷・契約価格を遡及書き換えしない）を設ける。
2. **影響を受ける既存データ・テスト・例**：
   - 経済単価：[data/industry/costs.toml](../../data/industry/costs.toml)（`salt_per_kg`, `brine_salt_per_kg` の位置づけ見直し；完全廃止か「外部小規模市場参考値」へ退避かを決定）、[data/process/feed.toml](../../data/process/feed.toml)（M7 の固定原料から地域取水/汎用 `BrineInput` へ接続）。
   - テスト・例・fixture：[crates/chemifacta-economy/tests/support/pilot.rs](../../crates/chemifacta-economy/tests/support/pilot.rs)、[crates/chemifacta-process/tests/all/process.rs](../../crates/chemifacta-process/tests/all/process.rs)（`SaltSettings` 9件）、[crates/chemifacta-environment/tests/all/environment.rs:657](../../crates/chemifacta-environment/tests/all/environment.rs#L657)、[crates/chemifacta-economy/tests/all/t1b1.rs](../../crates/chemifacta-economy/tests/all/t1b1.rs)、[t1c.rs](../../crates/chemifacta-economy/tests/all/t1c.rs)、[bal5_play.rs](../../crates/chemifacta-planet/examples/bal5_play.rs)、[proc5b1-inputs.csv](proc5b1-inputs.csv)、[w4_fixture](../../crates/chemifacta-planet/examples/w4_fixture.rs)（pre-W4 保存契約は `PROC5a` と同様に検証対象の更新ルール合意が必要）、Godot UI（`industry_session.rs`, `process_session.rs`, `mines.rs`, `regional_view.rs`）。

---

### 3.4 段階の分け方

1. **SALT1b（最小の検証可能な物理・経済核）**：
   - 第6地域を含む湖水の固液平衡分割（Pitzer 収束保証）、M7 `salt.rs` の 9 固相有効化・気候 `E_net` 連動・天日/平釜連続熱収支・`I_cut ≤ 11.5` にがり制限。
   - `soda.rs` ルブラン法の塩不純物・水分・`CaSO4` 捕集対応、およびアンモニア法の固体 `Material::Salt` 溶解経路追加。
   - `RegionalIndustry` における「`0.25/0.0394` 完全分離調達」の廃止と実在製塩モデル（決定4.1次第で独立 `FactoryDesign::Saltworks` または統合型）への置換、保存則・境界・再現性テスト追加、`bal5_play` / `proc5` 指標の再計測。
2. **SALT1c（産業循環・取引・UI 整備）**：
   - 独立製塩所建設 UI・研究ノート比較グラフ（濃度カット・洗水・天日/平釜比の比較）、都市食塩市場・特別発注（品位判定）・他地域輸出 `depot` との完全統合。
3. **SALT1d（拡張相・副産物・岩塩）**：
   - 案C の `pitzer.dat` 追加相（`bloedite / glauberite / bischofite / hexahydrite`）・季節変動・にがりからの冬期芒硝/KCl 回収・`Mineral::Halite` 採掘の検討。

---

## 4. 実装前にコーディネーターへ決定を求める事項

SALT1b の設計を確定するため、以下の 5 点について決定をお願いします。

1. **モデル案と塩の調達形（案A vs 案B、および `SALT1b` の範囲）**：  
   - **提案**：**案B（`FactoryDesign::Saltworks` による独立製塩所＋`procure_own_salt`）を標準到達点とし、SALT1b に「独立製塩所」まで含める**か、それとも **SALT1b ではまず案A（`RegionalIndustry` の `Material::Salt` 調達を気候・Pitzer 製塩モデルで実計算し、独立建設を SALT1c へ分ける）** か。また、未建設時の「既存の地域塩田/塩業者からの購入」を残す場合、その供給価を地域ごとの実在製塩コストから出す方針でよいか。
2. **天日蒸発の湿度・水分活性 `a_w` の扱い（`planet.toml` データ範囲）**：  
   - 現行 [planet.toml](../../data/planet/planet.toml) には相対湿度 `RH` フィールドがなく `annual_precipitation_mm` と `annual_evaporation_mm` のみがある。SALT1b の天日蒸発速度 $\dot{e}_{\mathrm{net}}$ は、① 現行気候の $(E - P)$ をそのまま使い（`[簡略化・暫定]`）、濃厚鹹水（$a_w \approx 0.70\text{–}0.75$）での低下を未モデルとして明記するか、② `climate` に推算 `RH`（または $P/E$ 係数）を入れて濃液の蒸発低下・限界を効かせるか。
3. **第6地域（タル高原）の在庫表現と Pitzer 相・`I > 12` 上限の扱い**：  
   - ① 世界生成／`Environment` の第6地域湖を**「固相蒸発岩（halite・mirabilite・gypsum）＋飽和母液」**へ分割（元素量不変）する案でよいか。  
   - ② 晶析時の Pitzer 上限は既存 M3a の **`I ≤ 11.5–12.0`、`T ≤ 373.15 K`（並塩 71–77°C や減圧・低温蒸発域）を厳守し、超過時はエラー／にがりパージ境界として扱う（推奨）** か、あるいは `data/pitzer.dat` の `bloedite / glauberite` 追加や `I > 12`・`382 K` 拡張も SALT1b へ含めるか。
4. **天日塩田の面積制約・地代／建設費の表現**：  
   - `PROC5b`（[PROC5b.md 13.1](PROC5b.md)）と同様、新設の地価係数は勝手に増やさず、所要面積（$A_{\mathrm{pond}}$）を算出・表示しつつ**池体建設費（粘土堤防・区画整備面積あたり既定原価）と維持費・揚水作業員**で表すか、地形の平坦セル上限も課すか。
5. **アンモニア法の原料選択とルブラン法の不純物処理**：  
   - アンモニア法で **`Material::Brine`（生鹹水精製）と `Material::Salt`（精製・洗浄塩を現地水で溶解）の双方**を同一工程の入力選択肢として解放してよいか。またルブラン法の塩中 `CaSO4` は初期実装で「未反応不活性残渣として黒灰分離機で除去（収率・純度・硫酸/石炭効率へのペナルティ）」から始めるか、黒灰炉還元 `CaSO4 + 2C → CaS + 2CO2` まで同時に組むか。

### 4.1 コーディネーター決定（2026-11-17・SALT1b 確定仕様）

Orca 経由の質問（`msg_0830da0afb23`）に対し、コーディネーターより以下の方針決定を受領した（本記録の追記後、`SALT1b` の実装指示待ちへ進む）。

1. **モデル案と段階範囲（案B 採用）**：
   - **案B** を採用し、`SALT1b` に独立製塩所（`FactoryDesign::Saltworks`、製品は倉庫へ入り `procure_own_salt` で自社ソーダ工場へ供給可能）を含める。
   - 建設画面・研究ノートの比較・都市市場および特別発注との接続は **`SALT1c`**、**案C**（高イオン強度相の追加・季節気候変動・岩塩鉱床）は **`SALT1d` 以降** に送る。
   - **製塩所未建設時の既定供給（在来の塩）**：都市の商人が売る「在来の塩」（世界観上の既存在来職人による製塩）を、**その地域の鹹水に在来の操作条件（洗いなし・自然滴下等の `[暫定]` 表で規定する条件）で共通の製塩モデルを当てて決まる実在の不純な塩**として算出・供給する。価格は現行 `salt_per_kg = 0.25 銀/kg`（BAL6 史料値）を **`[暫定]`** として維持し、運賃は既存規則を適用する。塩が採れない地域（第 4・第 5 地域）へは既存の地域間商人規則（経路運賃）で移入する。
   - **廃止事項**：「不純物のない塩（完全分離）」および「`0.0394 銀/kg` の鹹水の塩」近似は廃止する。
2. **天日蒸発速度（湿度新設なし・活量補正）**：
   - `planet.toml` に相対湿度データを新設せず、気候値 $E$（`annual_evaporation_mm`）・$P$（`annual_precipitation_mm`）と Pitzer 平衡からの水活量 $a_w$ を用い、一次の蒸気圧低下補正として $e = \max(a_w \cdot E - P,\ 0)$ を採用する（**`[簡略化・暫定]`** と明記）。
   - ※補足検算：`a_w = 0.90` 未満となる第 5 地域（`E=1000, P=900`）は `e = 0` となって天日採取不能が自然に再現され、第 2 地域（`E=1000, P=700`）も `a_w = 0.72` で `20 mm/年`、`a_w ≤ 0.70` で `0` となるため、前濃縮＋平釜仕上げの意義が自然に強まる（第 1 地域 `a_w=0.72` は `620 mm/年`、第 6 地域は `1,176 mm/年`）。
3. **第 6 地域と Pitzer 有効範囲**：
   - 第 6 地域（タル高原）の湖水は、生成／`Environment` の境界で元素総量保存のまま **「飽和の母液＋固相の蒸発岩」** へ分割する。
   - 晶析計算の Pitzer 上限は既存の **`I ≤ 12.0 mol/kg`、`T ≤ 373.15 K`** を厳守し、超過域をにがりパージの境界とする。新固相の追加や高温・高イオン強度拡張は `SALT1b` に含めない。
4. **塩田面積の費用と土地扱い**：
   - 土地購入費は新設せず、所要面積 $A_{\mathrm{pond}}$ を記録・表示し、**池面積あたりの建設費・床維持費・揚水人員** を課す（係数は `[暫定]` として出典／推算表を明記し、実装途中に Orca 経由の質問で確認する）。平坦セル数による物理上限は `SALT1b` では課さず、`SALT1c` で地図画面と合わせて検討する。
5. **アンモニア法・ルブラン法への接続と残課題**：
   - **アンモニア法**：固体 `Material::Salt` を現地水で溶かして既存の同一 `BrinePurificationDesign` へ通す経路を `SALT1b` で追加する。
   - **ルブラン法**：塩中の `MgCl2`・`CaCl2` と硫酸の反応および付着水分 `H2O(l)→H2O(g)` 気化を `SALT1b` で組み込む。`CaSO4` は初期実装では黒灰分離機の不活性固相除去（硫酸消費・純度低下のみ）に留め **`[簡略化]`** と明記する。**残る課題**：黒灰炉での `CaSO4 + 2C → CaS + 2CO2` 還元は `SALT1b` の実装範囲外（今後の課題）として分離管理する。

---

## 5. 検証と再現（本調査で実施した作業と結果）

- **実施・確認済み**：設計・背景文書（`AGENTS.md`, `salt1-salt-works.md`, `proc5-brine-purification.md`, `m6-salt-lake.md`, `BAL6-sources.md`, `PROC5a.md`, `PROC5b.md`, `M7.md`, `TESTING.md`）精読、Internet Archive 一次文献の OCR 取得および主要表・記述（F1900 13 頁・L2-1880 5 頁・L2-1894 4 頁・L3-1880 3 頁・S1906 5 頁・P1851 1 頁・C1915 2 頁）の**頁画像目視確認（A）**、全リポジトリの旧塩近似箇所の網羅 `rg`、既存 `region_stats_w1_2`・`proc5_brine`・`bal5_play prices` の RAM (`/dev/shm/salt1-target`) 実行、独自診断プローブ `salt1a_probe` / `probe2` による全6地域気候/組成/運賃・Pitzer 蒸発曲線・第6地域希釈収束限界・M7 熱比・`Solvay(Giraud 1等再溶解塩)` 効果の実測、および Python 検算。
- **未実行（SALT1a 仕様により対象外）**：本体コード/TOML/fixture の編集、`tools/test-rust.sh`・`clippy`・`fmt`・Godot テスト・`main` マージ・`push`。`cargo test --workspace`・`cargo clean` は未使用。
