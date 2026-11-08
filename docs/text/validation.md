# 文言カタログ T1：実装・検証メモ

開発者向けの資料です。画面の文言一覧は [catalog-review.md](catalog-review.md)（`python3 tools/update-text-review.py` で生成）を見てください。

## 1. 構成

| 項目 | 内容 |
|---|---|
| 正本 | `game/text/ja.csv`（Godot 翻訳 CSV、`keys,ja`）。1479 キー＝GDScript 1162、`saved_text.*` 16、Rust（`RUST_*`）301 |
| Godot への読み込み | `game/project.godot` の `internationalization/locale/translations` に `res://text/ja.ja.translation`、`locale/fallback="ja"`。日本語以外の OS でも日本語で表示される |
| GDScript | 通常は `tr(key)`。static 関数・共有の表（定数だったもの）は `TranslationServer.translate(key)` を getter（`static var X: T: get:`）で呼ぶ。ロケールを変えると表も追従する（`game/tests/text_catalog_test.gd` で確認） |
| Rust | `crates/chemifacta-godot/src/translation.rs`。下の 2 章 |
| 保存データの自動生成文 | `game/scripts/saved_text.gd`。下の 3 章 |
| 検査 | `python3 tools/check-ui-text.py`（`tools/test-godot.sh` が最初に実行する）。下の 6 章 |
| 資料 | `catalog-review.md`（全キーの一覧、生成物）、`inline-exceptions.json`（直書きの例外と理由）、`rust-catalog.json`（`RUST_*` キーの参照箇所と差し込み、現状から生成）、`upstream-pending.json`（他クレートの文言のキー案、8 章）、`screenshots/`（9 章） |

CSV の書き方の注意：Godot は `unescape_translations=true` で読み込む（`\n` などを解釈する）。改行は `\n` と書かず、引用符で囲んだ実際の改行で書く。`text_catalog_test.gd` が「CSV の生の値＝Godot が返す値」を全キーで確かめるので、`\` を書くと失敗する。

## 2. Rust の文言（`RUST_*`）

方式（コーディネーター承認：前担当の方式を完成させる）：

- `translation.rs` が `include_str!("../../../game/text/ja.csv")` で CSV をビルド時に埋め込み、`RUST_` で始まるキーだけを読み込む（初回のみ、`OnceLock`）。CSV を書き換えると cargo が再ビルドする。
- `source(key) -> &'static str`：文言。`format_source(key, &[("{…}", 値), …]) -> String`：`format!` 形式の差し込みを埋めた文言。`{}` `{:.2}` は位置引数として順番に、`{name}` は同じ名前の引数で埋まる（`format!` と同じ規則）。`{{` `}}` は文字の波かっこ。値はコード側で整形済み（桁数 `:.2` はコードが決める。カタログで変えても効かない）。
- `lead(key)`：最初の差し込みより前の固定部分。Rust がメッセージを先頭で見分けるときに使う（4 章）。
- **未登録のキーはキー名をそのまま返す**。空白にならず画面とテストで気づける。`translation.rs` のテストが「Rust が参照する `RUST_*` キー＝カタログの `RUST_*` キー」を両方向で確かめる。
- Godot の `c_unescape` と同じエスケープ解釈を Rust 側でも行う（現在 `RUST_*` に `\` を含む文言はない）。

**将来の多言語化**：`translation.rs` は `ja` 列だけを読み、ロケールを知らない。別の言語を出すには Rust にロケールを渡す口が要る（例：GDScript が `TranslationServer.get_locale()` を Rust に渡し、Rust が CSV の該当列を選ぶ。または Rust がキーと変数を返して GDScript で `tr()` する方式に切り替える）。今は日本語のみなので実装していない。

Rust に日本語を残した箇所（すべて `docs/text/inline-exceptions.json` に理由付きで記録）：

| 場所 | 内容 | 理由 |
|---|---|---|
| `translation.rs` `mod saved`（6） | 「アンモニアの回収」「滴定する」「小型の試験塔」「建設」「輸送」、工程記録の注記 | 保存データに書き込む原文（3 章） |
| `economy_session.rs` `factory_settings` | 「硫酸塩法」「アンモニア法」 | 製法指定の別名の照合。上流 `FactoryMethod::label()` の値・旧データの値と比べる（表示ではない） |
| 各 `#[cfg(test)]` | テストの入力・漏洩検出用トークン・上流クレートの文言の確認 | テスト。画面には出ない |

