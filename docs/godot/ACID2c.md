# ACID2c — 酸と肥料の実験の画面

設計：`docs/design/acid2c-screens.md`、`docs/design/acid2-acids-fertilizer.md`（決定 1〜5、段階 ACID2c）。先例：`docs/design/cer1c-screens.md`、`docs/godot/CER1c.md`。中核と実験台：`docs/process/ACID2b.md`。

## 1. 実装の範囲

- **実験台のヘッダとオーバーレイ（`game/scripts/lab_bench.gd`・`game/scripts/fertilizer_panel.gd`）**
  - 実験台のヘッダの右に「`酸と肥料の実験`」（`OpenFertilizer`）を置き、他の実験パネルと同じ `overlay_panel.gd` のオーバーレイ（`FertilizerPanel`）を開く。1280 px 幅で初期化ボタンまで全ボタンが 1 行に収まることを確認した。
  - パネル上部に 4 つの切り替え（`塩酸`・`過リン酸石灰`・`硫安`・`リンの分析`）を置き、本体は 3 列（左：`試料と配合`、中：`操作`、右：`研究ノート`）とした。
- **左列（`試料と配合`）と出どころの選択**
  - 標準の試薬瓶（`食塩`、`鉛室の硫酸（50° Bé）`、`濃い硫酸（60° Bé）`、`水`、`骨灰`、`リン鉱石（中品位）`、`リン鉱石（高品位）`、`アンモニア水`）、実験台で作ったロット（`過リン酸石灰`、`硫安の母液`、`回収した塩酸` など）、地域の倉庫のロット、調査報告が届いた地面の試料（`調査の試料を受け取る`）から選べるようにした。
  - 共通の「`酸を滴定する`」「`観察する`」「`量る`」を下部に置いた。
- **中央列（`操作`）と結果・注意の文・作業の依頼**
  - **塩酸**：`炉の温度 %d ℃`、`塩化水素を出す`、`入口の水温 %d ℃`、`接触の強さ %s`（注記：`接触の強さは、塔の高さと詰め物の多さの目安です。`）、`水で吸収する`。結果に `回収した塩酸`・`塔から出るガス`・`芒硝（塩ケーキ）`・`塩化水素のガス` の天秤の読み、滴定のビュレットの読みと `塩酸の濃さ %s %%`、観察、および塩酸吸収の注意の文を表示する。
  - **過リン酸石灰**：`硫酸と混ぜて固める`、`日数 %d 日`、`熟成させる`。結果に `過リン酸石灰` の重さ、観察（`乾いてもろい、穴の多い塊` / `酸が残って湿った、べたつく練り物`）、遊離の酸の滴定、および熟成の注意の文を表示する。
  - **硫安**：`母液と混ぜる`、`蒸発させる水の割合 %d %%`、`結晶にする温度 %d ℃`、`中和して煮詰めて結晶にする`。結果に `硫安` と `硫安の母液` の重さ、未飽和時の観察（`液が飽和していないので結晶は出ず、母液だけが残った`）、結晶の観察（`白い結晶`）、および溶解度の注意の文を表示する。
  - **リンの分析**：`リンを溶かし出す`（`水で`・`クエン酸で`・`強い酸で全部`）、`マグネシア混液で沈める`、`温度 %d ℃`、`沈殿を強熱する`、`リンの割合を計算する`。結果に試料の天秤の読み、`リン酸アンモニウムマグネシウムの沈殿`、`強熱した残り（Mg₂P₂O₇）` の天秤の読み、`P₂O₅ %s %%（%s から）`（`水に溶ける分`・`クエン酸に溶ける分`・`全部`）、`P %s %%`、および重量分析の注意の文を表示する。
  - **研究の作業（RT1 / UI3）**：各操作は下書き（`作業の依頼`）に入り、所要時間と材料費の見込み（`draft_estimate`、バックグラウンド計算時は別スレッド）と結果の届く日を表示する。熟成の日数はそのまま研究時間に含まれる。
