# UI1 — 画面の細かい直しのまとめ

2026-11-13。コーディネーターの決定 1〜7 に従う。表示だけの変更で、化学・経済・保存の形は変えていない（保存された記録の値・文字列もそのまま）。`TODO(仮)` の文言はない（残り 1 の「硫酸の吸収塔の記録」だけ、試料名の候補がなく、従来の「試料の指定なし」のまま）。新しい外部アセット・画像生成はない。

## 1. 対応

| # | 内容 | 実装 |
|---|---|---|
| 1 | 研究ノートの内部の分取名（`r1-3`・`r3a-5`・`ch1c1-2`、工場の日ごとの読み `factory-1-day-4` など）を記録の詳細・一覧のツールチップから省く | `research_notebook.gd` の `INTERNAL_ALIQUOT_PREFIXES`（1 か所）と `is_internal_aliquot()`。内部名のとき `method_line()`＝「%s ／ 手法：%s」（`research_notebook.render_detail.label_3`、1 行）・`method_tooltip()`＝「%s\n手法：%s」（`…entry_tooltip_text_2`）。プレイヤーが付けた分取名（既定「分取-001」）の記録は従来の表示。保存は変えない |
| 2 | 「試料の指定なし」をやめる | `panel_sample_code(record)`：記録が保っている操作と読みから、標準（`RecoverAmmoniaPilot`・`RunAmmoniaTestTower`・`DistillAmmonia`・`CalculateAmmoniaRecovery`）→「標準の塩化アンモニウム水溶液」、予熱部のパイロット→「母液（炭酸化塔から）」、予熱部の実験台は計算したアンモニアが 0（誤差内）なら標準（対照）、そうでなければ母液。硫酸：鉛室のパイロットは硫黄源（自然硫黄／黄鉄鉱）、ガラス鐘は自然硫黄。名前は既存のカタログ（`recovery_panel.preheater.sample_*`・`sulfuric_panel.source_*`）。分からない記録（硫酸の窒素酸化物の回収塔の試験など）と工場の読みは従来どおり「試料の指定なし」。「試料で絞り込み」にもこの名前が並び、その試料の記録だけが残る（`kind:` 付きの値で、プレイヤーの試料 ID と区別） |
| 3 | 立地の比較の説明文で同じ文を 2 回出さない | 説明文の最後に `once_each_sentence()`（Rust、`industry_session.rs`）：「。」で終わる文は最初の 1 回だけ残す。確かめた範囲（記録なし・予熱部 0 段／4 段）では、元から回収率・石灰石の 2 文は 1 回ずつで、同じ文の重複は再現しなかった（右の「選択地点の費用内訳」と「研究前後の最適地」の両方に同じ 2 文が出る点は内訳の欄なので変えていない）。保険として文の重複排除を常に行う |
| 4 | ±が 0 に丸まらない | `uncertainty_decimals()`／`uncertainty_number()`（Rust `translation.rs`）と GDScript の双子 `uncertainty_text.gd`：有効数字 1 桁が出る小数の桁（小数 2〜4 桁）。値の桁は変えない。対象：`RUST_RECOVERY_PREDICTION_ESTIMATE`（回収の画面・立地の比較）、`RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE`、回収の画面のパイロット／実験台の結果の行（`_liquor_line`、画面の従来の桁を下限）、硫酸の画面の結果の行・推定の文・立地の比較の硫酸の推定、石灰石の推定の文。文の形・カタログは変えていない |
| 5 | 施設の画面の操作の説明の帯 | `facility.gd` の `controls_hint`。`overlay_panel.gd` が `tool_panel_changed(open)` を呼び、パネルを開いている間は隠し、閉じたら戻す（別のパネルに替えても隠れたまま） |
| 6 | 研究ノートのグラフの軸 | 工場の日ごとの読み（`factory-N-day-D`・`limestone-factory-…`・`acid-factory-…`・`region-R-…`）を、工場ごと・読みの種類ごとに 1 つの選択肢にまとめた（`works_readout()`）。名前は「工場の実績（回収率）」「工場の実績（石灰石）」。工場が複数のときは「{地域の工場の表示名}：…」（`research_notebook.works_axis.named`、表示名は「アンモニア法の工場（セラン盆地）」）、同じ名前が並ぶときは名前の後に「 #番号」。鉛室の工場は従来の「鉛室 ／ …」。グラフは選んだ記録のすべての日を点として描く（`_graph_series()` が日ごとの容器の系列を結合） |
| 7 | 量の小数 | 工場の詳細・地域の工場の行は、すでに MINE1b の規則（`mass_number`）で、「593.333 kg/日」の形は残っていない。残っていたのは地図の都市の需要の「%s kg/日」（小数 2 桁の「593.33」）で、`Bar.mass_number()` にそろえた（`region_map.gd`） |

