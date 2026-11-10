# BAL4 付録 — 運賃・速度・容量・建設費の史料調査

調査 2026-11-10（T1a の前の作業者のサブ作業）。**採用値と判断は [BAL4.md](BAL4.md)**。この付録は項目ごとの史料・換算・感度の表で、3 章の「提案値」のうち、コーディネーターの決定（BAL4.md 3 章）で変わったものは BAL4.md が正。設計は [T1 交通の作り直し](../design/transport-infrastructure.md) の 1 章、換算は [BAL2](BAL2.md) の採用値、式と単位は [M11](../logistics/M11.md) に従う。

記号は BAL2 と同じ。**A**＝同時代の本文で値を直接確かめた。**D**＝確かめた値からの計算。**E**＝推算・ゲーム上の代表値。範囲は信頼区間でなく、年・地域・品目・仮定の違いを含む感度の幅。別年・別地の値を集めた表であり、ひとつの実際の原価ではない。採算に合わせて値を選んでいない。

本文はすべて archive.org などの OCR テキストを取得して読んだ（2026-11-10）。OCR の分数（½、¼ など）は読み違いがあり得る。画像で確かめていない所はそう書く。

## 1. 換算（再計算）

BAL2 の採用値：賃金 1 日＝2s6d＝100 銀、£1＝800 銀、1s＝40 銀、1d＝100/30 銀。long ton＝1,016.0469 kg、1 mile＝1.609344 km、1 yard＝0.9144 m。Python の Decimal（28 桁）で計算した。

```text
銀/(t·km) = 40 × s/(ton·mile) ÷ (1.0160469 × 1.609344)
          = 24.4623036 × s/(ton·mile)
          = 2.03852530 × d/(ton·mile)
銀/km     = 800 × £/mile ÷ 1.609344 = 497.096954 × £/mile
銀/km     = 800 × £/yard × 1000 ÷ 0.9144 = 874,890.639 × £/yard
```

M11 の単位：

```text
cost_microcredits_per_kg_km     = 銀/(t·km) × 1,000      （1 M11 credit = 1 銀）
construction_microcredits_per_m = 銀/km × 1,000
capacity_grams_per_day          = t/日 × 1,000,000
speed_m_per_hour                = 1 日の行程 km × 1000 ÷ 24   （24 時間平均）
energy_joules_per_kg_km         = 牽引力/重さ × 9.80665 × 1000
                                  （lbf/long ton なら ÷ 2240）
```

旧値との桁の違い：今の荷車道の運賃 120 は 0.12 銀/(t·km)、建設 30,000 は 30 銀/km にあたる。史料では運賃が 2 桁、建設費が 4〜5 桁大きい。建設費の計算は `network.rs` で u128 を使っているので、桁が上がってもあふれないはず（確認は親の作業）。

## 2. 項目ごとの表

### 2.1 荷車道（荷馬車・荷車）

|対象|史料の値（原文の単位）|出典|換算|記号|感度の範囲|採用の提案|
|---|---|---|---|---|---|---|
|重い荷馬車（stage waggon）の運賃|7d〜9d/ton·mile、平均 8d、速さ 2〜2½ mile/時。うち馬の費用（haulage）約 3d|T1 pp.649–650、Table III|8d→**16.31 銀/(t·km)**。7d→14.27、9d→18.35、haulage 3d→6.12|A→D|14.3〜18.3|**16.31**|
|軽い荷車（van・carrier's cart）|約 1s/ton·mile、4 mile/時|T1 p.649|12d→24.46|A→D|—|急ぎの小口の上限として記録|
|石材の陸送（積み込みを含む）|Lidney まで 6 mile で 4s/ton。別の石切場は 7 mile で 6s8d/ton|T6 石材の項（pp.123 以降）|8.0d→16.31、11.43d→23.30|A→D|16.3〜23.3|短距離は積み込みの固定費を含むので上振れ。上の 8d の裏付けに使う|
|1 頭あたりの積荷|スコットランド・アイルランドの一頭立て荷車は 30 cwt（車を除く）。英国の荷馬車は 1 頭あたり平均 15 cwt|T3 p.296|1.524 t/台（1 頭）、0.762 t/頭|A→D|—|荷車 1 台 1 頭で 0.76〜1.52 t|
|1 日の行程|並の馬は平地の道で 1 日 20 mile。Parnell は「馬 1 頭の 1 日の仕事は 150 lb を 20 mile」。Tredgold は 3 mile/時で 1 日 18 mile|T1 p.485、T3 p.109、T2 p.144|20 mile→32.19 km/日→**1,341 m/h**。18 mile→1,207 m/h|A→D|28.97〜32.19 km/日|**1,341**|
|交通量（容量の推算）|Barnet〜South Mims の道を「1 日に 500 頭の馬が通る」（計算例の中の値。多くは駅馬車の馬と読める）|T3 付録 I p.339|500 頭×15 cwt＝375 long ton→381 t/日（全部が荷馬車だった場合の上限）|A→D→E|20〜381|**100 t/日（E）**。下の注を参照|
|勾配|新しい道は 1/35 より急にしない。坂は 1/24 以下に直すべき。古い道には 1/20 の坂がある。馬は 1/7 の坂で自分の体重を上げるだけで力を使い切る|T3 pp.39–44、T1 pp.232–233|1/35＝28,571 ppm、1/20＝50,000、1/7＝142,857|A→D|50,000〜142,857|**最大 100,000 ppm（1/10、E）**。今の 30% は馬が荷を引けない|
|勾配の費用|駅馬車を 6 mile/時で引く力：1/20 で 268 lb、1/600 で 111 lb|T3 p.44|(268/111−1)/0.05＝**28.3**|A→D|—|`grade_cost_coefficient` **28**（D）。注の 3 点目を参照|
|走行抵抗（エネルギー）|普通の道の抵抗は 1 ton あたり 72 lb より小さくは見積もれない。荷馬車 73 lb/ton|T1 p.648、Table III|73/2240×9.80665×1000＝**319.6 J/(kg·km)**（引く力の仕事。車の重さを含む）|A→D|—|**320**|
|建設費（turnpike）|幅 16 ft のよく造った道で平均約 £1,500/mile（土地を含む）。修繕は交通の多い所で年 £100/mile|T2 p.143 脚注|£1,500→**745,645 銀/km**|A→D|—|M11 の係数として **745,645 銀/km**（荷車道は建設しない）|

