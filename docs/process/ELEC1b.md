# ELEC1b — 電気化学の中核 完了報告

> **日付**: 2026-11-22 / **作業ブランチ**: `elec1b-electro`
> **参照**: `docs/design/elec1-electrochemistry.md`（決定 1〜6、段階 ELEC1b）、`docs/process/ELEC1a.md`、`docs/process/POW1a.md`、`docs/core/LEDGER1b.md`、`AGENTS.md`

---

## 1. 実装の範囲と構成

1. **台帳・物性パラメータ**
   - `data/ledger/elec1b.toml`（`crates/chemifacta-core/src/ledger/packs.rs` の `ALL` に登録）:
     - 固体・イオン・材料レコード（`substance.zinc`, `substance.platinum`, `substance.chalcocyanite`, `substance.chalcanthite`, `substance.zinkosite`, `substance.goslarite`, `aqueous.cu_plus`, `aqueous.cu_2plus`, `aqueous.zn_2plus`, `material.{zinc_electrode,copper_electrode,platinum_electrode,graphite_electrode,copper_sulfate_solution,zinc_sulfate_solution,dilute_sulfuric_acid,sodium_sulfate_solution,potassium_sulfate_solution,potassium_chloride_solution,electrolysis_gas}`）と USGS Bulletin 2131 298.15 K 標準値（`formation_enthalpy`, `gibbs_formation_energy`, `entropy`）。
   - `data/elec/phreeqc-conductivity.toml`:
     - `data/PHREEQC-UserRightsNotice.txt` に従い改変・抽出元の表示を明記した上で、`data/brine-phreeqc.dat`（USGS `phreeqc.dat`）由来の 14 化学種パラメータ（`-gamma`, `-Vm`, `-dw`, `-viscosity`）と 7 個の水溶液錯平衡（`h2o`, `hso4`, `naso4`, `kso4`, `cuso4`, `znso4`, `znso4_2`）を収録。
   - `data/elec/electro.toml`:
     - 有効範囲（温度・圧力・重量モル濃度上限）、熱容量と標準熱力学補助値、`[暫定]` の電極反応速度・セル標準寸法・物質移動係数・実験機器特性・未校正バイアス・RT1 所要時間。

2. **`chemifacta-core`（`crates/chemifacta-core/src/electro/`、`lib.rs` に `pub mod electro;` 登録）**
   - `params.rs`: `data/elec/electro.toml` と `data/elec/phreeqc-conductivity.toml` の読み込みと整合検査。
   - `conductivity.rs`: PHREEQC 化学種平衡ソルバ、`calc_SC` による電気伝導度算出、電解質粘度計算、Jones-Dole 係数未収録イオン（`Cu2+`, `Zn2+`）高濃度域での警告出力。
   - `thermo.rs`: 298.15 K 標準値および熱容量積分から反応エンタルピー、ギブズ自由エネルギー、可逆電位差 `V_rev`、熱中立電圧 `V_tn = Delta H / (z F)`、起電力を計算。
   - `kinetics.rs`: Butler-Volmer / Tafel 型活性化過電圧、物質移動限界電流密度と濃度過電圧、副反応を含む電流効率分配（銅析出と水素発生の競合など）。
   - `lots.rs`: 電極・水溶液・気体ロットの組成、物質量、電荷と質量計算、元素保存則の維持。
   - `view.rs`: 定性観察モデル（`AppearanceKind`, `GasRateKind`, `ElecCellView`, `ElecLotView`）。未分析試料の組成数値は出さず外観・気泡発生勢いのみを表現。
   - `cell.rs`: セル電圧内訳（`V_rev + eta_a + eta_c + I * R_cell`）、ファラデー則（`Q = z F xi`）、断熱・等温熱収支、直列・並列ダニエル電池バンク（`M` 並列 × `N` 直列）と電解セルの連成回路解法、適用外条件（範囲外の温度・圧力・高濃度、および `KCl` 等塩素発生競合を伴う電解）の拒否、時間サブステップ積分（`max_substep_s = 10.0`）。

