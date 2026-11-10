# CH1a 硫酸（焙焼・鉛室法）のデータ出典・分類・利用条件

取得・確認日：**2026-11-10**。対象ファイルは [`data/ch1a-thermo.toml`](ch1a-thermo.toml)（熱化学の追加種）と [`data/ch1a-sulfuric.toml`](ch1a-sulfuric.toml)（速度・水溶液定数・硫酸の溶解熱・推算値・史料の比較値）。既存の `data/thermo.toml`・`data/m12a-thermo.toml`・`data/equilibrium.toml` は**変更していない**。数値を記憶から書いたものはない。取得物の原本は作業領域に置き、URL・ハッシュ・行番号・頁で追跡できるようにした（リポジトリへは数値の抜き書きだけを収録）。

分類の記号：**[実測/評価]** 評価済みの文献・データベース値、**[暫定評価]** 評価者自身が tentative とした値、**[推算]** CHEMIFACTA が出典のある入力から導いた推算（方法を明記）、**[簡略化]** モデル上の簡略化、**[史料]** 比較専用の歴史資料の値（モデルの入力にしない）。

## 1. 熱化学（`ch1a-thermo.toml`）

M12a と同じ流儀：298.15 K・1 bar の基準 H/S/Cp は **訂正版 NBS 表**（Wagman et al. 1982 + 1989 erratum, DOI [10.18434/M32124](https://doi.org/10.18434/M32124)、CSV の `csv.reader` 1始まりレコード番号）、温度関数は **NIST Chemistry WebBook の Shomate 係数**（Chase 1998, NIST-JANAF 4th ed.）を原単位のまま転記。`source_s_ref` は公表多項式の 298.15 K での値。WebBook/JANAF の Hf が NBS と違う種（HNO3(g)、FeS2）は、M12a と同じく形だけを使い NBS の基準へ合わせた。読み込みは `HighTemperatureDatabase::sulfuric_acid()`（既存 builtin に**追加だけ**する `extended`）。builtin の種数・値は変わらない（テストで確認）。

| ID | 分類 | 298.15 K Hf / S / Cp | 温度関数 | 出典 |
|---|---|---|---|---|
| `S(rhombic)` | 実測/評価 | 0 / 31.80 / 22.64 | Shomate 斜方晶 298–388.36 K | NBS rec. 507；[WebBook C7704349](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7704349&Units=SI&Mask=3) |
| `SO3(g)` | 実測/評価 | −395720 / 256.76 / 50.67 | Shomate 298–1200, 1200–6000 K | NBS rec. 572；[WebBook C7446119](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7446119&Units=SI&Mask=3) |
| `NO(g)` | 実測/評価 | 90250 / 210.761 / 29.844 | Shomate 298–1200, 1200–6000 K | NBS rec. 840；[WebBook C10102439](https://webbook.nist.gov/cgi/cbook.cgi?ID=C10102439&Units=SI&Mask=3) |
| `NO2(g)` | 実測/評価 | 33180 / 240.06 / 37.20 | Shomate 298–1200, 1200–6000 K | NBS rec. 842；[WebBook C10102440](https://webbook.nist.gov/cgi/cbook.cgi?ID=C10102440&Units=SI&Mask=3) |
| `HNO3(g)` | 実測/評価 | −135060 / 266.38 / 53.35 | Shomate 298–1200, 1200–6000 K（JANAF Hf −134.306 kJ/mol と NBS の差は残す） | NBS rec. 893；[WebBook C7697372](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7697372&Units=SI&Mask=3) |
| `HNO3(l)` | 実測/評価 | −174100 / 155.60 / 109.87 | 基準のみ | NBS rec. 892 |
| `NaNO3(s)` | 実測/評価 | −467850 / 116.52 / 92.88 | 基準のみ（WebBook に Shomate なし） | NBS rec. 11272；[WebBook C7631994](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7631994&Units=SI&Mask=3) |
| `FeS2(pyrite)` | 実測/評価 | −178200 / 52.93 / 62.17 | Shomate 黄鉄鉱 298–1400 K（JANAF Hf −167.36 との差は残す） | NBS rec. 5912；[WebBook C1309360](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1309360&Units=SI&Mask=3) |
| `Fe2O3(hematite)` | 実測/評価 | −824200 / 87.40 / 103.85 | Shomate 298–950, 950–1050, 1050–2500 K | NBS rec. 5809；[WebBook C1317608](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1317608&Units=SI&Mask=3) |
| `SO2(aq)` | 実測/評価 | −322980 / 161.9 / 欠測 | 基準のみ | NBS rec. 549（ao） |
| `HSO3-(aq)` | 実測/評価 | −626220 / 139.7 / 欠測 | 基準のみ | NBS rec. 598 |
| `SO3--(aq)` | 実測/評価 | −635500 / −29.0 / 欠測 | 基準のみ | NBS rec. 573 |
| `NOHSO4(s)` | **推算** | −706689 / 116.3 / なし | 基準のみ（298.15 K 以外はエラー） | 下記 |
| `N2O(g)`（CH1a.1） | 実測/評価 | 82050 / 219.85 / 38.45 | Shomate 298–1400, 1400–6000 K | NBS rec. 847；[WebBook C10024972](https://webbook.nist.gov/cgi/cbook.cgi?ID=C10024972&Units=SI&Mask=1)（2026-11-10 取得、HTML SHA-256 `57ca5a2e6628fee53ca3bec00ba3d6b64699fc39e8807b6016de6c1a6752edf8`） |

**NOHSO4（ニトロシル硫酸）は確かめられた出典が見つからなかった**（NBS 表・JANAF 索引・WebBook に収録なし。NBS にあるのはニトロシル二硫酸 (NO)2S2O7(cr) の Hf = −1059 kJ/mol、rec. 1190 だけ）。推算方法：(NO)2S2O7 + H2O(l) → 2 NOHSO4 の反応熱を、H2S2O7(cr)（rec. 708、−1273.6）+ H2O(l) → 2 H2SO4(l)（rec. 620）の −68.548 kJ/mol と同じと仮定し、Hf = (−1059 − 285.83 − 68.548)/2 = −706.689 kJ/mol。S は NaHSO4(cr)（rec. 11186、113.0）に 3/2 R ln(M_NO/M_Na) を足した類推値で、CH1a のどの平衡にも使わない。TOML の行に `classification = "estimated"` を付け、`state()` も Estimated を返す。結晶とも、強い酸に溶けたものとも同じ値を使い、溶解熱は持たない [簡略化]。

BaSO3(s) は NBS に Hf（rec. 10056、−1179.5 kJ/mol）しかなく S・G が欠測のため、熱化学の種としては収録しない（沈殿の判定は溶解度積で行い、熱収支には含めない）。

## 2. 速度：NO の酸化（`[no_oxidation]`）

**[実測/評価]** IUPAC 評価：Atkinson, R., Baulch, D.L., Cox, R.A., Crowley, J.N., Hampson, R.F., Hynes, R.G., Jenkin, M.E., Rossi, M.J., Troe, J. (2004), *Evaluated kinetic and photochemical data for atmospheric chemistry: Volume I*, Atmos. Chem. Phys. 4, 1461–1738, DOI [10.5194/acp-4-1461-2004](https://doi.org/10.5194/acp-4-1461-2004)。データシート **I.A3.53（印刷 p. 1573）** と要約表の項目 53：

- 推奨値 k = 2.0×10⁻³⁸ cm⁶ molecule⁻² s⁻¹（298 K）、k = 3.3×10⁻³⁹ exp(530/T) cm⁶ molecule⁻² s⁻¹、**270–600 K**。信頼性 Δlog k = ±0.1（298 K）、Δ(E/R) = ±400 K。ΔH° = −114.1 kJ/mol。推奨は Baulch et al. (1973) の評価に基づく。
- 定義（同論文 3.2 節の規約）：−½ d[NO]/dt = −d[O2]/dt = ½ d[NO2]/dt = k[NO]²[O2]。したがって **NO2 の生成速度（＝鉛室での SO2 の消費速度）は 2k[NO]²[O2]**（設計書と一致）。
- 単位換算：k(m⁶ mol⁻² s⁻¹) = k(cm⁶ molecule⁻² s⁻¹) × N_A² × 10⁻¹²、N_A は 2019 SI の定義値。298.15 K で 7.08×10⁻³ m⁶ mol⁻² s⁻¹。
- 適用範囲外（270 K 未満・600 K 超）はエラー。外挿しない。
- 取得物：PDF 1,005,718 bytes、SHA-256 `599924f67a87e9ac95f1f2459b94d796e5fac8b71a67c4ecf6bd806d2058e104`（`https://acp.copernicus.org/articles/4/1461/2004/acp-4-1461-2004.pdf`）。PDF の圧縮ストリームを自作の抽出器で読み、データシートと 3.2 節の本文を確認した。
- **利用条件：記事は CC BY-NC-SA 2.5**（ACP の記事ページ、landing HTML SHA-256 `de054afa4402ace5156f0ae8b60ae192bf203de89efe800ed85b910dadc1bcd5`）。数値パラメータ 2 つを出典つきで使い、本文・表は収録しない。事実としての数値の利用だが、NC ライセンスの文献に依拠する点の商用上の確認は**未解決**として残す。Tsukahara ら (1999) は今回取得していない。

## 3. 水溶液定数（`[aqueous]`）

**[実測/評価]** USGS PHREEQC データベース（M2 と同じ固定 commit）`llnl.dat`：`https://github.com/usgs-coupled-subtrees/phreeqc3-database/blob/a7414b402658942ec706e8f751ac0878229add67/llnl.dat`、702,804 bytes、SHA-256 `1324b807f0f864806fc42df308f6ca7c5e8ce2ed8060d76351452f76beeb819b`。LLNL の thermo.com.V8.R6.230 を PHREEQC 形式にしたもの（ファイル冒頭の注記）。各式の `-Range: 0-300`（℃）は原典の注記で、ソフトウェア上は 273.15–373.15 K に制限。

| ID | 反応 | log_k(25 ℃) | analytic（A1…A5） | 行 |
|---|---|---:|---|---|
| `sulfite_protonation` | SO3²⁻ + H⁺ = HSO3⁻ | 7.2054 | 55.899, 0.033623, −501.2, −23.04, −7.8373 | 4591–4597 |
| `sulfur_dioxide_from_sulfite` | SO3²⁻ + 2H⁺ = SO2(aq) + H2O | 9.0656 | 94.048, 0.062127, −1107.2, −40.31, −17.305 | 7450–7456 |
| `sulfur_dioxide_henry` | SO2(g) = SO2(aq)（mol/(kg·atm)） | 0.17 | −20.205, 0.0028861, 1486.2, 5.2958, 127210 | 18453–18459 |

M3a と同じく PHREEQC の規約で analytic 式を 298.15 K でも優先する（pKa1 = 1.881、pKa2 = 7.232、K_H = 1.50 mol/(kg·atm)。明示 log_k からは 1.860 / 7.205 / 1.48）。HSO4⁻ の解離・Kw・BaSO4 の溶解度積は既存の M2 `equilibrium.toml`（phreeqc.dat / minteq.v4.dat）をそのまま使う。異なる評価の組み合わせであり、単一の整合した熱力学データセットではない。PHREEQC の利用者権利通知 [`PHREEQC-UserRightsNotice.txt`](PHREEQC-UserRightsNotice.txt) を引き継ぐ。

**[暫定評価] BaSO3 の溶解度積**：IUPAC-NIST Solubility Data Series **Vol. 26**, *Sulfites, Selenites and Tellurites*（M.R. Masson, H.D. Lutz, B. Engelen 編、Pergamon 1986）、Barium sulfite の critical evaluation（H.D. Lutz, 1983 年 8 月、**pp. 240–241**）。評価者の **TENTATIVE VALUES**：25 ℃ 付近の溶解度 約 5×10⁻⁵ mol/kg、活量基準の溶解度積 **5×10⁻¹⁰ mol² kg⁻²**（Marecek & Erdos 1970, Collect. Czech. Chem. Commun. 35, 1017 の 4.9×10⁻¹⁰（298.2 K）に基づく）。温度係数の報告が矛盾するため **298.15 K のみ**。PDF：`https://srdata.nist.gov/solubility/IUPAC/SDS-26/SDS-26.pdf`、14,556,199 bytes、SHA-256 `3a2ff5d59e3044c61001273571ccf8655b1341cbc4e200494d7af3c97727a95e`（スキャンの OCR テキストを読んだ）。販売業者のサイトにある 8×10⁻⁷ や pKsp 9.3 は出典をたどれないため**使っていない**。IUPAC/NIST の出版物の著作権は出版者・IUPAC にあり、数値 1 つを出典つきで引用する。

## 4. 硫酸–水の溶解熱（`[solution_enthalpy]`）

**[実測/評価]** 訂正版 NBS 表の “H2SO4 in n H2O” の系列（rec. 622–676、n = 1.0〜2,000,000）と H2SO4(l)（rec. 620、ΔfH = −813.989 kJ/mol）、無限希釈（rec. 677、−909.27 = H2SO4(ai)）。積分溶解熱 ΔH_soln(n) = ΔfH(H2SO4 in n H2O) − ΔfH(H2SO4, l) を J/mol に換算して収録（算術の変換だけ）。n = 1 で −27.802 kJ/mol、n = 3 で −48.923、∞ で −95.281。

- 表の点の間は n について線形補間。純酸（n = 0, 0）から n = 1 の間も線形 [簡略化：84.5% より濃い酸は粗い]。最後の点より薄い側は 1/n について無限希釈の値へ線形に近づける。
- 298.15 K のデータ。他の温度でも同じ値を使う（溶液の過剰熱容量を無視）[簡略化]。
- 工程（`ProcessModel::lead_chamber`）では、液体の H2SO4(l) と H2O(l) を含むすべての流れのエンタルピーにこの項が加わる。既存のモデル（`builtin`/`soda`）では加わらない。
- CSV：767,554 bytes、SHA-256 `cb8a8b8b94a287e6e8c82eed8bad2cf9b611d574d1cfd95c8528d318dfef4b44`（M12a と同一ファイル、配布チェックサムと一致）。

**硫酸の上の水の蒸気圧**：CH1a では収録できなかった（Lunge の Regnault/Sorel 表は OCR で読めず）。CH1a.1 で §4a の Gmitro & Vermeulen (1963) を収録した。

## 4a. 硫酸の上の水の分圧（`[water_vapour_pressure]`、CH1a.1）

**[実測/評価]** Gmitro, J.I. and Vermeulen, T. (1963), *Vapor-Liquid Equilibria for Aqueous Sulfuric Acid*, UCRL-10886, Lawrence Radiation Laboratory, University of California, Berkeley（米国原子力委員会の委託研究の報告書）。OSTI 876220、DOI [10.2172/876220](https://doi.org/10.2172/876220)、PDF `https://www.osti.gov/servlets/purl/876220`（85 頁のスキャン、4,504,734 bytes、SHA-256 `1d875673e3dc348f679304b4dabe8953fd0ee1249745d629ab6262d176cee797`、2026-11-10 取得）。Giauque ら（1960）の 25 ℃ の部分モル量と熱容量から、−50〜400 ℃・10〜100% の H2O・H2SO4・SO3 の分圧を計算したもの（Greenewalt 1925 などの実測と照合、本文 V 章）。

- 収録：**Table A-IV（報告書 p. 76）の H2O の行（COMP = 1）**、40〜95% の 22 行。式 (24)：ln p[mm Hg] = A ln(298.15/T) + B/T + C + D T（水は E = 0、p. 11）。
- 転記の確認：(1) Table IV（p. 30）の部分モル量 (F̄−F°)、L̄、C̄p、α から p. 11 の式で A・B・C・D を計算し直すと、22 行すべてで A・B・D が一致、C は一定の差 ln 760（atm と mm Hg の換算）だけ違う。(2) Table A-I（p. 52）の印刷値（84%：25/50/100 ℃ で 0.03952/0.2840/6.327 mm Hg、86%：25/100 ℃ で 0.02088/3.976）を再現（テスト `water_vapour_pressure_reproduces_gmitro_vermeulen_tables`、相対 2×10⁻³ 以内）。T の基準は 298.15（298 では表と合わない）。
- 不確かさ（Table V、p. 38）：水の分圧 0–150 ℃ で ±4%（10–80%）・±8%（80–100%）、150–300 ℃ で ±8%・±16%。
- 組成の間は ln p を質量分率について線形補間 [簡略化]。40% 未満・95% 超、273.15 K 未満・573.15 K 超は値を返さない（外挿しない）。
- 利用条件：米国政府の委託研究の報告書として OSTI で公開。報告書に著作権表示はなく、最終頁は政府委託の報告書の免責条項。係数 88 個（事実の数値）を出典つきで収録する。再配布の明示的な許諾は確認していない（NIST と同じく未解決として記録）。
- 調べたが使わなかった出典：Lunge 4th ed. Vol. I Part I p. 311–312 の Regnault（5–35 ℃）・Sorel（44–82%、10–95 ℃）の表（OCR が崩れ、Sorel の表は脱硝塔の酸の出口 120–130 ℃ を覆わない）；Zeleznik (1991, JPCRD 20, 1157) は 350 K まで；Greenewalt (1925)・Perry の表・International Critical Tables は今回読める版を取得していない。

## 4b. 窒素の損失経路（`[nitrous_oxide]` と `[history.nitrogen_loss]`、CH1a.1）

**史料**：Lunge, G. (1913), *The Manufacture of Sulphuric Acid and Alkali*, **4th ed., Vol. I Part II**, Gurney & Jackson（著者 1923 年没、公有）。二つの独立したスキャンの OCR を照合した：DLI `https://archive.org/download/in.ernet.dli.2015.161872/2015.161872.Sulphuric-Acid-And-Alkali-Volume-I-Part-Ii_djvu.txt`（SHA-256 `3371c4bde42832772a910597bc33d59b19686db2e7529ec9777bbb660df2dade`）と Google `https://archive.org/download/manufacturesulp03lunggoog/manufacturesulp03lunggoog_djvu.txt`（SHA-256 `38b75aa8b4d4e0aaf88fabbf85336652904c2a023348b79650fb11a07c5ce19e`）。数値は両方で一致した。Vol. I Part I（p. 559 の炉ガスの量）は `manufacturesulp02lunggoog`（SHA-256 `da01cefa78971251b9689eed1b377040607efe61a0dad127e1aace2593fd4050`）。2nd ed. (1891) の該当箇所は pp. 627–632。確認日 2026-11-10。

| 経路 | 史料の値 | 頁 | 扱い |
|---|---|---|---|
| 全体 | 最良でも硫黄 100 に NaNO3 **2** を下回らない、通常 **3**（2nd ed. では 2 と 4） | 4th p. 951；2nd p. 629 | 比較のみ |
| 内訳の確からしさ | 2nd ed.：機械的損失と化学的損失の割合は「まったく不確か」。4th ed.：Inglis の研究まではそうだった | 2nd p. 630；4th p. 951–952 | – |
| (a) 排ガスの NO・NO2 | Inglis 1904（Silvertown の煙道ガス、液体空気による分留）：NO 約 0.04%、NO2 約 0.03%、全損失 0.1%、**その 70%** が NO・NO2。Inglis 1906：全損失の**約 50%** が回収塔の不完全な吸収。Sorel：硝酸ソーダ換算で 2.8 のうち **2.66** が亜硝酸の蒸気張力による避けられない損失（計算）。Benker：回収塔が 2/3 を逃すことがある | 4th p. 953；p. 841 | **モデルでは機構で計算**（回収塔の出口ガス）。史料と比較 |
| (b) N2O への還元（化学的損失） | Inglis 1904：煙道ガスの N2O 約 **0.002%**。Inglis 1907：N2O は全損失の **10% 未満**。脱硝塔では「N2O も N2 も目立つ量はできない」 | 4th p. 953–954；2nd p. 573 | **モデルに追加**（経験値、下記） |
| (b') N2・NH3 への還元 | 「起こり得る」（Inglis 1907）、NH3 は「ごく例外的」（Raschig）。数値なし | 4th p. 951, 954 | **未確認**。モデルに入れない |
| (c) 製品の酸に残る窒素化合物 | 「売る・使うために取り出すほとんどすべての硫酸に少量」。Sorel の例で全体 2.8 と蒸気張力 2.66 の差は「少しの硝石が酸と出ていく」とだけ書かれ、値はない | 4th p. 951；p. 841 | **未確認**。経験値は入れない（モデルでは脱硝塔を通らない室の酸の NOHSO4 が機構で製品へ出る） |
| (d) 漏れ・その他 | 漏れ（数値なし）。Hjelt：亜ヒ酸の酸化で H2SO4 100 あたり 0.12（例外的とされる）。回収塔のコークスによる還元（数値なし） | 4th p. 951, 955 | **未確認**。モデルに入れない |

**N2O の経験値**（`[nitrous_oxide]`、[推算：史料の測定値の単位換算]）：室で酸になった SO2 1 mol あたり N2O = x(N2O) × (炉ガス − SO2 − SO2 が使う O2)/SO2 = 2.0×10⁻⁵ × (8144.9 − 699.4 − 349.7)/699.4 = **2.03×10⁻⁴ mol**。x(N2O) は Inglis 1904（4th p. 953）、炉ガスの体積は黄鉄鉱硫黄 1 kg の「正常な」炉ガス（0 ℃・760 mm、8144.9 L、うち SO2 699.4 L、SO3 にする O 349.7 L、Vol. I Part I p. 559）。同じ温度・圧力の体積比なのでモル比。Silvertown の原料・ガスの濃さは引用文にないため、硫黄の炉ガス（体積は 1/1.314、p. 559）なら約 27% 小さい。反応 SO2 + 2 NO + H2O → H2SO4 + N2O（4th p. 952）を、積分した O2 の経路に対する差として 2 NO → N2O + ½ O2 で室の出口に適用する（同じ酸・同じ水）[簡略化]。出口の NO の半分を上限とする。**鉛室だけ**に適用し、研究室のガラス鐘（工業の煙道ガスが根拠のため適用範囲外）と脱硝塔（史料が否定）には入れない。**硝石の消費に合わせる係数の調整はしていない**。

`[history.nitrogen_loss]` は比較専用。Inglis の原論文（J. Soc. Chem. Ind. 1904, 1906, 1907）は今回取得できなかった（archive.org に該当年の巻が見当たらない）。値は Lunge の要約による。

## 5. 史料の比較値（`[history]`、モデルの入力にしない）

**[史料]** Lunge, G. (1891), *A Theoretical and Practical Treatise on the Manufacture of Sulphuric Acid and Alkali*, **2nd ed., Vol. I: Sulphuric Acid**, Gurney & Jackson, London。著者 1923 年没のため公有。Google によるスキャンの全文テキスト：`https://archive.org/download/atheoreticaland10lunggoog/atheoreticaland10lunggoog_djvu.txt`（2,157,110 bytes、SHA-256 `c85d9a2a6845ae172cec258a935d4b8b963c8d0a654168acc173e2046f5cf0be`）。頁は OCR の柱の印刷頁番号。Google の利用ガイド（非商用の利用・帰属表示の依頼）があり、本作業は数値の引用だけで本文は収録しない。

| 項目 | 値 | 頁 |
|---|---|---|
| 室の容積（硫黄 1 lb/日あたり ft³） | 塔なし・硫黄（Schwarzenberg）32（硝石 6%）、下限 29 | p. 371 |
| 同 | 塔あり（英国 1879）16–28、「20 で十分」、硝石 3½–4% | p. 372 |
| 同 | Widnes 15 工場の平均 21.0、硝石 4.17%（第 21 次アルカリ検査官報告 p. 81、表の OCR の平均行） | p. 373 |
| 同 | 仏の強行運転 0.7 m³/kg（11.2 ft³/lb） | p. 373–374 |
| 同 | Pemberton：塔あり 19.2；塔なし 26.8–35.7（硝石 8–10） | p. 471 |
| 硝石の消費 | 回収装置なし：「10% をわずかに下回るか、たいていは 10% を超える」。回収で室の 1/4〜1/3、硝石の 2/3 以上を節約 | p. 463 |
| 系を回る硝石 | 96% 硝酸ソーダ換算で硫黄 100 に 約 10（室が広い場合、~24 ft³/lb）、狭いと 15–20 | p. 470–471 |
| 室酸 | 106–110 °Tw（113 を超えない） | p. 455 |
| 脱硝塔の酸 | 110 → 140 °Tw、Bode の塔 144 °Tw | p. 456, 595 |
| 脱硝塔の温度 | 酸の出口 120–130 ℃、ガスの出口 50–80 ℃、入口ガス通常 300–400 ℃ | p. 594–595 |
| ニトロシル硫酸の安定 | 131–136 °Tw の酸で「十分安定」、118 °Tw で NO が出始める | p. 594 |
| 室の温度 | 第 1 室 50–65 ℃、第 2 室 40–60 ℃、最後の室 30–40 ℃ | p. 472 |
| 焼鉱の硫黄 | 良い棚炉で 0.42–1.5% | p. 256–257 |
| 炉ガス | SO2 7.5 体積%（Bode） | p. 595 |

°Tw → 比重 = 1 + °Tw/200。質量分率は Lunge が転載した Regnault 表の見出し（比重と % の組：1.477/57.6%、1.554/64.5%、1.654/73.1%、1.780/84.5%。% はそれぞれ H2SO4·4H2O、·3H2O、·2H2O、·H2O の組成と一致）を線形補間した CHEMIFACTA の換算（±1% 程度）：106 °Tw ≈ 62.3%、110 ≈ 64.1%、118 ≈ 67.6%、131 ≈ 73.2%、136 ≈ 75.4%、140 ≈ 77.3%、144 ≈ 79.1%。1 ft³/lb = 0.0624280 m³/kg（厳密な単位換算）。

**確かめられなかった史料値（未確認）**：室酸・脱硝塔の酸の精密な密度表（Lunge & Isler の表は OCR が崩れ、上の 4 点の補間で代えた）、36 °Bé 硝酸の濃度（§6 の容量の推算で使うが未確認）、19 世紀の都市の硫酸消費量（CH1b の範囲）。

## 6. 推算値・簡略化（`[estimates]`）

比較の前に固定した値。研究の状態では変わらない。

| 値 | 分類 | 根拠 |
|---|---|---|
| 空気 O2 21% / N2 79%（Ar は N2 に含める） | 簡略化 | 乾燥空気の近似 |
| ニトロシル硫酸の安定する酸の強さ 0.70（質量分率） | 推算 | Lunge p. 594 の 118 °Tw（~67.6%、NO が出始める）と 131–136 °Tw（~73–75%、安定）の間。これより濃いと室の NO2 は NOHSO4 として捕まり（白い結晶）、回収塔の酸はこれ以上でないと窒素酸化物を保てない |
| 脱硝塔の到達濃度 0.78 | 推算（**CH1a.1 から予備**） | 設計書の「78%（推算）」。CH1a.1 からは §4a の気液平衡で到達濃度を決め、酸の出口温度がデータの範囲外のときだけこの値を使う |
| 黄鉄鉱の燃え残り 2% | 暫定（ゲーム設定） | 純黄鉄鉱の焼鉱で S 約 1.6%。Lunge の 0.42–1.5% と同じ桁 |
| 回収塔の移動単位：充填 0.5 /m、穴あき棚段 0.4、泡鐘棚段 0.7 | 推算 | NOx–硫酸の物質移動データが見つからない。R1/R2 の段効率と同じ扱い。捕集率 = 1 − exp(−NTU) |
| 回収塔の酸の容量：N 1 質量% | 推算 | Lunge p. 470 の操業時の硝酸換算（36 °Bé 硝酸 4.37–4.86 kg/100 kg、36 °Bé ≈ 50% HNO3 と仮定すると N 約 0.5–0.6%。**換算は未確認**）の約 2 倍。背圧を扱わないモデルで、回る硝石が際限なく増えないための上限 |
| 観察の閾値：NO2 0.01 mol/m³、液滴 1e−5 mol、結晶 1e−6 mol、沈殿 1e−6 mol | 暫定（ゲーム設定） | 何が「見える」かだけを決め、化学には影響しない |
| 試薬：BaCl2 0.005 mol（0.5 mol/L × 10 mL）、HCl 0.02 mol（2 mol/L × 10 mL） | 暫定（ゲーム設定） | 研究室の試薬瓶 |
| 鐘の内容積 5 L、水の密度 1000 kg/m³ | 暫定 / 簡略化 | 器具の設定、M7 と同じ密度の代理 |

## 7. 利用条件のまとめ

- NIST（NBS 表・WebBook）：M12a から引き継ぎ。SRD の編集著作権があり、公開・無料取得は製品への再配布許諾を意味しない。**再配布の確認は未解決**（M12a と同じ）。
- USGS PHREEQC（llnl.dat）：既存の利用者権利通知を引き継ぐ。LLNL 由来のデータの帰属を記す。
- IUPAC 評価（ACP 2004）：CC BY-NC-SA 2.5。数値 2 つの引用。商用上の確認は未解決。
- IUPAC-NIST SDS 26：数値 1 つの引用（著作権は出版者・IUPAC）。
- Lunge (1891)、Lunge (1913)：公有。比較用の数値と、N2O の経験値の入力（Inglis の測定値と炉ガスの量）の引用のみ。
- Gmitro & Vermeulen (1963)：米国政府委託の報告書（OSTI 公開）。係数の引用。再配布の明示的な許諾は未確認。
- 有料資料の購入・契約、外部への問い合わせはしていない。
