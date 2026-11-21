# LIME1a — 石灰結合材の公開データと CER1b-2 案

調査日 2026-11-21。気硬性石灰と天然水硬性石灰を、焼成から供試体の比較まで扱う。数値には原報の測定・評価・推算・史料集計の別を示した。実装案と時間の暫定値は採用前。ガラスの先例は作業ツリーの起点 2b84eef に含まれていないため、CER1b-1 の実装コミット 5366e8a から文書を参照した。 [CER1 設計、決定3・4](../design/cer1-ceramics.md) [CER1a、§1・§2.2・§3.2](CER1a.md) [MET1b-1](MET1b-1.md) [LEDGER1b](../core/LEDGER1b.md)

## 1. 焼成、焼き過ぎ、水硬性相

- **熱化学 [評価＋推算]**。USGS B2131 の方解石・CaO・CO₂の個別相表（印刷 p.268・182・181、PDF p.274・188・187、生成 ΔH° は kJ/mol）から、CaCO₃(s) → CaO(s)＋CO₂(g) は 298.15 K、1 bar で約 **＋178.8 kJ/mol**。純方解石 1 kg の完全分解で CaO 約0.560 kg、CO₂ 約0.440 kg。反応温度での熱は顕熱を含め MET1b-1 の出典と温度範囲を継承する。局所の CO₂ 分圧と平衡分解圧を比較する。方解石表の上限 1,200 K を超える条件では MET1b-1 と同じ上限処理が成立するときに限り平衡側を省略できる。この扱いで反応が瞬時に完了したことにはしない。 [Robie & Hemingway、USGS B2131](https://pubs.usgs.gov/bul/2131/report.pdf)
- **分解速度 [実測系列]**。Li・Wang・Li (2022) の微小流動層熱天秤、Fig. 2a、3、4 と Table 2（横軸 s、縦軸転化率、粒径 μm、℃、CO₂ vol%）。常圧、60–70 mg の石灰石を予熱した流動砂へ投入。N₂中の150 μm で約90%に達する時間は、750/800/850/900/920 ℃で **54/25/15/8/6 s**（§2.2 の本文値）。900 ℃・同粒径で CO₂ 0 vol% は約11 s でほぼ全量、30 vol% は80 s でも約70%。900 ℃・0 vol% で1,250 μm は80 s で約90%。Table 1 はモデル係数、Table 2 は試験条件。図を使うなら実測マーカーと計算線を識別する。装置内の熱・物質移動が速い系列なので、るつぼの静置層や塊石へ秒数を移さない。 [Li ほか、§2.2–2.4・Tables 1–2、CC BY 4.0](https://doi.org/10.3390/catal12121661)
- **塊石と死焼 [実測＋原著者の解釈]**。Zhu ほか (2023) §3.4、Tables 2–3、Figs. 6–9。約20 mm の砕石を約1 kgずつ、1,050 ℃で4 h・5 h保持し、焼成品を粉砕して150 μm ふるい通過分を消化試験。Table 3 の20→60 ℃到達時間は MD が **26→48 s**、XCC が **29→16 s**、BYS が **未到達→152 s**（6 h 焼成で61 s）。同じ温度で長く焼いても反応性の変化の向きは石種で異なり、著者は焼結と焼け残りで説明する。この表の測定量は消化の温度応答。分解率を逆算するには重量減や残存炭酸塩の測定も要る。Lezzerini ほか (2024) Fig. 9（分解率%、温度 ℃、保持時間 h）は純炭酸塩粉で900 ℃・3 hからほぼ全分解と報告。Figs. 11–12 は高温側の焼成品で粒成長、消化時の温度低下を示す。 [Zhu ほか、CC BY 4.0](https://doi.org/10.3390/min13091201) [Lezzerini ほか、CC BY 4.0](https://doi.org/10.1007/s10973-024-13484-y)
- **水硬性相 [実測・半定量]**。Kang ほか (2019) §3.2.1、Tables 1–2、Fig. 4。電気炉1,200 ℃・48 h、昇温10 ℃/min。原石 LS_W / LS_I は焼成品の結晶相が CaO のみ、珪質・粘土鉱物を含む LS_G / LS_B の焼成品 QL_G / QL_B は、報告されたXRD相のうち **C₂S 14.6 / 32.1 mass%**。原石の酸化物換算 SiO₂ は2.33 / 12.49 mass%、Al₂O₃ は0.19 / 1.69 mass%。例えば LS_G の灼熱減量42.60%をそのまま引くと、100 g 原石に含まれる SiO₂ から作れる C₂S は最大約6.7 g、焼成品57.4 gの約12%。XRD の比率を全質量へ直結させると Si が足りないため、検出相と量の桁の照合に使う。別系統の石灰石＋カリ長石では、1,000 ℃・3 h の K1/K2（長石:石灰石の質量比1:9/2:8）で C₂S が17.6/28.4、ゲーレナイト C₂AS が3.3/10.1 mass%（半定量 XRD、Table 2）。Al を含む相が生成する例であり、天然の粘土質原料への係数の転用には追加検証が要る。 [Kang ほか、CC BY 4.0](https://doi.org/10.3390/su11195169) [石灰石＋カリ長石試験、Tables 1–2、CC BY 4.0](https://doi.org/10.3390/app13042412)
- **比較参照**。Válek ほか (2014) は SiO₂ 8.7、CaO 45 mass% の単一原石で850–1,200 ℃を試し、原石について1,000–1,100 ℃を推奨。プラハの Kozlovcev・Přikryl (2015) は Table 4（p.14、相の相対半定量%、850–1,200 ℃）と Fig. 11（p.13）に粒度別の結果を示す。より粗い1.25–3 mm の枝と200 μm 以下の枝、ゲーレナイト・フェライト・アルミン酸カルシウム等の検出を比較できる。両資料とも配布用の係数や数表には採らない。 [Válek ほかの機関記録・権利表示](https://iris.unimore.it/handle/11380/1315685) [Kozlovcev & Přikryl 原報](https://doi.org/10.3989/mc.2015.06314)

## 2. 消化

**CaO(s)＋H₂O(l) → Ca(OH)₂(s) [評価＋推算]**。USGS B2131 の CaO p.182、ポルトランダイト p.183、液体水 p.16（PDF p.188、189、22）の298.15 Kの生成 ΔH° は順に −635.1、−986.1、−285.8 kJ/mol。差は **−65.2 kJ/mol CaO**（放熱約1.16 MJ/kg CaO）。原表の式量56.077、18.015、74.093 g/molから、純CaO 1 kgに結合する水は **0.321 kg**、固体の生成物は約1.321 kg。仕込む水は結合水、残る水、蒸発分を含む。温度を計算する場合は試料・水・容器の顕熱と熱損失、蒸発潜熱を計上する。 [USGS B2131、上記の個別相表と水の評価表](https://pubs.usgs.gov/bul/2131/report.pdf)

**試験時間 [実測]**。Vola ほか (2023) §3.12、Fig. 7・本文。粉末150 g、水600 mL、初温20 ℃のデュワー試験で、高Ca石灰の t₆₀ は焼成温度1,050 ℃で0.3–4.9 min、1,150 ℃で0.5–15.8 min（平均1.2/4.0 min）。Kang ほか (2019) §3.2.3・§4.3、Fig. 5 は試料1 gと水5 g、20 ℃等温、発熱速度 mW/g・積算 J/g。CaO主体の2試料は約4 hで1,000–1,050 J/gに漸近、C₂Sを含む2試料の収束は約8 hと48 h。t₆₀、発熱の収束、残存 CaO の反応率には別の観測を持たせる。 [Vola ほか、CC BY 4.0](https://doi.org/10.3390/min13121500) [Kang ほか、CC BY 4.0](https://doi.org/10.3390/su11195169)

## 3. 固まり方と水硬率

- **空気中 [実測]**。Oliveira ほか (2021) §2、Table 1 配合、Table 2・Fig. 5 炭酸化深さ（mm）。気硬性石灰:水:骨材＝1:1.3:3（体積比）、円柱の径36–150 mm、高さは径の2倍、3日封型後に20 ℃・RH60%・環境CO₂。径36–37 mmの S.A は材齢10/21/90日で指示薬による前線が約 **3.9/6.0/12.3 mm**。同じ10日で径86 mmは約1.8 mm。別試験の厚さ8 mm・径38 mmの円板（§2.2、Fig. 4）では表面から約2 mmを採取。Table 4 の未正規化の炭酸化率は20 ℃・RH60%・CO₂ **0.035 vol%**で、7/21/28日に **61/76/57%**。RH90%・0.035 vol%で22/100/83%、RH60%・4 vol%で69/66/59%（丸め）。これは別片の熱重量分析であり、28日の低下は原著も予期しなかったと記す。前線深さと局所反応率の同一視、濃度への比例外挿、単一試片の逆反応への読み替えを避ける。 [Oliveira ほか、Tables 1–4、CC BY 4.0](https://www.scielo.br/j/rmat/a/3bNhJSTvhxs7FGsN44ZTmRz/?format=html&lang=pt)
- **空気中の対照 [実測]**。da Silva Munhoz & Ye (2025) Table 1・Fig. 1・Tables 5–6（論文 p.2、3、4、5）。純気硬性の C0L100 は乾燥消石灰131、珪砂1,760、水265 kg/m³。初めの7日はRH95±5%、養生の A/B は約0.04 vol% CO₂で材齢28/91日、C は1 vol%で材齢28日。4×4×16 cm 試験片の割面では A/B の前線を指示薬で読み取れず、C は断面が目視判定上全面炭酸化。圧縮強度の報告値は0.28±0.03 / 0.73±0.05 / 1.00±0.05 MPa。指示薬の読めない深さは欠測とする。現代の方法差の照合用。 [da Silva Munhoz & Ye、CC BY 4.0](https://pure.tudelft.nl/ws/portalfiles/portal/258900983/1-s2.0-S0950061825039029-main.pdf)
- **水中 [史料]**。Vicat（Smith 訳、1837）第I章 §§11–22、印刷 pp.6–11。消化した硬練りのペーストを容器に詰めて浸し、軽度の水硬性は15–20日、水硬性は6–8日、強い水硬性は2–4日で凝結したと分類。富石灰は長期浸漬で凝結せず、水を交換すると溶ける。判定は §20 の貫入・形状保持で、MPa への換算はできない。Gillmore（1886年版、米陸軍工兵、Professional Papers No. 9）§107、pp.71–72にも同様の硬練りペーストの区分がある（強いものは1–4日）。 [Vicat 原典、1837](https://archive.org/details/practicalscienti00vica) [Gillmore 原典、第8版](https://archive.org/details/practicaltreatis00gill_0)
- **組成からの目安 [史料]**。Vicat は §21 に原石の不純物のおおよその比を示し、§22 で成分比から等しい水硬性を断定できないと述べる。Eckel (1905) 印刷 pp.169–173（PDF pp.215–219）は旧水硬率 HI＝(SiO₂＋Al₂O₃)/CaO（Spalding を引用）と、自身の **CI＝(2.8SiO₂＋1.1Al₂O₃＋0.7Fe₂O₃)/(CaO＋1.4MgO)** を区別。入力は同一基準の酸化物 mass%、結果は無次元。Table 74 No. 2 の Metz 石灰で CI ≈0.839、HI ≈0.355。印刷 pp.169–170 の計算例を頁画像と照合した。典型的な水硬性石灰の原石 CI 0.30–1.10（中程度の焼成）は史料上の目安。反応性の異なる珪酸と焼成履歴、遊離CaOを扱うため、CIは実験候補の選定に使い、生成量、凝結の可否、現代の強度等級の決定には使わない。 [Eckel 1905 原典](https://archive.org/details/cementslimesplas00eckeuoft)

## 4. 強度の参照系列

応力の原単位 lb/in²（psi）に 0.006894757 を掛けて MPa に換算した。荷重だけの原表には断面積の確認が要る。配合比の基準、材齢の起点、試験片、養生、負荷方法をキーにする。

| 出典と位置 | 配合・試験・養生 | 原報の値と SI 換算 |
|---|---|---|
| Johnson (1926)、米 NBS T308、pp.243–244・260（PDF pp.5–6・22）、pp.257–259 Figs. 8–10 | 高Caの乾燥消石灰＋Potomac川砂、乾燥質量比。練水はスランプ½ inに合わせる。標準引張ブリケット、24 hで脱型して実験室の棚、各配合・材齢6片。p.260 は材齢ごとに最大だった**異なる配合**。 | 7日 15:85で30.6 psi（0.211 MPa）、28日 20:80で33.0（0.228）、90日 30:70で33.5（0.231）。強度対材齢の一本の曲線にはできない。図は等値線なので原表の点には昇格させない。 [NBS T308](https://nvlpubs.nist.gov/nistpubs/nbstechnologic/nbstechnologicpaperT308.pdf#page=22) |
| Sabin、米陸軍工兵1896年年報 Part V、Appendix LL、pp.2796・2799・2839、Series 72 Table 1、行1・7。Eckel (1905) p.123（PDF p.169）Table 42 に再録 | 生石灰40 lbに水120 lbを加え、数日後に上澄み約40 lbを除いて10メッシュでふるう。両行ともペースト700 g（石灰238 g・水462 g）、標準砂700 g、追加水0 cm³。石灰分:砂は質量比で約1:3、ペースト:砂は1:1。乾燥空気養生、引張各5片。 | 28日46 lbf、3か月47 lbf（平均）。原表の列見出しは Lbs.、Eckel の再録は46/47 psi（0.317/0.324 MPa）。一次資料で断面を確認できるまで荷重を採用候補にし、応力は史料比較に留める。 [米陸軍工兵年報 p.2839](https://books.google.co.jp/books?id=cEUtAAAAIAAJ&pg=PA2839) [Eckel Table 42](https://archive.org/details/cementslimesplas00eckeuoft/page/123/mode/2up) |
| Schoch の集計、Eckel (1905) p.183（PDF p.229）Table 77 | 水硬性石灰:砂1:3、成形から最初の72 hを湿潤空気、その後水中。原表は代表平均と記述。配合比の質量・体積の別、水量・寸法・個別値は転載箇所で未確認。 | 7/28日/1年で、引張64/100/299 psi（0.44/0.69/2.06 MPa）、圧縮356/683/1,920 psi（2.45/4.71/13.24 MPa）。水中強度の桁と材齢差の比較用。 [Eckel Table 77](https://archive.org/details/cementslimesplas00eckeuoft/page/183/mode/2up) |
| Pascal の試験、Beckwith (1873) p.18（PDF p.26）Tables II–III。関連集計は Eckel (1905) pp.183–184 Tables 78–79 | 海水浸漬の Teil 水硬性石灰モルタル。II は石灰:砂3:5（体積）、III は砂1 yd³（空隙33%）に Teil 石灰564½ lb。寸法と練水は該当表で未確認。Eckel の平均には複数の異なる配合が入る。 | II は浸漬15/30/45日で圧縮121.70/184.29/266.77 psi（0.839/1.271/1.839 MPa）。III は45/90/180日/1年で圧縮205.04/259.15/504.24/588.99 psi（1.414/1.787/3.477/4.061 MPa）。 [Beckwith 原表](https://archive.org/details/reportonhydrauli00beck/page/18/mode/2up) [Eckel 集計](https://archive.org/details/cementslimesplas00eckeuoft/page/183/mode/2up) |
| Grant (1880) の試験、Eckel (1905) p.188（PDF p.234）Table 84 | 断面2¼ in²のブリケット、各5片の平均。成形から1年の空中／水中。配合の質量・体積の別と練水は掲載箇所で未確認。 | Lime A、1:3 の引張は空中50、水中68 psi（0.345 / 0.469 MPa）。同一原表の同配合で養生差を確認できる。 [Eckel Table 84](https://archive.org/details/cementslimesplas00eckeuoft/page/188/mode/2up) |

## 5. CER1b-2 の最小モデル案

1. **焼成**。乾いた高Ca方解石のロットと、反応性の Si・Al を持つ低Mgの粘土質石灰石のロットを対象にする。粒径、試料の温度履歴、保持時間、気相の供給・排気から CO₂ 分圧を評価し、平衡の駆動力と有限速度を持つ。初回の定量速度は §1 の微小流動層の実測条件と、同じ原料・装置内で囲める範囲のみに適用。塊石の焼け残りは粒径ごとの収縮核モデルを候補とし、熱・ガス移動と形状を合わせた重量減系列が揃うまで平衡上限を返す。焼き残った CaCO₃、遊離 CaO、焼結した低反応性 CaO、気相へ出た CO₂を個別に計上する。死焼は消化を遅らせる状態として扱い、一定温度で CaO を消去しない。
2. **水硬性相**。Ca、反応性 Si、Al の酸化物換算量と有効な焼成履歴から、C₂S と、確認できた範囲で代表の Al 含有相を配分する。C₂S の化学量論上限は min(遊離CaO mol ÷ 2、反応に参加できる SiO₂ mol)。他相へ配分した Ca・Si・Al を二重に使わず、未反応石英・脱水粘土の残分・粘土由来の水蒸気を追う。上限と実際の生成量を区別し、配分の係数は原料・粒度・焼成・冷却条件が揃う相分析の内側でだけ使う。Bogue 式は用途の異なるポルトランドの式なので適用しない。反応性β型がどれだけ残るかを評価できない条件では、水硬性相量を上限または未評価として返す。相生成エンタルピーを未確認のまま加熱エネルギー総量を確定しない。
3. **消化・養生**。消化は遊離 CaO・水をモルで引き、出典のある試験条件で発熱と残渣を評価する。気硬性は Ca(OH)₂＋CO₂ → CaCO₃＋H₂O として、既知の露出面、表面からの深さ、含水状態、有限な CO₂ 供給で進める。初期候補は Oliveira Table 2 の同径・同養生の経過点を結ぶ前線と、反応量を別に制限するモデル。厚さ依存の検証には幾何上の最大深さを使う。水中の対照は空気との交換と初期溶存無機炭素を指定し、CO₂供給を止めれば新たな気相由来の炭酸化も止まる。水硬性は液水が届く範囲で反応性 C₂S の量に応じて水和し、空中では炭酸化も並行する。例えば **2Ca₂SiO₄＋4H₂O → 3CaO·2SiO₂·3H₂O＋Ca(OH)₂** を元素収支用の代表式とする案。C–S–H の組成は可変であり、この式は簡略化。時間定数の揃わないロットは、水中硬化の見込みと水和量の上限までに留める。浸漬中の溶脱・海水の反応・長期耐久性は別枝。
4. **強度**。引張と圧縮、空中と水中、配合・砂・供試体ごとに原表への対応を用意する。最初は同じ条件での観測点をそのまま返す。連続値が必要なら同一条件・同一系列内で材齢の区分線形補間だけを推算として検証する。NBS p.260 の各点は個別に照合できる。Eckel/Beckwith の水硬性系列は史料の比較として保持し、現行の設計が求める米国政府の試験で材料・供試体・養生との対応を確認するまで、水硬性の数値出力は未評価とする。配合・温湿度・材齢・試験方法の範囲外も値なし。未評価とゼロ強度を別にする。

| 実験台の操作 | 入力、観測、所要時間案 |
|---|---|
| 焼く | ロットを取り分け、粒径・炉の加熱計画・換気を指定。重量減、焼け残り、取り出した生石灰を記録。昇温＋保持＋冷却の実時間。短い流動層の測定は秒〜分、塊石参照の保持4–6 hは炉の試験条件。 |
| 消化する | 水量・初温・待ち時間を指定。温度変化、水の残り、未消化残渣を測る。熱応答の観測は数分、残渣・完了を確認する試験は条件に応じ数時間〜2日。水硬性試料に過剰水を早期に与えた場合は水和にも水を使う。 |
| 練る・成形する | 結合材・砂・水を量り、同一バッチから複数の供試体を成形。調製10分 [暫定]、脱型待ちは選んだ試験の条件（例 NBS は24 h）として材齢に含める。 |
| 養生する | 露出面と寸法、空気・湿潤・浸漬、温湿度、CO₂条件を選ぶ。同一バッチで空中／水中、薄片／厚片を並行できる。材齢7・28・90日などを成形時刻から計り、浸漬歴の系列では浸漬時刻も別に持つ。 |
| 強度を試す | 状態確認と引張・圧縮の破壊試験を分け、結果・荷重・形状を記録。準備を含め1試験10分 [暫定]、別材齢には別片を消費する。 |

MET1b-1・CER1b-1 のロット、測定、リプレイ、操作秒数の境界を踏襲する。RT1 では開始時に試料を確保し、成形・脱型・浸漬の時刻を保存する。養生時間は研究の経過時間に含め、作業員の実働と区別する。検証は Ca・Si・Al・C・H・O、CO₂／水の交換と反応熱の符号、未焼成と死焼、同配合での薄厚・空中水中、加速養生の適用外、材齢外の未評価、破壊試験の二重消費防止、途中保存・分割日送りでの再現性を対象とする。 [研究時間 RT1](../design/research-time.md)

## 6. 利用条件と確認結果

| 原文の所在 | 条件と採録の範囲 |
|---|---|
| USGS FAQ | “USGS-authored or produced data and information are considered to be in the U.S. public domain and can be freely used without permission.” USGS を出典として明記し、USGS自身の評価表を対象にする。B2131のPDFは台帳の SHA-256 と一致。 [USGS 利用条件](https://www.usgs.gov/faqs/are-usgs-reportspublications-copyrighted) |
| NIST Technical Series Publications | “Works authored by NIST employees are not subject to Copyright protection within the United States” と、米国外の再版・派生物の許諾を掲載。指定のクレジットは “Republished courtesy of the National Institute of Standards and Technology.” T308の扉で Johnson の NBS Junior Chemist を確認した。 [NIST 利用条件](https://www.nist.gov/open/copyright-fair-use-and-licensing-statements-srd-data-software-and-technical-series-publications#techpubs) |
| Eckel、Vicat、Gillmore、Beckwith の歴史資料 | Eckel 1905年版の BHL 権利欄は “NOT_IN_COPYRIGHT”。19世紀刊本は米国で保護期間満了（米 Copyright Office の95年の説明）。Gillmore の扉には米陸軍工兵 Professional Papers No. 9。Sabin の原表は米陸軍工兵の政府刊行物で、p.2796 に同隊 Assistant Engineer による試験とある。民間刊行の Eckel と Beckwith は引用元の実験主体・版・表を明記し、スキャンを配布用に採らない。 [BHL 1905年版](https://field.biodiversitylibrary.org/item/58306) [米 Copyright Office Circular 15A](https://www.copyright.gov/circs/circ15a.pdf) [Gillmore の扉](https://archive.org/details/practicaltreatis00gill_0) |
| CC BY 4.0 | MDPI各原報末尾に “distributed under the terms and conditions of the Creative Commons Attribution (CC BY) license” と4.0へのリンク。Springer の Lezzerini は “Creative Commons Attribution 4.0 International License”、TU Delft 収載の Munhoz & Ye は原報p.1に “CC BY license” と4.0へのリンク。Oliveira の掲載ページ末尾の “licença Creative Commons Attribution” は4.0にリンク。著者、出典、ライセンス、変更の表示を付け、引用元が別の図表は対象外。 [CC BY 4.0 原文 §3(a)](https://creativecommons.org/licenses/by/4.0/legalcode.en) [Oliveira 原報の利用条件](https://www.scielo.br/j/rmat/a/3bNhJSTvhxs7FGsN44ZTmRz/?format=html&lang=pt) |
| 参照に限る資料 | Válek の機関記録は “(C) 2014 Elsevier Ltd. All rights reserved.”、プラハ論文の誌面は “Creative Commons Attribution-Non Commercial (by-nc) Spain 3.0 License.” 商用再配布の許諾が確認できないものと、再配布条件が未確認のその他の数表は収録対象外。 [Válek 原文書誌](https://iris.unimore.it/handle/11380/1315685) [プラハ論文誌面 p.1](https://doi.org/10.3989/mc.2015.06314) |

取得した PDF の識別子は SHA-256 で、NBS T308 は `58fe9b0f318b10e6ecf73eb380352cb038fabc53196c05a6adf42a8e368c1093`、Eckel 1905年版は `e473f4bc54b4bc01b5b420bc28174c33e80227973e45c5d8fa5db1525478e09e`。採録時は LEDGER1b に従い、版・原表・取得日・原本ハッシュ・許諾・単位変換を記録する。NBS の最大値表、Sabin の Table 1、Eckel の Table 77–79・84、Beckwith の Table II–III は頁画像と照合した。範囲内で使える水硬性相の定量校正と、条件付きの水硬性石灰の強度系列が実装前の残件。 [出典レコードの方針](../core/LEDGER1b.md)

## 決定

コーディネーターによる調査コミット `e712665` への決定。

1. **最小モデルを採用する。** 第5章の案どおり、焼成と焼き過ぎ、水硬性相の化学量論上限と配分、消化、気硬性石灰の炭酸化前線、水硬性石灰の水中硬化を扱う。強度の数値は、出典の試験条件と材齢系列がカバーする範囲に限る。範囲外の強度は未評価とする。
2. **強度と時間はパブリックドメインの原表を参照する。** NBS、米陸軍工兵 Sabin、Eckel 1905、Beckwith 1873 などを使う。第5章の強度案に記した米国政府の試験への限定は、この決定でパブリックドメインの原表へ広げる。原表の配合・供試体・養生・測定量を確認して適用範囲を定める。
3. **その他のモデル用データは利用条件を確認して採録する。** Oliveira など第5章で使う資料は CC BY など利用条件を確認できたものを採る。利用条件が未確認の資料は収録対象外とし、必要なモデル値は根拠と適用範囲を明記して [暫定] とする。Válek とプラハの論文は文献参照に限り、数表や係数の採録対象から外す。
4. **水硬性相の定量校正は CER1b-2 の実装時に行う。** 校正に使える出典がなければ、化学量論上限の内側で行う配分を [暫定] と記録する。
