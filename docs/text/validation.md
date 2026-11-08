# 文言カタログ T1：実装・検証メモ

開発者向けの資料です。画面の文言一覧は [catalog-review.md](catalog-review.md)（`python3 tools/update-text-review.py` で生成）を見てください。

## 1. 構成

| 項目 | 内容 |
|---|---|
| 正本 | `game/text/ja.csv`（Godot 翻訳 CSV、`keys,ja`）。1582 キー＝GDScript 1207、`saved_text.*` 61、Rust（`RUST_*`）314（T3 時点） |
| Godot への読み込み | `game/project.godot` の `internationalization/locale/translations` に `res://text/ja.ja.translation`、`locale/fallback="ja"`。日本語以外の OS でも日本語で表示される |
| GDScript | 通常は `tr(key)`。static 関数・共有の表（定数だったもの）は `TranslationServer.translate(key)` を getter（`static var X: T: get:`）で呼ぶ。ロケールを変えると表も追従する（`game/tests/text_catalog_test.gd` で確認） |
| Rust | `crates/chemifacta-godot/src/translation.rs`。下の 2 章 |
| 保存データの自動生成文 | `game/scripts/saved_text.gd`。下の 3 章 |
| 検査 | `python3 tools/check-ui-text.py`（`tools/test-godot.sh` が最初に実行する）。下の 6 章 |
| 資料 | `catalog-review.md`（全キーの一覧、生成物）、`inline-exceptions.json`（直書きの例外と理由）、`rust-catalog.json`（`RUST_*` キーの参照箇所と差し込み、T3 で現状から再生成）、`screenshots/`（9 章、T3 は `screenshots/t3/`）。テストの文言確認には `game/tests/text_check.gd`（11 章） |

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

**上流クレートの原文（T3）**：上流クレートは画面の文を持たない（コードを返す）。例外は保存データに入る文で、各クレートの `src/saved.rs` に固定の原文として置く（`chemifacta-challenge`：依頼主の検査の記録・商人の所見、`chemifacta-economy`：帳簿の摘要・生成した発注、`chemifacta-research`：証拠の根拠・予測の文）。経済の保存は読み込み時にコマンドを再生して状態と照合し、研究課題の保存は課題の定義の指紋を照合するため、原文は T3 以前と 1 バイトも変えていない（`crates/chemifacta-challenge/tests/challenge.rs` で旧来の `format!` の結果と完全一致を確認）。差し込みのある原文は `{name}` のテンプレートにし、`chemifacta_core::saved_text::fill` で埋める。

`saved_text.gd` の表示：
- `display()`：完全一致（`EXACT`）・番号付き（`AFFIXED`）に加えて `TEMPLATES`（テンプレートの固定部分が一致したら、差し込みの値を取り出してカタログの文に入れ直す）。検査の記録は質量分率を % に直し（`{:.1}` 相当）、判定・理由・所見もそれぞれのキーで表示する。値が変換できない文（形の似たプレイヤーの文）はそのまま。
- `ledger()`：帳簿の摘要。材料名・借入の名前・製法名・「調査」「人件費」「処分」は帳簿だけの対応表（`LEDGER_EXACT`。研究ノートでプレイヤーが「炭酸ガス」と書いても変えない）。発注の報酬の摘要（＝発注の題）も `order()` で表示する。
- `order()`：発注の依頼主・題・依頼文。生成した発注（依頼主が既知の 3 組合のとき）だけカタログの文にし、`data/economy/orders.toml` の発注はデータのまま。
- `data/challenges/salt_lake.toml` の `provisional_note` は研究課題の定義の一部（保存の指紋に入る）なので書き換えず、`EXACT` で表示文 `saved_text.challenge.provisional_note` に対応付ける。`check-ui-text.py` が「データの値＝対応表の原文」を確かめる。

## 4. Rust・GDScript の原文照合の扱い

