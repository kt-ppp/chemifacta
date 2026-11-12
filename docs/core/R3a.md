# R3a — 蒸留器の予熱部と「遊離・結合のアンモニア」（化学中核・工程・研究室・研究ノート）

2026-11-12。設計と文言は [r3-preheater.md](../design/r3-preheater.md)、前提は [PROC3](PROC3.md)（7.1 の案 D）、[R1](../r1/R1.md)、[R2](../r2/R2.md)、[M3a](M3a.md)、[M12a](M12a.md)、[PROC2](../process/PROC2.md)、[CH1c1](../godot/CH1c1.md)。データの出典・モデルの式・Bradburn との比較の見込みはコーディネーターが承認した（カルバミン酸は入れない、判断 1〜4 を承認）。画面（R3b）は含まない。画面の文は足していない（コードを返す）。

数字はどこにも合わせていない。Bradburn の塔の値に合わせる調整はしていない。

記号：**[データ]**＝出典つきの数値、**[簡略化]**＝モデルの簡略化、**[推算]**＝推算（E）、**[暫定]**＝シナリオの仮定（計器など）。

## 0. 要旨

- **予熱部**：石灰を入れる前の、石灰なしの段（`RecoveryConditions::preheater_stages`、0〜128）。各段は NH3–CO2–H2O の気液平衡（ヘンリー則）と炭酸・アンモニウム・水の電離平衡の交差流の平衡段＋段効率（R1 の枠組み）。研究室・パイロット・工場は core の同じ関数を通る。
- **データ**：重なる定数（Kw、炭酸の Ka1・Ka2、NH4+ の Ka、CO2・NH3 のヘンリー定数、温度の解析式）は既存の M3a（固定した PHREEQC）をそのまま使う。Edwards ほか 1978 は読めなかった（使わない）。**カルバミン酸は入れない** [簡略化]（1.3）。
- **工程**：段数 0 は従来の経路そのもの（ビット単位で同じ。旧保存・fixture は変わらない）。段数 > 0 では、蒸留器は母液と石灰乳を別々に受け（石灰乳は予熱部の後）、予熱部の CO2 を炭酸化塔へ返す。石灰石の計量は同じ core の予熱部で予熱後の NH4+ と返る CO2 を数え、**石灰石と窯の燃料が自動で減る**。
- **R2 の最良（充填 4 m/4 m）・倍率 1.0**：予熱部 0 → 8 段で石灰石 1,165.0 → 982.5 kg/t（−15.7 %、理論の上限 16 % に近い）、窯の燃料 3.729 → 3.145 GJ/t、蒸留の要る熱 4.095 → 4.329 GJ/t（+5.7 %：脱離の吸熱）、ボイラーの燃料 18.71 → 17.80 GJ/t（機関の蒸気で決まり、圧縮する窯の CO2 が減るため下がる）。倍率 1.1（R2 の最良）は石灰の項が勝ち、1,176.4 → 1,076.5 kg/t（−8.5 %）。
- **Bradburn との比較**（合わせない）：モデルは段ごとに液の炭酸が (1−段効率) 倍で一定に下がる（100 ℃・蒸気比 0.3・1,800 s で 0.352 倍）。史料は 0.34〜0.67 倍。遊離のアンモニアは史料では上の段で増える（39.0 g/L）が、モデルでは減る（5 章）。
- **研究室**：母液（炭酸化塔から）の 10 mL を、石灰なしで 14 回・石灰を加えて 17 回蒸留し、二つの酸の瓶をプレイヤーの滴定の読みだけで計算すると、遊離 9.571 ± 0.102 g/L、結合 99.291 ± 0.102 g/L（試料の真の値：遊離として出た量 9.545、結合 99.327）。水酸化バリウムの瓶に白い沈殿（BaCO3 0.7107 g、最初の 1 回の蒸留の CO2）。
- **採算**（M12c の地図、湖岸 (20250, 19750)、倍率 1.0）：アンモニア法の 1 t あたりの費用 2,931.46 → 2,779.41 銀/t（予熱部 4 段、−152.05：主に石灰石の輸送 −119.1、原料 −12.8、燃料 −11.2）。建設費は +3.1 %（PILOT 1,432,674 → 1,477,648 銀）。

## 1. データと出典

### 1.1 Edwards, Maurer, Newman, Prausnitz 1978

AIChE J. 24(6):966–976（DOI 10.1002/aic.690240605）。Wiley の有料で、公開の写しは見つからなかった（eScholarship・OSTI を探した。OSTI の記録 5863422〔1977 年の会議発表〕は全文なし）。**数値は使っていない**。二次資料（2017 年の IEC Research の原稿など）で表は見えたが、符号の読み取りが確かでないので使わない。

### 1.2 使う定数（M3a、重なるもの）

出典は M3a と同じ：USGS PHREEQC の固定 commit `875716e9163a34d00bfcfdfbe80b44145e67fa3f` の `phreeqc.dat`・`pitzer.dat`（`data/brine-equilibria.toml`、`data/M3a-thermodynamic-sources.md`、権利通知 `data/PHREEQC-UserRightsNotice.txt`）。解析式 log K = A1 + A2·T + A3/T + A4·log10 T + A5/T² + A6·T²。ソフトウェアの範囲 273.15〜373.15 K（原本に検証範囲の記載なし：既存の警告 `UnspecifiedSourceTemperatureRange` を結果に付ける）。**新しいデータファイルは足していない**。

| 定数（`brine-equilibria.toml` の id） | 25 ℃ | 80 ℃ | 100 ℃ |
|---|---:|---:|---:|
| pKw（`kw`） | 13.995 | 12.589 | 12.238 |
| pKa1（`ka_carbonic_1`、CO2(aq)+H2O = H+ + HCO3-） | 6.341 | 6.328 | 6.416 |
| pKa2（`ka_carbonic_2`） | 10.339 | 10.136 | 10.166 |
| pKa(NH4+)（`ka_ammonium`） | 9.244 | 7.830 | 7.424 |
| H_CO2 mol/(kg atm)（`henry_co2`） | 0.03426 | 0.01253 | 0.01038 |
| H_NH3 mol/(kg atm)（`henry_nh3`） | 62.55 | 7.249 | 4.001 |

