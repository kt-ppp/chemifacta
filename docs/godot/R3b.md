# R3b — 予熱部と「遊離・結合のアンモニア」の画面

2026-11-12。設計・文言は [r3-preheater.md](../design/r3-preheater.md)、API は [R3a.md](../core/R3a.md) 11 章、画面の作り方は [CH1c1.md](CH1c1.md)・[CH1c2.md](CH1c2.md) に従う。化学（core・process・lab・research）と経済は変えていない（読むだけ）。新しい外部クレート・アセット・購入・画像生成はない。

## 1. 設計との対応

| 設計・指示書 | 実装 |
|---|---|
| 1. 実験台：試料「母液（炭酸化塔から）」、試薬「水酸化バリウム水溶液」 | 「アンモニアの回収」パネル（実験台・研究ノートの入口、`mode` が lab／notebook）の左上に「試料」の選択（「標準の塩化アンモニウム水溶液」／「母液（炭酸化塔から）」）。母液を選ぶと実験台が `PreheaterSession` に替わり、中央の試薬の欄に母液・消石灰・希塩酸・水酸化バリウム水溶液が並ぶ。標準の試料は従来の R1 の実験台のまま |
| 操作「石灰を入れずに蒸留する」「石灰を加えて蒸留を続ける」、選択肢「気体を水酸化バリウム水溶液に通す」 | ボタン 2 つとチェックボックス 1 つ。前者は吸収瓶 1、後者（消石灰 {量} g を加える）は吸収瓶 2 へ送る。消石灰は一度加えたら欄を 0 に戻す（フラスコに残るので、続けるときは 0 g） |
| 観察「白い沈殿ができた」「沈殿はできなかった」 | 直前の蒸留の観察（刺激臭の気体・気体が出なくなった・白い沈殿・沈殿なし）と、蒸留の回数、沈殿の質量を中央に表示。沈殿は「沈殿をろ過して量る」で水酸化バリウムの瓶をろ過して秤量（既存の `Filter`＋天秤）。化合物の名前は画面に出さない（炭酸バリウムを示さない） |
| 各吸収瓶の滴定と、読みから求めた遊離・結合のアンモニア（g/L） | 「滴定する吸収瓶」の選択＋R1 と同じ滴下量・滴定・終点・計算。終点の欄は選んだ吸収瓶のビュレットの読みを入れる（計算は読みから）。結果は「遊離のアンモニア {値} g/L（±{不確かさ}）」「結合のアンモニア …」。真の値は画面・状態に出ない（`PreheaterSession` の既存の試験と、画面の試験で確認） |
| 2. パイロット：試料の選択と「予熱部の段数 {段数}」（0 のとき「予熱部なし」） | パイロットのパネルの左上に同じ「試料」の選択。母液を選ぶと「予熱部」の見出し・説明・段数（0〜16）が出て、R1 の改良条件（32 段・蒸気比 0.3・1,800 s）を読み込む。段数 0 のとき欄の文は「予熱部なし」 |
| 母液の結果 3 行 | 「予熱部で追い出した二酸化炭素：母液 1 kg あたり {量} g（±…）」「石灰を入れる段の液の炭酸 {値} g/L（±…）」「製品 1 t あたりの石灰石 {量} kg（±…）」。1 行目はコーディネーター決定のとおり母液 1 kg あたり（バッチの運転時間と、バッチの母液の質量で `PreheaterSession` が換算。2 章） |
| 3. 研究ノート：自動記入 3 文・事前予測 2 文・主張の見本 | `saved_text.gd` の EXACT に 3 文、TEMPLATES に事前予測 2 文（`{center}`・`{half}` の数はそのまま）を対応付け、カタログ `saved_text.preheater.*` に置いた。主張の見本は設計書の 2 文（実験台は 1 つ目、パイロットは 2 つ目）。「観察・測定」の証拠は気体の確認（`gas_wash`） |
| 4. 立地の比較・建設：「予熱部の段数」、予測の表示 | 立地の比較の「アンモニアの回収」の欄に「予熱部」と段数。「あなたの記録からの推定：製品 1 t あたりの石灰石 {量} kg（±{不確かさ}）」／記録がないとき「この構成の石灰石の量は、まだ測っていません。」。建設の確認に「予熱部の段数 {段数}」（0 のとき「予熱部なし」）と同じ推定の行。費用は R2 の記録からの推定だけ（LOC1 の規則。2 章の「費用」） |