| 場所 | 照合の内容 | 扱い |
|---|---|---|
| `economy_session.rs` `regional_error` | 上流 `RegionalError` | T2b：種類（`UnsupportedAbsorberWater` など）でカタログの文を選ぶ。上流の表示文は使わない |
| `economy_session.rs` `response`（プレイヤーが対処できるエラーか） | 完全一致の一覧は `source(key)` 同士で比べる。生成文の先頭一致は `lead(key)` | 比べる側・比べられる側とも同じカタログ文言なので、書き換えても一致する。前担当が作った先頭部分の重複キー（`*_PREFIX` 3 件）は廃止し、本体の文言から導く |
| `economy_session.rs` `factory_settings` | 製法名の別名 | 原文のまま（2 章） |
| `region_map.gd` `region_world.gd` `regional_inventory.gd` | 工場の製法・運転状態 | T2b でコード化：Rust（`regional_view.rs`）が `method_code`（`sulfate`/`ammonia`）と `status`（`running`/`waiting`/`stopped`）を返し、GDScript はコードで照合してカタログを引く。日本語の照合は廃止 |
| `recovery_panel.gd` `_number` | `{倍率}` 等の差し込み名 | 表示しない識別子なので原文のまま（前担当がカタログ化していた 7 キーを廃止） |
| `notebook_workspace.gd` `failure` | 既知のエラー文の一覧 | 比べる両側ともカタログ文言なので `tr()` のまま |
| `challenge_session.rs` `failure_messages` | 上流 `FailureReason`（T3） | 理由のコードと報告の数値から `RUST_CHALLENGE_FAILURE_MASS`／`_PURITY` を組み立てる（質量分率は %）。上流は文を持たない |
| `economy_session.rs` `repayment_message` | 上流 `LoanRepaymentReport`（T3） | `required`／`available` から `RUST_ECONOMY_LOAN_INSUFFICIENT_FUNDS` |
| `economy_session.rs` `regional_error` `MissingSource` | 上流 `RegionalError::MissingSource(Material)`（T3） | 材料のコードから `regional_view::material_label`（`RUST_REGIONAL_MATERIAL_*`）で名前を引く |
| `regional_view.rs` の `material`・`component`・`missing_materials`・`method` | 上流の材料・製法（T3） | `material_label`／`method_name` がカタログを引く。上流の `material_label()`／`FactoryMethod::label()` は廃止（帳簿の原文は `chemifacta_economy::saved`） |
| `ledger.gd` の借入の名前 | 上流 `LoanQuote`／`LoanView` の `kind`（T3） | `ledger.loan_names.<kind>`。上流のビューから `name` を外した |
| Rust の単体テスト | 画面文言の確認 | `source` / `lead` / `segments` / `format_source` 経由で同じ文言を確認する（例：資金不足のエラーは桁区切りと順番まで確認） |

## 5. 翻訳対象外（プレイヤーの自由入力・データ）

カタログに入れず、入力のまま保存・表示する：

- 研究ノートの記録：目的（purpose）・手法（method）・分取（aliquot）・メモ（notes）（`notebook_bench.gd` の記録フォーム）。ただし自動生成の原文だけは 3 章の方法で表示を翻訳する。
- 手順（テンプレート）の名前、派生させた手順の名前。
- 未知試料のラベル（`UnknownSample.label`。T3 から上流はコード `sample-a` を返し、画面は `RUST_LAB_SAMPLE_UNKNOWN_A` を使う）。
- 主張（claim）の文（statement）、証拠の根拠（rationale）、予測の文、アンモニア回収パネルで入力する主張。ただし研究が自動で書く根拠・予測の原文（`chemifacta-research` の `saved.rs`）は 3 章の方法で表示する（予測の文は研究ノートの主張の詳細に出る。根拠は現在どの画面にも出ない）。
- Rust が選択肢の名前に差し込む主張の文（`RUST_RECOVERY_CONDITIONS_NOTEBOOK` の `{}`）。
- テストの入力（`game/tests/notebook_fixture.gd` ほか）。

## 6. 検査スクリプト

`python3 tools/check-ui-text.py`（依存なし。`tools/test-godot.sh` の最初に実行）。失敗する条件：