Edwards 1978 にも同じ種類の定数があるが、読めないので比べていない。重なるものは **M3a を使う**（R1 の NH3 と同じデータ、同じ版）。

### 1.3 カルバミン酸（入れない、[簡略化]）

NH3(aq) + HCO3- = NH2COO- + H2O の K を公開資料から求めた：

| 量 | 値 | 出典・分類 |
|---|---|---|
| NH2COO-(aq) の ΔfG°・ΔfH° | −379.355・−502.863 kJ/mol | V. Darde, PhD thesis, DTU (2011) 表 2-4。Extended UNIQUAC で実験値に当てはめた値（[推算]）。数値は事実として出典つきで引用し、本文・表は転載しない |
| NH3(ao)・HCO3-(ao)・H2O(l) | −26.50/−80.29、−586.77/−691.99、−237.129/−285.830 kJ/mol | NBS 1982（プロジェクトの熱化学の出典、NIST の CSV `NBS_Tables_with_ErratumValues.csv`、SHA-256 `cb8a8b8b…dfef4b44`） |
| K(25 ℃)、ΔrH | 3.66 kg/mol、−16.4 kJ/mol | 上の 2 行からの計算（D） |
| K(80 ℃)、K(100 ℃) | 1.30、0.97 | ΔrH 一定の van 't Hoff（[簡略化]） |
| 照合 | NBS の NH2COONH4(ai) ΔfH −629.3 → NH2COO- −496.8 kJ/mol（ΔrH −10.3）。NBS に ΔfG はない | NBS 1982 |

試算（プロトタイプ、工場の母液）：カルバミン酸は液の炭素の約 10 %（25 ℃）・9 %（100 ℃）。それでも 100 ℃の予熱部の段ごとの CO2 は、入れても入れなくても 0.1 % も変わらない（段の平衡はほぼ全量を気相へ移すので、除去は段効率で決まる）。**データが当てはめ値で、生成熱をエネルギー収支に入れると中途半端になる**ため入れない（コーディネーターの決定）。**低温（研究室の常温付近の液の種の分布、冷えた吸収塔）では影響が大きくなり得る**。

### 1.4 検証の史料

S1 ＝ H. Schreib, *Traité de la fabrication de la soude d'après le procédé à l'ammoniaque*（仏訳 1906、archive.org `traitdelafabric00gautgoog`）p.404 の Bradburn の Solvay の塔の表を頁の画像（`$416`）で読んだ（A）。値は 5 章の表。

## 2. 予熱部のモデル（`chemifacta-core` `ammonia_recovery/preheater.rs`）

### 2.1 式

液の酸塩基の系：全アンモニア N = NH4+ + NH3(aq)、全炭酸 C = CO2(aq) + HCO3- + CO3 2-、ほかのイオンの電荷 Z（Na+・Cl- など、`strong`）、水 W kg。水素イオンの質量モル濃度 h のとき、
- αN = 1 + h/Ka(NH4+)、αC = 1 + Ka1/h + Ka1·Ka2/h²
- 段の担体の蒸気 G mol、1 atm、理想気体。気相の全量 P（P − G = xN + xC）で xN = N·P/(P + H_NH3·W·αN)、xC = C·P/(P + H_CO2·W·αC)。右辺は P について凹なので、P − G − xN − xC は凸で根は一つ（P の二分法）。
- 液：m(NH3) = (N − xN)/(W αN)、m(CO2) = (C − xC)/(W αC)。電荷：Z/W + m(NH3)·h/Ka + h − Ka1·m(CO2)/h − 2Ka1Ka2·m(CO2)/h² − Kw/h = 0（h について増加、log h の二分法 −16〜2）。
- 実際の移動 = 段効率 × (xN, xC)（NH3 と CO2 に同じ効率 [簡略化]）。
- 段の後、液を蒸留温度で（気相なしで）分け直し、炭酸は CO2・HCO3-・CO3 2- の分布、NH4+ は電荷の収支から（H+・OH- は NH4+/NH3 の分け方に入れる。全アンモニアが結合分を下回ったときだけ H+ を残す：塩化アンモニウムが NH3 を失った酸性の液）。水は O の収支から。
- 元素・電荷は在庫で確かめる（相対 1e−9）。エネルギーは既存の標準生成エンタルピーの加算（M12a）：脱離の吸熱が蒸留の要る熱に入る。

### 2.2 段効率と蒸気（判断 1・2）

- 段効率（`RecoveryConditions::preheater_stage_efficiency`）：石灰の段と同じ。contactor なし（R1）＝ 0.65 × (1 − e^(−t/300))、棚段 ＝ R2 の棚段の相関 × 同じ時間の項。**石灰の段が充填のときは、予熱部は穴あき棚段の相関**（同じ蒸気の負荷）。
- 蒸気：**石灰の段から上がる蒸気が予熱部を通る**。各段は担体として「蒸気比 × 予熱部の液の水」の蒸気に接し、**新しい蒸気は足さない**。蒸気中の NH3・CO2 と凝縮を無視するので**楽観的**（Bradburn との比較でモデルが速く下がる理由の一つ、5 章）。工場では石灰の段の蒸気は「蒸気比 × (母液＋石灰乳) の水」なので、予熱部の担体は石灰乳の水の分だけ小さい（安全側）。
- 滞留：予熱部の段数 × 接触時間を足す（`residence_seconds`、工程の `residence_time_s`）。0 段のときは従来どおり。

### 2.3 石灰の段

PROC3 の炭酸が先の規則（`LimeChemistry::CarbonateFirst`）のまま。**予熱部を通った液に** H+ があるときだけ、その中和（2H+ + Ca(OH)2）を先にする（予熱部がないときは、母液の微量の H+ を R3a 前と同じくそのまま残す：12.1）。`lime_required_mol` は予熱後の NH4+ に対する倍率。旧の規則（`Legacy`、旧保存）と予熱部は組み合わせない（エラー）。予熱部の NH3 は石灰の段の NH3 と同じ吸収塔のモデルへ（担体は全蒸気）。予熱部の CO2 は `recovered` の CO2(g) として出し、下流で全量吸収される [簡略化：既存の CO2 吸収と同じ]。

