# 油脂の実験の画面（FAT1c）

設計：[docs/design/fat1c-screens.md](../design/fat1c-screens.md) ／ 中核：[docs/process/FAT1b.md](../process/FAT1b.md) ／ 形の先例：[CER1c.md](CER1c.md)

## 実装

- **実験台見出しと 3 列の画面**
  - [lab_bench.gd](../../game/scripts/lab_bench.gd)：見出し行の `窯業の実験`（`OpenCeramics`）の隣へ `油脂の実験`（`OpenSoap`）を追加し、見出し行の `separation` とボタン左右余白を `2 px` に調整して 1280 px 幅内で `初期化`（`ResetExperiment`）まで収めた。
  - [soap_panel.gd](../../game/scripts/soap_panel.gd)：3 列パネルを新設した。
    - 左列（`SoapSamplesScroll`）：`試料と配合`（`原料の選択` としての標準 10 試料＋地域 1 倉庫の対象 7 品目、`量る量 %s g`、`入れる容器`、`量る`、`下書きの手順`、`見込み` 表示、`依頼する` / `下書きを消す`）。
    - 中列（`SoapOperationsScroll`）：`操作`（`苛性化する` 温度・かき混ぜ時間、`けん化する` 温度・保持時間、`塩析する` 食塩質量・休ませる時間、`石けんを取り出す`、`硬水で試す` 滴下量、`滴定する` 手法 3 種＋試料量、`観察する`、`量る`、`準備中` / 結果届く日の表示、観察・計量・滴定読みおよび注意 6 行）。
    - 右列（`SoapNotebookScroll`）：`研究ノート`（`+主張を追加`、`予測するけん化価 %s mg KOH/g`、`予測の誤差上限`、`+事前予測を登録`、`証拠の種類`・`証拠を結びつける`、現在の段階、自動記録された一覧）。
- **作業スレッドと研究の列（RT1 / UI3）**
  - [soap_session.rs](../../crates/chemifacta-godot/src/soap_session.rs)：`SoapSession` を RT1 の形式（`SoapFile { serial, experiment, claim }`、`work_now` / `start_work` / `poll_work`、`start_estimate` / `poll_estimate` / `discard_estimate`、`receive_warehouse_lot`、`set_claim`、`open_bench`、`get_state`、`export_json` / `restore_json`）として実装し、苛性化温度範囲 `low_c` / `high_c`（`15〜100 ℃`）をエラーペイロードに含めるようにした。
  - [crates/chemifacta-research](../../crates/chemifacta-research/src/work/panel.rs)：`PANELS` へ `"soap"` を接続し、`soap_method`（`苛性化（温度・分）`、`けん化（温度・分）`、`塩析（食塩 g）`、`硬度の試験（Clark）`、`滴定（手法）`）と 8 種の `PlayerOperation`・`MilligramKohPerGram` 単位・`SAPONIFICATION_VALUE` / `ACID_VALUE` / `FREE_ALKALI` の計器整合チェック・日本語定数翻訳テーブルを整備した。
  - [soap.rs](../../crates/chemifacta-lab/src/soap.rs) / [analysis.rs](../../crates/chemifacta-core/src/soap/analysis.rs)：即終点でない滴定時に `SAPONIFICATION_VALUE` / `ACID_VALUE` / `FREE_ALKALI` の定量 `Measurement` を記録するよう拡張し、`salt_out_soap` で秤読取時刻が `advance` より先になっていた不整合を修正した。
- **文言・研究ノート接続・周辺修正**
  - [ja.csv](../../game/text/ja.csv)・[saved_text.gd](../../game/scripts/saved_text.gd)・[research_notebook.gd](../../game/scripts/research_notebook.gd)・[notebook_graph.gd](../../game/scripts/notebook_graph.gd)・[notebook_workspace.gd](../../game/scripts/notebook_workspace.gd)・[sandbox_workspace.gd](../../game/scripts/sandbox_workspace.gd)：設計書の文言（注意の `（15〜100 ℃）` および断り `15〜100 ℃ で試してください。` を含む）と記録手法・観察文・`mg KOH/g` 単位・保存復元（`soap_json`）を接続した。
  - [sandbox_bar.gd](../../game/scripts/sandbox_bar.gd)：通知消去タイマーを `SceneTree.create_timer`＋ラムダ捕獲から `_notices` 子ノードのワンショット `Timer` に変更し、通知破棄後にタイマーが発火した際の freed lambda capture エラーを解消した。

## 画面と目視確認

1280×720（Mesa llvmpipe / OpenGL3）で `sandbox_smoke_test.gd` の `fat1c()` から実画面を撮影し、全 8 枚を目視確認した。文字切れ・重なり・画面端はみ出しがないことを確認済み。

