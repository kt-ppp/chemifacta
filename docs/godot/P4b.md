# P4b — パネルを開いている間の見出しのボタン／立地の比較の説明文の回収率

2026-11-12。コーディネーターの決定 1・2 と、その後の確定文言（2 の「回収率の文」）を反映した。`TODO(仮)` の文言はない。
カタログ（`game/text/ja.csv`）の変更：確定文言の 4 キーを追加、`RUST_INDUSTRY_COMPARISON_SUMMARY` から最初の文（回収率）を削除、`location_study.render_branches.text` の差し込みを `%.1f%%` から `%s` に（文は同じ）。
BAL6 の範囲（data・economy・industry・planet、`econ_error`・`regional_inventory.gd`・sx1/w3 のテスト）は変えていない。新しい外部アセット・画像生成はない。

## 1. パネルを開いている間の見出しの行のボタン（P4a の残課題 2）

- 「アンモニアの回収」「硫酸の製造」のパネル（`game/scripts/overlay_panel.gd`）を開くと、画面の見出しの行（`ScreenHeading` を含む行）のボタンをすべて無効にする（テーマの既存の無効の見た目）。対象は実験台（保存・読込・初期化・化学式ラボ・両パネルを開くボタン）、研究ノート（両パネル・化学式ラボ・保存・読込）、施設（両パネル）。
- 無効にするのは、開いたときに押せたボタンだけ。パネルが閉じると（「閉じる」、またはパネルが木から外れたとき）その同じボタンを押せる状態に戻す。もともと無効だったボタンは無効のまま。
- 「小型の試験塔」でパネルが入れ替わるときは、無効にしたボタンの一覧を新しいパネルに引き継ぐ。最後のパネルを閉じたときに戻す（入れ替えの途中で一瞬押せるようになることはない）。
- 上部バー（`SandboxBar`：画面の切り替え・表示中の地域・日の進め方）は無効にしない。パネルの層は画面の子なので、上部バーで画面を切り替えるとパネルは画面ごと閉じる。
- 見出しの行のボタンが無効になったので、P4a の「見出しの行のボタンで別のパネルを開くと入れ替わる」は、パネルを開いている間は起こらない（パネルの中の「小型の試験塔」の入れ替えは従来どおり）。

## 2. 立地の比較の説明文の回収率

### 原因

右の欄の下の説明文（`RUST_INDUSTRY_COMPARISON_SUMMARY`）は、調査済みの比較（`IndustrySession.evaluate`。費用を計算する経路）で作られる。最初の文「アンモニアの回収率 {:.1}% → {:.1}%。」に、運転条件ではなく `Options` の古いスカラー `recovery_before`／`recovery_after` の既定値（M12c の固定の比較 0.8／0.995）を入れていたため、画面で選んだ条件と関係なく「80.0% → 99.5%」が出ていた。

### 変更（Rust `crates/chemifacta-godot/src/industry_session.rs`）

- 説明文の「研究前」「研究後」＝ 画面上部の切り替えと同じ条件：`before_conditions`（既定の条件）と `after_conditions`（左の欄で選んだ運転条件）。画面（`location_study.gd` `options()`）がすでにこの 2 つを渡している。
- 回収率は、それぞれの条件について研究ノートの記録からの推定（`known_recovery_prediction`。R2 の規則。実験台の画面と同じ関数）だけを使う。真のモデルの値も M12c の固定値も使わない。
- 回収率の文は 1 つのテンプレート（確定文言）：
  - `RUST_INDUSTRY_COMPARISON_RECOVERY`「アンモニアの回収率（あなたの記録からの推定）：研究前 {} ／ 研究後 {}。」
  - 差し込み：記録からの推定があれば `RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE`「{:.1}%（±{:.1}）」（値と標準不確かさ、どちらも %）、なければ `RUST_INDUSTRY_RECOVERY_UNMEASURED`「まだ測っていません」。記録の範囲外の条件（推定できない）も「まだ測っていません」。
  - 例：「アンモニアの回収率（あなたの記録からの推定）：研究前 まだ測っていません ／ 研究後 まだ測っていません。最安案は アンモニア法・…」
  - その後に `RUST_INDUSTRY_COMPARISON_SUMMARY`（「最安案は …」。回収率の文を削除した）を続ける。
