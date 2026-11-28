# ELEC1c 電気の実験の画面

設計：[docs/design/elec1c-screens.md](../design/elec1c-screens.md)（追加の決定 1〜4 を含む）
中核：[docs/process/ELEC1b.md](../process/ELEC1b.md)

## 実装

1. **実験台の見出しとワークスペース接続**
   - [lab_bench.gd](../../game/scripts/lab_bench.gd) の `EXPERIMENT_SCREENS`（`実験の画面 ▾` メニュー）に `OpenElectro`（`elec_panel.title`＝「電気の実験」）を追加した。
   - [notebook_workspace.gd](../../game/scripts/notebook_workspace.gd) に `elec` セッション、`ensure_elec()`、初期化、`save_workspace` / `load_workspace`（`elec_json`）を追加した。
   - [sandbox_workspace.gd](../../game/scripts/sandbox_workspace.gd) の `PANELS` と `panel_session` に `"elec"` を接続し、RT1 の研究作業の受け渡しに対応した。

2. **「電気の実験」画面（[elec_panel.gd](../../game/scripts/elec_panel.gd)）**
   - **切り替え・3 列構成**：上に「電池」「電気分解」の切り替え、本文は「試料と配合」「操作」「研究ノート」の 3 列、RT1 の下書きキューと UI3 のバックグラウンド見積もりに対応。
   - **左（試料と配合・器具の校正）**：標準 15 品と作成した溶液・使用済み電極/液・捕集気体を `ElecSources` に一覧表示し、「観察する」を積める。`液をつくる`、`ダニエル電池を組む`、`電気分解の槽を組む` の各原料選択と秤量入力（g）を備える。見出し「器具」の下に 5 計器（電圧計・電流計・天秤・温度計・気体のビュレット）、現在の校正状態（未校正／校正済み）、「校正する」ボタン、および未校正誤差の注意文を配置した（作業名「電気の実験：校正する」、ノート表示「%s ／ 校正」）。
   - **中（操作・結果・注意）**：`液をつくる`、`ダニエル電池を組む`、`電気分解の槽を組む`、`電池の電圧を測る`、`電池で電流を流す`、`電池で電気分解する`、`電源で電気分解する`（下の定電流近似の注意文を含む）、`電極を量る`（陰極・陽極の両方）、`気体の量を測る`、`槽をばらす`、`観察する` を提供。結果は電圧（V）・電流（A）・流した電気の量（C）・天秤（g）・気体体積（mL、℃、kPa）・液の温度（℃）、定性観察（`%s：%s。`、銅析出、電池使い切り）、および 3 つの注意文（「濃い硫酸銅・硫酸亜鉛の液の粘りは近似です。」は `viscosity_warning` が真のときのみ表示）を描画する。
   - **右（研究ノート）**：主張の追加、事前予測（「予測する起電力 %s V」＋「予測の誤差上限」、初期値 `1.10 V ± 0.02 V`）、`MeasureOpenCircuitVoltage` / `MeasureElectroGasVolume` / `WeighElectroElectrode` からの根拠自動選択（「起電力の測定」「気体の体積の測定」「電極の秤量」）、段階判定、直近 `elec` 記録の一覧を備える。

3. **文言・保存テキスト・ノート**
   - [ja.csv](../../game/text/ja.csv) に `elec_panel.*`、`saved_text.elec.*`、事前予測の単位（`電圧 / V`・`電流 / A`・`電気の量 / C`・`エネルギー / J`・`抵抗 / Ω`）を追加した。
   - [saved_text.gd](../../game/scripts/saved_text.gd) と [inline-exceptions.json](../text/inline-exceptions.json) に `elec` 作業名・手法・予測文・根拠の原文対応を追加した。
   - [notebook_graph.gd](../../game/scripts/notebook_graph.gd) に `Volt` (`V`)・`Ampere` (`A`)・`Coulomb` (`C`)・`Joule` (`J`)・`Ohm` (`Ω`) を追加した。
   - [research_notebook.gd](../../game/scripts/research_notebook.gd) の `_prediction_dialog`、`operation_text`（11 操作）、`observation_text`（`Electro` セル／ロット観察）、`elec_vessel`、`instrument_name` を実装した。

4. **Rust 側補足（735093f からの継続）**
   - [elec_session.rs](../../crates/chemifacta-godot/src/elec_session.rs) の `run_view` / `readings_view` に `viscosity_warning`（濃い Cu2+/Zn2+ 溶液の PHREEQC 粘度近似警告の有無）を追加し、内部文字列を漏らさず伝達するようにした。また `work_now` / `start_work` / `start_estimate` で既存の `live_lab` クローンを渡すことで履歴再リプレイを省略した（`restore_json` の完全リプレイ検証は維持）。
   - [chemistry.rs](../../crates/chemifacta-lab/src/chemistry.rs) と [lib.rs](../../crates/chemifacta-lab/src/lib.rs) に `#[derive(Clone)]` を追加した。

## 画面

1280×720（Mesa llvmpipe / OpenGL3）で `sandbox_smoke_test.gd` から撮影し、目で確かめた。

