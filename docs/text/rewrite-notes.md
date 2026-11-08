# 文言カタログ T2：書き直しノート

`game/text/ja.csv` の全 1479 件に目を通し、`docs/design/text-style.md` の方針で書き直した記録です。開発者向けの資料です。画面の文言一覧は [catalog-review.md](catalog-review.md)（`python3 tools/update-text-review.py` で再生成。T2b の完了時に再生成済み）を見てください。

## 1. 結果

| 項目 | 件数・結果 |
|---|---|
| 全キー | 1479（GDScript 1178、Rust 301） |
| 書き直した | 679 |
| そのまま残した（方針に合っていたもの、変えてはいけないものを含む） | 800 |
| `TODO(仮)` | 0 |
| 要レイアウト確認 | 6 章の一覧（画面単位で 40 項目前後） |
| `python3 tools/check-ui-text.py` | 成功（1479 キー、差し込みの不一致 0） |
| `tools/test-godot.sh` | **失敗 1 か所**（7 章。テストが書き直し前の文言を期待している） |
| `cargo test -p chemifacta-godot` | **失敗 3 件**（7 章。テストが書き直し前の文言を期待している） |

書き直しは節ごとに分担して行い（Sonnet 5.5 のサブワーカー 5 人）、統合後に用語の一貫性を通して見直しました。サブワーカーの成果は、判定や照合に使われる文言をテストで洗い出したうえで、5 章のとおり一部を元に戻しています。

## 2. 節ごとの方針

| 節 | 方針 |
|---|---|
| `research_notebook` `notebook_*` | ボタンと見出しは体言止め、状況を伝える文は敬体で句点まで。「テンプレート」は「手順」、紐付け・関連付けは「結び付ける」に統一。判定理由の一覧（`reasons.*`）は、Rust の判定条件を読んで実際の条件と合う文にした。成功の「✓」・失敗の「!」は文で言い換え（色だけに頼らない）。 |
| `research_notebook.notice_text` `lab_bench.notice_text` | 簡略化の注記は「〜は含めていません」「〜として計算しています」。「モデル」「未評価」「外挿」「プローブ」を使わない。確認済みの観測と、近似・ゲーム上の簡略化を文で区別する。 |
| `lab_bench` `formula_lab` | 操作の記録・測定・注記を、何が起きたかが分かる文に。化学式ラボの「中核」「M1 近似」「未伝播」は日本語の説明に。内部のつながりの失敗は共通文に。 |
| `facility` `facility_data` `process_*` | 「ユニット」は「設備」、「定常解」は「定常状態」、「モック」は「仮の値」。計算結果の形式エラーは「計算結果を受け取れませんでした。「計算」を押し直してください。」（保存からの再開では直らないため、保存の共通文にしない）。 |
| `recovery_panel` `contactor_picker` | 化学の用語（滴定、段効率、等価段の高さ）は残し、説明を添える。入力例のプレースホルダに「例:」を付ける。 |
| `location_*` | 「未評価」「真の資源」「列挙比較」を、何を数えていないかの文に。調べた資源だけを供給に数えることを明示。 |
| `region*` `regional_inventory` | 開発者向けの語（Rust、LOD、M8/M9、Compatibility）を外す。操作説明は「操作：キー」の形に整理。売却の結果文は市場と輸出商で言い分ける。 |
| `legacy_challenge` `orders` `ledger` `sandbox_bar` `title` | 通貨は「銀」、「資金」は残高の見出しにだけ使う。品質の所見は敬体。「暫定のゲーム設定」は「ゲームのために設定した値」。 |
| `saved_text` | 保存される原文（`saved_text.gd` と Rust の `mod saved`）は変えず、表示側だけ書き直した。「M9」「M6 規約」を外した。 |
| `RUST_*` | 保存の不整合・座標・件数などプレイヤーが直せないものは共通文「データに問題が見つかりました。直前の保存から再開してください。」。保存データが新しすぎる／古すぎるものは「この保存データは、このバージョンでは開けません。」。プレイヤーが直せるものは「何が起きたか」と「どうすればよいか」。 |

## 3. 用語の統一表（現在 → 書き直し）

