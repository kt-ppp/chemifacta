# CH1a — 硫酸の化学と工程（硫黄・黄鉄鉱の焙焼と鉛室法）

2026-11-10。設計は [phase4-sulfuric-acid.md](../design/phase4-sulfuric-acid.md)（「化学」の節）に従う。AGENTS.md 1章・3.2・3.4・4章・8章・10章を守る。画面・経済への組み込みはなし（CH1b・CH1c）。新しい外部クレート・購入・契約・画像生成はない。

## 1. 何を作ったか

- **共通の化学モデル** `chemifacta_core::sulfuric_acid::SulfuricAcidModel`。研究室（ガラス鐘）・パイロット・工場が同じ関数を呼ぶ。量は mol（バッチ）でも mol/s（流れ）でもよい。研究フラグの引数は存在しない。
  - 焙焼炉（硫黄・黄鉄鉱、空気比、燃え残り、硝石の鍋）`roast`
  - 鉛室（栓流、2k[NO]²[O2] の速度、水不足でニトロシル硫酸）`chamber`
  - 脱硝塔（グローバー塔相当：脱硝と熱収支による濃縮）`glover`
  - 窒素酸化物の回収塔（ゲイ＝リュサック塔相当、R2 の内部形式 `ContactorDesign` を再利用）`absorb_nitrous`
  - ガラス鐘（閉じた容器・有限の時間・水への溶解と平衡）`bell_jar`
  - 亜硫酸・硫酸・バリウムの水溶液平衡（塩化バリウム→希塩酸の判定、滴定の pH）`speciate` / `barium_chloride_test` / `titration_ph`
- **熱化学の追加** `HighTemperatureDatabase::sulfuric_acid()`：既存 builtin に 13 種を**追加だけ**（`extended`）。既存の種数・値・計算結果は変わらない。
- **工程** `chemifacta_process::lead_chamber::LeadChamberSettings`：焙焼炉 → 脱硝塔 → 鉛室 → 回収塔 → 排ガス、酸の循環（回収塔の酸 → 脱硝塔）。塔の有無の 4 通りすべてを組める。既存の `Flowsheet`/`SteadyState`/`Balance` をそのまま使う。
- **研究室の入口** `chemifacta_lab::sulfuric_acid`：実験台の単位（g・mL・分・℃）を core へ渡し、観察・沈殿の確認・滴定を返す。真の結果はバックエンド専用。

データと出典は [data/CH1a-sources.md](../../data/CH1a-sources.md)、[data/ch1a-thermo.toml](../../data/ch1a-thermo.toml)、[data/ch1a-sulfuric.toml](../../data/ch1a-sulfuric.toml)。

## 2. 化学モデル

### 2.1 焙焼炉（`roast`）
- 反応 [事実]：S + O2 → SO2、4 FeS2 + 11 O2 → 2 Fe2O3 + 8 SO2。空気は `air_ratio` × 理論 O2（SO2 と Fe2O3 までの燃焼）を明示した入力源として吸い込む。空気が理論量に足りなければ比例して燃え残る。
- 黄鉄鉱の燃え残り（FeS2 のまま焼鉱へ）2% [暫定。Lunge の 0.42–1.5% S と同じ桁]。
- 硝石の鍋：NaNO3 + H2SO4 → NaHSO4 + HNO3(g)。酸の水は蒸気になる。HNO3 の蒸気は熱いガスの中で 4 HNO3 → 4 NO2 + 2 H2O + O2 と完全に分解し [簡略化]、2 NO + O2 ⇌ 2 NO2 はガス温度での M12a の平衡（`gas_solid::equilibrate`、理想気体 1 atm）。
- 熱：入口（298.15 K）と出口（ガスは指定温度、焼鉱・硝石かすは 298.15 K へ冷却）の差を放熱とする。ガスを指定温度まで上げる燃焼熱がなければエラー。断熱のガス温度も返す。
- 炉の SO3・昇華硫黄・ヒ素・粉じんは扱わない [簡略化]。

### 2.2 鉛室（`chamber`、ガラス鐘と共通の速度式）
律速は気相の NO の酸化。IUPAC の定義 −d[O2]/dt = k[NO]²[O2]、k = 3.3×10⁻³⁹ exp(530/T) cm⁶ molecule⁻² s⁻¹（270–600 K）[データ]。**温度が低いほど速い**。進行度 ξ（消費した O2）に対し、できた NO2 の行き先で 3 つの状態に分ける：

| 状態 | NO2 の行き先（瞬時） | ξ あたりの変化 |
|---|---|---|
| 再生 | SO2 + NO2 + H2O → H2SO4 + NO | SO2 −2、H2O −2、H2SO4 +2、O2 −1（NO は変わらない） |
| 結晶化 | 2 SO2 + 3 NO2 + H2O → 2 NOHSO4 + NO | NO −4/3、SO2 −4/3、H2O −2/3、NOHSO4 +4/3、O2 −1 |
| 蓄積 | NO2 のまま（SO2 か水がない） | NO −2、NO2 +2、O2 −1 |