## 2. 実装

- **`PreheaterSession`（`crates/chemifacta-godot/src/preheater_session.rs`、最小限の読み取り）**：`get_state().pilot` に `preheater_co2_g_per_kg_liquor`（`{value, standard_uncertainty, maximum_error, resolution}`）を足した。パイロットの kg/日の読みを、そのバッチの運転時間（`RecoveryConditions::residence_seconds`）と、バッチが始まったときの母液の質量（記録の初期のフラスコの在庫と分子量）で換算した値で、どちらもパイロットの入力であり真の値ではない。`study_state` に段階の文（`text`）を足した（`RUST_NOTEBOOK_STAGE_*`、他のセッションと同じ）。化学・保存の形は変えていない（新しい試験で換算の式を確認）。
- **`notebook_workspace.gd`**：`preheater`（`PreheaterSession`）を持ち、保存に `preheater_json` を足した（ない古い保存はそのまま読める。読み込みは全記録の再生と、ノートの公開記録との一致を確かめてから確定）。新しい実験・読み込みで捨てる。
- **`recovery_panel.gd`**：`sample_picker`（「試料」）が R1 の標準と母液を切り替え、`liquor()` のときだけ `active()`（`preheater`）が研究ノートの操作（記録・主張・予測・証拠・パイロット）を受ける。標準の試料の操作・見た目・R1 の API は変えていない（R1・R2 の試験で確認）。母液を選ぶと既定値を読み込む（実験台：100 ℃・蒸気は試料の水と同じ量・30 分、パイロット：R1 の改良条件）。条件を一括で読み込む間は予測を出さない（途中の組み合わせで余計な診断が出ないように）。
- **`research_notebook.gd`・`notebook_graph.gd`**：操作名・観察・容器・計器・単位（g/L・kg/t）の表示名を足した。
- **`location_study.gd`**：「予熱部」の見出し・説明・「予熱部の段数 {段数}」・石灰石の推定の行を足した。段数は「研究後」の運転条件にだけ入る（`_with_design`。「研究前」は予熱部なし）。立地の比較・建設の見積り・建設はこの条件（`preheater_stages`）をそのまま通す。建設の確認に段数と推定の行を足した。
- **費用**：アンモニア法の費用は R2 の記録からの回収率の推定だけ（変更なし）。予熱部のある構成は、その構成の工場の実績（`record_factory_recovery`）が記録されるまで「？」のまま。パイロットの石灰石の推定は費用の代わりにならない（kg/t の記録で、回収率ではない）。試験で、予熱部 4 段の工場を建てて 4 日運転し、実績を記録すると費用が出ることを確かめた。
- **登録**：`tools/test-godot.sh` に R3B を登録、撮影は `tools/capture-r3b.sh`。`docs/text/inline-exceptions.json` に保存の原文 5 文の対応付け（`saved_gd`）と差し込み名 `{段数}` を足し、R3a の「R3b で足す」の注記を直した。`docs/text/catalog-review.md` は再生成。

## 3. 画面の構成

