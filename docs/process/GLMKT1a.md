# GLMKT1a — ガラスと石灰の工業・市場の調査

2026-11-21。対象は [CER1 の決定 5・6 と段階 CER1d](../design/cer1-ceramics.md#段階)。市場は [ECON1a 案 A](../economy/ECON1a.md#4-モデル案)・[ECON1b](../economy/ECON1b.md#2-初期値と出典の区分) の日次残余需要と在来供給を使う想定。値の決め方は [IRON1a](IRON1a.md)、配合と立地比較は [CER1a §6–7](CER1a.md#6-1-t-当たりの原料燃料費用と需要) に沿う。

## 決定

コーディネーターは GLMKT1a の調査コミット 9518351 に基づき、CER1d に次の値と比較条件を **[暫定]** で採用する。

- **市場。** ガラスの基準需要は 1.60 kg/人・年、基準価格は 20 銀/kg。石灰は 10.0 kg/人・年、0.65 銀/kg。在来の供給能力は両品目とも基準需要の 2 倍とし、費用帯は下表の案を採用する。
- **ソーダ灰。** 既存の都市需要のうちガラス分の 0.1992 kg/人・年（約 49%）を、工房の実際の仕入れに置き換える。
- **窯と立地。** §5 の表にある窯の燃料原単位と照らし合わせの条件を採用する。包材・品質・運賃を含む立地比較は CER1d の実装で行う。

## 1. CER1d の初期値案

| 品目 | D₀（kg/人・年） | P₀（銀/kg、都市渡し） | 在来の限界費用帯 | 在来の供給能力 K |
|---|---:|---:|---:|---:|
| 普通ガラス [暫定] | **1.60**（窓 0.50、瓶 0.90、普通食器 0.20） | **20.00** | **0.65–1.35 P₀**（13–27 銀/kg） | **2 D₀** |
| 石灰 [暫定] | **10.0**（建設 6、農業 3、工業 1） | **0.65** | **0.70–1.30 P₀**（0.455–0.845 銀/kg） | **2 D₀** |

ガラスは販売可能な普通品の質量。窓・瓶・食器の配分は初期設定の根拠とし、高級鉛クリスタルなどの代替は品質が合う場合に限る。石灰は高カルシウム生石灰の乾いた商品重量を基準とする。消石灰の純 Ca(OH)₂ を比較する場合は 56.0774/74.0927 倍で純 CaO 相当量に戻す。水硬性石灰の品質差は用途側で判定し、単純な重量換算で代替させない。

人口 3 万、地域倍率 1、365 日ならガラスの D₀ は 48 t/年（131.51 kg/日）、K は 96 t/年。石灰は D₀ 300 t/年（821.92 kg/日）、K は 600 t/年。費用帯は一様分布の仮定。S(p)＝K×clamp((p−cₗ)/(cₕ−cₗ), 0, 1) とすれば、両品目とも P₀ で在来の稼働率 50%、S(P₀)＝D₀。設備上限・稼働日・都市への出荷枠で K を制約する比較では価格が変わり得る。感度はガラス 0.8・2.4、石灰 5・20 kg/人・年、共通の需要弾力性の絶対値 0.5（0.25・1.0）。同時代の短期弾力性と費用分布は未確認。

## 2. ガラスの数量・価格・ソーダ灰

### 数量

英国の cwt は 112 lb＝50.8023 kg。課税・出荷・生産はそれぞれ異なる統計。英国の窓は broad＋crown、分離できる年は plate も加えた。flint は食器の代理で、薬瓶・装飾品なども入り、普通の食器重量は未確認。1794–1828 年の flint＋plate には窓にも使う plate が混じる。

| 地域・年、原表の位置 | 元の値（窓／瓶／フリント等） | kg/人・年 [推算] |
|---|---|---|
| Great Britain、1794・1816・1828、Poulett Thomson の発言中 3 表。 [Hansard 1830-03-25、cols. 871–873][H30] | 104,547／227,476／67,615 cwt。61,642／155,595／29,600 cwt。97,559／224,864／68,134 cwt。窓は広幅とクラウンの合計。 | **0.51／1.10／0.33**、**0.24／0.61／0.12**、**0.32／0.73／0.22**。1801 年の GB 1,050 万人を 1794 年の近似に使い、他は 1811・1821・1831 年の GB から線形補間。 [1861 年人口表、表 16][GB] |
| 英国、1793・1834、国内用に留保した全品種。 [*Standard Library Cyclopaedia*「Glass」pp. 74–75][UK] | 407,203 → 374,351 cwt（1793 年は約 20.69 kt、1834 年は約 19.02 kt） | 1793 年は 1801 年 GB 人口を代理として **約 1.97**。1834 年は UK 人口で **約 0.77**（GB 人口で割った感度は約 1.12）。課税域と人口の境界に不確かさがある。 [英国 1861 年人口表][GB] [1911 年人口速報、表 O][UKPOP] |
| UK、1841・1843、品種別の課税数量。 [*Standard Library Cyclopaedia* p. 75、1841–43 年表][UK] | 165,389／501,194／97,523 cwt、152,299／336,014／85,157 cwt | **0.31／0.95／0.19**、**0.29／0.64／0.16**（1841 年 UK 約 2,673 万人、1843 年は 1841・1851 年の間の約 2,686 万人）。 [1911 年人口速報、表 O][UKPOP] |
| 米国、1880・1899・1925、国内生産。 [Weeks pp. 10–11][W] [1900 年 Census p. 966][C00] [BLS 441 pp. 18–19、Value of Output・表 12][BLS] | 1880 年窓 1,864,734 箱。1899 年窓 4,341,282 箱、瓶・壺 778 万 gross、プレス・吹き物 3.60 億点。1925 年は 1,134.3 万箱、2,604.4 万 gross、19.63 億点。 | **1.08／未確認／未確認**、**1.65／5.15／0.94**、**2.84／11.34／3.39**。1 箱＝50 ft²、厚さ 2.5 mm・密度 2,500 kg/m³、1 gross＝144 点、瓶・壺 0.35 kg/点、プレス・吹き物 0.20 kg/点は換算の仮定（原表は面積・個数）。人口は約 5,019 万／7,621 万（1900 年を代理）／1 億 1,583 万人。 [1960 年 Census p. 3、表 1][USPOP] [米国 Census HS-1][HS1] |

初期の D₀ 案は英国の 1794 年頃の約 1.9–2.0 kg/人・年と、重課税下の 1816–43 年の約 1.0–1.5 の間に置いた。英国で見える瓶の比重と窓・フリントの比率を参考にした配分で、米国の工業化後は桁の比較に使う。瓶の再使用は新品の購入量を減らし、割れた瓶の再溶融は新品の原料を減らす。

### 名目価格

英貨は £1＝20s.＝240d.＝800 銀。以下の米ドルは 1£＝4.8665 米ドルの金平価で比較用に換算した。各年の実勢為替・購買力の補正はしていない。 [BAL7b §2](../economy/BAL7b.md#2-工業化前概ね-17501810-年の一次史料調査と換算) [米造幣局 *Report of the Director of the Mint*、1900 年、London exchange at par 欄][MINT]

| 年・市場、原表・本文 | 原単位での名目値 | 銀/kg [推算] |
|---|---|---:|
| 英国、1845 年、Peel の供給契約の例。 [Hansard 1845-02-14、cols. 488–490][H45] | 課税込 1s./ft²、業者の無税見積 3–4d./ft² | **68.89／17.22–22.96**（厚さ 2.5 mm なら 0.5806 kg/ft²。見積は実際の廃税後取引に相当する観測ではない） |
| ベルギー、1853 年の議会発言にある窓ガラスの例。 [Hansard 1853-03-03、cols. 1007–1008][H53] | 産地で 13s./100 ft²、100 ft² の正味重量約 1 cwt。英国関税 3s. 6d./cwt | **10.24**（産地）、**12.99**（関税込み、運賃別） |
| 米国、1899 → 1914 年の製品単位価額。 [BLS 441 p. 19 表 12][BLS] | 窓 2.50 → 2.18 米ドル/箱、瓶・壺 2.79 → 2.70 米ドル/gross、プレス・吹き物 4.74 → 4.33 米ドル/100 点 | **14.16 → 12.34**、**9.10 → 8.81**、**38.96 → 35.59**（数量表の重量仮定。品種・厚さの構成変化を含む） |

P₀ の 20 銀/kg は 1845 年の無税窓の見積の中ほどを丸めた共通基準。瓶のみで開始する場合は 10、良質な窓・器を多く含む場合は 30 銀/kg も比較する。出荷等級ごとの継続した同一仕様・同一市場の価格系列は未確認。

### 在来の費用とソーダ灰の置き換え

- **史料の費用。** Marinha Grande の 1859 年政府調査、p. 127 の窓ガラス 1,000 kg の表は燃料の搬入・調製 3,850 réis、原料 25,040 réis、労務 27,985 réis、設備・るつぼ等 3,100 réis、計約 59,975 réis（約 60 réis/kg、展板窯出口）。薪の伐採権の優遇があり、燃料の買値や営業費を含む一般原価には移せない。p. 128 のクリスタルは約 100 réis/kg（研磨・荷造り前）。Weeks の米国 1880 年集計は材料約 803 万＋賃金 914 万に対して生産額 2,115 万米ドル（約 81%）。工場間の費用分布・資本費・粗利は未確認。 [ポルトガル政府調査 pp. 122・127–129][PT] [Weeks 送付状 p. x、pp. 1–2・9][W]
- **暫定費用帯の照合。** 1 kg の普通品に下記の平均ソーダ原単位 0.1245 kg を当てると 8.81 銀、石炭 5.3 kg は 1.17 銀、8 人日で 0.40 t 造る労務は 2.00 銀/kg。これに砂・石灰石・他の融剤・るつぼ・運送を加える。カレットなしの CER1a の配合ならソーダだけで 15.73 銀/kg（全原料の既知分と燃料で 16.91 銀/kg、砂・人件費等を足す前）。上位の費用は小口・破損・高い到着原価で増える。13–27 はこの振れを含む仮の帯で、上下限の実測分位はない。1 工房 0.40 t/操業日×240 日＝96 t/年は、るつぼ 6 個×0.15 t を約 2.25 日で使う小規模案。240 日は年換算用の仮定。 [CER1a §6.1](CER1a.md#61-ソーダ石灰ガラス-1-t) [経済設定](../../data/economy/config.toml)
- **純ソーダ灰への配分 [暫定]。** 現行 0.41 kg/人・年は木灰系も含む固定アルカリのソーダ当量から設定した値。ガラス 1.60 × 新原料の純ソーダ 0.22231 ×（1−カレット 20%）×（炭酸ソーダで賄うガラス等価の割合 70%）＝**0.1992 kg/人・年（約 49%）**。残りは **0.2108 kg/人・年**（石けん・洗浄・その他の固定アルカリ需要を合わせた残差）。70% は台帳から測った用途比率ではない。カリ・海草灰、ソーダ灰、硫酸塩が品種と時期で混在する。割合 50–90% ならガラス分 0.142–0.256（現行の約 35–62%）。人口 3 万の基準ではガラス分約 5.98 t/年、残り約 6.32 t/年、合計 12.30 t/年。 [BAL7b §3](../economy/BAL7b.md#3-工業化前の一人あたり需要量と-p7-市場曲線との整合) [CER1a §2.1・§6.3](CER1a.md#21-ガラス) [Weeks pp. 30–33、Use of Salt-Cake 等][W]
- **計上。** 初期化時にガラス相当分を既存 D₀ から差し引く。同じ日の実際の仕入れ（確定発注・加工原料の純分）を買い手側に一度だけ足す。以後の仕入れは稼働・採用配合・手持ち在庫・到着量から決まる。プレイヤー製ガラスが在来の出荷を置換した分や、工房が在庫・自製原料を使った分には新規の都市買い注文を起こさない。品種比率・歩留りを実装する際は現物ロットから収支を取る。70% を純ソーダ配合にそのまま掛けて残りのアルカリを消さない。域外市場の 500 t/年は既存の基準のままとし、都市配分から域外の内訳を逆算しない。 [CER1a 決定 3](CER1a.md#決定) [ECON1b §1–2](../economy/ECON1b.md)

## 3. ガラス窯の史料と原単位

石炭 25.8、木材 15.6 MJ/kg は現行のゲーム内低位発熱量。含水木材や炭種の史料値に掛けたエネルギーは比較用。ガラスの分母は、溶融ガラス、筒、徐冷後の瓶など、出典に合わせた。 [燃料の設定](../../data/process/parameters.toml)

| 窯・史料の位置 | 大きさ・日産・人員 | 燃料原単位 [史料／推算] |
|---|---|---|
| 旧式英国石炭直焚きるつぼ窯の回顧。 [Marson 第 VIII 章 pp. 43–48、IX 章 pp. 69–70][MAR] | 6・10・12 るつぼ型。12 個×直径 38 in（0.97 m）、約 15 cwt/個（0.762 t/個）の例は **約 9.14 t 保有**、7–8 long ton/週の溶融は **1.02–1.16 t/暦日**。石炭投入と火床を担う火夫の記述あり。窯単体の総人員未確認。 | 最良燃料 40 long ton/週、**5.00–5.71 t石炭/t溶融ガラス**（比較 129–147 GJ/t）。 |
| ポルトガル Marinha Grande、1859 年、薪直焚き。 [政府調査 pp. 74–76・117・127–129][PT] | 聴取時の窯は 6 作業口・8 るつぼ。板ガラスの技術責任者報告は 24 時間当たり 900–1,050 の筒ガラス（p. 117 の製品側単位省略）。p. 127 の費用表は製品 1,000 **kg** 基準。焼成係、灰出し係、配合係、展板係の作業を記録。事業所全体の販売可能量は委員会の見積で約 300 t/年。 | p. 127 で **7.0 t薪/t窓ガラス**、p. 128 のクリスタルは **6.0 t/t**。p. 117 の薪 7.6–7.8 t/24 h は乾燥の悪い薪。製品側単位を補って割る場合は [推算] の域を出ないため、燃料原単位は重量が明記された p. 127–128 を使う。 |
| 初期 Siemens 蓄熱式連続タンク、英国 1875 年・瓶・2 交替。 [Weeks pp. 37–39、5 週表 pp. 38（PDF 46 頁）][W] | 各週の瓶持出 51,828／54,600／52,416／56,364／62,008 lb、**23.5–28.1 t/週、3.36–4.02 t/暦日**。表の chair は週・全交替合計 40–49 の成形作業枠。人員の実数は未確認。本文の「半分」は溶融人員の比較主張で、全工程の人員は含まない。 | 発生炉だけ **1.26–1.75 t石炭/t瓶**、付帯窯込み **1.79–2.27**。5 週合計の比は 1.47／1.98。原表の Producers および Total 列を Bottles Drawn の Weight で割った。原表右端の long ton 当たり欄に小差があり、CER1a の全燃料下端 1.806 は 3 月 19 日、最小は 3 月 12 日の 1.788。 |
| 同時期の Siemens の別報告と大きさ。 [Weeks pp. 38–39、本文・図 1–2][W] [1900 年 Census pp. 966–967、窯能力表][C00] | 当時の稼働例は 4–32 取出口（図は窓ガラス用 4–6 口）。1900 年米国の窓用はタンク 36 基で 1,327 るつぼ相当（平均 36.9 相当/基）、るつぼ炉 129 基で 1,102 個（8.5 個/基）。換算容量であり、各炉の重量や日産は別。 | 大型瓶炉の良条件を Siemens は **1.0 t褐炭/t瓶＝0.50 t石炭相当/t瓶** と報告（成形・徐冷込み）。英国 5 週の別操業例や平均値への外挿には使わない。 |

人員の比較点は 1880 年米国の全ガラス 24,177 人・211 事業所・348 炉（約 115 人/事業所、全炉単純割で約 69 人/炉）。全事業所の役割・大小・休止炉を含む。BLS の手作業の観察では、瓶は通常 7 人/組、プレス食器は通常技能者 3 人と補助 2 人以上。瓶の組は後年の米国例で、Siemens 工場の全人員の推算には使わない。CER1d の小工房 8 人日は一組と燃焼・調合・荷役の仮定であり、英国タンクの chair を人数とみなした値ではない。 [Weeks pp. 1–2・6–8][W] [米 BLS 441 pp. 30–31・89][BLS]

## 4. 石灰の用途・価格・在来窯

| 地域・年、原表の位置 | 建設／農業／残余の元数量 | kg/人・年 [推算] |
|---|---|---|
| 米国 1906 年の製造、Eckel p. 987 の用途表（short ton、1 short ton＝907.185 kg） | 2,506,452／300,024／391,278 short ton。残余には製紙・化学・製糖・ガラス等と消石灰・粉砕品の用途未分離分を含む。総計 3,197,754。 | **26.61／3.19／4.15、総計 33.95**（8,545 万人）。 [USGS 1906、p. 987][L06] [米国 Census HS-1][HS1] |
| 米国 1919 年の販売、USGS p. 77a の用途表 | 1,191,434／438,632／1,700,281 short ton。残余中の用途明示の工業 1,221,860 short ton（化学・紙・ガラス・砂糖・皮なめし・冶金）。総計 3,330,347。 | **10.34／3.81／14.76、総計 28.91**（1 億 451 万人）。用途明示の工業だけで **10.61**。 [USGS 1919、p. 77a][L19] [米国 Census HS-1][HS1] |

両年とも総重量には消石灰が含まれ、最終用途別の生石灰純分に変換する情報は揃わない。建設向け比率の差には用途区分の違いもある。18 世紀の全国一人当たりの用途別消費は未確認。初期 D₀ の建設 6・農業 3・工業 1 は、建設でモルタル・塗り・白塗りが主体、化学・紙・冶金の工業用はまだ少ない都市の仮定。農業の購入は都市が集荷する周辺需要で、採石した炭酸塩をそのまま使う土壌改良や、すでに自家焼成した石灰を除く。地方の農業用の売買は Young が記録する。 [Young 1793、pp. 31–37][Y]

- **価格。** Sussex の船着き窯では 6d./bushel、1792 年 50s./100 bushels（6d./bushel）、1793 年 £2 14s. 2d./100 bushels（6.50d./bushel）。現地の重量未確認なので 30 kg/bushel と仮定すると **0.67 → 0.72 銀/kg**、25–40 kg の感度は約 **0.50–0.87**。Delphi 1903 年は積込渡し 13 米セント/70 lb bushel、申告製造費 約 7½ セント/同（約 **0.67／0.39 銀/kg**、費用は売値の約 58%）。USGS の米国平均単位価額は 1905 → 1906 年 3.67 → 3.90 米ドル/short ton（**0.67 → 0.71 銀/kg**）。1919 年は 8.84 米ドル/short ton（同じ金平価で機械的に換算した比較値 **1.60 銀/kg**、為替・購買力は補正なし）。0.65 銀/kg は Sussex の比較帯内の試作値。 [Young pp. 32–33][Y] [Blatchley 1903、pp. 231–232][BL] [USGS 1906、p. 985][L06] [USGS 1919、p. 77a][L19]
- **能力と人員。** Sussex の混合装入の連続窯は石の容積 1,200 bushels、全稼働で石灰 300 bushels/日（30 kg/bu を仮定すると **約 9 t/日**）、Hastings の業者は 1788–93 年 60,000–103,000 bushels/年（1,800–3,090 t/年の試算、事業所単位）。Indiana の間欠 pot kiln は 1,000–1,200 bushels/回、装入 1 日＋焚き 2.5–3 日＋払出し 1–2 日（同じ重量仮定で **約 5–8 t/暦日**）。Delphi の連続窯は内径 7 ft、225 bushels/日・基、同地の 70 lb/bu で **7.14 t/日・基**。火夫は計 2 人/窯、3 窯と採石で繁忙期 35 人。 [Young pp. 32–33][Y] [Blatchley pp. 228・230–232][BL]
- **暫定費用帯。** 小型窯 2.5 t/操業日×240 日＝600 t/年を初期都市の K の規模と照合。純石灰石 1.785 kg/kg×0.08＝0.143 銀/kg、石炭 0.45×0.22＝0.099、労務 2–4 人日×100 銀/2,500 kg＝0.08–0.16。小計 0.32–0.40 銀/kg に、原石の品位・採石と選別、歩留り、窯材、荷姿・運賃の差が乗る。0.455–0.845 銀/kg は到着費の仮の帯で、石灰石の調達価格に採石費が含まれる場合は重ねない。 [CER1a §2.2・§6](CER1a.md#22-石灰とセメント) [工業価格](../../data/industry/costs.toml) [経済設定](../../data/economy/config.toml)

### 焼成石灰 1 t 当たりの燃料

| 方式・原表の位置 | 史料原単位と換算 |
|---|---|
| 間欠・薪の flame/pot kiln。 [Young pp. 33–37][Y] [Blatchley pp. 228・234][BL] | p. 228 は間欠窯の運転日数、個別の薪重量は未確認。p. 234 所引の 1875 年 Indiana は間欠・連続窯混在で 12,260 cord/617,000 bushels。30 kg/bu、1.2 t薪/cord を仮定すると **0.79 t薪/t焼成石灰**。cord は積み容積で樹種・水分に依存。 |
| 混合装入の連続縦窯。 [Young p. 32][Y] [*Scientific American Supplement* No. 360、「A Farmer’s Lime Kiln」、使用者の報告][K82] [CER1a §2.2](CER1a.md#22-石灰とセメント) | Sussex の chaldron は装入時の体積で換算保留。米国の石炭例は ¾ ton/100 bushels、外寸 13 ft 四方×高さ 25 ft、100 bushels/24 h（仮定の重量で約 3 t/日）。米 short ton・30 kg/bu と仮定して **0.23 t石炭/t**。Solvay 1874 年の 0.116 tコークス/t石灰石は純石灰石の完全焼成で **0.207 tコークス/t生石灰**（5.84 GJ/t、現行 28.2 MJ/kg コークス）。後者は工程専用窯の比較点。 |
| 外焚き連続縦窯、NBS Emley の 1911 年前後の実地試験。 [NBS T16 pp. 53–67、p. 66 Summary of Heat Balances の Actual・Capacity 行][N] | 自然通風は 2.92 lb石灰/lb石炭当量 → **0.342 t/t**、11.7 short ton/日（10.6 t/日）。強制＋誘引通風は 4.29 → **0.233 t/t**、12.6 short ton/日（11.4 t/日）。発生炉ガス型は 3.27 → **0.306 t/t**、10.4 short ton/日（9.4 t/日）。動力・蒸気を含む熱勘定の境界は原表の列に従う。 |
| 外焚き連続縦窯・薪、同 NBS の工場申告。 [NBS T16 pp. 117–118・124–125][N] | **0.5 cord/short ton**＝0.551 cord/t。1.2 t薪/cord の仮定で **0.66 t薪/t**。11–12 short ton/日（約 10–11 t/日）。 |
| 回転窯・発生炉ガス、NBS p. 66 の Plant 1。 [NBS T16 pp. 53–56・66][N] | 方解石は 4.10 lb製品/lb石炭当量 → **0.244 t/t**（31.5 short ton/日＝28.6 t/日）。暖機・石の入荷制約下の測定で、ボイラー側の燃料も表に含む。CER1d 後の比較。 |
| 米 1906 年の全国単一燃料の集計、窯形の内訳なし。 [USGS 1906、p. 988 の燃料表][L06] | 石炭 357,735/1,150,220＝**0.311 t/t**、コークス 2,160/9,889＝**0.218 t/t**（原報の原単位欄は 0.219）、薪 412,359 cord/921,073 short ton＝**0.493 cord/t**。同種燃料の工場平均を特定の窯形へ割り当てない。 |

## 5. 立地と CER1d の照らし合わせ

- **ガラス。** Weeks は Pittsburgh で近隣の豊富な石炭が立地を誘い、Juniata 等から適合する砂が入ったと記す。英国ソーダは Lancashire・Tyne に集中し、Lancashire は塩・米国市場への輸出・一部需要地への近さで有利だった。Bremner は Leith の瓶窯の衰退を北イングランドの安い燃料と比較。Marinha Grande では Barrosa の砂と Leiria の林の松薪が近く、安い薪が輸送の不利を補った。 [Weeks pp. 28–29・32–37][W] [Bremner 1869「Manufactures in Glass」Leith の段落][BR] [ポルトガル政府調査 pp. 74–75・117・121–122][PT]
- **石灰。** Sussex は Beachy Head の白亜を小帆船で Bexhill・Hastings・Rye に運び、北東部等の石炭を焚き、農家が港の窯で積んだ。Ashburnham は林の枝薪と地元の石。Indiana は石材の周辺に需要が重なる地域で石炭の搬入と石灰の出荷運賃が障害となる例を記録する。同じ燃料調達条件なら、純石灰石 1.785 t を需要地に運ぶ代わりに産地で焼いて生石灰 1 t を運ぶと固形貨物 0.785 t/t が減る。燃料の搬入、消化する水の調達、乾燥保管、港湾運賃で都市・港の窯も成立する。 [Young pp. 31–37][Y] [Blatchley pp. 219–220・230–232][BL]

| 項目 | 比較用の CER1d 値 [暫定] | 実装時に照合するもの |
|---|---|---|
| るつぼ窯 | **石炭 5.3 t/t 溶融品**、薪の枝は **7.0 t/t 展板品**を比較。小工房 0.40 t/操業日。 | 旧英国の溶融 5.00–5.71、Marinha Grande の薪 7.0。成形・徐冷を別に計算する場合は、そこまで含む原単位を燃料入口へ重ねない。 |
| 蓄熱タンク | **石炭 1.47 t/t 瓶**（発生炉だけ）または **1.98 t/t 瓶**（全燃料の同じケース）。良条件ケース **0.50 t石炭相当/t瓶**（全燃料）、3.4–4.0 t/暦日は英国例の規模。 | 同一製品境界で比較。低稼働・始動炉の固定熱、熱回収度、カレットと販売可能品の歩留りを区別。燃料の原単位を燃料入力として適用する場合は、追加の炉効率で割らない。 |
| 小型石灰窯 | 間欠の試作 **0.45 t石炭/t**（0.35–0.60）または **0.85 t薪/t**、連続外焚き **0.31 t石炭/t**（0.23–0.34）、混合装入コークスの比較 **0.21 t/t**。 | 間欠の石炭値は再加熱の負担を含む仮定で同時代実測は未確認。石灰石 1.785 t → 生石灰 1 t＋CO₂ 0.785 t の純原料収支、未焼成分・水分・燃料当量を比較。低発熱量換算で試作は石炭 11.6、薪 13.3、連続石炭 8.0、コークス 5.9 GJ/t。 |
| 市場と原料 | 初日は §1 の D₀・P₀・K。ガラス分 0.1992 kg/人・年を既存ソーダ需要から移す。 | 販売なしで p＝P₀・S＝D₀。少量販売、在来休止、30% カレット、工房の原料欠品、プレイヤー品の置換で購入と在庫を追う。在来・プレイヤーのガラスとソーダを同じ取引で重ねて数えない。 |
| 立地 rank | CER1a §7 の枠 2 → 枠 5 の 600 km、純砂・無カレットの同一輸送条件なら石炭の境は **1.286 t/t**。 | 初期の 5.3 あるいは英国タンク全燃料の 1.98 は燃料側、Siemens 良条件の 0.50 なら砂側。同組成の 30% カレットを枠 5 で回収する同条件の境は約 1.50。到着ソーダ価格・燃料の種別・製品の運賃と破損・砂の選別を加え、境の両側を同じ品質の製品で比較。 |

以上は参照資料の換算と試作案。費用や立地が目標に合うよう史料の数値を変えていない。製品品位・用途と出典は [LEDGER1b](../core/LEDGER1b.md) の別項目として管理する想定。調査した数値は設定・台帳には登録していない。

## 6. 出典の利用条件

- **米国政府資料。** Census・BLS・NBS・USGS・米造幣局が作成した統計・報告の数値を参照。米国では公有。業者の図版や第三者の翻刻は取り込まない。 [NIST 利用条件](https://www.nist.gov/nist-research-library/library-faqs) [USGS 利用条件](https://www.usgs.gov/faqs/are-usgs-reportspublications-copyrighted) [米国著作権法 §105](https://www.copyright.gov/title17/92chap1.html#105)
- **英国議会資料。** 出典表記は UK Parliament, Hansard。公開の議会資料は Open Parliament Licence v3.0 の対象で商用利用可、出典とライセンスの表示が条件。Contains Parliamentary information licensed under the Open Parliament Licence v3.0. [議会の著作権表示](https://www.parliament.uk/copyright/) [Open Parliament Licence v3.0](https://www.parliament.uk/site-information/copyright-parliament/open-parliament-licence/)
- **歴史刊行物。** Young 1793、1861・1911 年英人口集計、19 世紀 *Standard Library Cyclopaedia*・ポルトガル政府調査・Bremner・*Scientific American Supplement*、1903 年 Blatchley、1919 年版 Marson は米国の保護期間が満了した原刊の数値・事実を参照。Marson の電子版の表示も米国で公有。地域別の追加条件と、現代の翻刻・スキャンや挿図の再配布許諾は未確認のため、原版画像・全文・現代注釈は収録しない。 [Library of Congress の著作権案内](https://www.loc.gov/legal/security-copyright-and-privacy/understanding-copyright/) [ポルトガル報告の原刊の表示](https://commons.wikimedia.org/wiki/File:Relatorio_sobre_a_F%C3%A1brica_Nacional_de_Vidros_da_Marinha_Grande_..._(IA_relatoriosobrefa00alme).pdf) [Marson の表示](https://www.gutenberg.org/ebooks/63421)
- **未確認で除外。** Marinha Grande の 19 世紀末の炉を扱う Schultz Loup ほかの公開抄録は、現代論文の再利用条件と引用元の工場原簿を確認できなかったため、原単位の根拠から外した。木焚きは 1859 年の政府調査を使用。 [論文の公開ページ](https://www.sciencedirect.com/science/article/abs/pii/S1296207408001003)

[W]: https://www2.census.gov/library/publications/decennial/1880/vol-02-manufactures/1880_v2-22.pdf "J. D. Weeks, Report on the Manufacture of Glass, Tenth Census, 1880."
[C00]: https://www2.census.gov/library/publications/decennial/1900/volume-9/volume-9-p10.pdf "Twelfth Census, Manufactures, Glass, 1900."
[BLS]: https://fraser.stlouisfed.org/files/docs/publications/bls/bls_0441_1927.pdf "BLS Bulletin 441, Productivity of Labor in the Glass Industry, 1927."
[H30]: https://api.parliament.uk/historic-hansard/commons/1830/mar/25/injudicious-taxation
[H45]: https://api.parliament.uk/historic-hansard/commons/1845/feb/14/financial-statement-the-budget
[H53]: https://api.parliament.uk/historic-hansard/commons/1853/mar/03/import-duties
[UK]: https://archive.org/details/cu31924101156986 "Standard Library Cyclopaedia, Glass."
[GB]: https://upload.wikimedia.org/wikipedia/commons/1/17/Census_of_England_and_Wales_for_the_year_1861_-_population_tables_%28IA_b24751261_0003%29.pdf "Census of England and Wales 1861, Population tables, Table 16."
[UKPOP]: https://www.visionofbritain.org/census/EW1911PRE/2 "Census 1911, Preliminary Report, Table O."
[USPOP]: https://www2.census.gov/library/publications/decennial/1960/population-pc-a1/15611126ch1.pdf "United States Census of Population 1960, Table 1."
[HS1]: https://www2.census.gov/about/history/agency-history/innovations/data-collection/pop-clock/statab-hs-01.pdf "US Census, Historical Statistics, No. HS-1, Resident population."
[MINT]: https://fraser.stlouisfed.org/files/docs/publications/treasar/pages/59129_1900-1904.pdf "U.S. Mint, Reports of the Director of the Mint, 1900–1904."
[PT]: https://archive.org/download/relatoriosobrefa00alme/relatoriosobrefa00alme.pdf "Sebastião Bettamio de Almeida et al., Relatorio sobre a Fábrica Nacional de Vidros da Marinha Grande (1859 inquiry)."
[MAR]: https://dev.gutenberg.org/cache/epub/63421/pg63421-images.html "Percival Marson, Glass and Glass Manufacture, 1919 reprint."
[BR]: https://electricscotland.com/history/industrial/industry18.htm "David Bremner, The Industries of Scotland, Manufactures in Glass, 1869."
[Y]: https://gredos.usal.es/bitstream/handle/10366/125637/SC_Young_General_View_of_the_Agriculture_of_the_County_of_Sussex_1793.pdf?isAllowed=y&sequence=2 "Rev. Arthur Young, General View of the Agriculture of the County of Sussex, 1793."
[BL]: https://scholarworks.iu.edu/iuswrrest/api/core/bitstreams/8f838493-9c75-4a7c-8ffc-6e25c4cf2c51/content "W. S. Blatchley, The Lime Industry in Indiana, State Geologist Annual Report 1903."
[K82]: https://www.gutenberg.org/cache/epub/8559/pg8559.html.utf8 "Scientific American Supplement No. 360, A Farmer’s Lime Kiln, 1882."
[N]: https://nvlpubs.nist.gov/nistpubs/nbstechnologic/nbstechnologicpaperT16.pdf "W. E. Emley, Manufacture of Lime, Technologic Papers of the Bureau of Standards No. 16, 1913."
[L06]: https://quarriesandbeyond.org/articles_and_books/usgs_min_res_us/min_res_us_1906/usgs_mineral_resources_1906_lime_and_sandlime_brick.pdf "E. C. Eckel, Lime and Sand-Lime Brick, USGS Mineral Resources 1906, pp. 985–991."
[L19]: https://apps.usgs.gov/minerals-information-archives/mineral-resources-1893-1933/mr-1919-metals.pdf "USGS Mineral Resources 1919, Summary, Lime sold by uses, p. 77a."