- 再生と結晶化の境：室の酸の H2SO4 質量分率 0.70 [推算。Lunge p. 594 の 118 °Tw（NO が出始める）と 131–136 °Tw（安定）の間]。水が足りず酸が濃くなると NO2 がニトロシル硫酸として捕まり、触媒の NO が減って反応が止まる（「白い結晶」）。
- 水蒸気 `steam_ratio` は「室に入る SO2 1 mol あたりの水の総量（ガス中の水蒸気＋新しい蒸気）」。1 が化学量論（理論量）。ボイラー水は明示した入力源で、373.15 K の蒸気にする熱を外部熱とする。
- 栓流・等温・1 atm。水はすべて凝縮した酸として数え、ガスの体積に入れない。蒸気は入口で加える [簡略化]。実際の鉛室の霧・壁の液膜の反応、混合の悪さ、温度分布は扱わない。
- 室の酸は 298.15 K へ冷やした境界（NBS の溶解熱がそのまま使える）。
- 硝石なし（NO なし）では反応しない。空気中の O2 だけによる SO2 の酸化はモデルにない（[事実]：ほとんど進まない）。
- **N2O への還元（CH1a.1）** [経験値・推算]：SO2 + 2 NO + H2O → H2SO4 + N2O（Lunge 1913, p. 952。水と SO2 が局所的に多い所で起こる）。室で酸になった SO2 1 mol あたり N2O 2.03×10⁻⁴ mol（Inglis 1904 の煙道ガスの N2O 0.002% × Lunge p. 559 の炉ガスの量、[data/CH1a-sources.md §4b](../../data/CH1a-sources.md)）。積分した O2 の経路との差として、室の出口で 2 NO → N2O + ½ O2（同じ酸・同じ水）[簡略化]。出口の NO の半分が上限。N2O は排ガスの化学種（熱化学は NBS rec. 847＋WebBook）。研究室のガラス鐘と脱硝塔には入れない（根拠が工業の室の煙道ガス、脱硝塔は史料が否定）。

### 2.3 脱硝塔（`glover`）
- 脱硝：2 NOHSO4 + SO2 + 2 H2O → 3 H2SO4 + 2 NO、溶けた硝酸は 2 HNO3 + 3 SO2 + 2 H2O → 3 H2SO4 + 2 NO、残りは加水分解・熱分解でガスへ。SO2 と水がある限り完全 [簡略化。Lunge p. 595「完全に脱硝」]。
- 濃縮：熱いガスへ水を蒸発させる量を、(i) **到達濃度＝塔の底の気液平衡**（CH1a.1）、(ii) 熱収支（ガスを出口温度まで冷やした熱で、酸を出口温度まで温め＝純成分の Cp、水を蒸発させ、溶解熱の逆＝NBS を払う）の小さい方で決める（二分法）。酸は冷却器で 298.15 K に戻し、その熱は放熱。
- (i) の到達濃度 [データ＋簡略化]：底では出口温度の熱い酸が入ってくるガスに触れる。酸の上の水の分圧（Gmitro & Vermeulen 1963、40–95%、273.15–573.15 K）が入口ガスの水の分圧に等しくなる濃度まで（`GloverResult::vapour_limited`）。入口ガスがデータの 95% の平衡より乾いていれば 95%（データの端、外挿しない）、40% より湿っていれば 40% を上限とし、警告を出す。酸の出口温度がデータの温度範囲外のときだけ従来の推算 0.78（`GloverConditions::max_acid_mass_fraction`）を使う。
- 塔の上端（冷たい供給酸と出口ガス）の平衡は**課さず、警告と `exit_water_saturation_ratio` で報告**する [簡略化]。上端でも平衡を課すと、ガス出口 50–80 ℃ で室の酸を 106 → 144 °Tw まで濃くするという Lunge の運転の記録（2nd p. 456, 593–595）を再現できない（出口ガスの水が供給酸の上の平衡の数倍になる）。実際の塔の温度・濃度の分布、塔の中での酸の生成（Scheurer-Kestner：全体の 15–19%、2nd p. 598）、酸の飛沫はモデルにない。
- 既定：ガス出口 60 ℃、酸出口 125 ℃（Lunge p. 594–595 の範囲）。
- 塔の中での SO2 の酸化（史料では塔でも酸ができる）は脱硝の分だけ [簡略化]。このため塔の熱が足りないことがあり、`glover_feed_fraction`（室の酸のうち塔へ流す割合、残りは製品へ直接）で調整する。

### 2.4 窒素酸化物の回収塔（`absorb_nitrous`）
- NO + NO2 + 2 H2SO4 → 2 NOHSO4 + H2O（N2O3 相当の組）と、余った NO2 を 2 NO2 + H2SO4 → NOHSO4 + HNO3（溶けた硝酸）。余った NO は吸収されない。
- 捕集率 = 1 − exp(−NTU)、NTU は充填 0.5/m・穴あき棚段 0.4/段・泡鐘 0.7/段 [推算。NOx–硫酸の物質移動データが見つからず、R1/R2 と同じく装置の推算値]。
- 酸が 0.70 より薄いと保てない（捕集 0）。酸の容量：N 1 質量% まで [推算。§6 の注記。背圧を扱わないため、これがないと回る硝石が際限なく増える]。

### 2.5 ガラス鐘（`bell_jar`）
- 鐘の空気（指定温度・1 atm）、水、燃焼さじの硫黄と硝石。さじの上で 2 NaNO3 + S → Na2SO4 + 2 NO、残りの硫黄は鐘の O2 で燃える（O2 が足りなければ燃え残る）[簡略化]。
- その後、**鉛室と同じ速度式・同じ状態の区別**で、閉じた体積 V・指定時間を積分（d ξ/dt = k n_NO² n_O2 / V²）。
- 終わりに 298.15 K で水を分析：S(IV) を鐘の気相と水に分け（ヘンリー則）、SO2(aq)/HSO3⁻/SO3²⁻、HSO4⁻/SO4²⁻、Kw で理想活量の平衡（`speciate`）。NO2 は水に溶けない [簡略化]。
- 観察：青い炎、刺激臭の気体、赤褐色の気体（NO2 > 0.01 mol/m³）、液の滴（H2SO4 > 1e−5 mol）、白い結晶（NOHSO4 > 1e−6 mol）。閾値は「見えるか」だけを決める [暫定]。