注：
- 8d の内訳は、馬の費用約 3d と、車・御者・通行料・運送業者の経費と利益。T1 は通行料を分けていない。ゲームの荷車道は通行料がないので、8d は「運送業者に払う運賃」として扱う。
- 容量：荷車道 1 本の「1 日に運べる量」を直接記録した史料は見つからなかった。歴史上、道の制約は道の幅より、荷車と馬の数と運賃だった。381 t/日は交通量の多い幹線道路の上限の推算で、ゲームの荷車道の網は細かく、各リンクが幹線ではない。そこで 100 t/日を E とする（旧 20 t/日と 381 t/日の間。幾何平均は約 87）。コーディネーターの判断を求める。
- M11 は地形係数 F を、運賃だけでなく所要時間・容量・建設費にも掛ける。史料の勾配の効果は「1 頭が引ける荷が減る」ことで、速さはあまり変わらない。係数 28 をそのまま入れると、坂で時間と容量も大きく減る。M11 の式を変えない方針なら、28（D）と旧値 12（M11 暫定）のどちらにするかを判断してほしい。

### 2.2 馬車軌道（tramroad・plateway・edge railway・wagonway）

|対象|史料の値（原文の単位）|出典|換算|記号|感度の範囲|採用の提案|
|---|---|---|---|---|---|---|
|馬の牽引料|Stockton & Darlington の石炭運び（荷が下り坂の路線）で、御者を含む馬の費用が ½d/ton·mile。平らな軌道に直して有効荷重あたり 0.56d、総重量あたり 0.37d|T1 pp.449–450|0.56d→1.14 銀/(t·km)|A→D|1.02〜1.14|牽引だけの下限|
|運送の全費用（資本を除く）|牽引・貨車・積み下ろし・軌道の維持 0.208d・一般経費 0.100d を足して **1.233d/ton·mile**|T1 p.450|1.233d→2.51。軌道の維持 0.208d を除くと 1.025d→**2.09**|A→D|1.14〜3.06|**2.09 銀/(t·km)**。維持は OPS1 の維持費（建設費の年 2%）で別に払うので二重に数えない|
|通行料（参考）|輸出炭の通行料は ½d/ton·mile。地元向けの炭は 1d（Clarence・Hartlepool）、1½d（S&D）|T1 p.450|0.5d→1.02、1.5d→3.06|A→D|—|プレイヤーの自前の軌道では払わない。感度の上限に使う|
|馬の費用|馬と御者などで 1 日 7s。馬の力 125 lb で 1 日 20 mile、軌道の抵抗 8.5 lb/ton→1 日 294 ton·mile|T1 p.450、p.674|7s＝280 銀/日（2.8 賃金日）|A→D|Tredgold は馬 1 頭 3s10½d/日（世話人込み、利益なし）、4s6d（利益込み）。Parnell は 5s/日|パイプラインの動力費の計算にも使う|
|1 頭の荷|鉄の軌道：平らな所で 14.7 ton（総重量）。並の馬で有効荷重 12 ton。木の軌条の時代は 1 頭で 2〜3 ton（車を含む）、19 bolls＝約 42 cwt|T1 p.450、p.485、p.10、p.228|—|A|—|木の軌条と鉄の軌条で約 5 倍違う|
|速度・1 日の行程|2〜2½ mile/時、1 日 20 mile。Team 炭鉱の軌道は 1 日 8 往復で 19 mile|T1 p.450、p.483–485|20 mile→**1,341 m/h**|A→D|1,274〜1,341|**1,341**（荷車道と同じ）|
|容量（1 日の輸送量）|S&D の 1835 年の輸送量は年 252,000 ton 以上（馬と機関車の混用）|T1 p.610|÷312 稼働日＝808 long ton/日→821 t/日|A→D|200〜821|**800 t/日（D、観測された通過量。線路の上限ではない）**|
|採算の目安（参考）|Tredgold：通行料 1d/ton·mile なら 1 日 428 ton、2d なら 214 ton が要る。1 日 200 ton に満たない軌道は儲からない|T2 pp.142–143|—|A|—|容量ではなく採算の計算。容量には使わない|
|建設費|MacNeill：馬の軌道は地形により £3,000〜5,000/mile。Tredgold：複線のよい軌道は £5,000/mile 以上。500 mile 余りの古い軌道の平均は複線で約 £4,000/mile（Quarterly Review No.62 からの引用）。EB 1842：馬で動かす計画だった 1830 年の London–Birmingham 案は単線 £6,000/mile|T3 付録 III p.363、T2 p.141、T10|£3,000→**1,491,291 銀/km**、£4,000→1,988,388、£5,000→2,485,485、£6,000→2,982,582|A→D|1.49〜2.98 百万銀/km|**1,491,291 銀/km（£3,000/mile、D）**。単線・複線の区別がない値もある|
|維持（参考）|軌道の修繕などは年に £2,000/mile 分の 5%（＝£100/mile）。建設費 £5,000/mile の 2%|T2 p.142|—|A→D|—|OPS1 の「建設費の年 2%」と合う|
|勾配の上限|Surrey 鉄道（板軌道）はどこでも 1/120 より緩い。MacNeill の表は 1/100 まで。Glasgow の街路の板の軌道は 1/20 の坂で馬が 4 ton を楽に引いた（短い坂）。Wood：荷の向きの上り坂は避け、急な所は別の動力の短い斜面（inclined plane）にする|T2 pp.15–16、T3 付録 III pp.364–365、T1 pp.232–233|1/120＝8,333 ppm、1/100＝10,000、1/20＝50,000|A→D|10,000〜50,000|**最大 20,000 ppm（1/50、E）**。地図の格子でどれだけの経路が残るかを親が確かめる|
|勾配の費用|MacNeill の表（3 mile/時、馬の力 150 lb）：平ら 13 ton、1/500 9½、1/400 9、1/300 8、1/200 6½、1/100 4½ ton（総重量。分数は OCR で未確認）。Wood の力の式：1 ton あたり 8.5 lb＋勾配の重力 2240/n lb|T3 付録 III p.364、T1 p.450|MacNeill：13/4.5＝2.89→(2.89−1)/0.01＝**190**。Wood の式：1＋2240g/8.5→264（上り）|A→D|190〜264（上りの向きだけ）|**190（D）**。2.1 の注と同じく、M11 では時間と容量にも掛かる点を判断してほしい|
|走行抵抗（エネルギー）|8.5 lb/ton（総重量）|T1 p.450|**37.2 J/(kg·km)**|A→D|MacNeill の 150/13＝11.5 lb/ton なら 50.5|**37**|

