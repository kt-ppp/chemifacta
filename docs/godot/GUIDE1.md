# GUIDE1 — はじめの手引き

新規開始時に基本の流れを確認できる小さな案内パネルを実装した。

## 対応

- **案内パネル (`game/scripts/guide_panel.gd`)**
  - `CanvasLayer`（`layer = 30`、`GuidePanelLayer`）として実装し、`SandboxBar`（`y >= 36`）の下に半透明の暗幕（`GuideDim`、`MOUSE_FILTER_STOP`）と中央配置の `PanelContainer`（幅 640 px、`res://themes/instrument.tres`）を重ねる。
  - 上段に `PanelTitle` 見出し（「はじめの手引き」）と右上の「閉じる」ボタン、区切り線の下に `ScrollContainer`（横スクロール無効、縦スクロールバー幅 8 px）を配置し、画面高さや長い内容でも縦にスクロールして収まるようにした。
  - 各節は `SectionTitle` 小見出しと折り返し付き通常ラベル（`autowrap_mode = AUTOWRAP_WORD_SMART`）の 6 節で構成し、閉じるボタンまたは `Esc` キー（`KEY_ESCAPE`、入力を消費して背面の操作へ伝播させない）で閉じる。
- **上の帯と初回自動表示 (`game/scripts/sandbox_bar.gd`, `game/scripts/title.gd`, `game/scripts/sandbox_workspace.gd`, `game/scripts/notebook_workspace.gd`)**
  - `SandboxBar` のナビゲーション列で「帳簿」（`ledger`）と「タイトル」（`title`）の間にトグル式ボタン「手引き」（`SandboxNav_guide`）を追加し、押すと案内パネルを開いてボタンの押下状態を同期する。
  - `SandboxWorkspace.pending_guide`（メモリ上の 1 回限りフラグ、保存形式は不変）を追加し、`title.gd` の `start_new()` で「はじめから」開始確定時のみ `true` にする。`region.tscn` の `SandboxBar._ready()` で 1 回だけ `pending_guide` を消費して `open_guide` を遅延呼び出しする。
  - 「つづきから」（`title.gd` の `continue_game()` / `NotebookWorkspace.load_workspace()`）、「自由実験」（`NotebookWorkspace.start_free()`）、および `SandboxWorkspace.start_new()` 直接呼び出しでは `pending_guide = false` を保ち、自動表示しない。
- **文言 (`game/text/ja.csv`, `game/text/ja.ja.translation`)**
  - `sandbox_bar.navigation.guide`、`guide_panel.title`、`guide_panel.close`、`guide_panel.section_1`〜`guide_panel.section_6` の `heading`・`body`（全 15 キー）を指定文言どおりに追加し、`tools/import-godot.sh` で翻訳カタログを更新した。

## 試験

- **`game/tests/guide1_smoke_test.gd`**（`tools/test-godot.sh` に登録済み）
  - タイトル画面から「はじめから」→研究機関名確定で `region.tscn` に入り、「はじめの手引き」が 1 回だけ自動で開くこと。
  - 「手引き」ボタンが `SandboxNav_ledger` と `SandboxNav_title` の間にあり、`toggle_mode`・文言・1280×720 範囲収まり（通常時および延滞 `SandboxArrears` 表示時）を満たすこと。
  - パネルの幅（約 640 px）、水平中央配置（リサイズ時も再中央配置）、右上「閉じる」ボタン位置、全 15 キーの `ja.csv` / `TranslationServer` 一致、表示中文字列に内部キー・`TODO`・`{}`・`%s`・`%d` 等の差し込み記号や文字化けが出ないこと。
  - 「閉じる」ボタンで閉じ、他画面（`orders`）往復後や、保存→「タイトル」→「つづきから」再開後には自動で開かないこと。
  - 「手引き」ボタンで開き、`Esc` キーで閉じること（`region.tscn` と `facility.tscn` の双方で確認）。
  - 長い内容を追加した状態で縦スクロールバーが有効になり、`scroll_vertical` で下端までスクロールでき、パネル下端がビューポート内に収まること。
- **検証実行コマンド**
  - `tools/test-rust.sh`
  - `cargo clippy --workspace --all-targets -- -D warnings`
  - `cargo fmt --all -- --check`
  - `python3 tools/check-ui-text.py`
  - `tools/test-godot.sh`

## 画像

- [guide1-handbook.png](screenshots/guide1-handbook.png)（1280×720、`region.tscn` 初回開始直後に「はじめの手引き」が自動表示された状態）
- [guide1-region-closed.png](screenshots/guide1-region-closed.png)（1280×720、「閉じる」で閉じた後の `region.tscn` と上帯ナビゲーション）
- 撮影コマンド：`tools/capture-guide1.sh`（`gl_compatibility` / ソフトウェア描画、489 checks、`GUIDE1 PASS` を目視確認済み）

## 残り

- **仮・初期固定文言の扱い**：6 節の本文は GUIDE1 で指定された初期案内の文言をそのまま固定キーで表示している（画面上に `TODO` は出していない）。今後の工程・UI 変更（別製法・別地域導線など）に合わせて更新が必要になった場合はカタログ文言を見直す。
- **初回案内フラグの永続化なし**：指定どおり保存形式を変更していないため、自動表示は「はじめから」直後の 1 セッション内メモリ状態のみを扱う（「つづきから」で再開した既存セーブでは自動で開かない）。
- **ツールチップ重なりに関する補足**：キャプチャ環境のように初期カーソル位置が 3D `SubViewportContainer` 上に止まったままシーン切替直後の遅延時間に達すると、背面の `tooltip_text` ポップアップが `CanvasLayer` 上に描画される場合がある（通常プレイでボタンを押して遷移した位置やマウス移動後の位置では `GuideDim` がポインタ入力を遮断する）。