3. **`chemifacta-lab`・`chemifacta-research`（RT1 と実験台統合）**
   - `crates/chemifacta-lab/src/electro.rs`: `MODEL_TAG = "ELEC1b-electro-USGS-B2131-PHREEQC"`, `ElectroCellSlot`, `ElectrodeSide`, `ElectroObservation`, `ElectroEvaluation`, `operation_seconds`, `standard_bench`, `electro_lab`。
   - `crates/chemifacta-lab/src/{model.rs,instruments.rs,chemistry.rs,lib.rs}`:
     - `InstrumentKind::{Voltmeter, Ammeter}` と未校正バイアス・分解能・校正の適用。
     - `Unit::{Volt, Ampere, Coulomb, Joule, Ohm}`、`Bench.electro_cells` を含む実験台全体の元素・電荷保存検査。
     - 11 操作（`PrepareElectroSolution`, `AssembleDaniellCell`, `AssembleElectrolysisCell`, `MeasureOpenCircuitVoltage`, `DischargeDaniellBattery`, `ElectrolyzeWithBattery`, `ElectrolyzeWithPowerSupply`, `WeighElectroElectrode`, `MeasureElectroGasVolume`, `DisassembleElectroCell`, `ObserveElectro`）、RT1 所要時間、リプレイ検証、保存・復元。
   - `crates/chemifacta-research/src/record.rs`: `QuantityUnit::{Volt, Ampere, Coulomb, Joule, Ohm}` と `From<Unit> for QuantityUnit`。

4. **`chemifacta-godot`（Godot 境界）**
   - `crates/chemifacta-godot/src/elec_session.rs`（`crates/chemifacta-godot/src/lib.rs` に登録）:
     - `ElecSession`: Godot からの操作受付、公開状態・定性観察の JSON 出力（未分析組成の秘匿）、12 種類の安定な拒否コードへの写像、状態のエクスポート・インポート（リプレイ検証付き）。画面と表示文言は `ELEC1c` の範囲であり本段階では未実装。

---

## 2. 出典・許諾と除外対象

### 収録・参照した資料（許諾確認済み）

| 資料 ID | 資料名・取得元 | 許諾区分 | SHA-256 / 備考 | 用途 |
|---|---|---|---|---|
| `usgs-b2131` | U.S. Geological Survey Bulletin 2131 (Robie & Hemingway, 1995) | 米国政府著作物・パブリックドメイン | 既存 PDF ページ画像（`p-012, p-013, p-014, p-016, q-022, q-024, s-034, s-035`）を目視検証 | 固体・水溶液イオン・気体の 298.15 K 標準熱力学値 |
| `usgs-phreeqc-dat` | U.S. Geological Survey PHREEQC (`phreeqc.dat` / `data/brine-phreeqc.dat`) および C++ 公開ソース | 米国政府著作物・パブリックドメイン（改変明記条件あり） | `df235e45a50080ee94beccaa7c6b927de23cb8cc192373e4348edf69645e95e2`（`data/PHREEQC-UserRightsNotice.txt` に従い改変表示） | 化学種平衡、拡散係数、`-Vm`、粘度、`calc_SC` 電気伝導度式 |
| `daniell-1836` | J. F. Daniell (1836), *Phil. Trans. R. Soc.* | パブリックドメイン史料 | `fbf179d4de3674bcac2f17f952e54fb47ad35ca255a2e2fe811ccf4bb7f0358b` | ダニエル電池の構成・歴史的参照電圧（約 1.10 V）の比較 |
| `nicholson-1800` | W. Nicholson (1800) | パブリックドメイン史料 | `c2b0f4d674cacaa5bd7537e03104e671972602ced77f0dbff1293b24569c93e5` | 水の電解による水素：酸素 2:1 体積比の史料比較 |

### 除外・不使用とした資料

