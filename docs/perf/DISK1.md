# DISK1 — 開発中のディスク書き込みを減らす

2026-11-10。決定・執筆：コーディネーター（Claude）。

## 測定（変更前）
- 15 日間で SSD への書き込みが約 1.2 TB（`/proc/diskstats`、1 日あたり約 80 GB）。
- main の `target/` は 38 GB（テストの実行ファイル 180 個・14.3 GB、インクリメンタルのキャッシュ 17 GB）。Godot のブリッジのテストの実行ファイル 1 つが 241 MB。
- Worker の子のワークスペースは、それぞれ最初から全部をビルドする（1 つあたり 14〜20 GB）。
- 主な原因：開発ビルドのテストの実行ファイルに完全なデバッグ情報が入り、`cargo test --workspace` のたびに数十個を作り直していた。

## 対策
1. **開発ビルドのデバッグ情報を軽くする**（ルートの `Cargo.toml`）：`[profile.dev] debug = "line-tables-only"`（パニックとバックトレースのファイル名・行番号は残る）、依存クレートはデバッグ情報なし。
2. **Godot のテストの一時ファイルを RAM に置く**（`tools/test-godot.sh`）：ログとテストの保存データを `/dev/shm`（tmpfs）へ。なければ従来どおり `/tmp`。
3. **作業の進め方**（コーディネーターと Worker の規則。メモリ `disk-write-discipline` と各指示書に記載）：
   - 作業中は対象を絞ったテスト（`cargo test -p <クレート> --test all <元のファイル名>::`（DISK2 以降。下記）、`cargo check -p <クレート>`）。`tools/test-rust.sh`（DISK2。旧 `cargo test --workspace`）と `tools/test-godot.sh` は、仕上げの確認と main を取り込んだ後の確認に限る。
   - `cargo clean` をしない（全部の作り直しになる）。`--release` のビルドは性能の測定のときだけ。
   - 重い Worker を同時に動かすのは 2 つまで。
   - 子のワークスペースは、マージしたらすぐに消す（`target/` ごと消える）。
   - コーディネーターの Godot の全スイートは、段階の完了時と、GDScript・ブリッジに変更があるマージのときに回す。

## 結果（変更後、同じ main の全テストを空の状態からビルド）
| | 変更前 | 変更後 |
|---|---|---|
| `target/` の合計 | 38 GB（古いものを含む） | 5.1 GB |
| テストの実行ファイル | 180 個・14.3 GB | 74 個・2.12 GB |
| Godot のブリッジのテストの実行ファイル | 241 MB | 86 MB |
| インクリメンタルのキャッシュ | 17 GB | 1.8 GB |
| `core` を変えて全テストを作り直す | （約 3 倍と推定） | 48 秒・3.8 GB の書き込み |
| ブリッジだけを変えてそのテストを作り直す | — | 10 秒・0.17 GB の書き込み |

書き込み量は GNU time の `%O`（子プロセスを含むファイルシステムへの出力）で測った。

## DISK2：テストの実行ファイルをクレートごとに 1 つにまとめ、例の連結をやめる（2026-11-12）
### 変更
1. **統合テストをクレートごとに 1 つの実行ファイルにする**：各クレートの `tests/*.rs`（11 クレート・68 ファイル）を `tests/all/<元の名前>.rs` に移し、`tests/all/main.rs` に `mod <元の名前>;` を並べた（Cargo は `tests/*/main.rs` を 1 つのテストとして見つける）。テストの関数名・中身・属性（`#[ignore]` など）は変えていない。
   - フィクスチャ（`tests/fixtures/`）と共有の `tests/support/` は元の場所のまま。`include_str!`・`include_bytes!`・`#[path]` の相対の道だけを直した（`data/` は `../` が 1 つ増え、`fixtures/` は `../fixtures/`、`support/` は `../support/`）。`examples/` が `#[path = "../tests/support/..."]` で参照している道は変わらない。
   - planet は 6 つのテストが `mod support;` をそれぞれ宣言していたので、`tests/all/main.rs` で 1 回だけ宣言し、各ファイルは `use crate::support;` にした。