### 2.4 API（core）

| API | 内容 |
|---|---|
| `RecoveryConditions::preheater_stages: u32` | 予熱部の段数。serde 既定 0、0 は書き出さない |
| `AmmoniaRecoveryModel::recover(input, c)` | 単一の在庫（固体の石灰は予熱部で反応しない）。研究室のパイロット |
| `recover_with_lime_milk(liquor, lime_milk, c)` | 工場：母液が予熱部を通り、石灰乳は石灰の段で入る |
| `preheat(liquor, c) -> Preheated` | 予熱部だけ（石灰石の計量が同じ計算をする） |
| `strip_without_lime(liquor, c)` | 研究室「石灰を入れずに蒸留する」：新しい蒸気で `preheater_stages` 段。NH3・CO2 を `recovered` へ |
| `RecoveryResult` に `preheater_nh3_mol`・`preheater_co2_mol`・`lime_stage_carbonate_mol`・`preheater_stages: Vec<PreheaterStage>` | 段ごとの液の炭酸・アンモニア・移動量 |
| `ammonia_and_carbonate(m, elements)` | 全アンモニアと全炭酸 |

警告の文 `R3 pre-heater: …` に簡略化を書いた（カルバミン酸なし、CO2 の水和の速さなし、同じ段効率、蒸気を清浄な担体とする楽観、CO2 の全量吸収）。

## 3. 工程（`chemifacta-process`）

| 対象 | 変更（予熱部 > 0 のときだけ） |
|---|---|
| `ChemicalUnit::AmmoniaRecovery` | 入口 [液, 石灰乳]、出口 [ammonia-recycle, cacl2-effluent, ammonia-vent, **still-co2**]。0 のときは (1, 3) のまま |
| `ammonia-recovery-contact` | 母液だけを受ける（節点の数は同じ）。石灰乳 `slaked-lime` は蒸留器の 2 番目の入口へ |
| `co2-recycle-mixer` | `still-co2` を足す（吸収塔の圧力で入るので圧縮しない） |
| `LimestoneCharge::preheater` | `Some(conditions)` のとき同じ母液に core の `preheat` を計算し、石灰の項 ＝ 倍率 × ½ × 予熱後の NH4+、CO2 の項 ＝ 目標 − 仮焼炉の CO2 − 予熱部の CO2（Ca と C の収支が閉じる） |
| `EngineHouse` の液のポンプ | 入口が 2 つのとき両方を持ち上げる |
| `SodaSettings::preheater()`、`SodaMetrics::preheater_co2_kg_per_t` | 予熱部の条件、予熱部で追い出した CO2（kg/t） |
| `SodaSettings::validate` | 予熱部は版 3（PROC3）の工場だけ |

`examples/r3a_preheater.rs`：`bradburn [蒸気比] [秒] [K]`（5 章）、`works [倍率]`（4 章）。

## 4. 結果：工場（R2 の最良：充填 4 m/4 m、100 ℃、蒸気比 0.3、1,800 s、`r3a_preheater works`）

純 Na2CO3 1 t あたり。「液の炭酸」は石灰を入れる段の液の全炭酸（mol/s、流量 1）。

**倍率 1.0**

| 予熱部 | 石灰石 kg/t | 窯の燃料 GJ/t | 蒸留の要る熱 GJ/t | ボイラーの燃料 GJ/t | 蒸気 kg/t | 追い出した CO2 kg/t | 液の炭酸 | 回収率 | NH3 補給 kg/t |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 1,165.0 | 3.729 | 4.095 | 18.715 | 1,021.7 | 0 | 0.4349 | 0.94701 | 18.651 |
| 1 | 1,093.5 | 3.500 | 4.187 | 18.356 | 1,025.4 | 30.3 | 0.2681 | 0.94723 | 18.575 |
| 2 | 1,049.4 | 3.359 | 4.243 | 18.134 | 1,027.7 | 49.0 | 0.1653 | 0.94736 | 18.527 |
| 3 | 1,022.2 | 3.272 | 4.278 | 17.998 | 1,029.1 | 60.6 | 0.1019 | 0.94745 | 18.496 |
| 4 | 1,005.5 | 3.218 | 4.300 | 17.914 | 1,030.0 | 67.7 | 0.0628 | 0.94751 | 18.477 |
| 6 | 988.8 | 3.165 | 4.321 | 17.830 | 1,030.8 | 74.8 | 0.0239 | 0.94757 | 18.456 |
| 8 | 982.5 | 3.145 | 4.329 | 17.798 | 1,031.2 | 77.5 | 0.0091 | 0.94759 | 18.447 |

**倍率 1.1**（R2 の最良）：石灰石 1,176.4 → 1,096.6 → 1,086.7 → 1,081.5 → 1,078.8 → 1,076.9 → 1,076.5 kg/t（0・1・2・3・4・6・8 段）。窯の燃料 3.765 → 3.446 GJ/t。倍率 1.1 では石灰の項（1.1 × ½ × 予熱後の NH4+）が CO2 の項より大きく、石灰石は「½ 結合 × 1.1」で頭打ち、余った CO2 は排気される（化学として正しい：石灰を 10 % 余分に入れている）。

- **段数を増やすと、液の炭酸・石灰石・窯の燃料が減り、蒸気と蒸留の熱が増える**（試験 `process/tests/all/r3a.rs`）。蒸気の増加（+0.9 %）は、石灰が減って消化の水（5.0 mol/s 一定）の残りが増え、蒸気比の基準の水が増えるため。蒸留の熱の増加（+5.7 %）は NH4HCO3 の脱離の吸熱。
- **ボイラーの燃料は下がる**：工場の機関の蒸気（送風機・ポンプの仕事）がボイラーを決めており（PROC3 6.2）、窯の CO2 が減ると圧縮の仕事が減るため。蒸留の熱が機関の蒸気を超えるまで、蒸留の熱の増加は燃料に出ない。
- 回収率はわずかに上がる（0.9470 → 0.9476）：炭酸の中和で出る水がなくなり、液が薄まらないため。
- 製品・炭酸化塔に入る CO2（5 mol/s）・節点の数は変わらない。