- **NIST SRD（Standard Reference Database）系データ集**: 再配布・ゲーム組込の利用許諾を確認できないため台帳・コードに未収録。
- **`pmc.ncbi.nlm.nih.gov`**: アンチボット／CAPTCHA ゲート（`/recaptcha/challengepage/`）が出現したため取得を中止し不使用。
- **`mdpi.com`（HTTP 403）・`nature.com`（認証画面リダイレクト）・`nvlpubs.nist.gov`（対象 PDF 404）**: アクセスまたは許諾確認不能のため不使用。

---

## 3. 知見・モデル・`[簡略化]`・`[暫定]` の区分

### 確認済み知見・保存則
- 元素・電荷・電気量（`Q = z F xi`）・第 1 法則エネルギー収支をすべての時間ステップで維持する。
- 有効範囲外（温度 `273.15..=373.15 K` 外、圧力 `50,000..=500,000 Pa` 外、溶質化学量論イオン全重量モル濃度 `> 5.0 mol/kgw`）および適用外系（`KCl` 水溶液を用いた電解など塩素発生競争を伴う系）は計算せずエラーで拒否する。

### `[簡略化]`（モデル上の割り切り）
- 水溶液・気体・固体の熱容量は温度域内定数／簡易扱いとし、電位側のネルンスト活量項を希薄〜中濃度域向け近似として扱う（導電率側は PHREEQC の拡張デバイ・ヒュッケル式＋イオン対平衡で計算）。
- 溶解金属イオン濃度ゼロ付近での対数発散を防ぐため、熱力学電位計算に微少下限 `trace_ion_molality = 1.0e-6` を設ける。
- 黒鉛電極の陽極酸化消耗および銅陽極の不働態詳細遷移は ELEC1b では追わず非消耗／代表交換電流密度で扱い、塩素競合系は未実装として明示的に拒否する。
- `phreeqc.dat` に `Cu+2`・`Zn+2` の Jones-Dole 粘度係数が欠落しているため、二価塩高濃度域（`divalent_viscosity_warn_molality = 0.5 mol/kgw` 超）では近似旨の警告（`Warning::Electro`）を発行する。
- 時間発展は最大刻み幅 `max_substep_s = 10.0 s` の準定常サブステップ積分で解く。

### `[暫定]`（未取得データに代わる仮パラメータ：すべて `data/elec/electro.toml` に分離）
- 電極反応速度: `alpha_default = 0.5`, `her_j0_pt = 10.0`, `her_j0_cu = 1.0e-2`, `her_j0_zn = 1.0e-4`, `her_j0_graphite = 5.0e-3`, `oer_j0_pt = 1.0e-2`, `oer_j0_graphite = 1.0e-3`, `oer_j0_cu_passivated = 1.0e-4`, `cu_j0 = 20.0`, `zn_j0 = 20.0`。
- 標準セル幾何・隔膜・物質移動係数: ダニエルセル `daniell_area_m2 = 2.0e-3 m2`・極間 `0.04 m`・隔膜抵抗 `1.2 ohm`、電解セル `electrolysis_area_m2 = 4.0e-4 m2`・極間 `0.03 m`・隔膜抵抗 `0.05 ohm`、`km_unstirred_m_per_s = 1.5e-5 m/s`、`km_stirred_m_per_s = 5.0e-5 m/s`。
- 実験機器精度・未校正バイアス: 電圧計（分解能 `1e-3 V`, 器差 `2e-3 V`, 未校正バイアス `0.08 V`）、電流計（`1e-4 A`, `2e-4 A`, `0.015 A`）、精密天秤（`1e-7 kg`）、温度計（`0.05 K`）、ガスビュレット（分解能 `1e-7 m3`, 器差 `2e-7 m3`）。
- RT1 所要時間: `assemble_cell_s = 300`, `disassemble_cell_s = 240`, `weigh_electrode_s = 60`, `measure_voltage_s = 15`, `measure_gas_volume_s = 45`, `prepare_solution_s = 180`, `observe_s = 30`, `calibrate_s = 120`。

---

## 4. 史料・文献基準との比較（パラメータ合わせ込みなし）