- **実験台（母液）**：左＝試料・運転条件（温度・蒸気・時間・水蒸気を通す）・吸収瓶。中央＝試薬の一覧・対照・「新しい試料で始める」・気体のチェック・2 つの蒸留・消石灰の量・観察と蒸留の回数と沈殿の質量・「沈殿をろ過して量る」・滴定（吸収瓶の選択・滴下量・滴定する・終点・「アンモニアの量を計算する」）・吸収瓶ごとの読みと結果・記録。右＝研究ノート（主張・予測値（g/L）・事前予測・証拠・段階）。
- **パイロット（母液）**：左＝試料・石灰石の推定の行・予熱部（説明・段数）・運転条件。中央＝「パイロット運転を実行」・結果 3 行・記録。右＝研究ノート（予測値は kg/t）。
- **研究ノートの画面**：母液の記録の操作名・観察・単位、主張と事前予測 2 文。
- **立地の比較**：左の「アンモニアの回収」の欄に予熱部。建設の確認に段数と推定。

## 4. テスト

### Rust
| 確かめたこと | テスト |
|---|---|
| 公開の状態に真値がない／パイロットの母液 1 kg あたりの二酸化炭素は、kg/日の読み・運転時間・母液の質量からの換算に一致する／予測は記録から（モデルの値で埋めない） | godot `preheater_session::tests`（`public_state_holds_no_model_truth` を拡張、`predictions_are_never_filled_with_model_values`） |

### Godot（`game/tests/r3b_smoke_test.gd`、`tools/test-godot.sh` に登録、撮影は `tools/capture-r3b.sh`）
新しいサンドボックスで、実験台の試料の選択（標準が既定、母液で実験台が替わる）→ 母液の試薬の一覧 → 水酸化バリウムに通して最初の蒸留で白い沈殿 → 14 回の蒸留の後、通しても沈殿はできない → 沈殿をろ過して量る → 吸収瓶 1 を pH の読みだけで滴定して遊離のアンモニアを計算（9.571 g/L）→ 消石灰 4 g を加えて 17 回 → 吸収瓶 2 を滴定して結合のアンモニアを計算（99.291 g/L、どちらも R3a の 6.1 と同じ値）→ 化合物の名前が出ない → 研究ノートに記録 → 主張（候補）→ 気体の確認（段階は上がらない）→ 事前予測 → 対照（標準の試料は 0 と誤差内）→ 別の実験で検証済み → 再現性確認済み → パイロット（標準の試料に予熱部はない／母液で予熱部の欄・「予熱部なし」・段数 3・記録なしは「まだ測っていません」・記録の間にない段数は推定しない・推定は記録の読みそのもの・段数を増やすと炭酸と石灰石が減る・事前予測の後の運転で工業的に確立済み）→ 研究ノートの画面（段階・主張・予測 2 文・記録の詳細に内部名が出ない・グラフの軸の名前）→ 保存の文の対応付け → 立地の比較（予熱部の段数・記録なしは推定しない・段数 4 の条件が工場の条件に入る・研究前は予熱部なし・同じ設定のパイロットで推定が出る・建設の確認に段数と推定）→ 工場を建てて 4 日運転し、実績を記録すると費用が出る → 保存と読み込み（バイト一致、改ざんの拒否）。各画面で、表示中の文字に内部名・コード・TODO・差し込み記号が出ないことを確かめる。

## 5. スクリーンショット（1280×720、`tools/capture-r3b.sh [--skip-build]`、すべて目で確かめた）