2. **絞り込み**：`cargo test -p <クレート> --test <元の名前>` の代わりに、**`cargo test -p <クレート> --test all <元の名前>::`**（モジュール名で前方一致。例：`cargo test -p chemifacta-core --test all brine_data::`、1 件だけなら `... --test all brine_data::<関数名> -- --exact`）。
3. **検証のコマンド**：`tools/test-rust.sh`＝`cargo test --workspace --lib --tests`（単体・統合）→ `cargo test --workspace --doc`（文書）→ `cargo check --workspace --examples`（例は型の確認だけで連結しない）を順に実行し、件数を表示する。これに `cargo clippy --workspace --all-targets -- -D warnings`（clippy は連結しない）と `cargo fmt --all -- --check` を足したものが、Rust の仕上げの確認。**`cargo test --workspace` はもう使わない**（例 29 個を連結して実行ファイルを作るため）。例を実際に動かすときだけ `cargo run -p <クレート> --example <名前>`。

### 測定
同じ作業ツリー・同じ方法（GNU time の `%O`、1 ブロック 512 バイトとして換算）。「core を変えた後」は `touch crates/chemifacta-core/src/lib.rs` のあとに全テストをやり直した値。時間にはテストの実行時間（約 260 秒）を含む。

| | 変更前（main）`cargo test --workspace` | 変更後 `tools/test-rust.sh` |
|---|---|---|
| 空の状態からの全ビルド＋全テスト | 581 秒・13,269,128 ブロック（約 6.8 GB） | （測っていない） |
| `core` を変えて全テストを作り直す | 569 秒・9,326,168 ブロック（**約 4.8 GB**） | 279 秒・3,571,424 ブロック（**約 1.8 GB**） |
| テストの実行ファイルの数 | 単体 12＋統合 69＋例 29 | 単体 12＋統合 11（例は連結しない） |
| `cargo clippy --workspace --all-targets -- -D warnings`（変更後・直前に全部が済んだ後） | — | 9 秒・739,184 ブロック（約 0.4 GB） |

書き込みは約 62％、時間は約 51％減った。DISK1 の表の「約 3.8 GB」とは測った時点の main が違うため単純に比べない（ここでは変更前も変更後も同じ main で測った）。

### テストの件数（一致）
| | 変更前 `cargo test --workspace` | 変更後 `tools/test-rust.sh` |
|---|---|---|
| 単体（lib） | 100 | 100 |
| 統合 | 630（＋`#[ignore]` 1） | 630（＋`#[ignore]` 1） |
| 文書 | 5 | 5 |
| 合計（成功） | **735**（失敗 0・無視 1） | **735**（失敗 0・無視 1） |

統合のクレート別（変更前のファイル数 → 変更後は 1 つ）：core 141（11 → 1）、economy 122（15 → 1）、planet 46（10 → 1）、process 61（6 → 1）、lab 57（6 → 1）、logistics 41（4 → 1）、research 39（6 → 1）、world 38（2 → 1）、environment 35＋無視 1（3 → 1）、challenge 26（2 → 1）、industry 24（3 → 1）。さらに、変更前後のテスト名（736 行、モジュール名の前置きを除く）と結果の一覧を突き合わせ、完全に一致することを確かめた。

### 注意
- 同じクレートのテストが 1 つのプロセスの中で動く（実行ファイルごとのプロセスではなくなる）。環境変数の変更や共有の状態に頼るテストを書かないこと（いまのテストにはない）。
- テストの名前に `<ファイル名>::` が付く（`cargo test` の出力・`--exact` の指定）。
- 古い実行ファイル（`target/debug/deps/` に残る、`tests/*.rs` 時代のもの）は 1 度 `cargo clean -p <クレート>` で消せるが、全部の作り直しになるので急がない。

## 次の候補（未実施）
- 依存クレートのビルドを子のワークスペースどうしで共有する（sccache）。新しい子のワークスペースの最初のビルドが軽くなる。
- 統合テストの中の重いもの（economy 約 89 秒、planet 約 73 秒）の実行時間の短縮（書き込みではなく待ち時間）。