| 検証項目 | モデル算出結果 | 参照基準（史料・公開基準） | 備考 |
|---|---|---|---|
| ダニエル電池標準起電力（298.15 K） | `1.10069 V`（標準）、`1.10214 V`（1 m, 内部抵抗 `4.087 ohm`） | 約 `1.10 V`（`daniell-1836`・標準電極電位） | USGS B2131 熱力学値のみから導出 |
| 水の電解 可逆分解／熱中立電圧 | `V_rev° = 1.22868 V` / `V_tn° = 1.48105 V` | `1.229 V` / `1.481 V` | USGS B2131 `H2O(l)` 標準値より算出 |
| 水の電解 気体発生比（`0.5 A`, `600 s`） | `Q = 300.00 C`, `H2 = 0.001555 mol`, `O2 = 0.000777 mol`, 比 `2.000000:1`（`V_cell = 3.3183 V`: `1.2294 + 0.6031 + 0.2481 + 1.2377`） | モル比・体積比 `2:1`（`nicholson-1800`） | 湿潤捕集体積測定でも `2:1`（誤差範囲内） |
| 熱収支と熱中立点前後 | 断熱 `1.40 V` で液温低下（吸熱）、`2.60 V` で液温上昇（発熱） | `V_rev < V < V_tn` で吸熱、`V > V_tn` で発熱 | 第 1 法則エネルギー残差 `< 1e-6 J` |
| `KCl 1.0 mol/kgw` 電気伝導度（298.15 K） | `10.8134 S/m` | `10.862 S/m`（`ELEC1a.md` 参照値） | `phreeqc.dat` そのままの計算で約 0.45% 差 |
| 銅電量計・直並列駆動 | `0.05〜0.10 A`（1 m `CuSO4`）で銅析出 CE 約 100%、希薄／高電流で HER 競合。3 直列ダニエル電池で Pt/Pt 水電解が成立、1 セル駆動では電圧不足で極小電流 | ファラデーの電気分解則・直列起電力加算 | 電極秤量（陽極減量・陰極増量）が電流・時間と一致 |

---

## 5. 試験と検証

1. **対象モジュール試験**
   - `chemifacta-core` (`elec1b_electro::` 5 件通過 + `#[ignore]` 数値確認ベンチマーク 1 件、`ledger::` 5 件通過):
     - `standard_potentials_and_conductivity_match_usgs_and_kcl_benchmarks`
     - `daniell_cell_voltage_faraday_series_parallel_and_depletion`
     - `water_electrolysis_ratio_endothermic_transition_and_daniell_drive`
     - `copper_coulometer_and_competing_her_regime`
     - `salt_dissolution_views_range_rejections_and_determinism`
     - `report_numbers`（`#[ignore]`、単体実行時に標準値・分解電圧・KCl 導電率・電解内訳を出力）
   - `chemifacta-lab` (`elec1b_electro::` 1 件通過):
     - `electro_bench_daniell_water_copper_coulometer_calibration_and_replay`（3 直列ダニエル電池駆動による Pt/Pt 水電解・湿潤ガスビュレット 2:1 測定・電極秤量・塩溶解説・0.10 A 銅電量計・希薄 CuSO4 での HER 競合・未分析視認情報の非数値化・電圧計未校正バイアスと校正・リプレイおよびプレフィックス再現）
   - `chemifacta-godot` (`elec_session::tests::` 1 件通過):
     - `public_state_codes_refusals_without_leaks_and_restores_via_replay`（公開状態の非漏洩、拒否コード写像、`export_json` / `restore_json` のリプレイ復元）