| 現在 | 書き直し |
|---|---|
| 真の資源の有無から供給を補いません。 | 調べていない資源は、供給に数えません。 |
| 候補の列挙比較です。全域の大域最適解ではありません。 | ここに挙げた候補地どうしの比較です。地域のすべての場所を調べたものではありません。 |
| 価格と道路は暫定の比較シナリオです。…未接続です。 | 価格と道路は、比較のために現在の状態で固定しています。 |
| NH3回収率は0〜1の有限数で指定してください。 | アンモニアの回収率は 0〜100% の範囲で指定してください。 |
| 保存形式が不正です（各種） | データに問題が見つかりました。直前の保存から再開してください。 |
| 経済の保存形式に対応していません。 | この保存データは、このバージョンでは開けません。 |
| 操作に失敗しました／操作できませんでした。 | この操作はいまはできません。 |
| 近似モデルを使用 | この結果には、近似を使った計算が含まれます。 |
| 溶解・結晶化・反応熱は未評価 | 溶解・結晶化・反応の熱は含めていません。 |
| 気体の反応はモデルの対象外 | 気体の反応は計算に含めていません。 |
| 濃厚溶液への外挿。定量値は信頼性の範囲外 | データのある範囲を超えた濃い溶液です。計算値は定量的には信頼できません。 |
| 簡略モデルによる推定／モデルの適用範囲外 | 簡単な計算による推定／簡略化した計算の対象外 |
| 暫定のゲーム設定／暫定シナリオ値 | ゲームのために設定した値 |
| 未知試料 A | 試料 A |
| 調査済み／評価できる既知の供給源 | 調べた（供給源） |
| 評価不可 | 算出できません |
| 紐付ける／関連付け | 結び付ける |
| テンプレート／派生テンプレート | 手順／新しい手順 |
| 手順をテンプレート保存 | 手順を保存 |
| ユニット | 設備 |
| 定常解を計算しました | 定常状態を計算しました |
| 表示検証用モック | 表示確認用の仮の値 |
| 輸送路／輸送リンク | 道路／輸送の経路 |
| 工業プラント（拠点種別） | 工場 |
| 累計受給 %d 資金 | 受け取った報酬の合計 %d 銀 |
| 資源知識（地図モード） | 資源の調査 |
| 品質：未検査／未測定 | 品質：まだ測っていません／まだ測っていません。 |
| 規模プリセット | 規模の一括設定 |
| 接続／接続元 | つなぐ／つなぐ元 |
| 試料採取を指示（2日） | 試料を採取（2 日） |
| 1日進める | 1 日進める |
| NH₃補給 | アンモニア補給 |
| 区切りの「 / 」（文中） | 「／」（見出しの空白保持が必要なものは変えていない。8 章） |

## 4. TODO(仮)

なし。意味が一覧から分からなかったキーは、ソースを読んで用途を確かめてから書いた。

## 5. 元に戻したもの（テスト・照合のため）

次は、書き直したあとで、テストが文言そのものに依存していると分かり、**元の文に戻した**キーです。文に問題があるわけではありません。コード側を直せば書き直せます。

| キー | 依存の内容 | 戻した文 |
|---|---|---|
| `legacy_challenge.quality_findings.bitter` `.hygroscopic` `.cloudy_when_dissolved` | 上流クレート（`chemifacta-challenge`）が研究ノートの保存データに書く所見の文と、同じ文かどうかを `challenge_smoke_test.gd:94` が確かめている。画面の所見は保存された原文と同じでなければならない | 「苦みがある。」「湿気を吸って固まりやすい。」「水に溶かすと濁る。」 |
| `location_study.construction_text.text` | `m14_smoke_test.gd:89` が `substr(0, 8)`／`substr(33, 4)` で文の位置を指定している | 元の文（「…に建てます。建設費 %s。」） |
| `regional_inventory.sell_export.dialog_dialog_text` | `sx1_smoke_test.gd:139` が `substr(6, 17)`／`substr(25, 21)` で位置を指定 | 元の文 |
| `regional_inventory.refresh.status_text_2` | `sx1_smoke_test.gd:162` が `substr(10, 13)` で位置を指定 | 元の文 |
| `RUST_RECOVERY_ERROR_ABSORBER_WATER` | 上流 `chemifacta-economy/src/regional.rs:34` のエラー文と**完全一致**で比べて「プレイヤーが対処できるエラー」かを決める（`economy_session.rs` `response`）。書き直すと共通文に置き換わってしまう | 元の文 |
| `regional_inventory.refresh.running` `.waiting` `.stopped` | 上流 `regional.rs:208-210` が返す日本語のラベルを、GDScript が辞書のキーとして照合している | 元の文（D の判断。書き直していない） |
| `research_notebook` の手法名の初期値（「pH測定」「分取-%03d」）、`RUST_NOTEBOOK_STAGE_*`、`RUST_INDUSTRY_ROUTE_*`、製法名 | 保存データ・研究の判定に使う | 元の文（書き直していない） |