注：
- 木の軌条の軌道の建設費は見つからなかった。1 頭の荷は鉄の軌道の 1/5 程度（T1 p.228）。木の軌道を別の種類にするなら、運賃は約 5 倍になる見込み（E）。今回は鉄の軌道だけを提案する。
- T1 の 1.233d の内訳のうち、貨車の費用の OCR が読めない（0.19 か 0.29）。合計 1.233d は本文に明記されている。

### 2.3 水運（運河・川・湖・沿岸）

|対象|史料の値（原文の単位）|出典|換算|記号|感度の範囲|採用の提案|
|---|---|---|---|---|---|---|
|運河の全費用|品物は約 2d/ton·mile。石炭など重い鉱物は約 1½d（OCR で分数は未確認）。重い品の最低は 1.36d、鉱物一般は 1.5d|T1 pp.675–676|2d→4.08、1.5d→3.06、1.36d→2.77|A→D|2.77〜4.08|通行料のある運河の値|
|内訳（Union 運河の石炭）|運河の通行料 2s3d（31½ mile）、曳く馬の費用、船の費用の合計 1.36d|T1 p.676|通行料 27d/31.5＝0.857d→1.75。残り（曳船＋船）約 0.5d→**1.02**|A→D|—|—|
|曳船と船の費用|20 ton 積みの船で 1 mile あたり 9d〜11d、帰りは空→約 ½d/ton·mile|T1 p.675|0.5d→**1.02 銀/(t·km)**|A→D|—|**通行料のない湖・川の運賃 1.02 銀/(t·km)（D）**|
|快速船（fly boat）|船主の支出は 57 mile で 1 ton 5s6d→約 1.16d|T1 p.677|1.16d→2.36|A→D|—|速い船の参考|
|沿岸の帆船（石材）|Portland→London の Pool 12s/ton、Purbeck→London 8s/ton、Dundee→London 約 17s6d/ton、Mostyn→London 18s/ton、Queensferry→London 13s〜14s/ton|T6 石材の項|距離は史料にない。海路の距離を推算（E）：Portland 288、Purbeck 270、Queensferry 470、Dundee 506、Mostyn 750 statute mile→0.29〜0.50d/ton·mile→**0.59〜1.02 銀/(t·km)**|A→E|0.59〜1.02|地域間の海路も **1.02 銀/(t·km)** で近い|
|速度|重い船は 2½ mile/時。Grand Junction 運河では馬が 1 日 26 mile、24 ton 積みの船を 2.45 mile/時で引く（Bevan の記録）。快速船は 57 mile を 11 時間|T1 p.672、p.674、p.677|26 mile→41.84 km/日→**1,743 m/h**。20 mile→1,341|A→D|1,341〜1,743|**1,743**|
|船 1 隻の荷|重い船は 20〜21 ton（船の重さ 6½ ton）、24 ton 積みもある。快速船は 10〜15 ton|T1 p.672–673|—|A|—|容量の推算の材料|
|走行抵抗（エネルギー）|重い船の抵抗 2.73 lb/ton（総重量、2½ mile/時）|T1 p.674|**11.95 J/(kg·km)**|A→D|快速船（4 mile/時）は 7.07 lb/ton→30.9|**12**|
|建設費（参考）|運河は軌道の倍、£10,000/mile。Union 運河 £12,000/mile、Forth & Clyde £12,400/mile（OCR）。75 の運河の見積りの平均 £7,946/mile（Quarterly Review No.62 からの引用）|T2 p.143 と脚注|£10,000→4,970,970 銀/km|A→D|—|運河は今回建設しない。M11 の水運の建設費（港・曳船路の配賦、10 銀/km）は **M11 の暫定値のまま**|