| スクリーンショット | 確認した内容 |
|---|---|
| [fat1c-header.png](fat1c-header.png) | 実験台見出しの `窯業の実験` の隣に `油脂の実験` があり、`初期化` まで 1280 px 幅内に収まっている。 |
| [fat1c-weigh.png](fat1c-weigh.png) | 3 列構成、標準 10 試料、`苛性化の釜` への計量下書き 3 行、作業スレッドの `見込み：1.6 時間（第 76 日に結果）`／`材料 約 0 銀` を確認。 |
| [fat1c-causticize.png](fat1c-causticize.png) | 苛性化完了後の結果（`苛性液：油は残っていない。`）・`（15〜100 ℃）` を含む注意 6 行・研究ノート記録 `苛性化（25 ℃、60 分）`。 |
| [fat1c-saponify.png](fat1c-saponify.png) | けん化後の観察（`石けん釜：油が多く残る。石けんができた。かすが浮く。`）・記録 `けん化（90 ℃、60 分）`。 |
| [fat1c-salted.png](fat1c-salted.png) | 塩析＋石けん取り出し後の観察、`けん化価 68.7 mg KOH/g`、`ビュレットの読み` 2 行、`天秤`、記録 `塩析（食塩 30 g）`。 |
| [fat1c-titration.png](fat1c-titration.png) | 主張＋事前予測 `予測するけん化価`＋再滴定 `検証` 結びつけによる `◎ 検証済み` と記録 `滴定（けん化価）`。 |
| [fat1c-hardness.png](fat1c-hardness.png) | Clark 硬水試験（17.50 mL 滴下、`試験の瓶：泡が 5 分続く。かすが出た。`、`硬度 8.0 度（Clark の表から）`）と記録 `硬度の試験（Clark）`。 |
| [fat1c-refusal.png](fat1c-refusal.png) | 110 ℃ 苛性化の断り文 `この温度では苛性化を計算できません。15〜100 ℃ で試してください。` と下部への固定表示。 |

## 試験

- **Rust**：
  - [fat1b_soap.rs](../../crates/chemifacta-lab/tests/all/fat1b_soap.rs)：即終点でない滴定の `SAPONIFICATION_VALUE` / `ACID_VALUE` / `FREE_ALKALI` 定量測定出力と即終点時の非出力、`SaltOutSoap` 記録妥当性。
  - [work.rs](../../crates/chemifacta-research/tests/all/work.rs)：`soap_panel_work_and_saponification_validation`（`soap` パネルの作業記録手法・事前予測登録＋第 2 回滴定による `KnowledgeStage::Verified` 到達・`Acid` 滴定による `ObservableMismatch` 拒否）。
  - [soap_session.rs](../../crates/chemifacta-godot/src/soap_session.rs)：`soap_session::tests`（`SoapSession` のワークフロー・滴定・硬水試験・断り・JSON 保存復元再現性）。
- **Godot 触ったスイート**（新規スイートは追加していない）：
  - `sandbox`（[sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd) `fat1c()`）：見出し配置・3 列幅・標準 10 試料順・下書き／見積／RT1 作業依頼と待機ロック／結果届き・苛性化／けん化／塩析・取り出し・硬水 Clark 試験（8.0 度・ビュレット）・SV 事前予測→検証済み・110 ℃ 断り文と全 18 断りコード分岐・UI3 別スレッド見積・セーブ／ロード一致。
  - `lab`（[lab_smoke_test.gd](../../game/tests/lab_smoke_test.gd)）：`OpenSoap` 見出しボタンと 1280×720 レイアウト。
  - `text`（[text_catalog_test.gd](../../game/tests/text_catalog_test.gd)）：`saved_text.soap.*` の翻訳・予測文・根拠文の変換確認。
  - `notebook`（[notebook_smoke_test.gd](../../game/tests/notebook_smoke_test.gd)）：`MilligramKohPerGram` 単位・`CausticizeLye` / `TitrateLot` 操作名・`soap-saponification-value` / `soap-burette` 計器名。
  - `m14`（[m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd)）：圧縮ワークスペース保存データに `soap_json` が含まれること。

## 残り（TODO・設計に書かれていない点）

- **設計に数値仕様がなく暫定とした操作条件の境界・刻み・初期値**：温度（`0〜150 ℃`・刻み `5`・初期値 苛性化 `25 ℃`／けん化 `100 ℃`）、撹拌・保持・静置時間、食塩量（刻み `0.1 g`・初期値 `30 g`）、硬水滴定滴下刻み（`0.05 mL`・初期値 `1.0 mL`）、滴定試料量（`0.1〜10 g`・刻み `0.1`・初期値 `2.0 g`）、予測けん化価（`0〜400`・刻み `0.1`・初期値 `195.0`）、許容誤差（`0.1〜100`・刻み `0.1`・初期値 `5.0`）。
- **生成ロット・中間物名の設計確認**：苛性化／けん化／塩析後に左列の選択へ自動切替する挙動、および [FAT1b.md](../process/FAT1b.md) 第 10 章の名称（かす・廃液・石けん素地等）とパネル表示名の細部整合。
- **けん化価以外の事前予測入力欄**：設計書に記載のある `予測するけん化価` のみを実装（酸価・遊離アルカリ・硬度（Clark 度）の欄は現段階では不要との方針により設けていない）。
- **滴定の空試験ビュレット見出し**：設計書の文言 `ビュレットの読み %s mL` をそのまま滴下側と空試験側の双方に用いており、空試験を区別する別見出しが必要な場合は文言決定後に分ける。
- **リプレイ互換注記**：`TitrateLot` が即終点でない場合に定量 `Measurement` を出力し、`SaltOutSoap` の秤読取時刻を工程経過後に揃えたため、旧バージョンで記録された該当ノート・実験台セーブの差替比較を行う場合は再生成を要する。