**T2b の対応（2026-11-09）**：コード側を直し、次のとおり書き直し版にした。
| キー | 結果 |
|---|---|
| `location_study.construction_text.text` | 対応済み。「%s の工場を、東 %.2f km・南 %.2f km の地点に建てます。建設費 %s。」（`%s` の金額は `Bar.money` で「銀」を含むため、「銀」は 1 回。`m14_smoke_test.gd` が確かめる） |
| `regional_inventory.sell_export.dialog_dialog_text` `.refresh.status_text_2` | 対応済み（指定の文）。品目は化学式の下付き表示（Na₂CO₃）にした |
| `RUST_RECOVERY_ERROR_ABSORBER_WATER` | 対応済み。上流の文との一致ではなく、エラーの種類（`RegionalError::UnsupportedAbsorberWater`）からカタログの文を出す |
| `regional_inventory.refresh.running` `.waiting` `.stopped` | 照合をコード化した（9 章 2）。文言は「運転中」「原料待ち」「停止中」のまま |
| `legacy_challenge.quality_findings.*` | 未対応（指示どおり）。上流 `chemifacta-challenge` のキー化は後続の作業 |
| `research_notebook` の手法名の初期値、`RUST_NOTEBOOK_STAGE_*`、`RUST_INDUSTRY_ROUTE_*`、製法名 | 未対応（保存データ・判定に使う原文のため。変更なし） |

別の問題で文を短くしたもの：`formula_lab.build_workbench.hint` `.note` `build_footer.limits` `submit_formula.mass_note_text` `.mass_note_text_2`。長いと化学式ラボが 1280×720 の枠を超え、`smoke_test.gd`（M2-G）の画面内の確認が失敗したため。

## 6. 要レイアウト確認

1280×720 で確認したもの（`docs/text/screenshots/rewritten/`）は、はみ出しがなかったことを 8 章に書いた。次は、書き直しで元より長くなり、表示が切れる・折り返すおそれのあるものです。文の長さを優先して直すか、欄を広げるかはコード側の判断になります。**コードは変えていません**。

### 切れる・はみ出すおそれが比較的高いもの
| キー | 文 | 心配な理由 |
|---|---|---|
| `research_notebook.render_records.entry` | …%s／操作 %d 回 | 左パネルのボタン（312 px）。末尾が省略される |
| `recovery_panel.ready.text_2` | 例: 消石灰を過剰に加えて加熱すると、アンモニアのほとんどを回収できる | 入力欄（350 px）のプレースホルダ。入りきらず切れる。切れるなら「例: 」を外す |
| `lab_bench.render_log.warning_band_text` | △ 平衡は 25 °C で計算 ／ … | 元の約 2 倍。末尾省略表示（撮影した画面では 1 行に収まった） |
| `lab_bench.*` 状態欄（`build_header.text` ほか） | ✓ 課題・実験・研究ノートを保存しました | 状態欄は最小幅 184 px |
| `lab_bench.save_experiment.error_3/4` `transfer.error` `transfer.error_2` | 保存先の… | エラー欄は末尾省略（ツールチップに全文）。60 文字の目安を超える |
| `region_workspace.save_world.message_2〜4` | 約 40 文字 | `region.status` は末尾省略 |
| `location_study.build_ui.notice` | △ 数値はすべて、ゲーム上の仮の値です… | 1 行の `WarningLabel`（撮影した画面では収まった） |
| `location_study.build_sensitivity.label` | アンモニア（NH₃）単価の損益分岐 | グラフ上の見出しが約 2 倍 |
| `location_study.material_name.ammonia` `location_cost_chart.names.names_3` `RUST_INDUSTRY_MATERIAL_*` | アンモニア補給／二酸化炭素補給 ほか | 費用内訳グラフの凡例・狭い欄 |

### 折り返しで行数が増えるもの（高さの確認）
| 画面 | キー |
|---|---|
| 研究ノート | `build_ui.label_6`、`prediction_dialog.label`、`notice_text.*`（特に `no_kinetics`）、`record_dialog.aliquot` `.error_2`、`notebook_graph.get_tooltip.text`（77 文字） |
| 実験台・化学式ラボ | `build_bench.text`、`sync_heat_mode.*` と `build_operations.text_8`（注記 5 件）、`formula_lab.build_footer.limits` `.build_workbench.hint` `.note`、`render_selection.*` |
| 施設 | `build_ui.metric_warning`、`render_metrics.text_3` と `metrics_text`、`render_details.label_2`、`render_operating.text_3/5/13`、`show_balances.text_8`、`start_placing.text`、`build_ui.label_2`（切れる場合は「1〜4: 表示」に戻してよい） |
| アンモニア回収パネル | `ready.button_3`（蒸留して吸収瓶へ送る。中央列 330 px）、`ready.label_9`、`ready.lime` `.absorber_water`（左列 280 px） |
| 地域・地図 | `region_map.legend_text.text_2〜6`（凡例が 1〜2 行長い。撮影した画面では右パネルの凡例の末尾が切れていた。スクロール領域なので元の行数と同じなら問題ない）、`region.build_ui.label_3` `.surface_tooltip_text` `.label_4` |
| 研究課題 | `refresh.label_15`（80 文字超）、`render_report.text` `.text_2` |
| Rust の注記 | `RUST_INDUSTRY_COMPARISON_SUMMARY`（119 文字）、`RUST_INDUSTRY_NOTE_*` 5 件と `RUST_INDUSTRY_TOPOLOGY_SOURCE`（60〜69 文字）、`RUST_WORLD_NOTE_*` 4 件（61〜69 文字）、`RUST_LAB_ERROR_OPERATION_CONDITIONS`（66 文字） |