注：
- 今の M11 では、地域の水運と惑星の海路（`planet.toml` の `sea`）が同じ `waterway` の係数を使う。通行料のない湖・川の 0.5d（1.02 銀）と、沿岸帆船の推算 0.29〜0.50d（0.59〜1.02 銀）が近いので、一つの値 1.02 で両方に使える。値を合わせて選んだのではなく、二つの別の史料の結果が近かった。
- 運河の通行料（0.86d）は運河の建設資本の回収にあたる。ゲームは運河を建てないので、湖・川の運賃に入れない。
- 容量：運河 1 本の 1 日の通過量の記録は探せなかった。**M11 の暫定値（200 t/日）のまま**とする。

### 2.4 パイプライン

|対象|史料の値（原文の単位）|出典|換算|記号|感度の範囲|採用の提案|
|---|---|---|---|---|---|---|
|管の中の流速|水道の管では 2〜3 ft/秒が最も普通。7 ft/秒は速すぎる|T5 p.335|2 ft/秒＝0.6096 m/秒＝**2,195 m/h**|A→D|2,195〜3,292|**2,195**（所要日数にはほとんど効かない）|
|摩擦の損失|Weisbach の表（Hughes の再掲）：2 ft/秒で 1 mile あたりの損失水頭 6 inch 管 17.37 ft、12 inch 管 8.71 ft、24 inch 管 4.33 ft。3 ft/秒で 6 inch 管 35.85 ft。Prony 型の式 H＝2.25U²/D（ft）では 6 inch 管 18.00 ft、3 inch 管 36.00 ft|T5 pp.334–335|6 inch・2 ft/秒：3.290 m/km→9.80665×3.290＝**32.26 J/(kg·km)**（水を押す仕事）。3 ft/秒なら 66.6|A→D|16.2（12 inch）〜66.9（3 inch）|`energy_joules_per_kg_km` **32**（D、ポンプの効率を含まない）|
|1 日の流量|上の流速と管の径から|—|6 inch・2 ft/秒：**960.8 m³/日**。3 inch：240、12 inch：3,843。3 ft/秒なら 1.5 倍|D|240〜5,765|**960 t/日（D、水の場合）**。鹹水は密度が大きいので質量では少し多い|
|代表の径|—|—|**6 inch（152 mm）**|E|—|理由：Hughes の摩擦の表と Laxton の管の重さの表がどちらも含む中ほどの径。町の水道の本管に使われる大きさ。工場の水の必要量が分かったら、親が 3 inch・12 inch と比べる|
|管の重さ|鋳鉄のガス管の 1 yard の重さ：3 inch 33 lb、4 inch 51 lb、6 inch 89 lb、12 inch 208 lb|T6（Weight of Cast Iron Gas Pipes per yard）|—|A（OCR、画像未確認）|—|水道管はガス管より厚いので、6 inch 水道管は約 100 lb/yard と置く（E、範囲 89〜130）|
|鉄の価格（参考）|1858 年 11 月の Liverpool 相場：スコットランド銑鉄 Gartsherrie No.1 が Glasgow 渡しで £2 19s 3d/ton、混合 £2 14s〜2 15s。棒鉄（merchant bar）は Wales 渡し £6 5s、Liverpool 渡し £6 7s 6d〜6 10s|T8|—|A（OCR）|—|鋳鉄管そのもののトン単価は見つからなかった。銑鉄と棒鉄の間として **£6/ton（E、範囲 £4〜8）**|
|土工|貯水池の堤の土工は 1 立方 yard 6d〜1s|T5「Cost of impounding reservoirs」の項（頁は OCR で未確定）|—|A|—|溝の掘削と埋め戻しを 2 倍で見る（E）|
|管の深さ|管は地面から 3 ft の深さに埋める（London の水道会社の証言）|T9（証言の頁は未確定）|—|A|—|溝を幅 2 ft×深さ 3½ ft と置く（E）→ 1 yard あたり 0.778 立方 yard|
|建設費（6 inch）|上の値から：管 100 lb/yard×£6/ton＝214 銀/yard。土工 0.778×(6d〜1s)×2＝31〜62 銀/yard。継ぎ目と据え付け 0.15 人日＝15 銀/yard（E）|—|260〜292 銀/yard→285,000〜319,000 銀/km。幅：89 lb・£4・6d で 189,000、130 lb・£8・1s で 491,000|D/E|189,000〜491,000|**300,000 銀/km（E）**|
|運賃（馬のポンプ）|運賃の史料は見つからなかった。動力の仕事から推算（下の式）|T1 p.450（馬と御者 7s/日、125 lb×20 mile）|**1.01 銀/(t·km)**（ポンプの効率 0.5）|E|0.46〜1.68|**1.01 銀/(t·km)（E）**|
|運賃（蒸気のポンプ、参考）|London の水道会社 1849 年：100 万 gallon を 100 ft 上げる費用は石炭と人手で約 12s（Southwark & Vauxhall）〜23s（Grand Junction）。Liverpool の良い機関で 17s|T4 pp.267–269|1 回の仕事 1.359×10⁹ J。12s→**0.0114 銀/(t·km)**、23s→0.0218|A→D|0.011〜0.022|蒸気の動力はまだ扱わないので採用しない。馬の約 1/50〜1/90|
|腐食性の液体の管|釉をかけた石器（stoneware）の管、2 ft の長さ：1 ft あたり 2 inch 3½d、3 inch 4½d、4 inch 5d、6 inch 7d、9 inch 1s1d（OCR の分数は未確認）。引き抜きの鉛管は ½〜2 inch だけ（1 inch の普通の品は 1 ft 約 10d、OCR）|T6（Glazed stoneware tubular drains and pipes、Drawn lead pipe）|6 inch 石器管：21d/yard→70 銀/yard→約 76,500 銀/km（材料だけ）|A（OCR）→D|—|下の注を参照|