## 3. 保存データに書き込まれる自動生成の文

研究ノートの記録（目的・手法・メモ）、手順名、帳簿の摘要は保存データに入る。手法は `chemifacta-research` の判定（`evidence.rs` の「同じ手法か」）にも使われる。カタログの書き換えで保存値が変わると、旧セーブと新しい記録で手法が別物扱いになり、研究の判定が変わってしまう。

そこで（前担当の方針「保存データの原文は維持し、表示側だけ翻訳する」を実装）：

- 保存値は常に**原文の固定値**。GDScript は `saved_text.gd` の定数（`SavedText.CHALLENGE_INSPECTION_METHOD` 等、番号付きは `challenge_inspection_purpose(n)` 等）、Rust は `translation::saved::*`。T1 以前の保存値と完全に同じ。
- 画面は `SavedText.display(値)`（メモは行ごとの `display_lines`）で、原文に対応する `saved_text.*` のカタログ文言を出す。**生成専用のマーカー＝生成器が書く固定の原文そのもの**（完全一致、または「依頼主の品質検査 #<整数>」「塩精製 / <規模> 運転比較」などの決まった形）。それ以外（プレイヤーの入力）はそのまま表示する。
- 表示箇所：研究ノートの記録一覧・ツールチップ・詳細・グラフの凡例・手順の絞り込み、記録フォームの手順選択・派生手順名の初期値、帳簿の摘要。
- `check-ui-text.py` が「Rust の `mod saved` の原文がすべて `saved_text.gd` に対応付けられているか」を確かめる。`text_catalog_test.gd` が「書き換えたカタログ文言が旧い原文の表示に届く／プレイヤーの文はそのまま」を確かめる。
- 上流の `chemifacta-economy` も帳簿の摘要に「輸送」を書く。同じ原文なので同じ表示になる。

## 4. Rust・GDScript の原文照合の扱い

| 場所 | 照合の内容 | 扱い |
|---|---|---|
| `economy_session.rs` `regional_error` | 上流 `RegionalError` | T2b：種類（`UnsupportedAbsorberWater` など）でカタログの文を選ぶ。上流の表示文は使わない |
| `economy_session.rs` `response`（プレイヤーが対処できるエラーか） | 完全一致の一覧は `source(key)` 同士で比べる。生成文の先頭一致は `lead(key)` | 比べる側・比べられる側とも同じカタログ文言なので、書き換えても一致する。前担当が作った先頭部分の重複キー（`*_PREFIX` 3 件）は廃止し、本体の文言から導く |
| `economy_session.rs` `factory_settings` | 製法名の別名 | 原文のまま（2 章） |
| `region_map.gd` `region_world.gd` `regional_inventory.gd` | 工場の製法・運転状態 | T2b でコード化：Rust（`regional_view.rs`）が `method_code`（`sulfate`/`ammonia`）と `status`（`running`/`waiting`/`stopped`）を返し、GDScript はコードで照合してカタログを引く。日本語の照合は廃止 |
| `recovery_panel.gd` `_number` | `{倍率}` 等の差し込み名 | 表示しない識別子なので原文のまま（前担当がカタログ化していた 7 キーを廃止） |
| `notebook_workspace.gd` `failure` | 既知のエラー文の一覧 | 比べる両側ともカタログ文言なので `tr()` のまま |
| Rust の単体テスト | 画面文言の確認 | `source` / `lead` / `segments` / `format_source` 経由で同じ文言を確認する（例：資金不足のエラーは桁区切りと順番まで確認） |

## 5. 翻訳対象外（プレイヤーの自由入力・データ）

カタログに入れず、入力のまま保存・表示する：