## 5. Bradburn の塔との比較（合わせない、`r3a_preheater bradburn`）

モデルの液：Bradburn の入る液（固定 52.2、遊離 15.0 g/L NH3、CO2 39.3 g/L）を水 1 kg ＝ 1 L（研究室の体積の規則、密度なし）として、固定 ＝ NH4Cl、遊離 ＝ NH4HCO3、残りの CO2 は CO2(aq)。NaCl は理想活量では影響しないので入れない。

**100 ℃・蒸気比 0.3・1,800 s（段効率 0.648）**

| 段 | モデルの CO2 g/L | Bradburn CO2 g/L（区画 21→13） | モデルの遊離 NH3 g/L | Bradburn 遊離 NH3 g/L | モデルの比 | Bradburn の比 |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 13.84 | 26.2 | 7.02 | 39.0 | 0.352 | 0.667 |
| 2 | 4.873 | 9.0 | 3.33 | 30.7 | 0.352 | 0.344 |
| 3 | 1.716 | 3.8 | 1.58 | 23.1 | 0.352 | 0.422 |
| 4 | 0.604 | 2.0 | 0.75 | 20.4 | 0.352 | 0.526 |
| 5 | 0.213 | 1.2 | 0.36 | 18.5 | 0.352 | 0.600 |
| 6 | 0.0748 | 0.71 | 0.17 | 16.2 | 0.352 | 0.592 |
| 7 | 0.0263 | 0.38 | 0.08 | 13.8 | 0.352 | 0.535 |
| 8 | 0.0093 | 0.20 | 0.04 | 12.1 | 0.352 | 0.526 |
| 9 | 0.0033 | —（区画 13） | 0.02 | 12.1 | 0.352 | — |

**80 ℃・蒸気比 0.08・300 s（R1 の既定、段効率 0.411）**：CO2 23.36 → 13.88 → 8.25 → 4.89 → 2.90 → 1.72 → 1.02 → 0.60 → 0.36 g/L（比 0.59 一定）、遊離 NH3 12.3 → 3.0 g/L。

見立て：
1. **モデルの CO2 は段ごとに (1 − 段効率) 倍で一定に下がる**。100 ℃では段の平衡がほぼ全炭酸を気相へ移すので、除去は段効率だけで決まる。史料の比（0.34〜0.67）は段で変わり、下の段ほど下がり方が鈍い。
2. 史料では**蒸気が下から上がる向流**で、上がる蒸気に NH3 が多く（石灰の段から）、上の段の液の遊離 NH3 が 39.0 g/L に上がる（液の pH が上がり CO2 を保つ）。モデルは各段が清浄な蒸気に接する交差流で、蒸気中の NH3 も凝縮も持たない（2.2：楽観的）。遊離 NH3 の向きが逆になる（モデルは減る）のはこのため。
3. CO2 の水和・脱水の遅さ（HCO3- → CO2 は遅い）、段の液の滞留、蒸気の凝縮による希釈（史料の固定 NH3 は 52.2 → 40.5 g/L に薄まる）をモデルは持たない。
4. 結果として、モデルは同じ段数で史料より CO2 を多く追い出す（予熱部の効果をやや大きく見積もる）。8 段で 0.2 g/L に下がるのは史料と同じだが、モデルは 4〜5 段でそこまで下がる。

## 6. 研究室（`chemifacta-lab` `preheater.rs`）

- **試料「母液（炭酸化塔から）」**：工場と同じ炭酸化塔の計算（`ChemicalUnit::AqueousEquilibrium` 298.15 K、nahcolite・halite ＋ PROC2 の `FilterCake`）を、塩水の水 1 kg あたり NaCl 6・NH3 5・CO2 5 mol（工場の補給の目標）で行った濾液。研究室の体積の規則（溶媒の水の体積）で 10 mL（水 0.01 kg）。対照は同じ器具に R1 の標準（NH4Cl 0.1 mol/kg）10 mL（`standard_sample_lab`）。
- **器具・試薬**（有限）：酸の瓶 2 つ（遊離用 0.02 mol HCl、結合用 0.1 mol HCl、各 100 mL）、水酸化バリウム水溶液（0.2 mol/L、100 mL）、消石灰 0.1 mol、ボイラーの水 1 kg、水酸化ナトリウム 1 mol/L 200 mL、ろ紙・濾液の容器・天秤（0.1 mg）。
- **操作**（`Operation`、`Lab::replay` で再生できる）：
  - `DistillWithoutLime{vessel, steam_stock, absorber, gas_wash, conditions}`：「石灰を入れずに蒸留する」。1 段、段効率 0.65（R1 の研究室の装置）。NH3 は酸の瓶へ（定量の酸の瓶、R1 の境界）、CO2 は `gas_wash`（「気体を水酸化バリウム水溶液に通す」）があれば BaCO3 として沈め（CO2 + Ba²⁺ + 2OH⁻ → BaCO3 + H2O、完全 [簡略化]、余った CO2 は部屋へ）、なければ部屋へ。フラスコに石灰があればエラー。
  - `DistillWithLime{…, lime_kg, …}`：「石灰を加えて蒸留を続ける」。石灰は質量で加える（試料の NH4+ をプレイヤーは知らない）。0 kg で蒸留を続けられる。
  - `CalculateAmmoniaAmount{absorber, titrant, initial_acid_mol, titrant_mol_per_m3, endpoint_tolerance_mol, endpoint_volume_m3, sample_volume_m3}`：その瓶のアンモニアを試料の体積あたり（g/L ＝ kg/m³、`Unit::KilogramPerCubicMetre`）。その瓶の最初の滴下の前と最後の滴下の後のビュレットの読み、その瓶の pH の読み（3.8〜5.5）、入力した終点だけから計算（R1 の規則。在庫・真値を読まない）。その瓶に触れる物理操作が pH の後にあれば拒否。最大誤差 ＝ (読み 2 回の誤差 × c + 終点法の許容差 0.00005 mol) × M(NH3)/V。
  - `RunPreheaterPilot{…, conditions}`：パイロット 1 バッチ（母液の水 10 kg）。石灰は予熱後の NH4+ に倍率をかけて計量（工場の計量と同じ）。読み（[暫定] の計器）：`pilot-preheater-co2`（予熱部で追い出した CO2、kg/日、分解能 0.001・乱雑 ±0.005、R1 と同じくバッチの運転時間から換算）、`pilot-lime-stage-carbonate`（石灰を入れる段の液の炭酸を CO2 として g/L、0.01・±0.02）、`pilot-limestone-per-t`（Ca と C の収支からの石灰石 kg/t：max(石灰の計量, ½ 結合 ＋ 液の炭酸)/0.965、製品 ＝ ½ 結合、0.1・±1）。