### 2.6 水溶液と沈殿の確認（`speciate` / `barium_chloride_test`）
- 定数：亜硫酸 pKa1 = 1.881、pKa2 = 7.232、SO2 のヘンリー定数 1.50 mol/(kg·atm)（llnl.dat の analytic 式、298.15 K）、HSO4⁻・Kw・BaSO4 は M2、BaSO3 の溶解度積 5×10⁻¹⁰（IUPAC-NIST SDS 26、TENTATIVE、298.15 K のみ）。
- 理想活量（質量モル濃度）。イオン強度 0.1 mol/kg を超えると警告。濃い酸では定性的。
- 塩化バリウム 0.005 mol → 平衡 → 希塩酸 0.02 mol → 平衡。沈殿が見える量（1e−6 mol）から消えれば「沈殿は溶けた」。

### 2.7 工程（`LeadChamberSettings`）
- 構成：塔なし／脱硝塔のみ／両方／回収塔のみ。回収塔のみのときは硝酸を含む酸を室に入れ、薄い室の酸で窒素酸化物を出す（ただし回収塔の酸が薄いので捕集は 0 になる。実際に回収塔には脱硝塔で濃くした酸が要る）。
- 硝石の鍋の酸は**明示した入力**（強さ `nitre_acid_mass_fraction`、既定 78%）。自分の製品から取る循環にすると「酸がない→硝石が分解しない→酸ができない」という自明なゼロの定常解に落ちるため。CH1b で自分の倉庫の酸を使う場合は、指標の `net_acid_yield_fraction`（製品 − 鍋の酸）で差し引く。
- 回収塔の循環には**二つの定常状態**がある：SO2 が出口まで残る「硝石切れ」の室では出口ガスが NO だけになり回収できない。歴史上も始動時に多めの硝石を入れた。`solve` は回収塔があるとき `startup_nitre_per_100_sulfur`（既定 15）で一度定常を求め、それを初期値に指定の硝石で解き直す（`Flowsheet::solve_from`）[簡略化：始動の手順]。
- 既定 [暫定]：硫黄 1000 kg/日、空気 2 倍、炉ガス 350 ℃、室 1200 m³（1.2 m³ per kg S/日 ≈ 19 ft³/lb）、50 ℃、水蒸気 4 倍、硝石 8（塔なし）／4（`with_towers`：脱硝塔＋充填 10 m の回収塔、脱硝塔へ室の酸の 50%、回収塔へ強い酸の 50%）。

### 2.8 熱の基準
- 純成分の標準生成 H＋顕熱（M12a/CH1a データ）に、液体 H2SO4＋H2O の組には NBS の積分溶解熱を足す（`SulfuricAcidModel::enthalpy_j`。工程では `ProcessModel::lead_chamber` のときだけ `Stream::enthalpy_flow` に入る）。298.15 K 以外でも同じ溶解熱を使う（過剰 Cp を無視）[簡略化]。
- 溶けたニトロシル硫酸・硝酸、水溶液のイオンは無限希釈・純物質の H のまま（溶解熱なし）[簡略化]。NOHSO4 の H は推算。

## 3. 数値計算法
- 鉛室・ガラス鐘：固定刻み（既定 2000）の RK4 で進行度を積分し、刻みの中で SO2・水が尽きる点、酸が 0.70 に達する点を**正確に切って**残りの刻みを新しい状態で続ける。決定論的（同じ入力でビット一致、テスト済み）。刻み 250/500/1000/4000 で収束し、1000 と 4000 の差は < 1e−6（テスト）。
- 脱硝塔の蒸発量・酸の出口温度、断熱温度、水溶液の [H⁺]・遊離 Ba²⁺：単調関数の二分法（固定回数）。
- 工程：既存の逐次モジュール法（BTreeMap の固定順序、減衰代入）。回収塔のある構成は始動の定常を初期値にする 2 段の解法。収束の許容差は既存の既定（相対 1e−10）。

## 4. 検証（テスト）
`cargo test --workspace`（詳細は §9）。CH1a の追加テスト：core 15、process 8、lab 3。CH1a.1 で core 2 を追加、core 2 の期待値を更新（下表の最後の 4 行）。