2. **全体検証コマンド結果**
   - `tools/test-rust.sh`: `unit + integration: 1117 passed, 0 failed, 15 ignored`、`doc tests: 5 passed, 0 failed, 0 ignored`、`total passed: 1122`、`cargo check --workspace --examples` 通過
   - `cargo clippy --workspace --all-targets -- -D warnings`: 警告・エラー 0 件で通過
   - `cargo fmt --all -- --check`: 差分なし
   - `python3 tools/check-ui-text.py`: `UI TEXT PASS: 2725 keys; 0 uncatalogued Japanese literals; 230 documented non-UI exceptions`
   - `python3 tools/check-ledger.py`: `LEDGER PASS: 1778 names, 2161 records, 257 bindings, 804 properties, 42 sources`（`cleared: new=2232 inherited=432`, `on_hold: new=0 inherited=0`, `unconfirmed: new=0 inherited=1063`）

---

## 6. 残課題と今後の工程

- **`ELEC1c`**: 実験台 UI、セル状態・回路接続・測定器の表示、および下記日本語文言の実装。
- **`ELEC2`**: 食塩（NaCl / KCl）電解における隔膜法・塩素発生競合・苛性アルカリ製造の実装。
- **`ELEC3`**: 融解塩電解（アルミニウム製錬等）の実装。
- **`POW1b`**: 工場用直流電源・電力設備との接続および大規模連続電解炉。

---

## 7. 画面の文言の TODO（`ELEC1c` 向け）

本課題では画面の文言および `game/text/ja.csv` への追加を行っていない。`ELEC1c` で以下の文言キー・日本語テキストを整備する必要がある。

1. **操作（`Operation` 11 件）**
   - `PrepareElectroSolution`, `AssembleDaniellCell`, `AssembleElectrolysisCell`, `MeasureOpenCircuitVoltage`, `DischargeDaniellBattery`, `ElectrolyzeWithBattery`, `ElectrolyzeWithPowerSupply`, `WeighElectroElectrode`, `MeasureElectroGasVolume`, `DisassembleElectroCell`, `ObserveElectro`
2. **ストック・試薬・電極（15 件）**
   - `elec-zinc-plate`, `elec-copper-plate`, `elec-platinum-strip`, `elec-graphite-rod`, `elec-cuso4-1m`, `elec-cuso4-05m`, `elec-cuso4-005m`, `elec-znso4-1m`, `elec-h2so4-1m`, `elec-na2so4-05m`, `elec-k2so4-05m`, `elec-kcl-1m`, `elec-water`, `elec-chalcanthite`, `elec-goslarite`
3. **実験機器・単位・警告（9 件）**
   - 機器：`elec-voltmeter`, `elec-ammeter`, `elec-balance`, `elec-thermometer`, `elec-gas-burette`（新規 `InstrumentKind::{Voltmeter, Ammeter}` を含む）
   - 単位：`Unit::{Volt, Ampere, Coulomb, Joule, Ohm}` および `QuantityUnit::{Volt, Ampere, Coulomb, Joule, Ohm}`（V, A, C, J, Ω の表示と解説）
   - 警告：`Warning::Electro`（高濃度 `CuSO4` / `ZnSO4` における粘度近似限界など）
4. **定性観察（`chemifacta_core::electro::view` 14 件＋状態フラグ）**
   - `AppearanceKind`: `SilveryWhiteMetal`, `RedBrownMetal`, `BlueGrayMetal`, `DullBlackRod`, `DeepBlueLiquid`, `PaleBlueLiquid`, `ColorlessLiquid`, `BlueCrystals`, `WhiteCrystals`, `ColorlessGas`
   - `GasRateKind`: `None`, `GentleBubbling`, `BriskBubbling`, `VigorousBubbling`
   - `ElecCellView`: `catholyte_color`, `anolyte_color`, `anode_metal`, `cathode_metal`, `cathode_gas`, `anode_gas`, `fresh_copper_deposit`, `depleted`
5. **Godot 拒否コード（`ElecSession` 12 件）**
   - `"short"`, `"temperature_range"`, `"pressure_range"`, `"concentration_range"`, `"unsupported_chloride"`, `"invalid_electrode"`, `"invalid_electrolyte"`, `"invalid_circuit"`, `"current_limit"`, `"occupied_or_collector"`, `"invalid_setting"`, `"unknown_mode"`
