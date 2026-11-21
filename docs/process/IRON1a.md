# IRON1a — 高炉と銑鉄市場の史料・初期値案

## 決定

コーディネーター決定（IRON1a `0485128`）。MET1d-2 では以下を [暫定] で採用する。

- 都市の銑鉄需要は **6 kg/人・年**、基準価格 P₀ は **6.40 銀/kg**。
- 在来供給は、地元の木炭炉の費用帯を **0.65–1.35 P₀**、能力を **1.50 D₀**、輸入銑鉄の費用帯を **0.80–1.20 P₀**、能力を **0.50 D₀** とする。単一帯で近似する場合は **0.65–1.35 P₀、2.00 D₀** とする。 [§3](#3-在来供給の費用帯と能力)
- 高炉モデルの検証には §5 の比較表を使う。史料に合わせ込まず、比較値が参照範囲に入るかどうかと、外れた場合の理由を記録する。 [§5](#5-met1d-2-比較表の案)

スラグが流れる溶融条件の窓と、初期都市の在来供給の費用分布は、MET1d-2 の実装中に校正する。

[MET1d](../design/met1d-iron-industry.md) 決定 3–5、MET1d-2 向けの調査。炉の計算境界は [MET1a §5–6](MET1a.md#5-反応集合とモデル案)、市場は [ECON1a 案 A](../economy/ECON1a.md#4-モデル案) と [ECON1b](../economy/ECON1b.md#2-初期値と出典の区分) に従う。以下の [史料] は原典の記載、[推算] は単位換算・集計、[暫定] は試作用の値を示す。t は 1,000 kg、英米史料の LT は long ton（1,016.0469088 kg、20 cwt、2,240 lb）。価格・需要の分母は商品としての銑鉄または棒鉄の重量。

## 1. 鉄の一人あたり需要

| 地域・年 | 史料の量と対象 | kg/人・年 [推算] |
|---|---|---:|
| 英国、1720 年頃 | William Wood の業界向け推計は鉄の年使用量 30,000 LT。人口は England & Wales 5,565,000 人を代理に使用。品種内訳と地理境界は不明。 [Scrivenor p.321、Wood のパンフレット抜粋][S]、[1821 年人口集計 p.xxix][GB] | 約 5.5 |
| 英国、1737 年頃 | 請願時の英国側の概算。棒鉄生産 18,000 LT/年、外国鉄輸入 20,000 LT/年、錬鉄輸出 3,000–3,500 LT/年。主に棒鉄の見掛け供給を 34,500–35,000 LT/年、人口を England & Wales の 1730・1740 年から 5,983,600 人と線形補間。輸入品の分類と地理境界に不確かさがある。 [Scrivenor p.71、請願の項 1–2][S]、[1821 年人口集計 p.xxix][GB] | 約 5.9 |
| England & Wales、1788 年 | 銑鉄生産 61,300 LT、棒鉄の England 向け輸入 46,836 LT。人口は England & Wales の 1780・1790 年から 8,530,600 人と補間。輸出・棒鉄への変換の情報が揃わないため、二つの量を別々の代理指標として示す。 [Scrivenor pp.86–87、燃料別産出、p.358、輸入下段][S]、[1821 年人口集計 p.xxix][GB] | 銑鉄生産 7.3、棒鉄輸入 5.6 |
| 米国、1830 年頃 | Philadelphia の業界会議資料。棒・棒類の国内消費 130,007 LT/年、直鋳品 28,273 LT/年を含めた鉄 158,280 LT/年。輸入集計に板・ロッド等を含む。人口 12,866,020 人。 [Scrivenor p.390、年間鉄消費の表][S]、[米国 Census p.3、表 1][POP] | 棒類 10.3、直鋳品込み 12.5 |
| 米国、1842／1846／1850／1851 年 | Treasury の鉄消費集計。原表の一人あたり欄 40¾／92／86¾／69¾ lb/人・年。内訳の集計は国内産に輸入の棒鉄・銑鉄を足したもの。 [Treasury p.54、J–No.1 と J–No.2][US] | 18.5／41.7／39.3／31.6 |
| 米国、1880／1890 年 | 銑鉄の見掛け消費 4,246,229／9,270,924 LT。暦年生産＋翌 6 月までの年度の純輸入。人口 50,189,209／62,979,766 人。 [Statistical Abstract 表 178、総消費列][SA]、[米国 Census p.3、表 1][POP] | 86.0／149.6 |

初期の買い手は鋳物工房と精錬工房。鍋、ストーブ板、分銅、一部の農具は銑鉄から鋳造できる。釘・蹄鉄・鍛造農具は棒鉄・板・ロッドへの精錬や圧延を経る。機械には鋳物と鍛造部品の双方があり、鉄道は後の都市でレールや車両を通じて需要が増える。銑鉄と棒鉄を重複計上しない。 [NPS「The Product」][NPS]、[1880 年 Census、Covington の産業明細][USES]、[1856 年 Journal p.394、鉄道向け受注][FR]。

**[暫定] 都市の D₀ は銑鉄 6 kg/人・年**。18 世紀の英国の鉄の使用・棒鉄供給と初期米国の棒類より、工業化前の桁を取る。木炭の製鉄・外部調達・再溶解・棒鉄などが混在するため、初期都市の銑鉄購入の実測値ではない。感度は 3・12 kg/人・年。D₀（日量）＝人口 × 年間原単位 × 地域倍率 ÷ 365。倍率 1 の人口 3 万人なら 180 t/年、493.15 kg/日。棒鉄用途を明示する段階では、例えば Abbainville の棒鉄 1 t に銑鉄 1.137 t という工程固有の歩留りで銑鉄需要に戻し、輸入棒鉄・スクラップから満たした分を引く。ε は 0.5、感度 0.25・1.0。対象年代・品位を揃えた自己価格弾力性は未確認。 [MET1a §2.1](MET1a.md#21-製鉄と製鋼)、[ECON1b §2](../economy/ECON1b.md#2-初期値と出典の区分)。

## 2. 名目価格と銀/kg

[BAL7b §2](../economy/BAL7b.md#2-工業化前概ね-17501810-年の一次史料調査と換算) の £1＝800 銀を使用。英貨 1 £/LT＝0.787365 銀/kg、£1＝20s.＝240d.。取引地・品位・関税の異なる引用値と、税関の単位価額はそれぞれ独立した比較。ポンド換算は金額の表示を揃えるもので、各年の購買力は補正していない。

| 原表の位置と品種 | 名目価格 £/LT（£–s.–d. 表記を含む） | 銀/kg [推算] |
|---|---:|---:|
| 英国、English in Pigs（燃料・品位の区別なし）。Tooke の市況表、1782／1788／1794／1804 年。 [Scrivenor pp.405–406][S] | 6–7¼／3–5／5–8／7–9 | 4.72–5.71／2.36–3.94／3.94–6.30／5.51–7.09 |
| 1794 年英国の地域例。Tintern 木炭銑／コークス銑の比較。後年の史料研究からの転載値。 [Kitsikopoulos pp.15–16 本文・注 25（Davies p.139）][KIT] | 8–8¼／5¼–6½ | 6.30–6.50／4.13–5.12 |
| 英国向けスウェーデン棒鉄の平均。1782–1795／1795–1803／1820 年以降。関税前、製錬燃料の区別なし。 [French p.111、Swedish bars 欄][FF] | 16／22–10–0／約 13 | 12.60／17.72／約 10.24 |
| 英国、1840–1849 年の銑鉄平均／英国棒鉄 1840→1843 年。燃料別内訳なし。 [French p.110、Protection of Prices、p.63 本文][FF] | 3–5–0／9→4–10–0 | 2.56／7.09→3.54 |
| フランス、1847 年。木炭銑／コークス銑／木炭仕上げ棒鉄／石炭仕上げ棒鉄。 [Journal p.394、燃料別の銑鉄・棒鉄原表][FR] | 8–2–0／6–4–7／20–14–4／14–1–2 | 6.38／4.90／16.31／11.07 |
| 同、1850 年。 [Journal p.394、同列][FR] | 5–17–10／4–14–3／14–19–4／9–19–5 | 4.64／3.71／11.78／7.85 |
| 同、1852 年。 [Journal p.394、同列][FR] | 6–11–7／5–1–0／17–3–0／10–19–0 | 5.18／3.98／13.50／8.62 |

1856 年の英国誌は仏鉱山行政統計を英貨と ton で掲げ、p.395 で同じ値を英国の ton 当たり棒鉄価格と比較している。英誌の ton を LT と読んだ推算で、仏原表の換算過程は未照合。仮にメートルトンなら銀/kg は表より約 1.60% 高い。木炭銑のプレミアムには用途・品位も含まれる。棒鉄の「木炭／石炭」は棒鉄製造側の区分。**[暫定] P₀ は 6.40 銀/kg 銑鉄**。1794 年 Tintern の木炭銑の中点を丸めた。コークス銑の安価な地域例（4.13–5.12）と、仏木炭銑（4.64–6.38）を感度比較に使える。 [Journal pp.393–395][FR]、[Kitsikopoulos pp.15–16][KIT]。

## 3. 在来供給の費用帯と能力

- **木炭炉の費用 [史料]**。Alabama の 1 事業所の炉前費用／売値は 1875 年 19.67／25.00、1880 年 15.23／27.20 米ドル/ton（費用／売値は 0.79／0.56）。冷風・熱風の双方を扱う炉。地代・鉱業権料の算入は不明で、一般経費・事故・炉内張替えは範囲外。仏木炭銑の燃料費だけでも 1847／1850／1852 年に £4–12–7／£3–5–2／£3–7–2 per ton pig（3.64／2.57／2.64 銀/kg、同年の売値の約 51–57%）。ゲームの木炭購入価格 3.15 銀/kg で木炭 1–2 kg/kg 銑鉄を買うだけで 3.15–6.30 銀/kg 銑鉄。自家製炭と購入、鉱石を運ぶ距離、燃料と融剤を含む費用には幅が出る。 [1880 年 Census vol.20 p.124、Alabama の費用表][W]、[Journal p.395、燃料費の段落][FR]、[MET1a §6.2](MET1a.md#62-費用既存単価を用いた感度であり原価の確定値ではない)。
- **木炭炉の能力 [史料／推算]**。英国の 1740 年は 59 炉 17,350 LT/年（平均 299 t/年/炉）、1788 年 England & Wales の木炭炉は 24 炉 13,100 LT/年（555 t/年/炉）。Hopewell は単炉で約 1,000 原典 ton/年（ton 種別の明記なし）。稼働日ベースの Flaxley 1802 年頃は約 20 LT/週（2.90 t/日）、Tintern 操業時は 28–30 LT/週（4.06–4.35 t/日）。米国 1880 年調査は多くの木炭炉を年 9–10 か月稼働と記す。 [Scrivenor pp.56–57・86][S]、[NPS Area III][HOPE]、[Nicholls pp.54–55、Mushet と Budge の記録][NICH]、[1880 年 Census vol.20 p.111、Regularity of employment][W]。
- **輸入費用・量 [史料／推算]**。米国の年度 1844／1848／1851 の輸入銑鉄は 14,994 LT／51,632 LT 1 cwt／67,249 LT 10 cwt。税関単位価額 13.42／15.79／11.71 米ドル/LT に関税 9 米ドル/LT／30%／30% を加えると 22.42／20.53／15.22 米ドル/LT。都市への内陸費用は別途。米国の全国銑鉄見掛け消費に占める輸入残の比率は暦年産出 1879／1880／1890 の行で 21.56／9.77／0.88%。観測された輸入は輸送能力の下限の参考。原価・産出・輸入を同時に追える初期の単一都市の分布は未確認。ドルは英ポンドの固定換算の対象外。 [Treasury p.84、S No.2 の Pig Iron 欄][US]、[Statistical Abstract 表 178、最終列][SA]。
- **運賃の起点 [史料／推算]**。1856 年の南ウェールズ銑鉄の例では 2,240 lb の販売重量あたりの製造費 £2–16–6 と積出港までの推定 5s. で計 £3–1–6（2.42 銀/kg）。1855 年の仏輸入関税 £1–15–4/LT も足した概算は £4–16–10（3.81 銀/kg、海上運賃・荷役・輸入者の経費を除く）。港での競争を強くする感度ではこの水準も参照できる。 [Journal p.395、仏新関税、p.396、南ウェールズの製造費][FR]。

| 在来供給 [暫定] | 限界費用帯 [cₗ, cₕ] | 最大供給 K | P₀ での供給 |
|---|---:|---:|---:|
| 地元の木炭炉 | 0.65–1.35 P₀（4.16–8.64 銀/kg） | 1.50 D₀ | 0.75 D₀ |
| 都市に到着する輸入銑鉄 | 0.80–1.20 P₀（5.12–7.68 銀/kg） | 0.50 D₀ | 0.25 D₀ |
| ECON1b の単一帯で近似する場合 | 0.65–1.35 P₀ | 2.00 D₀ | 1.00 D₀ |

費用帯は史料の売値・費用比とゲームの燃料費を参考に置いた仮の一様分布。上下限と輸入比率は史料の実測分位ではない。二帯版は供給 S＝Σ Kᵢ·clamp((p−cₗᵢ)/(cₕᵢ−cₗᵢ), 0, 1)。単一帯は初期均衡を再現し、価格変化時の置換は二帯版と異なる。人口 3 万人の例で地元 K＝270 t/年、輸入 K＝90 t/年。前者は 1740 年級の炉 1 基相当のうち都市に出せる量の目安。後者は到着枠で、輸送をモデル化する場合は経路の空きと供給元の能力で制限する。同じ供給枠を複数都市で使い回さない。輸入枠のない都市は木炭だけの K＝2 D₀ を初期均衡の比較ケースとする。地元能力を 1.5 D₀ のまま輸入を止める試験では、価格上昇を許す。 [ECON1a §4・§6](../economy/ECON1a.md#4-モデル案)。

## 4. 炉の比較資料

### 燃料・送風・規模

原単位は高炉に装入した燃料の質量／銑鉄の質量を基本にし、燃料の水分基準が史料で不明な場合は記録する。炉頂ガスの自家利用、予熱用の外部燃料、送風動力は別の欄とする。

| ケースと原表の位置 | 送風温度・炉寸法・産出 | 燃料原単位 t/t 銑鉄 |
|---|---|---:|
| Ulverston 1738／1887、木炭・冷風。 [Turner p.197、Macadam の装入表][T] | 1887 年頃の炉高約 30 ft（9.14 m）、最大 30 LT/週（4.35 t/日）。冷風の温度実測なし | 木炭 35／40 cwt/LT → **1.75／2.00** |
| Hopewell、木炭。 [NPS Area III・炉の寸法は MET1a H4][HOPE] | 炉高の記録 30–35 ft（9.14–10.67 m）、年産約 1,000 原典 ton、送風温度の数値なし | **1–2**、鉱石約 2 t/t |
| Clyde 1829、コークス・冷風。 [Clark pp.374–378・381、1829 Average 行][C] | 冷風の実測温度なし。送風口から装入口まで約 40 ft（12.19 m、p.375）。3 炉で 110 LT 14 cwt 2 qr/週 → **5.36 t/炉日** | p.378 の丸め済み週量 403/111 → **3.63 コークス**。p.381 の原炭は 8 LT 1 cwt 1 qr/LT → **8.0625** |
| Clyde 1830、コークス・熱風。 [Clark pp.376–378・381–382][C] | 約 300 °F（149 °C）、3 炉で 162 LT 2 cwt 2 qr/週 → **7.84 t/炉日** | 376/162 → **2.32 コークス**。原炭 **5.1625**＋送風予熱用 **約 0.40** → **約 5.56** |
| Clyde 1833、生石炭・熱風。 [Clark pp.377–378・381–382][C] | 600 °F 超（316 °C 超）の記述。4 炉で 245 LT/週 → **8.89 t/炉日** | 生石炭 **2.2625**＋送風予熱用 **約 0.40** → **約 2.66** |
| フランス 1847–1852 年の集計。 [Journal p.395、燃料原単位の段落][FR] | 送風別の分割なし | 木炭 **1.415**、コークス **1.85** |
| Neuberg 1870 年代、木炭・熱風、灰色 Bessemer 銑。 [Britannica 第9版 Iron p.316、Tunner 1873 p.442 の記録][EB] | 送風 200→500 °C | 木炭 23–24→19–20 cwt/LT、**1.15–1.20→0.95–1.00** |
| Pine Grove 1879、同じ炉で木炭／コークス・熱風。 [Birkinbine pp.170–171、2 月の平均欄・3 月の変更試験][BIR] | 500–700 °F（260–371 °C、平均 316 °C）。炉内有効高 36 ft 6 in（11.13 m）、炉腹 9 ft 4 in（2.84 m）。木炭 95 原典 ton/週（13.9 t/日）、コークス 99 原典 ton/10 日。送風量・配合・試験期間も変化 | 木炭 2,531 lb／原典の 2,260 lb ton → **1.12**。コークスは 346,000 lb を 99 原典 ton で割り **約 1.55** |
| 英国 1895、コークス。 [Turner p.107、Details of Construction と直後の本文][T] | Lowmoor 冷風 70 ft 高・炉腹 18 ft、350 LT/週（50.8 t/日）。Dowlais/Cardiff 熱風約 1,300 °F（704 °C）、75 ft 高・炉腹 20 ft、1,400 LT/週（203 t/日）。Eston 92 ft 高・炉腹 23 ft、熱風の温度は定性的、約 1,000 LT/週（145 t/日） | Lowmoor **1.90**、Dowlais **1.00 未満**、Eston **0.95**（38／20 未満／19 cwt/LT） |
| 米国 1909、高炉集計。 [1910 Census bulletin p.48、Blast furnaces—Materials and products][C10] | 全国集計。炉・使用燃料の混在あり | コークス 31,436,536 short ton ÷ 銑鉄 25,651,798 LT → **1.094**。鉱石 **1.885**、融剤 **0.529**（いずれも LT/LT） |

Clyde は Neilson の 1828 年特許後の実操業。1829→1830 年のコークス約 36% 減は、同じ送風機での実績差で、鉱石・石灰石の装入比も変化した（Clark p.382）。1833 年は燃料も変わる。予熱炉は外部から石炭を焚いた事例で、MET1d の炉頂ガス回収炉の効率を直接は示さない。後期コークス 0.8–1.5 t/t は設計上の比較幅。Clyde、フランス中期集計、Lowmoor 冷風はこれを上回る。 [Clark pp.375–382][C]、[Royal Society の特許年記録][NEIL]、[MET1d 決定 3–4](../design/met1d-iron-industry.md#決定)。

### スラグの組成と出滓の窓

| 原表の試料（質量 %、原表の酸化物基準） | CaO | SiO₂ | Al₂O₃ | FeO | CaO/SiO₂ [推算] |
|---|---:|---:|---:|---:|---:|
| Dowlais 1859、熱風・コークス、13 炉平均。 [Turner p.226 上段][T] | 30.99 | 41.85 | 14.73 | 2.63 | 0.74 |
| 同、白銑 12 炉の成分別最小–最大。 [Turner p.226 下段][T] | 23.81–34.32 | 39.09–45.23 | 11.55–17.14 | 1.29–6.91 | 0.526–0.878（独立端点による外包） |
| 同、灰銑 1 炉。 [Turner p.226 下段][T] | 32.82 | 38.48 | 15.13 | 0.76 | 0.85 |
| Tipton Green、鋳物銑。 [Turner p.227、Pilkington の対分析][T] | 41.26 | 39.40 | 13.30 | 0.95 | 1.05 |
| Edgar Thomson 1902／Bilston 1903、灰銑。 [Turner p.227、自研究室試料 No.1–2][T] | 42.88／40.31 | 34.58／29.81 | 14.67／19.94 | 1.23／微量 | 1.24／1.35 |

**[暫定] 四酸化物に限った組成窓**。判定用に CaO・SiO₂・Al₂O₃・FeO の実質量の和を 100% として、CaO 25–47%、SiO₂ 33–56%、Al₂O₃ 11–23%、FeO 0–9%、かつ B₂＝CaO/SiO₂ が 0.52–1.36。上表の四成分への射影と白銑の外包を丸めた。判定の射影だけに使い、MgO、MnO、CaS 等の実在庫・収支は維持する。少なくともスラグ相の質量と SiO₂ が正の場合に評価する。四成分の同時成立と熱収支からの溶融条件を両方確認し、窓外または熱不足では出滓・生産を落とす。歴史試料は流出したスラグの例で、組成範囲だけで液相線や粘度は決まらない。溶融条件の数値は別途検証が必要。特に木炭炉のガラス質スラグ（Turner p.197）への一般化は保留。 [Turner pp.197・221–223・226–227][T]。

### 銑鉄の元素組成

| 原表での銑鉄の区分（質量 %） | 全 C [推算] | Si | S | P |
|---|---:|---:|---:|---:|
| Haematite、No.1〜斑銑。 [Turner p.280 表 1][T] | 3.09–3.70 | 1.10–2.85 | 0.03–0.48 | 0.03–0.04 |
| Cleveland、No.1〜白銑。 [Turner p.280 表 2][T] | 3.05–3.64 | 0.67–3.50 | 0.05–0.40 | 1.55–1.69 |
| Staffordshire All-Mine 冷風、No.1〜白銑。 [Turner p.280 表 3][T] | 2.20–3.70 | 0.71–1.92 | 0.02–0.19 | 0.47–0.71 |
| Forest of Dean、No.1〜白銑。 [Turner p.280 表 4][T] | 3.22–4.29 | 0.305–1.073 | 0.011–0.093 | 0.059–0.070 |
| Tipton Green、鋳物銑の同時試料。 [Turner p.227][T] | 3.150 | 2.839 | 0.047 | 2.805 |

全 C は黒鉛炭素と化合炭素を試料ごとに加算。微量／空欄の桁は補わない。初期の C 3.5–4.5% は [設計上の簡略化] で、一部の灰銑を覆う。白銑や同じ分類の低 C 例は範囲外として記録する。S・P・Si は入力ロットにある元素のみ、分配係数で銑鉄と他の流れへ配分する。製品中の範囲から入力品位や分配係数を一意に求められない。P の少ない銑鉄と多い銑鉄を別の参照にし、元素を目標品位へ強制補正しない。 [MET1d 決定 3](../design/met1d-iron-industry.md#決定)、[Turner pp.224・280][T]。

## 5. MET1d-2 比較表の案

史料比較では条件を先に指定し、予測値・参照範囲・差・理由を保存する。史料が一点だけの場合はその値を記録して差を報告し、合否幅を測定誤差と見なさない。

| 試験 | 記録・判定 |
|---|---|
| 保存・範囲外の境界 | Fe・C・O・Ca・Si・Al・N と追跡対象 S・P の入出庫、全質量、エネルギー差を検査。供給不足、予熱なし、排ガス回収停止、冷却・詰まりも含む。保存違反は不合格。適用外はその理由と残存量を記録。 |
| 小型木炭・冷風 | 例として 9–11 m 級。木炭 **1–2 t/t** と照合し、Flaxley・Tintern の稼働約 **2.9–4.4 t/炉日** と年産能力を別欄で比較。鉱石品位、スラグ量、稼働時間の違いを記録。 |
| 初期コークス・Clyde | 冷風（試験入力は [暫定] で 15 °C）と 149 °C に対し、史料装入を与えられる場合に **3.63→2.32 t/t** と **5.36→7.84 t/炉日** を照合。さらに同じ炉・同じロットで送風温度だけを変え、安定運転で必要燃料・予熱量・回収ガス量を記録。歴史上の 36% を試験の定数にしない。1833 年の生石炭は比較文脈。 |
| 木炭熱風・後期コークス | Neuberg 200→500 °C の **1.15–1.20→0.95–1.00 t/t** と、1895 年の熱風コークス **0.95・1.00 未満**、設計比較幅 **0.8–1.5 t/t** を、該当する炉・鉱石条件で照合。低品位鉱・大きな熱損失の条件での上振れも記録。全国集計 1.094 は桁の比較。 |
| 溶融・出滓 | Dowlais 平均、Tipton、Edgar Thomson の四成分射影を窓内の点にする。同じ組成で熱だけ不足する試験、十分に加熱しても組成が窓外の試験、境界の上下、SiO₂＝0 を用意。出滓が減った分は炉内残留側の収支へ。 |
| 銑鉄品質 | C 3.5–4.5% の簡略化と、灰銑・低 P・高 P の対応する出典の範囲を比較。入力 S・P・Si の単独変更、供給ゼロ、灰への分配を記録。未表現の鉱石・副成分を必要とする史料は条件不足として残す。 |
| 市場 | q＝0 で p＝P₀、S＝D₀。少量と K 相当の投入、輸入費・到着能力の変更で残余需要と数量記録を確認。複数都市での輸入在庫の一貫性、同一入力の決定論、保存・復元・日送り性能は実装時に確認。 |

## 出典の利用条件

[LEDGER1b](../core/LEDGER1b.md#許諾の監査規模) と同じく、数値の出典・原表位置・単位・利用条件を追跡する。米国連邦報告は米国政府著作物の公開原典、NPS は明記された第三者資料を除き同機関作成の公有資料。1821 年の英国政府人口集計は公表済み Crown copyright の保護期間満了、1841–1912 年刊行物は公有の原版の数値を参照。Kitsikopoulos 論文は CC BY 4.0 で、掲載箇所・著者・引用元を記した。復刻画像・現代版の編集物・表の画像は収録していない。商用利用が確認できない現代の数表は採用していない。 [米国 17 USC §105](https://www.govinfo.gov/content/pkg/USCODE-2024-title17/html/USCODE-2024-title17-chap1-sec105.htm)、[Census の利用・出典方針](https://www.census.gov/about/policies/citation.html)、[NPS の利用条件](https://www.nps.gov/aboutus/disclaimer.htm)、[英国国立公文書館の Crown copyright FAQ](https://www.nationalarchives.gov.uk/information-management/re-using-public-sector-information/crown-copyright-faqs/)。

[S]: https://archive.org/details/gri_33125001394200 "Harry Scrivenor, A Comprehensive History of the Iron Trade (1841)."
[GB]: https://upload.wikimedia.org/wikipedia/commons/b/b0/Abstract_of_the_answers_and_returns_made_pursuant_to_an_act%2C_passed_in_the_first_year_of_the_reign_of_His_Majesty_King_George_IV%2C_intituled_%28IA_abstractofanswer00grea%29.pdf "Great Britain, Population Abstract (1821 returns)."
[POP]: https://www2.census.gov/library/publications/decennial/1960/population-pc-a1/15611126ch1.pdf "US Census, 1960 Census of Population, Table 1."
[US]: https://tile.loc.gov/storage-services/service/ll/llserialsetpdf/00/63/7_/00/_0/0/00637_00_00/00637_00_00-016-0018-0000/SERIALSET-00637_00_00-016-0018-0000.pdf "US Treasury, Report of the Secretary of the Treasury (1851), Doc. No. 18."
[SA]: https://www2.census.gov/library/publications/1893/compendia/statab/15ed/1892-03.pdf "US Treasury Bureau of Statistics, Statistical Abstract of the United States, 1892, No.178."
[NPS]: https://home.nps.gov/hofu/learn/historyculture/iron-making.htm "NPS, Iron Making — Hopewell Furnace."
[USES]: https://www2.census.gov/prod2/decennial/documents/1880a_v19-02.pdf "US Census, Tenth Census, vol.19, Covington."
[FR]: https://upload.wikimedia.org/wikipedia/commons/c/ca/Journal_of_the_Society_of_Arts%2C_Vol._4%2C_no._179_%28IA_jstor-41323597%29.pdf "Harry Scrivenor, The Manufacture and Trade of Iron in France, Journal of the Society of Arts, April 25, 1856, No.179."
[FF]: https://upload.wikimedia.org/wikipedia/commons/0/0e/Cornell_University_Library_digitization_%28IA_cu31924030097731%29.pdf "B. F. French, History of the Rise and Progress of the Iron Trade of the United States (1858)."
[KIT]: https://revistes.ub.edu/index.php/HistoriaIndustrial/article/download/47789/44010/147801 "Haris Kitsikopoulos, The British Coal Mining and Iron Smelting Industries, 2025, DOI 10.1344/rhiihr.47789, CC BY 4.0."
[W]: https://www2.census.gov/prod2/decennial/documents/1880a_v20-03.pdf "US Census, Tenth Census, vol.20, Statistics of Wages — Iron Blast-Furnaces."
[HOPE]: https://pubs.nps.gov/eTIC/HACA-HOPA/HOFU_376_135125_0001_of_0016.pdf "NPS, Hopewell Furnace planning material, Area III."
[NICH]: https://www.gutenberg.org/cache/epub/24330/pg24330-images.html "H. G. Nicholls, Iron Making in the Olden Times (1866), citing Mushet and Budge."
[T]: https://archive.org/details/metallurgyofiron00turnrich "Thomas Turner, The Metallurgy of Iron, 3rd ed. (1908)."
[C]: https://zenodo.org/records/1642818/files/article.pdf "Thomas Clark, On the Application of the Hot Blast, in the Manufacture of Cast-Iron (1836), pp.373–382."
[C10]: https://www2.census.gov/library/publications/decennial/1910/bulletins/manufacturing/manufactures-us-abstract-of-statistics-for-states-cities-and-industries.pdf "US Census, Manufactures: United States, 1910 Census bulletin (1912), p.48."
[EB]: https://en.wikisource.org/wiki/Page:Encyclop%C3%A6dia_Britannica,_Ninth_Edition,_v._13.djvu/332 "Encyclopaedia Britannica, 9th ed., vol.13, Iron, p.316."
[BIR]: https://econterms.net/pbmeyer/research/ironwork/TAIME/TAIME%20VOL%20VIII.pdf "John Birkinbine, Experiments with Charcoal, Coke and Anthracite in the Pine Grove Furnace, Pa., Transactions of the AIME, vol. VIII (1880), pp.168–176."
[NEIL]: https://catalogues.royalsociety.org/calmview/Record.aspx?id=NA7634&src=CalmView.Persons "Royal Society, James Beaumont Neilson, archival authority record."
