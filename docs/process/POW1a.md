# POW1a — 動力と電力の調査・モデル案

[フェーズ4の設計](../design/phase4-chemistry-coverage.md#作り方-設計原則)では、工業電解に先立って動力と発電を扱う。小規模な実験は一次電池で成立する。工場ではポンプ・送風機が使う軸仕事、蒸留に使える排気の熱、電解に届く直流電力をそれぞれ追えるようにする。以下の設備範囲・係数・移行方法は提案。コード調査時点は `fdfec38`。

**提案は案B**。同じ敷地に機関・軸・発電機を置く範囲で、水車と蒸気機関の立地差を出し、電池による実験から自家発電による工業電解へつなぐ。長距離送電は案Cの範囲。初期工業電解の比較ケースでは、塩素日産1 t（苛性ソーダ約1.13 tを併産）に直流約167 kWを常時要する。復水式蒸気機関の例では石炭約10 t/日、水車と発電機の例では有効落差10 m・使用流量約3.1 m³/sになる。

## 1. 史料と出力・費用の桁

### 1.1 原動機と伝動

発熱量で比較する際の仮定は石炭の低位発熱量25 MJ/kg。英馬力は0.7457 kW、仏史料の仏馬力（cheval-vapeur）は0.7355 kW。史料の揚水仕事・シリンダーの図示仕事・軸端出力・銘板値は測定境界が違う。石炭原単位から得た効率も、その史料が測った仕事の境界に対応する。

| 設備・時期 | 史料の出力・燃料原単位 | 費用・立地 |
|---|---|---|
| 水車。工業化以前から揚水・製粉、植民地期の北米では製材・鉄工にも使用 | Hopewellの製鉄所の復元水車は5〜15 hp（約4〜11 kW）。Lowellの胸掛け水車は最大約65%との記録。FrancisとBoydenが1840年代に試験した水車タービンは88%に達し、1858年のLowellでは35〜650 hp（約26〜485 kW）のBoydenタービンが56基。流水の位置エネルギーを使い、運転中の燃料消費はゼロ。上掛け・下掛けの性能差はSmeatonの1759年の実験にも記録される。 [Hopewellの水車](https://www.nps.gov/places/000/waterwheel.htm)・[Lowellの水力と効率](https://www.nps.gov/lowe/learn/historyculture/water-power-in-the-mills.htm)・[Lowellの定格](https://www.nps.gov/articles/lowell-handbook-waterpower.htm)・[Smeaton原論文](https://www.engr.psu.edu/mtah/projects/pdf/smeaton1759.pdf) | Humphreysの史料調査では、Jumples Millの1785年の10 hp水車と縮絨機で190ポンド、1800年の同公称出力のワット回転機関は704ポンド。年・費用範囲が異なる個別例。Papplewickは合計63 hpの車輪に1,950ポンド、貯水池・導水路に4,000ポンド。流量・落差に加え、水利、土木費、下流との共用が成立を左右した。 [Humphreys, pp.129–130](https://oro.open.ac.uk/57049/8/361442.pdf) |
| 風車。18世紀以前から機械駆動、19世紀の米国では井戸揚水、1880年代末には小規模発電 | USGSの1897年の揚水試験では、直径12 ft級・風速20 mph（約9 m/s）で有効出力およそ0.16〜0.5 hp（0.12〜0.37 kW、図の読取り）。1880年代末のBrush機ははるかに大きく、発電機の全負荷定格12 kW。機械と電気の出力は別の例。風が動力源で運転中の燃料消費はゼロ。 [Murphy, USGS Water Supply Paper 8, Fig. 25](https://pubs.usgs.gov/wsp/0008/report.pdf)・[Scientific American, 1890-12-20, p.389](https://0x0.la/survivorlibrary/library-scientific-american-%28series-2%29/scientific-american-1890-12-20-v63-n25.pdf) | USDAの1896年例では、鉄道から極端に遠くない大平原で8 ft級の据付・ポンプ込み70〜125米ドル、12 ft級100〜200米ドル、16 ft級175〜300米ドル。開けた場所、井戸の深さ、輸送費が効く。風待ちの間の揚水は水槽で平準化できる。 [USDA Yearbook, Irrigation on the Great Plains](https://wssa.net/wp-content/uploads/antique/USDA_1896_Yearbook.pdf) |
| ニューコメン。1712年ごろから炭鉱などの揚水 | 初期機関の図からの復元計算は水端5.5 hp、図示8.2 hp（4.1、6.1 kW）。揚水試験系列の1727年例は石炭44 lb/hp·h（26.8 kg/kWh、仮定した石炭で仕事への効率約0.54%）。Smeatonの改善例は84 lbの石炭で9.45〜9.5百万ft·lbfの揚水仕事、約17.5 lb/hp·h（約10.7 kg/kWh）。 [ASMEの図面調査](https://www.asme.org/wwwasmeorg/media/resourcefiles/aboutasme/who%20we%20are/engineering%20history/landmarks/111-boulton-watt-rotative-steam-engine.pdf)・[Allen, Fig.13](https://www.thebritishacademy.ac.uk/documents/2079/pba167p199_0.pdf)・[Lardner, The Steam Engine](https://www.gutenberg.org/files/42602/old/42602-h/42602-h.htm) | 揚水の往復動と相性がよく、燃料を売りにくい低品位炭まで坑口で使える炭鉱が有利。ClarkとJacksの北東イングランド炭鉱の再構成では1720年代は坑口炭1.6シリング/史料のton、蒸気機関一式45ポンド/hp。価格の年代・場所・費用範囲を固定した例。 [ASMEの図面調査](https://www.asme.org/wwwasmeorg/media/resourcefiles/aboutasme/who%20we%20are/engineering%20history/landmarks/111-boulton-watt-rotative-steam-engine.pdf)・[Clark & Jacks, Table 3](https://www.econ.ucdavis.edu/faculty/gclark/papers/Coal2006.pdf) |
| ワット。1769年の分離凝縮器特許、1770年代の商用機、1780年代の回転機関 | 1785年のWhitbread機は当初10 hp（約7.5 kW）、改造後15 hp。Hodge（1840）p.120の史料集計では1786年の揚水9.3 lb/hp·h（5.66 kg/kWh）、Fareyが報告したワット型回転機関10.5 lb/hp·h（6.39 kg/kWh）。25 MJ/kgでそれぞれ約2.5%、2.3%。 [Whitbread機の所蔵記録](https://collection.powerhouse.com.au/object/7177)・[Hodge, p.120](https://tile.loc.gov/storage-services/public/gdcmassbookdig/steamengine00hodg/steamengine00hodg.pdf) | 上の700ポンド級の回転機関例に加え、Boulton & Wattの揚水機の契約には、従来機に対する節炭を基準とした割増料の例がある。凝縮器・給水の設備費と引き換えに、石炭の搬入が高くつく立地でも運転費を抑えられた。 [Powerhouse Collection](https://collection.powerhouse.com.au/object/7177) |
| 高圧の蒸気機関。1800年代初頭からTrevithick、続いてWoolfとコーンウォールの膨張・凝縮式 | Trevithickの初期ボイラーの例は約40〜50 psi、同時代のワット機は約4 psi（資料の作動圧の比較）。Allenの揚水系列後半は3〜4 lb/hp·hの桁（1.82〜2.43 kg/kWh、仕事への効率約5.9〜7.9%）。Croftonの1846年Harvey機の保存施設公表値は図示42 hp（31 kW）。異なる機関・試験の値で、高圧化だけでこの原単位を得るという意味ではない。 [Cornish Mining World Heritage Site](https://www.cornishmining.org.uk/about/mining-in-cornwall-and-west-devon/inventions-and-technology/engines-and-steam-technologies)・[Allen, Fig.13](https://www.thebritishacademy.ac.uk/documents/2079/pba167p199_0.pdf)・[Crofton No. 2](https://www.croftonbeamengines.org/engines/no-2-engine-harvey-of-hayle/) | Croftonの機関費は当時1,636ポンド。炭田のないコーンウォールは海上輸送の石炭を使い、節炭への誘因が強かった。用途が揚水のビーム機関と、回転軸で発電機を駆動する機関は別の設備として扱う。 [Crofton No. 2](https://www.croftonbeamengines.org/engines/no-2-engine-harvey-of-hayle/)・[Cornish Mining World Heritage Site](https://www.cornishmining.org.uk/about/mining-in-cornwall-and-west-devon/inventions-and-technology/engines-and-steam-technologies) |

- **軸・ベルト。** Lowellでは水車から主軸、分岐軸、各機械へ伝えた。初期の歯車・軸に加え、1828年に革ベルトとプーリーによる方式が導入された。ソルベー工場の1906年の史料では100仏馬力（約74 kW）のうち圧縮機50、他の機械38、伝動摩擦12仏馬力。施設内伝動の損失を見積もる一例で、一定の普遍値にはしない。 [Lowell National Historical Park](https://www.nps.gov/lowe/learn/historyculture/water-power-in-the-mills.htm)・[PROC2 §2–3](PROC2.md)
- **人力・家畜。** 地球の参考値は、人の持続出力75 Wを上限とするFAOの例、馬の牽引500 W・18 MJ/日。異星の作業者・役畜に対する初期の仮定には使える。例えば人75 W・8時間で0.60 kWh/人日、役畜は18 MJで5.0 kWh/頭日、どちらも伝動損失の前。人員、飼料、休息と保守が費用になり、手回し攪拌、小型揚水、粉砕に向く。 [FAO, Energy for agriculture, Table 2.5](https://www.fao.org/4/X8054E/x8054e05.htm)

### 1.2 一次電池、自家発電、送電

| 時期・設備 | 規模、費用、立地への効果 |
|---|---|
| 1800年 ボルタの電堆、NicholsonとCarlisleの水の電解。1836年 ダニエル電池 | 電池があれば発電所の遠い研究室でも直流で実験できる。電堆は分極で電流が落ち、ダニエルの分離した電解液では持続供給を改善した。1836年の追加報告に20セルの例。理想化したZn/Cuセルの標準起電力は約1.10 V/セルで、実負荷の電圧・電流は内部抵抗等にも依存する。1884年の電気技術誌の試算では、電気出力5 hpを7時間供給する場合に亜鉛由来の一次電池が17シリング3ペンス、蒸気・発電機・蓄電池の例が2シリング9ペンス。これは当時の条件付き試算で、ダニエル電池の価格表ではない。 [Volta原論文](https://library.si.edu/digital-library/book/onelectricitye9021800volt)・[Nicholson/Carlisle原報告](https://knowledge.electrochem.org/estir/hist/hist-38-Nicholson-dl.pdf)・[Daniell, 1836](https://knowledge.electrochem.org/estir/hist/hist-18-Daniell-1.pdf)・[Daniell追加報告](https://upload.wikimedia.org/wikipedia/commons/8/81/Additional_Observations._on_Voltaic_Combinations._%28Abstract%29_%28IA_jstor-110496%29.pdf)・[Scientific American Supplement No.430](https://www.gutenberg.org/ebooks/8484) |
| 1840年代の磁石発電機、1870年代から実用規模のダイナモ | BirminghamではWoolrichの磁石発電機を1840年代のめっきに使用。Gramme機は1870年ごろの実機が残る。1880年のEdison機の試験記事には外部に出た電力の効率83.9%の例があり、小型の初期機全体に適用できる値ではない。Griesheimの1890年工場では構内の蒸気機関と約60 kWの直流ダイナモを採用。同工場の原料・アルカリ製品はカリウム系で、NaOHの原単位には使えない。設備費は原動機・発電機・建屋・ボイラーに分かれるが、この工場の発電機単体価格は未確認。 [Woolrichの史料と実機研究](https://journal.sciencemuseum.ac.uk/article/photography-and-electroplate-in-1840s-birmingham/)・[Gramme実機](https://collection.sciencemuseumgroup.org.uk/objects/co36528/early-gramme-dynamo-c-1870)・[Scientific American, 1880-05-15の試験報告](https://www.survivorlibrary.com/library/scientific-american-1880-05-15-v42-n20.pdf)・[Matter & Fingerの企業史料調査, p.29](https://www.deutsches-chemie-museum.de/de/datei/anzeigen/id/4849%2C1089/heft_48_inhalt_seiten_1-86_combinepdf-37.pdf) |
| 1880年代の直流配電 | 1882年のPearl Streetは石炭蒸気機関、110 V直流、設置されたダイナモは1基約100 kW、初期供給地区約0.65 km²。土地・発電所・配電工事を含み約30万米ドル。導体の銅費が大きく、三線式110/220 Vで削減した。直流でも1882年のMiesbach–Münchenで約2 kV・57 kmの小出力実証がある。 [Pearl Streetの工学史料](https://ethw.org/Milestones%3APearl_Street_Station%2C_1882)・[Edison Papers, pp.426–427](https://edison.rutgers.edu/images/innovations/EL/PearlStreetHeadnote.pdf)・[VDEの記念碑資料](https://www.vde.com/de/geschichte/karte/bayern/gedenkstein-miesbach) |
| 1890年代の高圧交流送電 | 1891年のLauffen–Frankfurtは水力を約175 km先に送る三相交流の実証。試験報告の6回平均では落差3.75 mで水車軸端232メートル馬力（約171 kW）。水車軸から受電側変圧器の出力までの効率は試験平均73.5%。Niagaraの1895年の発電機は1基5,000 hp（約3.7 MW）、1896年は11 kVでBuffaloへ送電。1895年の設計側の比較では、銅の増設費と損失の費用を比較し、負荷の稼働時間や供給規模で、送電された水力と現地蒸気のどちらが経済的かが変わる。 [同時代のLauffen報道](https://dingler.bbaw.de/articles/mi281ba12_2.html)・[試験委員会報告の要約](https://dingler.bbaw.de/articles/ar292071.html)・[Niagara 1895年の報道](https://fraser.stlouisfed.org/title/commercial-financial-chronicle-1339/july-13-1895-529992/fulltext)・[Niagara 1896年の報道](https://reference.insulators.info/publications/view/?id=10256)・[Stillwellの費用比較](https://reference.insulators.info/publications/view/?id=578) |

史料は無料で閲覧できる原報告・所蔵資料・研究から選んだ。SmithsonianのVolta原論文は米国内著作権なしの表示、Science Museum GroupのGramme機は目録項目CC0・説明CC BY 4.0（画像は別条件）、欧州委員会のBREFは出典明記で転載可と確認した。ベルリン・ブランデンブルク科学アカデミーのPolytechnisches Journal本文のデジタル化はCC BY-SA 4.0。その他の公開資料の個別の再配布条件は未確認。本文では出典を明記して事実・計算結果を要約し、原文・画像・表・外部データファイルの取り込みは行っていない。通貨額は当時の表示のまま。ゲーム内の銀への換算は未校正。

## 2. 現行コード

| 対象 | 動力、燃料、熱の境界 |
|---|---|
| アンモニア法ソーダ（PROC1〜2） | `ChemicalUnit::EngineHouse` が蒸留器と一体。窯・焼成のCO₂を送る圧縮機2台は理想気体の断熱仕事÷0.81、母液等の揚水は質量流量×重力×15 m÷0.75で、いずれも蒸気側の**図示**Wを計上する。PROC2の補機は伝動摩擦込み120仏馬力·時/t（約88.3 kWh/t）の経験換算で、真空・水・鹹水のポンプ、攪拌、粉砕、昇降等を含む。1 tは純Na₂CO₃。設備ごとの回転数や受取可能な軸出力は持たない。 [soda.rs](../../crates/chemifacta-process/src/soda.rs#L502-L552)・[chemical_unit.rsの仕事計算](../../crates/chemifacta-process/src/chemical_unit.rs#L277-L330)・[fuel.toml](../../data/process/fuel.toml#L99-L114) |
| 同機関室の燃料と排熱 | ボイラー熱は `max(機関に送る蒸気熱, 蒸留熱 + 図示仕事)`。排気で蒸留を加熱し、必要な場合は生蒸気を足す。ボイラー効率0.6667で純炭素燃料へ換算し、燃料・酸素・排ガスを `Combustion` に載せる。PROC1は24 lb蒸気/英図示馬力·時、PROC2および現行の版3構築経路は25 kg蒸気/仏馬力·時の背圧想定。通過流はそのまま通し、仕事は末端で放熱されたものと集約する。蒸気圧・過熱・機関の給復水は追わない。 [soda.rsの版選択](../../crates/chemifacta-process/src/soda.rs#L430-L458)・[chemical_unit.rsのボイラー計算](../../crates/chemifacta-process/src/chemical_unit.rs#L433-L489)・[PROC1 §4](PROC1.md#4-動力の式物理の仕事--当時の機関の効率) |
| 工程の熱と仕事、PROC3〜5 | `UnitResult` の収支は流れの生成・顕熱エンタルピー、外部熱、放熱、燃焼を扱う。汎用の軸仕事・電力の入出力はまだない。PROC3の蒸留とPROC4の石灰乳モデルは石灰の溶解・滞留等を改善し、熱・流量・必要揚水へ影響する。撹拌機の独立した負荷・回転数・物質移動の相関は未実装。PROC5の鹹水精製は試薬・固液分離・熱・設備能力を扱う。精製固有の軸負荷は未校正で、PROC2補機の一括値から精製分を取り出せない。PROC5b.1の直火・生蒸気のサイジングは熱能力の変更。 [unit.rs](../../crates/chemifacta-process/src/unit.rs#L50-L83)・[PROC3](../core/PROC3.md)・[PROC4b](PROC4b.md)・[PROC5a](PROC5a.md)・[PROC5b](PROC5b.md)・[capacity.rs](../../crates/chemifacta-economy/src/regional/capacity.rs#L513-L535) |
| ルブラン法、鉛室法、製塩 | ルブラン法のPROC1モデルは手練りの黒灰炉を基準とし、回転炉・液の揚水に汎用動力を課さない。鉛室法は給蒸気の熱を計上し、ポンプが共通設備の建設費に含まれる。製塩所はパン・乾燥の炭素燃料を収支へ入れ、池の鹹水揚水はm³/人日から人員・賃金へ換算する。どちらも独立した軸供給量はない。 [PROC1 §2](PROC1.md)・[鉛室の工程熱・建設費](../../crates/chemifacta-industry/src/lead_chamber.rs#L291)・[製塩の燃料](../../crates/chemifacta-industry/src/saltworks.rs#L250-L272)・[製塩の人員](../../crates/chemifacta-industry/src/saltworks.rs#L468-L478) |
| 鉱山（MINE1） | 坑内の巻上げ・排水は鉱量、深度、鉱石当たり湧水量、機械効率から仕事を算出し、PROC1の係数で燃料熱GJへ換算する。経済側は外部熱単価を掛けて燃料費を記帳する。鉱山用燃料の現物払出し・給復水・燃焼排ガスの動力収支はこの経路にはない。露天掘りの同項はゼロ。 [mine.rsの燃料熱](../../crates/chemifacta-economy/src/regional/mine.rs#L156-L177)・[運転費・帳簿](../../crates/chemifacta-economy/src/regional/mine.rs#L737-L775) |

### 地域水系の再利用

- **流量の基礎はある。** M10は `River` に経路、互いに重複しない流域面積、流出率、日量 `last_daily_flow` を持つ。自然流出は面積×年降水量×流出率÷365。面積0の支流経路（温泉の支流を含む）にも地形上の経路はあるが、流域予算の二重加算を避けるためM10では独立の日量を持たない。この0から取水点流量を判定しない。 [world/model.rs](../../crates/chemifacta-world/src/model.rs#L499-L524)・[world/simulation.rs](../../crates/chemifacta-world/src/simulation.rs#L292-L301)
- **稼働中は環境側の区間流量を使う。** M13は地形の下流方向に沿ってセルごとの自然流出を配分し、取水で減った区間滞留量を補い、残りを下流へ送る。`reach_min_daily_flow` は現状、季節変化なしの自然日量の代理（取水後の実績とは異なる）。`WaterDay.discharged` は実績。`arriving_water` は対象区間自身の自然流入を含まず、上流湖の越流も予告できない。建設見積もりには自然日量、運転には既存取水・必要な下流流量を考慮した当日予算が必要。 [環境の流域割付け](../../crates/chemifacta-environment/src/world.rs#L105-L163)・[流量照会](../../crates/chemifacta-environment/src/lib.rs#L290-L324)・[日次放流](../../crates/chemifacta-environment/src/lib.rs#L825-L910)
- **落差は地形から候補を推算できる。** `Terrain::elevation_mm`、`downstream`、湖・海の水面標高がある。基準地形は250 m格子。河床点の標高差は概査の上限で、発電用の有効落差ではない。安定した区間IDに取水口と放水口を結び、両端の水面標高差から導水損失を引く。水路の浅深、背水、季節渇水、堰・導水路の建設と水利は要追加。湖の下流は越流の経路・量を明示する場合だけ候補にする。 [地形API](../../crates/chemifacta-world/src/model.rs#L65-L103)・[基準地形](../../data/world/region.toml)・[W1.2の平野と越流](../planet/W1_2.md)
- **既存地域の桁。** 40 km四方すべてを集水面積とした自然河川流出の上限は、地域1（塩湖盆地）0.114、地域2（沿岸）5.33、地域3（石炭・鉄の丘陵）0.256、地域4（火山地帯）0.457、地域5（沖積平野）11.42 m³/s。地域6（乾燥高原）は既定流出率8‰を継承するため約0.049 m³/s。どれも水域面積・分流・取水控除前の自然流出上限で、越流や潮汐の発電能力は表さない。地域5は既存の生成確認で湖の越流約11.4 m³/sだが、放水点で利用可能な落差は未確認。地域3で比較ケースの10 m・3.1 m³/sは、自然流出だけなら地域全体でも届かない。 [地域設定](../../data/planet/planet.toml#L120-L267)・[既定値](../../data/world/region.toml)・[W1.2の規模実績](../planet/W1_2.md)
- **風況は未整備。** 現在の環境設定の2 m/sの一定風は大気拡散用。発電・風車には設置高さの風速分布か、シードから得る日ごとの風速階級と風車の出力曲線が必要。 [環境設定](../../data/environment/model.toml)・[拡散モデル](../../crates/chemifacta-environment/src/air.rs)

## 3. モデル案

| 案 | 供給の単位と初期範囲 | 利点と制約 |
|---|---|---|
| **A — 工程内の原動機** | 工程に原動機を一つ割当て、定格Wと稼働時間で日量を制限。手回し・家畜は割当てと労賃/飼料、水車なら固定サイトの流量と落差、蒸気なら燃料・給水。LABは一次電池、工業は電解設備専用の蒸気機関または水車＋直流発電機。 | 現行の機関室に最も近く、最小の縦切り。複数工程の軸の共用、背圧排熱との組合せ、複数の水力取水の競合は別途設計が要る。 |
| **B — 敷地の軸と自家発電（推奨）** | 敷地に機関・負荷を接続。人力・家畜は小負荷への直結、水車・回転蒸気機関は共用主軸へ。発電機も軸の負荷となり、敷地内の直流を電解へ送る。LABは独立した一次電池、PILOT/INDUSTRYは実際に必要な電圧・電流と定格を満たす供給を選ぶ。既存ソーダの一体機関室は互換運転の供給源として残し、明示改造した設備から移行する。 | 谷の安い水力、炭田近くの燃料と製造熱、電池の研究や発電効率を同じ収支で比較できる。取水区間・軸定格・排熱を共用できる。敷地内に範囲を絞って優先配分や水系との同期を検証できる。 |
| **C — 近距離直流と広域交流の系統** | Bに線路容量・抵抗・電圧区分・変圧・電解向けの交流→直流変換を加える。初期は構内・工業団地の直流。後に遠隔水力・炭田発電と需要地を高圧交流で結ぶ。 | 発電所と工場を分離する立地の変化が出る。地域をまたぐ供給、複数需要先の競合、線路損失と電圧許容、運転時間の一致に検証が増える。初期は明示された放射状経路に限定し、網状系統や周波数の動特性は別段階にする。 |

### Bの物理・会計境界

1. **出力と日量。** 軸・電気・熱は異なるポート。供給能力はW、当日の授受はJ（表示・照合はkWh）、電池・電解の電気量はC。日量は定格出力×稼働時間を超えない。並列の負荷は稼働時間が重なる区間で合計出力も制限する。分配は固定順（明示優先度・安定ID）とし、運転可能な最小連続負荷を持つ工程は不足時に運転可否を判定する。1日の総kWhが足りても、昼だけの電源では24時間負荷を賄えない。初版は一定出力の連続運転と所定シフトで検証する。
2. **需要の入口。** 揚水の有効仕事は `m g H`、送風は現行の断熱仕事を再利用する。いずれも外部の軸負荷にする場合は軸端基準の機械効率が要る。現行の送風0.81、ポンプ0.75は図示基準、補機120仏馬力·時/tは伝動摩擦込みなので、軸やベルトの損失をそのまま重ねない。撹拌は測った軸負荷×時間を第一候補とし、設計を変えるなら粘度・槽寸法・回転数に対応した観測から相関を校正する。
3. **蒸気。** 燃料エネルギーは燃料質量×発熱量。ボイラー熱、図示仕事、軸仕事を段階で追う。蒸気量は有効エンタルピー差と機関の実測蒸気原単位に対応させ、使用済み蒸気の回収熱は供給先の必要量・温度・稼働時刻で制限する。燃料の燃焼収支、排気の熱、給水・復水・補給・排水を同じ機関境界で閉じる。現行の燃料費・旧機関で負担していた仕事に対応する燃料を外すのは供給をこの機関に切り替えた時点。旧式一体機関室の排気で温める蒸留熱を残したまま機関だけを外すと、熱の供給源が失われる。既存施設を改造する場合は、生蒸気・別ボイラー等で不足分を埋める。
4. **水車・風車・労力。** 水車は `ρgQH_net × η水車` で拘束する。土木の取水上限・残流量・機器定格の最小が運転量を決める。取水した水と溶存成分を下流の放水点に同量返す。重複区間で同じ落差を二度使わないよう、バイパス区間は通過流量を減らし、放水後の別の落差で再利用できる。最小版は同一区間内の水量を変えない短距離の流れ込み式から。風車は風速階級ごとに `ρ空気 A v³/2` と機械出力曲線から積算する。人・家畜は労働と飼料の境界から有限の仕事を受け、食物の代謝や水分のモデルを入れるまでは境界からの入力と扱う。
5. **電池・発電機。** 一次電池は消耗する電極・電解液の物質収支と、移送電荷に応じた最大電力量を持つ。最低限、開回路電圧、負荷電圧の降下、内部抵抗、反応物残量、許容電流で拘束する。直列は電圧を、並列は供給電流を増やす。発電機の電力は軸受取仕事×効率を超えず、差は熱。電解は要求する直流と電荷が届いた分だけ進む。送電を追加する場合は `R = ρ電線 L/A`（往復導体や相数を明示）、損失 `I²R` と電圧降下、変圧・整流の効率を追う。交流を受ける装置の能力と直流電解の能力は別。高電圧が銅量・距離の経済を変え、年号や地域フラグで距離を切る必要はない。
6. **保存と原価。** 発生側の入力は、供給仕事・工程で使った熱・周囲への損失・蓄積変化の和。分配側も受取＝需要側への供給＋分配損失。集約時は燃焼の化学エネルギー、電気仕事、熱を二重に計上しない。建設費（機関、水路、軸、導体、変電）、継続費（燃料輸送、補給水、飼料、労賃、保守）を別建てにする。新設・改造時に余分な燃料を予約しないよう、稼働確定時の電力・燃料・水・生産を日次処理内でまとめて確定する。

### 研究・立地・日送り

- 研究で比較する量は、揚程と流量あたりのポンプの仕事、機関の蒸気kg/軸kWh、復水回収率、軸・発電機の効率曲線、電池の電極・電解液と内部抵抗、電解槽の電流効率と電力原単位、絶縁・導体・変換器の定格。実験・実機の出力や効率を変えると利用可能な工程が変わる。研究時の測定結果を同じ入力で再現できるようにする。
- 立地比較の順序は、水路と軸が届く谷で揚水・粉砕、昼夜の定格負荷と排熱を利用できる炭田・燃料輸送の結節点で自家発電、変圧と線路で水力から電気を運べる段階では良質な鹹水・冷却水・製品輸送に近い工場、という三つの条件を同じ候補地で再計算する。水力の土木費や渇水、石炭の着地価格と排熱価値、電線の銅費と需要規模次第で混用や立地の据置きも合理的になる。
- 現状の日次処理は負荷となる工場の計画と勘定が先、環境の流下は後。水力を加えるなら、まず自然流出と当日の確定済み取水を使う共有予算を日内に一度作る。自然流量の予告と生産依存の取水・放流を同時に最適化する反復は初版では避け、優先順位を定めて予約・実績照合する。未確定な工場の返流水や上流湖の未確定越流を供給に先取りしない。未使用の予約は解放し、失敗時は既存の日送りのトランザクションで取り消す。 [地域の日次段階](../../crates/chemifacta-economy/src/regional.rs#L3488-L3573)
- 候補区間・落差・配線トポロジーを建設や地形変更のときに計算し、毎日は既存の流下順に予算を1回配る。支流ごとに環境全セルを再走査せず、増分負荷を稼働中の発電機・需要先・接続辺の件数に比例させる。工程の化学計算は既存のバッチテンプレートを再利用できる範囲を明示し、供給量の変化だけで毎日フローシートを解き直さない。PERF3bの地域1・10日計測の基準は工場1基11.4 ms/日、10基17.1 ms/日。実装時に同じケースと水力・無給電・複数地域ケースで平均と遅い日を計測する。 [PERF3b](../perf/PERF3b.md)
- 実装後の検証候補は、無流量・逆落差・燃料/補給水不足、同じ区間の複数水車と下流放水、軸の過負荷、電池の消耗、発電/受電の差、余剰熱の閉合、単位換算、同じ入力の保存再開と地域非表示。旧保存では旧機関室の燃料・熱・建設費・処理量の再現を確認する。

## 4. 食塩電解の日量とエネルギーの大きさ

**基準の取り方。** 苛性ソーダは100% NaOH換算、塩素はCl₂質量。量論換算の係数は `2 M(NaOH)/M(Cl₂) = 1.1282`。塩素1.000 tと苛性ソーダ1.128 tは同じ生産量を別の成分で表したものなので、以下の原単位を足し合わせない。実プラントの製品回収差は別に扱う。ファラデー換算の理想電荷はNaOH 1 tあたり約670 kAh、Cl₂ 1 tあたり約756 kAh（標準のファラデー定数 96,485 C/molと化学量論）。初期の負荷例は実績の電力量で与える。 [NIST/CODATA 2022](https://physics.nist.gov/cuu/pdf/JPCRD2022CODATA.pdf)

| 電解の電力境界 | NaOH 1 t換算 | Cl₂ 1 t換算 |
|---|---:|---:|
| 1921年稼働方式の同時代集計。Griesheim型の表の範囲と量論換算 | 3.0〜3.8 MWh | 3.38〜4.29 MWh |
| 上の範囲内の**比較用仮定**（電解に届く直流） | **3.55 MWh（12.8 GJ）** | **4.00 MWh（14.4 GJ）** |
| 現代膜法の比較。2014年JRC BREFの調査範囲（電解器の交流側） | 約2.04〜2.66 MWh | 約2.30〜3.00 MWh |
| 比較用仮定で日産1 t、24時間連続の受電 | **148 kW** | **167 kW** |

歴史表は1921年稼働例で、1890年のGriesheim機の実測とは区別した。現代膜法の電力は交流側から測り、歴史系列の直流槽負荷と直接同条件にはできない。ここでは鹹水準備や補機、製品の蒸発濃縮・液化・貯蔵のエネルギーを比較用の電力に加えていない。薄い液の濃縮や他の工程熱は別途負荷となる。 [1922 Encyclopædia Britannicaの同時代集計（Allmand/Kershaw）, Table I](https://en.wikisource.org/wiki/Page:EB1922_-_Volume_30.djvu/1014)・[欧州委員会JRC, Chlor-alkali BREF §3.3.4.3.4, Tables 3.9–3.10](https://publications.jrc.ec.europa.eu/repository/bitstream/JRC91156/cak_bref_102014.pdf)

### 蒸気機関で賄う場合

比較ケースは石炭25 MJ/kg、ボイラー効率2/3、図示仕事→軸0.90、軸→直流0.85、蒸気の熱2.57 MJ/kg（25 °C給水→100 °C飽和蒸気に相当するPROC1の便宜的な基準）。Schreib p.330の小型機関の復水式9 kg/仏馬力·時と、大気排気15 kg/仏馬力·時を使う。発電機効率は1880年のEdison機の試験と同程度とした比較仮定。蒸気圧別の実測エンタルピー・部分負荷・起動停止は別校正。

`軸kWh = 槽kWh/0.85`、`蒸気kg = 軸kWh/(0.90×0.7355) × 蒸気原単位`、`石炭kg = 蒸気kg × 2.57 / ((2/3)×25)`。この組合せの燃料→直流の効率は復水式で約5.8%、大気排気で約3.5%。

| 製品の基準 | 発電機の軸 | 復水式の循環蒸気 | 復水式の石炭 | 大気排気の蒸気・石炭 |
|---|---:|---:|---:|---:|
| NaOH 1 t | 4.17 MWh（24 hで174 kW） | 56.7 t | 8.75 t | 94.5 t・14.6 t |
| Cl₂ 1 t | 4.71 MWh（24 hで196 kW） | 64.0 t | 9.87 t | 106.6 t・16.4 t |

復水式の蒸気量は機関に通した累計。例えば総回収率95%の仮定なら補給水はそれぞれ約2.8、3.2 m³/t（冷却水は別）。開放排気で回収しない場合の給水は蒸気と同じ桁。塩素1 t側の復水式では、約64 tの蒸気の熱164 GJから図示仕事約19 GJを引いた残り約145 GJが排気・放熱側に残る。全量を一過式冷却水に移して水温を10 K上げる仮定なら約3,500 m³の通水で、消費水とは別。排熱利用があればこの負荷は減る。9 kg/仏馬力·時は凝縮運転の比較値で、高温排気を蒸留へ送る場合は同じ原単位・排熱回収を仮定できない。 [PROC1の蒸気熱](PROC1.md#4-動力の式物理の仕事--当時の機関の効率)・[PROC2のSchreibとの対照](PROC2.md)・[1880年Edison試験](https://www.survivorlibrary.com/library/scientific-american-1880-05-15-v42-n20.pdf)

### 水力で賄う場合

比較ケースは水密度1,000 kg/m³、重力9.80665 m/s²、水車効率0.65、軸から直結した発電機効率0.85。水車から直流までの総合効率0.5525で、`必要Q = 槽電力/(ρgH_net×0.5525)`。電力は24時間一定、落差は水路損失を差し引いた後。

| 有効落差 | NaOH日産1 tの使用流量 | Cl₂日産1 tの使用流量 |
|---|---:|---:|
| 3 m | 9.09 m³/s | 10.25 m³/s |
| 10 m | 2.73 m³/s | 3.08 m³/s |
| 30 m | 0.91 m³/s | 1.03 m³/s |

10 mの例で1日約23.6万・26.6万m³が水車を通る。この量は放水点へ戻る。利用可能な河川流量の半分だけに取水を制限する比較なら、塩素日産1 tに自然流量約6.2 m³/sが要る。蒸気発電の補給水や電解の給水とは別の量。水車・ダイナモの定格を超える場合は複数基か大型機が要り、60 kWの直流発電機1基なら比較原単位で塩素0.36 t/日が定格上限。 [Lowellの水車効率](https://www.nps.gov/lowe/learn/historyculture/water-power-in-the-mills.htm)・[Griesheimの60 kW設備](https://www.deutsches-chemie-museum.de/de/datei/anzeigen/id/4849%2C1089/heft_48_inhalt_seiten_1-86_combinepdf-37.pdf)

## 5. 実装判断に残すこと

- **推奨する最初の検証範囲。** 案Bで、短区間の流れ込み式水車、敷地内の回転蒸気機関・共用軸・直流発電機、研究用一次電池を、1つの電気負荷と1つの機械負荷で比較する。電解本体のモデルはフェーズe。旧工場はまず現行機関室をそのまま使う方式で比較し、明示改造と自動移行の判断を分ける。広域送電はBの構内供給を検証した後に案Cで判断する。
- **採用前に要校正。** 地域の候補区間ごとの実効落差と取水後の流量、回転式蒸気機関の圧力・負荷別効率と水使用量、初期発電機の小型機性能・費用、電池の負荷試験、現行補機の図示仕事から軸仕事への内訳、工業用風況。史料の価格とゲーム内の銀の接続には、既存の設備・燃料・輸送費を使った地域比較が要る。
- **今回の確認範囲。** 史料の数値・測定境界を確認し、現行RustとTOMLを読み、原単位、流量、石炭、蒸気の換算をPythonで照合した。実行時の候補地点評価、性能測定、Rustテストは未実施（設計調査）。

## 6. 決定

コーディネーターが調査結果（`dbe3edb`）をもとに決定した。

1. **[採用] 案B。** 敷地内に原動機・共用軸・直流の自家発電設備を置き、研究室では一次電池を使う。最初は短区間の流れ込み式水車、敷地内の回転式蒸気機関・軸・直流発電機、研究用一次電池を対象とし、電気負荷1つと機械負荷1つで比較する。電解本体はフェーズeで実装する。
2. **[採用] 既存のアンモニア法工場の移行。** 一体型の機関室は現行方式で運転し、敷地内の共用軸・動力供給への切り替えは明示的な改造時に限る。
3. **[未決定] 広域送電。** 案Bの構内供給を検証した後に、案Cの採否を判断する。
4. **[採用] 風力・人力・家畜。** 風力の導入は風況データが揃うまで保留する。人力・家畜は小さな負荷に直接つなぐ用途に限る。
5. **[採用] 実装時の校正。** 候補区間の実効落差と取水後流量、蒸気機関の負荷別効率と水使用量、初期発電機の性能と費用、一次電池の負荷時の性能は実装段階で校正する。各値には出典を記載し、仮定を使う場合は **[暫定]** と明記する。