- 損益分岐の行（`_render_branches`）も同じ規則：各段階の推定があれば `break_even[].recovery_estimate_text`（Rust が上の値の書式で作る）を「回収率 %s：%s 銀/kg」に入れる。なければ行は `location_study.render_branches.unmeasured`「回収率：まだ測っていません」（確定文言。分岐単価もその行には出さない）。`break_even[].recovery`（真のモデル・M12c の値）は計算のためのデータとして残るが画面には出ない。
- 記録の推定を使うため、`evaluate_recorded(options, notebook)`（Godot から呼べる）を足した。`evaluate(options)` は空の研究ノートで同じ計算をする（記録なし＝数字なし）。
- 各段階の結果に `prediction`（推定の状態・値・文）を足した。
- 画面（`location_study.gd`）：地図の上の「回収率 %.1f%%」は `prediction.fraction`（記録からの推定）だけを使う。記録がなければ空。研究ノートを使う実際の画面（`evaluate_known`）では従来と同じ値で、調査済みの比較で真のモデルの値（例：P4a の画像の「回収率 90.7%」）が出ていたのをやめた。

### M12c の固定の比較（回収率 0.8／0.995 の既定値）を使っている所

| 場所 | 使い方 | 画面に出る回収率 |
|---|---|---|
| `industry_session.rs` `Options::default()`（`recovery_before: 0.8`, `recovery_after: 0.995`） | `before_conditions`／`after_conditions` がないときの `Stage::evaluate` の回収率（費用・最安案・分岐単価の計算） | 出ない（説明文・分岐単価の行とも記録の推定だけ） |
| `industry_session.rs` `start`・`start_demo`・`start_comparison`・`start_comparison_surveyed` | 開いたときの最初の計算が `Options::default()` | 画面は `ammonia_price` だけを使い、その後は `evaluate_known` で計算し直すので出ない |
| `location_study.gd` `_render_branches` | 以前は調査済みの比較の `break_even[].recovery`（M12c の 80.0／99.5、または真のモデルの値）を出していた | 出ない（記録の推定 `recovery_estimate_text`、なければ「回収率：まだ測っていません」） |
| `game/scripts/location_test.gd:27`（M12UI） | `evaluate({"recovery_before":0.8,"recovery_after":0.995})` | テストのみ |
| `game/tests/capture_t3.gd:162`（T3 の撮影） | 同上で説明文を撮る | 撮影のみ。説明文は「まだ測っていません」になる |
| `game/tests/w3_fixture.gd:27`・`game/tests/m14_fixture.gd:51` | `evaluate({"route":"solvay","recovery_after":0.995})` で供給元の位置・候補地を選ぶ | テストのみ（説明文は使わない） |
| `industry_session.rs` のテスト（`process_and_acid_conserve…`、`before_after_filters…` ほか） | スカラーの回収率で保存則・順位を確かめる | テストのみ |
| BAL6 の範囲（`chemifacta-economy` `regional/capacity.rs:367`、`chemifacta-planet` の例と `tests/t1b1.rs`、`chemifacta-economy` の `tests/bal1.rs`・`tests/regional.rs`・`examples/soda_balance.rs`、`chemifacta-industry` の `examples/location.rs`・`tests/r1_recovery.rs`、`chemifacta-process` `examples/soda.rs`） | 0.995 の固定の回収率 | この作業では触っていない（BAL6 の担当） |

## 3. 確かめた画面（1280×720、`tools/capture-p4b.sh`）

`game/tests/p4b_smoke_test.gd`（P4B、描画つき 93 件）を描画つきで動かして撮った。3 枚とも目で確かめた。

| ファイル | 内容 |
|---|---|
| `p4b-lab-recovery-panel.png` | 実験台で「アンモニアの回収」を開いた状態：見出しの行のボタンが無効の見た目、上部バーは押せる見た目 |
| `p4b-location-unmeasured.png` | 立地の比較（新しいゲームで供給元を調べた後、記録なし。費用つきの比較 `evaluate_recorded` を画面に渡した。右の欄は説明文までスクロール）：説明文の最初の文が「アンモニアの回収率（あなたの記録からの推定）：研究前 まだ測っていません ／ 研究後 まだ測っていません。」、地図の上に回収率なし |
| `p4b-location-recorded.png` | 既定の条件で工場を建てて 4 日運転し、実績を研究ノートに記録した後：説明文の最初の文が「アンモニアの回収率（あなたの記録からの推定）：研究前 14.6%（±0.0） ／ 研究後 14.6%（±0.0）。」、地図の上も「回収率 14.6%」、左の欄も同じ推定 |

