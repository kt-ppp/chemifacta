# ELEC1c 電気の実験の画面

設計：[docs/design/elec1c-screens.md](../design/elec1c-screens.md)（追加の決定 1〜4・ELEC1c.1 を含む）
中核：[docs/process/ELEC1b.md](../process/ELEC1b.md)

## 実装

1. **実験台の見出しとワークスペース接続**
   - [lab_bench.gd](../../game/scripts/lab_bench.gd) の `EXPERIMENT_SCREENS`（`実験の画面 ▾` メニュー）に `OpenElectro`（`elec_panel.title`＝「電気の実験」）を追加した。
   - [notebook_workspace.gd](../../game/scripts/notebook_workspace.gd) に `elec` セッション、`ensure_elec()`、初期化、`save_workspace` / `load_workspace`（`elec_json`）を追加した。
   - [sandbox_workspace.gd](../../game/scripts/sandbox_workspace.gd) の `PANELS` と `panel_session` に `"elec"` を接続し、RT1 の研究作業の受け渡しに対応した。

2. **「電気の実験」画面（[elec_panel.gd](../../game/scripts/elec_panel.gd)）**
   - **切り替え・3 列構成**：上に「電池」「電気分解」の切り替え、本文は「試料と配合」「操作」「研究ノート」の 3 列、RT1 の下書きキューと UI3 のバックグラウンド見積もりに対応。
   - **左（試料と配合・器具の校正）**：標準 15 品と作成した溶液・使用済み電極/液・捕集気体を `ElecSources` に一覧表示し、「観察する」を積める。`液をつくる`（「溶かす水」「溶かす結晶」）、`ダニエル電池を組む`、`電気分解の槽を組む`（「陽極」「陰極」「槽の液」）の各原料選択と秤量入力（g、`min_value = 0.1`, `step = 0.1`）を備える。見出し「器具」の下に 5 計器（電圧計・電流計・天秤・温度計・気体のビュレット）、現在の校正状態（未校正／校正済み）、「校正する」ボタン、および未校正誤差の注意文を配置した（作業名「電気の実験：校正する」、ノート表示「%s ／ 校正」）。
   - **中（操作・結果・注意）**：`液をつくる`、`ダニエル電池を組む`、`電気分解の槽を組む`、`電池の電圧を測る`、`電池で電流を流す`、`電池で電気分解する`、`電源で電気分解する`（下の定電流近似の注意文を含む）、`電極を量る`（陰極・陽極の両方）、`気体の量を測る`、`槽をばらす`、`観察する` を提供。時間入力（分）も `step = 0.1` として `0.5 分` 等が端数へ丸められないようにした。結果は **作業ごとのまとまり（新しい順に最大 3 つ）** とし、各まとまりの見出しを「`%s（第 %d 日）`」（作業の名前と届いた日、古いものは研究ノート）として、その作業の読み・観察・校正済み行・該当注記のみを描画する（`濃い硫酸銅・硫酸亜鉛の液の粘りは近似です。` は該当作業の `viscosity_warning` が真のときのみ、`電池で電気分解する` のみ 3 本の 1 mol/kg ダニエル電池側を含めて表示）。新しい結果が届いた際は最新まとまりの先頭が操作列スクロール上端に見えるようスクロールする。
   - **右（研究ノート）**：主張の追加、事前予測（「予測する起電力 %s V」＋「予測の誤差上限」、初期値 `1.10 V ± 0.02 V`）、`MeasureOpenCircuitVoltage` / `MeasureElectroGasVolume` / `WeighElectroElectrode` からの根拠自動選択（「起電力の測定」「気体の体積の測定」「電極の秤量」）、段階判定、直近 `elec` 記録の一覧を備える。

3. **文言・保存テキスト・ノート**
   - [ja.csv](../../game/text/ja.csv) に `elec_panel.*`（`ELEC1c.1` で `elec_panel.result_group`, `elec_panel.prepare_solvent`, `elec_panel.prepare_salt`, `elec_panel.bath_liquid` を追加）、`saved_text.elec.*`、事前予測の単位（`電圧 / V`・`電流 / A`・`電気の量 / C`・`エネルギー / J`・`抵抗 / Ω`）を追加した。
   - [saved_text.gd](../../game/scripts/saved_text.gd) と [inline-exceptions.json](../text/inline-exceptions.json) に `elec` 作業名・手法・予測文・根拠の原文対応を追加した。
   - [notebook_graph.gd](../../game/scripts/notebook_graph.gd) に `Volt` (`V`)・`Ampere` (`A`)・`Coulomb` (`C`)・`Joule` (`J`)・`Ohm` (`Ω`) を追加した。
   - [research_notebook.gd](../../game/scripts/research_notebook.gd) の `_prediction_dialog`、`operation_text`（11 操作）、`observation_text`（`Electro` セル／ロット観察）、`elec_vessel`、`instrument_name` を実装した。