- 観察のコード：`WhitePrecipitateFormed`（「白い沈殿ができた」）、`NoPrecipitateFormed`（「沈殿はできなかった」）。BaCO3 の量は既存の `Filter` と天秤の `Measure`。
- 熱：既存の流儀（研究室の熱の代理は等温の湯浴で閉じ、core の熱は `RecoveryEvaluation` に残す）。**BaCO3(s) の熱データは足していない**（コーディネーターが承認）：研究室の熱の代理は Cp の欠けた種を水の Cp の質量比で扱う（M3c の既存の規則）ため不要で、`data/thermo.toml` に足すと研究室の manifest の指紋（熱化学のデータを含む）が変わり、既存の研究室の記録が `Lab::replay` で再生できなくなるため。
- `RecoveryEvaluation` に `preheater_nh3_mol`・`preheater_co2_mol`・`lime_stage_carbonate_mol`（0 は書き出さない：R1/R2 の記録はバイト一致）。研究室の部屋への排出に CO2(g) を許した。

### 6.1 二段の蒸留の結果（`lab/tests/all/preheater.rs`）

条件：100 ℃、蒸気比 1.0、1,800 s。石灰なしの蒸留 14 回（最初の 1 回だけ気体を水酸化バリウム水溶液に通す）→ 最後にもう 1 回通す →「沈殿はできなかった」→ 石灰 4 g を加えて蒸留 17 回。

| 量 | プレイヤーの読みからの計算 | 試料の真の値（試験でだけ使う） |
|---|---:|---:|
| 遊離のアンモニア | 9.571 ± 0.102 g/L | 酸の瓶へ出た量 9.545 g/L |
| 結合のアンモニア | 99.291 ± 0.102 g/L | 酸の瓶へ出た量 99.243、試料の Cl⁻ − Na⁺ 99.327 g/L |
| 水酸化バリウムの瓶の沈殿 | 0.7107 g（BaCO3） | 最初の蒸留の CO2 3.602 mmol |

石灰なしの蒸留でも、塩化アンモニウムは NH3 をわずかに失う（液が酸性になって止まる：標準 1 段で全体の 0.07 %）。真の値は画面・ノートに出ない（試験で確認）。

### 6.2 パイロットの読み（倍率 1.0、R1 の improved の運転条件：32 段、蒸気比 0.3、1,800 s）

| 予熱部 | 予熱部で追い出した CO2 kg/日 | 石灰を入れる段の液の炭酸 g/L | 製品 1 t あたりの石灰石 kg |
|---:|---:|---:|---:|
| 0 | −0.002（0 と誤差内） | 24.44 | 1,165.3 |
| 1 | 0.229 | 8.53 | 1,044.5 |
| 3 | 0.319 | 1.05 | 987.0 |
| 6 | 0.306 | 0.04 | 979.2 |

CO2 の kg/日は R1 と同じくバッチの運転時間（段数 × 接触時間）から換算するので、段を増やすと運転時間が延びて日あたりは増えないことがある。

## 7. 研究ノート（`chemifacta-research` `preheater.rs`）

- `Notebook::insert_preheater_lab`・`insert_preheater_pilot`：`Lab::replay` で完全に再生してから取り込む（パイロットは `PreheaterPilotRecord::from_lab`：水 10 kg 以上・操作 1 つ）。ノートの `preheater_runs`（空なら保存に出ない：旧保存はバイト一致）に記録の種類とパイロットの条件。
- `PreheaterStudy`（R1 と共通の `StudyState`）：`record_lab(note, record, metadata, control)`（読み ＝ 計算した遊離のアンモニア、なければ結合。対照は標準で 0 と誤差内）、`add_claim`（証拠の説明 1）、`predict(low, high)`（g/L）、`validate`（対照：標準の遊離が 0）、`reproduce`、`link_gas_wash`（証拠の説明 2、関連の証拠、段階は上げない）、`predict_pilot(low, high)`（石灰石 kg/t）、`record_pilot`（証拠の説明 3、パイロットの証拠）、`record_pilot_run`（記録だけ）、`assessment`。
- 段階（R1・CH1c1 と同じ規則）：主張と基準の読み → 候補。事前予測 → 対照 → 予測の区間に入る別の日の独立な実験 → 検証済み。同じ手順の再実験 → 再現性確認済み。その後のパイロットの事前予測（石灰石）→ 予測の後の予熱部つきのパイロットの石灰石が区間に入る → 工業的に確立済み（試験で確認）。パイロットの石灰石（kg/t）は研究室の g/L と直接は比べない（R1 の酸の瓶とパイロットの総回収率と同じ扱い）。予熱部 0 のパイロットは主張の証拠にならない（ConditionsDiffer）。遊離と結合は同じ分析なので、検証・再現は同じ瓶の読みどうしだけ（ObservableMismatch）。
- **記録からの予測** `Notebook::predict_limestone(&PreheaterQuery)`：`Unmeasured`（パイロットの記録がない：「この構成の石灰石の量は、まだ測っていません。」）、`Unsupported`（同じ点も一軸の挟み込みもない）、`Estimate{limestone_kg_per_t, standard_uncertainty, maximum_error, records}`。同じ内部（形式・段数・吸収側）が必要、座標は倍率・温度・蒸気比・時間・**予熱部の段数**・充填の高さ（R2 の `measured_estimate` を共有）。kg/t なので規模によらず、工場の建設の予測にもそのまま使える。真のモデルを呼ばない。
- 保存の原文（`saved.rs`）：設計の自動記入 3 文。事前予測の原文 2 文（コーディネーターが確定、R2 の型）：研究室「母液の遊離のアンモニア {center} g/L（±{half}）」（小数 2 桁）、パイロット「製品 1 t あたりの石灰石 {center} kg（±{half}）」（小数 1 桁）。画面の「あなたの記録からの推定：製品 1 t あたりの石灰石 %s kg（±%s）」「この構成の石灰石の量は、まだ測っていません。」は R3b の画面の文（`prediction_view` の status estimate／unmeasured）で、Rust には入れない。5 文は `docs/text/inline-exceptions.json` に登録し、表示の対応付け（`saved_text.gd`）は R3b。