| 画像 | 確かめたこと |
|---|---|
| [elec1c-battery.png](elec1c-battery.png) | 電池タブ：校正済み起電力・放電（電圧・電流・電気量・液温）・両電極秤量・セル観察・3 注意文・右列「◎ 検証済み」主張。左列の「器具」「校正する」と注意文まで欠けず収まる。 |
| [elec1c-copper.png](elec1c-copper.png) | 電気分解タブ（電源）：Cu/Cu in 1 mol/kg CuSO4、陰極増量・陽極減量、「陰極に新しい銅が付いた」、粘度注意文、`つくった硫酸銅の液` 表示。 |
| [elec1c-water.png](elec1c-water.png) | 電気分解タブ（電池 3 個直列）：Pt/Pt in 1 mol/kg H2SO4、気泡発生観察、電源下の注意文。 |
| [elec1c-gas.png](elec1c-gas.png) | 気体の体積：陰極の気体・陽極の気体の体積（mL、℃、kPa）が約 2:1 で表示される。 |
| [elec1c-refusal.png](elec1c-refusal.png) | 断り（塩化物）：1 mol/kg KCl 電解組立で「塩化物の液の電気分解は、塩素が出るため、まだ扱えません。」を表示し実験台を変更しない。 |
| [elec1c-menu.png](elec1c-menu.png) | 実験台ヘッダの「実験の画面 ▾」メニュー（「電気の実験」を含む 8 項目）。 |

## 試験

- `chemifacta-godot` (`elec_session::tests`): `draft_steps_battery_electrolysis_gas_calibration_and_restore` に `viscosity_warning` 検証を追加、`refusals_leave_the_bench_unchanged` と合わせ通過。
- [text_catalog_test.gd](../../game/tests/text_catalog_test.gd): `SavedText` の ELEC1c 手法・予測・根拠キー・作業パネル名を検証。
- [notebook_smoke_test.gd](../../game/tests/notebook_smoke_test.gd): `Graph.UNITS` の電気単位 5 種、操作名・計器名・容器名・セル観察文言を検証。
- [lab_smoke_test.gd](../../game/tests/lab_smoke_test.gd): `OpenElectro` がヘッダメニューにあり独立ボタンがないことを検証。
- [m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd): 統合アーカイブに `elec_json` が含まれることを検証。
- [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd): `ui4()` の 8 項目メニュー順を更新し、`elec()` で標準 15 品順、未校正起電力・校正作業名・放電・検証済み主張、銅電量計（電源＋両電極秤量＋銅析出観察）、電池 3 個直列による水電解と気体体積 2:1 測定、塩化物拒否と 12 拒否コード、`つくった硫酸銅の液`／使用済み物名、UI3 非同期見積もり、保存／復元の一致を検証。

### 検証コマンド結果（最終編集後）

- `cargo fmt --all -- --check`: PASS（差分なし）
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS（警告 0 件）
- `python3 tools/check-ui-text.py`: `UI TEXT PASS: 2936 keys; 0 uncatalogued Japanese literals; 245 documented non-UI exceptions`
- `python3 tools/check-ledger.py`: `LEDGER PASS: 1778 names, 2161 records, 257 bindings, 804 properties, 42 sources` (`cleared: new=2232 inherited=432`, `on_hold: new=0 inherited=0`, `unconfirmed: new=0 inherited=1063`)
- `tools/test-rust.sh`: `unit + integration: 1121 passed, 0 failed, 15 ignored`, `doc tests: 5 passed, 0 failed, 0 ignored`, `total passed: 1126`, `cargo check --workspace --examples` PASS
- `tools/test-godot.sh --only check-ui-text,text,lab,notebook,sandbox,m14,p4b,ui1`: すべて PASS（`text` 2936 messages, `lab` 739 checks, `notebook` 545 checks, `sandbox` 1326 checks, `m14` 112 checks, `p4b` 270 checks, `ui1` 456 checks）

## 残課題・仕様 TODO

1. **左列の補助見出しの未定義文言（作字せず保留）**：[docs/design/elec1c-screens.md](../design/elec1c-screens.md) に「液をつくる」の溶媒液・結晶塩、および「電気分解の槽を組む」の電解液に対する短い見出し文言が指定されていないため、不足文言を新造せずドロップダウン＋質量入力のみを並べている（既存文言「陽極」「陰極」「陽極の側の液」「陰極の側の液」のみ使用）。必要なら短い見出し文言（「溶媒」「溶質」「電解液」など）を仕様に追加する。
2. **履歴フォールバック時のロット名**：[research_notebook.gd](../../game/scripts/research_notebook.gd) の `elec_vessel` は ID のみを受け取るため、`elec-prepared-*`（作成済み溶液）は既存の「水溶液」（`regional_inventory.phase.aqueous`）、`used_anode` / `used_cathode` は「陽極」「陰極」を返す（「電気の実験」画面内では `lot.material` を参照し、`追加の決定 2` どおり「つくった硫酸銅の液」「使った亜鉛の板」等を表示する）。履歴のみから材質別名を出す場合は操作／観察メタデータから補う検討が必要。
3. **未定義／未実装範囲（設計・`ELEC1b.md` どおり）**：塩化物（KCl 等）からの塩素発生競合・隔膜法（ELEC2）、融解塩電解（ELEC3）、工場電源・配線（POW1b）、槽寸法・隔膜抵抗の画面編集は未対象（画面の数値初期値・刻み幅・スピンボックス上限下限は `[暫定]`）。