## 2. テスト

- `game/tests/ui1_smoke_test.gd`（`tools/test-godot.sh` に登録、撮影は `tools/capture-ui1.sh [--skip-build]`）383 件。実際のパネルで標準の実験台・予熱部の対照・母液・母液のパイロット・硫酸のパイロットを記録し、研究ノートで：内部名が詳細・ツールチップ・一覧に出ない／試料名が行・詳細に出る／絞り込みが名前で効く／記録は変わらない／プレイヤーの分取名は従来どおり。説明文の文が重複しない（予熱部 0・4 段）。±（関数の境界値、パイロットの行、回収の推定の文＝Rust と GDScript の桁が一致、硫酸の行）。施設の帯（パネルを開くと隠れ、閉じると戻り、パネルの置き換えでも隠れたまま）。工場を建てて 4 日運転し、軸が回収率・石灰石で 1 つずつ・日ごとの点がすべて描かれる・内部名が出ない・複数工場の名前の組み立て。地域の画面に小数 3 桁の kg がない。
- Rust：`translation::tests::uncertainties_keep_their_first_significant_digit_in_two_to_four_decimals`、`industry_session::tests::a_sentence_of_the_explanation_is_said_once`。既存の試験（`preheater_session`・`industry_session`・R3c・P4b・CH1c-2）の ± の期待を新しい桁に直した。

## 3. スクリーンショット（1280×720、`tools/capture-ui1.sh`、目で確認）

| 内容 | ファイル |
|---|---|
| 硫酸のパネルを開いた施設の画面（帯が出ない、「閉じる」が見える。結果の行の±に桁がある） | [ui1-facility-panel-open.png](screenshots/ui1-facility-panel-open.png) |
| パネルを閉じた施設の画面（帯が下に戻る） | [ui1-facility-closed.png](screenshots/ui1-facility-closed.png) |
| アンモニアの回収のパイロットの行と推定：「回収率 90.83%（±0.003）」「（±0.003%）」 | [ui1-pilot-uncertainty.png](screenshots/ui1-pilot-uncertainty.png) |
| 研究ノートの一覧と詳細：試料名つき・分取なし（「母液（炭酸化塔から） ／ 手法：滴定」） | [ui1-notebook-records.png](screenshots/ui1-notebook-records.png) |
| 研究ノートの縦軸の選択肢：「工場の実績（回収率）」「工場の実績（石灰石）」が 1 つずつ | [ui1-notebook-axes.png](screenshots/ui1-notebook-axes.png) |
| 立地の比較の説明文（各文 1 回） | [ui1-location-explanation.png](screenshots/ui1-location-explanation.png) |

## 4. 残り

- 3：同じ文の重複は再現できなかった（元の実装でも各文は 1 回）。コーディネーターが見た画面の具体例があれば教えてほしい（右の内訳と説明文の両方に同じ 2 文が出る点だったなら、内訳を変えない決定のため、そのまま）。
- 2：硫酸の「回収塔の試験」の記録と工場の日ごとの読みの記録は、試料名の候補がなく「試料の指定なし」のまま（文言の決定待ち）。予熱部の実験台の標準／母液は、記録された読み（計算したアンモニアが 0 か）から見分ける。0 のまま母液の記録をした場合は標準と表示される（保存に試料の種類を足すと保存の形が変わるため、足していない）。
- 地図の撮影・本番の保存データでの確認はしていない。

## 5. 最終記録（2026-11-13）

- `tools/test-rust.sh`：単体・統合 803 件成功・失敗 0（無視 1 件は既存）、文書 5 件成功、例の型確認成功。`cargo clippy --workspace --all-targets -- -D warnings` 警告なし、`cargo fmt --all -- --check` 差分なし。
- `python3 tools/check-ui-text.py`：UI TEXT PASS（1988 キー、未登録の日本語 0）。
- `tools/test-godot.sh` 全スイート（分けずに 1 回）終了 0：**UI1 377**、R3C 149、P4B 257、CH1C2 2002、M12UI 793 ほか全て成功。SCRIPT ERROR・FAIL は 0（CH1C1 の改ざんの試験の警告は意図したもの）。