1. `game/**/*.gd`・`game/**/*.tscn`・`crates/chemifacta-godot/**/*.rs` の文字列リテラルに日本語があり、カタログ化も例外登録もされていない（コメントは対象外。Rust の文字リテラル `'"'` で字句解析がずれる不具合を直した）。
2. 例外 `docs/text/inline-exceptions.json`（ファイル・文字列の完全一致、理由必須）が古い。
3. ソースが使うキーがカタログにない／カタログのキーをどこも使っていない。
4. Rust の `format_source` の差し込み `{…}` の並びとカタログ文言の並びが違う（文言の書き換えで差し込みを落とすと検出）。
5. Rust の保存用原文に `saved_text.gd` の対応がない。
6. （T3）上流クレート（`chemifacta-godot` 以外の全クレート）の `src/` の、`#[cfg(test)]` のモジュールの外にある日本語の文字列リテラル。許すのは `src/saved.rs` の保存原文だけで、`saved_text.gd` に同じ文字列の対応があるか、例外に理由付きで載っていること。
7. （T3）`data/challenges/salt_lake.toml` の `provisional_note` が `saved_text.gd` の対応表の原文と違う。

現在：**1582 キー、未登録の日本語 0 件、例外 152 件**（内訳：保存データの原文と対応表（`saved_text.gd`）64、テストの入力 41、保存原文の表示を確かめるテストの入力 17、漏洩検出用トークン 7、差し込み名 7、Rust の保存用原文（`translation.rs`）6、translation.rs のテストの期待値 3、上流の保存原文で画面に出ないもの 3、製法名の別名 2、キャプチャ資料の注記 1、開発ログ 1）。上流クレートの保存原文で画面に出るものは、すべて `saved_text.gd` の対応で検査される（例外不要）。

## 7. T1 で行った確認

- **Rust の置き換えが原文どおりか**：`source(key)` / `format_source(key)` の全 370 か所について、カタログ文言が HEAD の同じファイルの文字列リテラルに存在し、差し込みの並びが呼び出しの引数と一致することを機械照合した（不一致 0）。
- **GDScript・tscn の置き換えが原文どおりか**：変更した全 713 か所（差分の塊）について、`tr(key)` 等をカタログ文言で置き換えると HEAD の行と文字列が一致することを機械照合した（定数→getter の構造変更を含む。`%` で組み立てるテスト 4 件は個別に評価して一致）。
- 画面の比較：`docs/text/screenshots/before/` と `after/` を画素単位で比較（結果は 9 章）。
- テスト：`cargo build --workspace`、`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --check`、`tools/test-godot.sh` 全スイート（UI TEXT、T1 TEXT、M2-G、M5、M5.2、M6-UI、M8 DATA/VIEW、M9 PROCESS/VIEW、M9.1 SHUTDOWN 5 種、M10G、M12UI、S SANDBOX、M14、SX1、R1、R2）がすべて成功。

## 8. 他クレート・データの日本語（T3 で対応、2026-11-09）

T1 で読み取り専用として残した 95 件（`upstream-pending.json` のキー案 82 件と、その後に増えたもの）は、T3 ですべてコード化した。`upstream-pending.json` は不要になったため削除した。上流クレートの `src/` に残る日本語は保存原文（`saved.rs`）だけで、`check-ui-text.py` が検査する（6 章の 6）。