**馬のポンプの運賃の推算（E）**

```text
仮定：6 inch 管、流速 2 ft/秒、水平。損失水頭 3.290 m/km（T5 の Weisbach の表）
1 t を 1 km 送る仕事  = 1000 kg × 9.80665 × 3.290 m = 32.26 kJ
馬 1 頭の 1 日の仕事   = 125 lbf × 20 mile = 556.0 N × 32,187 m = 17.90 MJ（T1 p.450）
ポンプと馬のゲートの効率 η = 0.5（E、範囲 0.3〜0.7）
馬と御者の日当         = 7s = 280 銀（T1 p.450）
運賃 = 32.26 kJ ÷ (17.90 MJ × 0.5) × 280 銀 = 1.01 銀/(t·km)
範囲：η 0.7・日当 180 銀（Tredgold の 4s6d）→ 0.46、η 0.3・日当 280 銀 → 1.68
```

注：
- パイプラインの運賃（1.01）は、湖・川の水運（1.02）とほぼ同じで、水運より安くはならなかった。設計の見込み（「水運より安い」）とは違う。値を合わせていない。違いの理由：流速 2 ft/秒の摩擦が大きいこと、馬の仕事の費用が高いこと。流速を下げれば仕事は流速の 2 乗で減るが、流量も減る（1 ft/秒なら運賃約 1/4、流量 1/2）。
- 高い所から低い所へ自然に流す区間はポンプが要らない。M11 の式は勾配を上り下りで区別しない（`grade_cost_coefficient` は対称）。上りで水を持ち上げる仕事は、1% の勾配で 1 km あたり 98 J/kg で、摩擦の 32 J/kg の約 3 倍（上り向きの係数にすると約 304、D）。M11 の式を変えないなら **係数 6 は M11 の暫定値のまま**とする。
- 腐食性の液体：石器管は硫酸に耐える（化学の既知の性質。この調査で史料は確かめていない）が、継ぎ目が弱く、圧力をかけずに流す排水管として売られている。鉛管は 2 inch までの細い管しか価格表にない。M11 の建設単価は種類（mode）ごとで、管の材質（`lined_pipe`）ごとに分けられない。腐食性の液体の管の建設費を別にするかは**未決定**として残す。
- 鋳鉄管の 1 yard またはトンあたりの価格を、径ごとに直接示す 1840〜60 年代の英国の史料は見つけられなかった。建設費は E である。