- 研究ノートの記録：目的（purpose）・手法（method）・分取（aliquot）・メモ（notes）（`notebook_bench.gd` の記録フォーム）。ただし自動生成の原文だけは 3 章の方法で表示を翻訳する。
- 手順（テンプレート）の名前、派生させた手順の名前。
- 未知試料のラベル（`UnknownSample.label`）。
- 主張（claim）の文（statement）、証拠の根拠（rationale）、アンモニア回収パネルで入力する主張。
- Rust が選択肢の名前に差し込む主張の文（`RUST_RECOVERY_CONDITIONS_NOTEBOOK` の `{}`）。
- テストの入力（`game/tests/notebook_fixture.gd` ほか）。

## 6. 検査スクリプト

`python3 tools/check-ui-text.py`（依存なし。`tools/test-godot.sh` の最初に実行）。失敗する条件：

1. `game/**/*.gd`・`game/**/*.tscn`・`crates/chemifacta-godot/**/*.rs` の文字列リテラルに日本語があり、カタログ化も例外登録もされていない（コメントは対象外。Rust の文字リテラル `'"'` で字句解析がずれる不具合を直した）。
2. 例外 `docs/text/inline-exceptions.json`（ファイル・文字列の完全一致、理由必須）が古い。
3. ソースが使うキーがカタログにない／カタログのキーをどこも使っていない。
4. Rust の `format_source` の差し込み `{…}` の並びとカタログ文言の並びが違う（文言の書き換えで差し込みを落とすと検出）。
5. Rust の保存用原文に `saved_text.gd` の対応がない。

現在：**1479 キー、未登録の日本語 0 件、例外 95 件**（内訳：テストの入力 41、保存データの原文と対応表 23（GDScript 17・Rust 6）、漏洩検出用トークン 7、差し込み名 7、translation.rs のテストの期待値 5、上流クレートの文言を確かめるテスト 4、上流の値との照合 3、製法名の別名 2、キャプチャ資料の注記 1、保存原文を確かめるテスト 1、開発ログ 1）。

## 7. T1 で行った確認

- **Rust の置き換えが原文どおりか**：`source(key)` / `format_source(key)` の全 370 か所について、カタログ文言が HEAD の同じファイルの文字列リテラルに存在し、差し込みの並びが呼び出しの引数と一致することを機械照合した（不一致 0）。
- **GDScript・tscn の置き換えが原文どおりか**：変更した全 713 か所（差分の塊）について、`tr(key)` 等をカタログ文言で置き換えると HEAD の行と文字列が一致することを機械照合した（定数→getter の構造変更を含む。`%` で組み立てるテスト 4 件は個別に評価して一致）。
- 画面の比較：`docs/text/screenshots/before/` と `after/` を画素単位で比較（結果は 9 章）。
- テスト：`cargo build --workspace`、`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --check`、`tools/test-godot.sh` 全スイート（UI TEXT、T1 TEXT、M2-G、M5、M5.2、M6-UI、M8 DATA/VIEW、M9 PROCESS/VIEW、M9.1 SHUTDOWN 5 種、M10G、M12UI、S SANDBOX、M14、SX1、R1、R2）がすべて成功。

## 8. 対象外：他クレート・データに残る日本語（次の作業用）

画面に届くが、今回は読み取り専用のため移していない。`docs/text/upstream-pending.json` に、前担当が付けたキー案 82 件（文言・ファイル・行）を残した（未使用のキーは書き換えても画面に効かないため CSV からは外した）。

| クレート | 本体 | テスト | 代表例（ファイル:行） |
|---|---:|---:|---|
| chemifacta-economy | 63 | 53 | `crates/chemifacta-economy/src/lib.rs:98`（帳簿の区分名「販売」等）、`src/regional.rs:39`（調達先のエラー）、`src/market.rs`（発注の依頼文）、`src/loan.rs`（借入の名前）、`src/config.rs:184`（暫定設定の注記） |
| chemifacta-research | 8 | 38 | `crates/chemifacta-research/src/ammonia_recovery.rs:371`（証拠の根拠文）、`:432`（等価段の高さ） |
| chemifacta-challenge | 12 | 19 | `crates/chemifacta-challenge/src/lib.rs:134`（提出量不足）、`src/notebook.rs:26`、`src/quality.rs`（品質所見）、`src/assay.rs:75` |
| chemifacta-industry | 10 | 0 | `crates/chemifacta-industry/src/public.rs:69`（候補点がないエラー）、`src/research.rs`（研究条件の要約） |
| chemifacta-lab | 1 | 1 | `crates/chemifacta-lab/src/samples.rs:95`（「未知試料 A」） |
| chemifacta-core | 1 | 0 | `crates/chemifacta-core/src/high_temperature.rs:517`（推算の注記） |