| 確かめたこと | テスト |
|---|---|
| IUPAC の k(298) ≒ 2.0×10⁻³⁸、単位換算、低温ほど速い、範囲外はエラー | core `iupac_rate_constant_and_negative_temperature_dependence` |
| NBS の溶解熱の表の値をそのまま再現、単調、無限希釈、示量性 | core `solution_enthalpy_reproduces_nbs_rows_and_limits` |
| 熱化学の追加は既存を変えない（全種の一致・種数＋13）、重複の拒否、NOHSO4 は Estimated、2NO+O2 の ΔG が NBS の ΔfG と一致、S 燃焼熱 | core `thermo_supplement_is_additive_and_flags_estimates` |
| 焙焼炉の元素・エネルギー保存、黄鉄鉱の燃え残り、硝石の鍋、空気不足、到達できないガス温度のエラー | core `roaster_conserves_and_burns_sulfur_and_pyrite` |
| **硝石なし → 硫酸 0、硝石あり → 硫酸**（研究フラグは引数に存在しない） | core `without_nitre_no_sulfuric_acid_with_nitre_acid`、process `no_nitre_no_acid_nitre_gives_acid_without_any_research_input` |
| **単調性**：室の温度を下げる・硝石を増やす・室を大きくすると転化率が上がる | core `chamber_conversion_is_monotone_in_temperature_nitre_and_volume`、process `conversion_rises_with_lower_temperature_more_nitre_and_bigger_chamber` |
| 刻みの収束 | core `chamber_integration_converges_with_step_count` |
| 室のエネルギー保存、流量×10・容積×10 で同じ結果、ビット一致 | core `chamber_conserves_energy_and_scales_with_flow_and_volume` |
| 水不足で結晶、転化率の低下 | core `chamber_without_enough_water_forms_crystals`、process `water_short_chamber_reports_crystals` |
| 脱硝・濃縮・熱の制約、エネルギー保存 | core `glover_denitrates_and_concentrates_within_heat` |
| 回収塔：強い酸が要る、充填が高いほど回収、棚段 | core `absorber_needs_strong_acid_and_more_packing_recovers_more`、process `absorber_without_glover_has_weak_acid_and_recovers_nothing` |
| 亜硫酸の定数がデータベースと一致、BaSO4 の飽和 | core `aqueous_sulfurous_acid_constants_follow_the_database` |
| **ガラス鐘：硝石なし → 亜硫酸（BaSO3 は希塩酸に溶ける）、硝石あり → 硫酸（BaSO4 は残る）**、ビット一致 | core `bell_jar_sulfite_without_nitre_sulfate_with_nitre`、lab `barium_test_distinguishes_sulfite_from_sulfate` |
| 時間を延ばす・冷やすと硫酸が増える、水が数滴だと白い結晶 | core `bell_jar_time_temperature_and_water_effects` |
| 4 構成 × 硫黄・黄鉄鉱で、各装置と工程全体の元素・電荷・質量・エネルギーが閉じる、境界の質量の入出 | process `all_configurations_close_mass_element_charge_and_energy` |
| 塔で硝石が回り酸が濃くなる、同じ硝石で塔なしは劣る | process `towers_recover_nitre_and_strengthen_acid` |
| 製品 t あたりの値の規模不変、決定論 | process `per_tonne_results_are_scale_invariant_and_deterministic` |
| 既存の `builtin`/`soda` モデルには溶解熱の項が入らない | process `existing_models_do_not_carry_the_acid_solution_term` |
| 実験台の単位 → core と同一の結果、観察の文、滴定曲線の単調性、プレイヤーの計算 | lab 3 件 |
| **CH1a.1** 硫酸の上の水の分圧：Gmitro & Vermeulen の Table A-I の印刷値を再現、濃度・温度に単調、逆関数、範囲外は値なし | core `water_vapour_pressure_reproduces_gmitro_vermeulen_tables` |
| **CH1a.1** 室の N2O：選択率の再計算、酸になった SO2 に比例、元素・エネルギー保存、硝石なしで 0、ガラス鐘では 0 | core `chamber_reduces_a_little_nitric_oxide_to_nitrous_oxide` |
| **CH1a.1（期待値の更新）** 脱硝塔：到達濃度＝底の気液平衡（以前は推算の上限 0.78 との一致を確かめていた。上限を外したため）、入口ガスが湿ると薄くなる、熱で制限されるときは平衡より薄い | core `glover_denitrates_and_concentrates_within_heat` |
| **CH1a.1（期待値の更新）** 熱化学の追加は 13 → 14 種（N2O(g) を追加したため） | core `thermo_supplement_is_additive_and_flags_estimates` |

既定条件での値（参考）：ガラス鐘（硫黄 0.5 g、水 20 mL、5 L、25 ℃、30 分）の硝石なしは pH 1.45 の亜硫酸で硫酸 0、硝石 0.2 g では燃やした硫黄の約 92% が水の硫酸に（残りは燃焼さじの Na2SO4）、赤褐色の気体と液滴が見える。工場の既定（塔なし、硝石 8）は硫黄の 100% が室酸 64.5% に。両方の塔・黄鉄鉱・硝石 4.17（脱硝塔へ室の酸の 50%）は製品 77.0%（脱硝塔の酸 93.9%）、回収率 71.2%（CH1a では製品 70.9%・脱硝塔の酸 78.0%（推算の上限）・回収率 約 75%）。脱硝塔の酸の強さは塔へ流す室の酸の割合で変わる（§5）。

## 5. 史料との比較（合わせるための調整はしていない）

`cargo run --release -p chemifacta-process --example ch1a_history` の出力（硫黄の 98% が製品の硫酸になるのに要る室の容積、50 ℃、水蒸気 4 倍、空気 2 倍、炉ガス 350 ℃）。史料は Lunge (1891) 2nd ed. Vol. I と Lunge (1913) 4th ed. Vol. I。「CH1a」の列は損失経路と気液平衡を入れる前（コミット ce626ef）、「CH1a.1」は後。