## 検証

- P4B（`p4b_smoke_test.gd`、ヘッドレス 89 件・描画つき 93 件）：
  - 実験台（両パネル）・研究ノート・施設：見出しの行のボタンで開くと、見出しの行のボタンがすべて無効、上部バーのボタンは変わらず押せる。「閉じる」で開く前と同じ状態に戻る。
  - 「小型の試験塔」で入れ替えても無効のまま、閉じると戻る。
  - パネルを開いたまま上部バーの「研究ノート」：画面が切り替わり、パネルはなく、新しい画面の見出しのボタンは押せる。
  - 説明文：記録なしで、回収率の文が「研究前 まだ測っていません ／ 研究後 まだ測っていません」、数字なし、「80.0%」「99.5%」なし、各段階の真のモデルの回収率（%.1f・%.2f）なし、地図の上の回収率なし。工場の実績の記録の後は記録からの推定（研究前・研究後とも既定の条件）。研究後を記録のない条件（改良した条件）にすると、研究前は推定、研究後は「まだ測っていません」。
  - 損益分岐の行（両方の製法）：記録なしで 2 行とも「回収率：まだ測っていません」、数字なし。記録の後は 2 行とも「回収率 {推定}：…」。どちらも真のモデルの回収率・M12c の値なし。
- Rust：`summary_recovery_is_the_recorded_estimate_of_the_screen_conditions`（記録なし：条件あり・なしの両方で「まだ測っていません → まだ測っていません」、数字なし、M12c の値・真のモデルの値なし。工場の記録 0.123：研究前「12.3%（±0.0）」、研究後（改良した条件）は「まだ測っていません」。両方が記録の条件なら両方とも推定。損益分岐の行の `recovery_estimate_text` は記録なしで null、記録ありで同じ値の書式）。既存の `explanation_break_even_and_grouping…` は、説明文が「最安案は」以降の文を含むことを確かめる形にした。

## テスト

- `cargo test -p chemifacta-godot`：66 件成功。`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`：成功。
- `python3 tools/check-ui-text.py`：成功（1866 キー、未登録の日本語 0）。
- `tools/test-godot.sh` 全スイート成功（終了 0）：UI TEXT・T1 TEXT・M2-G・M5（739）・M5.2（536）・M6-UI（730）・M8 DATA/VIEW・M9 PROCESS/VIEW・M9.1 の 5 ケース・M10G・M12UI（538）・S SANDBOX（243）・M14（121）・SX1（85）・OPS1（95）・T1B（101）・R1（263）・R2（70）・CH1C1（339）・P4A（204）・**P4B（89）**・W2（88）・W3（183）。
- 撮影：`tools/capture-p4b.sh`（P4B 93 件、3 枚）。

## 残課題

1. **実際のサンドボックスの画面（`evaluate_known`）には費用の要約がない**（コーディネーターの決定で今回はそのまま）。研究ノートを使う実際の画面は費用を計算しないので、説明文は研究後の推定の文だけ。費用つきの説明文・損益分岐の行が出るのは調査済みの比較（テスト・撮影）だけ。
2. 調査済みの比較の費用・分岐単価そのものは、条件のとおり真のモデルの回収率で計算している（画面に回収率の値は出さないが、費用は真のモデルから出る）。記録の推定で費用を計算し直すかは未決定。

## 変更範囲

- 画面：`game/scripts/overlay_panel.gd`（見出しのボタン）、`game/scripts/location_study.gd`（地図の上の回収率・損益分岐の行）。
- Rust：`crates/chemifacta-godot/src/industry_session.rs`（説明文の回収率、損益分岐の `recovery_estimate_text`、`evaluate_recorded`、段階の `prediction`、テスト）。
- 文言：`game/text/ja.csv`（上の 4 キーの追加と 2 キーの変更）、`docs/text/catalog-review.md`（再生成）。
- テスト：`game/tests/p4b_smoke_test.gd`（新規）、`tools/test-godot.sh`（P4B を追加）、`tools/capture-p4b.sh`（新規）。
- 文書：本書、`docs/godot/screenshots/p4b-*.png`（3 枚）。