## 7. テストの結果と、文言に依存しているテスト

### `tools/test-godot.sh`
`saved_text.*` を元の文に戻した状態では**全スイートが成功**します（UI TEXT、T1 TEXT、M2-G、M5、M5.2、M6-UI、M8 DATA/VIEW、M9 PROCESS/VIEW、M9.1 SHUTDOWN 5 種、M10G、M12UI、S SANDBOX、M14、SX1、R1、R2）。`saved_text.*` を書き直した最終の状態では、1 か所だけ失敗します。

- **`game/tests/text_catalog_test.gd:58-67`**：「カタログは書き直し前の文言から始まる。表示側が保存原文と同じ」と確かめている（10 件の FAIL：`saved_text.recovery.method_titration` `challenge.inspection_notes` `challenge.procedure_notes` `process.method` `process.notes` `process.estimate_note`、工程の目的の `LAB` `PILOT` `INDUSTRY`、工程の注記行）。T1 のテストが「書き直さない前提」で書かれているため。書き直し後は、保存原文と**異なる**ことではなく、`SavedText.display(原文)` が `saved_text.*` の文言を返すことを確かめる形に直す必要がある。**このテストの更新を提案します**。更新するまで `test-godot.sh` は最初の失敗（`text_catalog_test.gd`）で止まる。

### `cargo test -p chemifacta-godot`（`test-godot.sh` には含まれない）
50 件中 3 件が失敗します（それ以外は成功）。

| テスト | 内容 |
|---|---|
| `translation::tests::catalogued_wording_matches_the_csv`（`translation.rs:259`） | `RUST_LAB_ERROR_SCENARIO_MISSING` の期待値が元の文「実験シナリオを先に読み込んでください。」。期待値を「実験台がまだ用意されていません。」に更新 |
| `process_session::tests::fanout_heat_pipes_missing_inputs_and_unknown_conditions_are_errors`（`process_session.rs:1271`） | エラー文に英語の "fanout" が含まれることを確かめている。`RUST_PROCESS_ERROR_FANOUT` から内部名を外したため。`segments(...)` を使った確認に直す |
| `process_session::tests::asynchronous_real_solve_and_invalid_json_propagate_owned_dtos`（`process_session.rs:1167`） | エラー文に "JSON" が含まれることを確かめている（`RUST_PROCESS_ERROR_JSON_FORMAT`）。同様に `source(key)` 経由の確認に直す |

### T2b の対応（2026-11-09）
すべて文言の直書き・位置指定（`substr`）をやめ、キー経由にした。`tools/test-godot.sh` 全スイートと `cargo test -p chemifacta-godot`（50 件）が成功。
| テスト | 変更 |
|---|---|
| `text_catalog_test.gd` `_check_saved_text` | `SavedText.display(原文)` が `saved_text.*` のカタログ文言（番号付きは `% 番号`、工程の目的は `% 規模の表示名`）を返すことを確かめる。規模コード（`LAB` など）が表示に出ないことも確かめる |
| `translation.rs` `catalogued_wording_matches_the_csv` | CSV の行を直接読んだ値と `source(key)` を比べる。`format_source` の結果は `segments(key)` から組み立てて比べる |
| `process_session.rs`（fanout・JSON） | `source("RUST_PROCESS_ERROR_FANOUT")`／`source("RUST_PROCESS_ERROR_JSON_FORMAT")` と比べる |
| `m14_smoke_test.gd:89` | テンプレートの 1 行目を `tr(key) % [製法, 東, 南, 金額]` で組み立て、確認文の先頭と一致すること、「銀」が 1 回であることを確かめる |
| `sx1_smoke_test.gd:139` `:162` | `tr(key) % [...]` で組み立てた文と完全一致 |
| `r1_smoke_test.gd:153`（追加で見つかったもの） | `substr(41, 11)` をやめ、`RUST_RECOVERY_ERROR_ABSORBER_WATER` と完全一致 |
| `location_test.gd:79`（追加で見つかったもの） | `substr(6, 11)` をやめ、`location_study.build_ui.notice` と完全一致 |
| `challenge_smoke_test.gd:94` | 変更なし（所見は保存原文と同じ文である必要があるため） |

ほかにも `substr` で文の一部を確かめるテストが約 25 か所ある（`challenge_smoke_test.gd`、`lab_smoke_test.gd`、`notebook_smoke_test.gd`、`process_view_test.gd` など）。現在の文では成功するが、文を書き換えると位置がずれて失敗する。今回は指示の範囲外のため残した。