| 条件 | CH1a m³ per kg S/日 | CH1a.1 m³ per kg S/日 | CH1a.1 ft³/lb | 史料 ft³/lb | 系を回る硝石 CH1a → CH1a.1（硫黄 100 あたり） |
|---|---:|---:|---:|---|---:|
| 硫黄・塔なし・硝石 6 | 0.929 | 0.929 | 14.9 | 32（Schwarzenberg、硝石 6%）、下限 29（p. 371） | 6.0 → 6.0 |
| 硫黄・塔なし・硝石 9 | 0.408 | 0.408 | 6.5 | 26.8–35.7（硝石 8–10、Pemberton、p. 471） | 9.0 → 9.0 |
| 硫黄・塔なし・硝石 6・40 ℃ | 0.802 | 0.802 | 12.8 | – | 6.0 → 6.0 |
| 硫黄・塔なし・硝石 6・60 ℃ | 1.069 | 1.069 | 17.1 | – | 6.0 → 6.0 |
| 黄鉄鉱・両方の塔・硝石 3.75 | 0.237 | 0.306 | 4.9 | 16–20（「20 で十分」、硝石 3½–4%、p. 372） | 15.7 → 13.6 |
| 黄鉄鉱・両方の塔・硝石 4.17 | 0.237 | 0.286 | 4.6 | 21.0（Widnes 平均、硝石 4.17%、p. 373） | 16.1 → 14.0 |
| 硫黄・両方の塔・硝石 3.75 | 0.146 | 0.167 | 2.7 | 19.2（Pemberton、p. 471） | 15.9 → 14.5 |

（塔なしの容積は変わらない：N2O は室の出口で差し引くだけで、室の中の NO の量と速度は変えないため。）

**硝石の消費**（決まった室の容積で硫黄の 98% が酸になる最少の新しい硝石）：

| 条件 | 室 ft³/lb | CH1a | CH1a.1 | 史料 |
|---|---:|---:|---:|---|
| 硫黄・塔なし | 32 | 4.1 | 4.11 | 6（p. 371）；「10% をわずかに下回るか、たいていは超える」（2nd p. 463） |
| 硫黄・塔なし | 31.3 | 4.2 | 4.16 | 8–10（26.8–35.7 ft³/lb、p. 471） |
| 黄鉄鉱・両方の塔 | 20 | 0.02 | **0.13** | 3½–4（2nd p. 372）；**最良でも 2、通常 3**（4th p. 951） |
| 黄鉄鉱・両方の塔 | 16 | 0.03 | **0.13** | 16 は「許される最低」（p. 372） |

**新しい硝石の行き先**（定常、NaNO3 換算、硫黄 100 あたり）：

| 条件 | 新しい硝石 | 排ガスの NO＋NO2 | 排ガスの N2O | 製品の酸 | 史料の内訳（4th ed.） |
|---|---:|---:|---:|---:|---|
| 硫黄・塔なし・32 ft³/lb | 4.11 | 4.00 | 0.105 | 0.000 | – |
| 黄鉄鉱・両方の塔・20 ft³/lb | 0.127 | 0.023 | 0.104 | 0.000 | 全体 2–3（p. 951）。Inglis 1904：NO＋NO2 70%（≈ 1.9）、N2O 約 4%（≈ 0.1）、残り約 26% は未特定（p. 953）。Inglis 1906：回収塔の不完全な吸収が約 50%。製品の酸・漏れ・N2：数値なし（未確認） |

（史料の「≈」は、Inglis の体積%に Lunge p. 559 の炉ガスの量を掛けた CHEMIFACTA の換算：NO＋NO2 0.07% → 1.9、全体 0.1% → 2.7、N2O 0.002% → 0.11。全体 2.7 は Lunge の「通常 3」と同じ大きさで、換算の確かめになっている。）

**脱硝塔の酸と、塔へ流す室の酸の割合**（黄鉄鉱・両方の塔・硝石 4.17）：

| 室の酸のうち塔へ | 脱硝塔の酸 | 熱で制限 | 上端：出口ガスの水 ÷ 供給酸の上の平衡 | 製品の酸 | 回収率 |
|---:|---:|---|---:|---:|---:|
| 0.50（既定） | 0.939 | いいえ（底の気液平衡） | 28.5 | 0.770 | 0.712 |
| 0.75 | 0.878 | はい | 22.4 | 0.809 | 0.796 |
| 1.00 | 0.810 | はい | 13.4 | 0.810 | 0.847 |

酸の強さ：室酸 64.5%（史料 106–110 °Tw ≈ 62.3–64.1%、p. 455）。脱硝塔の酸は CH1a の 78.0%（推算の上限そのもの）から、既定の割合 0.5 で 93.9%、室の酸を全部通すと 81.0%。史料は 140–144 °Tw（≈ 77–79%）、「良い黄鉄鉱で熱いガスなら完全に脱硝して 152 °Tw（81.7%）」（2nd p. 593）、硫黄の炉ガスで 150 °Tw（p. 596）。Glover 自身は室の酸を全部塔で 140–150 °Tw に濃くした（p. 573）。系を回る硝石 約 14（史料：塔があるとき 15–20、p. 470–471；Pemberton 15.6）。