### 2.5 動力のエネルギーの原単位（参考）

|対象|史料の値|出典|換算|記号|
|---|---|---|---|---|
|馬 1 頭の 1 日の仕事|125 lb を 20 mile（計算の標準）。並の馬は 100〜112 lb。Parnell は 150 lb を 20 mile|T1 p.450、p.485、T3 p.109|125 lb：17.90 MJ/日。100 lb：14.32、112 lb：16.04、150 lb：21.48|A→D|
|荷車道|73 lb/ton|T1 p.648|319.6 J/(kg·km)|A→D|
|馬車軌道|8.5 lb/ton|T1 p.450|37.2 J/(kg·km)|A→D|
|運河（重い船）|2.73 lb/ton|T1 p.674|11.95 J/(kg·km)|A→D|
|パイプライン（6 inch、2 ft/秒）|17.37 ft/mile|T5 p.335|32.26 J/(kg·km)|A→D|

いずれも引く力・押す力の仕事（車・船の重さを含む総重量あたり）で、飼料や燃料の一次エネルギーではない。M11 の `energy_source` の区別はそのまま使える。

## 3. `data/logistics/transport.toml` の提案値（旧→新。採用値は BAL4.md 2 章）

運賃・建設は M11 の単位（μcredit）。カッコ内は銀の単位。

|mode|係数|旧|新（提案）|記号|根拠|
|---|---|---:|---:|---|---|
|road|`speed_m_per_hour`|4,000|**1,341**|D|1 日 20 mile（T1 p.485、T3 p.109）|
|road|`capacity_grams_per_day`|20,000,000|**100,000,000**（100 t）|E|上限の推算 381 t/日（T3 p.339、p.296）。2.1 の注|
|road|`construction_microcredits_per_m`|30,000|**745,645,000**（745,645 銀/km）|D|turnpike £1,500/mile（T2 p.143）。荷車道は建てないが係数として持つ|
|road|`cost_microcredits_per_kg_km`|120|**16,308**（16.31 銀/(t·km)）|D|荷馬車 8d/ton·mile（T1 pp.649–650）|
|road|`energy_joules_per_kg_km`|600|**320**|D|73 lb/ton（T1 p.648）|
|road|`max_grade_ppm`|300,000|**100,000**|E|1/7 で馬は荷を引けない（T1）、古い道の坂 1/20（T3）|
|road|`grade_cost_coefficient`|12|**28**（または 12 のまま）|D|T3 p.44 の力の表。M11 では時間と容量にも掛かる（2.1 の注）|
|wagonway（新）|`speed_m_per_hour`|—|**1,341**|D|1 日 20 mile（T1 p.450）|
|wagonway（新）|`capacity_grams_per_day`|—|**800,000,000**（800 t）|D|S&D 年 252,000 ton（T1 p.610）|
|wagonway（新）|`construction_microcredits_per_m`|—|**1,491,291,000**（1,491,291 銀/km）|D|£3,000/mile（T3 付録 III p.363）。範囲 £3,000〜6,000|
|wagonway（新）|`cost_microcredits_per_kg_km`|—|**2,090**（2.09 銀/(t·km)）|D|1.233d から軌道の維持 0.208d を除く（T1 p.450）|
|wagonway（新）|`energy_joules_per_kg_km`|—|**37**|D|8.5 lb/ton（T1 p.450）|
|wagonway（新）|`max_grade_ppm`|—|**20,000**|E|1/120（Surrey）〜1/20（Glasgow の短い坂）|
|wagonway（新）|`grade_cost_coefficient`|—|**190**（判断を求める）|D|MacNeill の表（T3 付録 III p.364）|
|wagonway（新）|`energy_source`|—|`animal_feed_mechanical_equivalent`|—|荷車道と同じ|
|rail|すべて|—|**変えない**|—|蒸気機関車は今回建てない。参考：機関車の動力の請負 0.5d/ton·mile（London & Birmingham、T1 p.596）、建設費は英国で複線 £10,000〜50,000/mile（T10）|
|waterway|`speed_m_per_hour`|6,000|**1,743**|D|1 日 26 mile（T1 p.674）|
|waterway|`capacity_grams_per_day`|200,000,000|**変えない**（M11 の暫定値）|—|通過量の史料なし|
|waterway|`construction_microcredits_per_m`|10,000|**変えない**（M11 の暫定値）|—|運河は今回建てない。参考：運河 £10,000/mile（T2）|
|waterway|`cost_microcredits_per_kg_km`|25|**1,019**（1.02 銀/(t·km)）|D|曳船＋船 ½d/ton·mile（T1 p.675）。沿岸帆船の推算 0.59〜1.02 とも合う|
|waterway|`energy_joules_per_kg_km`|100|**12**|D|2.73 lb/ton（T1 p.674）|
|waterway|`max_grade_ppm`・`grade_cost_coefficient`|50,000・4|**変えない**（M11 の暫定値）|—|閘門を扱っていない|
|pipeline|`speed_m_per_hour`|3,000|**2,195**|D|2 ft/秒（T5 p.335）|
|pipeline|`capacity_grams_per_day`|1,000,000,000|**960,000,000**（960 t）|D|6 inch・2 ft/秒の水|
|pipeline|`construction_microcredits_per_m`|100,000|**300,000,000**（300,000 銀/km）|E|2.4 の積み上げ。範囲 189,000〜491,000 銀/km|
|pipeline|`cost_microcredits_per_kg_km`|15|**1,010**（1.01 銀/(t·km)）|E|馬のポンプの仕事からの推算|
|pipeline|`energy_joules_per_kg_km`|60|**32**|D|17.37 ft/mile（T5 p.335）|
|pipeline|`max_grade_ppm`・`grade_cost_coefficient`|1,000,000・6|**変えない**（M11 の暫定値）|—|上りの持ち上げは上り向きで係数約 304（D）。2.4 の注|