## 8. 画面の確認

`docs/text/screenshots/after/` と同じ手順（`capture.gd`、`capture_sandbox.gd`、`location_capture.gd`、ほか各 `capture_*`）で、`docs/text/screenshots/rewritten/` に撮りました。このとき `saved_text.*` は書き直した文の状態です。

| 確認した画面 | 結果 |
|---|---|
| 化学式ラボ（`formula-lab`、`sulfate`、`error`、`undefined`） | 1280×720 に収まる。フッターの注記は 2 行。 |
| 実験台（`m51-*`） | 切れ・重なりなし。ボタン「ノートに記録」「手順を保存」「条件を 1 つ変えて再実験」は収まる。 |
| 研究ノート（`m52-*`） | 左パネルの記録のボタンは末尾が「…」で省略される（元から）。右パネルの注記は 2 行で収まる。 |
| 工程・施設（`m9-*`、`m81-*`） | 右パネル・下部の指標の行は収まる。「塩湖岸 / PILOT」と規模の選択肢に内部名 `PILOT` が出る（9 章の提案 1）。 |
| 地域（`m10g-*`） | 右パネルの凡例は末尾がスクロール領域で切れる（元と同じ行数）。 |
| 立地の比較（`m12ui-after`） | 注記・凡例は収まる。 |
| 発注・帳簿・タイトル・バー（`s-*`、`rw-*`） | 収まる。 |

**確認できていない画面**：アンモニア回収パネル（`recovery_panel`、R1 の画面）、工場建設ダイアログ、販売・借入のダイアログ、各エラー表示の実際の状態（撮影の手順が用意されていない、または状況を作る操作が必要）。これらは 6 章の一覧に載せ、実機での確認を残します。

## 9. コード変更の提案（コードは変えていない）

1. **規模の表示名**：規模の選択肢と「塩湖岸 / {規模}」に内部名 `LAB`/`PILOT`/`INDUSTRY` がそのまま出る（`facility.gd:386`、`:411`）。「研究室」「パイロット」「工場」に変換して表示する。`SavedText.display` の工程の目的（`process.purpose` の `%s`）も同じ。
2. **運転状態の照合**（`regional_inventory.gd:43`）：Rust が返す日本語の状態ラベルを文字列で照合している。状態コード（`running`/`waiting`/`stopped`）を返し、表示はカタログで引けば、「運転中」などを書き直せる。製法名（`method`）も同じ。
3. **「上流クレートのエラー文との完全一致」の廃止**（`economy_session.rs` `response`）：`RUST_RECOVERY_ERROR_ABSORBER_WATER` のように、上流のエラー文とカタログの文を比べて分類している。上流にエラーの種別コードを持たせると、文言を自由に書き直せる。
4. **上流クレートの日本語のカタログ化**（`docs/text/upstream-pending.json`）：品質所見（`chemifacta-challenge`）、帳簿の区分名、発注の依頼文、`data/economy/config.toml:3` の「暫定のゲーム設定」など。画面に出るが、まだ書き直せていない。
5. **英語の内部名が画面に出る箇所**：ポート名（`in`、`out`、`mother_liquor`）、`condition_label` の末尾（`wash_water_kg`）、`process_conditions.validate.error_4` の連結（`fuel_kg_h` など）、`show_balances` の警告文（Rust が英語で返す）。
6. **記録の操作名**（`research_notebook.operation_text`）：`beaker-1`、`balance` など生の ID が差し込まれる。表示名に変換する。恒温槽の温度なしの表示が「解除 K」になる箇所は文を分けて組み立てる。
7. **パイロットの実行ボタン**：`recovery_panel.ready.button_2`「運転条件を適用」が、条件の適用と運転の実行の 2 つのボタンに使われている。実行ボタンに別のキー（案：「パイロット運転を実行」）を作る。
8. **共通文にまとめた内部エラーの詳細**：画面の文だけでは原因が追えなくなったため、`NotebookWorkspace.failure()`、`world_session.rs`、`industry_session.rs` で元の詳細（キー名や英語の診断）を `push_warning`／`godot_warn!` に出す。
9. **見出しの区切り**：` / 地域`、` / 研究課題` などは先頭の空白を保つ必要があり、半角の「 / 」のまま。`View.label("CHEMIFACTA ／ 地域")` のようにコード側で組み立てるか、空白をなくす。「／」に揃えるのはコーディネーターの判断。
10. **ボタン名の統一**：「全体を保存」（施設・研究ノート・発注・研究課題）、「保存」（実験台）、「地域を保存」と、「読込」（研究ノートのみ「読み込み」だったものを「読込」に揃えた）。メッセージ側は「保存しました（第 N 日）。」に確定済みなので、ボタンも「保存」に揃える案がある。
11. **金額の単位**：施設の指標（設備・燃料・売上・差引）の金額に単位がない。「銀」と確認できれば足す。
12. **倉庫の表の見出し**（`regional_inventory.refresh.label_12`）：空白で桁を合わせている。`GridContainer` にする。
13. **`RUST_INDUSTRY_COMPARISON_SUMMARY` ほか**：回収率を `{:.3}`（0〜1）で出しつつ、入力エラーの文は 0〜100% と書いている。桁数指定を `{:.1}%`（値を 100 倍）にすると揃う。
14. **立地の比較の注記**「実際の地域・在庫の状態とは別」：コードは `synchronize_world(RegionWorkspace.session)` で実際の地域の状態を取り込んでいるように見える。実態と食い違う場合は文を直す（`location_study.build_ui.notice`）。
15. **`RUST_CHALLENGE_ERROR_CLAIM_INPUT`**：書式の例を文に埋めていたため書き直せなかったが、「提出する主張の指定が正しくありません。」にした。開発者向けで画面にはほぼ出ない。