| クレート | 件数 | 扱い |
|---|---:|---|
| chemifacta-challenge | 12 | 不合格の説明 2 → 上流はコード（`FailureReason`）だけ返し、アダプタが `RUST_CHALLENGE_FAILURE_*` で組み立てる（`failure_messages()` を廃止）。検査の記録の文 9（記録の行・判定・理由・所見の行・所見 3）→ `saved.rs` の原文（表示は `saved_text.challenge.*`）。分析項目の名前 1（「不溶・その他残分」）→ どこにも表示されていなかったため `ClientAnalyte::label()` を廃止 |
| chemifacta-economy | 63 | 帳簿の区分名 13・発注の状態 5・工場の状態 3・返済の滞り 1・未払い 1 → 画面はすでにコードからカタログを引いていたため、上流の `label()` とビューの文の欄（`loan_status_message`、`LoanView.message`）を廃止。返済の資金不足 1 → `RUST_ECONOMY_LOAN_INSUFFICIENT_FUNDS`（`LoanRepaymentReport.message` を廃止）。エラー 2 → 英語の診断とコード（`MissingSource(Material)`、`UnsupportedAbsorberWater`）。帳簿の摘要（借入の名前 4・製法 2・材料 13・調査・人件費・輸送・処分）と生成した発注（依頼主 3・題 2・依頼文 2・条件 2）、発注の検査の注記 1 → `saved.rs` の原文。依頼文の差し込み名（`{依頼主}` など 4）→ `{client}` などに変更（保存される文は同じ） |
| chemifacta-industry | 10 | 公開地図の内部エラー 7 → 英語の診断（画面は共通文「データに問題が見つかりました…」）。研究前後の要約 3（`LocationChange.explanation`）→ どの画面にも出ていなかった（立地の比較の画面は `industry_session.rs` が `RUST_INDUSTRY_COMPARISON_SUMMARY` などで組み立てる）ため、欄ごと廃止。例のプログラム（`examples/`）の出力は英語に |
| chemifacta-research | 8 | 証拠の根拠 5・予測の文 3 → `saved.rs` の原文（表示は `saved_text.recovery.*`） |
| chemifacta-lab | 1 | 「未知試料 A」→ コード `sample-a`（画面は前から `RUST_LAB_SAMPLE_UNKNOWN_A`「試料 A」を使う） |
| chemifacta-core | 1 | 推算の注記の「（推算・Cp一定近似）」を外し英語の診断のみに（画面には出ない。施設の収支の画面は英語の注意をログへ出す） |

データファイル：`data/economy/orders.toml` はデータが正本（変更なし）。`data/challenges/salt_lake.toml` は変更なし（3 章：`provisional_note` は表示側で書き直し。`convention_note` と品質所見の `note` は画面に出ない）。`data/economy/config.toml` の `provisional_note` は画面に出ず、変えると BAL2 の参照状態（`crates/chemifacta-economy/tests/fixtures/perf1/`、保存データのバイト比較）の作り直しが必要になるため変えていない。

アダプタの英語の内部エラー文（約 24 件、T1 の記録）は対象外のまま。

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

## 11. T3：上流クレート・データの文言のカタログ化（2026-11-09）

### 11.1 新しいキー（65 件）
| キー | 文言 |
|---|---|
| `RUST_CHALLENGE_FAILURE_MASS` | 量が足りません。依頼主の測定では {} kg（誤差 ±{} kg）、必要なのは {} kg 以上です。 |
| `RUST_CHALLENGE_FAILURE_PURITY` | {} の純度が足りません。依頼主の測定では {:.1}%（誤差 ±{:.1}%）、必要なのは {:.1}% 以上です。 |
| `RUST_ECONOMY_LOAN_INSUFFICIENT_FUNDS` | 返済に必要な資金が足りません（必要 {} 銀 ／ 現在 {} 銀）。 |
| `RUST_REGIONAL_MATERIAL_*`（10） | 鹹水・石灰石・炭・硫酸・硫黄・アンモニア・二酸化炭素・残渣・廃液・回収した塩酸 |
| `ledger.loan_names.small` `.medium` `.large` `.long` | 小口／中口／大口／長期借入 |
| `facility.show_balances.unit_name` `.unit_closes` `.unit_open` | %s %d ／ 一致 ／ 不一致 |
| `saved_text.challenge.inspection_summary` | 依頼主の検査 #{attempt}：提出した質量 {mass} kg（はかりの分解能 {mass_resolution} kg、標準不確かさ {mass_uncertainty} kg、最大誤差 ±{mass_error} kg）。{component} の割合 {fraction}%（乾燥物基準。分解能 {fraction_resolution}%、標準不確かさ {fraction_uncertainty}%、最大誤差 ±{fraction_error}%）。判定：{result}。{reasons} |
| `saved_text.challenge.inspection_reasons` | 理由：{reasons}。（理由があるときだけ付ける） |
| `saved_text.challenge.result_pass` `.result_fail` `.reason_mass` `.reason_purity` `.reason_separator` | 合格／不合格／量が不足／{component} の純度が不足／、 |
| `saved_text.challenge.quality_line` `.finding_bitter` `.finding_hygroscopic` `.finding_cloudy` | 商人の所見：{finding}。／苦みがある／湿気を吸って固まりやすい／水に溶かすと濁る |
| `saved_text.challenge.provisional_note` | 純度の基準・提出量・検査の精度・報酬は、ゲームのために設定した値です。依頼主は、乾燥した提出物について、食塩の純度の推定・量・合否と、商人としての所見を返します。食品としての安全性を保証する基準ではありません。 |
| `saved_text.recovery.rationale_*`（5）`.prediction_recovery` `.prediction_hetp` `.prediction_efficiency` | 原文と同じ文（変更なしの指示） |
| `saved_text.ledger.*`（18） | 調査・人件費・処分・硫酸塩法・アンモニア法・材料名 13（「炭酸ガス」は「二酸化炭素」に。ほかは原文と同じ） |
| `saved_text.order.client_*`（3）`.salt_title` `.soda_title` `.salt_request` `.soda_request` | 依頼主は原文と同じ。題は「{client}向けの塩」「{client}向けのソーダ灰」。依頼文は原文と同じ |