| 内容 | ファイル |
|---|---|
| 実験台：最初の石灰なしの蒸留（気体を水酸化バリウム水溶液に通した：白い沈殿ができた） | [r3b-bench-first-distillation.png](screenshots/r3b-bench-first-distillation.png) |
| 実験台：14 回の蒸留の後（沈殿はできなかった、沈殿の質量） | [r3b-bench-no-precipitate.png](screenshots/r3b-bench-no-precipitate.png) |
| 実験台：二段の蒸留（石灰なし 15 回・石灰あり 17 回） | [r3b-bench-two-stage.png](screenshots/r3b-bench-two-stage.png) |
| 滴定と遊離・結合のアンモニア（吸収瓶ごとの読みと g/L） | [r3b-titration.png](screenshots/r3b-titration.png) |
| パイロット：予熱部 3 段（結果 3 行、記録からの推定、工業的に確立済み） | [r3b-pilot.png](screenshots/r3b-pilot.png) |
| パイロット：予熱部なし | [r3b-pilot-no-preheater.png](screenshots/r3b-pilot-no-preheater.png) |
| 研究ノート：段階（パネル）／主張と予測 2 文／母液の記録／パイロットの記録 | [r3b-notebook-stage.png](screenshots/r3b-notebook-stage.png)、[r3b-notebook-claim.png](screenshots/r3b-notebook-claim.png)、[r3b-notebook-record.png](screenshots/r3b-notebook-record.png)、[r3b-notebook-pilot-record.png](screenshots/r3b-notebook-pilot-record.png) |
| 立地の比較：予熱部の段数 4 と石灰石の推定（予熱部 4 段の工場の実績で費用が出た後） | [r3b-location.png](screenshots/r3b-location.png) |
| 建設の確認：予熱部の段数と石灰石の推定 | [r3b-construction.png](screenshots/r3b-construction.png) |

撮影時の値（参考。読みには計器の誤差を含む）：母液の遊離のアンモニア 9.57 g/L、結合のアンモニア 99.29 g/L、沈殿 0.7107 g。パイロット（R1 の改良条件・消石灰 1.0 倍）：予熱部なしで石灰を入れる段の炭酸 24.45 g/L・石灰石 1,164.1 kg/t、予熱部 3 段で二酸化炭素 母液 1 kg あたり 16.1 g・炭酸 1.06 g/L・石灰石 987.1 kg/t。

## 6. 画面の文言の確定

コーディネーターが確定（2026-11-13）。カタログ `recovery_panel.preheater.*`・`research_notebook.preheater.*` の新しく書いた文言は、次の表のとおり。11 件はそのまま確定、4 件は書き換えた（R3b.1）。

| # | キー | 確定した文 |
|---|---|---|
| 1 | `recovery_panel.preheater.sample` | 試料 |
| 2 | `recovery_panel.preheater.new_bench` | 新しい試料で始める |
| 3 | `recovery_panel.preheater.lime_amount` | 加える消石灰 {量} g |
| 4 | `recovery_panel.preheater.distillation_count` | 石灰を入れずに蒸留 %d 回／石灰を加えて蒸留 %d 回（2 行） |
| 5 | `recovery_panel.preheater.weigh_precipitate`、`precipitate_mass` | 沈殿をろ過して量る／**量った沈殿 %s g**（書き換え） |
| 6 | `recovery_panel.preheater.bottle_title`、`bottle_free`、`bottle_fixed` | 滴定する吸収瓶／**吸収瓶 1（石灰を入れる前の蒸留）**／**吸収瓶 2（石灰を加えた後の蒸留）**（書き換え） |
| 7 | `recovery_panel.preheater.calculate`、`research_notebook.preheater.instrument_ammonia` | アンモニアの量を計算する／アンモニアの量（研究ノートの計器名） |
| 8 | `recovery_panel.preheater.free_result`、`fixed_result` | 遊離のアンモニア %s g/L（±%s）／結合のアンモニア %s g/L（±%s） |
| 9 | `recovery_panel.preheater.result_co2` | **予熱部で追い出した二酸化炭素：母液 1 kg あたり %s g（±%s）**（書き換え） |
| 10 | `recovery_panel.preheater.reagents_liquor` | 試薬の一覧：母液（炭酸化塔から）／消石灰（水酸化カルシウム）／希塩酸（吸収用）／水酸化バリウム水溶液 |

設計書・指示書・既存のカタログの文言だけを使ったもの：試料名・試薬名・3 つの操作・観察 2 文・自動記入 3 文・事前予測 2 文・主張の見本・パイロットの結果（2・3 行目）・予測の表示 2 文・予熱部の見出しと説明・「予熱部の段数 {段数}」「予熱部なし」・標準の試料名（指示書）。