データファイル：`data/economy/orders.toml`（10 行。依頼主・依頼文）、`data/challenges/salt_lake.toml`（6 行。課題の題・依頼文）、`data/economy/config.toml`（1 行）。`data/*.md` は資料で画面には出ない。

ほかに、アダプタには英語の内部エラー文が約 24 件ある（例：`recovery_session.rs:454` "invalid prediction interval"）。通常の操作では出ないが、出た場合は画面に英語で表示される。日本語の文言ではないので今回は対象外。

## 9. 画面の比較（before / after）

`docs/text/screenshots/before/` は前担当が変更前に撮った代表画面。`after/` は T1b 完了時点で同じ手順（`game/tests/capture.gd`、`capture_sandbox.gd`、`game/scripts/location_capture.gd` を出力先 `docs/text/screenshots/after` で実行）で撮り直した。比較結果は下記。

| 画像 | 結果 |
|---|---|
| `s-title` `s-bar` `s-ledger` `s-orders-offered` `s-orders-accepted` `s-inspection` `m12ui-before` `m12ui-after`（8 枚） | before とバイト単位で同一 |
| `formula-lab` `sulfate` `error` `undefined`（化学式ラボ 4 枚） | 文言・配置は同一。左下の凡例「— 未定義 / △ 区間原子量の簡略値」の 1 行（x 24〜207、y 533〜545）だけ、先頭の「—」の字形幅が約 1〜2 px 違い、後ろの文字がずれる。拡大比較：`docs/text/screenshots/formula-lab-legend-before-after.png`（上が before、下が after） |

原因：日本語カタログを読み込んだため、Godot が文字の整形に使う言語（`TranslationServer.get_tool_locale()`）が `en` から `ja` に変わった。T1 以前は翻訳が 1 つも読み込まれておらず、OS の言語に関係なく `en`（既定の fallback）で整形していた。現在は日本語以外の OS でも `ja` の fallback で日本語を表示するため、整形も `ja` になる。日本語の文を日本語として整形するのが本来の形で、影響は「—」などの約物の字形に限られる（他の 8 枚は同一）。

旧来の整形に戻すには、起動時に空の `en` 翻訳を登録し、ロケールを `en` に固定する必要がある（日本語 OS でも英語整形になる。多言語化とも相いれない）。T1b ではこの変更をしていない。採否はデザイン判断としてコーディネーターに委ねる。

参考：`game/scripts/location_capture.gd` は画像 2 枚を保存したあと、評価 JSON の作成（33 行目 `view.result.before.best.duplicate`）で `before.best` が空のため停止する。画像は before と同一で、このスクリプトと立地の比較の処理は T1 で文言以外を変えていない（7 章の照合）ため、T1 以前からの挙動とみられる（HEAD での再現は未確認）。

## 10. キー名

前担当のキーは `<スクリプト>.<関数>.<用途>_<番号>` の形で、末尾が番号や汎用名（`text`・`label`・`button` 等）だけで用途が分からないもの（`research_notebook.operation_text.text_15`、`contactor_picker.labels.labels_2` など）が 834 件ある（`catalog-review.md` の冒頭に件数を表示）。意味のある名前への改名は、全件を読んで名前を決める手作業になり、テスト・ソースの参照もすべて書き換えるため、今回は見送った。レビュー一覧の「画面と場所」「表示される状況」で用途を判別できる。新しく作ったキー（`saved_text.*`、`lab_bench.render_library.instrument_item`、`legacy_challenge.render_report.finding_item`、`RUST_INDUSTRY_LIST_SEPARATOR`）は用途の分かる名前にした。