## 8. 互換（旧保存）

- `preheater_stages` は serde の既定 0、0 は書き出さない。旧保存の工場・研究室の記録・ノートは「予熱部なし」として読み、計算は従来の経路そのもの（新しい分岐は `preheater_stages > 0` のときだけ）。**`fuel_model_revision` の版は足していない**（値が書かれていない限り結果が変わらないため）。
- 予熱部 > 0 は版 3（PROC3）の工場だけ（版 0・2 ではエラー）。
- fixture は作り直していない（PERF1・W4・LOC1 の notebook の fixture は全体の確認でバイト一致、12 章）。

## 9. 産業・経済（最小限）

- `chemifacta-industry` `capital.rs`：予熱部の設備費。R1 の蒸留器（contactor なし）は 1 段 ＝ M7 の円筒 1 つ（R1 の規則）、棚段の蒸留器は同じ塔に段を足す（段の間隔と内部の費用）、充填の蒸留器は穴あき棚段の部分を別に足す（`contactors.toml` の既存の係数）。0 段のときは足し算の順もビットも同じ。
- `chemifacta-economy`：変更なし（工場の条件は `RecoveryConditions` の serde で保存される）。試験 `economy/tests/all/r1_recovery.rs::r3a_preheater_factory_is_priced_built_run_and_restored`：予熱部 4 段の工場の見積（建設費が上がる）・建設・5 日の運転（物質の監査が閉じる）・保存と読み込み、旧保存の条件は 0 として読む。
- `examples/r3a_location.rs`（industry）：10 章の採算。

## 10. 採算：湖岸のアンモニア法（`r3a_location [段数] [倍率]`）

R2 と同じ M12c の地図（seed 0x4348454d、40 格子、0.1 t/日）、R2 の最良の蒸留器。最良のアンモニア法の地点はどちらも湖岸 (20250, 19750)。銀/製品 t（変動費：原料・燃料・補給・廃棄・熱・輸送）。建設費は `estimated_construction_cost`（節点の数はどちらも同じ）。

| 倍率 | 予熱部 | 合計 | 原料 | 燃料 | 補給 | 廃棄 | 輸送 | 石灰石 kg/t | 燃料 GJ/t | 建設 PILOT | 建設 INDUSTRY |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1.0 | 0 | 2,931.46 | 155.83 | 242.28 | 932.54 | 12.25 | 1,588.56 | 1,165.0 | 28.410 | 1,432,674 | 90,395,645 |
| 1.0 | 4 | **2,779.41** | 143.08 | 231.09 | 923.83 | 11.93 | 1,469.47 | 1,005.5 | 27.098 | 1,477,648 | 93,233,266 |
| 1.1 | 0 | 2,941.74 | 156.74 | 243.08 | 932.61 | 12.26 | 1,597.05 | 1,176.4 | 28.503 | 1,432,674 | 90,395,645 |
| 1.1 | 4 | 2,845.67 | 148.94 | 236.24 | 924.34 | 12.01 | 1,524.14 | 1,078.8 | 27.701 | 1,477,648 | 93,233,266 |

- 予熱部 4 段で 1 t あたり −152 銀（倍率 1.0）・−96 銀（1.1）。大部分は石灰石の輸送（湖岸では石灰石を運ぶ）。建設費は +3.1 %（PILOT +44,974 銀）。PILOT の能力（約 964 kg/日、PROC3）で変動費の差だけから単純に割ると約 0.8 年（E：能力の変化・班・保守は入れていない）。
- 研究で装置の構成を変えると原料の流れと立地の採算が変わる（設計の意図）。数字合わせはしていない。湖岸より石灰石の産地に近い地点では差が小さくなる見込み（輸送の割合が小さい）。地点の順位の出し直し（BAL6 11.2 の `bal5_play rank`）は `chemifacta-planet` の例で、担当外のため行っていない。

## 11. R3b が使う API

### Rust
- 研究室：`chemifacta_lab::preheater::{mother_liquor_lab, standard_sample_lab, distill_without_lime, distill_with_lime, titrate_bottle, calculate_ammonia, run_preheater_pilot, PreheaterPilotRecord}`、定数 `ABSORBER_FREE`・`ABSORBER_FIXED`・`BARIUM`・`FILTER`・`FILTRATE`・`BALANCE`・`AMMONIA_ANALYSIS`・`PILOT_PREHEATER_CO2`・`PILOT_LIME_STAGE_CARBONATE`・`PILOT_LIMESTONE`・`SAMPLE_VOLUME_M3`。
- 研究ノート：`chemifacta_research::preheater::{PreheaterStudy, PreheaterQuery, LimestonePrediction}`、`Notebook::{predict_limestone, preheater_records, preheater_pilot_conditions}`。
- 工程：`RecoveryConditions::preheater_stages`、`SodaMetrics::preheater_co2_kg_per_t`、`RecoveryResult::preheater_*`。

### Godot（`crates/chemifacta-godot/src/preheater_session.rs`、`PreheaterSession`）
数値とコードだけを返す（文はカタログ＝R3b）。