**仮の判断（配置・書式）**
1. 試料の選択は実験台・パイロットとも左の最上段。研究ノート側の「試料」ではなく、アンモニアの回収パネルの実験の試料。
2. 「遊離」「結合」の名は設計書のとおり結果の行に出す。吸収瓶は操作から自動で割り当てる（石灰なし→吸収瓶 1、石灰あり→吸収瓶 2）。
3. 不確かさの（±）は標準不確かさ（R1・R2・CH1c と同じ）。R3a.md 6.1 の「± 0.102」は最大誤差なので、画面の（±0.007）とは違う。
4. パイロットの結果の g/kg への換算は、実験台の画面と立地・建設の画面では使わない（研究ノートの記録の詳細・グラフには R3b.1 で同じ換算を表示だけ適用）。
5. 立地の比較の段数は「研究後」の条件にだけ入る。運転条件の選択肢（`operating_choices`）には、母液のパイロットの記録を足していない。
6. 消石灰の欄は、加えた後 0 に戻す（フラスコに残る）。在庫は 7.4 g。

## 7. 実行した確認（最終、2026-11-12、ブランチ r3b-screens）

- `tools/test-rust.sh`：単体・統合 785 件成功・失敗 0（無視 1 件は既存の `#[ignore]`）、文書 5 件成功、例の型確認成功。`cargo clippy --workspace --all-targets -- -D warnings` 警告なし、`cargo fmt --all -- --check` 差分なし。
- `python3 tools/check-ui-text.py`：UI TEXT PASS（1,973 キー、未登録の日本語 0、文書化した例外 192）。`docs/text/catalog-review.md` は `tools/update-text-review.py` で再生成。
- `tools/test-godot.sh`：最初の通しは、新しい試験 R3B の読み込みエラー（試験ファイルが autoload を使うスクリプトを `preload` していた。直した）で R3B の手前までで止まった。そこまでの結果：T1 TEXT、M2-G、M5 739、M5.2 536、M6-UI 730、M8 DATA 263／VIEW 75、M9 PROCESS 53／VIEW 23、M9.1 5 ケース、M10G 91、M12UI 793、S SANDBOX 243、M14 121、SX1 73、OPS1 95、T1B 101、R1 263、R2 70、CH1C1 339、CH1C2 2002、CH1C2_1 46。続けて、同じスクリプトの R3B 以降（`run_checked` と同じ判定）を実行：**R3B 405**、P4A 204、P4B 257、P4C 59、MINE1B 160、W2 88、W3 201。どちらも SCRIPT ERROR / ERROR / FAIL は 0。通しの 1 回の実行ではなく、2 つに分けた実行（試験の直しの後の再実行は R3B 以降だけ）。
- `tools/capture-r3b.sh --skip-build`：R3B PASS（撮影時 417 件）、12 枚を目で確認。Godot 4.7.2 Compatibility／Mesa llvmpipe、1280×720。V-Sync 非対応のドライバーの WARNING のみ。保存の改ざんを拒否したときの診断（replay model/data mismatch）は意図したもの。
- Windows・Web/Wasm・実 GPU は未確認。

## 8. 残課題