**考察**
1. **室の容積はモデルが小さく出る**：塔なし・硝石 6 で約 1/2、塔ありで約 1/5。モデルは室の中を完全な栓流・一様な温度・気相の反応だけとして扱い、速度は [NO]² に比例する。実際の鉛室では、壁の近くと中心で温度が違い（Lunge が pp. 476, 480 として参照）、同じ条件の隣の工場が 1.5 倍の容積で同じ収量しか得ないこともあった（p. 371）。史料の容積は経済的な余裕も含む（英国の工場の容積は「きわめて不規則に」違う、p. 372）。モデルはこれらを扱わない。塔があると系を回る NO が増え、[NO]² の効果でモデルは急速に速くなるが、史料では硝石を増やしても容積の節約は「ある限度まで」（p. 371）にとどまる。**気相の [NO]² 則を室全体に適用したことが最も効いている簡略化**と考える。
2. **硝石の消費もモデルが少なく出る**（塔なしで 4.1 対 6–10、塔ありで 0.13 対 2–3）。CH1a.1 で史料が数値を与える損失経路を調べた（[CH1a-sources.md §4b](../../data/CH1a-sources.md)）。Inglis（1904–07）の測定では**損失の大部分（50–70%）は回収塔を抜ける NO・NO2** で、N2O は 10% 未満（約 4%）。モデルに足した N2O（0.10）は史料の N2O の換算値（0.11）と同じ大きさで、塔ありの消費は 0.02 → 0.13 になったが、史料の 2–3 にはまだ 1 桁以上足りない。足りないのは史料で最大の経路、**回収塔の不完全な吸収**（モデル 0.02 対 史料 約 1.9）。Sorel・Bailey は、薄い排ガス中では亜硝酸の蒸気張力（背圧）のために完全な吸収は不可能で、回収塔をある大きさ（室の 2–3%）以上に大きくしても損失はほとんど減らないとする（4th p. 841, 954）。モデルの回収塔は背圧がなく、移動単位も推算（10 m で捕集 99.3%）なので、この経路を機構として再現できていない。製品の酸に残る窒素・漏れ・N2 への還元は数値が見つからず（未確認）、モデルに入れていない。
3. **系を回る硝石の約 14 が史料の 15–20 と近いのは独立の検証ではない**：回収塔の酸の容量の推算（N 1%）がこの値をほぼ決めている（脱硝塔の酸が濃くなり、回収塔へ流す酸の質量が変わったためと考えられる、16 → 14）。
4. 室酸の強さは史料の範囲（水蒸気 4 倍という設定の結果）。**脱硝塔の酸は推算の上限を外したことで、既定の割合 0.5 では史料より濃い 93.9%** になった。モデルの入口ガスは乾燥空気の簡略化のため水が少なく、底の気液平衡はほぼ制限にならない。さらにモデルは濃い酸でも完全に脱硝する（史料：濃い酸の脱硝は「非常に難しい」、2nd p. 572；強すぎる酸は脱硝が不完全になり塔を傷める、p. 593）。史料では運転者が室の酸の流し方で強さを決めていた（p. 593）。室の酸を全部流すとモデルは 81.0% で、史料の 150–152 °Tw と合う。上端では出口ガスの水が供給酸の上の平衡の 13–28 倍で、塔の上部が平衡から遠いか、塔の温度・濃度の分布がモデルと違うことを示す（§2.3）。空気の湿度・強い酸の脱硝の遅さ・塔の分布はモデルにない。
5. 塔ありで必要な室の容積がやや増えた（3.8 → 4.6–4.9 ft³/lb）のは、系を回る硝石が 16 → 14 に減ったため（[NO]² の効果）と考えられる。史料の 16–21 よりまだ 4 倍ほど小さい（考察 1）。
6. 温度の向き（冷やすほど速い）は IUPAC の速度式と史料の観察（冬は少ない硝石で済む、p. 374）が一致する。

## 6. 出典・仮定・適用範囲・数値計算法・検証ケース（AGENTS.md 8章5）

| 項目 | 出典・分類 | 適用範囲 | 計算法 | 検証 |
|---|---|---|---|---|
| 新しい 13 種の熱化学 | NBS 訂正表＋NIST WebBook Shomate [実測/評価]；NOHSO4 [推算] | 各 Shomate の区間、基準のみの種は 298.15 K | M12a と同じ（基準に固定） | 既存不変、ΔG・燃焼熱の照合 |
| k(T) NO の酸化 | IUPAC（Atkinson 2004）I.A3.53 [評価] | 270–600 K、室は 273.15–373.15 K | RK4＋事象の切り出し | k(298)、温度の向き、刻みの収束 |
| H2SO4–H2O の溶解熱 | NBS rec. 620–677 [評価] | 298.15 K（他の温度は簡略化） | 表の線形補間 | 表の点の再現、単調、示量性 |
| 亜硫酸・ヘンリー | llnl.dat（固定 commit）[評価] | 0–300 ℃（ソフトウェア 273.15–373.15 K） | analytic 式 | log_k との一致、温度の向き |
| BaSO3 の Ksp | IUPAC-NIST SDS 26 [暫定評価] | 298.15 K のみ | 二分法 | 希塩酸の判定 |
| HSO4⁻・Kw・BaSO4 | M2（phreeqc.dat ほか）[評価] | 298.15 K | 同上 | BaSO4 飽和 |
| 酸の強さの境 0.70 | Lunge の観察からの推算 | – | 状態の切り替え | 結晶のテスト |
| 硫酸の上の水の分圧（CH1a.1） | Gmitro & Vermeulen (1963) Table A-IV [評価。±4–8%（0–150 ℃）] | 40–95%、273.15–573.15 K（外は値なし） | ln p を質量分率で線形補間、到達濃度は二分法 | 印刷値の再現、単調性、逆関数、脱硝塔の底のピンチ |
| 脱硝塔の上限 0.78 | 推算（CH1a.1 から予備） | 酸の出口温度がデータの範囲外のときだけ | 蒸発の上限 | – |
| 室の N2O（CH1a.1） | Inglis 1904（Lunge 1913 p. 953）× Lunge 1913 p. 559 の炉ガスの量 [推算：測定値の単位換算] | 工業の鉛室のみ（鐘・脱硝塔は除く） | 室の出口で 2 NO → N2O + ½ O2 | 選択率の再計算、元素・エネルギー保存、硝石なしで 0、鐘で 0 |
| 回収塔の NTU・容量 | 推算 | 充填 0–30 m、棚段 ≤128 | 1 − exp(−NTU) | 単調性・弱い酸 |
| 焙焼・硝石の分解・燃焼さじ | 簡略化 | 炉ガス 298.15–1200 K | 化学量論＋M12a 平衡 | 保存則 |
| 工程 | 既存 Flowsheet | – | 逐次モジュール法＋始動の初期値 | 4 構成の収支、規模不変、決定論 |