| メソッド | 内容 |
|---|---|
| `get_state()` | `control`、`bench`、`distillations_without_lime`・`_with_lime`、`observations`（`{step, code}`：`white_precipitate`・`no_precipitate`・`pungent_gas`・`gas_stopped`）、`bottles.free/fixed`（`ph`、`used_ml`、`ammonia_g_per_l`{value, standard_uncertainty, maximum_error, resolution}）、`precipitate_kg`、`shelf`、`sample_ml`、`pilot`（`preheater_co2_kg_per_day`・`lime_stage_carbonate_g_per_l`・`limestone_kg_per_t`・`conditions`・`day`・`recorded`）、`pilot_count`、`last_record` |
| `new_bench(control)` | 新しい試料（母液、または対照の標準） |
| `distill_without_lime(conditions_json, "free"/"fixed", gas_wash)` | 「石灰を入れずに蒸留する」（`gas_wash`＝「気体を水酸化バリウム水溶液に通す」） |
| `distill_with_lime(conditions_json, bottle, gas_wash, lime_g)` | 「石灰を加えて蒸留を続ける」 |
| `titrate(bottle, dose_ml)`、`calculate(bottle, endpoint_ml)` | 滴定と計算（g/L） |
| `weigh_precipitate()` | 水酸化バリウムの瓶をろ過して沈殿を量る |
| `record_lab(notebook, day)`、`create_claim(notebook, text)`、`predict(notebook, expected, tolerance, pilot)`、`link_evidence(notebook, "validation"/"reproduction"/"gas_wash")` | 研究ノート |
| `run_pilot(conditions_json, day)`、`record_pilot(notebook)` | パイロット（予測の後の運転は証拠、それ以外は記録だけ） |
| `prediction_view(notebook, conditions_json)` | `status`：`unmeasured`／`unsupported`／`estimate`（`limestone_kg_per_t`、`standard_uncertainty`、`maximum_error`、`records`） |
| `study_state(notebook)`、`export_json()`、`restore_json(text, notebook)` | 段階・保存・読み込み（全記録の再生と照合） |

`conditions_json` は `RecoveryConditions` の JSON（`preheater_stages` を含む）。保存の原文は既存の `RECOVERY_PURPOSE`・`RECOVERY_METHOD_TITRATION` を使い、新しい画面の文は足していない。立地・建設の画面の予熱部の段数は、既存の工場の条件（`ammonia_recovery_conditions`）にそのまま入る。

## 12. 検証

- 試験（追加）：
  - core `tests/all/preheater.rs`（5 件）：0 段は PROC3 の経路、石灰乳は予熱部があるときだけ／段数 0〜8 で液の炭酸・必要な石灰が単調に減り、蒸留の熱が増え、蒸気は同じ、元素・質量・電荷・エネルギーの保存／塩化アンモニウムだけの液は石灰なしではほとんど NH3 を失わない（0.07 %）／研究室の 12 回の石灰なしの蒸留で炭酸が消え、結合のアンモニアが 1 % 以内で残り、石灰で出る／充填の蒸留器の予熱部は穴あき棚段、旧の規則はエラー、決定論。
  - process `tests/all/r3a.rs`（2 件）：0 段は節点・出口が従来と同じで `still-co2` がない、予熱部ありでも節点の数は同じ、版 2 ではエラー／段数で石灰石・窯の燃料が減り、炭酸化塔の CO2 は 5 mol/s のまま、製品は同じ、廃液に NH4+ が残らない、全体の収支が閉じる。
  - lab `tests/all/preheater.rs`（4 件）：試料は工場の濾液／二段の蒸留で遊離・結合を読みだけから測れ、真値は誤差内、沈殿の観察、BaCO3 の質量、完全な再生と JSON の往復、誤った終点の拒否／石灰があると石灰なしの蒸留は拒否、在庫は有限／パイロットの読み・決定論・JSON の往復（0 段で `preheater_stages` を書き出さない）。
  - research `tests/all/preheater.rs`（2 件）：主張が候補 → 検証済み → 再現性確認済み → 工業的に確立済み、保存の往復／予測は記録だけ（記録なし・範囲外・内部が違う → 推定しない、一軸の補間）、改ざんの拒否、真値がノートに入らない。
  - economy `r1_recovery::r3a_preheater_factory_is_priced_built_run_and_restored`、godot `preheater_session` の 2 件（公開の状態に真値がない、予測をモデルの値で埋めない）。
- 予熱部 0 でビット単位で同じ：新しい分岐はすべて `preheater_stages > 0` のときだけ（12.1 の修正の後）。R3a 前（main 79b4019）の値とのビット一致を、lab `tests/all/preheater.rs` の 3 件で保証する：`zero_trays_lab_matches_pre_r3a_bits`（R1 の研究室の蒸留・滴定・計算：回収率・熱・蒸気・残り・測定値の bit と、記録の JSON 全体の FNV-1a）、`zero_trays_pilot_matches_pre_r3a_bits`（R1 と R2 の充填のパイロット：回収率・熱・蒸気の bit と記録の JSON）、`zero_trays_factory_matches_pre_r3a_bits`（工場：画面の既定の穴あき棚段・R2 の最良・R1 の improved の回収率・石灰石・燃料 GJ/t・燃料の炭素・暫定の費用の bit）。基準値は main のコードで、`tools/test-rust.sh` と同じ dev プロファイル（lab は opt-level 0、core・process は 1）で求めた。既存の fixture（PERF1・W4・LOC1）も変更なしで通る。

### 12.1 予熱部 0 のビット一致を崩していた原因と直し方

最初の実装では `m12ui_notebook_fixture_is_current`（LOC1 の notebook の fixture）が、予熱部 0 の工場の回収率の読みで main と 4e−11 ずれた（main 0.15084392345112302・0.9066777981620058、R3a 0.15084392349224626・0.9066777981934359）。**R3a の変更が原因**（最初の報告の「R3a 前から失敗」は誤り：比べた計算の方法と最適化の設定が試験と違った）。

