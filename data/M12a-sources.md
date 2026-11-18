# M12a 熱化学データの出典・適用範囲・検証記録

取得日: **2026-10-27**。対象ファイルは `data/m12a-thermo.toml` と本書のみ。既存の `data/thermo.toml`、Rust、依存関係は変更していない。化学の方針は `AGENTS.md` と `docs/design/phase2-region.md` の化学追加節に従う。

27種（依頼22種、食塩固体1種、コーディネーター追加依頼の水溶液総電解質4種）を収録した。17種に原文Shomateの計29区間、4種に一次資料の表55点、6種に298.15 K基準値だけを与え、NaHCO3の1種だけに明示承認された定Cp推算を設定する。欠測値をゼロや推定係数で埋めていない。

## 一次資料と使用法

- [NIST Chemistry WebBook, SRD 69](https://webbook.nist.gov/chemistry/): 各物質のSI単位表示、Chase, M.W., Jr. (1998), *NIST-JANAF Thermochemical Tables, Fourth Edition*, JPCRD Monograph 9。O2/N2ページはJanuary 2009の再フィットを明記する。各区間のA–Hを原文のまま転記。
- [NIST-JANAF, SRD 13](https://janaf.nist.gov/), DOI [10.18434/T42S31](https://doi.org/10.18434/T42S31): H-075の液体硫酸、C-002の炭素参照関数を実表として使用。Ca-031でCaS基準値、H-064で気体水のS298を確認。
- [NBS訂正版データ DOI 10.18434/M32124](https://doi.org/10.18434/M32124), [機械可読メタデータ](https://data.nist.gov/od/id/mds2-2124), [CSV実体](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv): Wagman et al. (1982), 1989 erratumを反映した提供CSV。行番号はPython `csv.reader` の**ヘッダー込み1始まりレコード番号**であり、埋め込み改行のためテキストの行番号とは異なる。[デジタル化のNIST原論文](https://nvlpubs.nist.gov/nistpubs/jres/125/jres.125.007.pdf)が列の意味を説明している。
- Robie, R.A. and Hemingway, B.S. (1995), [USGS Bulletin 2131](https://pubs.usgs.gov/publication/b2131), DOI [10.3133/b2131](https://doi.org/10.3133/b2131), [原PDF](https://pubs.usgs.gov/bul/2131/report.pdf#page=274): calcite、印刷268頁、PDF274頁、298.15–1200 K。NIST/JANAFに対応表が見つからなかったため、USGS自身の評価表を使用。PDFのページツリーから頁番号を確認し、圧縮OCRストリームの原数値と列見出しを読み取った。

全基準状態は298.15 K、1 bar。`h_ref` は標準生成エンタルピーJ/mol、`s_ref` と任意 `cp_ref` はJ/(mol K)。NIST Shomateは `t=T/1000`、Cp/SがJ/(mol K)、HがkJ/molの原単位。F/Hだけを別にSI化すると式が壊れるため、`coefficients=[A,B,C,D,E,F,G,H]` は8個すべて原単位で保持した。

## 種別と公表された温度区間

「基準のみ」は298.15 Kの一点であり、高温へ定Cpで延長する許可ではない。固体・液体熱関数の区間はその相の継続関数であり、他相や分解生成物に対して熱力学的に安定な範囲と同義ではない。

| ID | 298.15 K Hf / S / Cp | 収録プロファイル | 一次資料・区間の出典 |
|---|---|---|---|
| `Na2SO4(s)` | -1.38708e+06 / 149.58 / 128.2 | Shomate: 298–1000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7757826&Units=SI&Mask=3) |
| `NaHSO4(s)` | -1.1255e+06 / 113 / 欠測 | 基準のみ | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 11186 |
| `H2SO4(l)` | -813989 / 156.895 / 138.584 | 表9点: 298.15–1000 K | [JANAF H-075](https://janaf.nist.gov/tables/H-075.html) |
| `HCl(g)` | -92307 / 186.908 / 29.12 | Shomate: 298–1200 K, 1200–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7647010&Units=SI&Mask=3) |
| `CaS(s)` | -473210 / 56.601 / 47.442 | Shomate: 298–3000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C20548543&Units=SI&Mask=3) |
| `CaCl2(s)` | -795800 / 104.6 / 72.59 | Shomate: 298–1045 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C10043524&Units=SI&Mask=3) |
| `CaO(s)` | -635090 / 39.75 / 42.8 | Shomate: 298–3200 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1305788&Units=SI&Mask=3) |
| `Ca(OH)2(s)` | -986090 / 83.39 / 87.49 | Shomate: 298–1000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1305620&Units=SI&Mask=3) |
| `CaCO3(calcite)` | -1.20692e+06 / 92.9 / 81.88 | 表11点: 298.15–1200 K | [USGS p268 / PDF274](https://pubs.usgs.gov/bul/2131/report.pdf#page=274) |
| `Na2CO3(s)` | -1.13068e+06 / 134.98 / 112.3 | Shomate: 298–723 K, 723–1123 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C497198&Units=SI&Mask=3) |
| `NaHCO3(s)` | -950810 / 101.7 / 87.61 | 推算: 定Cp、298.15–500 K（一次高温データなし） | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 11468 |
| `NH3(g)` | -46110 / 192.45 / 35.06 | Shomate: 298–1400 K, 1400–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7664417&Units=SI&Mask=3) |
| `NH4Cl(s)` | -314430 / 94.6 / 84.1 | Shomate: 298–458 K, 458–1500 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C12125029&Units=SI&Mask=3) |
| `NH4HCO3(s)` | -849400 / 120.9 / 欠測 | 基準のみ | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 2002 |
| `CO2(g)` | -393509 / 213.74 / 37.11 | Shomate: 298–1200 K, 1200–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C124389&Units=SI&Mask=3) |
| `CO(g)` | -110525 / 197.674 / 29.142 | Shomate: 298–1300 K, 1300–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C630080&Units=SI&Mask=3) |
| `O2(g)` | 0 / 205.138 / 29.355 | Shomate: 100–700 K, 700–2000 K, 2000–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7782447&Units=SI&Mask=3) |
| `N2(g)` | 0 / 191.61 / 29.125 | Shomate: 100–500 K, 500–2000 K, 2000–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7727379&Units=SI&Mask=3) |
| `SO2(g)` | -296830 / 248.22 / 39.87 | Shomate: 298–1200 K, 1200–6000 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7446095&Units=SI&Mask=3) |
| `H2O(g)` | -241818 / 188.825 / 33.577 | Shomate: 500–1700 K, 1700–6000 K + JANAF表4点 298.15–500 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Units=SI&Mask=3) |
| `H2O(l)` | -285830 / 69.91 / 75.291 | Shomate: 298–500 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Units=SI&Mask=3) |
| `C(graphite)` | 0 / 5.74 / 8.517 | 表31点: 298.15–3000 K | [JANAF C-002](https://janaf.nist.gov/tables/C-002.html) |
| `NaCl(s)` | -411153 / 72.13 / 50.5 | Shomate: 298–1073 K | [WebBook](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7647145&Units=SI&Mask=3) |
| `HCl(aq)` | -167159 / 56.5 / -136.4 | 基準のみ | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 195 |
| `CaCl2(aq)` | -877130 / 59.8 / 欠測 | 基準のみ | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 9217 |
| `NH4Cl(aq)` | -299660 / 169.9 / -56.5 | 基準のみ | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 1040 |
| `H2SO4(aq)` | -909270 / 20.1 / -293 | 基準のみ | [NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv), record 621 |

NaCl(s)は依頼リスト外だが塩＋硫酸工程の反応物として必要なため、既存基準値を保持して同じ一次資料の固体プロファイルだけを追加した。水溶液4種はコーディネーターの追加指示による。

## 既存298.15 K基準を保存するための差分

既存13種のID・相・組成・Hf/S/Cp（欠測も含む）は `data/thermo.toml` と厳密一致させた。下表の「原H」はShomateのH係数×1000、「原S/Cp」は最初の有効区間を298.15 Kで評価した値。H係数は原文掲載値で、有限桁係数のHraw(298.15)残差とは別である。USGS/JANAF表は原298.15 K行を示す。

| 既存ID | 保存H / S / Cp | 原H / S / Cp |
|---|---|---|
| `Na2SO4(s)` | -1.38708e+06 / 149.58 / 128.2 | -1.38756e+06 / 150.12935 / 128.140214 |
| `CaCl2(s)` | -795800 / 104.6 / 72.59 | -795797 / 104.619262 / 72.9143498 |
| `CaO(s)` | -635090 / 39.75 / 42.8 | -635089 / 38.1916892 / 42.099423 |
| `Ca(OH)2(s)` | -986090 / 83.39 / 87.49 | -986085 / 83.3588887 / 87.4769678 |
| `CaCO3(calcite)` | -1.20692e+06 / 92.9 / 81.88 | -1.2074e+06 / 91.71 / 83.47 |
| `Na2CO3(s)` | -1.13068e+06 / 134.98 / 112.3 | -1.13077e+06 / 138.78625 / 110.999478 |
| `NaHCO3(s)` | -950810 / 101.7 / 87.61 | -950810 / 101.7 / 87.61 |
| `NH3(g)` | -46110 / 192.45 / 35.06 | -45898.1 / 192.770008 / 35.6471027 |
| `NH4Cl(s)` | -314430 / 94.6 / 84.1 | -314553 / 94.8492909 / 86.4815531 |
| `CO2(g)` | -393509 / 213.74 / 37.11 | -393522 / 213.787634 / 37.1299625 |
| `H2O(g)` | -241818 / 188.825 / 33.577 | -241826 / 188.834 / 33.59 |
| `H2O(l)` | -285830 / 69.91 / 75.291 | -285830 / 69.9536432 / 75.3749287 |
| `NaCl(s)` | -411153 / 72.13 / 50.5 | -411120 / 72.109299 / 50.501247 |

高温側の定数補正は係数の改変ではない。実装側の予定式は `H(T)=h_ref+[Hraw(T)-Hraw(298.15)]`（298.15がプロファイル外なら原資料のH−H298そのもの）、`S(T)=s_ref+[Sraw(T)-source_s_ref]`。298.15 Kでは既存基準値を直接返す。`source_s_ref` は有効区間内ならShomateから計算した原S298、表なら原S298行。H2O(g)だけはShomate最小500 Kなので、[JANAF H-064](https://janaf.nist.gov/tables/H-064.html)の **188.834 J/(mol K)** を使用し、298 Kへ式を外挿していない。

CaSは新規種のため[Ca-031](https://janaf.nist.gov/tables/Ca-031.html)のHf=-473210、S=56.601、Cp=47.442を選択した。旧NBS CSV record 9314はHf=-482400、S=56.5、Cp=47.40、WebBookの表示はHf=-473.21 kJ/mol、S=56.54で一致しない。WebBookの原Shomateはそのまま残し、JANAF基準へH/Sの定数だけを合わせる。評価版の差とフィット残差をゼロに見せかけない。

## CaCO3の1200 K表と換算

[USGS原PDFのcalcite頁](https://pubs.usgs.gov/bul/2131/report.pdf#page=274)はrhombohedral crystalで、原Hf298=-1207.4 kJ/mol。原表の第三熱関数列は **(H(T)−H298)/T、J/(mol K)** であり、kJ/molのH増分そのものではない。Tを掛けた値をTOMLへ保存した。化学反応のΔfH(T)列も元素参照相の熱を含むため、このH増分の代わりに使っていない。

| T (K) | Cp (J/mol/K) | S (J/mol/K) | 原(H−H298)/T (J/mol/K) | 保存H−H298 (J/mol) |
|---|---|---|---|---|
| 298.15 | 83.47 | 91.71 | 0.00 | 0 |
| 300 | 83.82 | 92.23 | 0.52 | 156 |
| 400 | 97.00 | 118.36 | 23.18 | 9272 |
| 500 | 104.55 | 140.88 | 38.75 | 19375 |
| 600 | 109.88 | 160.43 | 50.18 | 30108 |
| 700 | 114.16 | 177.70 | 59.02 | 41314 |
| 800 | 117.88 | 193.19 | 66.15 | 52920 |
| 900 | 121.28 | 207.28 | 72.09 | 64881 |
| 1000 | 124.48 | 220.22 | 77.17 | 77170 |
| 1100 | 127.55 | 232.23 | 81.61 | 89771 |
| 1200 | 130.53 | 243.46 | 85.57 | 102684 |

1170 Kは1100/1200 Kの原点間のみで補間できる。表のCp/H/Sを個別に線形補間することは数値上の簡略化であり、補間区間内で `dH/dT=Cp` や `dS/dT=Cp/T` が厳密には一致しない。元資料の有効温度外に延長しない。NISTの式へ変換するフィットは行っていない。

## 欠測・相転移・モデル上の注意

- **NaHSO4(s)**: corrected NBS record 11186でHf=-1125.5 kJ/mol、S=113.0を確認、Cp欠測。WebBookのCAS 7681-38-1ページは名称に対してformula **BiF** / molecular weight 227.97880という不整合があり、その化学情報を採用していない。Na/H JANAF索引にも対応高温表は見つからない。高温プロファイルは未収録。
- **NaHCO3(s)**: 既存Hf/S/Cpを維持し、corrected NBS record 11468と一致を確認。WebBookは熱関数を掲載せず、JANAF Na/H/C索引でも高温表を確認できなかった。原NBS行のG−H−S制約を緩めたという注意も尊重する。コーディネーターの明示承認（msg_529f927ba6fa）により `constant_cp_range={min=298.15,max=500.0}` の推算のみを追加した。H−H298=Cp298(T−298.15)、S−S298=Cp298 ln(T/298.15)。これは出典付きCp298からのゲーム上の近似であり、一次高温実測・評価値でもShomateでもない。500 K超は評価しない。
- **NH4HCO3(s)**: corrected NBS record 2002でHf=-849.4 kJ/mol、S=120.9を確認、Cp欠測。WebBookはIRのみで、高温Shomate/JANAF表を確認できなかった。
- **Na2SO4(s)**: WebBookはV/III/I/δ/IVの多形を同じ298 K開始区間に並べている。M1の同組成・同相種は多形を区別できないため、コーディネーター指示で**V相の公表298–1000 Kを1本のみ**収録した。[JANAF Na-025](https://janaf.nist.gov/tables/Na-025.html)の安定相は458 KでV→IV、514 KでIV→I、1157 Kで融解する。458 K以上のV相評価は準安定枝の近似であり、安定固体平衡ではない。1000 K超の固体は本ファイルから評価不可。Na-025は458/514 Kに同温度2点と潜熱を含み、単純なstrictly-increasing表補間へ落とすと転移が失われるので未収録。
- **Na2CO3(s)**: WebBook公表区間723/1123 Kを保持。JANAFの転移723.150 K・融点1123.150 Kとの差を任意に修正していない。1123 K超には液相の別モデルが必要。
- **CaCl2(s), NaCl(s), H2O(l)**: 固体/液体として掲載されたプロファイルのみを該当相に割り当てた。他相への続きや過熱液体・準安定相の安定性判定は別問題。
- **Ca(OH)2(s), NH4Cl(s), H2SO4(l)**: 純相の熱関数が存在しても、その温度で分解・気化しないという意味ではない。反応候補と気体分圧を含む平衡評価が必要。H2SO4(l)の表はcr,l全体のうち298.15 K以降の液相枝だけで、融解前の固相を液相扱いしていない。
- **H2O(g)**: 有効Shomateは500–1700、1700–6000 K。298.15–500 KはJANAF H-064の原4点（298.15, 300, 400, 500）を表で追加した。500 Kに表と式の共通端点があり、両資料の丸め・フィット差は残す。Shomate開始区間を298 Kへ延長していない。
- **水溶液総電解質**: NBS `ai` 行を使用し、HCl(aq)=-167159/56.5/−136.4、CaCl2(aq)=-877130/59.8/Cp欠測、NH4Cl(aq)=-299660/169.9/−56.5、H2SO4(aq)=-909270/20.1/−293（Hf/S/Cp、SI）。これらは無限希釈での化学量論的イオン和で、未解離分子の平衡種ではない。特にH2SO4(ai)は2H+ + SO4^2−の基準で、H+ + HSO4−の和と同一H/Sではない。濃硫酸、希釈熱、濃度依存活量は本データに含まない。 既存の個別イオン基準との丸め・評価差も保持する（個別イオン和−新NBS総電解質行）: CaCl2はΔH=−18 J/mol・ΔS=+0.1 J/(mol K)、NH4ClはΔH=−9 J/mol・ΔS=0、HCl/H2SO4は双方0。これらを合わせるために旧イオン値も新しい原資料値も改変していない。コーディネーターは硫酸feedを2H+ + SO4^2−へ合わせ、HSO4−会合は既存平衡で扱う。

未採用Na2SO4多形の原係数は確認用に下記へ残す。すべて[WebBookのsolid Shomate欄](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7757826&Units=SI&Mask=3)の列順であり、連続区間としてつないではいけない。

| 多形 | 公表K | A, B, C, D, E, F, G, H（NIST原単位） |
|---|---|---|
| V（採用） | 298–1000 | 96.9747, 149.545, -44.5115, 14.2431, -0.8749, -1425.7, 219.829, -1387.56 |
| III | 298–1000 | 52.3389, 184.869, 129.462, -60.0617, 1.05541, -1406.15, 163.879, -1384.85 |
| I | 298–1157 | 154.137, 12.2497, 49.393, -15.4255, -0.190212, -1428.45, 339.877, -1380.9 |
| δ | 298–1157 | 252.942, -309.083, 381.06, -113.814, -3.19292, -1454.87, 527.452, -1379.29 |
| IV | 298–1000 | 97.0977, 149.068, -43.8789, 13.9671, -0.877515, -1425.99, 219.518, -1387.82 |

## ダウンロード証跡

下記は無改変HTTPレスポンス本文のバイト数とSHA-256。作業時の原本は `/tmp/chemifacta-m12a-source/` に保存し、ファイル所有範囲を守ってリポジトリへ追加したのはTOMLと本書だけ。`/tmp` は永続保管を保証しないが、URL・ハッシュ・原数値の組を本書とTOMLで追跡できる。WebBook HTMLの年度・アクセス制御スクリプト等は将来変わり得るため、再取得時のHTML全体ハッシュ一致は保証しない。

**NBSチェックサム確認**: 実データcomponentのメタデータ（size=767554）とCSV `.sha256` 実体はどちらも `cb8a8b8b94a287e6e8c82eed8bad2cf9b611d574d1cfd95c8528d318dfef4b44` で、今回取得した本文と一致した。メタデータ中の独立したChecksumFile componentに残る旧値 `295a5ef9624103e362af808eb97dfb3d870299372897ce55f91fe9eafe51a5a7` は実ファイルともDataFile componentとも異なるため採用しない。数値・行番号は実取得本文に基づく。

| ローカル原本名 / 取得URL | bytes | SHA-256 |
|---|---:|---|
| [`Na2SO4_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7757826&Units=SI&Mask=3) | 32493 | `ff373feeb266ec1cc05dc3baac73cd0d65dab0ed237be5de77a6401b4cf6eb23` |
| [`HCl_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7647010&Units=SI&Mask=3) | 26970 | `b186ed5a5c8b60545f3d95f6ac172ded4bcedb7a06c1f063f78dc456d16fee08` |
| [`CaS_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C20548543&Units=SI&Mask=3) | 27155 | `0c1ce5e686006321c7ac2364302f6c8d2f1acc3f2f707d06cc2c44c0b557ee25` |
| [`CaCl2_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C10043524&Units=SI&Mask=3) | 29289 | `0dfa13daff49177c100f61016f5139b463ca2951463f9e28e7f5c285ef1f3d90` |
| [`CaO_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1305788&Units=SI&Mask=3) | 32433 | `83cd11aa90c76b6bb0023a0d94fec0feecdf1fec0c4b07931633bf7051cf6e98` |
| [`CaOH2_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1305620&Units=SI&Mask=3) | 25087 | `234e60fb0ccbbb89d8fe3c0ea8245ba40c4dab39804f960edaf6664b2a25b413` |
| [`Na2CO3_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C497198&Units=SI&Mask=3) | 25208 | `f5cb6f64634917cc010d3d43e14c26ce6622b54f7d03d9467c18d414f8fbc09c` |
| [`NH3_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7664417&Units=SI&Mask=3) | 26853 | `f3aa06918dd3e4dbae0df668311f04faeeefca053b9da36de947df6ffd3b3f62` |
| [`NH4Cl_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C12125029&Units=SI&Mask=3) | 23880 | `49b209f71cdc133fee28c97f5dbfb457d097917933f2d8c79ef2c20c30250652` |
| [`CO2_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C124389&Units=SI&Mask=3) | 27087 | `886f7b20bb646300c35b04a16afe739253f70c53c188ec7c4edec5792563e0c3` |
| [`CO_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C630080&Units=SI&Mask=3) | 27033 | `7fc45c0602088467c424f7d2f95fbe2c7fd31024676df95b6543e8fbf469261e` |
| [`O2_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7782447&Units=SI&Mask=3) | 25840 | `7f89d8eff1ccb1d725cf68ea3720e0d3c367527b5384aef6f746fac17934ccc7` |
| [`N2_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7727379&Units=SI&Mask=3) | 25931 | `e9291e4ffbfa893e67f5f556bbc4ef72971004bf4d7e970a5e037dd22243b077` |
| [`SO2_g.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7446095&Units=SI&Mask=3) | 26971 | `1fce7d64ef6c240b6f188bd21e1e2c21d956249868de759a0995aed2465b79cb` |
| [`H2O.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7732185&Units=SI&Mask=3) | 35990 | `c8d57d4ac81a26d9714383debbc463a92ef733205fb62f9da3f426f33badd857` |
| [`NaCl_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7647145&Units=SI&Mask=3) | 31944 | `eec166e0315bfa15eb1b87ca5bb54e93006682d4c3b16983e9fada3ec2fc4878` |
| [`NaHSO4_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7681381&Units=SI&Mask=3) | 15423 | `73bbd91cefbde241d69a617b40f7532422861a3745b43400e6f187492da2de82` |
| [`NaHCO3_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C144558&Units=SI&Mask=3) | 14100 | `b13500442a040e57d310a606aabbfae625b0a585381cf4bb6c7e4744a4262196` |
| [`NH4HCO3_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C1066337&Units=SI&Mask=3) | 16531 | `d56e6c06eeec61b93c1dcfac674555d47271c2c872b57a40f8929d01f5815b5b` |
| [`H2SO4_l.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C7664939&Units=SI&Mask=3) | 24360 | `7fab7d33377101039d856356ea56733d0dda4ef3d6d4f37cd53d25e7e409ec91` |
| [`CaCO3_s.html`](https://webbook.nist.gov/cgi/cbook.cgi?ID=C13397267&Units=SI&Mask=3) | 12669 | `d1efd5d8f4be68762c9cc0f5b402c3bdcf10abd5d68151019c77ae878996fa07` |
| [`janaf-H-075.html`](https://janaf.nist.gov/tables/H-075.html) | 6712 | `5fd75fa9ba796f783b8cd31a8b551520723135a7d5be27974468f07932b18b18` |
| [`janaf-C-002.html`](https://janaf.nist.gov/tables/C-002.html) | 19910 | `e1fecef854f08b7e1ffbd255f1bac89a089f41dfa810bd2a2e41a1445fbde614` |
| [`janaf-Ca-031.html`](https://janaf.nist.gov/tables/Ca-031.html) | 11735 | `b6f7f7c5135eecd42744fb0e2b4735778b954cde25512d3745b709e64cd13f76` |
| [`janaf-H-064.html`](https://janaf.nist.gov/tables/H-064.html) | 20260 | `5b9fe6c2ceadc4a0f54bfc4e561f4f1014b19f93e066d8ad18d13498b64f5284` |
| [`janaf-Na-025.html`](https://janaf.nist.gov/tables/Na-025.html) | 13547 | `872d91dac0ec22f0e4624e15eb3cefa353b7d9ae7071f55dda241d9ce28a7f6f` |
| [`janaf-Na-023.html`](https://janaf.nist.gov/tables/Na-023.html) | 6459 | `500e604006a3772bf6653d3e75be71da09c187c909d13463120b3c4199a916a7` |
| [`janaf-Na-022.html`](https://janaf.nist.gov/tables/Na-022.html) | 6699 | `7527a58a52009dbaada01598ac23a97f37f366be504726422d2a25def89910b3` |
| [`janaf-Na-020.html`](https://janaf.nist.gov/tables/Na-020.html) | 8156 | `8c449b61b33c95e63fe2f631aa5144313f4f96c588d36f57f906f5ea54f47444` |
| [`janaf-H-index.html`](https://janaf.nist.gov/tables/H-index.html) | 50192 | `dc352217192dc108e5e75e9272d7c4f5b1fea2c662a21f8c553fb577686b99b5` |
| [`janaf-Na-index.html`](https://janaf.nist.gov/tables/Na-index.html) | 21468 | `96d0500d4e9f19785ce1799151d1da07a67a1c3e0e616ebfdea05238551e3165` |
| [`janaf-Ca-index.html`](https://janaf.nist.gov/tables/Ca-index.html) | 9676 | `ce0f827ec386413e3875d1be4e8ea8973b2ef5b331804e0464d67f04c65abeed` |
| [`janaf-C-index.html`](https://janaf.nist.gov/tables/C-index.html) | 33373 | `5695ace3bfc220e55fbc6bed5de67379fe8dc2a7522d0c53c9f82769b9abc385` |
| [`NBS_Tables_with_ErratumValues.csv`](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv) | 767554 | `cb8a8b8b94a287e6e8c82eed8bad2cf9b611d574d1cfd95c8528d318dfef4b44` |
| [`NBS_Tables_with_ErratumValues.csv.sha256`](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv.sha256) | 64 | `295a5ef9624103e362af808eb97dfb3d870299372897ce55f91fe9eafe51a5a7` |
| [`nist-nbs-landing.html`](https://data.nist.gov/od/id/mds2-2124) | 10143 | `ee884c4d221a12bbcf36c41bb7c8bb4fc7f0a2afa175966879ca435c9a5ceafa` |
| [`usgs-b2131.pdf`](https://pubs.usgs.gov/bul/2131/report.pdf) | 21768195 | `ca89fc07fd110a0441f3bc01d5fe67d749a944da2e7f2537520dbaf367f49dd8` |

## 利用条件・帰属

[NISTのSRD著作権方針](https://www.nist.gov/srd/public-law)はSRDの著作権留保と複製等への事前許可を掲げ、[SRD・データ等の利用方針](https://www.nist.gov/open/license)もSRDを一般の米国政府著作物から区別している。WebBookは©2026 U.S. Secretary of Commerce on behalf of the United States、all rights reservedを明記。NBSのメタデータもlicenseとして同方針へリンクするだけで、今回の取得物にCC0等の無条件再配布許諾を確認したわけではない。公開され無料取得できることを、ゲーム配布物への収録許諾取得済みと扱わない。本作業は出典付きの内部検証用数値抽出で、NIST compilationの公開再配布権限は未解決事項として残す。第三者ミラーへの置換や購入・契約・NISTへの連絡はしていない。

[USGSの利用方針](https://www.usgs.gov/faqs/are-usgs-reportspublications-copyrighted)はUSGSが作成した情報・データを米国内public domainとし、クレジットを求める。第三者著作物の例外は別扱い。calcite評価表についてRobie and Hemingway (1995), U.S. Geological Survey Bulletin 2131へ帰属を明記し、USGSによる本ゲームの推奨を意味しない。

## 検証結果

検証スクリプトは作業用 `/tmp/chemifacta-m12a-source/validate_data.py`、出力は同ディレクトリの `validation.json`。実行結果: **PASS**。

UI・画像生成は対象外。Rustの実装・統合テストはコーディネーターの所有範囲で、本担当はTOMLの静的・数値検証を行う。


- TOML読込み、27種の一意性と要求22種の存在を確認。
- 既存13種のID・相・組成・Hf/S/Cpを厳密比較し、全件一致。
- Shomate 29区間の公表上下限と全232係数を、取得HTMLから再抽出して完全一致確認。区間順序、区間内の代表点でCp正値・H/S有限を確認。
- JANAFの表44点とUSGSの11点を原数値に照合。USGSのH増分は原OCRの(H−H298)/T×Tに全点一致し、表の温度・H/Sの昇順、Cp正値を確認。
- NaHSO4/NH4HCO3の欠測Cpを省略したこと、定Cp推算がNaHCO3の承認範囲だけに存在することを確認。
- 新規NBS基準11種・JANAF基準3種を原298.15 K行へ照合し、NBS CSVは実DataFileメタデータと配布チェックサムの双方に一致。
- H2O(g)の400 K原表値はCp=34.262、H−H298=3452 J/mol、S=198.788。500 Kの表/式の差はそれぞれ0.00763825 J/mol/K、0.355208333 J/mol、−0.0000700843 J/mol/Kで、原データの差として保持。
- CaCO3→CaO+CO2について独立Python計算で1100/1170/1200 Kの無次元K（1 bar基準）=0.414024679 / 1.253698506 / 1.900202924。1170 KのΔH=166757.098 J/mol、ΔG=−2199.463 J/mol。これは取り込みと補間・基準補正の整合性チェックであり、新たな実測値ではない。
- calciteの1200 K超を補間・外挿しないことを確認。`git diff --check -- data/m12a-thermo.toml data/M12a-sources.md` もエラーなし。

本担当によるRustビルド・cargo test・UI表示検証は未実施（実装と統合テストはコーディネーターが実行）。残る制約は、NaHSO4/NH4HCO3のCpおよび高温関数、NaHCO3の検証済み高温Cp、Na2SO4安定多形の相転移、濃厚水溶液の熱力学、NISTデータの公開再配布条件の確認である。

## BAL7b D1 追記：MgOH+(aq)・MgCO3(aq)

製塩所（Saltworks）稼働後の湖鹹水に `MgOH+(aq)` が含まれるため、後のアンモニア法（Solvay）計画・精製工程の 298.15 K エンタルピー収支評価で必要となる 2 種を [`m12a-thermo.toml`](m12a-thermo.toml) へ追加した（既存 27 種に加え計 29 種、298.15 K・100000 Pa の無限希釈標準状態のみ、高温外挿なし）。Wagman et al. (1982) NBS Tables CSV（record 8870 `MgOH+` は ΔfG° = −626.7 kJ/mol のみで Hf/S/Cp 欠測、`MgCO3(aq)` も欠測）では不足するため、地球化学・セメント化学で評価済みの一次整合データセットを採用した。

| ID | 化学式・相 | `h_ref` (J/mol) | `s_ref` (J/(mol·K)) | `cp_ref` (J/(mol·K)) | 一次出典・確認 |
|---|---|---:|---:|---:|---|
| `MgOH+(aq)` | `MgOH+` (`aq`) | `−690018.0` | `−79.9144` | `129.228` | Shock, Sassani, Willis & Sverjensky (1997) *Geochim. Cosmochim. Acta* 61(5):907–950（PSI/Nagra 12-07 `psinagra-12-07-thermofun.json` / Cemdata18 `cemdata18-thermofun.json` 経由、`ΔfG° = −625868 J/mol`）。PHREEQC `sit.dat` `97SHO/SAS2`（−689.995 kJ/mol）とも整合。`Mg^2+(aq) + H2O(l) = MgOH+(aq) + H+(aq)` は 298.15 K で ΔH° = 62.662 kJ/mol、ΔG° = 66.158 kJ/mol、`log K = −11.590`。 |
| `MgCO3(aq)` | `MgCO3` (`aq`) | `−1132116.0` | `−100.42` | `−116.5` | Slop98 / Shock & Sverjensky（PSI/Nagra 12-07 / Cemdata18 `Mg(CO3)@` 経由、`ΔfG° = −998975 J/mol`）。`Mg^2+(aq) + CO3^2-(aq) = MgCO3(aq)` は 298.15 K で ΔH° = 11.874 kJ/mol、ΔG° = −16.325 kJ/mol、`log K = 2.860`。 |

- 備考：SLOP98 CHNOSZ CSV 版には `MgOH+` の古典的誤植（−152955 kcal/mol）があるが、本追加では PSI/Nagra 12-07・Cemdata18・SLOP98 ThermoFun・`sit.dat` で一致する評価値（−690.0 kJ/mol）を採用した。
- 制約：いずれも 298.15 K・1 bar のみ収録。アンモニア法では塩水精製反応器入口（298.15 K）のみで使用され、後段の高温仮焼炉には入らない。