## 7. CH1b・CH1c が使う API

### core（`chemifacta_core::sulfuric_acid`）
| API | 用途 |
|---|---|
| `SulfuricAcidModel::builtin()` | 一度作って使い回す（データの読み込みを含む） |
| `model.roast(&feed, &nitre_acid, &RoasterConditions)` → `RoasterResult` | `RoasterConditions::default_for(&model)`。`gas`・`residue`・`air_feed`・`heat_rejected_j`・`adiabatic_gas_temperature_k` |
| `model.glover(&gas, T, &acid, &GloverConditions)` → `GloverResult` | `GloverConditions::default_for(&model)`。`acid_mass_fraction`・`heat_limited`・`water_evaporated_mol` |
| `model.chamber(&gas, T, &liquid, &ChamberConditions)` → `ChamberResult` | `volume_m3`・`temperature_k`・`steam_ratio`・`steps`。`so2_in/out_mol`・`acid_formed_mol`・`nitrosyl_formed_mol`・`residence_time_s`・`profile`（室の長さ方向の 40 点）・`regimes` |
| `model.absorb_nitrous(&gas, T, &acid, &NitrousAbsorberConditions)` → `AbsorberResult` | `contactor`（R2 の `ContactorDesign`）・`stages`。`recovery_fraction`・`acid_too_weak`・`capacity_limited` |
| `model.bell_jar(&BellJarConditions)` → `BellJarResult` | `observations`・`analysis`（水の平衡）・`gas`・`spoon_residue`・`deposit`。`sulfur_to_sulfate_mol` などは**バックエンドの真値**（画面に出さない） |
| `model.speciate(&inventory, headspace_m3)`、`model.barium_chloride_test(&solution, bacl2_mol, hcl_mol)`、`model.titration_ph(&solution, naoh_mol)` | 研究室の確認・滴定 |
| `model.sulfurous_pka()`、`model.so2_henry_mol_kg_atm(T)`、`model.data.no_oxidation.rate_constant(T)` | 定数の照会（研究ノートの資料など） |
| `model.acid_mass_fraction(&m)`、`model.water_for_mass_fraction(acid_mol, w)`、`model.enthalpy_j(&m, T)` | 酸の濃度・水量・エンタルピー |
| `HighTemperatureDatabase::sulfuric_acid()` / `extended(text)` | 熱化学（既存 builtin＋CH1a） |

### process（`chemifacta_process`）
| API | 用途 |
|---|---|
| `ProcessModel::lead_chamber()` | CH1a 用の工程モデル（溶解熱つき） |
| `lead_chamber::LeadChamberSettings::default_for(&model, SulfurSource)` / `with_towers(...)` | 既定の工場。項目：`source`・`sulfur_kg_per_day`・`roaster`・`nitre_per_100_sulfur`・`nitre_acid_ratio`・`nitre_acid_mass_fraction`・`chamber`・`glover: Option`・`absorber: Option`・`absorber_acid_fraction`・`glover_feed_fraction`・`startup_nitre_per_100_sulfur` |
| `settings.solve(&model)` → `(Flowsheet, SteadyState, LeadChamberMetrics)` | 指標：`sulfur_to_acid_fraction`（硫酸になった割合）・`net_acid_yield_fraction`・`product_acid_mass_fraction`（硫酸の濃度）・`product_solution_kg_per_day`・`product_h2so4_kg_per_day`・`nitre_per_100_sulfur`（硝石の消費）・`nitre_recycled_per_100_sulfur`・`nox_recovery_fraction`・`exit_so2_kg_per_day`・`exit_no_kg_per_day`・`exit_no2_kg_per_day`・`exit_nox_as_no2_kg_per_day`・`exit_n2o_kg_per_day`（CH1a.1 で追加）・`cinder_kg_per_day`・`nitre_cake_kg_per_day`・`steam_water_kg_per_day`・`air_kg_per_day`・`chamber_acid_mass_fraction`・`chamber_residence_time_s`・`water_short`（警告「水蒸気が足りません…」の条件）・`glover_acid_mass_fraction`・`steam_raising_kw`・`heat_rejected_kw`・`raw_materials_kg_per_t`・`byproducts_kg_per_t`・`location_loads`（soda と同じ `LocationLoad`、t-H2SO4 あたり） |
| `ChemicalUnit::{Roaster, Glover, LeadChamber, NitrousAbsorber, AcidDraw}` | 汎用ユニット（独自の工程図を組む場合） |
| `Flowsheet::solve_from(model, options, &initial)` | 初期値つきの定常計算（`solve` は従来どおり） |

`location_loads` の境界：`sulfur-feed:feed`（硫黄源＋硝石）、`nitre-pot-acid:feed`（鍋の酸）、`roaster:air`（運ばない）、`chamber:steam-water`、`residue`（焼鉱＋硝石かす）、`product-acid`、`exit-gas`（運ばない、排出は M13 へ）。CH1b の排出には `exit_so2_kg_per_day` と NO/NO2、N2O（CH1a.1）を使う。