### T2b の対応（2026-11-09）
| 項目 | 結果 |
|---|---|
| 1. 規模の表示名 | 対応済み。新キー `process_conditions.scale_name.lab/pilot/industry`（研究室・パイロット・工場）。`ProcessConditions.scale_name()` で、施設の規模の選択肢・「塩湖岸 ／ %s」・`SavedText.display` の工程の目的に使う。保存値（`LAB` など）は不変 |
| 2. 運転状態の照合 | 対応済み。Rust（`regional_view.rs`）が `status` に `running`/`waiting`/`stopped` を返し、GDScript は `regional_inventory.refresh.*` を引く。製法も `method_code`（`sulfate`/`ammonia`）を追加して照合に使う（地図・3D・倉庫）。`method` の日本語の値は互換のため残した（ビューの値で、保存データではない） |
| 3. エラーの分類 | 対応済み。`regional_error` がエラーの種類 `UnsupportedAbsorberWater` からカタログの文を返す（上流の表示文は使わない・比べない）。`response` の一覧はカタログ同士の比較だけになった。上流クレート `chemifacta-economy` の変更は不要だった（変更なし） |
| 4. ポート名 | 対応済み。`facility_data.port_name.*`（入口・出口・母液・熱・蒸気・製品・排液・蒸気（発生）・燃料）。一覧にないポート `recycle`（蒸発缶の循環の入口）は `TODO(仮) 循環の入口`。収支の画面の「系の出入りの流れ」の向き（in/out）もポート名で表示 |
| 4'. 収支の流れの種類（role） | 新たに見つかった英語の内部名。`facility.show_balances.role.*` を作った。`vapor`→蒸気（発生）、`product`→製品、`wash_water`→洗浄水、`bittern`→にがり。ほかは `TODO(仮)`：`fresh`（取水した鹹水）、`sludge`（沈殿物）、`early_solids`（先に析出した固体）、`wash_effluent`（洗浄の排液）、`fuel_and_oxygen`（燃料と空気）、`flue`（燃焼ガス）、`unprocessed_feed`（使われなかった鹹水） |
| 5. 条件名・単位の連結 | 対応済み。`process_conditions.validate.error_4` は施設の欄の見出し（例：「燃料の投入量 (kg/h)」）を連結。記録の条件名は `research_notebook.parameter_name.*` と「操作 %d ／ %s」（`step.N` は 1 から数える）。決められなかった表示名は `TODO(仮)`：`seconds`（時間）、`evaporation_fraction`（蒸発させる割合）、`power_w`（加熱の出力）、`mass_kg`（秤量して加えた質量）、`steam_ratio`（水蒸気の比）、`lime_ratio`（消石灰の倍率） |
| 6. 記録の操作名 | 対応済み。移す元・先、観察・混合、校正の計器を表示名に（`beaker-1`→「ビーカー 1」、試薬は実験台と同じ名前、`volume-meter`→「体積計」）。恒温槽の解除は「恒温槽を解除」 |
| 7. パイロットの実行ボタン | 対応済み。新キー `recovery_panel.ready.run_pilot`「パイロット運転を実行」 |
| 8. 回収率の桁 | 対応済み。`RUST_INDUSTRY_COMPARISON_SUMMARY` を `{:.1}%`（100 倍）に。`RUST_RECOVERY_PREDICTION_ESTIMATE` の不確かさにも「%」を付けた（値は元から百分率） |
| 9. 英語の診断 | 対応済み。収支の画面は、カタログの注記（`RUST_PROCESS_WARNING_UNCONFIRMED`）以外の英語の注意を `push_warning` に出し、画面には「計算上の注意があります（内容はこの画面では表示できません）。」（`facility.show_balances.warning`）。`RUST_PROCESS_WARNING_UNCONFIRMED` と `RUST_PROCESS_ERROR_JSON_FORMAT` から英語の差し込みを外し、詳細はログへ（`translation::diagnostic`、`godot_warn!`）。`world_session.rs`・`industry_session.rs` の `reason()` は、英語の上流エラーをログに出して共通文にする（日本語の上流文はそのまま） |
| 8（共通文の詳細） | 対応済み。`NotebookWorkspace.failure(message, detail)` が、共通文になる失敗の検査名（キー）をログに出す |
| 9（見出し）・10（ボタン） | 対応済み（10 章のコーディネーターの決定のとおり。D） |
| 11. 金額の単位 | 対応済み。`data/process/README.md` に工程の経済値は「ゲーム通貨」とあり、ゲームの通貨は銀のみのため「銀」「銀/h」を付けた（桁は変えていない。新キー `facility.money_text.total` `.per_hour`）。ただし工程の単価（製品 1/kg など）は地域経済の銀の価格とは別の仮の値で、値の水準はそろっていない |
| 12. 倉庫の表の見出し | 未対応（指示の範囲外） |
| 14. 立地の比較の注記 | 対応済み。`refresh()` はサンドボックスでは `synchronize_world` で実際の地域の写しを取り込み、比較は写しの上で行う（地域は変えない）。注記を指定の文にした |