その他（親への申し送り）：
- wagonway の `[[rules]]`：設計では「固体と、樽・かめに入れた液体」。`bulk_solid`・`bagged_solid`・`liquid`（barrel）・`corrosive_liquid`（lined_tank）の `modes` に `wagonway` を足す案。気体を軌道で運べるようにするかは設計の判断。
- `provenance` は「game_simplification」から、BAL4 の史料と推算の混合であることが分かる書き方に変える。
- 運賃の比（荷車道 16.31 に対して）：馬車軌道 2.09（1/7.8）、水運 1.02（1/16）、パイプライン 1.01（1/16）。設計の見込み（軌道 1/3〜1/5、水運 1/5〜1/20）より、軌道が安く出た。軌道の値は資本と維持を除いた費用で、荷車道の 8d は運送業者の運賃（通行料・利益を含む）であることが一因。比べ方をそろえるなら、荷車道の馬の費用だけ（3d→6.12）と比べる手もある（感度）。
- 例：石灰石（0.20 銀/kg＝200 銀/t）を荷車道で 20 km 運ぶと 326 銀/t で、品物の価格の 1.6 倍になる。BAL2 の S6 で産地と工場着の石灰石の価格が倍ほど違うのと同じ向き。

## 4. `data/planet/planet.toml` の速度の提案

|項目|旧|新（提案）|記号|根拠|
|---|---:|---:|---|---|
|`route_kinds` road `speed_km_per_day`|50|**32**|D|荷馬車 1 日 20 mile＝32.19 km（T1 p.485）。範囲 29〜42|
|`route_kinds` sea `speed_km_per_day`|150|**変えない**（暫定）|—|沿岸帆船の 1 日の行程の史料は見つけられなかった|
|`expedition` `speed_km_per_day`|40|変えない|—|今回の範囲外（調査隊は馬・徒歩で荷が少ない）|

地域間の運賃は M11 の mode から来るので、3 章の値が入れば街道 16.31 銀/(t·km)、海路 1.02 銀/(t·km) になる。街道で重い品を数百 km 運ぶと品物の価格より高くなる。設計の見込みどおり、海路の価値が出る。

## 5. 出典（T 番号。BAL2 の S1〜S14 とは別）

すべて 2026-11-10 に Web で本文（OCR テキスト）を取得して読んだ。頁は本文の柱の頁番号。