4. **Rust 側補足（735093f からの継続・ELEC1c.1）**
   - [elec_session.rs](../../crates/chemifacta-godot/src/elec_session.rs) の `ElecFile` に `works: Vec<WorkBatch>`（`start..end` と代表 `action`、後方互換 `#[serde(default)]`）を追加し、`readings_view` の `batches` 配列に新しい順で最大 3 件の作業別読み・観察・`viscosity_warning` を返すようにした（従来のトップレベル鍵も互換維持）。
   - `work_now` / `start_work` / `start_estimate` で既存の `live_lab` クローンを渡すことで履歴再リプレイを省略した（`restore_json` の完全リプレイ検証は維持）。
   - [chemistry.rs](../../crates/chemifacta-lab/src/chemistry.rs) と [lib.rs](../../crates/chemifacta-lab/src/lib.rs) に `#[derive(Clone)]` を追加した。

5. **銅の電量計（+13.0 mg / +7.0 mg、9.533 C）の原因調査と修正（ELEC1c.1）**
   - [electro::lots](../../crates/chemifacta-core/src/electro/lots.rs)・[electro::cell](../../crates/chemifacta-core/src/electro/cell.rs)・[weigh_electro_electrode_op](../../crates/chemifacta-lab/src/electro.rs) は電極固相ロットのみを直接秤量しており、電解液の付着はない（したがって「電極を洗って乾かす」操作は不要）。
   - 従来の撮影（`20.0130 g` / `20.0070 g`、表示電気量 `9.533 C`）の原因は 3 点の重なりだった：(a) [elec_panel.gd](../../game/scripts/elec_panel.gd) `_grams_spin` が `min_value = 0.01`, `step = 0.5` のため、両電極の `20.0 g` 入力が Godot `Range` により **`20.01 g`（両極 +10.0 mg）** に丸められていた、(b) 時間入力も `min_value = 0.1`, `step = 0.5` のため `0.5 分` が **`0.6 分`（36.0 s）** に丸められていた、(c) 電流計 `elec-ammeter` が未校正バイアスを持つため、`0.25 A × 36.0 s = 9.00 C`（理論析出量 `±3.0 mg`）の条件で表示が `9.533 C`（`3.14 mg` 相当）となり、実電極が `20.0100 g ± 0.0030 g` ＝ 陰極 `20.0130 g`・陽極 `20.0070 g` となっていた。
   - スピンボックスを `min_value = 0.1, step = 0.1`（g／分）に修正して端数丸めを解消し、銅電量計試験では電流計校正＋電解前秤量＋電解後秤量（`0.25 A × 1.0 分 ＝ 15.0 C` → `Δm ≈ ±4.94 mg`）を検証するようにした。

## 画面

1280×720（Mesa llvmpipe / OpenGL3）で `sandbox_smoke_test.gd` から撮影し、目で確かめた（ELEC1c.1 で `elec1c-battery.png`・`elec1c-copper.png`・`elec1c-water.png`・`elec1c-gas.png`・`elec1c-refusal.png` を再撮影）。

| 画像 | 確かめたこと |
|---|---|
| [elec1c-battery.png](elec1c-battery.png) | 電池タブ：左列の「溶かす水」「溶かす結晶」「器具」「校正する」が欠けず収まり、結果最上部に「電気の実験：電池で電流を流す（第 37 日）」＋校正まとまりを作業別表示。右列に「◎ 検証済み」主張。 |
| [elec1c-copper.png](elec1c-copper.png) | 電気分解タブ（電源）：左列「溶かす水」「溶かす結晶」「槽の液」、電流計校正後 `0.2500 A × 1.0 分 = 15.0 C` で「電気の実験：電極を量る（第 39 日）」`20.0001 / 19.9999 g` から「電気の実験：電源で電気分解する（第 40 日）」陰極 `20.0049 g`・陽極 `19.9950 g`（ファラデー理論値 ±4.94 mg と一致）＋銅析出観察を表示。 |
| [elec1c-water.png](elec1c-water.png) | 電気分解タブ（電池 3 個直列）：Pt/Pt in 1 mol/kg H2SO4、最上段の「電気の実験：電池で電気分解する（第 41 日）」には水電解の読み・気泡観察・3 本の 1 mol/kg ダニエル電池由来の注意文のみを表示し、銅電量計の天秤行（第 40 日）と明確に分離される。 |
| [elec1c-gas.png](elec1c-gas.png) | 気体の体積：最上段「電気の実験：気体の量を測る（第 42 日）」に陰極・陽極の気体体積（`1.3 / 0.6 mL`、約 2:1、℃、kPa）のみが表示され、銅の天秤行や濃い硫酸銅の注記が混ざらない（新着順最大 3 作業に制限）。 |
| [elec1c-refusal.png](elec1c-refusal.png) | 断り（塩化物）：1 mol/kg KCl 電解組立で「塩化物の液の電気分解は、塩素が出るため、まだ扱えません。」を表示し実験台を変更しない。 |
| [elec1c-menu.png](elec1c-menu.png) | 実験台ヘッダの「実験の画面 ▾」メニュー（「電気の実験」を含む 8 項目）。 |