## 10. コーディネーターに判断してほしい点

- **7 章のテスト更新**（`text_catalog_test.gd`、`translation.rs` ほか 2 件）の担当と時期。`saved_text.*` の書き直しを採用するなら、先にテストを直す必要があります。
- **区切りの「 / 」の統一**（9 章 9）、**「保存」「読込」のボタン名の統一**（10）。
- **「調べた」「調べていない」を、「調査済み」「未調査」の代わりに使う**ことの可否（「調べ済み」という語は使わない。地図の凡例の「灰：未調査」は残した）。
- 立地の比較の注記の実態との差（9 章 14）。

（10 章の 4 点は、T2b の指示でコーディネーターが決定済み。）

## 11. T2b：仕上げの記録（2026-11-09）

### 11.1 見出しの区切り・文中の区切り・ボタン名（D）
- 画面の見出しは `View.screen_title(parent, 題)` で「CHEMIFACTA／施設」の形に組み立てる（1 行・前後に空白なし。「／」は `research_notebook.screen_title.separator`）。見出しのキー（`facility.build_ui.label` ほか 7 件）は題だけにした（例：「施設」）。
- 文中の区切りは全角「 ／ 」（前後に半角スペース）に統一した（カタログ 80 件余り、コードの連結 9 か所。`RUST_ECONOMY_ERROR_FUNDS` と、その `translation.rs` のテストの期待値・例外一覧も合わせた）。
- 変えなかった「/」：量と単位の区切り（「温度 / K」「添加体積 / mL」、グラフの軸名）、単位の中の「/」（kg/h、銀/kg）、キーの組（Q/E）、化学式ラボの等幅の表の見出し（`formula_lab.build_elements.legend`、`build_workbench.label_3`。行と桁をそろえているため）、保存データの原文。
- ボタン名を「保存」「読込」に統一（施設・研究ノート・研究課題・発注・地域）。「先に「全体を保存」で保存してください。」も「先に「保存」で…」にした（ボタン名を指しているため）。

### 11.2 レイアウトの確認（G）
`tools/capture-t2b.sh`（`game/tests/capture_t2b.gd`）で、代表画面を 1280×720 と 1600×900 で撮り（`docs/text/screenshots/t2b/`。リポジトリには 1280×720 の 40 枚だけを残した。1600×900 は同じ配置の拡大で、容量のため削除）、表示中のすべての 1 行の文字（ラベル・ボタン・入力欄のプレースホルダ）が欄より広いか（「…」で切れる・はみ出す）と、スクロール外で画面の外にはみ出す部品を機械的に調べた（結果：`t2b-layout.json`）。プロジェクトの拡大方式（`canvas_items`、基準 1280×720）により、1600×900 は 1280×720 と同じ配置の拡大になる。