1. （R3b.1 で解消）研究ノートの記録の詳細・グラフのパイロットの二酸化炭素は、母液 1 kg あたりの g で表示する（9 章）。
2. 予熱部のある構成の費用は、その構成の工場の実績の記録が要る（パイロットの石灰石の推定は費用にならない）。R3a の 13 章の「工場の日の石灰石の記録の取り込み」と「地点の順位の出し直し」は、コーディネーターの決定どおり R3b の後。**R3c で解消**：母液のパイロットが回収率も測り、予熱部の構成の費用は回収率と石灰石の両方の記録から計算する（[R3c.md](../core/R3c.md)）。
3. 立地の比較の運転条件の選択肢に、母液のパイロットの記録の条件を足していない（段数を選ぶだけで、そのほかの条件は R1・R2 の選択肢のまま）。推定が出るのは、同じ設定のパイロットの記録があるときだけ。**R3c で解消**（「パイロットの記録（母液）：第 {} 日」）。
4. （R3b.1 で解消）実験台の消石灰とボイラーの水が足りないときは、その原因の文を出す（9 章）。
5. 全体の Godot の確認は 2 回に分けて実行した（7 章）。
6. Windows・Web/Wasm・実 GPU は未確認。

## 9. R3b.1 — 仕上げ（2026-11-13、ブランチ r3b-screens）

R3b のレビューの結果として、次の 3 点を直した。化学（core・process・research・経済）と保存の形は変えていない。

### 9.1 文言の確定（6 章）
11 件はそのまま確定、4 件（`precipitate_mass`・`bottle_free`・`bottle_fixed`・`result_co2`）を書き換えた。6 章の表が確定した文。

### 9.2 研究ノートの記録の詳細・グラフの二酸化炭素（旧残課題 1）
- パイロットの「予熱部で追い出した二酸化炭素」は、研究ノートの記録の詳細・証拠にする読みの選択肢・比較のグラフでも、結果の行と同じ**母液 1 kg あたりの g**で表示する。計器名は「予熱部で追い出した二酸化炭素」のまま、単位は「g（母液 1 kg あたり）」（カタログ `notebook_graph.units.gram_per_kg_liquor`）。
- **表示だけの換算**：保存された読み（kg/日）・研究ノートの記録・保存データは変えない。換算の係数は `PreheaterSession` の既存の換算（運転時間 ÷ 86,400 ÷ そのバッチの母液の質量 × 1,000）で、新しい `pilot_co2_scale(record_id)` が、記録したパイロットの運転条件（記録の操作）と、そのバッチの母液の質量（`PreheaterSession` が持つパイロットの実行記録の初めのフラスコ。読み込みのとき公開記録との一致を確かめ済み）から返す。真の値・モデルの値は使わない。係数が出せない記録（パイロットでない、記録がない）は保存された単位のまま（kg/日）で、値を作らない。
- 研究ノートの記録の公開の形（`NotebookRecord`）には、母液の質量が入っていない。そのため係数は研究ノートの記録だけでなく `PreheaterSession` の実行記録も使う。公開の形に質量を足す（研究ノートの保存の形を変える）案は採らなかった。
- 画面側：`research_notebook.gd` の `shown_reading`（記録の詳細・読みの選択肢）と `_shown_series`（グラフ。点を 1 つでも換算できなければ全点を換算しない）。グラフの単位に `GramPerKilogramLiquor` を足した。長い計器名で中央の欄が広がり右の欄が画面の外へ出てしまうため、グラフの軸の選択（`_x_axis`・`_y_axis`）は `clip_text` にした。

### 9.3 試薬・水が足りないときの文（旧残課題 4）
- **Rust 側の型で見分ける**：`chemifacta_lab::LabError::InsufficientStock(Stock::Lime | Stock::BoilerWater)` を足した（`preheater.rs` の 4 箇所。以前は `LabError::Invalid("finite … stock insufficient")` で、メッセージの文字列を見るしかなかった）。メッセージの照合はしない（試験で、同じ文字列の `Invalid` は足りない扱いにならないことを確認）。ほかのエラーは従来の `RUST_COMMON_ERROR_INPUT`。R1 の実験台（`ammonia_recovery.rs`）のエラーは変えていない（`lab_session.rs` では `Invalid` と同じ文）。
- `PreheaterSession` の失敗の応答：`{"ok": false, "error": {"kind": "Stock", "stock": "lime"|"boiler_water", "lime_left_g": …, "message": 共通の文}}`。`lime_left_g` は棚の消石灰の質量（実験台の在庫の表示と同じもの）。失敗した操作は実験台を変えない。
- 画面（`recovery_panel.gd` の `error_text`）：「消石灰が足りません（残り %s g）。新しい試料で始めると、器具と試薬が初めの状態に戻ります。」（残りは 0.1 g 単位で切り捨て。加えられる量として）、「ボイラーの水が足りません。新しい試料で始めると、器具と試薬が初めの状態に戻ります。」（カタログ `recovery_panel.preheater.error_lime_short`・`error_boiler_short`）。