- 原因：石灰の段に足した「液の H+ を石灰で先に中和する」段（予熱部で酸性になった液のため）が、予熱部 0 のときも動いていた。炭酸化塔の平衡（M3a の塩水の平衡）は母液に微量の H+（約 1.6e−8 mol/s）を残す。R3a 前はこれを廃液へそのまま流していたが、R3a はこれを石灰で中和し、消費する石灰・Ca²⁺・水・NH3(aq) が 1e−10 の桁で変わり、循環の収束を通して回収率の読みが変わった。定数の取り出し・種の分布の計算・和の順序は原因ではなかった（core の `recover` を同じ在庫で比べると bit 一致、工程の全流れを比べて最初の違いが廃液の H+ だった）。
- 直し方：中和の段は予熱部を通った液だけで行う（`if preheating && H+ > 0`）。これで工程の全流れ（141 行の全種の量・温度）が main と bit 一致し、`m12ui_notebook_fixture_is_current` は fixture を作り直さずに通る。上の 3 件の試験は、この段を戻すと失敗する（工場の試験で確認）。
- 微量の H+ が予熱部の液でどう扱われるか：予熱部は液を蒸留温度で分け直し、H+・OH⁻ を NH4+/NH3 の分け方に入れる（全アンモニアが結合分を下回る酸性のときだけ H+ を残す）ので、予熱部ありの計算はこの段を必要とする。

### 全体の確認（最終のコード、2026-11-12）

- `cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets -- -D warnings`：成功。
- `tools/test-rust.sh`：結果は 12.2。
- 止まった後の crate は `cargo test --no-fail-fast -p chemifacta-industry -p chemifacta-lab -p chemifacta-logistics -p chemifacta-planet -p chemifacta-process -p chemifacta-research -p chemifacta-world --lib --tests` で実行：すべて成功。文書の試験（`cargo test --workspace --doc`）5 件成功、例の型の確認（`cargo check --workspace --examples`）成功。
- `tools/test-godot.sh`（最初の `check-ui-text` を含む）：終了 0。UI TEXT PASS（1,902 キー、文書化した例外 186）、T1 TEXT、M2-G、M5 739、M5.2 536、M6-UI 730、M8 DATA 263／VIEW 75、M9 PROCESS 53／VIEW 23、M9.1 5 ケース、M10G 91、M12UI 793、S SANDBOX 243、M14 121、SX1 73、OPS1 95、T1B 101、R1 263、R2 70、CH1C1 339、CH1C2 2002、CH1C2_1 46、P4A 204、P4B 257、P4C 59、W2 88、W3 201。SCRIPT ERROR 0。Godot のスクリプト・画面は変えていない。
- その後の小さな変更（二つの蒸留の操作から R1 の「追い出し側の回収率」の注記を外した）の後に、lab・research・godot の予熱部の試験、clippy（lab・godot）、fmt、check-ui-text を再実行して成功。
- 件数（単体＋統合）：challenge 26、core 151、economy 148、environment 44（無視 1）、godot 76（失敗 1：上の fixture）、industry 24、lab 66、logistics 41、planet 48（W4 の全部分の一致を含む）、process 74、research 43、world 39。PERF1（economy）・W4（planet）の fixture はバイト一致（作り直していない）。

## 13. 残る課題・食い違い

| 項目 | 内容 | 扱い |
|---|---|---|
| 予熱部の効果をやや大きく見積もる | 交差流・清浄な蒸気・凝縮なし・CO2 の脱水の速さなし（5 章） | 向流の段の解法・蒸気中の NH3 は将来の課題 |
| 遊離 NH3 の段の向き | 史料は上の段で増える、モデルは減る | 同上 |
| カルバミン酸なし | 100 ℃では影響 0.1 % 未満、低温では大きくなり得る | データ（当てはめ値）と生成熱の扱いを決めてから |
| 段効率は NH3 の値を CO2 にも使う | CO2 は液側の抵抗と水和の速さで遅い可能性 | 実測の較正なし |
| 史料の石灰石との食い違い | 予熱部でモデルの石灰石はさらに下がる（過剰の余裕 C がない、PROC3 9 章） | PROC3 の案 C（運転の制御）と同じ |
| 工場の毎日の記録からの石灰石の予測 | いまはパイロットの記録だけ（kg/t なので工場の建設の予測に使える） | 工場の日の石灰石の記録の取り込み：**R3b の後**（コーディネーターの決定） |
| 地点の順位の出し直し（`bal5_play rank`） | planet の例は担当外 | **R3b の後**（コーディネーターの決定） |
| 保存の原文 5 文の表示 | 原文は確定（7 章）、`inline-exceptions.json` に登録 | R3b が `saved_text.gd` とカタログに対応付け |
| BaCO3 の熱データ | 足していない（**承認済み**、6 章）：研究室の熱の代理は Cp の欠けた種を水の Cp の質量比で扱うので不要で、`data/thermo.toml` に足すと研究室の manifest の指紋が変わり、既存の研究室の記録が再生できなくなるため | 必要になれば別の manifest の印（CH1a の流儀）で |
| パイロットの kg/日 | バッチの運転時間から（R1 の規則）、段を増やすと日あたりが増えないことがある | R3b の表示で注記するか、処理量の基準に変えるかはコーディネーター |

## 14. 再現

```sh
export PATH=$HOME/.cargo/bin:$PATH
cargo run -p chemifacta-process --release --example r3a_preheater -- bradburn            # 5 章（100 ℃）
cargo run -p chemifacta-process --release --example r3a_preheater -- bradburn 0.08 300 353.15
cargo run -p chemifacta-process --release --example r3a_preheater -- works 1.0           # 4 章
cargo run -p chemifacta-process --release --example r3a_preheater -- works 1.1
cargo run -p chemifacta-industry --release --example r3a_location -- 4 1.0               # 10 章
cargo test -p chemifacta-core --test all preheater::
cargo test -p chemifacta-process --test all r3a::
cargo test -p chemifacta-lab --test all preheater:: -- --nocapture                      # 6 章の数字
cargo test -p chemifacta-research --test all preheater::
```