| 項目 | 見つかったこと | 対応 |
|---|---|---|
| `research_notebook.render_records.entry` | 記録のボタンの 3 行目（「… ／ 操作 6 回」）が切れていた（266 px / 232 px） | ボタンを折り返し表示にした（文は変えていない） |
| 記録の詳細の操作の行（`NotebookStep_*`） | 長い操作名が切れていた（元から） | 折り返し表示 |
| 実験台の試薬棚 | 「炭酸ナトリウム水溶液 ／ Na₂CO₃」などが切れていた（区切りを「 ／ 」にして広がった） | 折り返し表示 |
| `recovery_panel.ready.text_2`（プレースホルダ） | 446 px / 354 px で切れていた | 「例: 」を外し（決定済み）、研究ノートの列を残りの幅いっぱいに広げた。ツールチップにも全文。現在は 1280×720 で全文が入る |
| `lab_bench.render_log.warning_band_text`、状態欄、エラー欄（`save_experiment.error_3/4`、`transfer.error`、`.error_2`） | 切れなし（エラー欄はツールチップに全文） | なし |
| `region_workspace.save_world.message_2〜4`（地域の状態欄） | 切れなし | なし |
| `location_study.build_ui.notice` | 1 行に収まる | なし |
| 地図の凡例・倉庫・輸出のダイアログ・建設の確認・収支の画面・施設のポート | 切れなし（凡例は元と同じくスクロール領域） | なし |

**最終の結果：切れ・はみ出しは 0 件**。文を短くする必要がある箇所はない。

**確認できなかったもの**：立地の比較の費用内訳グラフと損益分岐の見出し（`location_study.build_sensitivity.label`、`location_cost_chart.names.*`、`RUST_INDUSTRY_MATERIAL_*`）。回収率を研究ノートの記録から予測できるようになるまで（R2 の仕様）グラフが出ず、撮影の手順に記録を用意する段取りがない。

### 11.3 新しく追加したキー
| キー | 文言 |
|---|---|
| `process_conditions.scale_name.lab` `.pilot` `.industry` | 研究室／パイロット／工場 |
| `facility_data.port_name.in` `.out` `.mother_liquor` `.heat` `.steam` `.product` `.waste` `.vapor` `.fuel` | 入口／出口／母液／熱／蒸気／製品／排液／蒸気（発生）／燃料 |
| `facility_data.port_name.recycle` | TODO(仮) 循環の入口 |
| `facility.show_balances.warning` | 計算上の注意があります（内容はこの画面では表示できません）。 |
| `facility.show_balances.role.*`（9 件） | 洗浄水、にがり、ほか TODO(仮) 7 件（9 章 T2b の 4'） |
| `facility.money_text.total` `.per_hour` | %s 銀／%s 銀/h |
| `research_notebook.parameter_name.*`（11 件） | 充填の高さ、段数、終点までの滴下量、取り除く溶媒量（水基準）、洗浄水、ほか TODO(仮) 6 件（9 章 T2b の 5） |
| `research_notebook.screen_title.separator` | ／ |
| `recovery_panel.ready.run_pilot` | パイロット運転を実行 |

既存キーで値を変えたもの（書き直しの維持以外）：`research_notebook.condition_label.text_5`（「操作 %d ／ %s」）、`research_notebook.operation_text.text_9`（「恒温槽を解除」）、`research_notebook.vessel_name.text_2`（「ビーカー %s」）、`facility.render_metrics.scale_label_text`（「塩湖岸 ／ %s」）、`facility.render_metrics.metrics_text`（金額の単位をコード側へ）、`facility.render_details.label_7`（「つなぐ元: %s ／ %s」）、`facility.render_operating.text_3` と `RUST_PROCESS_ERROR_FANOUT`（ポート名「out」→「出口」）、`RUST_PROCESS_ERROR_JSON_FORMAT`・`RUST_PROCESS_WARNING_UNCONFIRMED`（英語の差し込みを外した）。

### 11.4 残っていること
- `TODO(仮)` 14 件（上の表）。
- 施設の画面で、設備 ID（`u3`）・配管 ID（`p2`）・収支の表の「OK」が、そのまま表示される（指示の一覧になかったため未対応）。
- 試料のラベル「未知試料 A」（上流 `chemifacta-lab`）。
- 9 章 4（上流クレートの日本語のカタログ化）、12（倉庫の表の見出し）。
- 7 章の末尾の、位置指定（`substr`）で文の一部を確かめる残りのテスト。


### 11.4 コーディネーターの確定（2026-11-09）
TODO(仮) 14 件はコーディネーターが確定した（`facility.show_balances.role.*` 7 件、`facility_data.port_name.recycle`「循環（戻り）」、`research_notebook.parameter_name.*` 6 件）。`docs/text/screenshots/rewritten/` は T2b の撮影に置き換わったため削除した。

### 11.5 T3 の対応（2026-11-09）
11.4 の残課題のうち、施設の収支表の設備 ID と「OK」（設備の 3D ラベル名＋種類ごとの番号「蒸発缶 2」、判定は「一致」「不一致」。新キー `facility.show_balances.unit_name` `.unit_closes` `.unit_open`）、試料のラベル「未知試料 A」（上流はコード `sample-a`）、9 章 4（上流クレートの日本語）は T3 で対応した。詳細は [validation.md](validation.md) の 3・8・11 章。配管 ID（`p2`）・倉庫の表の見出し（9 章 12）は T3 の範囲外で残っている。