## 試験

- `chemifacta-godot` (`elec_session::tests`): `copper_coulometer_faraday_and_work_batches`（電解前秤量・電流計校正後の `0.25 A × 1.0 分 = 15.0 C` で陰極増量／陽極減量がそれぞれ `± Q × 63.546 ÷ (2 × 96485.33212)` と一致すること、および作業別 `batches` が最大 3 件で混在しないこと）を追加、`draft_steps_battery_electrolysis_gas_calibration_and_restore`・`refusals_leave_the_bench_unchanged` と合わせ 3/3 通過。
- [text_catalog_test.gd](../../game/tests/text_catalog_test.gd): `SavedText` の ELEC1c 手法・予測・根拠キー・作業パネル名を検証（全 2940 文言）。
- [notebook_smoke_test.gd](../../game/tests/notebook_smoke_test.gd): `Graph.UNITS` の電気単位 5 種、操作名・計器名・容器名・セル観察文言を検証。
- [lab_smoke_test.gd](../../game/tests/lab_smoke_test.gd): `OpenElectro` がヘッダメニューにあり独立ボタンがないことを検証。
- [m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd): 統合アーカイブに `elec_json` が含まれることを検証。
- [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd): `elec()` で左列見出し（`溶かす水`・`溶かす結晶`・`槽の液`）、質量／時間スピンボックス非丸め、作業別結果見出し「`%s（第 %d 日）`」最大 3 件制限、未校正起電力・校正・放電・検証済み主張、電流計校正＋銅電量計（電解前後の秤量差 `Δm ≈ ± Q × 63.546 ÷ (2F)`）、電池 3 個直列による水電解と気体体積 2:1 測定（天秤行／不要な濃い CuSO4 注記非混入）、塩化物拒否と 12 拒否コード、UI3 非同期見積もり、保存／復元の一致を検証。

### 検証コマンド結果（コード最終編集後）

- `cargo fmt --all -- --check`: PASS（差分なし）
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS（警告 0 件）
- `python3 tools/check-ui-text.py`: `UI TEXT PASS: 2940 keys; 0 uncatalogued Japanese literals; 245 documented non-UI exceptions`
- `python3 tools/check-ledger.py`: `LEDGER PASS: 1778 names, 2161 records, 257 bindings, 804 properties, 42 sources` (`cleared: new=2232 inherited=432`, `on_hold: new=0 inherited=0`, `unconfirmed: new=0 inherited=1063`)
- `tools/test-rust.sh`: `unit + integration: 1122 passed, 0 failed, 15 ignored`, `doc tests: 5 passed, 0 failed, 0 ignored`, `total passed: 1127`, `cargo check --workspace --examples` PASS
- `tools/test-godot.sh --only check-ui-text,text,lab,notebook,sandbox,m14,p4b,ui1`: すべて PASS（`text` 2940 messages, `lab` 739 checks, `notebook` 545 checks, `sandbox` 1344 checks, `m14` 112 checks, `p4b` 270 checks, `ui1` 456 checks）

## 残課題・仕様 TODO

1. **履歴フォールバック時のロット名**：[research_notebook.gd](../../game/scripts/research_notebook.gd) の `elec_vessel` は ID のみを受け取るため、`elec-prepared-*`（作成済み溶液）は既存の「水溶液」（`regional_inventory.phase.aqueous`）、`used_anode` / `used_cathode` は「陽極」「陰極」を返す（「電気の実験」画面内では `lot.material` を参照し、`追加の決定 2` どおり「つくった硫酸銅の液」「使った亜鉛の板」等を表示する）。履歴のみから材質別名を出す場合は操作／観察メタデータから補う検討が必要。
2. **未定義／未実装範囲（設計・`ELEC1b.md` どおり）**：塩化物（KCl 等）からの塩素発生競合・隔膜法（ELEC2）、融解塩電解（ELEC3）、工場電源・配線（POW1b）、槽寸法・隔膜抵抗の画面編集は未対象（画面の数値初期値・刻み幅・スピンボックス上限下限は `[暫定]`）。