### 9.4 試験
- lab：`preheater::lime_present_refuses_the_lime_free_distillation_and_stocks_are_finite` を、消石灰の不足は `InsufficientStock(Lime)`、ボイラーの水の不足は `InsufficientStock(BoilerWater)`、フラスコに石灰があるときの拒否は不足ではない、と確かめる形に拡張。godot：`a_short_stock_is_told_by_the_error_type_not_the_message`。
- `r3b_smoke_test.gd`：消石灰を在庫より多く加えると不足の文（残りの量つき）が出て、数えは変わらない／ボイラーの水を使い切ると不足の文が出る／石灰が入った後の石灰なしの蒸留の拒否は共通の文のまま／研究ノートのパイロットの記録の詳細・グラフが母液 1 kg あたり（換算 = 保存された読み × 係数、保存された読みは kg/日のまま）。

### 9.5 スクリーンショット（撮り直し・目で確認）
滴定（[r3b-titration.png](screenshots/r3b-titration.png)：新しい吸収瓶の名前）、二段の蒸留（[r3b-bench-two-stage.png](screenshots/r3b-bench-two-stage.png)）、沈殿なし（[r3b-bench-no-precipitate.png](screenshots/r3b-bench-no-precipitate.png)：「量った沈殿」）、パイロット（[r3b-pilot.png](screenshots/r3b-pilot.png)：二酸化炭素の行）、研究ノートのパイロットの記録（[r3b-notebook-pilot-record.png](screenshots/r3b-notebook-pilot-record.png)）、同じグラフ（[r3b-notebook-pilot-graph.png](screenshots/r3b-notebook-pilot-graph.png)）、足りないときの文（[r3b-bench-lime-short.png](screenshots/r3b-bench-lime-short.png)）。

### 9.6 実行した確認（最終、2026-11-13）
- 最後に 1 回の通し（`tools/test-rust.sh`、clippy、fmt、`check-ui-text.py`、`tools/test-godot.sh` を分けずに全スイート）：`tools/test-rust.sh` 単体・統合 786 件成功・失敗 0（無視 1 件は既存の `#[ignore]`）、文書 5 件成功。clippy 警告なし。`check-ui-text.py` UI TEXT PASS（1,976 キー、未登録の日本語 0、文書化した例外 192）。`tools/test-godot.sh` は終了 0、SCRIPT ERROR / FAIL 0（T1 TEXT 1,976、M5 739、M5.2 536、M6-UI 730、M12UI 793、S SANDBOX 243、M14 121、R1 263、R2 70、CH1C1 339、CH1C2 2002、CH1C2_1 46、**R3B 418**、P4A 204、P4B 257、P4C 59、MINE1B 160、W2 88、W3 201 ほか全部）。R1 の 3 画面・標準の試料の操作は変えていない（R1・R2 の試験で確認）。
- fmt は通しの中で 1 箇所の整形の差分が出たため、`cargo fmt --all` で整えた（空白だけ）。その後 fmt のチェック、godot クレートの clippy と `preheater_session` の試験を再実行して成功。整形の後に Godot 全体を再実行してはいない（空白だけの変更）。
- `tools/capture-r3b.sh --skip-build`：R3B PASS（撮影時 432 件）、画面を目で確認。Windows・Web/Wasm・実 GPU は未確認。