- **T1** Nicholas Wood, *A Practical Treatise on Rail-roads, and Interior Communication in General*, 3rd ed. (London: Longman, Orme, Brown, Green & Longmans, 1838). archive.org `apracticaltreat00woodgoog`（Google スキャン）：<https://archive.org/details/apracticaltreat00woodgoog>。使った頁：p.10、p.228、pp.232–233（馬と勾配）、pp.449–451（馬の軌道の費用、Table IX）、pp.483–485（馬の力）、p.596、pp.609–610（S&D の輸送量、貨車の費用）、pp.648–650（荷馬車の抵抗と運賃、Table III）、pp.672–677（運河の荷・速さ・費用）。
- **T2** Thomas Tredgold, *A Practical Treatise on Rail-roads and Carriages* (London, 1825). archive.org `apracticaltreat02tredgoog`：<https://archive.org/details/apracticaltreat02tredgoog>。使った頁：pp.15–16（Surrey 鉄道）、pp.139–145（建設費・年経費・採算・馬の費用）、p.143 脚注（turnpike、運河）。
- **T3** Sir Henry Parnell, *A Treatise on Roads*, 2nd ed. (London, 1838). archive.org `atreatiseonroad03parngoog`：<https://archive.org/details/atreatiseonroad03parngoog>。使った頁：pp.39–44（勾配の規則と力の表）、p.109（馬の 1 日の仕事、London の軌道の実験）、p.112、p.296（荷車の荷）、付録 I pp.338–339（1 日 500 頭）、付録 III pp.363–366（John MacNeill「Remarks on Horse Railways and Tramways」：建設費・勾配と荷の表・Glasgow の板の軌道・Coventry–Nuneaton の石の軌道 £1,519/mile）。
- **T4** Samuel Hughes, *A Treatise on Waterworks for the Supply of Cities and Towns* (London: John Weale, 1856). archive.org `atreatiseonwate04hughgoog`：<https://archive.org/details/atreatiseonwate04hughgoog>。pp.267–270（London・Liverpool・Wolverhampton の揚水の費用）。
- **T5** 同書 1859 年版。archive.org `b21988092`（Wellcome 所蔵のスキャン）：<https://archive.org/details/b21988092>。pp.333–335（管の摩擦の式と Weisbach の表、普通の流速）、「Cost of impounding reservoirs」の項（土工 6d〜1s/立方 yard。頁番号は OCR で未確定）。
- **T6** *Laxton's Builder's Price Book for 1863*, 43rd ed. (London, 1863). archive.org `williamlaxton1863`：<https://archive.org/details/williamlaxton1863>。石材の運賃（「Stone for building」、p.123 以降）、Glazed stoneware tubular drains and pipes、Weight of Cast Iron Gas Pipes per yard、Drawn lead pipe。石材の項は 1839 年ごろの調査を元にした可能性があるが、版の中で年を確かめていない。
- **T7** *Kelly's Practical Builder's Price Book* (London: Thomas Kelly, 1852). archive.org `thomaskelly1852`：<https://archive.org/details/thomaskelly1852>。「Cast-iron pipes (exclusive of fixing)」2〜5 inch で 1 yard 1s3d〜4s8d（OCR）。直後に雨樋の頭（cast-iron heads）が並ぶので、雨水管などの軽い管と読める。水道の本管の価格として**使わなかった**。
- **T8** *The Leader*, 6 November 1858, p.27, 商況（Liverpool, Metal）。NCSE：<https://ncse-os.kdl.kcl.ac.uk/periodicals/l/issues/cld_06111858/page/27>。OCR は「21. 19s. 3d.」で、£2 19s 3d と読んだ（同じ頁の別欄に Scotch pig-iron 53s 9d とある）。
- **T9** General Board of Health, *Report by the General Board of Health on the Supply of Water to the Metropolis* (London, 1850). archive.org `b24918027`：<https://archive.org/details/b24918027>。証言の中の「pipes are laid three feet from the surface」。頁番号は確かめていない。
- **T10** *Encyclopaedia Britannica*, 7th ed. (1842), vol.19, “Railways”。電子本文：<https://jimclifford.ca/early_encyclopedia_britannica/articles/1842/eb_7th_1842_015353.html>。取得ツールの制限で、本文の前半（約 8 万字）だけを直接読んだ。£6,000/mile（単線、馬で動かす計画）と £10,000〜50,000/mile（複線）は前半で確かめた。頁番号はない。

## 6. 確かめられなかったこと・使わなかった資料

確かめられなかったこと：
- 荷車道 1 本の 1 日の通過量（台数・トン）の記録。T3 の 500 頭は計算例の値。
- 木の軌条の軌道（wooden wagonway）の 1 mile あたりの建設費。
- 鋳鉄の水道管の、径ごとの 1 yard またはトンあたりの価格（1840〜60 年代の英国）。敷設費の内訳。木管（elm の管）の価格。
- 沿岸帆船の 1 日の行程。海路の距離（2.3 の距離は推算）。
- 運河・川の 1 日の通過量。
- 馬のゲートでポンプを動かす効率（2.4 の η）。
- OCR の分数（MacNeill の表、運河の 1½d、石器管の 3½d など）の画像での確認。

使わなかった資料（候補探しにだけ使った二次資料など）：
- caerleon.net の「tramroad は 1 mile £1,000 以上」（現代の地域史サイト、出典の記載なし）。
- Maryland 州の文書の「荷車道 15 cents/ton·mile」（米国、検索の要約だけ）。
- Lardner『Railway Economy』（1850）の 1847〜48 年の鉄道統計（Trinity 大学の現代の論文の要約で読んだ。英国の鉄道の収入 1.67d/ton·mile、建設と車両 £40,000/mile）。一次の本文を読んでいないので使わなかった。
- 香港の 1873 年の水道報告（histsyn.com）の「Glasgow では鉄が £4〜5/ton」。年が遅く、管ではなく鉄の値段なので使わなかった。
- Sydney の 1867 年の入札（鋳鉄の水道管 £10 3s 3d/ton）。植民地への輸入価格で、年も遅いので使わなかった。
- Hughes 1856 の Liverpool・Manchester の 1 yard あたりの水道の費用（検索の要約に出たが、本文で場所を確かめられなかった）。
- 1850 年の衛生局の報告（T9）は、管の価格を探したが見つからなかった。Carlisle の報告（Rawlinson、archive.org `b30387450`）にも管の単価は見つからなかった。

有料の資料・ログインの要る資料は使っていない。