### lab（`chemifacta_lab::sulfuric_acid`）
`BellJarSetup { sulfur_g, nitre_g, water_ml, minutes, temperature_c }`、`run_bell_jar(&model, &setup)` → `BellJarRun`（`observations`・`observation_codes`＝観察のコード（文はカタログ）、`barium_chloride_test` → `PrecipitateObservation::{NoPrecipitate, Dissolved, Remained}`＋`precipitate_code`、`titration_ph`、`backend_result`）、`sulfate_fraction_from_titration(naoh_endpoint_mol, sulfur_g)`（R1 と同じく、プレイヤーの読みだけから計算）。試薬量 `BARIUM_CHLORIDE_MOL`・`DILUTE_HCL_MOL`。まだ `Lab` の再生可能な `Operation` ではない（research の網羅 match を壊さないため）。CH1c で研究ノート・再生へつなぐ。

## 8. 残課題
- 鉛室の容積・硝石の消費が史料より小さい（§5）。混合・霧の反応・回収塔の物質移動の実測データがない。合わせるための調整はしていない。
- **窒素の損失（CH1a.1）**：N2O だけを経験値で追加した。史料で最大の経路（全損失の 50–70%、Inglis 1904/1906）は回収塔の不完全な吸収で、Sorel・Bailey は亜硝酸の蒸気張力（背圧）が原因とする。モデルの回収塔は背圧がなく移動単位も推算なので、この経路を小さく出す。Lunge 1913 pp. 347–350 にニトロシル硫酸からの N2O3 の損失の表（Lunge 1891 の実験）があるが、空気の量など条件を確かめておらず、平衡の分圧に直せていない（次の候補）。製品の酸に残る窒素・漏れ・N2/NH3 への還元は**未確認**（数値なし）でモデルに入れない。
- 硫酸の上の水の分圧は Gmitro & Vermeulen (1963) で収録した（CH1a.1）。脱硝塔の温度・濃度の分布と塔の中での酸の生成は未モデル化で、上端の平衡は警告だけ。
- NOHSO4 の熱化学は推算。BaSO3 の Ksp は暫定評価・298.15 K のみ。水溶液は理想活量。
- 回収塔の容量（N 1%）は未確認の換算に基づく推算で、系を回る硝石の量を強く決める。
- 硝石の鍋の酸は外部入力（自分の酸で回す場合の扱いは CH1b）。始動の手順に依存する二つの定常状態がある。
- 炉の SO3、昇華硫黄、ヒ素、焼鉱の FeS/硫酸塩、NO2 の水への溶解（硝酸）、亜硫酸の空気酸化は未モデル化。
- ライセンス：NIST SRD の再配布（M12a から継続）、ACP 2004 は CC BY-NC-SA 2.5（数値の引用だが商用上の確認が未解決）、Gmitro & Vermeulen (1963) の再配布の明示的な許諾（政府委託の報告書、未確認）。
- 研究室の `Operation`・再生・研究ノートへの接続、画面（CH1c）。経済・地域・排出（CH1b）。
- 実行時間：回収塔のある工程の 1 回の定常計算は release で約 30–70 ms（始動の 2 段を含む）、debug ではその数倍。CH1b で日ごとに呼ぶ場合はキャッシュが要る。

## 9. 実行した確認
- `cargo build --workspace`、`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`：結果は下記の最終記録。
- `cargo run --release -p chemifacta-process --example ch1a_history`：§5 の表。
- **CH1a.1 の最終記録（2026-11-10）**：`cargo build --workspace` 成功、`cargo test --workspace` 81 個のテストバイナリで 668 件成功・0 件失敗、`cargo clippy --workspace --all-targets -- -D warnings` 警告なし、`cargo fmt --all -- --check` 差分なし。§5 の表は同日の `ch1a_history` の出力。

## 10. 変更ファイル

**CH1a.1**：core `src/sulfuric_acid.rs`（種 `n2o`）、`src/sulfuric_acid/data.rs`（`NitrousOxideLoss`・`WaterVapourPressure`・`NitrogenLossHistory`）、`src/sulfuric_acid/units.rs`（室の N2O、脱硝塔の気液平衡。結果に `ChamberResult::n2o_formed_mol`、`GloverResult::vapour_limited`・`exit_water_saturation_ratio` を**追加**。既存の項目は変えていない）、`tests/sulfuric_acid.rs`；process `src/lead_chamber.rs`（指標 `exit_n2o_kg_per_day`、副産物 `N2O-emission` を追加）、`examples/ch1a_history.rs`（硝石の行き先、脱硝塔の割合）；data `ch1a-thermo.toml`（N2O(g)）、`ch1a-sulfuric.toml`（`[nitrous_oxide]`・`[water_vapour_pressure]`・`[history.nitrogen_loss]`）、`CH1a-sources.md`（§1・§4・§4a・§4b・§6・§7）；本書（§2.2・§2.3・§4・§5・§6・§8・§10）。

**CH1a**：
- core：`src/sulfuric_acid.rs`、`src/sulfuric_acid/{data,kinetics,units,aqueous,bell_jar}.rs`、`src/high_temperature.rs`（行の検証を共通化、任意の `classification`、`extended`・`sulfuric_acid` を追加。既存の結果は不変）、`src/lib.rs`、`tests/sulfuric_acid.rs`
- process：`src/lead_chamber.rs`、`src/chemical_unit.rs`（新しいユニット）、`src/model.rs`（`sulfuric`・`lead_chamber()`）、`src/stream.rs`（溶解熱の項、`sulfuric` があるときだけ）、`src/flowsheet.rs`（`solve_from`）、`src/lib.rs`、`tests/lead_chamber.rs`、`examples/ch1a_history.rs`
- lab：`src/sulfuric_acid.rs`、`src/lib.rs`、`tests/sulfuric_acid.rs`
- data：`ch1a-thermo.toml`、`ch1a-sulfuric.toml`、`CH1a-sources.md`
- docs：本書