- **右列（`研究ノート`）と記録の手法・事前予測・証拠（`crates/chemifacta-research`・`game/scripts/saved_text.gd`・`game/scripts/research_notebook.gd`）**
  - 研究作業のパネル一覧（`PANELS`）に `"fertilizer"` を追加し、12 個の `ACID2b` 操作を `PlayerOperation` に接続した。
  - 完了した作業の記録の手法を `塩化水素の発生（%d ℃）`、`塩酸の吸収`、`過リン酸石灰の混合`、`熟成（%d 日）`、`硫安の晶析`、`リンの重量分析（%s）`、`酸の滴定` として自動記録する。
  - 主張の追加、事前予測 `予測する可給態の P₂O₅ %s %%`（および既存の `予測の誤差上限`）の登録、最新の重量分析（根拠原文：`リンの重量分析`）または滴定（根拠原文：`酸の滴定`）の証拠の結びつけ（観測・事前予測の検証・再現性の確認）を実装し、事前予測の検証で主張が `検証済み` になることを確かめた。
- **Godot 境界と保存（`crates/chemifacta-godot/src/fertilizer_session.rs`・`game/scripts/notebook_workspace.gd`・`game/scripts/sandbox_workspace.gd`）**
  - `FertilizerSession` に `open_bench`、`work_now`、`start_work`、`poll_work`、`start_estimate`、`poll_estimate`、`discard_estimate`、`receive_survey_sample`、`receive_warehouse_lot`、`set_claim`、`export_json`、`restore_json` を実装し、ワークスペースの保存・読込に `fertilizer_json` を接続した。
  - `docs/design/acid2c-screens.md` の 22 個の断りの文をすべて `ja.csv` と `fertilizer_panel.gd` に登録し、断ったときに実験台の状態が変わらないことを確かめた。

## 2. 画面の確認（スクリーンショット）

1280×720 で実際に画面を開いて撮影した 5 枚を `docs/godot/` に置いた。

- `docs/godot/acid2c-hcl.png`：塩酸（塩化水素の発生・水での吸収・回収した塩酸の滴定と観察）
- `docs/godot/acid2c-superphosphate.png`：過リン酸石灰（混合・14 日熟成・観察と記録）
- `docs/godot/acid2c-ammonium-sulfate.png`：硫安（中和・濃縮・晶析・母液と結晶の観察）
- `docs/godot/acid2c-analysis.png`：リンの分析（水抽出とクエン酸抽出の重量分析・事前予測の検証による「検証済み」）
- `docs/godot/acid2c-refusal.png`：断り（強熱温度の範囲外の拒否文と、実験台の状態が不変であることの確認）

いずれも 3 列とヘッダが画面内に収まり、内部識別子・未展開の書式（`%s`・`%d`・`{`）・化学式の漏れや文字重なりがないことを確認した。

## 3. 検証とテスト

- `crates/chemifacta-research/tests/all/work.rs`：`fertilizer_panel_work_names_its_records_and_validates_p2o5_prediction`
- `crates/chemifacta-godot/src/fertilizer_session.rs`：`public_state_holds_no_composition_codes_refusals_and_restores`、`draft_work_steps_run_all_four_tabs_and_restore`
- `game/tests/text_catalog_test.gd`：`SavedText` の `ACID2c` 記録手法・事前予測文のカタログ変換確認
- `game/tests/sandbox_smoke_test.gd`：`fertilizer()`（4 つのタブの実験・研究作業の依頼と到着・記録の手法・事前予測と「検証済み」・全断りコード・UI3 バックグラウンド見込み・保存と読込）
- 実行した検証コマンド：
  - `tools/test-rust.sh`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo fmt --all -- --check`
  - `python3 tools/check-ui-text.py`
  - `python3 tools/check-ledger.py`
  - `tools/test-godot.sh --only check-ui-text,text,lab,notebook,sandbox,p4b`

## 4. 残りと文言の TODO

- `docs/design/acid2c-screens.md` で定められた文言はすべて `game/text/ja.csv` に入れ、未決定の文言の追加はない（TODO なし）。
- 工場・市場・立地（`ACID2d`）および黒色火薬（`ACID2e`）は後続段階の範囲とする。