検査の記録の質量は、保存された値（Rust の最短表記。0.000015000000000000002 のような端数を含む）を有効数字 6 桁までにして表示する（`saved_text.gd` の `number`）。質量分率は 100 倍して小数 1 桁の %。

### 11.2 テスト
- 文言の位置指定（`substr`）で一部を確かめていたテスト 37 か所（`challenge`・`lab`・`notebook`・`r1`・`r2`・`m14`・`sx1`・`process_view`・`facility_view`）を、`game/tests/text_check.gd` 経由に直した。`T.has_all(text, key)` はカタログの文を差し込みで区切った固定部分がすべて画面にあるかを確かめる（文を書き換えても意味が保たれる）。否定の確認は最も長い固定部分（`T.phrase(key)`）が無いことを確かめる。
- `text_catalog_test.gd` に上流の原文の表示（検査の記録・所見・予測・帳簿・生成した発注・研究課題の注記、形の似た文がそのままであること、書き換えたカタログが旧い原文に届くこと）を追加した。
- Rust：上流の表示文を確かめていたテストは、コード（`FailureReason`、借入の `kind`、帳簿の原文）で確かめる形にした。検査の記録の原文が T3 以前の `format!` と完全に一致することを `challenge.rs` で確かめる。

### 11.3 保存互換の確認
1. `cargo test -p chemifacta-economy --test perf1`：BAL2 の参照保存データ（T3 以前に作った地域・工場・経済のバイト列）を読み込み（経済は全コマンドの再生で照合）、新しいコードで同じ操作をした結果とバイト単位で一致することを確かめる。帳簿の摘要（材料名・輸送・処分・借入の名前）を含む。成功。
2. 変更前のコミット（HEAD 8c0fa62）の作業ツリーで、経済の保存データ（借入・調査・人件費・20 日分の返済、生成された発注「交易都市のガラス工房組合向けのソーダ灰」、不合格の依頼主検査、受注）を作り、新しいコードで読み込んだ。再生による照合に通り、保存し直したバイト列は元と完全に一致した（使い捨ての例のプログラムで確認し、リポジトリには残していない）。
3. 研究課題の保存は課題の定義の指紋を照合する。`data/challenges/salt_lake.toml` は変えていない。検査の記録の原文は 11.2 のとおり完全一致。

### 11.4 画面の確認
`tools/capture-t3.sh`（`game/tests/capture_t3.gd`）で 1280×720 を撮り、`docs/text/screenshots/t3/` に保存した（研究課題の検査結果、研究ノートの検査の記録、施設の収支表、立地の比較の研究前後の要約、帳簿、発注）。表示中の文字はすべて `t3-text.json` に書き出し、内部名（`u1` などの設備 ID、`OK`、`snake_case`、埋まっていない `{…}`、`TODO`）と、単位・化学式以外の英字を機械的に探した。内部名は 0 件。英字は「Esc」「Del」（キーの名前）、`e`（指数表記 2.172e-14）、研究ノートの分取の欄の `unknown-a`（容器の ID。研究課題の画面が記録に書く値で、T3 の範囲外）だけだった。
