# NAME1 — 研究機関の名前

## 対応

- 既定名は「中央理化研究院」。タイトルの「はじめから」は、同じ中央パネルの名前入力に進む。初期値を全選択し、「この名前で始める」または Enter で開始。「戻る」は現行の状態を変更せずタイトルへ戻る。
- 帳簿の見出し直下に名前と「名前を変える」を表示。「決める」または Enter で変更し、「やめる」で破棄。成功時は既存の `NoteLabel` で「研究機関の名前を「%s」にしました。」を表示。
- 見出し・小見出し・入力・ボタン・エラーは既存の `instrument.tres` と `research_notebook.gd` の部品を使用。新しい色・フォントは追加していない。
- 入力は前後の Unicode 空白を除いて 1〜20 Unicode スカラー値。改行（行・段落区切りを含む）と制御文字は、除去前の入力に含まれていれば拒否する。無効な入力では状態を更新しない。エラーは指示の文言をそのままカタログに収録。
- 本拠の施設名「中央研究所」とタイトルの説明文は変更していない。新しい画面文言は `game/text/ja.csv`、保存の既定値だけは `chemifacta-economy/src/saved.rs` に保持し、文言検査の例外に理由を記録した。

## 状態・保存

`chemifacta-godot/src/economy_session.rs` の `State.institution_name` に、検証済みの `chemifacta_economy::InstitutionName` を保持する。化学・経済・物流の計算用の状態とコマンドには追加していない。

- 名前のない経済セッション保存は既定名で読む。
- 既定名は `skip_serializing_if` で保存に書かない。既定に戻した保存も元のバイト列と一致する。
- 変更した名前は通常のワークスペース保存に含め、読み込み時に復元する。
- 新規開始は候補セッションの名前を検証してから既存のワークスペースを置き換える。無効な名前で既存の研究ノートや地図を初期化しない。
- 読み込みでも同じ型の検証を通し、不正な名前が入った保存を拒否する。
- プレイヤーの名前が翻訳キーと一致しても、そのまま表示する。名前の Label だけ自動翻訳を無効にし、実際に描画する文字数で回帰検証する。

## 試験

追加した Rust の単体試験:

- `chemifacta-economy`: 名前の前後空白、1文字・20文字、Unicode、空・空白のみ・21文字、改行・制御文字の検証。デシリアライズからの不正入力も拒否する。
- `chemifacta-godot`: 既定の省略、名前のない旧保存、変更名の保存復元、既定に戻したときのバイト一致、不正名の読み込み拒否。名前以外の経済保存はバイト一致。

`game/tests/name1_smoke_test.gd` を `tools/test-godot.sh` に登録。実際のタイトル・帳簿で開始、戻る、全選択、Enter、変更、取消、無効入力の非更新、通知、保存復元、日更新を確認する。1280×720 と 1600×900 で画面内の配置と表示文字を検査。Godot の1行入力で作れない NUL は Rust 単体試験で検証する。

既存の開始操作を使う `sandbox_smoke_test.gd` と撮影スクリプト2件は、名前の確認を経て開始するよう更新。既存の撮影スクリプト2件自体の描画実行は未実施。今回の3画像は NAME1 用の試験から取得した。

個別検証:

- `cargo check -p chemifacta-godot`: 成功。
- `cargo test -p chemifacta-economy --lib institution_name::`: 2件成功。
- `cargo test -p chemifacta-godot --lib name1_default_omission_legacy_and_rename_round_trip`: 1件成功。
- `cargo test -p chemifacta-economy --test all perf1::`: 3件成功。既存の BAL2 参照データと旧 schema 2 のバイト一致を維持。
- 描画付き `name1_smoke_test.gd`: 1,362項目成功。下記の3枚を保存して目視確認。

全体検証:

- `tools/test-rust.sh`: 成功。単体・統合804件、文書5件、計809件成功、失敗0件。既存の fixture 作成用 `perf1::record_full_region_hashes` 1件は既定どおり無視。例の型確認も成功。
- `cargo clippy --workspace --all-targets -- -D warnings`: 成功。
- `cargo fmt --all -- --check`: 成功。
- `python3 tools/check-ui-text.py`: 成功。1,995キー、未登録の日本語リテラル0件。初回に検出された試験用の自由入力1箇所は、既定名から組み立てる形に修正して再確認した。
- `tools/test-godot.sh`: 成功。全36件の実行が成功し、失敗・スクリプトエラー0件。NAME1 は headless で1,359項目成功（描画付きの1,362項目は画像保存3件を含む）。

Rust・Clippy・書式の通しは1回。最後の GDScript の修正（試験データと名前の自動翻訳の抑止）では文言検査と NAME1 の描画付き試験を再確認し、通過済みの Rust 検証は繰り返していない。

## 画像

画像生成は不要。Godot の実画面を 1280×720、OpenGL compatibility / Mesa llvmpipe で撮影。文字の欠け、重なり、内部名・TODO の表示がないことを目視確認した。

![はじめからの名前入力](screenshots/name1-new-game.png)

![帳簿の名前の行](screenshots/name1-ledger.png)

![帳簿で名前を編集中](screenshots/name1-ledger-edit.png)

再撮影（他の保存と分離して実行する）:

```sh
godot_binary="$(tools/get-godot.sh)"
XDG_DATA_HOME=/dev/shm/chemifacta-name1-capture LIBGL_ALWAYS_SOFTWARE=1 \
  "$godot_binary" --path game --rendering-method gl_compatibility --audio-driver Dummy \
  --script res://tests/name1_smoke_test.gd -- "$PWD/docs/godot/screenshots"
```

## 残り・制約

- 指示された文言・デザインとの差異、追加で必要な文言はない。
- 初期の確認で 1024×720 では既存の共通バーと帳簿表の最小幅が画面を超えることを確認した。NAME1 の表示検証は既存画面の基準サイズ 1280×720 以上で行った。共通画面全体の狭幅対応はこの変更には含めない。
