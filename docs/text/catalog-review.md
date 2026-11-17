# 文言カタログ・レビュー一覧

編集元は `game/text/ja.csv`（Godot 翻訳 CSV、`keys,ja`）です。この一覧は `python3 tools/update-text-review.py` で再生成します（手で編集しない）。

T1 は現在の文言を移しただけで、文章の書き直し・レイアウト変更は行っていません。

書き直すときの注意：
- GDScript の差し込み `%s` `%d` `%.2f` は **順番どおり** に埋まります。順番・個数・精度指定・`%%` を変えないでください。
- Rust（`RUST_*`）の差し込み `{}` `{:.2}` は順番どおり、`{name}` は名前で埋まります。順番・個数を変えないでください。数値の桁数（`:.2` 等）はコード側で決まっていて、カタログで変えても効きません。`python3 tools/check-ui-text.py` が差し込みの不一致を検出します。
- 改行・先頭末尾の空白も表示に使われます（文をつないで1行にする箇所があります）。
- `RUST_*` の文言は Rust のビルド時に埋め込まれます。書き換えたら `tools/build-godot.sh`（`tools/test-godot.sh`）で再ビルドしてください。
- `saved_text.*` は保存データの原文に対応する表示です（節の説明を参照）。

実装と検証の詳細は [実装・検証メモ](validation.md) を参照してください。プレイヤーが入力した自由文・保存データは翻訳対象にしません。

全 **2090 キー**（GDScript 1737、Rust 353）。番号・汎用名だけで用途が分からないキー名：845 件（改名は今後の課題。validation.md 参照）。

| 節（キー接頭辞） | 画面・部品 | 件数 |
|---|---|---:|
| [`contactor_picker`](#contactor_picker) | 接触塔の選択（アンモニア回収パネル・立地の比較の部品） | 10 |
| [`facility`](#facility) | 施設（工程の配置・運転条件・計算結果） | 127 |
| [`facility_data`](#facility_data) | 施設：工程データの表示名・既定値 | 67 |
| [`facility_presentation`](#facility_presentation) | 施設：3D 表示の注記 | 2 |
| [`facility_world`](#facility_world) | 施設：3D 現場の設備名 | 8 |
| [`factory_operation`](#factory_operation) | factory_operation | 30 |
| [`formula_lab`](#formula_lab) | 化学式ラボ | 36 |
| [`guide_panel`](#guide_panel) | guide_panel | 14 |
| [`institution`](#institution) | institution | 9 |
| [`lab_bench`](#lab_bench) | 実験台 | 192 |
| [`ledger`](#ledger) | 帳簿 | 42 |
| [`legacy_challenge`](#legacy_challenge) | 研究課題（塩湖の依頼） | 52 |
| [`location_cost_chart`](#location_cost_chart) | 立地の比較：費用の内訳グラフ | 6 |
| [`location_map`](#location_map) | 立地の比較：候補地の地図 | 13 |
| [`location_price_chart`](#location_price_chart) | 立地の比較：価格グラフ | 1 |
| [`location_study`](#location_study) | 立地の比較 | 108 |
| [`mine`](#mine) | mine | 30 |
| [`notebook_bench`](#notebook_bench) | 実験台から研究ノートへの記録フォーム | 37 |
| [`notebook_graph`](#notebook_graph) | 研究ノート：比較グラフ | 13 |
| [`notebook_workspace`](#notebook_workspace) | 研究ノートの保存・読込（エラー表示） | 29 |
| [`orders`](#orders) | 発注 | 23 |
| [`planet`](#planet) | 惑星（地図・地域パネル・別の地域へ送る・輸送中の荷） | 87 |
| [`process_conditions`](#process_conditions) | 施設：運転条件の入力 | 11 |
| [`process_runner`](#process_runner) | 施設：工程計算の実行状態 | 3 |
| [`recovery_panel`](#recovery_panel) | アンモニア回収パネル（研究ノート・立地の比較から開く） | 86 |
| [`region`](#region) | 地域（3D 画面・調査・保存） | 57 |
| [`region_map`](#region_map) | 地図（地形・地質・水系・資源・都市・環境） | 74 |
| [`region_workspace`](#region_workspace) | 地域の保存・読込（エラー表示） | 8 |
| [`region_world`](#region_world) | 地域：3D 現場のラベル | 11 |
| [`regional_inventory`](#regional_inventory) | 地域の在庫・販売 | 83 |
| [`research_notebook`](#research_notebook) | 研究ノート | 258 |
| [`sandbox_bar`](#sandbox_bar) | 上部バー（資金・日付・画面の切り替え） | 19 |
| [`sandbox_workspace`](#sandbox_workspace) | サンドボックスの保存・読込 | 1 |
| [`saved_text`](#saved_text) | 保存データに書き込まれる自動生成の文（研究ノートの記録・手順名・帳簿の摘要） | 76 |
| [`sulfuric_panel`](#sulfuric_panel) | sulfuric_panel | 67 |
| [`title`](#title) | タイトル | 8 |
| [`transport`](#transport) | transport | 37 |
| [`workspace_archive`](#workspace_archive) | 保存データの読込（エラー表示） | 2 |
| [`RUST_CHALLENGE`](#rust_challenge) | 研究課題（Rust） | 14 |
| [`RUST_COMMON`](#rust_common) | 共通（Rust） | 4 |
| [`RUST_ECONOMY`](#rust_economy) | サンドボックスの経済（Rust） | 30 |
| [`RUST_ENVIRONMENT`](#rust_environment) | 環境（Rust） | 1 |
| [`RUST_INDUSTRY`](#rust_industry) | 立地の比較（Rust） | 60 |
| [`RUST_LAB`](#rust_lab) | 実験台（Rust） | 59 |
| [`RUST_NOTEBOOK`](#rust_notebook) | 研究ノート（Rust） | 21 |
| [`RUST_PLANET`](#rust_planet) | 惑星（Rust） | 13 |
| [`RUST_PREHEATER`](#rust_preheater) | RUST_PREHEATER（Rust） | 1 |
| [`RUST_PROCESS`](#rust_process) | 工程計算（Rust） | 43 |
| [`RUST_RECOVERY`](#rust_recovery) | アンモニア回収（Rust） | 14 |
| [`RUST_REGION`](#rust_region) | RUST_REGION（Rust） | 2 |
| [`RUST_REGIONAL`](#rust_regional) | 地域の在庫・物流（Rust） | 19 |
| [`RUST_SULFURIC`](#rust_sulfuric) | RUST_SULFURIC（Rust） | 1 |
| [`RUST_WORLD`](#rust_world) | 地域・調査（Rust） | 71 |

## contactor_picker

画面・部品：接触塔の選択（アンモニア回収パネル・立地の比較の部品）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `contactor_picker.labels.labels` | 既定の条件（記録なし） | `game/scripts/contactor_picker.gd:7`<br>`game/scripts/contactor_picker.gd:28` | 表示文（`LABELS`） | なし |
| `contactor_picker.labels.labels_2` | 穴あき棚段 | `game/scripts/contactor_picker.gd:7`<br>`game/scripts/contactor_picker.gd:24` | 表示文（`LABELS`） | なし |
| `contactor_picker.labels.labels_3` | 泡鐘棚段 | `game/scripts/contactor_picker.gd:7`<br>`game/scripts/contactor_picker.gd:25` | 表示文（`LABELS`） | なし |
| `contactor_picker.labels.labels_4` | 充填塔 | `game/scripts/contactor_picker.gd:7` | 表示文（`LABELS`） | なし |
| `contactor_picker.descriptions.descriptions` | 穴をあけた板を何段も重ねた塔です。安く作れます。 | `game/scripts/contactor_picker.gd:10` | 表示文（`DESCRIPTIONS`） | なし |
| `contactor_picker.descriptions.descriptions_2` | 板の穴に鐘形のふたをかぶせた塔です。高価ですが、気体と液体がよく触れ合います。 | `game/scripts/contactor_picker.gd:10` | 表示文（`DESCRIPTIONS`） | なし |
| `contactor_picker.descriptions.descriptions_3` | コークスや陶器のかけらを詰めた塔です。腐食に強いのが特徴です。 | `game/scripts/contactor_picker.gd:10` | 表示文（`DESCRIPTIONS`） | なし |
| `contactor_picker.design_text.text` | 充填塔<br>充填の高さ %.1f m | `game/scripts/contactor_picker.gd:27` | 表示文（`design_text`） | `%.1f` ← `float(value.Packed.height_m)` |
| `contactor_picker.ready.option` | 塔の形式 | `game/scripts/contactor_picker.gd:31` | 表示文（`_ready`） | なし |
| `contactor_picker.render.height_caption_text` | 充填の高さ %.1f m | `game/scripts/contactor_picker.gd:62` | ラベル・本文（`_render`） | `%.1f` ← `height.value` |

## facility

画面・部品：施設（工程の配置・運転条件・計算結果）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `facility.overlays.normal` | 通常 | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.overlays.flow` | 物質流 | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.overlays.temperature` | 温度 | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.overlays.energy` | エネルギー | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.build_ui.label` | 施設 | `game/scripts/facility.gd:60` | 表示文（`_build_ui`） | なし |
| `facility.build_ui.button` | アンモニアの回収 | `game/scripts/facility.gd:64` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.scale_label` | 塩湖岸 ／ パイロット | `game/scripts/facility.gd:67` | ラベル・本文（`_build_ui`） | なし |
| `facility.build_ui.button_2` | 斜め | `game/scripts/facility.gd:75` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_3` | 真上 | `game/scripts/facility.gd:76` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_4` | グリッド | `game/scripts/facility.gd:77` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_5` | 計算 | `game/scripts/facility.gd:81` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_6` | ノートに記録 | `game/scripts/facility.gd:83` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_7` | 標準配置 | `game/scripts/facility.gd:85` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_8` | 収支 | `game/scripts/facility.gd:86` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_9` | 市場で売る | `game/scripts/facility.gd:87`<br>`game/scripts/facility.gd:554`<br>`game/scripts/facility.gd:557` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.right` | 運転情報 | `game/scripts/facility.gd:112` | 表示文（`_build_ui`） | なし |
| `facility.build_ui.build_panel` | 配置・接続 | `game/scripts/facility.gd:129` | 表示文（`_build_ui`） | なし |
| `facility.build_ui.button_10` | 配置 | `game/scripts/facility.gd:137` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_11` | 選択 ／ Esc | `game/scripts/facility.gd:138` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_12` | 回転 R | `game/scripts/facility.gd:139` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_13` | 削除 Del | `game/scripts/facility.gd:140` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_14` | 配管をつなぐ | `game/scripts/facility.gd:141` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_15` | 保存 | `game/scripts/facility.gd:143` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.button_16` | 読込 | `game/scripts/facility.gd:144` | ボタン（`_build_ui`） | なし |
| `facility.build_ui.metric_warning` | △ 熱物性・設備の係数・経済は、実測で校正していない近似です。実際の工場の性能を保証するものではありません。 | `game/scripts/facility.gd:148` | ラベル・本文（`_build_ui`） | なし |
| `facility.build_ui.status` | 設備を選ぶと詳細が表示されます。ポートを押すと配管をつなげます。 | `game/scripts/facility.gd:150` | ラベル・本文（`_build_ui`） | なし |
| `facility.build_ui.label_2` | WASD ／ 左・中ドラッグ: 移動   ホイール: ズーム   Q/E ／ 右ドラッグ: 回転   右ドラッグ上下 ／ PgUp・PgDn: 傾き   1〜4: 表示切り替え | `game/scripts/facility.gd:152` | ラベル・本文（`_build_ui`） | なし |
| `facility.render_legend.label` | 凡例 ／  | `game/scripts/facility.gd:177` | ラベル・本文（`_render_legend`） | なし |
| `facility.render_legend.label_2` | 形で工程を見分けます<br>青緑: 入口 ／ 黄緑: 出口<br>橙: 燃料（量は運転条件で設定） | `game/scripts/facility.gd:180` | ラベル・本文（`_render_legend`） | なし |
| `facility.render_legend.text` | 鹹水 | `game/scripts/facility.gd:182` | 表示文（`_render_legend`） | なし |
| `facility.render_legend.text_2` | 塩結晶 | `game/scripts/facility.gd:182` | 表示文（`_render_legend`） | なし |
| `facility.render_legend.text_3` | 水 | `game/scripts/facility.gd:182` | 表示文（`_render_legend`） | なし |
| `facility.render_legend.text_4` | 母液・にがり | `game/scripts/facility.gd:182` | 表示文（`_render_legend`） | なし |
| `facility.render_legend.label_3` | 太さ: 流量の相対値（最大の流れが基準）<br>破線: 流量 0、または未計算<br>色: 流れの種類<br>主成分は配管の欄に表示 ／ 矢印: 流れの向き | `game/scripts/facility.gd:186` | ラベル・本文（`_render_legend`） | なし |
| `facility.render_legend.label_4` | ━▶ 燃料・熱 (kW) | `game/scripts/facility.gd:193` | ラベル・本文（`_render_legend`） | なし |
| `facility.render_legend.label_5` | 橙の設備: 燃料で加熱する設備<br>燃焼排気と廃熱も収支に含めています。<br>熱配管は計算に含めていません。 | `game/scripts/facility.gd:196` | ラベル・本文（`_render_legend`） | なし |
| `facility.render_details.label` | 設備を選んでいません | `game/scripts/facility.gd:203` | ラベル・本文（`_render_details`） | なし |
| `facility.render_details.label_2` | 現場の設備をクリックすると、詳細が表示されます。<br>下の一覧から設備を選んで配置できます。<br>標準配置は、前処理を含む 11 設備です。<br><br>区画: 210 × 300 m<br>グリッド: 10 m<br><br>配置できるのは、湖と遠景を除いた平地だけです。 | `game/scripts/facility.gd:204` | ラベル・本文（`_render_details`） | なし |
| `facility.render_details.label_3` | %s ／ %.0f, %.0f m<br>向き: %d° | `game/scripts/facility.gd:209` | ラベル・本文（`_render_details`） | `%s`, `%.0f`, `%.0f`, `%d` ← `[unit.id,unit.x,unit.z,unit.rotation]` |
| `facility.render_details.label_4` | 状態:  | `game/scripts/facility.gd:211` | ラベル・本文（`_render_details`） | なし |
| `facility.render_details.label_5` | 未計算 | `game/scripts/facility.gd:211`<br>`game/scripts/facility.gd:230` | ラベル・本文（`_render_details`） | なし |
| `facility.render_details.label_6` | ポート（向きと種類） | `game/scripts/facility.gd:215` | ラベル・本文（`_render_details`） | なし |
| `facility.render_details.label_7` | つなぐ元: %s ／ %s<br>入口ポートを押すとつながります | `game/scripts/facility.gd:217` | ラベル・本文（`_render_details`） | `%s`, `%s` ← `[_unit_name(pending_port.unit),Data.port_name(pending_port.port)]` |
| `facility.render_details.text` |  [熱] | `game/scripts/facility.gd:220` | 表示文（`_render_details`） | なし |
| `facility.render_details.text_2` |  [物質] | `game/scripts/facility.gd:220` | 表示文（`_render_details`） | なし |
| `facility.render_details.label_8` | つながっている配管 | `game/scripts/facility.gd:222` | ラベル・本文（`_render_details`） | なし |
| `facility.render_details.text_3` | <br>主成分:  | `game/scripts/facility.gd:237` | 表示文（`_render_details`） | なし |
| `facility.render_details.button` | 配管 %s を外す | `game/scripts/facility.gd:239` | ボタン（`_render_details`） | `%s` ← `pipe.id` |
| `facility.set_overlay.text` | 表示:  | `game/scripts/facility.gd:246` | 操作結果の表示（`set_overlay`） | なし |
| `facility.layout_changed.status_text` | 配置を変えました。「計算」を押して、工程を計算し直してください。 | `game/scripts/facility.gd:263` | 操作結果の表示（`_layout_changed`） | なし |
| `facility.result.text` | この操作はいまはできません。 | `game/scripts/facility.gd:267` | エラー表示（`_result`） | なし |
| `facility.start_placing.text` | を配置します。平地をクリックしてください（R で回転、Esc で終了）。 | `game/scripts/facility.gd:283` | 操作結果の表示（`start_placing`） | なし |
| `facility.cancel_tool.status_text` | 選択に戻りました。 | `game/scripts/facility.gd:290` | 操作結果の表示（`cancel_tool`） | なし |
| `facility.rotate_selected.status_text` | 配置の向き: %d° | `game/scripts/facility.gd:295` | 操作結果の表示（`rotate_selected`） | `%d` ← `placement_rotation` |
| `facility.rotate_selected.text` | 設備を 90° 回転しました。 | `game/scripts/facility.gd:296` | 操作結果の表示（`rotate_selected`） | なし |
| `facility.delete_selected.text` | 設備と、つながっていた配管を削除しました。 | `game/scripts/facility.gd:302` | 操作結果の表示（`delete_selected`） | なし |
| `facility.start_connection.status_text` | つなぐ元の設備を選び、右の欄の出口ポートを押してください。 | `game/scripts/facility.gd:315` | 操作結果の表示（`start_connection`） | なし |
| `facility.port_clicked.status_text` | つなぐ先の設備を選び、入口ポートを押してください。 | `game/scripts/facility.gd:323` | 操作結果の表示（`port_clicked`） | なし |
| `facility.port_clicked.text` | 出口と入口をつなぎました。 | `game/scripts/facility.gd:326` | 操作結果の表示（`port_clicked`） | なし |
| `facility.port_clicked.status_text_2` | 先に、つなぐ元の出口ポートを押してください。 | `game/scripts/facility.gd:330` | 操作結果の表示（`port_clicked`） | なし |
| `facility.remove_pipe.text` | 配管を外しました。 | `game/scripts/facility.gd:336` | 操作結果の表示（`remove_pipe`） | なし |
| `facility.save_layout.text` | ✓ 実験・研究ノート・施設の配置・運転条件をまとめて保存しました。 | `game/scripts/facility.gd:340` | 操作結果の表示（`save_layout`） | なし |
| `facility.load_layout.text` | ✓ 保存から再開しました。 | `game/scripts/facility.gd:343` | 操作結果の表示（`load_layout`） | なし |
| `facility.viewport_input.text` | 設備を配置しました。 | `game/scripts/facility.gd:364` | 操作結果の表示（`_viewport_input`） | なし |
| `facility.process.status_text` | 計算中に条件が変わりました。「計算」を押し直してください。 | `game/scripts/facility.gd:376` | 操作結果の表示（`_process`） | なし |
| `facility.process.text` | ✓ 定常状態を計算しました。 | `game/scripts/facility.gd:377` | 操作結果の表示（`_process`） | なし |
| `facility.render_metrics.source_label_text` | △ 表示確認用の仮の値 | `game/scripts/facility.gd:397` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.text` | 工程の計算結果を表示中 | `game/scripts/facility.gd:397` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.text_2` | 未計算（「計算」で実行） | `game/scripts/facility.gd:397` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.source_note_text` | 流量・温度・指標は仮の値です。<br>物質収支・熱収支は計算していません。 | `game/scripts/facility.gd:399` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.text_3` | 塩水の性質はピツァー式で推算、熱は一定の比熱・蒸発熱で近似<br>表示値は計算結果です。実測値ではありません。 | `game/scripts/facility.gd:399` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.scale_label_text` | 塩湖岸 ／ %s | `game/scripts/facility.gd:400` | ラベル・本文（`_render_metrics`） | `%s` ← `Data.Conditions.scale_name(data.settings().scale)` |
| `facility.render_metrics.text_4` | △ 表示用の仮の値 | `game/scripts/facility.gd:404` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.text_5` | 未計算 | `game/scripts/facility.gd:404` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.text_6` |   &#124;  %d 設備 ／ %d 配管  &#124;  配置や条件を変えたら「計算」 | `game/scripts/facility.gd:404` | ラベル・本文（`_render_metrics`） | `%d`, `%d` ← `[data.layout.units.size(), data.layout.pipes.size()]` |
| `facility.render_metrics.metrics_text` | 製品 %.4f kg/h  NaCl換算の純度 %s  収率 %s  &#124; %s  燃料 %.4f kg/h・%.2f kW  比エネルギー %s MJ/kg<br>排出 kg/h: にがり %.4f ／ 排水 %.4f ／ CO₂ %.4f  &#124; △ 経済は概算: 設備 %s  燃料 %s  売上 %s  差引 %s（設備の償却は含まず） | `game/scripts/facility.gd:409` | ラベル・本文（`_render_metrics`） | `%.4f`, `%s`, `%s`, `%s`, `%.4f`, `%.2f`, `%s`, `%.4f`, `%.4f`, `%.4f`, `%s`, `%s`, `%s`, `%s` ← `[totals.product_kg_h, _percent(totals.get("purity")), _percent(totals.get("recovery")), tr("facility.render_metrics.text_7") if balance.get("closes", false) else tr("facility.render_metrics.text_8"), totals.fuel_kg_h, totals.fuel_kw, "—" if energy == null else "%.2f" % float(energy), totals.purge_kg_h, totals.wastewater_kg_h, totals.co2_kg_h, tr("facility.money_text.total") % Bar.grouped("%.1f" % float(totals.equipment_cost)), _money_per_hour(totals.fuel_cost_h), _money_per_hour(totals.get("revenue_h")), _money_per_hour(totals.get("margin_h"))]` |
| `facility.render_metrics.text_7` | 収支が合っています（簡易式の範囲） | `game/scripts/facility.gd:409` | ラベル・本文（`_render_metrics`） | なし |
| `facility.render_metrics.text_8` | 収支は未確認 | `game/scripts/facility.gd:409` | ラベル・本文（`_render_metrics`） | なし |
| `facility.value_text.text` | 未算出 | `game/scripts/facility.gd:416`<br>`game/scripts/facility.gd:420` | 表示文（`_money_per_hour`） | なし |
| `facility.money_text.total` | %s 銀 | `game/scripts/facility.gd:409` | ラベル・本文（`_render_metrics`） | `%s` ← `[totals.product_kg_h, _percent(totals.get("purity")), _percent(totals.get("recovery")), tr("facility.render_metrics.text_7") if balance.get("closes", false) else tr("facility.render_metrics.text_8"), totals.fuel_kg_h, totals.fuel_kw, "—" if energy == null else "%.2f" % float(energy), totals.purge_kg_h, totals.wastewater_kg_h, totals.co2_kg_h, tr("facility.money_text.total") % Bar.grouped("%.1f" % float(totals.equipment_cost)), _money_per_hour(totals.fuel_cost_h), _money_per_hour(totals.get("revenue_h")), _money_per_hour(totals.get("margin_h"))]` |
| `facility.money_text.per_hour` | %s 銀/h | `game/scripts/facility.gd:416` | 表示文（`_money_per_hour`） | `%s` ← `Bar.grouped("` |
| `facility.render_operating.label` | 運転条件（変更後は「計算」） | `game/scripts/facility.gd:425` | ラベル・本文（`_render_operating`） | なし |
| `facility.render_operating.option` | 規模の一括設定（全設備） | `game/scripts/facility.gd:426` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text` | 規模を変え、面積・供給量・燃料を相似則で合わせました。「計算」を押してください。 | `game/scripts/facility.gd:432` | 操作結果の表示（`_render_operating`） | なし |
| `facility.render_operating.text_2` | 母液のパージ率 | `game/scripts/facility.gd:437`<br>`game/scripts/process_conditions.gd:10` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_3` | 「出口」ポートは循環に戻り、にがりは系の外へ出ます。割合を増やすと、純度と回収率が変わります。 | `game/scripts/facility.gd:438` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_4` | 洗浄水の量 (kg/h) | `game/scripts/facility.gd:440`<br>`game/scripts/process_conditions.gd:9` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_5` | 洗浄水が結晶に触れて溶かす分も計算します。洗浄水と排液も、系の外の収支に含めます。 | `game/scripts/facility.gd:441` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_6` | 伝熱面積 (m²) | `game/scripts/facility.gd:443`<br>`game/scripts/process_conditions.gd:7` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.option_2` | 燃料（完全燃焼として扱う代表組成） | `game/scripts/facility.gd:444` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_7` | 薪 | `game/scripts/facility.gd:445` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_8` | 木炭 | `game/scripts/facility.gd:445` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_9` | 石炭 | `game/scripts/facility.gd:445` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_10` | 燃料の投入量 (kg/h) | `game/scripts/facility.gd:450`<br>`game/scripts/process_conditions.gd:8` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_11` | 水を除く割合の上限 | `game/scripts/facility.gd:452`<br>`game/scripts/process_conditions.gd:8` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_12` | 結晶に付いて残る母液の割合 | `game/scripts/facility.gd:454`<br>`game/scripts/process_conditions.gd:9` | 表示文（`_render_operating`） | なし |
| `facility.render_operating.text_13` | 標準の鹹水に含まれる水の量: %.4f kg/h<br>組成は、主要な成分だけに絞った標準海水です。この惑星の塩湖で測った値ではありません。 | `game/scripts/facility.gd:456` | 表示文（`_render_operating`） | `%.4f` ← `float(data.settings().fresh_water_kg_h))` |
| `facility.render_operating.text_14` | 温度 25 ℃の標準設定です。核生成・粒径・沈降の係数は、実測で校正していません。 | `game/scripts/facility.gd:458` | 表示文（`_render_operating`） | なし |
| `facility.condition_changed.text` | 条件を変えました。「計算」を押して、結果を確かめてください。 | `game/scripts/facility.gd:486` | 操作結果の表示（`_condition_changed`） | なし |
| `facility.calculate_process.status_text` | 定常状態を計算しています…（その間も操作できます） | `game/scripts/facility.gd:512` | 操作結果の表示（`calculate_process`） | なし |
| `facility.record_process.text` | ✓ 計算結果を研究ノートに記録しました（実測ではなく、校正もしていません）。 | `game/scripts/facility.gd:517` | 操作結果の表示（`record_process`） | なし |
| `facility.sell_market.dialog_dialog_text` | %s %s を %s の市場で売ります。推定価格 %s（品質 %s）。輸送に %d 日かかります。 | `game/scripts/facility.gd:556` | 確認ダイアログの本文（`sell_market`） | `%s`, `%s`, `%s`, `%s`, `%s`, `%d` ← `[quote.component, Bar.mass_text(float(quote.mass_kg.value)), RegionWorkspace.city_name(1), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value) * 100), int(quote.transport_days)]` |
| `facility.sell_market.button` | やめる | `game/scripts/facility.gd:558` | ラベル・本文（`sell_market`） | なし |
| `facility.market_result.status_text` | %s %s を %sで売りました。 | `game/scripts/facility.gd:572` | 操作結果の表示（`_market_result`） | `%s`, `%s`, `%s` ← `[sale.component, Bar.mass_text(float(sale.mass_kg)), Bar.money(int(sale.amount))]` |
| `facility.show_balances.dialog_title` | 工程収支（計算結果の検査） | `game/scripts/facility.gd:577` | ダイアログの題（`show_balances`） | なし |
| `facility.show_balances.text` | まだ計算していません。「計算」を押してください。 | `game/scripts/facility.gd:579` | 表示文（`show_balances`） | なし |
| `facility.show_balances.text_2` | 反復回数: %d ／ 規格化した残差: %s（1 以下で収束）<br> | `game/scripts/facility.gd:582` | 表示文（`show_balances`） | `%d`, `%s` ← `[report.get("iterations",0),_scientific(float(report.get("residual",0)))]` |
| `facility.show_balances.text_3` | 系全体:  | `game/scripts/facility.gd:584` | 表示文（`show_balances`） | なし |
| `facility.show_balances.text_4` | 収支が合っています（簡易式の範囲） | `game/scripts/facility.gd:584` | 表示文（`show_balances`） | なし |
| `facility.show_balances.text_5` | 未確認 | `game/scripts/facility.gd:584` | 表示文（`show_balances`） | なし |
| `facility.show_balances.text_6` | 質量の差 %s kg/s   熱の差 %s W   電荷の差 %s C/s<br>元素ごとの差 (mol/s): %s<br><br> | `game/scripts/facility.gd:585` | 表示文（`show_balances`） | `%s`, `%s`, `%s`, `%s` ← `[_scientific(float(balance.get("mass_residual_kg_s",0))),_scientific(float(balance.get("energy_residual_w",0))),_scientific(float(balance.get("charge_residual_c_s",0))),_element_residuals(balance.get("element_residual_mol_s",{}))]` |
| `facility.show_balances.text_7` | 設備別: 収支 ／ 質量の差 kg/s ／ 熱の差 W<br> | `game/scripts/facility.gd:586` | 表示文（`show_balances`） | なし |
| `facility.show_balances.text_8` | <br>系の出入りの流れ（燃焼と洗浄水を含む）: 流量 kg/h ／ 温度 ℃<br> | `game/scripts/facility.gd:590` | 表示文（`show_balances`） | なし |
| `facility.show_balances.text_9` | 近似と制限:<br> | `game/scripts/facility.gd:606` | 表示文（`show_balances`） | なし |
| `facility.show_balances.warning` | 計算上の注意があります（内容はこの画面では表示できません）。 | `game/scripts/facility.gd:605` | 表示文（`show_balances`） | なし |
| `facility.show_balances.unit_name` | %s %d | `game/scripts/facility.gd:642` | 表示文（`_balance_unit_name`） | `%s`, `%d` ← `[tr("facility_world.build_unit." + str(unit.type)), number]` |
| `facility.show_balances.unit_closes` | 一致 | `game/scripts/facility.gd:589` | 表示文（`show_balances`） | なし |
| `facility.show_balances.unit_open` | 不一致 | `game/scripts/facility.gd:589` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.fresh` | 取水した鹹水 | `game/scripts/facility.gd:621` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.wash_water` | 洗浄水 | `game/scripts/facility.gd:621` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.sludge` | 沈殿物 | `game/scripts/facility.gd:622` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.wash_effluent` | 洗浄の排液 | `game/scripts/facility.gd:623` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.bittern` | にがり | `game/scripts/facility.gd:624` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.early_solids` | 先に析出した固体 | `game/scripts/facility.gd:622` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.fuel_and_oxygen` | 燃料と空気 | `game/scripts/facility.gd:625` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.flue` | 燃焼ガス | `game/scripts/facility.gd:625` | 表示文（`show_balances`） | なし |
| `facility.show_balances.role.unprocessed_feed` | 処理していない鹹水 | `game/scripts/facility.gd:626` | 表示文（`show_balances`） | なし |

## facility_data

画面・部品：施設：工程データの表示名・既定値

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `facility_data.types.label` | 鹹水の取水 | `game/scripts/facility_data.gd:16` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_2` | 沈殿槽（清澄） | `game/scripts/facility_data.gd:25` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_3` | 蒸発缶 | `game/scripts/facility_data.gd:32` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_4` | 晶析槽 | `game/scripts/facility_data.gd:41` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_5` | 遠心分離機 | `game/scripts/facility_data.gd:48` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_6` | 洗浄槽 | `game/scripts/facility_data.gd:56` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_7` | 乾燥機 | `game/scripts/facility_data.gd:63` | 表示文（`TYPES`） | なし |
| `facility_data.types.label_8` | パージ（にがり） | `game/scripts/facility_data.gd:71` | 表示文（`TYPES`） | なし |
| `facility_data.add_unit.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:105`<br>`game/scripts/facility_data.gd:333` | エラー表示（`add_unit`） | なし |
| `facility_data.add_unit.error_2` | ここは区画の外です。区画の中をクリックしてください。 | `game/scripts/facility_data.gd:107` | 表示文（`add_unit`） | なし |
| `facility_data.add_unit.error_3` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:109` | 表示文（`add_unit`） | なし |
| `facility_data.add_unit.error_4` | 他の設備と重なります。中心を 20 m 以上離してください。 | `game/scripts/facility_data.gd:114` | 表示文（`add_unit`） | なし |
| `facility_data.remove_unit.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:137`<br>`game/scripts/facility_data.gd:146` | エラー表示（`remove_unit`） | なし |
| `facility_data.set_overlay.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:176`<br>`game/scripts/facility_data.gd:322` | エラー表示（`set_overlay`） | なし |
| `facility_data.restore_json.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:193` | エラー表示（`restore_json`） | なし |
| `facility_data.save_layout.error` | 配置ファイルを開けませんでした（%s）。 | `game/scripts/facility_data.gd:210` | エラー表示（`save_layout`） | `%s` ← `error_string(FileAccess.get_open_error()))` |
| `facility_data.save_layout.error_2` | 配置を保存できませんでした（%s）。 | `game/scripts/facility_data.gd:216` | エラー表示（`save_layout`） | `%s` ← `error_string(error))` |
| `facility_data.save_layout.error_3` | 配置ファイルを更新できませんでした（%s）。 | `game/scripts/facility_data.gd:220` | 表示文（`save_layout`） | `%s` ← `error_string(renamed))` |
| `facility_data.load_layout.error` | 配置ファイルを読み込めませんでした（%s）。 | `game/scripts/facility_data.gd:227` | エラー表示（`load_layout`） | `%s` ← `error_string(FileAccess.get_open_error()))` |
| `facility_data.apply_results.error` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:235` | エラー表示（`apply_results`） | なし |
| `facility_data.apply_results.error_2` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:237` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_3` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:239` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_4` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:246` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_5` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:248` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_6` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:250` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_7` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:254` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_8` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:256` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_9` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:258` | 表示文（`apply_results`） | なし |
| `facility_data.apply_results.error_10` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:260` | 表示文（`apply_results`） | なし |
| `facility_data.mock_results.state` | 表示用の仮の値 | `game/scripts/facility_data.gd:275` | 表示文（`mock_results`） | なし |
| `facility_data.validate_layout.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:312` | エラー表示（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_2` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:315` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_3` | この保存データは、このバージョンでは開けません。 | `game/scripts/facility_data.gd:317` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_4` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:319` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_5` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:329` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_6` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:331` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_7` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:335` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_8` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:337` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_9` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:340` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_10` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:343` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_11` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:346` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_12` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:354` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_13` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:356` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_layout.error_14` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:364` | 表示文（`_validate_layout`） | なし |
| `facility_data.validate_pipe.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:375` | エラー表示（`_validate_pipe`） | なし |
| `facility_data.validate_pipe.error_2` | 同じ設備どうしは、配管でつなげません。 | `game/scripts/facility_data.gd:377` | 表示文（`_validate_pipe`） | なし |
| `facility_data.validate_pipe.error_3` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:379` | 表示文（`_validate_pipe`） | なし |
| `facility_data.validate_pipe.error_4` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:383` | 表示文（`_validate_pipe`） | なし |
| `facility_data.validate_pipe.error_5` | 出口ポートから入口ポートへつないでください。 | `game/scripts/facility_data.gd:387` | 表示文（`_validate_pipe`） | なし |
| `facility_data.validate_pipe.error_6` | 物質のポートと熱のポートはつなげません。 | `game/scripts/facility_data.gd:389` | 表示文（`_validate_pipe`） | なし |
| `facility_data.validate_pipe.error_7` | この入口ポートには、すでに配管がつながっています。 | `game/scripts/facility_data.gd:392` | 表示文（`_validate_pipe`） | なし |
| `facility_data.port_name.in` | 入口 | `game/scripts/facility_data.gd:81` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.out` | 出口 | `game/scripts/facility_data.gd:81` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.mother_liquor` | 母液 | `game/scripts/facility_data.gd:82` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.heat` | 熱 | `game/scripts/facility_data.gd:82` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.steam` | 蒸気 | `game/scripts/facility_data.gd:83` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.product` | 製品 | `game/scripts/facility.gd:624`<br>`game/scripts/facility_data.gd:83` | 表示文（`show_balances`） | なし |
| `facility_data.port_name.waste` | 排液 | `game/scripts/facility_data.gd:84` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.vapor` | 蒸気（発生） | `game/scripts/facility.gd:623`<br>`game/scripts/facility_data.gd:84` | 表示文（`show_balances`） | なし |
| `facility_data.port_name.fuel` | 燃料 | `game/scripts/facility_data.gd:85`<br>`game/scripts/process_conditions.gd:7` | 表示文（`TYPES`） | なし |
| `facility_data.port_name.recycle` | 循環（戻り） | `game/scripts/facility_data.gd:85` | 表示文（`TYPES`） | なし |
| `facility_data.set_scale.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/facility_data.gd:471` | エラー表示（`set_scale`） | なし |
| `facility_data.accept_process.error` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:498` | エラー表示（`accept_process`） | なし |
| `facility_data.accept_process.error_2` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:503` | 表示文（`accept_process`） | なし |
| `facility_data.accept_process.error_3` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:507` | 表示文（`accept_process`） | なし |
| `facility_data.accept_process.error_4` | 計算結果を受け取れませんでした。「計算」を押し直してください。 | `game/scripts/facility_data.gd:510` | 表示文（`accept_process`） | なし |
| `facility_data.solve_process.error` | 工程の計算機能を読み込めませんでした。ゲームを再起動してください。 | `game/scripts/facility_data.gd:539` | エラー表示（`solve_process`） | なし |

## facility_presentation

画面・部品：施設：3D 表示の注記

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `facility_presentation.arrange.toggle_text` | 運転情報 ▶ | `game/scripts/facility_presentation.gd:34`<br>`game/scripts/facility_presentation.gd:39` | ラベル・本文（`_arrange`） | なし |
| `facility_presentation.arrange.toggle_text_2` | 運転情報 ◀ | `game/scripts/facility_presentation.gd:39`<br>`game/scripts/facility_presentation.gd:50` | ラベル・本文（`_arrange`） | なし |

## facility_world

画面・部品：施設：3D 現場の設備名

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `facility_world.build_unit.intake` | 取水 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.clarifier` | 沈殿槽 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.evaporator` | 蒸発缶 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.crystallizer` | 晶析槽 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.centrifuge` | 遠心分離 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.washer` | 洗浄 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.dryer` | 乾燥 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |
| `facility_world.build_unit.purge` | パージ池 | `game/scripts/facility_world.gd:376` | ラベル・本文（`_build_unit`） | なし |

## factory_operation

画面・部品：factory_operation

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `factory_operation.status.stopped_funds` | 資金不足で停止中 | `game/scripts/mine_panel.gd:26`<br>`game/scripts/regional_inventory.gd:11`<br>`game/scripts/regional_inventory.gd:111` | 表示文 | なし |
| `factory_operation.status.paused` | 休止中 | `game/scripts/mine_panel.gd:25`<br>`game/scripts/regional_inventory.gd:11` | 表示文 | なし |
| `factory_operation.status.reassembling` | 班を集め直し中 | `game/scripts/mine_panel.gd:26`<br>`game/scripts/regional_inventory.gd:11` | 表示文 | なし |
| `factory_operation.reason.water` | %s を取れません。水源の水が、1 日に取れる量に足りません。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.unavailable` | %s の調達先に、もう原料がありません。別の調達先を調べてください。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.deposit` | %s の鉱床の残りが、1 日分に足りません。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.freight_capacity` | %s を運ぶ道の容量が足りません。 | `game/scripts/mine_panel.gd:296`<br>`game/scripts/regional_inventory.gd:13` | 表示文（`reason_lines`） | `%s` ← `item_name(str(item.get("cargo"` |
| `factory_operation.reason.purchase_funds` | %s を買う資金が足りません。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.in_transit_day` | %s を運んでいます（第 %d 日に届きます）。 | `game/scripts/regional_inventory.gd:307` | 表示文（`reason_text`） | `%s`, `%d` ← `[material, int(reason.arrival_day)]` |
| `factory_operation.reason.in_transit` | %s を運んでいます。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.operating_funds` | 運転費と人件費を払う資金が足りないため、止まっています。資金が戻ると再開します。 | `game/scripts/mine_panel.gd:298`<br>`game/scripts/regional_inventory.gd:13`<br>`game/scripts/regional_inventory.gd:309` | 表示文（`reason_lines`） | なし |
| `factory_operation.reason.paused` | 班を解散しています。「再開」を押すと、%d 日後に運転を始めます。 | `game/scripts/mine_panel.gd:290`<br>`game/scripts/regional_inventory.gd:290` | 表示文（`reason_lines`） | `%d` ← `days` |
| `factory_operation.reason.reassembling` | 班を集め直しています。第 %d 日に運転を始めます。 | `game/scripts/mine_panel.gd:292`<br>`game/scripts/regional_inventory.gd:292` | 表示文（`reason_lines`） | `%d` ← `int(item.get("reassembly_until"` |
| `factory_operation.button.pause` | 休止 | `game/scripts/mine_panel.gd:281`<br>`game/scripts/regional_inventory.gd:122`<br>`game/scripts/regional_inventory.gd:328` | ラベル・本文（`_render_mine`） | なし |
| `factory_operation.button.resume` | 再開 | `game/scripts/mine_panel.gd:281`<br>`game/scripts/regional_inventory.gd:122`<br>`game/scripts/regional_inventory.gd:328` | ラベル・本文（`_render_mine`） | なし |
| `factory_operation.button.cancel` | やめる | `game/scripts/regional_inventory.gd:333` | ラベル・本文（`confirm_factory_command`） | なし |
| `factory_operation.confirm.pause` | %s を休止します。班を解散し、人件費はかからなくなります。設備の維持費は払い続けます。 | `game/scripts/regional_inventory.gd:331` | 確認ダイアログの本文（`confirm_factory_command`） | `%s` ← `[factory_name(factory), int(factory.get("reassembly_days", 0))]` |
| `factory_operation.confirm.resume` | %s を再開します。班を集め直すため、%d 日後に運転を始めます。 | `game/scripts/regional_inventory.gd:331` | 確認ダイアログの本文（`confirm_factory_command`） | `%s`, `%d` ← `[factory_name(factory), int(factory.get("reassembly_days", 0))]` |
| `factory_operation.factory_name` | %sの工場（%s） | `game/scripts/regional_inventory.gd:318`<br>`game/scripts/research_notebook.gd:997` | 表示文（`factory_name`） | `%s`, `%s` ← `[method_name(str(factory.get("method_code", ""))), RegionWorkspace.region_name(shown_region())]` |
| `factory_operation.intake.heading` | 取水口 | `game/scripts/location_study.gd:426`<br>`game/scripts/location_study.gd:967` | ラベル・本文（`_build_details`） | なし |
| `factory_operation.intake.option` | %s 東 %.2f km・南 %.2f km（流量 %s m³/日） | `game/scripts/location_study.gd:890` | 表示文（`intake_text`） | `%s`, `%.2f`, `%.2f`, `%s` ← `[kind, float(intake.get("x_m", 0)) / 1000.0, float(intake.get("z_m", 0)) / 1000.0, flow_text]` |
| `factory_operation.intake.river` | 川 | `game/scripts/location_study.gd:86`<br>`game/scripts/location_study.gd:888` | 表示文（`brine_comparison_note`） | なし |
| `factory_operation.intake.lake` | 湖 | `game/scripts/location_study.gd:86` | 表示文（`brine_comparison_note`） | なし |
| `factory_operation.intake.low_flow` | この取水口の流量は、工場が使う水の %s 倍しかありません。ほかの工場と取り合うと足りなくなります。 | `game/scripts/location_study.gd:899` | 表示文（`intake_warning`） | `%s` ← `("` |
| `factory_operation.reason.arrived_today` | %s は今日届きました。明日から運転します。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.road_flooded` | %s を運ぶ道が、水の下になっています。 | `game/scripts/regional_inventory.gd:13` | 表示文 | `%s` |
| `factory_operation.reason.intake_salted` | 取水口が湖や海の水に近づき、淡水を取れなくなりました。 | `game/scripts/regional_inventory.gd:13`<br>`game/scripts/regional_inventory.gd:311` | 表示文 | なし |
| `factory_operation.acid_supply.warehouse` | 硫酸：倉庫の硫酸を使います | `game/scripts/regional_inventory.gd:521` | 表示文（`acid_supply_text`） | なし |
| `factory_operation.acid_supply.depot` | 硫酸：他の地域から届いた硫酸を使います | `game/scripts/regional_inventory.gd:522` | 表示文（`acid_supply_text`） | なし |
| `factory_operation.acid_supply.merchant` | 硫酸：%s の商人から買います（%s 銀/kg） | `game/scripts/regional_inventory.gd:526` | 表示文（`acid_supply_text`） | `%s`, `%s` ← `[city, unit]` |

## formula_lab

画面・部品：化学式ラボ

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `formula_lab.ready.status_label_text` | ! 計算を始められません | `game/scripts/formula_lab.gd:26` | 操作結果の表示（`_ready`） | なし |
| `formula_lab.ready.error_label_text` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/formula_lab.gd:28` | ラベル・本文（`_ready`） | なし |
| `formula_lab.ready.provenance_label_text` | 出典  %s ／ © CIAAW, 2024・IUPAC<br>%s  ｜  取得 %s | `game/scripts/formula_lab.gd:38` | ラベル・本文（`_ready`） | `%s`, `%s`, `%s` ← `[response.dataset, response.source, response.accessed]` |
| `formula_lab.build_ui.label` | 化学式ラボ | `game/scripts/formula_lab.gd:59` | 表示文（`_build_ui`） | なし |
| `formula_lab.build_elements.content` | 元素ライブラリ | `game/scripts/formula_lab.gd:75` | 表示文（`_build_elements`） | なし |
| `formula_lab.build_elements.label` | 118 元素 ／ クリックで入力に追加 | `game/scripts/formula_lab.gd:76` | ラベル・本文（`_build_elements`） | なし |
| `formula_lab.build_elements.element_search_placeholder_text` | 記号・英名・原子番号で検索 | `game/scripts/formula_lab.gd:78` | 入力欄の例示（`_build_elements`） | なし |
| `formula_lab.build_elements.legend` | Z    記号   英名 / 標準原子量 Aᵣ | `game/scripts/formula_lab.gd:82` | ラベル・本文（`_build_elements`） | なし |
| `formula_lab.build_elements.legend_tooltip_text` | 標準原子量は単位のない数（無次元）です。± は出典の表にある不確かさで、統計的な標準偏差とは限りません。 | `game/scripts/formula_lab.gd:83` | ツールチップ（`_build_elements`） | なし |
| `formula_lab.build_elements.label_2` | — 未定義 ／ △ 区間原子量の簡略値 | `game/scripts/formula_lab.gd:94` | ラベル・本文（`_build_elements`） | なし |
| `formula_lab.build_workbench.content` | 化学式を調べる | `game/scripts/formula_lab.gd:98` | 表示文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.label` | 組成・電荷・モル質量の計算 | `game/scripts/formula_lab.gd:100` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.formula_input_placeholder_text` | 例：H2O、SO4^2- | `game/scripts/formula_lab.gd:105` | 入力欄の例示（`_build_workbench`） | なし |
| `formula_lab.build_workbench.calculate_text` | 計算 | `game/scripts/formula_lab.gd:114` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.hint` | 半角英数字で入力します。括弧・水和物・イオンに対応しています。<br>電荷は ^ で書きます（Fe^3+）。Fe3+ は Fe₃⁺ の意味です。 | `game/scripts/formula_lab.gd:128` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.status_label` | 準備しています… | `game/scripts/formula_lab.gd:131` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.label_2` | 元素組成 | `game/scripts/formula_lab.gd:138` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.label_3` | 元素 / 英名                                   原子数 | `game/scripts/formula_lab.gd:139` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_workbench.note` | 化学式から計算した組成です。<br>実在するか・構造・反応性や、試料の同定は、この計算では分かりません。 | `game/scripts/formula_lab.gd:149` | ラベル・本文（`_build_workbench`） | なし |
| `formula_lab.build_results.content` | 計算結果 | `game/scripts/formula_lab.gd:155` | 表示文（`_build_results`） | なし |
| `formula_lab.build_results.label` | 表示用化学式 | `game/scripts/formula_lab.gd:156` | ラベル・本文（`_build_results`） | なし |
| `formula_lab.build_results.label_2` | モル質量 M | `game/scripts/formula_lab.gd:165` | ラベル・本文（`_build_results`） | なし |
| `formula_lab.build_results.label_3` | 電荷数 z | `game/scripts/formula_lab.gd:177` | ラベル・本文（`_build_results`） | なし |
| `formula_lab.build_results.charge_note` | 単位：1 ／ 化学式単位 1 個あたり | `game/scripts/formula_lab.gd:180` | ラベル・本文（`_build_results`） | なし |
| `formula_lab.build_results.charge_note_tooltip_text` | 電荷 Q = z e。e は電気素量です。 | `game/scripts/formula_lab.gd:181` | ツールチップ（`_build_results`） | なし |
| `formula_lab.build_results.caution` | △ 標準原子量に基づく近似<br>同位体組成が異なる試料には、別の原子量が必要です。 | `game/scripts/formula_lab.gd:186` | ラベル・本文（`_build_results`） | なし |
| `formula_lab.build_footer.content` | 出典と、計算の前提 | `game/scripts/formula_lab.gd:192` | 表示文（`_build_footer`） | なし |
| `formula_lab.build_footer.limits` | △ 近似：モル質量定数は 0.001 kg/mol。電子質量と結合の質量欠損は含めず、不確かさは伝えていません。<br>原子量が定まっていない元素は、質量数で代用しません。表示桁数は計算の不確かさを保証しません。 | `game/scripts/formula_lab.gd:197` | ラベル・本文（`_build_footer`） | なし |
| `formula_lab.submit_formula.status_label_text` | ! 化学式を読み取れません | `game/scripts/formula_lab.gd:210` | 操作結果の表示（`submit_formula`） | なし |
| `formula_lab.submit_formula.error_label_text` | %d 文字目（UTF-8 の %d バイト目）：%s | `game/scripts/formula_lab.gd:214` | エラー表示（`submit_formula`） | `%d`, `%d`, `%s` ← `[int(error.position_char) + 1, error.position_byte, error.message]` |
| `formula_lab.submit_formula.mass_note_text` | 化学式を読めないため、計算していません。 | `game/scripts/formula_lab.gd:227` | ラベル・本文（`submit_formula`） | なし |
| `formula_lab.submit_formula.status_label_text_2` | ✓ 組成を読み取りました | `game/scripts/formula_lab.gd:229` | 操作結果の表示（`submit_formula`） | なし |
| `formula_lab.submit_formula.mass_label_text` | 未定義 | `game/scripts/formula_lab.gd:235` | ラベル・本文（`submit_formula`） | なし |
| `formula_lab.submit_formula.mass_note_text_2` | 原子量の不確かさ：反映していません | `game/scripts/formula_lab.gd:241` | ラベル・本文（`submit_formula`） | なし |
| `formula_lab.filter_elements.weight` | — 未定義 | `game/scripts/formula_lab.gd:276` | 表示文（`_filter_elements`） | なし |
| `formula_lab.filter_elements.label` | 該当する元素がありません。 | `game/scripts/formula_lab.gd:286` | ラベル・本文（`_filter_elements`） | なし |

## guide_panel

画面・部品：guide_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `guide_panel.title` | はじめの手引き | `game/scripts/guide_panel.gd:84` | ラベル・本文（`_build_ui`） | なし |
| `guide_panel.close` | 閉じる | `game/scripts/guide_panel.gd:89` | ボタン（`_build_ui`） | なし |
| `guide_panel.section_1.heading` | 最初の目標 | `game/tests/guide1_smoke_test.gd:8` | 表示文 | なし |
| `guide_panel.section_1.body` | 「発注」の画面で依頼を受けると、期限と報酬が決まります。まずは塩商組合の「苦みのない塩」から始めるとよいでしょう。 | `game/tests/guide1_smoke_test.gd:9` | 表示文 | なし |
| `guide_panel.section_2.heading` | 実験台で作る | `game/tests/guide1_smoke_test.gd:10` | 表示文 | なし |
| `guide_panel.section_2.body` | 湖の鹹水を加熱して水を減らすと、結晶が出てきます。どこで加熱をやめ、どうろ過し、どう洗うかで、結晶の純度が変わります。測定で純度を確かめてから納品します。 | `game/tests/guide1_smoke_test.gd:11` | 表示文 | なし |
| `guide_panel.section_3.heading` | 記録して比べる | `game/tests/guide1_smoke_test.gd:12` | 表示文 | なし |
| `guide_panel.section_3.body` | 実験の条件と測定値は研究ノートに残せます。条件を変えて比べ、主張・事前の予測・再現を重ねると、知識の段階が上がります。 | `game/tests/guide1_smoke_test.gd:13` | 表示文 | なし |
| `guide_panel.section_4.heading` | 工場を建てる | `game/tests/guide1_smoke_test.gd:14` | 表示文 | なし |
| `guide_panel.section_4.body` | 多くの量が要る依頼には工場が要ります。「立地」で製法と場所ごとの費用を比べ、「この場所に建てる」で建てます。資金が足りなければ「帳簿」で借りられます。 | `game/tests/guide1_smoke_test.gd:15` | 表示文 | なし |
| `guide_panel.section_5.heading` | 時間を進める | `game/tests/guide1_smoke_test.gd:16` | 表示文 | なし |
| `guide_panel.section_5.body` | 上の ▶ で日が進みます。工場・輸送・市場は、表示していない地域でも動き続けます。 | `game/tests/guide1_smoke_test.gd:17` | 表示文 | なし |
| `guide_panel.section_6.heading` | 操作に慣れるには | `game/tests/guide1_smoke_test.gd:18` | 表示文 | なし |
| `guide_panel.section_6.body` | タイトル画面の「自由実験」では、資金や期限を気にせず実験台を試せます。 | `game/tests/guide1_smoke_test.gd:19` | 表示文 | なし |

## institution

画面・部品：institution

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `institution.name.heading` | 研究機関の名前 | `game/scripts/title.gd:75` | ラベル・本文（`show_name`） | なし |
| `institution.name.default` | 中央理化研究院 | `game/scripts/ledger.gd:176`<br>`game/scripts/title.gd:78` | ラベル・本文（`refresh`） | なし |
| `institution.name.help` | あとから帳簿の画面で変えられます。 | `game/scripts/title.gd:84` | ラベル・本文（`show_name`） | なし |
| `institution.name.start` | この名前で始める | `game/scripts/title.gd:85` | ボタン（`show_name`） | なし |
| `institution.name.back` | 戻る | `game/scripts/title.gd:88` | ボタン（`show_name`） | なし |
| `institution.name.edit` | 名前を変える | `game/scripts/ledger.gd:111` | ボタン（`_build_institution_name`） | なし |
| `institution.name.confirm` | 決める | `game/scripts/ledger.gd:113` | ボタン（`_build_institution_name`） | なし |
| `institution.name.cancel` | やめる | `game/scripts/ledger.gd:115` | ボタン（`_build_institution_name`） | なし |
| `institution.name.changed` | 研究機関の名前を「%s」にしました。 | `game/scripts/ledger.gd:159` | ラベル・本文（`confirm_institution_name`） | `%s` ← `_institution_label.text` |

## lab_bench

画面・部品：実験台

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `lab_bench.color_names.white` | 白色 | `game/scripts/lab_bench.gd:17` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.colorless` | 無色 | `game/scripts/lab_bench.gd:17` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.unspecified` | 色は未判定 | `game/scripts/lab_bench.gd:17` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.red` | 赤色 | `game/scripts/lab_bench.gd:18` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.orange` | 橙色 | `game/scripts/lab_bench.gd:18` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.yellow_orange` | 黄橙色 | `game/scripts/lab_bench.gd:18` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.yellow` | 黄色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.green` | 緑色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.blue` | 青色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.red_violet` | 赤紫色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.violet` | 紫色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.orange_red` | 橙赤色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.pale_green` | 淡緑色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.notice_text.quantitative_acid_trap_stripping_recovery` | 酸で全量を捕集して測った、追い出し側の回収率です。 | `game/scripts/lab_bench.gd:24` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.approximate_model` | 近似で計算しています。物性・体積・装置の条件は簡略化しています。 | `game/scripts/lab_bench.gd:25` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.no_kinetics` | 平衡の状態を即座に求めています。反応の速さや到達までの時間は含めていません。 | `game/scripts/lab_bench.gd:26` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.gas_reactions_not_modeled` | 気体が関わる反応は、計算に含めていません。 | `game/scripts/lab_bench.gd:27` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.dry_residue_unidentified` | 乾燥して残った固体が何の物質かは、判別できません。 | `game/scripts/lab_bench.gd:28` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.ideal_filter` | 理想ろ過：固体を完全に分け、ろ紙に残る液体は数えません。 | `game/scripts/lab_bench.gd:29` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.evaporation_approximation` | 蒸発は、指定した熱の配分による近似です。気液平衡は含めていません。 | `game/scripts/lab_bench.gd:30` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.indicator_probe_approximation` | 指示薬は、試料を変化させずに色だけを調べる道具として扱います。 | `game/scripts/lab_bench.gd:31` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.equilibrium_unavailable` | この条件では、平衡の計算結果が得られません。 | `game/scripts/lab_bench.gd:32` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.ph_unavailable` | この条件では pH を測定できません。 | `game/scripts/lab_bench.gd:33` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.uncalibrated_instrument` | 未校正の計器です。測定値が偏っている可能性があります。 | `game/scripts/lab_bench.gd:34` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.color_model_unavailable` | この条件では指示薬の色を判定できません。 | `game/scripts/lab_bench.gd:35` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.reaction_heat_unevaluated` | 溶解熱・結晶化熱・反応熱は含めていません（ゲーム上の簡略化）。 | `game/scripts/lab_bench.gd:36` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.retained_mother_liquor_approximation` | 湿式ろ過で残る母液の量は、装置の設定による近似です。ろ過の速さや粒径は含めていません。 | `game/scripts/lab_bench.gd:37` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.wash_displacement_approximation` | 洗浄で母液が入れ替わる量は近似です。結晶に取り込まれた液や不純物は含めていません。 | `game/scripts/lab_bench.gd:38` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.flame_probe_approximation` | 炎色反応では試料を消費せず、色だけを調べます。検出限界・強度・遮蔽の比は、ゲーム上の仮の値です。 | `game/scripts/lab_bench.gd:39` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.concentrated_solution_extrapolation` | 濃い溶液では、計算式の有効範囲の外まで延ばして推算しています。数値は目安として見てください。 | `game/scripts/lab_bench.gd:40` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.ready.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:151` | エラー表示（`_ready`） | なし |
| `lab_bench.ready.text` | 課題の試料を調べられます | `game/scripts/lab_bench.gd:162`<br>`game/scripts/lab_bench.gd:587` | 表示文（`_ready`） | なし |
| `lab_bench.ready.text_2` | 自由に実験を始められます | `game/scripts/lab_bench.gd:162`<br>`game/scripts/lab_bench.gd:587` | 表示文（`_ready`） | なし |
| `lab_bench.build_ui.hint` | ヒント：少量を別の容器に取り分け、必要なら水で薄めて試薬を加えます。観察や測定の結果は、研究ノートに記録します。 | `game/scripts/lab_bench.gd:178` | ラベル・本文（`_build_ui`） | なし |
| `lab_bench.build_ui.button` | 閉じる | `game/scripts/lab_bench.gd:180` | 表示文（`_build_ui`） | なし |
| `lab_bench.build_ui.status_label` | 実験台を準備しています… | `game/scripts/lab_bench.gd:186` | ラベル・本文（`_build_ui`） | なし |
| `lab_bench.build_header.label` | 実験台 | `game/scripts/lab_bench.gd:207` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button` | アンモニアの回収 | `game/scripts/lab_bench.gd:211` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_2` | 化学式ラボ | `game/scripts/lab_bench.gd:213` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_3` | 保存 | `game/scripts/lab_bench.gd:215` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.text` | ✓ 課題・実験・研究ノートを保存しました | `game/scripts/lab_bench.gd:219` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_4` | 読込 | `game/scripts/lab_bench.gd:224` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.text_2` | ✓ 課題・実験・研究ノートを読み込みました | `game/scripts/lab_bench.gd:231` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_5` | 初期化 | `game/scripts/lab_bench.gd:236` | 表示文（`_build_header`） | なし |
| `lab_bench.build_library.content` | 試薬・器具 | `game/scripts/lab_bench.gd:240`<br>`game/scripts/sulfuric_panel.gd:116` | 表示文（`_build_library`） | なし |
| `lab_bench.build_library.label` | 試薬を選ぶと、状態を確認できます | `game/scripts/lab_bench.gd:241` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.label_2` | 試薬棚 | `game/scripts/lab_bench.gd:246` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.label_3` | 測定・操作器具 | `game/scripts/lab_bench.gd:249` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.label_4` | 指示薬 | `game/scripts/lab_bench.gd:252`<br>`game/scripts/lab_bench.gd:370`<br>`game/scripts/lab_bench.gd:1132` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.text` | ↕ スクロールで試薬・器具を表示<br>正体のわからない試料は、観察と測定で調べます。 | `game/scripts/lab_bench.gd:254` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_bench.content` | 実験台 | `game/scripts/lab_bench.gd:258` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_bench.button` | ノートに記録 | `game/scripts/lab_bench.gd:269` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_bench.button_2` | 混ぜる | `game/scripts/lab_bench.gd:270` | ボタン（`_build_bench`） | なし |
| `lab_bench.build_bench.button_3` | 観察 | `game/scripts/lab_bench.gd:271` | ボタン（`_build_bench`） | なし |
| `lab_bench.build_bench.text` | ≈ は液量と温度の概算です。正確な値は計器で測ってください。<br>外観だけでは、物質名・純度・組成はわかりません。 | `game/scripts/lab_bench.gd:278` | ラベル・本文（`_build_bench`） | なし |
| `lab_bench.build_bench.button_4` | 手順を保存 | `game/scripts/lab_bench.gd:281` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_bench.button_5` | 条件を 1 つ変えて再実験 | `game/scripts/lab_bench.gd:282` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_operations.content` | 対象と操作 | `game/scripts/lab_bench.gd:286` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button` | 移す・量る | `game/scripts/lab_bench.gd:299` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_2` | 加熱・恒温 | `game/scripts/lab_bench.gd:299` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_3` | 測定 | `game/scripts/lab_bench.gd:299` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option` | 移す元 | `game/scripts/lab_bench.gd:308` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_2` | 移す先 | `game/scripts/lab_bench.gd:309` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_3` | 取り出す相 | `game/scripts/lab_bench.gd:310` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text` | 液相 | `game/scripts/lab_bench.gd:311` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_2` | 固相 | `game/scripts/lab_bench.gd:311` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_3` | 懸濁液 | `game/scripts/lab_bench.gd:311` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_4` | 分注器具 | `game/scripts/lab_bench.gd:313` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_4` | メスシリンダー（100 mL） | `game/scripts/lab_bench.gd:314` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_5` | メスピペット（10 mL） | `game/scripts/lab_bench.gd:314` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_6` | 駒込ピペット（5 mL） | `game/scripts/lab_bench.gd:314` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_7` | 秤量皿（質量指定） | `game/scripts/lab_bench.gd:314` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.dispensing_tool_tooltip_text` | 器具の許容誤差と残液は数えず、正確に量り取ったものとして扱います。体積は溶媒の液量を基準にした近似です。 | `game/scripts/lab_bench.gd:316` | ツールチップ（`_build_operations`） | なし |
| `lab_bench.build_operations.amount` | 取り出す量 | `game/scripts/lab_bench.gd:317` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_5` | ろ液の受け先 | `game/scripts/lab_bench.gd:323` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_6` | 使用するろ紙 | `game/scripts/lab_bench.gd:324` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_7` | ろ過方式 | `game/scripts/lab_bench.gd:325` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_8` | 湿式ろ過（付着母液あり） | `game/scripts/lab_bench.gd:326` | 選択肢（`_build_operations`） | なし |
| `lab_bench.build_operations.option_9` | 理想ろ過（付着液なし） | `game/scripts/lab_bench.gd:327` | 選択肢（`_build_operations`） | なし |
| `lab_bench.build_operations.button_4` | 選択中の容器をろ過 | `game/scripts/lab_bench.gd:330` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.text_8` | △ 付着母液 5%・洗浄での置換 98% は、装置の仮の近似値です。固体・母液・排液は失われず、ろ紙か容器に残ります。 | `game/scripts/lab_bench.gd:331` | ラベル・本文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_9` | 洗浄液に固体が混じっているときは、液相だけを別の容器に分取してから使います。 | `game/scripts/lab_bench.gd:332` | ラベル・本文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_10` | 洗浄液 | `game/scripts/lab_bench.gd:333` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_11` | 洗浄の排液先 | `game/scripts/lab_bench.gd:334` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.wash_amount` | 洗浄液量（溶媒基準） | `game/scripts/lab_bench.gd:335` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_5` | ろ紙の結晶を洗う | `game/scripts/lab_bench.gd:336` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_6` | 指定量を移す | `game/scripts/lab_bench.gd:339` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_7` | ▸ ろ過 | `game/scripts/lab_bench.gd:342`<br>`game/scripts/lab_bench.gd:425` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_12` | 操作 | `game/scripts/lab_bench.gd:344`<br>`game/scripts/lab_bench.gd:999` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_10` | ヒーターの設定 | `game/scripts/lab_bench.gd:345` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_11` | 時間指定の蒸発 | `game/scripts/lab_bench.gd:345` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_12` | 溶媒量指定の蒸発 | `game/scripts/lab_bench.gd:345` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_13` | 選択中の容器を乾燥 | `game/scripts/lab_bench.gd:345` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.evap_water` | 取り除く溶媒量（水基準） | `game/scripts/lab_bench.gd:348` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.evap_seconds` | 蒸発の時間 | `game/scripts/lab_bench.gd:349` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.evap_power` | 蒸発の出力 | `game/scripts/lab_bench.gd:350` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.bath` | 恒温槽 | `game/scripts/lab_bench.gd:351` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_8` | 温度を設定 | `game/scripts/lab_bench.gd:355` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_9` | 槽を外す | `game/scripts/lab_bench.gd:356` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.power` | ヒーター | `game/scripts/lab_bench.gd:357` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_10` | 加熱を設定 | `game/scripts/lab_bench.gd:362`<br>`game/scripts/lab_bench.gd:973` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_11` | 停止 | `game/scripts/lab_bench.gd:363` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.option_13` | 計器 | `game/scripts/lab_bench.gd:367`<br>`game/scripts/lab_bench.gd:1125` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.tare` | 天秤の風袋 | `game/scripts/lab_bench.gd:368` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_12` | 指示薬の色を調べる | `game/scripts/lab_bench.gd:371` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_13` | 炎色反応を観察 | `game/scripts/lab_bench.gd:372` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.indicator_note` | 指示薬は、試料を変化させずに色を調べるだけです。数値は測りません。 | `game/scripts/lab_bench.gd:374` | ラベル・本文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_14` | 選択中の容器を測定 | `game/scripts/lab_bench.gd:377` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_15` | ▸ 測定履歴（未測定） | `game/scripts/lab_bench.gd:378` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.history_toggle_tooltip_text` | 過去の読取値です。いまの状態は測り直してください。最新 3 件を表示。 | `game/scripts/lab_bench.gd:380` | ツールチップ（`_build_operations`） | なし |
| `lab_bench.update_history_heading.text` |  測定履歴（最新 %d 件） | `game/scripts/lab_bench.gd:418` | ラベル・本文（`_update_history_heading`） | `%d` ← `count` |
| `lab_bench.toggle_filter.toggle_text` | ▾ ろ過 | `game/scripts/lab_bench.gd:425` | ラベル・本文（`_toggle_filter`） | なし |
| `lab_bench.build_notebook.label` | 研究ノート | `game/scripts/lab_bench.gd:451` | ラベル・本文（`_build_notebook`） | なし |
| `lab_bench.build_notebook.log_count` | 操作 0 件 | `game/scripts/lab_bench.gd:452` | ラベル・本文（`_build_notebook`） | なし |
| `lab_bench.build_notebook.label_2` | 時間を進める | `game/scripts/lab_bench.gd:460` | ラベル・本文（`_build_notebook`） | なし |
| `lab_bench.perform.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:476`<br>`game/scripts/lab_bench.gd:548` | エラー表示（`perform`） | なし |
| `lab_bench.perform.text` | ✓ 操作を記録しました | `game/scripts/lab_bench.gd:482` | 表示文（`perform`） | なし |
| `lab_bench.save_experiment.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:525` | エラー表示（`save_experiment`） | なし |
| `lab_bench.save_experiment.error_2` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:532` | 表示文（`save_experiment`） | なし |
| `lab_bench.save_experiment.error_3` | 保存できませんでした。保存先の空き容量と書き込み権限を確かめてください。 | `game/scripts/lab_bench.gd:535` | 表示文（`save_experiment`） | なし |
| `lab_bench.save_experiment.error_4` | 実験記録を書き込めませんでした。保存先の空き容量を確かめてください。 | `game/scripts/lab_bench.gd:541` | 表示文（`save_experiment`） | なし |
| `lab_bench.save_experiment.text` | ✓ 実験記録を保存しました | `game/scripts/lab_bench.gd:542` | 表示文（`save_experiment`） | なし |
| `lab_bench.load_experiment.error` | 保存された実験記録がありません。先に「保存」を押してください。 | `game/scripts/lab_bench.gd:550` | エラー表示（`load_experiment`） | なし |
| `lab_bench.load_experiment.error_2` | 保存された実験記録を開けませんでした。 | `game/scripts/lab_bench.gd:553` | 表示文（`load_experiment`） | なし |
| `lab_bench.load_experiment.error_3` | 実験記録を読み込めませんでした。 | `game/scripts/lab_bench.gd:558` | 表示文（`load_experiment`） | なし |
| `lab_bench.load_experiment.text` | ✓ 保存した実験記録を読み込み、操作を再現しました | `game/scripts/lab_bench.gd:568` | 表示文（`load_experiment`） | なし |
| `lab_bench.accept_state.error` | 容器の状態を読み込めませんでした。「初期化」を押してください。 | `game/scripts/lab_bench.gd:593` | エラー表示（`_accept_state`） | なし |
| `lab_bench.render_library.label` | ・恒温槽 ／ ヒーター | `game/scripts/lab_bench.gd:636` | ラベル・本文（`_render_library`） | なし |
| `lab_bench.render_library.label_2` | ・ろ紙 | `game/scripts/lab_bench.gd:637` | ラベル・本文（`_render_library`） | なし |
| `lab_bench.render_library.instrument_item` | ・%s | `game/scripts/lab_bench.gd:635` | ラベル・本文（`_render_library`） | `%s` ← `str(instrument.label)` |
| `lab_bench.render_cards.volume_tooltip_text` | 容量 %.0f mL。液面の高さは容量に対する割合です。数値は溶媒の液量を基準にした概算です。 | `game/scripts/lab_bench.gd:688` | ツールチップ（`_render_cards`） | `%.0f` ← `float(vessel.get("capacity_ml"` |
| `lab_bench.render_cards.bath` | 槽なし | `game/scripts/lab_bench.gd:690`<br>`game/scripts/lab_bench.gd:754` | 表示文（`_render_cards`） | なし |
| `lab_bench.render_cards.bath_2` | 槽 %.1f °C | `game/scripts/lab_bench.gd:692`<br>`game/scripts/lab_bench.gd:756` | 表示文（`_render_cards`） | `%.1f` ← `(float(vessel.bath_k)` |
| `lab_bench.render_cards.appearance_text` | 未観察 | `game/scripts/lab_bench.gd:696`<br>`game/scripts/lab_bench.gd:760` | 表示文（`_render_cards`） | なし |
| `lab_bench.render_cards.text` |  ／ 指示薬  | `game/scripts/lab_bench.gd:701` | 表示文（`_render_cards`） | なし |
| `lab_bench.render_selection.tooltip` | <br>液量と温度は概算です。指示薬の色は、その時点の観測値です。 | `game/scripts/lab_bench.gd:762` | ツールチップ（`_render_selection`） | なし |
| `lab_bench.render_selection.label` | まだ測っていません。計器で測ってください。 | `game/scripts/lab_bench.gd:776` | ラベル・本文（`_render_selection`） | なし |
| `lab_bench.render_log.log_count_text` | 操作 %d 件 ／ 行をクリックすると詳細を表示 | `game/scripts/lab_bench.gd:796` | ラベル・本文（`_render_log`） | `%d` ← `entries.size()` |
| `lab_bench.render_log.text` | △ 注意（初回）： | `game/scripts/lab_bench.gd:813` | 表示文（`_render_log`） | なし |
| `lab_bench.render_log.text_2` | 観察： | `game/scripts/lab_bench.gd:839` | 表示文（`_render_log`） | なし |
| `lab_bench.render_log.text_3` | 指示薬：%s → %s | `game/scripts/lab_bench.gd:845` | 表示文（`_render_log`） | `%s`, `%s` ← `[_indicator_name(str(reading.get("indicator", ""))), _color_name(str(reading.get("color", "Unspecified")))]` |
| `lab_bench.render_log.label` | 記録はまだありません。試薬を移し、混合・観察・測定を試してください。 | `game/scripts/lab_bench.gd:852` | ラベル・本文（`_render_log`） | なし |
| `lab_bench.render_log.warning_band_text` | △ 平衡は 25 °C で計算 ／ 熱は 15〜35 °C の範囲 ／ 分注の誤差は数えていません ／ 注意 %d 種（詳細はマウスを重ねると表示） | `game/scripts/lab_bench.gd:853` | ラベル・本文（`_render_log`） | `%d` ← `warnings.size()` |
| `lab_bench.render_log.warning_band_tooltip_text` | 体積は溶媒の液量を基準にした近似です。器具の許容誤差と残液は数えていません。<br> | `game/scripts/lab_bench.gd:854` | ツールチップ（`_render_log`） | なし |
| `lab_bench.transfer.error` | 固相は体積で分取できません。分注器具で「秤量皿（質量指定）」を選び、g で量を指定してください。 | `game/scripts/lab_bench.gd:910` | エラー表示（`_transfer`） | なし |
| `lab_bench.transfer.error_2` | 移す元の液量が足りません。取り出す量を減らすか、別の容器を移す元に選んでください。 | `game/scripts/lab_bench.gd:915` | 表示文（`_transfer`） | なし |
| `lab_bench.sync_heat_mode.heater` | 下の「時間を進める」で加熱が進みます。<br>熱の計算範囲は 15〜35 °C です。ヒーターの熱を蒸発に回す割合は 0% です。 | `game/scripts/lab_bench.gd:966` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate` | △ 指定した時間、すべての容器と他の加熱器も進みます。蒸発は、出力を潜熱に配分する近似です。反応熱は含めていません。 | `game/scripts/lab_bench.gd:967` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate_amount` | △ 水を基準にした量の溶媒を取り除きます。気液平衡と反応熱は含めていません。 | `game/scripts/lab_bench.gd:968` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.dry` | △ 付着した水（自由水）だけを除いた、残りの固体です。結晶水の脱離と、固体の相の同定は扱っていません。 | `game/scripts/lab_bench.gd:969` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate_2` | 指定時間の蒸発 | `game/scripts/lab_bench.gd:973` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate_amount_2` | 指定量の蒸発 | `game/scripts/lab_bench.gd:973` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.dry_2` | 乾燥する | `game/scripts/lab_bench.gd:973` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.text` | 実行 | `game/scripts/lab_bench.gd:973` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.choose_indicator.text` | 指示薬を選びました | `game/scripts/lab_bench.gd:990` | 表示文（`_choose_indicator`） | なし |
| `lab_bench.operation_text.text` | 固相 | `game/scripts/lab_bench.gd:1005` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_2` | %s → %s ／ %s を移す | `game/scripts/lab_bench.gd:1006` | 表示文（`_operation_text`） | `%s`, `%s`, `%s` ← `[_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), quantity]` |
| `lab_bench.operation_text.text_3` | %s → %s ／ %.3f g を分取 | `game/scripts/lab_bench.gd:1008` | 表示文（`_operation_text`） | `%s`, `%s`, `%.3f` ← `[_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), float(data.get("mass_kg", 0)) * 1000]` |
| `lab_bench.operation_text.text_4` |  ／ 混合 | `game/scripts/lab_bench.gd:1010` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_5` |  ／ 観察 | `game/scripts/lab_bench.gd:1012` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_6` |  ／ 恒温槽を外す | `game/scripts/lab_bench.gd:1014` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_7` |  ／ 恒温槽を %.1f °C に設定 | `game/scripts/lab_bench.gd:1014` | 表示文（`_operation_text`） | `%.1f` ← `(float(data.temperature_k)` |
| `lab_bench.operation_text.text_8` | %s ／ 加熱 %.0f W | `game/scripts/lab_bench.gd:1016` | 表示文（`_operation_text`） | `%s`, `%.0f` ← `[vessel, float(data.get("power_w", 0))]` |
| `lab_bench.operation_text.text_9` | 時間を %.0f s 進めた | `game/scripts/lab_bench.gd:1018` | 表示文（`_operation_text`） | `%.0f` ← `float(data.get("seconds"` |
| `lab_bench.operation_text.text_10` | %s → %s + ろ紙 ／ ろ過 | `game/scripts/lab_bench.gd:1020` | 表示文（`_operation_text`） | `%s`, `%s` ← `[_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("filtrate", "")))]` |
| `lab_bench.operation_text.text_11` |  ／ 炎色反応 | `game/scripts/lab_bench.gd:1024` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_12` |  ／ 湿式ろ過（付着母液あり） | `game/scripts/lab_bench.gd:1026` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_13` | %s ／ %s %.1f mL で洗浄 | `game/scripts/lab_bench.gd:1028` | 表示文（`_operation_text`） | `%s`, `%s`, `%.1f` ← `[_vessel_name(str(data.get("paper", ""))), _vessel_name(str(data.get("wash", ""))), float(data.get("wash_water_kg", 0)) * 1000]` |
| `lab_bench.operation_text.text_14` | %s ／ 蒸発 %.0f s（出力 %.0f W） | `game/scripts/lab_bench.gd:1030` | 表示文（`_operation_text`） | `%s`, `%.0f`, `%.0f` ← `[vessel, float(data.get("seconds", 0)), float(data.get("power_w", 0))]` |
| `lab_bench.operation_text.text_15` | %s ／ 水基準で %.1f mL を蒸発 | `game/scripts/lab_bench.gd:1032` | 表示文（`_operation_text`） | `%s`, `%.1f` ← `[vessel, float(data.get("water_kg", 0)) * 1000]` |
| `lab_bench.operation_text.text_16` |  ／ 乾燥 | `game/scripts/lab_bench.gd:1034` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_17` | 記録された操作 | `game/scripts/lab_bench.gd:1037` | 表示文（`_operation_text`） | なし |
| `lab_bench.measurement_parts.calibration` | 校正済み | `game/scripts/lab_bench.gd:1060` | 表示文（`_measurement_parts`） | なし |
| `lab_bench.measurement_parts.text` | 未校正 | `game/scripts/lab_bench.gd:1060` | 表示文（`_measurement_parts`） | なし |
| `lab_bench.measurement_text.text` | %s：%s<br>分解能 %s ／ %s ／ 測定時刻 t = %.0f s | `game/scripts/lab_bench.gd:1074` | 表示文（`_measurement_text`） | `%s`, `%s`, `%s`, `%s`, `%.0f` |
| `lab_bench.measurement_tooltip.text` | ± は標準不確かさ（u）です。誤差の上限 %s %s ／ 分解能 %s %s ／ %s<br>測定時刻 t = %.0f s。過去の読取値で、いまの値ではありません。 | `game/scripts/lab_bench.gd:1082` | 表示文（`_measurement_tooltip`） | `%s`, `%s`, `%s`, `%s`, `%s`, `%.0f` |
| `lab_bench.observation_text.text` | 観察（この観察の詳細は表示できません） | `game/scripts/lab_bench.gd:1096` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_2` | 刺激臭のある気体が出ている | `game/scripts/lab_bench.gd:1098` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_3` | 気体が出なくなった | `game/scripts/lab_bench.gd:1099` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_4` | 目立った変化なし | `game/scripts/lab_bench.gd:1100` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_5` | 沈殿が現れた（%s） | `game/scripts/lab_bench.gd:1101` | 表示文（`_observation_text`） | `%s` ← `_color_name(str(details.get("color"` |
| `lab_bench.observation_text.text_6` | 固体が見えなくなった | `game/scripts/lab_bench.gd:1102` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_7` | 濁りが見られる（%s） | `game/scripts/lab_bench.gd:1103` | 表示文（`_observation_text`） | `%s` ← `_color_name(str(details.get("color"` |
| `lab_bench.observation_text.text_8` | 固体が見られる（%s） | `game/scripts/lab_bench.gd:1104` | 表示文（`_observation_text`） | `%s` ← `_color_name(str(details.get("color"` |
| `lab_bench.observation_text.text_9` | 液面が下がった | `game/scripts/lab_bench.gd:1105` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_10` | 炎色： | `game/scripts/lab_bench.gd:1106` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_11` | 強い黄色の炎にかくれて、ほかの色が出ているかは判別できません | `game/scripts/lab_bench.gd:1107` | 表示文（`_observation_text`） | なし |
| `lab_bench.notice_text.text` | 分注器具の許容誤差と残液は数えず、正確に量り取ったものとして扱います。体積は溶媒の液量を基準にした近似です。 | `game/scripts/lab_bench.gd:1113` | 表示文（`_notice_text`） | なし |
| `lab_bench.notice_text.text_2` | この結果には、近似が含まれています。 | `game/scripts/lab_bench.gd:1117`<br>`game/scripts/lab_bench.gd:1118` | 表示文（`_notice_text`） | なし |
| `lab_bench.vessel_name.text` | 容器 | `game/scripts/lab_bench.gd:1136`<br>`game/scripts/lab_bench.gd:1136` | 表示文（`_vessel_name`） | なし |
| `lab_bench.show_error.status_label_text` | ! 操作できませんでした | `game/scripts/lab_bench.gd:1166` | 操作結果の表示（`_show_error`） | なし |
| `lab_bench.show_result_error.error` | この操作はいまはできません。 | `game/scripts/lab_bench.gd:1174` | エラー表示（`_show_result_error`） | なし |

## ledger

画面・部品：帳簿

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `ledger.categories.export` | 輸出 | `game/scripts/ledger.gd:9`<br>`game/scripts/ledger.gd:9` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.transport` | 輸送 | `game/scripts/ledger.gd:10`<br>`game/scripts/ledger.gd:10` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.disposal` | 処分 | `game/scripts/ledger.gd:10`<br>`game/scripts/ledger.gd:10` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.loan` | 借入 | `game/scripts/ledger.gd:11`<br>`game/scripts/ledger.gd:11`<br>`game/scripts/ledger.gd:67`<br>`game/scripts/ledger.gd:376` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.loan_principal` | 返済 | `game/scripts/ledger.gd:11`<br>`game/scripts/ledger.gd:11`<br>`game/scripts/ledger.gd:12`<br>`game/scripts/ledger.gd:12` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.loan_interest` | 利息 | `game/scripts/ledger.gd:12`<br>`game/scripts/ledger.gd:12`<br>`game/scripts/ledger.gd:12`<br>`game/scripts/ledger.gd:12` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.sale` | 販売 | `game/scripts/ledger.gd:13`<br>`game/scripts/ledger.gd:16` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.order_reward` | 発注報酬 | `game/scripts/ledger.gd:13`<br>`game/scripts/ledger.gd:16` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.construction` | 建設 | `game/scripts/ledger.gd:13`<br>`game/scripts/ledger.gd:16` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.fuel_materials` | 燃料・原料 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:15`<br>`game/scripts/ledger.gd:17`<br>`game/scripts/ledger.gd:18` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.wages` | 人件費 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:15`<br>`game/scripts/ledger.gd:17`<br>`game/scripts/ledger.gd:18` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.reagents` | 試薬 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:15`<br>`game/scripts/ledger.gd:17`<br>`game/scripts/ledger.gd:18` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.survey` | 調査 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:17` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.upkeep` | 維持費 | `game/scripts/ledger.gd:19`<br>`game/scripts/ledger.gd:19` | 表示文（`CATEGORIES`） | なし |
| `ledger.loan_names.small` | 小口 | `game/scripts/saved_text.gd:79` | 表示文 | なし |
| `ledger.loan_names.medium` | 中口 | `game/scripts/saved_text.gd:80` | 表示文 | なし |
| `ledger.loan_names.large` | 大口 | `game/scripts/saved_text.gd:81` | 表示文 | なし |
| `ledger.loan_names.long` | 長期借入 | `game/scripts/saved_text.gd:82` | 表示文 | なし |
| `ledger.ready.label` | 帳簿 | `game/scripts/ledger.gd:60` | 表示文（`_ready`） | なし |
| `ledger.ready.income` | 今月の収入 | `game/scripts/ledger.gd:64` | 表示文（`_ready`） | なし |
| `ledger.ready.expenses` | 今月の支出 | `game/scripts/ledger.gd:65` | 表示文（`_ready`） | なし |
| `ledger.ready.net` | 差引 | `game/scripts/ledger.gd:66` | 表示文（`_ready`） | なし |
| `ledger.ready.text` | 日付 | `game/scripts/ledger.gd:85` | 表示文（`_ready`） | なし |
| `ledger.ready.text_2` | 項目 | `game/scripts/ledger.gd:85` | 表示文（`_ready`） | なし |
| `ledger.ready.text_3` | 内容 | `game/scripts/ledger.gd:85` | 表示文（`_ready`） | なし |
| `ledger.ready.text_4` | 金額 | `game/scripts/ledger.gd:85` | 表示文（`_ready`） | なし |
| `ledger.refresh.category_label` | その他 | `game/scripts/ledger.gd:271` | 表示文（`row_text`） | なし |
| `ledger.refresh.amount_label` | 第 %d 日 | `game/scripts/ledger.gd:287` | 表示文（`row_text`） | `%d` ← `int(entry.get("day"` |
| `ledger.render_loans.text` | %s：残り %s、1 日の返済額 %s | `game/scripts/ledger.gd:351` | ラベル・本文（`_render_loans`） | `%s`, `%s`, `%s` ← `[_loan_name(kind), Bar.money(int(loan.get("remaining_balance", 0))), Bar.money(int(loan.get("daily_payment", 0)))]` |
| `ledger.render_loans.label` | 滞納額  | `game/scripts/ledger.gd:354` | ラベル・本文（`_render_loans`） | なし |
| `ledger.render_loans.button` | 繰り上げ返済 | `game/scripts/ledger.gd:355`<br>`game/scripts/ledger.gd:376`<br>`game/scripts/ledger.gd:383` | ボタン（`_render_loans`） | なし |
| `ledger.render_loans.text_2` | %s：%s ／ 年利 %s%% ／ %d 年で返済 | `game/scripts/ledger.gd:357` | ラベル・本文（`_render_loans`） | `%s`, `%s`, `%s`, `%%`, `%d` ← `[_loan_name(kind), Bar.money(int(quote.get("principal", 0))), _rate(quote), int(quote.get("repayment_years", 0))]` |
| `ledger.render_loans.button_2` | 借りる | `game/scripts/ledger.gd:359`<br>`game/scripts/ledger.gd:383` | ボタン（`_render_loans`） | なし |
| `ledger.request_loan.dialog_dialog_text` | 残り %sをまとめて返済します。 | `game/scripts/ledger.gd:380` | 確認ダイアログの本文（`request_loan`） | `%s` ← `Bar.money(int(quote.get("remaining_balance"` |
| `ledger.request_loan.dialog_dialog_text_2` | %sを年利 %s%% で借ります。%d 年間、毎日 %sを返済します。 | `game/scripts/ledger.gd:382` | 確認ダイアログの本文（`request_loan`） | `%s`, `%s`, `%%`, `%d`, `%s` ← `[Bar.money(int(quote.get("principal", 0))), _rate(quote), int(quote.get("repayment_years", 0)), Bar.money(int(quote.get("daily_payment", 0)))]` |
| `ledger.request_loan.button` | 閉じる | `game/scripts/ledger.gd:384` | ラベル・本文（`request_loan`） | なし |
| `ledger.request_loan.text` | この操作はいまはできません。 | `game/scripts/ledger.gd:388` | エラー表示（`request_loan`） | なし |
| `ledger.summary_row` | %s（第 %d〜%d 日の合計・%d 件） | `game/scripts/ledger.gd:286` | 表示文（`row_text`） | `%s`, `%d`, `%d`, `%d` ← `[description, first_day, last_day, count]` |
| `ledger.summary_row_single` | %s（第 %d 日の合計・%d 件） | `game/scripts/ledger.gd:284` | 表示文（`row_text`） | `%s`, `%d`, `%d` ← `[description, first_day, count]` |
| `ledger.summary_note` | 第 %d 日より前の明細は、30 日ごとの合計にまとめています。 | `game/scripts/ledger.gd:194` | ラベル・本文（`refresh`） | `%d` ← `maxi(int(state.get("day"` |
| `ledger.region.route` | %s（%s → %s） | `game/scripts/ledger.gd:335` | 表示文（`region_item`） | `%s`, `%s`, `%s` ← `[label, origin, str(names.get(int(region.destination), ""))]` |
| `ledger.region.single` | %s（%s） | `game/scripts/ledger.gd:336` | 表示文（`region_item`） | `%s`, `%s` ← `[label, origin]` |

## legacy_challenge

画面・部品：研究課題（塩湖の依頼）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `legacy_challenge.quality_findings.bitter` | 苦みがある。 | `game/scripts/legacy_challenge.gd:8` | 表示文（`QUALITY_FINDINGS`） | なし |
| `legacy_challenge.quality_findings.hygroscopic` | 湿気を吸って固まりやすい。 | `game/scripts/legacy_challenge.gd:9` | 表示文（`QUALITY_FINDINGS`） | なし |
| `legacy_challenge.quality_findings.cloudy_when_dissolved` | 水に溶かすと濁る。 | `game/scripts/legacy_challenge.gd:10` | 表示文（`QUALITY_FINDINGS`） | なし |
| `legacy_challenge.ready.label` | 研究課題 | `game/scripts/legacy_challenge.gd:32` | 表示文（`_ready`） | なし |
| `legacy_challenge.ready.button` | 化学式ラボ | `game/scripts/legacy_challenge.gd:36` | ボタン（`_ready`） | なし |
| `legacy_challenge.ready.button_2` | 保存 | `game/scripts/legacy_challenge.gd:37` | ボタン（`_ready`） | なし |
| `legacy_challenge.ready.status_label` | 依頼の条件を確かめ、実験台で調べてください。 | `game/scripts/legacy_challenge.gd:38` | ラベル・本文（`_ready`） | なし |
| `legacy_challenge.ready.request` | 依頼と条件 | `game/scripts/legacy_challenge.gd:44` | 表示文（`_ready`） | なし |
| `legacy_challenge.ready.submission` | 提出する | `game/scripts/legacy_challenge.gd:45` | 表示文（`_ready`） | なし |
| `legacy_challenge.ready.results` | 依頼主の品質検査 | `game/scripts/legacy_challenge.gd:46` | 表示文（`_ready`） | なし |
| `legacy_challenge.refresh.label` | 現在、研究課題はありません。タイトルの「はじめから」で依頼を受け取れます。 | `game/scripts/legacy_challenge.gd:60` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.button` | タイトルへ | `game/scripts/legacy_challenge.gd:61` | ボタン（`refresh`） | なし |
| `legacy_challenge.refresh.label_2` | 依頼主 ／  | `game/scripts/legacy_challenge.gd:69` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_3` | 合格条件（乾燥物基準） | `game/scripts/legacy_challenge.gd:72` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_4` | NaCl 純度  ≥ %.1f 質量%%<br>提出量  ≥ %.2f g | `game/scripts/legacy_challenge.gd:73` | ラベル・本文（`refresh`） | `%.1f`, `%%`, `%.2f` ← `[float(state.conditions.minimum_nacl_mass_fraction) * 100, float(state.conditions.minimum_mass_kg) * 1000]` |
| `legacy_challenge.refresh.label_5` | 検査は依頼主の方法で行います。合否は測定値の中心で判定し、誤差と不確かさを併記します。製法は指定されません。 | `game/scripts/legacy_challenge.gd:74` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_6` | △ ゲーム上の設定<br> | `game/scripts/legacy_challenge.gd:75` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.option` | 提出する固体の容器 | `game/scripts/legacy_challenge.gd:76` | 表示文（`refresh`） | なし |
| `legacy_challenge.refresh.option_2` | 評価に添える主張（任意） | `game/scripts/legacy_challenge.gd:83` | 表示文（`refresh`） | なし |
| `legacy_challenge.refresh.option_3` | 主張を添えずに提出 | `game/scripts/legacy_challenge.gd:84` | 選択肢（`refresh`） | なし |
| `legacy_challenge.refresh.button_2` | 依頼主へ提出・検査 | `game/scripts/legacy_challenge.gd:88` | ボタン（`refresh`） | なし |
| `legacy_challenge.refresh.label_7` | 乾燥した固体か残渣の容器を選んでください。検査で容器の中身は減りません。 | `game/scripts/legacy_challenge.gd:91` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_8` | 検査結果は研究ノートにも残ります。不合格のときは、測定値と工程を見比べて、次の実験を考えましょう。 | `game/scripts/legacy_challenge.gd:92` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_9` | ✓ 合格済み | `game/scripts/legacy_challenge.gd:94` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_10` | ・研究中（未合格） | `game/scripts/legacy_challenge.gd:94` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_11` | 受け取った報酬の合計  %s 銀 | `game/scripts/legacy_challenge.gd:95` | ラベル・本文（`refresh`） | `%s` ← `preload("res` |
| `legacy_challenge.refresh.label_12` | 同じ評価で再び提出しても、報酬は重ねて受け取れません。主張の評価は、記録された証拠に基づきます。 | `game/scripts/legacy_challenge.gd:96` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_13` | まだ提出していません | `game/scripts/legacy_challenge.gd:98` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.label_14` | 依頼主が測った純度と提出量、不合格の理由が、ここに届きます。 | `game/scripts/legacy_challenge.gd:99` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.hint` | 操作のヒント | `game/scripts/legacy_challenge.gd:105` | 表示文（`refresh`） | なし |
| `legacy_challenge.refresh.label_15` | 少量を別の容器に移し、必要なら水で薄め、試薬を加えて観察します。条件を変えるときは、比較用に分取を残しておきましょう。 | `game/scripts/legacy_challenge.gd:106` | ラベル・本文（`refresh`） | なし |
| `legacy_challenge.refresh.button_3` | ヒントを閉じる | `game/scripts/legacy_challenge.gd:107` | ボタン（`refresh`） | なし |
| `legacy_challenge.render_report.box` | ✓ 合格 | `game/scripts/legacy_challenge.gd:121` | 表示文（`_render_report`） | なし |
| `legacy_challenge.render_report.box_2` | × 不合格 | `game/scripts/legacy_challenge.gd:121` | 表示文（`_render_report`） | なし |
| `legacy_challenge.render_report.purity` | 依頼主が測った %s の純度（乾燥物基準）<br> | `game/scripts/legacy_challenge.gd:124` | ラベル・本文（`_render_report`） | `%s` ← `component` |
| `legacy_challenge.render_report.purity_2` | 質量% | `game/scripts/legacy_challenge.gd:124`<br>`game/scripts/legacy_challenge.gd:125` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.mass` | 提出量   | `game/scripts/legacy_challenge.gd:127` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.label` | 商人の所見 | `game/scripts/legacy_challenge.gd:130` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.label_2` | 特に気になる点はありません。 | `game/scripts/legacy_challenge.gd:133` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.label_3` | 品質について追加の所見があります。 | `game/scripts/legacy_challenge.gd:135` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.text` | 提出量が足りません：%.3f %s（必要量 %.2f %s 以上）。 | `game/scripts/legacy_challenge.gd:138` | 表示文（`_render_report`） | `%.3f`, `%s`, `%.2f`, `%s` ← `[float(mass_reading.get("value", 0)) * mass_factor, mass_unit, minimum_mass * mass_factor, mass_unit]` |
| `legacy_challenge.render_report.text_2` | %s の純度が足りません：%.2f 質量%%（必要 %.1f 質量%% 以上）。 | `game/scripts/legacy_challenge.gd:138` | 表示文（`_render_report`） | `%s`, `%.2f`, `%%`, `%.1f`, `%%` ← `[float(mass_reading.get("value", 0)) * mass_factor, mass_unit, minimum_mass * mass_factor, mass_unit]` |
| `legacy_challenge.render_report.label_4` | 製法を研究ノートに保存しました。次は、別の分取で再現できるか確かめましょう。 | `game/scripts/legacy_challenge.gd:141` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.label_5` | ± は標準不確かさ u です。最大誤差と分解能は、値にカーソルを合わせると表示されます。 | `game/scripts/legacy_challenge.gd:142` | ラベル・本文（`_render_report`） | なし |
| `legacy_challenge.render_report.finding_item` | ・%s | `game/scripts/legacy_challenge.gd:135` | ラベル・本文（`_render_report`） | `%s` ← `str(QUALITY_FINDINGS.get(finding` |
| `legacy_challenge.reading_details.text` | 分解能 %.5f %s ／ 標準不確かさ u %.5f %s ／ 最大誤差 ±%.5f %s | `game/scripts/legacy_challenge.gd:151` | 表示文（`_reading_details`） | `%.5f`, `%s`, `%.5f`, `%s`, `%.5f`, `%s` ← `[float(value.resolution) * factor, unit, float(value.standard_uncertainty) * factor, unit, float(value.maximum_error) * factor, unit]` |
| `legacy_challenge.submit_selected.error` | 提出できる容器がありません。実験台に固体の容器を用意してください。 | `game/scripts/legacy_challenge.gd:156` | エラー表示（`submit_selected`） | なし |
| `legacy_challenge.submit_vessel.status_label_text` | 検査結果を研究ノートに記録しました。 | `game/scripts/legacy_challenge.gd:194` | 操作結果の表示（`submit_vessel`） | なし |
| `legacy_challenge.submit_vessel.text` | 合格です。 | `game/scripts/legacy_challenge.gd:194` | 操作結果の表示（`submit_vessel`） | なし |
| `legacy_challenge.submit_vessel.text_2` | 不合格でした。測定値を手がかりに、条件を見直せます。 | `game/scripts/legacy_challenge.gd:194` | 操作結果の表示（`submit_vessel`） | なし |
| `legacy_challenge.save_game.text` | 研究課題・実験台・研究ノートを保存しました。 | `game/scripts/legacy_challenge.gd:200` | 操作結果の表示（`save_game`） | なし |
| `legacy_challenge.result.text` | この操作はいまはできません。 | `game/scripts/legacy_challenge.gd:204` | エラー表示（`_result`） | なし |

## location_cost_chart

画面・部品：立地の比較：費用の内訳グラフ

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `location_cost_chart.names.names` | 原料 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_2` | 燃料 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_3` | アンモニア補給 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_4` | 処分 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_5` | 熱・排出 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_6` | 輸送 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |

## location_map

画面・部品：立地の比較：候補地の地図

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `location_map.draw.salt` | 食塩 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.brine` | 鹹水 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.limestone` | 石灰石 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.fuel_carbon` | 燃料 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.reducing_carbon` | 還元炭素 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.sulfur` | 硫黄 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.sulfuric_acid` | 硫酸 | `game/scripts/location_map.gd:62` | 表示文（`_draw`） | なし |
| `location_map.draw.legend` | 比較に使える、調べたの供給源がありません | `game/scripts/location_map.gd:127` | 表示文（`_draw`） | なし |
| `location_map.get_tooltip.text` | 候補 #%d<br>東 %.2f km ／ 南 %.2f km | `game/scripts/location_map.gd:143` | 表示文（`_get_tooltip`） | `%d`, `%.2f`, `%.2f` ← `[int(item.id), float(item.x_m)/1000.0, float(item.z_m)/1000.0]` |
| `location_map.get_tooltip.text_2` | 候補 #%d ／ %s<br>%s 銀/t-Na₂CO₃<br>東 %.2f km ／ 南 %.2f km<br>△ 仮の値（ゲーム上の簡略化） | `game/scripts/location_map.gd:144` | 表示文（`_get_tooltip`） | `%d`, `%s`, `%s`, `%.2f`, `%.2f` ← `[int(item.id), tr("location_map.get_tooltip.text_3") if item.route == "leblanc" else tr("location_map.get_tooltip.text_4"),Bar.grouped(str(roundi(float(item.total_cost_per_t)))),float(item.x_m)/1000.0,float(item.z_m)/1000.0]` |
| `location_map.get_tooltip.text_3` | 硫酸塩法 | `game/scripts/location_map.gd:144` | 表示文（`_get_tooltip`） | なし |
| `location_map.get_tooltip.text_4` | アンモニア法 | `game/scripts/location_map.gd:144` | 表示文（`_get_tooltip`） | なし |
| `location_map.get_tooltip.text_5` | 候補の数値をクリックすると、内訳と調達経路を表示します。 | `game/scripts/location_map.gd:145` | 表示文（`_get_tooltip`） | なし |

## location_price_chart

画面・部品：立地の比較：価格グラフ

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `location_price_chart.draw.legend` | 銀/t | `game/scripts/location_price_chart.gd:40` | 表示文（`_draw`） | なし |

## location_study

画面・部品：立地の比較

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `location_study.build_ui.label` | 立地比較 | `game/scripts/location_study.gd:111`<br>`game/scripts/location_study.gd:111` | 表示文（`_build_ui`） | なし |
| `location_study.build_ui.notice` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 製品 1 t（Na₂CO₃）あたり | `game/scripts/location_study.gd:115`<br>`game/scripts/location_study.gd:374` | ラベル・本文（`_build_ui`） | なし |
| `location_study.build_ui.text` | 研究前 | `game/scripts/location_study.gd:126` | 表示文（`_build_ui`） | なし |
| `location_study.build_ui.text_2` | 研究後 | `game/scripts/location_study.gd:126` | 表示文（`_build_ui`） | なし |
| `location_study.build_ui.text_3` | 経路：すべて | `game/scripts/location_study.gd:136` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_4` | 経路：鹹水 | `game/scripts/location_study.gd:136` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_5` | 経路：石灰石 | `game/scripts/location_study.gd:136` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_6` | 経路：硫黄 | `game/scripts/location_study.gd:136` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_7` | 経路：燃料 | `game/scripts/location_study.gd:136` | 選択肢（`_build_ui`） | なし |
| `location_study.build_controls.panel` | 比較条件 | `game/scripts/location_study.gd:161` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.option` | 製法 | `game/scripts/location_study.gd:166` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.text` | 両方比較（安い方） | `game/scripts/location_study.gd:168` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_2` | 硫酸塩法 | `game/scripts/location_study.gd:168`<br>`game/scripts/location_study.gd:765` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_3` | アンモニア法 | `game/scripts/location_study.gd:168`<br>`game/scripts/location_study.gd:765` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.option_2` | アンモニア回収の運転条件 | `game/scripts/location_study.gd:175` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.label` | アンモニアの回収 | `game/scripts/location_study.gd:187` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.label_2` | アンモニアの吸収 | `game/scripts/location_study.gd:193` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.option_3` | 硫酸塩法の硫酸 | `game/scripts/location_study.gd:208` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.text_4` | 安い方を自動で選ぶ | `game/scripts/location_study.gd:209` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_5` | 硫酸を購入 | `game/scripts/location_study.gd:209` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_6` | 硫黄から現地で製造 | `game/scripts/location_study.gd:209` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.option_4` | 廃棄物の扱い | `game/scripts/location_study.gd:210` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.text_7` | 敷地内で処分（容量は数えない） | `game/scripts/location_study.gd:211` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_8` | 都市へ搬出 | `game/scripts/location_study.gd:211` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.label_3` | 調査報告の有無（比較用） | `game/scripts/location_study.gd:212` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.knowledge_text` | 石灰石の調査報告を使用 | `game/scripts/location_study.gd:215` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.label_4` | 調べていない原料は、調達に使えません。<br>調べていない資源の実際の量は、表示しません。 | `game/scripts/location_study.gd:218` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_details.panel` | 選択地点の費用内訳 | `game/scripts/location_study.gd:414` | 表示文（`_build_details`） | なし |
| `location_study.build_details.button` | この場所に建てる | `game/scripts/location_study.gd:421`<br>`game/scripts/location_study.gd:917`<br>`game/scripts/location_study.gd:1105` | ボタン（`_build_details`） | なし |
| `location_study.build_details.label` | 調達と出荷（地図上の線） | `game/scripts/location_study.gd:481` | ラベル・本文（`_build_details`） | なし |
| `location_study.build_sensitivity.label` | アンモニア（NH₃）単価の損益分岐 | `game/scripts/location_study.gd:511` | ラベル・本文（`_build_sensitivity`） | なし |
| `location_study.build_sensitivity.price` | 単価（銀/kg） | `game/scripts/location_study.gd:512` | 表示文（`_build_sensitivity`） | なし |
| `location_study.build_sensitivity.label_2` | 紫：研究前 ／ 青緑：研究後 ／ 黄：硫酸塩法 ／ 白：選んだ単価 | `game/scripts/location_study.gd:516` | ラベル・本文（`_build_sensitivity`） | なし |
| `location_study.refresh.text` | この条件の回収率は、まだ測っていません。 | `game/scripts/location_study.gd:588`<br>`game/scripts/location_study.gd:642` | ラベル・本文（`refresh`） | なし |
| `location_study.refresh.status_text` | 比較用の計算 ／ 実現可能 %d 件・候補 %d 件 ／ %s t/日を製品 1 t あたりに換算 | `game/scripts/location_study.gd:595`<br>`game/scripts/location_study.gd:628` | 操作結果の表示（`refresh`） | `%d`, `%d`, `%s` ← `[stage.get("candidates",[]` |
| `location_study.render_stage.map_title_text` | 回収率 %.1f%% | `game/scripts/location_study.gd:661` | ラベル・本文（`_render_stage`） | `%.1f`, `%%` ← `(float(estimate)` |
| `location_study.render_stage.selected_title_text` | 調べたの原料が足りないため、候補がありません。 | `game/scripts/location_study.gd:669` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.selected_total_text` | 算出できません | `game/scripts/location_study.gd:670` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.energy_text` | 調べていない資源は、供給に数えません。 | `game/scripts/location_study.gd:671` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.flow_details_text` | 調達経路はありません。 | `game/scripts/location_study.gd:672` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.legend_text` | 灰色は供給が足りない場所です。数値と最適地は算出できません。「石灰石の調査報告を使用」にチェックを入れると比較できます。 | `game/scripts/location_study.gd:675` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.selected_title_text_2` | 候補 #%d ／ %s<br>東 %.2f km・南 %.2f km | `game/scripts/location_study.gd:678` | ラベル・本文（`_render_stage`） | `%d`, `%s`, `%.2f`, `%.2f` ← `[int(item.id), _route_name(item), float(item.x_m)/1000, float(item.z_m)/1000]` |
| `location_study.render_stage.selected_title_text_3` | 候補 #%d ／ %s%s<br>東 %.2f km・南 %.2f km | `game/scripts/location_study.gd:691` | ラベル・本文（`_render_stage`） | `%d`, `%s`, `%s`, `%.2f`, `%.2f` ← `[int(item.id),_route_name(item),tr("location_study.render_stage.text") if int(item.id)==_best_id(stage) else "",float(item.x_m)/1000,float(item.z_m)/1000]` |
| `location_study.render_stage.text` |  ／ 最安 | `game/scripts/location_study.gd:691` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.selected_total_text_2` | %s 銀/t | `game/scripts/location_study.gd:687`<br>`game/scripts/location_study.gd:692` | ラベル・本文（`_render_stage`） | `%s` ← `"` |
| `location_study.render_stage.energy_text_2` | エネルギー %.3f GJ/t<br>工程 CO₂ %.2f kg/t（輸送の排出は含めていません） | `game/scripts/location_study.gd:697` | ラベル・本文（`_render_stage`） | `%.3f`, `%.2f` ← `[float(item.energy_gj_per_t),float(item.co2_kg_per_t)]` |
| `location_study.render_stage.text_2` | %s  %s kg/t<br>  %.2f km・%s 銀/t | `game/scripts/location_study.gd:700` | 表示文（`_render_stage`） | `%s`, `%s`, `%.2f`, `%s` ← `[_material_name(str(flow.get("material",""))),Bar.grouped("%.1f" % float(flow.get("kg_per_t",0))),float(flow.get("distance_km",0)),whole_silver(float(flow.get("cost_per_t",0)))]` |
| `location_study.render_stage.legend_text_2` | 低費用 ◀ 青緑 — 桃 ▶ 高費用 ／ %s〜%s 銀/t<br>黄枠＝最安 ／ 白枠＝選択中 ／ ×＝経路か供給が足りない ／ 数値をクリックで内訳を表示 | `game/scripts/location_study.gd:702` | ラベル・本文（`_render_stage`） | `%s`, `%s` ← `[Bar.grouped("%.0f" % map.minimum_cost),Bar.grouped("%.0f" % map.maximum_cost)]` |
| `location_study.render_stage.unestimated` | アンモニア法の費用は、この条件の回収率を測るまで見積もれません。 | `game/scripts/location_study.gd:752` | 表示文（`unestimated_text`） | なし |
| `location_study.render_stage.unestimated_limestone` | アンモニア法の費用は、この構成の石灰石の量を測るまで見積もれません。 | `game/scripts/location_study.gd:753` | 表示文（`unestimated_text`） | なし |
| `location_study.render_stage.unestimated_brine` | アンモニア法の費用は、原料の鹹水を分析するまで見積もれません。 | `game/scripts/location_study.gd:754` | 表示文（`unestimated_text`） | なし |
| `location_study.render_stage.recovery_estimate` | アンモニアの回収率（あなたの記録からの推定）：%s | `game/scripts/location_study.gd:734` | ラベル・本文（`_render_recovery_note`） | `%s` ← `str(estimate)` |
| `location_study.render_stage.brine_analysis_note` | 鹹水の組成は、第 %d 日の分析の値で計算しています。 | `game/scripts/location_study.gd:744` | ラベル・本文（`_render_recovery_note`） | `%d` ← `int(stage.brine_analysis_day)` |
| `location_study.render_stage.legend_unestimated` | ？：回収率・石灰石の量・鹹水の組成のどれかをまだ測っていないため、見積もれない | `game/scripts/location_study.gd:689`<br>`game/scripts/location_study.gd:707` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_comparison.comparison_text` | 研究前後の最適地：算出できません | `game/scripts/location_study.gd:771` | ラベル・本文（`_render_comparison`） | なし |
| `location_study.render_comparison.comparison_text_2` | 研究前 #%d → 研究後 #%d<br>%s → %s<br>%s → %s 銀/t（差 %s） | `game/scripts/location_study.gd:773` | ラベル・本文（`_render_comparison`） | `%d`, `%d`, `%s`, `%s`, `%s`, `%s`, `%s` ← `[before.id,after.id,_route_name(before),_route_name(after),whole_silver(float(before.total_cost_per_t)),whole_silver(float(after.total_cost_per_t)),whole_silver(float(after.total_cost_per_t)-float(before.total_cost_per_t), true)]` |
| `location_study.render_comparison.text` | 調べたの供給点が足りません。 | `game/scripts/location_study.gd:774` | ラベル・本文（`_render_comparison`） | なし |
| `location_study.render_branches.text` | 回収率 %s：%s 銀/kg | `game/scripts/location_study.gd:789` | 表示文（`_render_branches`） | `%s`, `%s` ← `[str(recovery), threshold_text]` |
| `location_study.render_branches.unmeasured` | 回収率：まだ測っていません | `game/scripts/location_study.gd:786` | 表示文（`_render_branches`） | なし |
| `location_study.render_branches.text_2` | 分岐なし | `game/scripts/location_study.gd:788` | 表示文（`_render_branches`） | なし |
| `location_study.render_branches.text_3` | 比較できる製法がありません。 | `game/scripts/location_study.gd:790` | 表示文（`_render_branches`） | なし |
| `location_study.render_branches.text_4` | アンモニアの単価が分岐の値より安いとき、アンモニア法が有利です。<br>△ 量と経路は固定し、市場と設備費は含めていません。 | `game/scripts/location_study.gd:791` | 表示文（`_render_branches`） | なし |
| `location_study.show_error.text` | 立地を比べられませんでした。条件を変えて、もう一度試してください。 | `game/scripts/location_study.gd:795` | エラー表示（`_show_error`） | なし |
| `location_study.material_name.salt` | 食塩 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.brine` | 鹹水 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.limestone` | 石灰石 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.fuel_carbon` | 燃料炭素 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.reducing_carbon` | 還元炭素 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.sulfur` | 硫黄 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.ammonia` | アンモニア補給 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.water` | 水 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.product` | 製品 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.sulfuric_acid` | 硫酸 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.solid_waste` | 固体残渣 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.liquid_waste` | 廃液 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.material_name.recovered_acid` | 回収塩酸 | `game/scripts/location_study.gd:799` | 表示文（`_material_name`） | なし |
| `location_study.request_construction.text` | 規模：基準の %s 倍（設計能力 %s kg/日） | `game/scripts/location_study.gd:956` | 選択肢（`request_construction`） | `%s`, `%s` ← `[str(factor), Bar.mass_number(float(variant.product_kg_per_day))]` |
| `location_study.request_construction.scale_only` | 規模：基準の %s 倍 | `game/scripts/location_study.gd:955` | 選択肢（`request_construction`） | `%s` ← `[str(factor)]` |
| `location_study.request_construction.dialog_text` | <br>アンモニアの回収<br>塔の形式： | `game/scripts/location_study.gd:1082` | 確認ダイアログの本文（`request_construction`） | なし |
| `location_study.request_construction.dialog_text_2` | <br>アンモニアの吸収<br>塔の形式： | `game/scripts/location_study.gd:1082` | 確認ダイアログの本文（`request_construction`） | なし |
| `location_study.request_construction.button` | やめる | `game/scripts/location_study.gd:1106` | ラベル・本文（`request_construction`） | なし |
| `location_study.request_construction.status_text` | %sの工場を建てました。第 %d 日から運転を始めます。 | `game/scripts/location_study.gd:1115` | 操作結果の表示（`request_construction`） | `%s`, `%d` ← `[_route_name(item), int(built.get("start_day", SandboxWorkspace.state().day + 1))]` |
| `location_study.construction_text.coordinates` | 東 %.2f km・南 %.2f km | `game/scripts/location_study.gd:1128` | 表示文（`_construction_text`） | `%.2f`, `%.2f` ← `[float(source.get("x_m", 0))/1000.0, float(source.get("z_m", 0))/1000.0]` |
| `location_study.construction_text.source_lines` | 原料の調達先： | `game/scripts/location_study.gd:1131` | 表示文（`_construction_text`） | なし |
| `location_study.construction_text.text` | %s の工場を、東 %.2f km・南 %.2f km の地点に建てます。建設費 %s。<br>%s | `game/scripts/location_study.gd:1139` | 表示文（`_construction_text`） | `%s`, `%.2f`, `%.2f`, `%s`, `%s` ← `[_route_name(item), float(quote.get("x_m", item.x_m))/1000.0, float(quote.get("z_m", item.z_m))/1000.0, cost_text, "\n".join(source_lines)]` |
| `location_study.transport_note` | 輸送費は、いまの交通（建設済みのパイプライン・馬車軌道を含む）で計算しています。 | `game/scripts/location_study.gd:467` | ラベル・本文（`_build_details`） | なし |
| `location_study.build_controls.lead_chamber` | 鉛室法（硫酸） | `game/scripts/location_study.gd:170` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_acid` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 製品 1 t（H₂SO₄）あたり | `game/scripts/location_study.gd:374` | ラベル・本文（`_sync_route`） | なし |
| `location_study.lead_chamber.product` | 製品：硫酸（%s%%） | `game/scripts/location_study.gd:391` | 表示文（`lead_product_text`） | `%s`, `%%` ← `("` |
| `location_study.lead_chamber.conditions` | 鉛室の運転条件 | `game/scripts/location_study.gd:277` | 表示文（`_build_lead_controls`） | なし |
| `location_study.lead_chamber.tower_used` | 使う（%s） | `game/scripts/location_study.gd:289`<br>`game/scripts/location_study.gd:1150` | 表示文（`_build_lead_controls`） | `%s` |
| `location_study.lead_chamber.glover_used` | 使う | `game/scripts/location_study.gd:284` | 選択肢（`_build_lead_controls`） | なし |
| `location_study.request_construction.lead_chamber_scale` | 規模：基準の %s 倍（硫黄 %s kg/日） | `game/scripts/location_study.gd:954` | 選択肢（`request_construction`） | `%s`, `%s` ← `[str(factor), Bar.mass_number(float(variant.sulfur_kg_per_day))]` |
| `location_study.render_stage.above_operating_limit` | 推定の回収率が、この運転条件で届く上限を超えています。上限の値で計算しています。 | `game/scripts/location_study.gd:455`<br>`game/scripts/location_study.gd:738` | ラベル・本文（`_build_details`） | なし |
| `location_study.render_stage.limestone_outside_range` | 推定の石灰石の量が、この構成で計算できる範囲の外です。範囲の端の値で計算しています。 | `game/scripts/location_study.gd:739` | 表示文（`_render_recovery_note`） | なし |
| `location_study.render_stage.above_operating_limit_lead` | 推定の割合が、この運転条件で届く上限を超えています。上限の値で計算しています。 | `game/scripts/location_study.gd:729` | ラベル・本文（`_render_recovery_note`） | なし |
| `location_study.investment.amounts` | 建設費 %s 銀 ／ 今の資金 %s 銀 | `game/scripts/location_study.gd:856` | 表示文（`investment_text`） | `%s`, `%s` ← `[cost_text, whole_silver(float(Bar.read_state(self).get("funds", 0)))]` |
| `location_study.investment.insufficient` | 今の資金では建てられません。帳簿の画面で借りられます。 | `game/scripts/location_study.gd:446`<br>`game/scripts/location_study.gd:936` | ラベル・本文（`_build_details`） | なし |
| `location_study.brine_comparison_note` | 硫酸塩法の塩は、湖から不純物のない塩として受け取るものとして計算しています。アンモニア法は鹹水を精製します。 | `game/scripts/location_study.gd:484` | ラベル・本文（`_build_details`） | なし |
| `location_study.purification.heading` | 鹹水の精製 | `game/scripts/location_study.gd:989` | ラベル・本文（`request_construction`） | なし |
| `location_study.purification.method_label` | 精製の方法 | `game/scripts/location_study.gd:991` | ラベル・本文（`request_construction`） | なし |
| `location_study.purification.method_lime_soda` | 石灰とソーダ灰で精製する | `game/scripts/location_study.gd:995` | 選択肢（`request_construction`） | なし |
| `location_study.purification.method_bypass` | 精製しない | `game/scripts/location_study.gd:997` | 選択肢（`request_construction`） | なし |
| `location_study.purification.lime_ratio` | 石灰の量：化学量論量の {倍率} 倍 | `game/scripts/location_study.gd:1057` | ラベル・本文（`request_construction`） | `{倍率}` |
| `location_study.purification.soda_ratio` | ソーダ灰の量：化学量論量の {倍率} 倍 | `game/scripts/location_study.gd:1058` | ラベル・本文（`request_construction`） | `{倍率}` |
| `location_study.purification.settling_time` | 沈降の時間 {時間} 時間 | `game/scripts/location_study.gd:1059` | ラベル・本文（`request_construction`） | `{時間}` |
| `location_study.purification.description` | 鹹水のマグネシウムとカルシウムを、石灰とソーダ灰で沈めて除きます。除かないと、塔の中の沈殿や製品の不純物になります。 | `game/scripts/location_study.gd:1037` | ラベル・本文（`request_construction`） | なし |
| `location_study.purification.unanalysed` | 鹹水を分析していないため、精製の薬剤の量と日量は見積もれません。 | `game/scripts/location_study.gd:1040` | ラベル・本文（`request_construction`） | なし |

## mine

画面・部品：mine

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `mine.panel.heading` | 採掘所 | `game/scripts/mine_panel.gd:63` | ラベル・本文（`_init`） | なし |
| `mine.panel.description` | 調べて見つけた鉱床から鉱石を掘り、主成分をこの地域の倉庫へ運びます。 | `game/scripts/mine_panel.gd:69` | ラベル・本文（`_init`） | なし |
| `mine.panel.no_deposit` | この地点には、まだ見つけた鉱床がありません。調査で鉱床を見つけてから建ててください。 | `game/scripts/mine_panel.gd:161` | 表示文（`error_text`） | なし |
| `mine.panel.start` | 採掘所を建てる | `game/scripts/mine_panel.gd:72` | ボタン（`_init`） | なし |
| `mine.panel.rate` | 1 日に掘る量 | `game/scripts/mine_panel.gd:129` | ラベル・本文（`_rate_row`） | なし |
| `mine.panel.unit` | t | `game/scripts/mine_panel.gd:138` | 表示文（`_rate_row`） | なし |
| `mine.panel.build` | 建設する | `game/scripts/mine_panel.gd:93` | ボタン（`_init`） | なし |
| `mine.panel.cancel` | やめる | `game/scripts/mine_panel.gd:96`<br>`game/scripts/mine_panel.gd:339` | ボタン（`_init`） | なし |
| `mine.quote.construction` | 建設費 %s 銀 | `game/scripts/mine_panel.gd:245` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.construction_silver)))` |
| `mine.quote.crew` | 人員 %d 人 | `game/scripts/mine_panel.gd:246` | ラベル・本文（`_render_quote`） | `%d` ← `int(quote.crew)` |
| `mine.quote.daily` | 1 日の費用 %s 銀（人件費・維持費・動力・運賃） | `game/scripts/mine_panel.gd:247` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.daily_silver)))` |
| `mine.quote.item` | 倉庫に入る品目：%s（調べた品位 %s%% の鉱石から） | `game/scripts/mine_panel.gd:248` | ラベル・本文（`_render_quote`） | `%s`, `%s`, `%%` ← `[item_name(str(quote.cargo)), "%.1f" % float(quote.surveyed_grade_percent)]` |
| `mine.quote.note` | 鉱石は採掘所で主成分だけに分けて倉庫へ運ぶものとして扱っています（実際の精製の工程は省いています）。 | `game/scripts/mine_panel.gd:86` | ラベル・本文（`_init`） | なし |
| `mine.result.built` | 採掘所を建てました（%s、1 日 %s t）。 | `game/scripts/mine_panel.gd:262` | ラベル・本文（`build`） | `%s`, `%s` ← `[item_name(str(built.mine.cargo)), Map._tonnes(float(built.mine.ore_t_per_day))]` |
| `mine.result.rate_changed` | 班の人数を変えるため、%d 日後から新しい量で掘ります。 | `game/scripts/mine_panel.gd:310` | ラベル・本文（`apply_rate`） | `%d` ← `int(changed_rate.get("days"` |
| `mine.status.stopped` | 停止中 | `game/scripts/mine_panel.gd:27`<br>`game/scripts/mine_panel.gd:270` | 表示文 | なし |
| `mine.rate.apply` | 変更する | `game/scripts/mine_panel.gd:142` | ボタン（`_rate_row`） | なし |
| `mine.mined` | これまでに掘った量 %s t | `game/scripts/mine_panel.gd:279` | ラベル・本文（`_render_mine`） | `%s` ← `Map._tonnes(float(mine.get("mined_t"` |
| `mine.button.remove` | 撤去 | `game/scripts/mine_panel.gd:118`<br>`game/scripts/mine_panel.gd:334`<br>`game/scripts/mine_panel.gd:338` | ボタン（`_init`） | なし |
| `mine.confirm.remove` | 採掘所を撤去します。建設費は戻りません。 | `game/scripts/mine_panel.gd:337` | 確認ダイアログの本文（`confirm_remove`） | なし |
| `mine.reason.exhausted` | 鉱床を掘り尽くしました。 | `game/scripts/mine_panel.gd:295` | 表示文（`reason_lines`） | なし |
| `mine.reason.no_route` | 採掘所から倉庫まで運ぶ道がありません。 | `game/scripts/mine_panel.gd:297` | 表示文（`reason_lines`） | なし |
| `mine.error.unsupported_mineral` | この鉱物は、いまは使い道がないため掘れません。 | `game/scripts/mine_panel.gd:162` | エラー表示（`error_text`） | なし |
| `mine.error.already_mined` | この鉱床には、すでに採掘所があります。 | `game/scripts/mine_panel.gd:163` | エラー表示（`error_text`） | なし |
| `mine.error.no_route` | この地点から倉庫まで運ぶ道がありません。 | `game/scripts/mine_panel.gd:164` | エラー表示（`error_text`） | なし |
| `mine.error.funds` | 資金が足りません（必要 %s 銀）。 | `game/scripts/mine_panel.gd:165` | エラー表示（`error_text`） | `%s` ← `Bar.grouped(str(int(error.get("required"` |
| `mine.error.factory_site` | 採掘所を建てるには、この地域に工場用地が必要です。惑星の画面で置いてください。 | `game/scripts/mine_panel.gd:166` | エラー表示（`error_text`） | なし |
| `mine.supply.warehouse` | %s：倉庫の%sを使います | `game/scripts/regional_inventory.gd:418` | 表示文（`supply_lines`） | `%s`, `%s` ← `[name, name]` |
| `mine.supply.deposit` | %s：鉱床から直接運びます | `game/scripts/regional_inventory.gd:419` | 表示文（`supply_lines`） | `%s` ← `name` |
| `mine.supply.merchant` | %s：%s の商人から買います（%s 銀/kg） | `game/scripts/regional_inventory.gd:422` | 表示文（`supply_lines`） | `%s`, `%s`, `%s` ← `[name, city, str(float(price)).trim_suffix(".0") if price != null else "？"]` |

## notebook_bench

画面・部品：実験台から研究ノートへの記録フォーム

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `notebook_bench.record_dialog.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_bench.gd:12` | エラー表示（`record_dialog`） | なし |
| `notebook_bench.record_dialog.dialog` | 手順を保存 | `game/scripts/notebook_bench.gd:16` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.dialog_2` | いまの実験をノートに記録 | `game/scripts/notebook_bench.gd:16` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.purpose` | 実験の目的（短い自由記述） | `game/scripts/notebook_bench.gd:18` | 入力欄の見出し（`record_dialog`） | なし |
| `notebook_bench.record_dialog.option` | 対象試料 | `game/scripts/notebook_bench.gd:19` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.option_2` | ＋ 新しい試料ラベル | `game/scripts/notebook_bench.gd:20` | 選択肢（`record_dialog`） | なし |
| `notebook_bench.record_dialog.sample_name` | 新しい試料のラベル（例：試料 A） | `game/scripts/notebook_bench.gd:24` | 入力欄の見出し（`record_dialog`） | なし |
| `notebook_bench.record_dialog.sample_name_text` | 試料 A | `game/scripts/notebook_bench.gd:25` | ラベル・本文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.method` | 手法名（同じ手法かどうかの判定に使います） | `game/scripts/notebook_bench.gd:26` | 入力欄の見出し（`record_dialog`） | なし |
| `notebook_bench.record_dialog.method_text` | pH測定 | `game/scripts/notebook_bench.gd:27` | ラベル・本文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.aliquot` | 分取の名前（申告値。別の分取かどうかの判定に使います） | `game/scripts/notebook_bench.gd:28` | 入力欄の見出し（`record_dialog`） | なし |
| `notebook_bench.record_dialog.aliquot_text` | 分取-%03d | `game/scripts/notebook_bench.gd:29` | ラベル・本文（`record_dialog`） | `%03d` ← `next` |
| `notebook_bench.record_dialog.game_day` | 日付（ゲーム内の日数） | `game/scripts/notebook_bench.gd:30` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.volume_enabled_text` | 添加体積を条件として申告する | `game/scripts/notebook_bench.gd:32` | ラベル・本文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.volume` | 添加体積 / mL | `game/scripts/notebook_bench.gd:34` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.label` | △ 申告した条件は、実際の準備と合わせてください。体積は、溶液の中身から逆算されません。 | `game/scripts/notebook_bench.gd:35` | ラベル・本文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.title` | 手順の名前（必須） | `game/scripts/notebook_bench.gd:38` | 入力欄の見出し（`record_dialog`） | なし |
| `notebook_bench.record_dialog.notes` | メモ（任意） | `game/scripts/notebook_bench.gd:39` | 入力欄の見出し（`record_dialog`） | なし |
| `notebook_bench.record_dialog.error_2` | 未入力の欄があります。目的・試料・手法・分取の名前（手順として保存するときは手順の名前も）を入力してください。 | `game/scripts/notebook_bench.gd:42` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.text` | 記録 #%03d を%s保存しました。 | `game/scripts/notebook_bench.gd:75` | 表示文（`record_dialog`） | `%03d`, `%s` ← `[next, tr("notebook_bench.record_dialog.text_2") if as_template else tr("notebook_bench.record_dialog.text_3")]` |
| `notebook_bench.record_dialog.text_2` | 手順と一緒に | `game/scripts/notebook_bench.gd:75` | 表示文（`record_dialog`） | なし |
| `notebook_bench.record_dialog.text_3` | ノートに | `game/scripts/notebook_bench.gd:75` | 表示文（`record_dialog`） | なし |
| `notebook_bench.derive_dialog.error` | 元にする手順がありません。先に実験台の「手順を保存」で保存してください。 | `game/scripts/notebook_bench.gd:85` | エラー表示（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.dialog` | 条件を1つ変えて再実験 | `game/scripts/notebook_bench.gd:87` | 表示文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.option` | 元の手順 | `game/scripts/notebook_bench.gd:89` | 表示文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.option_2` | 変更する条件（1つ） | `game/scripts/notebook_bench.gd:92` | 表示文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.new_value` | 変更後の値 | `game/scripts/notebook_bench.gd:95` | 表示文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.title` | 新しい手順の名前 | `game/scripts/notebook_bench.gd:96` | 入力欄の見出し（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.label` | 新しい実験台で、元の手順の操作をもう一度行います。いまの実験が必要なら、先にノートに記録して保存してください。 | `game/scripts/notebook_bench.gd:97` | ラベル・本文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.text` | 操作に結び付く条件です。単位：  | `game/scripts/notebook_bench.gd:104` | ラベル・本文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.text_2` | 外部で準備した量の申告値で、操作は変わりません。単位：  | `game/scripts/notebook_bench.gd:104` | ラベル・本文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.text_3` |  ／ 派生 | `game/scripts/notebook_bench.gd:112` | ラベル・本文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.ok_button_text` | 再実験する | `game/scripts/notebook_bench.gd:117` | 確認ダイアログのボタン（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.error_2` | この手順には、変えられる条件がありません。 | `game/scripts/notebook_bench.gd:121` | 表示文（`derive_dialog`） | なし |
| `notebook_bench.derive_dialog.text_4` | 新しい手順 #%d で再実験しました。結果をノートに記録してください。 | `game/scripts/notebook_bench.gd:139` | 表示文（`derive_dialog`） | `%d` ← `template_id)` |
| `notebook_bench.dialog.ok_button_text` | 登録 | `game/scripts/notebook_bench.gd:147` | 確認ダイアログのボタン（`_dialog`） | なし |
| `notebook_bench.dialog.cancel_button_text` | 閉じる | `game/scripts/notebook_bench.gd:148` | 確認ダイアログの取消ボタン（`_dialog`） | なし |

## notebook_graph

画面・部品：研究ノート：比較グラフ

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `notebook_graph.units.fraction` | 割合 | `game/scripts/notebook_graph.gd:8` | 表示文（`UNITS`） | なし |
| `notebook_graph.x_title.x_title` | 条件 | `game/scripts/notebook_graph.gd:13` | 表示文（`x_title`） | なし |
| `notebook_graph.y_title.y_title` | 測定値 | `game/scripts/notebook_graph.gd:14`<br>`game/scripts/notebook_graph.gd:25` | 表示文（`y_title`） | なし |
| `notebook_graph.message.message` | 記録と軸を選ぶと、測定値を比較できます。 | `game/scripts/notebook_graph.gd:15` | 表示文（`message`） | なし |
| `notebook_graph.set_series.kelvin` | 温度 | `game/scripts/notebook_graph.gd:25` | 表示文（`set_series`） | なし |
| `notebook_graph.set_series.kilogram` | 質量 | `game/scripts/notebook_graph.gd:25` | 表示文（`set_series`） | なし |
| `notebook_graph.set_series.cubic_metre` | 体積 | `game/scripts/notebook_graph.gd:25` | 表示文（`set_series`） | なし |
| `notebook_graph.draw.legend` | グラフに描ける数値の範囲を超えています。 | `game/scripts/notebook_graph.gd:58`<br>`game/scripts/research_notebook.gd:1244` | 表示文（`_draw`） | なし |
| `notebook_graph.draw.legend_2` | グラフに収まりません。条件の範囲を絞って選び直してください。 | `game/scripts/notebook_graph.gd:73`<br>`game/scripts/notebook_graph.gd:78` | 表示文（`_draw`） | なし |
| `notebook_graph.get_tooltip.text` | 記録 #%d ／ 操作 %d<br>横軸 %.5f ± %.5f %s<br>縦軸 %.5f ± %.5f %s<br>「±」は標準不確かさ u です。誤差上限とは異なります。 | `game/scripts/notebook_graph.gd:119` | 表示文（`_get_tooltip`） | `%d`, `%d`, `%.5f`, `%.5f`, `%s`, `%.5f`, `%.5f`, `%s` |
| `notebook_graph.get_tooltip.text_2` | 誤差棒は標準不確かさ u を表します。点の補間や平均はしていません。 | `game/scripts/notebook_graph.gd:123` | 表示文（`_get_tooltip`） | なし |
| `notebook_graph.units.kilogram_per_day` | kg/日 | `game/scripts/notebook_graph.gd:9` | 表示文（`UNITS`） | なし |
| `notebook_graph.units.gram_per_kg_liquor` | g（母液 1 kg あたり） | `game/scripts/notebook_graph.gd:9` | 表示文（`UNITS`） | なし |

## notebook_workspace

画面・部品：研究ノートの保存・読込（エラー表示）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `notebook_workspace.record_current.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:107`<br>`game/scripts/notebook_workspace.gd:107` | エラー表示（`record_current`） | なし |
| `notebook_workspace.save_workspace.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:122`<br>`game/scripts/notebook_workspace.gd:122` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_2` | 保存データが大きすぎます。 | `game/scripts/notebook_workspace.gd:146`<br>`game/scripts/notebook_workspace.gd:146`<br>`game/scripts/notebook_workspace.gd:149`<br>`game/scripts/notebook_workspace.gd:149`<br>`game/scripts/notebook_workspace.gd:152`<br>`game/scripts/notebook_workspace.gd:152`<br>`game/scripts/notebook_workspace.gd:160`<br>`game/scripts/notebook_workspace.gd:160`<br>`game/scripts/notebook_workspace.gd:186`<br>`game/scripts/notebook_workspace.gd:186`<br>`game/scripts/notebook_workspace.gd:356` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_3` | 保存先を開けませんでした。保存先の空き容量と書き込み権限を確かめてください。 | `game/scripts/notebook_workspace.gd:167`<br>`game/scripts/notebook_workspace.gd:167` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_4` | 保存データを書き込めませんでした。保存先の空き容量を確かめてください。 | `game/scripts/notebook_workspace.gd:173`<br>`game/scripts/notebook_workspace.gd:173` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_5` | 保存データを置き換えられませんでした。前の保存はそのまま残っています。 | `game/scripts/notebook_workspace.gd:175`<br>`game/scripts/notebook_workspace.gd:175` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.load_workspace.error` | 保存データがありません。先に「保存」で保存してください。 | `game/scripts/notebook_workspace.gd:181`<br>`game/scripts/notebook_workspace.gd:181` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_2` | 保存データを開けませんでした。 | `game/scripts/notebook_workspace.gd:184`<br>`game/scripts/notebook_workspace.gd:184` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_3` | 保存データを読み込めませんでした。 | `game/scripts/notebook_workspace.gd:191`<br>`game/scripts/notebook_workspace.gd:191` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_4` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:197`<br>`game/scripts/notebook_workspace.gd:197` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_5` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:209`<br>`game/scripts/notebook_workspace.gd:209` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_6` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:217`<br>`game/scripts/notebook_workspace.gd:217` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_7` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:220`<br>`game/scripts/notebook_workspace.gd:220` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_8` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:229`<br>`game/scripts/notebook_workspace.gd:229` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_9` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:234`<br>`game/scripts/notebook_workspace.gd:234` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_10` | 施設の配置を復元できません：  | `game/scripts/notebook_workspace.gd:238` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_11` | 配置に問題があります | `game/scripts/notebook_workspace.gd:238` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_12` | 経済・地域の保存データを読み取れません。 | `game/scripts/notebook_workspace.gd:248`<br>`game/scripts/notebook_workspace.gd:248`<br>`game/scripts/notebook_workspace.gd:356` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_13` | 経済と地域の日付が食い違っています。 | `game/scripts/notebook_workspace.gd:258`<br>`game/scripts/notebook_workspace.gd:258`<br>`game/scripts/notebook_workspace.gd:356` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_14` | 保存データの速度の値が正しくありません。 | `game/scripts/notebook_workspace.gd:260`<br>`game/scripts/notebook_workspace.gd:260`<br>`game/scripts/notebook_workspace.gd:356` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_15` | 保存データの経過時間の値が正しくありません。 | `game/scripts/notebook_workspace.gd:262`<br>`game/scripts/notebook_workspace.gd:262`<br>`game/scripts/notebook_workspace.gd:266`<br>`game/scripts/notebook_workspace.gd:266`<br>`game/scripts/notebook_workspace.gd:356` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_16` | 操作または保存データの内容を読み取れません。 | `game/scripts/notebook_workspace.gd:277`<br>`game/scripts/notebook_workspace.gd:277`<br>`game/scripts/notebook_workspace.gd:282`<br>`game/scripts/notebook_workspace.gd:282`<br>`game/scripts/notebook_workspace.gd:287`<br>`game/scripts/notebook_workspace.gd:287`<br>`game/scripts/notebook_workspace.gd:356` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.failure.text` | サンドボックスを開始できません。 | `game/scripts/notebook_workspace.gd:356` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_2` | 実験台を開けません。 | `game/scripts/notebook_workspace.gd:356` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_3` | 倉庫の保存データを読み取れません。 | `game/scripts/notebook_workspace.gd:356` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_4` | 経済の保存データを読み取れません。 | `game/scripts/notebook_workspace.gd:356` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_5` | 経済と物流の日付が食い違っています。 | `game/scripts/notebook_workspace.gd:356` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.message` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:354`<br>`game/scripts/notebook_workspace.gd:358` | 表示文（`failure`） | なし |
| `notebook_workspace.record_process.error` | 先に「計算」を押してから、「ノートに記録」を押してください。 | `game/scripts/notebook_workspace.gd:365`<br>`game/scripts/notebook_workspace.gd:365` | エラー表示（`record_process`） | なし |

## orders

画面・部品：発注

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `orders.order_states.offered` | 募集中 | `game/scripts/orders.gd:6` | 表示文（`ORDER_STATES`） | なし |
| `orders.order_states.accepted` | 受注中 | `game/scripts/orders.gd:6` | 表示文（`ORDER_STATES`） | なし |
| `orders.order_states.delivered` | 納品済み | `game/scripts/orders.gd:6` | 表示文（`ORDER_STATES`） | なし |
| `orders.order_states.expired` | 期限切れ | `game/scripts/orders.gd:6` | 表示文（`ORDER_STATES`） | なし |
| `orders.order_states.declined` | 辞退済み | `game/scripts/orders.gd:6` | 表示文（`ORDER_STATES`） | なし |
| `orders.ready.label` | 特別発注 | `game/scripts/orders.gd:24` | 表示文（`_ready`） | なし |
| `orders.ready.button` | 保存 | `game/scripts/orders.gd:28` | ボタン（`_ready`） | なし |
| `orders.ready.label_2` | 価格・報酬・条件は、ゲームのために設定した値です。 | `game/scripts/orders.gd:47` | ラベル・本文（`_ready`） | なし |
| `orders.refresh.label` | いまは発注がありません。日数が進むと新しい発注が届きます。 | `game/scripts/orders.gd:78` | ラベル・本文（`refresh`） | なし |
| `orders.refresh.label_2` | %s の純度 %s%% 以上（乾燥物基準） | `game/scripts/orders.gd:99` | ラベル・本文（`refresh`） | `%s`, `%s`, `%%` ← `[str(state.get("component", "NaCl")), _number(float(state.get("minimum_purity", 0)) * 100)]` |
| `orders.refresh.label_3` | 数量 %s 以上 | `game/scripts/orders.gd:100` | ラベル・本文（`refresh`） | `%s` ← `quantity(float(state.get("minimum_mass_kg"` |
| `orders.refresh.label_4` | 期限：受注から %d 日 | `game/scripts/orders.gd:101` | ラベル・本文（`refresh`） | `%d` ← `int(state.get("deadline_days"` |
| `orders.refresh.label_5` | 報酬  | `game/scripts/orders.gd:102` | ラベル・本文（`refresh`） | なし |
| `orders.refresh.button` | 受注する | `game/scripts/orders.gd:107` | ボタン（`refresh`） | なし |
| `orders.refresh.button_2` | 辞退する | `game/scripts/orders.gd:110` | ボタン（`refresh`） | なし |
| `orders.refresh.option` | 納品する品： | `game/scripts/orders.gd:112` | 表示文（`refresh`） | なし |
| `orders.refresh.button_3` | 納品する | `game/scripts/orders.gd:117` | ボタン（`refresh`） | なし |
| `orders.refresh.label_6` | 条件に合う品がありません。乾いた結晶を倉庫か容器に用意してください。 | `game/scripts/orders.gd:130` | ラベル・本文（`refresh`） | なし |
| `orders.result.text` | この操作はいまはできません。 | `game/scripts/orders.gd:228` | エラー表示（`_result`） | なし |
| `orders.state_text.text` | 受注中（残り %d 日） | `game/scripts/orders.gd:250` | 表示文（`_state_text`） | `%d` ← `int(order.get("remaining_days"` |
| `orders.state_text.text_2` | この発注の状態を読み込めませんでした。 | `game/scripts/orders.gd:251` | 表示文（`_state_text`） | なし |
| `orders.refresh.destination` | 納め先：%s（%s） | `game/scripts/orders.gd:167` | 表示文（`destination_text`） | `%s`, `%s` ← `[city, region]` |
| `orders.submit.wrong_region` | この発注は %s で納めます。品物を %s の倉庫へ送ってから納めてください。 | `game/scripts/sandbox_workspace.gd:249` | 表示文（`wrong_region_text`） | `%s`, `%s` ← `[RegionWorkspace.city_name(where), RegionWorkspace.region_name(where)]` |

## planet

画面・部品：惑星（地図・地域パネル・別の地域へ送る・輸送中の荷）

地域名・都市名のキー（`planet.region.*` `planet.city.*`）は `data/planet/planet.toml` の `name_key` / `city_name_key` が指します。キー名を変えないでください。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `planet.screen.title` | 惑星 | `game/scripts/planet.gd:75` | 表示文（`_ready`） | なし |
| `planet.map.city` | %s 人口 約 %d 万人 | `game/scripts/planet.gd:244`<br>`game/scripts/planet_map.gd:253` | ラベル・本文（`_render_panel`） | `%s`, `%d` ← `[tr(str(item.city_name_key)), int(item.population_ten_thousands)]` |
| `planet.map.note` | 惑星の地図は大まかな配置です。地域の中の地形は、拠点を置いてから分かります。 | `game/scripts/planet.gd:106` | ラベル・本文（`_build_overlays`） | なし |
| `planet.map.shipment_tooltip` | %s %s kg → %s（第 %d 日着） | `game/scripts/planet_map.gd:349` | 表示文（`_get_tooltip`） | `%s`, `%s`, `%s`, `%d` ← `[str(shipment.cargo_label), kg_text(float(shipment.kg)), tr(str(destination.get("name_key", ""))), int(shipment.arrival_day)]` |
| `planet.route.days` | %d 日 | `game/scripts/planet_map.gd:214` | 表示文（`_draw`） | `%d` ← `int(route.days)` |
| `planet.stage.rumor` | 伝聞 | `game/scripts/planet.gd:17` | 表示文（`STAGES`） | なし |
| `planet.stage.surveyed` | 踏査済み | `game/scripts/planet.gd:18` | 表示文（`STAGES`） | なし |
| `planet.stage.established` | 拠点あり | `game/scripts/planet.gd:19` | 表示文（`STAGES`） | なし |
| `planet.legend.title` | 凡例 | `game/scripts/planet.gd:129` | 表示文（`_build_overlays`） | なし |
| `planet.legend.rumor` | ？ 伝聞 | `game/scripts/planet.gd:130` | 表示文（`_build_overlays`） | なし |
| `planet.legend.surveyed` | ◇ 踏査済み | `game/scripts/planet.gd:130` | 表示文（`_build_overlays`） | なし |
| `planet.legend.established` | □ 拠点あり | `game/scripts/planet.gd:130` | 表示文（`_build_overlays`） | なし |
| `planet.legend.road` | ── 街道 | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.legend.sea` | - - 海路 | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.legend.shipment` | ▲ 輸送中の荷 | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.legend.expedition` | ◆ 踏査隊 | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.panel.none` | 地図の地域を選んでください。 | `game/scripts/planet.gd:238` | ラベル・本文（`_render_panel`） | なし |
| `planet.panel.rumor_note` | 商人から聞いた話しか分かっていません。踏査隊を送ると、気候と地質、主な資源の種類が分かります。 | `game/scripts/planet.gd:285` | ラベル・本文（`_render_rumor`） | なし |
| `planet.panel.send_expedition` | 踏査隊を送る（%s 銀・%d 日） | `game/scripts/planet.gd:293` | ボタン（`_render_rumor`） | `%s`, `%d` ← `[Bar.grouped(str(int(quote.cost))), int(quote.days)]` |
| `planet.panel.expedition_pending` | 踏査隊が向かっています。第 %d 日に報告が届きます。 | `game/scripts/planet.gd:287`<br>`game/scripts/planet.gd:457`<br>`game/scripts/planet_map.gd:352` | ラベル・本文（`_render_rumor`） | `%d` ← `int(item.expedition.arrival_day)` |
| `planet.panel.report_title` | 踏査の報告（第 %d 日） | `game/scripts/planet.gd:308` | ラベル・本文（`_render_report`） | `%d` ← `int(item.report.day)` |
| `planet.panel.climate` | 気候 | `game/scripts/planet.gd:300` | 表示文（`report_rows`） | なし |
| `planet.panel.geology` | 地質 | `game/scripts/planet.gd:301` | 表示文（`report_rows`） | なし |
| `planet.panel.resources` | 資源の種類 | `game/scripts/planet.gd:302` | 表示文（`report_rows`） | なし |
| `planet.panel.establish` | 拠点を置く | `game/scripts/planet.gd:361` | ボタン（`_render_surveyed`） | なし |
| `planet.panel.bases` | 拠点 | `game/scripts/planet.gd:367` | ラベル・本文（`_render_established`） | なし |
| `planet.panel.warehouse` | 倉庫の主な品目 | `game/scripts/planet.gd:378` | ラベル・本文（`_render_established`） | なし |
| `planet.panel.warehouse_empty` | 倉庫は空です。 | `game/scripts/planet.gd:382`<br>`game/scripts/planet.gd:541` | ラベル・本文（`_render_established`） | なし |
| `planet.panel.view_region` | この地域を見る | `game/scripts/planet.gd:391` | ボタン（`_render_established`） | なし |
| `planet.panel.cannot_open` | この地域の画面は、まだ開けません。 | `game/scripts/planet.gd:472`<br>`game/scripts/planet.gd:477` | 表示文（`view_region`） | なし |
| `planet.base.research_station` | 研究支所 | `game/scripts/planet.gd:45` | 表示文（`BASES`） | なし |
| `planet.base.pilot_base` | パイロット拠点 | `game/scripts/planet.gd:46` | 表示文（`BASES`） | なし |
| `planet.base.factory_site` | 工場用地 | `game/scripts/planet.gd:47` | 表示文（`BASES`） | なし |
| `planet.base.research_station_note` | 試料の採取と分析ができる小さな拠点。 | `game/scripts/planet.gd:45` | 表示文（`BASES`） | なし |
| `planet.base.pilot_base_note` | 小さな試験装置を運転できる拠点。 | `game/scripts/planet.gd:46` | 表示文（`BASES`） | なし |
| `planet.base.factory_site_note` | 工場を建てられる用地と倉庫。 | `game/scripts/planet.gd:47` | 表示文（`BASES`） | なし |
| `planet.base.central` | 中央研究所 | `game/scripts/planet.gd:371` | ラベル・本文（`_render_established`） | なし |
| `planet.notice.surveyed` | %sの踏査：気候は%s。地質は%s。見つかった資源の種類：%s。 | `game/scripts/planet.gd:418` | 表示文（`report_sentence`） | `%s`, `%s`, `%s`, `%s` ← `[str(TranslationServer.translate(name_key)), climate_name(str(report.climate)), geology_text(report.geology), resource_text(report.resources)]` |
| `planet.notice.established` | %s に %s を置きました。第 %d 日から地域の様子が分かります。 | `game/scripts/planet.gd:465` | 表示文（`establish`） | `%s`, `%s`, `%d` ← `[region_name(number), BASES[kind]` |
| `planet.notice.sent` | %s %s kg を %s へ送りました。第 %d 日に届く予定です。 | `game/scripts/planet.gd:613` | 表示文（`send_shipment`） | `%s`, `%s`, `%s`, `%d` ← `[str(response.cargo_label), MapView.kg_text(float(response.kg)), region_name(int(response.to)), int(response.arrival_day)]` |
| `planet.notice.arrived` | %s から %s %s kg が届きました。 | `game/scripts/planet.gd:428` | 表示文（`notice_lines`） | `%s`, `%s`, `%s` ← `[region_name(int(notice.from)), str(notice.cargo_label), MapView.kg_text(float(notice.kg))]` |
| `planet.ship.title` | 別の地域へ送る | `game/scripts/planet.gd:392`<br>`game/scripts/planet.gd:495` | ボタン（`_render_established`） | なし |
| `planet.ship.quote` | %d 日で届きます。輸送費 %s 銀。 | `game/scripts/planet.gd:597` | ラベル・本文（`update_quote`） | `%d`, `%s` ← `[int(response.days), Bar.grouped(str(int(response.cost)))]` |
| `planet.ship.send` | 送る | `game/scripts/planet.gd:496` | ラベル・本文（`open_send_dialog`） | なし |
| `planet.ship.cancel` | やめる | `game/scripts/planet.gd:497` | ラベル・本文（`open_send_dialog`） | なし |
| `planet.ship.no_destination` | 送り先になる拠点がありません。別の地域に拠点を置いてください。 | `game/scripts/planet.gd:541` | ラベル・本文（`open_send_dialog`） | なし |
| `planet.ship.factory_suffix` | （工場 %d） | `game/scripts/planet.gd:524` | 表示文（`open_send_dialog`） | `%d` ← `int(source.factory)` |
| `planet.field.destination` | 送り先 | `game/scripts/planet.gd:144`<br>`game/scripts/planet.gd:507` | 表示文（`_small`） | なし |
| `planet.field.mode` | 手段 | `game/scripts/planet.gd:144`<br>`game/scripts/planet.gd:511` | 表示文（`_small`） | なし |
| `planet.field.cargo` | 品目 | `game/scripts/planet.gd:143`<br>`game/scripts/planet.gd:516` | 表示文（`_small`） | なし |
| `planet.field.amount` | 量 | `game/scripts/planet.gd:143`<br>`game/scripts/planet.gd:535` | 表示文（`_small`） | なし |
| `planet.field.departure` | 出発 | `game/scripts/planet.gd:143` | 表示文（`_small`） | なし |
| `planet.field.arrival` | 到着予定 | `game/scripts/planet.gd:144` | 表示文（`_small`） | なし |
| `planet.table.empty` | 輸送中の荷はありません。 | `game/scripts/planet.gd:215` | ラベル・本文（`_render_transit`） | なし |
| `planet.day` | 第 %d 日 | `game/scripts/planet.gd:229`<br>`game/scripts/planet.gd:377` | 表示文（`_render_transit`） | `%d` ← `int(shipment.arrival_day)` |
| `planet.kg` | %s kg | `game/scripts/planet.gd:227`<br>`game/scripts/planet.gd:388` | 表示文（`_render_transit`） | `%s` ← `MapView.kg_text(float(shipment.kg))` |
| `planet.list_separator` | ・ | `game/scripts/planet.gd:405`<br>`game/scripts/planet.gd:412`<br>`game/scripts/regional_inventory.gd:442` | 表示文（`geology_text`） | なし |
| `planet.climate.semi_arid` | 半乾燥 | `game/scripts/planet.gd:22` | 表示文（`CLIMATES`） | なし |
| `planet.climate.arid` | 乾燥 | `game/scripts/planet.gd:23` | 表示文（`CLIMATES`） | なし |
| `planet.climate.dry_subhumid` | やや乾燥 | `game/scripts/planet.gd:24` | 表示文（`CLIMATES`） | なし |
| `planet.climate.humid` | 湿潤 | `game/scripts/planet.gd:25` | 表示文（`CLIMATES`） | なし |
| `planet.resource.lake_brine` | 湖の鹹水 | `game/scripts/planet.gd:29` | 表示文（`RESOURCES`） | なし |
| `planet.resource.seawater` | 海水 | `game/scripts/planet.gd:30` | 表示文（`RESOURCES`） | なし |
| `planet.resource.limestone` | 石灰岩 | `game/scripts/planet.gd:31` | 表示文（`RESOURCES`） | なし |
| `planet.resource.coal` | 石炭 | `game/scripts/planet.gd:32` | 表示文（`RESOURCES`） | なし |
| `planet.resource.native_sulfur` | 自然硫黄 | `game/scripts/planet.gd:33` | 表示文（`RESOURCES`） | なし |
| `planet.resource.hematite` | 赤鉄鉱 | `game/scripts/planet.gd:34` | 表示文（`RESOURCES`） | なし |
| `planet.resource.pyrite` | 黄鉄鉱 | `game/scripts/planet.gd:35`<br>`game/scripts/saved_text.gd:99` | 表示文（`RESOURCES`） | なし |
| `planet.resource.hot_spring_water` | 温泉水 | `game/scripts/planet.gd:36` | 表示文（`RESOURCES`） | なし |
| `planet.resource.pumice` | 軽石 | `game/scripts/planet.gd:37` | 表示文（`RESOURCES`） | なし |
| `planet.resource.clay` | 粘土 | `game/scripts/planet.gd:38` | 表示文（`RESOURCES`） | なし |
| `planet.resource.river_sand` | 川砂 | `game/scripts/planet.gd:39` | 表示文（`RESOURCES`） | なし |
| `planet.resource.nitratine` | ソーダ硝石 | `game/scripts/planet.gd:40` | 表示文（`RESOURCES`） | なし |
| `planet.resource.borax` | ホウ砂 | `game/scripts/planet.gd:41` | 表示文（`RESOURCES`） | なし |
| `planet.resource.copper_ore` | 銅鉱 | `game/scripts/planet.gd:42` | 表示文（`RESOURCES`） | なし |
| `planet.region.salt_basin` | セラン盆地 | `game/scripts/planet.gd:49`<br>`game/scripts/region_workspace.gd:126` | 表示文（`BASES`） | なし |
| `planet.region.coastal_port` | オルデ湾 | `crates/chemifacta-godot/src/economy_session.rs:3584`<br>`game/scripts/planet.gd:49` | 表示文（`planet_view_shows_the_public_summary_only`） | なし |
| `planet.region.coal_iron_hills` | グラム丘陵 | `game/scripts/planet.gd:49` | 表示文（`BASES`） | なし |
| `planet.region.volcanic_field` | イスカ火山帯 | `game/scripts/planet.gd:50` | 表示文（`BASES`） | なし |
| `planet.region.alluvial_plain` | メネス平野 | `game/scripts/planet.gd:50` | 表示文（`BASES`） | なし |
| `planet.region.arid_plateau` | タル高原 | `game/scripts/planet.gd:50` | 表示文（`BASES`） | なし |
| `planet.city.salt_basin` | セラン | `game/scripts/planet.gd:51`<br>`game/scripts/region_workspace.gd:126`<br>`game/scripts/saved_text.gd:122` | 表示文（`BASES`） | なし |
| `planet.city.coastal_port` | オルデ港 | `game/scripts/planet.gd:51`<br>`game/scripts/saved_text.gd:122` | 表示文（`BASES`） | なし |
| `planet.city.coal_iron_hills` | グラム | `game/scripts/planet.gd:51`<br>`game/scripts/saved_text.gd:122` | 表示文（`BASES`） | なし |
| `planet.city.volcanic_field` | イスカ | `game/scripts/planet.gd:52`<br>`game/scripts/saved_text.gd:123` | 表示文（`BASES`） | なし |
| `planet.city.alluvial_plain` | メネス | `game/scripts/planet.gd:52`<br>`game/scripts/saved_text.gd:123` | 表示文（`BASES`） | なし |
| `planet.city.arid_plateau` | タル | `game/scripts/planet.gd:52`<br>`game/scripts/saved_text.gd:123` | 表示文（`BASES`） | なし |

## process_conditions

画面・部品：施設：運転条件の入力

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `process_conditions.validate.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/process_conditions.gd:43`<br>`game/scripts/process_conditions.gd:55` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_2` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/process_conditions.gd:45` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_3` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/process_conditions.gd:51` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_4` | この設備では使えない運転条件が含まれています:  | `game/scripts/process_conditions.gd:56` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_5` | 選べない燃料です。薪・木炭・石炭から選んでください。 | `game/scripts/process_conditions.gd:60` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_6` | 条件は 0 以上の数で指定してください。 | `game/scripts/process_conditions.gd:62` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_7` | 割合は 0〜1 の範囲で指定してください。 | `game/scripts/process_conditions.gd:64` | エラー表示（`validate`） | なし |
| `process_conditions.validate.error_8` | 伝熱面積は 0 より大きい値にしてください。 | `game/scripts/process_conditions.gd:66` | エラー表示（`validate`） | なし |
| `process_conditions.scale_name.lab` | 研究室 | `game/scripts/process_conditions.gd:13` | 表示文 | なし |
| `process_conditions.scale_name.pilot` | パイロット | `game/scripts/process_conditions.gd:13` | 表示文 | なし |
| `process_conditions.scale_name.industry` | 工場 | `game/scripts/process_conditions.gd:13` | 表示文 | なし |

## process_runner

画面・部品：施設：工程計算の実行状態

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `process_runner.start.error` | 計算の実行中です。終わるまでお待ちください。 | `game/scripts/process_runner.gd:9` | エラー表示（`start`） | なし |
| `process_runner.start.error_2` | 工程の計算機能を読み込めませんでした。ゲームを再起動してください。 | `game/scripts/process_runner.gd:11` | エラー表示（`start`） | なし |
| `process_runner.start.error_3` | 工程の計算機能が古い版のままです。ゲームを入れ直してください。 | `game/scripts/process_runner.gd:14` | エラー表示（`start`） | なし |

## recovery_panel

画面・部品：アンモニア回収パネル（研究ノート・立地の比較から開く）

`{倍率}` `{温度}` `{段数}` `{量}` `{分}` `{mL}` `{値}` `{不確かさ}` は数値に置き換わる差し込み名です。名前を変えないでください。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `recovery_panel.ready.label` | 小型の試験塔 | `game/scripts/recovery_panel.gd:82`<br>`game/scripts/recovery_panel.gd:84`<br>`game/scripts/recovery_panel.gd:174`<br>`game/scripts/recovery_panel.gd:186` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_2` | アンモニアの回収 | `game/scripts/recovery_panel.gd:82`<br>`game/scripts/recovery_panel.gd:174` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.button` | 閉じる | `game/scripts/recovery_panel.gd:90`<br>`game/scripts/sulfuric_panel.gd:78` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_3` | アンモニア回収の運転条件 | `game/scripts/recovery_panel.gd:116` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.lime` | 消石灰: 化学量論量の {倍率} 倍 | `game/scripts/recovery_panel.gd:117` | 表示文（`_ready`） | `{倍率}` |
| `recovery_panel.ready.temperature` | 温度 {温度} ℃ | `game/scripts/recovery_panel.gd:133`<br>`game/scripts/recovery_panel.gd:147`<br>`game/scripts/sulfuric_panel.gd:207` | 表示文（`_ready`） | `{温度}` |
| `recovery_panel.ready.stages` | 段数 {段数} | `game/scripts/location_study.gd:348`<br>`game/scripts/recovery_panel.gd:134`<br>`game/scripts/recovery_panel.gd:148`<br>`game/scripts/sulfuric_panel.gd:179`<br>`game/scripts/sulfuric_panel.gd:206` | ラベル・本文（`_render_lead_stages`） | `{段数}` |
| `recovery_panel.ready.steam` | 水蒸気 {量} kg/h | `game/scripts/recovery_panel.gd:140` | 表示文（`_ready`） | `{量}` |
| `recovery_panel.ready.minutes` | 時間 {分} 分 | `game/scripts/recovery_panel.gd:141` | 表示文（`_ready`） | `{分}` |
| `recovery_panel.ready.steam_enabled_text` | 水蒸気を通す | `game/scripts/recovery_panel.gd:143` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_4` | アンモニアの吸収 | `game/scripts/recovery_panel.gd:146` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_5` | 吸収瓶 | `game/scripts/recovery_panel.gd:146` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.text` | 吸収瓶の温度 {温度} ℃ | `game/scripts/recovery_panel.gd:147` | 表示文（`_ready`） | `{温度}` |
| `recovery_panel.ready.absorber_water` | 吸収水: 供給液の水の量の {倍率} 倍 | `game/scripts/recovery_panel.gd:154` | 表示文（`_ready`） | `{倍率}` |
| `recovery_panel.ready.acid_volume` | 吸収液の量 {mL} mL | `game/scripts/recovery_panel.gd:155` | 表示文（`_ready`） | `{mL}` |
| `recovery_panel.ready.prediction_text` | この条件の回収率は、まだ測っていません。 | `game/scripts/recovery_panel.gd:160`<br>`game/scripts/recovery_panel.gd:308` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.button_2` | 運転条件を適用 | `game/scripts/recovery_panel.gd:169` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.run_pilot` | パイロット運転を実行 | `game/scripts/recovery_panel.gd:260`<br>`game/scripts/research_notebook.gd:901`<br>`game/scripts/research_notebook.gd:905`<br>`game/scripts/sulfuric_panel.gd:187` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_6` | 蒸留装置 → 吸収瓶 | `game/scripts/recovery_panel.gd:174` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_7` | 塩化アンモニウム水溶液<br>消石灰（水酸化カルシウム） | `game/scripts/recovery_panel.gd:175` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_8` | <br>希塩酸（吸収用） | `game/scripts/recovery_panel.gd:175` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.blank_text` | 対照 | `game/scripts/recovery_panel.gd:182`<br>`game/scripts/sulfuric_panel.gd:126`<br>`game/scripts/sulfuric_panel.gd:209` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.tower_result_tooltip_text` | 理想的な 1 段分の働きに相当する充填の高さ。小さいほど性能が高い。 | `game/scripts/recovery_panel.gd:189` | ツールチップ（`_ready`） | なし |
| `recovery_panel.ready.button_3` | 蒸留して吸収瓶へ送る | `game/scripts/recovery_panel.gd:192` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_9` | 滴定に使う試薬: 水酸化ナトリウム（NaOH） | `game/scripts/recovery_panel.gd:197` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.dose` | 滴下量 {mL} mL | `game/scripts/recovery_panel.gd:205`<br>`game/scripts/sulfuric_panel.gd:143` | 表示文（`_ready`） | `{mL}` |
| `recovery_panel.ready.button_4` | 滴定する | `game/scripts/recovery_panel.gd:206`<br>`game/scripts/sulfuric_panel.gd:144` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.endpoint` | 終点までの滴下量 {値} mL（±{不確かさ}） | `game/scripts/recovery_panel.gd:207`<br>`game/scripts/sulfuric_panel.gd:148` | 表示文（`_ready`） | `{値}`, `{不確かさ}` |
| `recovery_panel.ready.button_5` | 回収率を計算する | `game/scripts/recovery_panel.gd:208` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.analytical_note` | 酸で全量を捕集して測った、追い出し側の回収率です。 | `game/scripts/recovery_panel.gd:217` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.button_6` | この運転を研究ノートに記録 | `game/scripts/recovery_panel.gd:220`<br>`game/scripts/recovery_panel.gd:270`<br>`game/scripts/sulfuric_panel.gd:154`<br>`game/scripts/sulfuric_panel.gd:194`<br>`game/scripts/sulfuric_panel.gd:217` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_10` | 研究ノート | `game/scripts/recovery_panel.gd:229`<br>`game/scripts/sulfuric_panel.gd:225` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.claim_placeholder_text` | 例: 泡鐘棚段の段効率は ○ 程度 | `game/scripts/recovery_panel.gd:231` | 入力欄の例示（`_ready`） | なし |
| `recovery_panel.ready.text_2` | 消石灰を過剰に加えて加熱すると、アンモニアのほとんどを回収できる | `game/scripts/recovery_panel.gd:231` | 入力欄の例示（`_ready`） | なし |
| `recovery_panel.ready.button_7` | ＋主張を追加 | `game/scripts/recovery_panel.gd:237`<br>`game/scripts/sulfuric_panel.gd:231` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.expected` | 予測値 | `game/scripts/recovery_panel.gd:239`<br>`game/scripts/recovery_panel.gd:243`<br>`game/scripts/sulfuric_panel.gd:232` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.expected_2` | 予測する回収率 {値}% | `game/scripts/recovery_panel.gd:239` | 表示文（`_ready`） | `{値}` |
| `recovery_panel.ready.tolerance` | 予測の誤差上限 | `game/scripts/recovery_panel.gd:240`<br>`game/scripts/recovery_panel.gd:246`<br>`game/scripts/sulfuric_panel.gd:234` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.button_8` | ＋事前予測を登録 | `game/scripts/recovery_panel.gd:252`<br>`game/scripts/sulfuric_panel.gd:236` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.option` | 証拠の種類 | `game/scripts/recovery_panel.gd:253`<br>`game/scripts/sulfuric_panel.gd:237` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.text_3` | 観察・測定 | `game/scripts/recovery_panel.gd:254`<br>`game/scripts/sulfuric_panel.gd:238` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.text_4` | 検証 | `game/scripts/recovery_panel.gd:254`<br>`game/scripts/sulfuric_panel.gd:238` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.text_5` | 再現実験 | `game/scripts/recovery_panel.gd:254`<br>`game/scripts/sulfuric_panel.gd:238` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.button_9` | 証拠を結びつける | `game/scripts/recovery_panel.gd:256`<br>`game/scripts/sulfuric_panel.gd:240` | ボタン（`_ready`） | なし |
| `recovery_panel.preheater.sample` | 試料 | `game/scripts/recovery_panel.gd:101` | 表示文（`_ready`） | なし |
| `recovery_panel.preheater.sample_standard` | 標準の塩化アンモニウム水溶液 | `game/scripts/recovery_panel.gd:103`<br>`game/scripts/research_notebook.gd:737` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.sample_liquor` | 母液（炭酸化塔から） | `game/scripts/recovery_panel.gd:104`<br>`game/scripts/research_notebook.gd:737` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.reagents_liquor` | 母液（炭酸化塔から）<br>消石灰（水酸化カルシウム）<br>希塩酸（吸収用）<br>水酸化バリウム水溶液 | `game/scripts/recovery_panel.gd:177` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.preheater.new_bench` | 新しい試料で始める | `game/scripts/recovery_panel.gd:476` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.distill_without_lime` | 石灰を入れずに蒸留する | `game/scripts/recovery_panel.gd:481`<br>`game/scripts/research_notebook.gd:898` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.distill_with_lime` | 石灰を加えて蒸留を続ける | `game/scripts/recovery_panel.gd:484`<br>`game/scripts/research_notebook.gd:899` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.gas_wash` | 気体を水酸化バリウム水溶液に通す | `game/scripts/recovery_panel.gd:478` | ラベル・本文（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.lime_amount` | 加える消石灰 {量} g | `game/scripts/recovery_panel.gd:482` | 表示文（`_build_liquor_bench`） | `{量}` |
| `recovery_panel.preheater.distillation_count` | 石灰を入れずに蒸留 %d 回<br>石灰を加えて蒸留 %d 回 | `game/scripts/recovery_panel.gd:574` | 表示文（`_render_liquor`） | `%d`, `%d` ← `[without, with_lime]` |
| `recovery_panel.preheater.observation.white_precipitate` | 白い沈殿ができた | `game/scripts/recovery_panel.gd:566`<br>`game/scripts/research_notebook.gd:946` | 表示文（`_render_liquor`） | なし |
| `recovery_panel.preheater.observation.no_precipitate` | 沈殿はできなかった | `game/scripts/recovery_panel.gd:566`<br>`game/scripts/research_notebook.gd:946` | 表示文（`_render_liquor`） | なし |
| `recovery_panel.preheater.weigh_precipitate` | 沈殿をろ過して量る | `game/scripts/recovery_panel.gd:488` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.precipitate_mass` | 量った沈殿 %s g | `game/scripts/recovery_panel.gd:576` | 表示文（`_render_liquor`） | `%s` ← `("` |
| `recovery_panel.preheater.bottle_title` | 滴定する吸収瓶 | `game/scripts/recovery_panel.gd:198` | 表示文（`_ready`） | なし |
| `recovery_panel.preheater.bottle_free` | 吸収瓶 1（石灰を入れる前の蒸留） | `game/scripts/recovery_panel.gd:200`<br>`game/scripts/recovery_panel.gd:580` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.bottle_fixed` | 吸収瓶 2（石灰を加えた後の蒸留） | `game/scripts/recovery_panel.gd:201`<br>`game/scripts/recovery_panel.gd:580`<br>`game/scripts/research_notebook.gd:1011` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.calculate` | アンモニアの量を計算する | `game/scripts/recovery_panel.gd:210`<br>`game/scripts/research_notebook.gd:900` | ボタン（`_ready`） | なし |
| `recovery_panel.preheater.free_result` | 遊離のアンモニア %s g/L（±%s） | `game/scripts/recovery_panel.gd:581` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.fixed_result` | 結合のアンモニア %s g/L（±%s） | `game/scripts/recovery_panel.gd:581` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.heading` | 予熱部 | `game/scripts/location_study.gd:229`<br>`game/scripts/recovery_panel.gd:109` | ラベル・本文（`_build_preheater_controls`） | なし |
| `recovery_panel.preheater.description` | 石灰を入れる前に、液を蒸気で温めて、炭酸アンモニウムを追い出す段。 | `game/scripts/location_study.gd:230`<br>`game/scripts/recovery_panel.gd:110` | ラベル・本文（`_build_preheater_controls`） | なし |
| `recovery_panel.preheater.stages_label` | 予熱部の段数 {段数} | `game/scripts/recovery_panel.gd:111`<br>`game/scripts/recovery_panel.gd:494` | 表示文（`_ready`） | `{段数}` |
| `recovery_panel.preheater.none` | 予熱部なし | `game/scripts/recovery_panel.gd:493` | 表示文（`stages_line`） | なし |
| `recovery_panel.preheater.result_co2` | 予熱部で追い出した二酸化炭素：母液 1 kg あたり %s g（±%s） | `game/scripts/recovery_panel.gd:594` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.result_carbonate` | 石灰を入れる段の液の炭酸 %s g/L（±%s） | `game/scripts/recovery_panel.gd:595` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.result_limestone` | 製品 1 t あたりの石灰石 %s kg（±%s） | `game/scripts/recovery_panel.gd:596` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.result_recovery` | 回収率 %s%%（±%s） | `game/scripts/recovery_panel.gd:599` | 表示文（`_render_liquor`） | `%s`, `%%`, `%s` |
| `recovery_panel.preheater.prediction_estimate` | あなたの記録からの推定：製品 1 t あたりの石灰石 %s kg（±%s） | `game/scripts/recovery_panel.gd:315` | 表示文（`limestone_prediction_text`） | `%s`, `%s` ← `["%.1f" % float(view.limestone_kg_per_t), Uncertainty.number(float(view.standard_uncertainty))]` |
| `recovery_panel.preheater.prediction_unmeasured` | この構成の石灰石の量は、まだ測っていません。 | `game/scripts/recovery_panel.gd:318` | 表示文（`limestone_prediction_text`） | なし |
| `recovery_panel.preheater.claim_lab` | 母液のアンモニアには、石灰なしで出るものと、石灰を加えて初めて出るものがある | `game/scripts/recovery_panel.gd:536` | 入力欄の例示（`_sync_sample`） | なし |
| `recovery_panel.preheater.claim_pilot` | 石灰を入れる前に炭酸を追い出すと、石灰が少なくて済む | `game/scripts/recovery_panel.gd:536` | 入力欄の例示（`_sync_sample`） | なし |
| `recovery_panel.preheater.gas_wash_reagent` | 水酸化バリウム水溶液 | `game/scripts/research_notebook.gd:1011` | 表示文（`vessel_name`） | なし |
| `recovery_panel.preheater.error_lime_short` | 消石灰が足りません（残り %s g）。新しい試料で始めると、器具と試薬が初めの状態に戻ります。 | `game/scripts/recovery_panel.gd:615` | エラー表示（`error_text`） | `%s` ← `("` |
| `recovery_panel.preheater.error_boiler_short` | ボイラーの水が足りません。新しい試料で始めると、器具と試薬が初めの状態に戻ります。 | `game/scripts/recovery_panel.gd:617` | 表示文（`error_text`） | なし |
| `recovery_panel.lime_stage.heading` | 石灰の段 | `game/scripts/recovery_panel.gd:121` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.lime_stage.milk` | 石灰乳の濃さ（消石灰の質量の割合） {値}% | `game/scripts/recovery_panel.gd:122` | 表示文（`_ready`） | `{値}` |
| `recovery_panel.lime_stage.tanks` | 石灰の段の槽の数 {数} | `game/scripts/recovery_panel.gd:124` | 表示文（`_ready`） | `{数}` |
| `recovery_panel.lime_stage.time` | 石灰の段の滞留時間 {分} 分 | `game/scripts/recovery_panel.gd:126` | 表示文（`_ready`） | `{分}` |
| `recovery_panel.lime_stage.particles` | 消和した石灰の粒の大きさ（見積もり）：細かい粒 5 μm が 50%、中くらい 25 μm が 35%、粗い粒 125 μm が 15% | `game/scripts/recovery_panel.gd:128` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.lime_stage.guidance` | 消石灰の量を変えて運転し、回収率を比べると、入れた石灰がどれだけ働いているかを調べられます。 | `game/scripts/recovery_panel.gd:118` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.lime_stage.unvalidated` | 石灰の溶け方は純水の値からの推算です。濃い母液では確かめていません。 | `game/scripts/recovery_panel.gd:266` | ラベル・本文（`_ready`） | なし |

## region

画面・部品：地域（3D 画面・調査・保存）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `region.modes.terrain` | 地形 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.modes.geology` | 地質 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.modes.water` | 水系 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.modes.resources` | 資源の調査 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.modes.cities` | 都市・需要 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.modes.environment` | 環境 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.environment_modes.water` | 川の塩化物 | `game/scripts/region.gd:15` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.environment_modes.air` | 空気の塩化水素 | `game/scripts/region.gd:15` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.environment_modes.land` | 処分場 | `game/scripts/region.gd:15` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.build_ui.label` | 地域 | `game/scripts/region.gd:64`<br>`game/scripts/region.gd:199` | 表示文（`_build_ui`） | なし |
| `region.build_ui.text` | 地域 | `game/scripts/region.gd:68`<br>`game/scripts/region.gd:191` | 表示文（`_build_ui`） | なし |
| `region.build_ui.text_2` | 地図 | `game/scripts/region.gd:68`<br>`game/scripts/region.gd:192` | 表示文（`_build_ui`） | なし |
| `region.build_ui.button` | 1 日進める | `game/scripts/region.gd:75` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_2` | 2 日進める | `game/scripts/region.gd:76` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_3` | 保存 | `game/scripts/region.gd:77` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_4` | 読込 | `game/scripts/region.gd:78` | ボタン（`_build_ui`） | なし |
| `region.build_ui.subtitle` | %s × %s km ／ %s | `game/scripts/region_workspace.gd:150` | 表示文（`subtitle`） | `%s`, `%s`, `%s` ← `[km, km, terrain]` |
| `region.subtitle.salt_basin` | 乾燥盆地 | `game/scripts/region_workspace.gd:147` | 表示文（`subtitle`） | なし |
| `region.subtitle.coastal_port` | 海に面した湾 | `game/scripts/region_workspace.gd:147` | 表示文（`subtitle`） | なし |
| `region.subtitle.coal_iron_hills` | 炭田と鉄鉱の丘陵 | `game/scripts/region_workspace.gd:147` | 表示文（`subtitle`） | なし |
| `region.subtitle.volcanic_field` | 火山のカルデラ | `game/scripts/region_workspace.gd:148` | 表示文（`subtitle`） | なし |
| `region.subtitle.alluvial_plain` | 大河の流れる平野 | `game/scripts/region_workspace.gd:148` | 表示文（`subtitle`） | なし |
| `region.subtitle.arid_plateau` | 乾燥した高原の盆地 | `game/scripts/region_workspace.gd:148` | 表示文（`subtitle`） | なし |
| `region.build_ui.button_5` | 地域全景 | `game/scripts/region.gd:96` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_6` | 塩湖施設へ | `game/scripts/region.gd:97` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_7` | 真上 | `game/scripts/region.gd:98` | ボタン（`_build_ui`） | なし |
| `region.build_ui.quality_button_text` | 軽量表示 | `game/scripts/region.gd:103` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.quality_button_tooltip_text` | 地形の細部を減らして軽くします。ブラウザ向けの設定です。世界の状態は変わりません。 | `game/scripts/region.gd:105` | ツールチップ（`_build_ui`） | なし |
| `region.build_ui.surface_tooltip_text` | 移動：WASD、または左・中ボタンのドラッグ　ズーム：ホイール<br>回転：Q/E、または右ボタンのドラッグ　傾き：PgUp・PgDn<br>地点の選択：クリック　施設画面を開く：塩湖施設の表示をクリック | `game/scripts/region.gd:134` | ツールチップ（`_build_ui`） | なし |
| `region.build_ui.panel` | 地点と調査 | `game/scripts/region.gd:141` | 表示文（`_build_ui`） | なし |
| `region.build_ui.button_8` | 試料を採取（%d 日） | `game/scripts/region.gd:150`<br>`game/scripts/region.gd:252` | ボタン（`_build_ui`） | `%d` ← `2` |
| `region.build_ui.button_9` | 塩湖施設を開く | `game/scripts/region.gd:154` | ボタン（`_build_ui`） | なし |
| `region.build_ui.label_2` | 凡例 | `game/scripts/region.gd:168` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.label_3` | △ 地理と気候は、この世界のために作った設定です。<br>地質は概略の地質図です。資源の量は示していません。調査の結果は、採取した地点だけのものです。 | `game/scripts/region.gd:175` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.status` | 地域の地点を選んで試料採取を指示できます。 | `game/scripts/region.gd:176` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.label_4` | どの画面を見ていても、地域は同じ計算で毎日更新されます。地形の細部は表示だけの違いです。 | `game/scripts/region.gd:179` | ラベル・本文（`_build_ui`） | なし |
| `region.refresh.day_label_text` | 第 %d 日 | `game/scripts/region.gd:219` | ラベル・本文（`refresh`） | `%d` ← `int(dto.day)` |
| `region.legend.extent` | %s km 四方 ／ 北は −Z 方向、東は +X 方向 | `game/scripts/region.gd:263` | 表示文（`legend_text`） | `%s` ← `RegionWorkspace.extent_km()` |
| `region.legend.salt_shore` | 白：塩湖の岸の析出帯（表示のみ） | `game/scripts/region.gd:265` | 表示文（`legend_text`） | なし |
| `region.legend.sand_shore` | 砂色：海岸の砂浜（表示のみ） | `game/scripts/region.gd:267` | 表示文（`legend_text`） | なし |
| `region.legend.water` | 青緑：湖・河道 | `game/scripts/region.gd:269` | 表示文（`legend_text`） | なし |
| `region.legend.sea` | 青：海 | `game/scripts/region.gd:271` | 表示文（`legend_text`） | なし |
| `region.legend.city` | 建物群：都市 | `game/scripts/region.gd:273` | 表示文（`legend_text`） | なし |
| `region.legend.facility` | 青緑の施設の表示：クリックで施設画面へ | `game/scripts/region.gd:276` | 表示文（`legend_text`） | なし |
| `region.legend.controls` | 移動：WASD またはドラッグ<br>ズーム：ホイール<br>回転：右ドラッグまたは Q/E<br>傾き：PgUp・PgDn | `game/scripts/region.gd:277` | 表示文（`legend_text`） | なし |
| `region.refresh.pending_text` | 採取・分析中 #%d<br>完了予定：第 %d 日（あと %d 日）<br> | `game/scripts/region.gd:249` | 表示文（`refresh`） | `%d`, `%d`, `%d` ← `[item.id,int(item.due_day) + (1 if SandboxWorkspace.active else 0),int(item.due_day)-int(dto.day)]` |
| `region.result.text` | この操作はいまはできません。 | `game/scripts/mine_panel.gd:168`<br>`game/scripts/region.gd:296`<br>`game/scripts/transport_panel.gd:344` | エラー表示（`error_text`） | なし |
| `region.survey.text` | 東 %.2f km・南 %.2f km の地点で試料を採取します。結果は 2 日後に届きます。 | `game/scripts/region.gd:309` | 操作結果の表示（`survey`） | `%.2f`, `%.2f` ← `[at.x / 1000.0, at.y / 1000.0]` |
| `region.survey.remote_text` | 東 %.2f km・南 %.2f km の地点で試料を採取します。試料を中央研究所へ送って分析するため、結果は第 %d 日に届きます。 | `game/scripts/region.gd:307` | 操作結果の表示（`survey`） | `%.2f`, `%.2f`, `%d` ← `[at.x / 1000.0, at.y / 1000.0, int(result.due_day) + 1]` |
| `region.advance.text` | %d 日進めました。水収支と調査を更新しました。 | `game/scripts/region.gd:312` | 操作結果の表示（`advance`） | `%d` ← `days)` |
| `region.save_world.text` | 保存しました（第 %d 日）。 | `game/scripts/region.gd:315` | 操作結果の表示（`save_world`） | `%d` ← `int(SandboxWorkspace.state().day))` |
| `region.save_world.text_2` | 地域・調査・採取した試料を保存しました。実験と施設の保存とは別の枠です。 | `game/scripts/region.gd:315` | 操作結果の表示（`save_world`） | なし |
| `region.load_world.text` | 第 %d 日の保存から再開しました。 | `game/scripts/region.gd:321` | 操作結果の表示（`load_world`） | `%d` ← `int(SandboxWorkspace.state().day))` |
| `region.load_world.text_2` | 地域と調査を保存した状態に戻しました。 | `game/scripts/region.gd:321` | 操作結果の表示（`load_world`） | なし |
| `region.modes.transport` | 交通 | `game/scripts/region.gd:11` | 表示文（`MODES`） | なし |
| `region.environment_modes.air_so2` | 空気の二酸化硫黄 | `game/scripts/region.gd:15` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.environment_modes.air_no2` | 空気の二酸化窒素 | `game/scripts/region.gd:15` | 表示文（`ENVIRONMENT_MODES`） | なし |

## region_map

画面・部品：地図（地形・地質・水系・資源・都市・環境）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `region_map.environment_note.environment_note` | 目安の基準：飲み水の塩化物 250 mg/L（WHO の味の目安）、空気の塩化水素 20 µg/m³（米国 EPA の長期の目安）、空気の二酸化硫黄 40 µg/m³（WHO 2021 の 24 時間値）、空気の二酸化窒素 25 µg/m³（WHO 2021 の 24 時間値）。値は簡単な計算による推定です。 | `game/scripts/region_map.gd:13` | 表示文（`ENVIRONMENT_NOTE`） | なし |
| `region_map.site_names.central_laboratory` | 中央研究所 | `game/scripts/region_map.gd:18` | 表示文（`SITE_NAMES`） | なし |
| `region_map.site_names.field_station` | 現地研究支所 | `game/scripts/region_map.gd:18` | 表示文（`SITE_NAMES`） | なし |
| `region_map.site_names.pilot_plant` | パイロットプラント | `game/scripts/region_map.gd:18` | 表示文（`SITE_NAMES`） | なし |
| `region_map.site_names.industrial_plant` | 工場 | `game/scripts/region_map.gd:18` | 表示文（`SITE_NAMES`） | なし |
| `region_map.geology.text` | 蒸発岩 | `game/scripts/region_map.gd:22` | 表示文（`GEOLOGY`） | なし |
| `region_map.geology.text_2` | 沖積層 | `game/scripts/region_map.gd:23` | 表示文（`GEOLOGY`） | なし |
| `region_map.geology.text_3` | 炭酸塩岩の丘 | `game/scripts/region_map.gd:24` | 表示文（`GEOLOGY`） | なし |
| `region_map.geology.text_4` | 夾炭堆積層 | `game/scripts/region_map.gd:25` | 表示文（`GEOLOGY`） | なし |
| `region_map.geology.text_5` | 砂岩 | `game/scripts/region_map.gd:26` | 表示文（`GEOLOGY`） | なし |
| `region_map.geology.text_6` | 火山岩 | `game/scripts/region_map.gd:27` | 表示文（`GEOLOGY`） | なし |
| `region_map.legend_text.text` | 処分場の堆積量（kg）<br> | `game/scripts/region_map.gd:151` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_2` | 地質区分（この世界のために作った地質）<br>砂白：蒸発岩 ／ 緑灰：沖積層 ／ 青灰：炭酸塩岩の丘<br>暗褐：夾炭堆積層 ／ 黄褐：砂岩 ／ 紫灰：火山岩<br>岩石の種類から、鉱床の品位や埋蔵量は分かりません。 | `game/scripts/region_map.gd:153` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_3` | 青：湖・河道 ／ 矢印：下流の向き<br>湖岸は、地形の標高と現在の湖面から補って描いています。<br>流量は河口での合計です。河道の区間ごとの流量は、ここでは計算していません。 | `game/scripts/region_map.gd:155` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_4` | 灰：未調査 ／ ●：観測報告 ／ ◇：調査予定<br>◇（緑の枠）：採掘所<br>試料の分析は、採取した点だけのものです（半径 0 m）。周囲には広げて当てはめません。<br>「値 ± 絶対不確かさ」の ± は区間の幅で、統計的な信頼区間ではありません。<br>鉱床の全量や深さは、測った報告がなければ分かりません。 | `game/scripts/region_map.gd:157` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_5` | ○：都市 ／ □：研究拠点 ／ ◇：設備<br>塩湖施設：地域のパイロット区画。クリックすると施設画面を開きます。<br>人口と需要は、ゲームのために設定した値です。需要は kg/日で表示します。<br>この地図には、需要の充足・工程の生産・輸送は含めていません。 | `game/scripts/region_map.gd:159` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_6` | 標高 %.0f〜%.0f m ／ 明：高地、暗：低地<br>標高による色分けと陰影です（陰影だけ高さを強調しています）。<br>青：水系 ／ ○：都市 ／ □：研究拠点 ／ ◇：設備<br>格子の目盛りは地域内の距離（km）です。地図をクリックすると地点を選べます。 | `game/scripts/region_map.gd:163` | 表示文（`legend_text`） | `%.0f`, `%.0f` ← `[_minimum, _maximum]` |
| `region_map.location_text.text` | 地域データがありません。 | `game/scripts/region_map.gd:168` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_2` | 地域の範囲外です。 | `game/scripts/region_map.gd:171` | 表示文（`location_text`） | なし |
| `region_map.location_text.lines` | 東 %.2f km ／ 南 %.2f km | `game/scripts/region_map.gd:172` | 表示文（`location_text`） | `%.2f`, `%.2f` ← `[pos.x / 1000.0, pos.y / 1000.0]` |
| `region_map.location_text.text_3` | この地点の推定値はありません。 | `game/scripts/region_map.gd:176` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_4` | 未調査：この地点の資源測定値はありません。 | `game/scripts/region_map.gd:183` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_5` | 灰色は、資源がないという意味ではありません。 | `game/scripts/region_map.gd:184` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_6` | 調査予定（結果はまだありません） | `game/scripts/region_map.gd:189` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_7` | 地表の標高 %.1f m（周囲の地形データからの補間値） | `game/scripts/region_map.gd:192` | 表示文（`location_text`） | `%.1f` ← `height)` |
| `region_map.location_text.text_8` | 地質区分： | `game/scripts/region_map.gd:194` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_9` | 地質の表示です。資源の量や品位を測ったものではありません。 | `game/scripts/region_map.gd:195` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_10` | 湖面 %.1f m ／ 地形から求めた水深 約 %.1f m | `game/scripts/region_map.gd:198` | 表示文（`location_text`） | `%.1f`, `%.1f` ← `[_lake_level, _lake_level - height]` |
| `region_map.location_text.text_11` | 湖面より高い地形です。河道の水深は、ここでは扱っていません。 | `game/scripts/region_map.gd:200` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_12` | 河道の矢印は下流の向きです。区間ごとの流量は、ここでは計算していません。 | `game/scripts/region_map.gd:201` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_13` | 研究拠点 #%s ／ %s | `game/scripts/region_map.gd:208` | 表示文（`location_text`） | `%s`, `%s` ← `[str(site.get("id", "—")), str(SITE_NAMES.get(site.get("kind", ""),tr("region_map.location_text.text_14")))]` |
| `region_map.location_text.text_14` | 研究拠点 | `game/scripts/region_map.gd:208` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_15` | 設備（工程の操作は「施設」の画面で行います） | `game/scripts/region_map.gd:212` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_16` | 塩湖施設 ／ パイロットプラント | `game/scripts/region_map.gd:214` | 表示文（`location_text`） | なし |
| `region_map.geology_name.text` | 区分データなし | `game/scripts/region_map.gd:321` | 表示文（`_geology_name`） | なし |
| `region_map.draw.legend` | 地域データを待っています。 | `game/scripts/region_map.gd:362` | 表示文（`_draw`） | なし |
| `region_map.draw_settlements.label` | 塩湖施設 | `game/scripts/region_map.gd:435` | ラベル・本文（`_draw_settlements`） | なし |
| `region_map.draw_settlements.label_2` | 都市 #%s | `game/scripts/region_map.gd:443` | 表示文（`_draw_settlements`） | `%s` ← `str(city.get("id"` |
| `region_map.draw_settlements.text` |   %s 人 | `game/scripts/region_map.gd:445` | 表示文（`_draw_settlements`） | `%s` ← `Bar.grouped(str(int(city.get("population"` |
| `region_map.draw_settlements.label_3` | 研究拠点 #%s | `game/scripts/region_map.gd:457` | ラベル・本文（`_draw_settlements`） | `%s` ← `str(site.get("id"` |
| `region_map.draw_settlements.label_4` | 設備 | `game/scripts/region_map.gd:465` | ラベル・本文（`_draw_settlements`） | なし |
| `region_map.draw_settlements.label_5` | 工場 ·  | `game/scripts/region_map.gd:470` | ラベル・本文（`_draw_settlements`） | なし |
| `region_map.draw_settlements.label_6` | アンモニア法 | `game/scripts/region_map.gd:871` | 表示文（`factory_method_name`） | なし |
| `region_map.draw_settlements.label_7` | 硫酸塩法 | `game/scripts/region_map.gd:871` | 表示文（`factory_method_name`） | なし |
| `region_map.draw_reports.label` | 報告 #%s ／ 半径 %s m | `game/scripts/region_map.gd:490` | 表示文（`_draw_reports`） | `%s`, `%s` ← `[str(report.get("id", "—")), _number(radius)]` |
| `region_map.draw_reports.label_2` | 調査予定 | `game/scripts/region_map.gd:499` | ラベル・本文（`_draw_reports`） | なし |
| `region_map.draw_frame.legend` | 東 → ／ 南 ↓ | `game/scripts/region_map.gd:574` | 表示文（`_draw_frame`） | なし |
| `region_map.report_text.lines` | 報告 #%s ／ 第 %s 日 ／ 観測範囲：半径 %s m | `game/scripts/region_map.gd:797` | 表示文（`_report_text`） | `%s`, `%s`, `%s` ← `[ 		str(report.get("id", "—")), str(report.get("day", 0)), _number(float(report.get("radius_m", 0.0)))]` |
| `region_map.report_text.text` | 採取・計測点：東 %.2f km ／ 南 %.2f km | `game/scripts/region_map.gd:799` | 表示文（`_report_text`） | `%.2f`, `%.2f` ← `[center.x / 1000.0, center.y / 1000.0]` |
| `region_map.report_text.text_2` | ± は絶対不確かさの区間幅です。周囲の資源量や深さには広げて当てはめません。 | `game/scripts/region_map.gd:803` | 表示文（`_report_text`） | なし |
| `region_map.measurement_text.property` | 測定値 | `game/scripts/region_map.gd:808` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.mass_fraction_ppm` | 試料の質量分率 | `game/scripts/region_map.gd:811`<br>`game/scripts/region_map.gd:816` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.bulk_salt_mg_per_water_liter` | 塩類の総量 | `game/scripts/region_map.gd:811`<br>`game/scripts/region_map.gd:813` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.depth_mm` | 深さの推定 | `game/scripts/region_map.gd:812`<br>`game/scripts/region_map.gd:815` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.resource_mass_grams` | 資源量の推定 | `game/scripts/region_map.gd:812`<br>`game/scripts/region_map.gd:814` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.elevation_mm` | 標高 | `game/scripts/region_map.gd:812`<br>`game/scripts/region_map.gd:815` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.unit` | mg/L 溶媒水 | `game/scripts/region_map.gd:820` | 表示文（`_measurement_text`） | なし |
| `region_map.city_text.lines` | 都市 #%s ／ 人口 %s 人 | `game/scripts/region_map.gd:826` | 表示文（`_city_text`） | `%s`, `%s` ← `[str(city.get("id", "—")), Bar.grouped(str(int(city.get("population", 0))))]` |
| `region_map.city_text.text` | %s の需要：%s kg/日 | `game/scripts/region_map.gd:831` | 表示文（`_city_text`） | `%s`, `%s` ← `[Formula.format_formula(str(formula),0), Bar.mass_number(float(demand[formula]` |
| `region_map.number.text` | 不明 | `game/scripts/region_map.gd:837` | 表示文（`_number`） | なし |
| `region_map.environment_text.text` | 塩湖（天然の鹹水） | `game/scripts/region_map.gd:879` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_2` | 塩化物は推定できません（この地点には川や湖がありません）。 | `game/scripts/region_map.gd:881` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_3` | 塩化物 %s mg/L（天然の塩湖のため、飲み水の目安は適用しません） | `game/scripts/region_map.gd:883` | 表示文（`environment_text`） | `%s` ← `_number(float(chloride)))` |
| `region_map.environment_text.text_4` | 塩化物 %s mg/L（目安 250 mg/L） | `game/scripts/region_map.gd:884` | 表示文（`environment_text`） | `%s` ← `_number(float(chloride)))` |
| `region_map.environment_text.text_5` | pH は推定できません（この水は、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:886` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_6` | 目安を超えています。 | `game/scripts/region_map.gd:887`<br>`game/scripts/region_map.gd:891`<br>`game/scripts/region_map.gd:899` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_7` | 塩化水素 %s µg/m³（目安 20 µg/m³） | `game/scripts/region_map.gd:890` | 表示文（`environment_text`） | `%s` ← `_number(float(hcl))` |
| `region_map.environment_text.text_8` | 塩化水素は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:890` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_9` | 処分場の堆積 %s kg | `game/scripts/region_map.gd:901` | 表示文（`environment_text`） | `%s` ← `Bar.mass_number(float(point.get("mass_kg"` |
| `region_map.draw_water_legend.legend` | 川の塩化物（mg/L） | `game/scripts/region_map.gd:970` | 表示文（`_draw_water_legend`） | なし |
| `region_map.environment_text.so2` | 二酸化硫黄 %s µg/m³（目安 %s） | `game/scripts/region_map.gd:10` | 表示文 | `%s`, `%s` |
| `region_map.environment_text.no2` | 二酸化窒素 %s µg/m³（目安 %s） | `game/scripts/region_map.gd:10` | 表示文 | `%s`, `%s` |
| `region_map.environment_text.so2_unavailable` | 二酸化硫黄は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:10` | 表示文 | なし |
| `region_map.environment_text.no2_unavailable` | 二酸化窒素は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:10` | 表示文 | なし |

## region_workspace

画面・部品：地域の保存・読込（エラー表示）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `region_workspace.accept.last_error` | この操作はいまはできません。 | `game/scripts/region_workspace.gd:26` | エラー表示（`accept`） | なし |
| `region_workspace.save_world.message` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/region_workspace.gd:165` | エラー表示（`save_world`） | なし |
| `region_workspace.save_world.message_2` | 保存ファイルを開けませんでした。保存先の空き容量と書き込み権限を確かめてください。 | `game/scripts/region_workspace.gd:167` | エラー表示（`save_world`） | なし |
| `region_workspace.save_world.message_3` | 保存ファイルに書き込めませんでした。保存先の空き容量を確かめてください。 | `game/scripts/region_workspace.gd:172` | エラー表示（`save_world`） | なし |
| `region_workspace.save_world.message_4` | 保存ファイルを更新できませんでした。保存先の書き込み権限を確かめてください。 | `game/scripts/region_workspace.gd:174` | エラー表示（`save_world`） | なし |
| `region_workspace.load_world.message` | 地域の保存データがありません。 | `game/scripts/region_workspace.gd:182` | エラー表示（`load_world`） | なし |
| `region_workspace.load_world.message_2` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/region_workspace.gd:183` | エラー表示（`load_world`） | なし |
| `region_workspace.screen_title` | %s（%s） | `game/scripts/region_workspace.gd:159` | 表示文（`screen_title`） | `%s`, `%s` ← `[name, region_name()]` |

## region_world

画面・部品：地域：3D 現場のラベル

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `region_world.site_names.central_laboratory` | 中央研究所 | `game/scripts/region_world.gd:8` | 表示文（`SITE_NAMES`） | なし |
| `region_world.site_names.field_station` | 現地研究支所 | `game/scripts/region_world.gd:8` | 表示文（`SITE_NAMES`） | なし |
| `region_world.site_names.pilot_plant` | パイロットプラント | `game/scripts/region_world.gd:8` | 表示文（`SITE_NAMES`） | なし |
| `region_world.site_names.industrial_plant` | 工場 | `game/scripts/region_world.gd:8` | 表示文（`SITE_NAMES`） | なし |
| `region_world.build_markers.label` | %s ／ %s 人 | `game/scripts/region_world.gd:335` | ラベル・本文（`_build_markers`） | `%s`, `%s` ← `[RegionWorkspace.city_name(), Bar.grouped(str(int(city.population)))]` |
| `region_world.build_markers.label_2` | 研究拠点 | `game/scripts/region_world.gd:342` | ラベル・本文（`_build_markers`） | なし |
| `region_world.build_markers.label_3` | 設備 #%s | `game/scripts/region_world.gd:349` | ラベル・本文（`_build_markers`） | `%s` ← `facility.id` |
| `region_world.build_markers.label_4` | 工場 ·  | `game/scripts/region_world.gd:358` | ラベル・本文（`_build_markers`） | なし |
| `region_world.build_markers.label_5` | アンモニア法 | `game/scripts/region_world.gd:357` | 表示文（`_build_markers`） | なし |
| `region_world.build_markers.label_6` | 硫酸塩法 | `game/scripts/region_world.gd:357` | 表示文（`_build_markers`） | なし |
| `region_world.build_markers.label_7` | 塩湖施設  ↗ | `game/scripts/region_world.gd:378` | ラベル・本文（`_build_markers`） | なし |

## regional_inventory

画面・部品：地域の在庫・販売

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `regional_inventory.ready.label` | 工場 | `game/scripts/regional_inventory.gd:84`<br>`game/scripts/research_notebook.gd:1007` | ラベル・本文（`_ready`） | なし |
| `regional_inventory.ready.label_2` | 倉庫 | `game/scripts/regional_inventory.gd:90` | ラベル・本文（`_ready`） | なし |
| `regional_inventory.refresh.running` | 運転中 | `game/scripts/mine_panel.gd:25`<br>`game/scripts/regional_inventory.gd:11` | 表示文 | なし |
| `regional_inventory.refresh.waiting` | 原料待ち | `game/scripts/regional_inventory.gd:11` | 表示文 | なし |
| `regional_inventory.refresh.label` | 東 %.2f km・南 %.2f km | `game/scripts/regional_inventory.gd:137` | ラベル・本文（`refresh`） | `%.2f`, `%.2f` ← `[float(factory.get("x_m", 0))/1000.0, float(factory.get("z_m", 0))/1000.0]` |
| `regional_inventory.refresh.label_2` | 製品 %s %s/日 | `game/scripts/regional_inventory.gd:138` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[Formula.format_formula(str(factory.get("component", "Na2CO3")), 0), quantity(float(factory.get("product_kg_per_day", 0)))]` |
| `regional_inventory.refresh.label_3` | 原料 %s %s/日 | `game/scripts/regional_inventory.gd:176` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))]` |
| `regional_inventory.refresh.label_4` | 排出 %s %s/日 | `game/scripts/regional_inventory.gd:179` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[stream_name(stream, multi_phases.has(species_key)), quantity(float(stream.get("kg_per_day", 0)))]` |
| `regional_inventory.refresh.label_5` | アンモニア回収の運転条件 | `game/scripts/regional_inventory.gd:191` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.label_6` | 消石灰：化学量論量の %.2f 倍<br>温度：%.1f ℃<br>%s | `game/scripts/regional_inventory.gd:192` | ラベル・本文（`refresh`） | `%.2f`, `%.1f`, `%s` ← `[float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else tr("regional_inventory.refresh.label_7") % int(conditions.stages))]` |
| `regional_inventory.refresh.label_7` | <br>段数 %d | `game/scripts/regional_inventory.gd:192` | ラベル・本文（`refresh`） | `%d` ← `[float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else tr("regional_inventory.refresh.label_7") % int(conditions.stages))]` |
| `regional_inventory.refresh.label_8` | アンモニアの吸収<br> | `game/scripts/regional_inventory.gd:193` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.label_9` | 運転費 %s/日 | `game/scripts/regional_inventory.gd:195` | ラベル・本文（`refresh`） | `%s` ← `Bar.money(int(factory.get("operating_cost_per_day"` |
| `regional_inventory.refresh.label_10` | %s が届いていません（%d 日間）。道路と調達先を確かめてください。 | `game/scripts/regional_inventory.gd:13`<br>`game/scripts/regional_inventory.gd:299`<br>`game/scripts/regional_inventory.gd:313`<br>`game/scripts/regional_inventory.gd:314` | 表示文 | `%s`, `%d` |
| `regional_inventory.refresh.label_11` | 倉庫は空です。 | `game/scripts/regional_inventory.gd:201` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.label_12` | 品目       量       品質 | `game/scripts/regional_inventory.gd:203` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.text` | 品質：まだ測っていません | `game/scripts/regional_inventory.gd:207` | 表示文（`refresh`） | なし |
| `regional_inventory.refresh.button` | 市場で売る | `game/scripts/regional_inventory.gd:215`<br>`game/scripts/regional_inventory.gd:356`<br>`game/scripts/regional_inventory.gd:360` | ボタン（`refresh`） | なし |
| `regional_inventory.refresh.button_2` | 輸出商に売る | `game/scripts/regional_inventory.gd:218`<br>`game/scripts/regional_inventory.gd:266`<br>`game/scripts/regional_inventory.gd:270` | ボタン（`refresh`） | なし |
| `regional_inventory.refresh.status_text` | %s %s を市場で売りました（%s）。 | `game/scripts/regional_inventory.gd:231` | 操作結果の表示（`refresh`） | `%s`, `%s`, `%s` ← `[Formula.format_formula(str(receipt.component), 0), quantity(float(receipt.mass_kg)), Bar.money(int(receipt.amount))]` |
| `regional_inventory.refresh.status_text_2` | %s %s を輸出商に %s 銀で売りました。 | `game/scripts/regional_inventory.gd:235` | 操作結果の表示（`refresh`） | `%s`, `%s`, `%s` ← `[Formula.format_formula(str(export_receipt.component), 0), quantity(float(export_receipt.mass_kg)), Bar.grouped(str(int(export_receipt.amount)))]` |
| `regional_inventory.sell_export.dialog_dialog_text` | %s %s を輸出商に売ります。買い取り価格は %s 銀/kg（地域の市場より安くなります）。 | `game/scripts/regional_inventory.gd:269` | 確認ダイアログの本文（`sell_export`） | `%s`, `%s`, `%s` ← `[Formula.format_formula(str(quote.component), 0), quantity(float(quote.mass_kg.value)), str(float(quote.base_price_per_kg)).trim_suffix(".0")]` |
| `regional_inventory.sell_export.button` | 閉じる | `game/scripts/regional_inventory.gd:271`<br>`game/scripts/regional_inventory.gd:361` | ラベル・本文（`sell_export`） | なし |
| `regional_inventory.sell_market.text` | この操作はいまはできません。 | `game/scripts/regional_inventory.gd:338`<br>`game/scripts/regional_inventory.gd:352`<br>`game/scripts/regional_inventory.gd:365` | エラー表示（`confirm_factory_command`） | なし |
| `regional_inventory.sell_market.dialog_dialog_text` | %s %s を %s の市場で売ります。推定価格は %s（純度 %s）。運ぶのに %d 日かかります。 | `game/scripts/regional_inventory.gd:359` | 確認ダイアログの本文（`sell_market`） | `%s`, `%s`, `%s`, `%s`, `%s`, `%d` ← `[Formula.format_formula(str(quote.component), 0), quantity(float(quote.mass_kg.value)), RegionWorkspace.city_name(shown_region()), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value)*100), int(quote.transport_days)]` |
| `regional_inventory.method_name.text` | アンモニア法 | `game/scripts/regional_inventory.gd:375` | 表示文（`method_name`） | なし |
| `regional_inventory.method_name.text_2` | 硫酸塩法 | `game/scripts/regional_inventory.gd:375` | 表示文（`method_name`） | なし |
| `regional_inventory.acid` | 硫酸（%s%%） | `game/scripts/regional_inventory.gd:487` | 表示文（`acid_text`） | `%s`, `%%` ← `("` |
| `regional_inventory.nitre` | 硝石 | `game/scripts/mine_panel.gd:19`<br>`game/scripts/regional_inventory.gd:431` | 表示文 | なし |
| `regional_inventory.cinder` | 焼鉱（酸化鉄） | `game/scripts/regional_inventory.gd:62` | 表示文 | なし |
| `regional_inventory.lead_conditions` | 鉛室の運転条件：室の容積 %s m³ ／ 室の温度 %s ℃ ／ 硝石 硫黄 100 に対して %s | `game/scripts/regional_inventory.gd:498` | 表示文（`lead_chamber_lines`） | `%s`, `%s`, `%s` ← `["%.1f" % float(work.chamber_volume_m3), "%.1f" % (float(conditions.chamber_temperature_k) - 273.15), "%.2f" % float(conditions.nitre_per_100_sulfur)]` |
| `regional_inventory.lead_actual` | 実績の硫酸になった割合 %s%%（第 %d 日〜第 %d 日） | `game/scripts/regional_inventory.gd:512` | 表示文（`lead_chamber_lines`） | `%s`, `%%`, `%d`, `%d` ← `["%.1f" % (total / count * 100.0), first_day, last_day]` |
| `regional_inventory.lead_actual_none` | 実績の硫酸になった割合：まだ運転の記録がありません | `game/scripts/regional_inventory.gd:510` | 表示文（`lead_chamber_lines`） | なし |
| `regional_inventory.purification.lime` | 精製に使った石灰 {量}/日 | `game/scripts/regional_inventory.gd:401` | 表示文（`purification_lines`） | `{量}` |
| `regional_inventory.purification.soda` | 精製に回したソーダ灰 {量}/日 | `game/scripts/regional_inventory.gd:402` | 表示文（`purification_lines`） | `{量}` |
| `regional_inventory.purification.sludge` | 精製の泥 {量}/日 | `game/scripts/regional_inventory.gd:403` | 表示文（`purification_lines`） | `{量}` |
| `regional_inventory.purification.none` | 鹹水を精製していません。 | `game/scripts/regional_inventory.gd:395` | 表示文（`purification_lines`） | なし |
| `regional_inventory.refresh.trace_streams` | 微量の成分（0.01 kg/日 未満）：%d 種 | `game/scripts/regional_inventory.gd:182` | ラベル・本文（`refresh`） | `%d` ← `trace_count` |
| `regional_inventory.species.h2o` | 水（H₂O） | `game/scripts/regional_inventory.gd:20` | 表示文 | なし |
| `regional_inventory.species.co2` | 二酸化炭素（CO₂） | `game/scripts/regional_inventory.gd:21` | 表示文 | なし |
| `regional_inventory.species.nh3` | アンモニア（NH₃） | `game/scripts/regional_inventory.gd:22` | 表示文 | なし |
| `regional_inventory.species.hcl` | 塩化水素（HCl） | `game/scripts/regional_inventory.gd:23` | 表示文 | なし |
| `regional_inventory.species.nacl` | 塩化ナトリウム（NaCl） | `game/scripts/regional_inventory.gd:24` | 表示文 | なし |
| `regional_inventory.species.cacl2` | 塩化カルシウム（CaCl₂） | `game/scripts/regional_inventory.gd:25` | 表示文 | なし |
| `regional_inventory.species.mgcl2` | 塩化マグネシウム（MgCl₂） | `game/scripts/regional_inventory.gd:26` | 表示文 | なし |
| `regional_inventory.species.nh4cl` | 塩化アンモニウム（NH₄Cl） | `game/scripts/regional_inventory.gd:27` | 表示文 | なし |
| `regional_inventory.species.kcl` | 塩化カリウム（KCl） | `game/scripts/regional_inventory.gd:28` | 表示文 | なし |
| `regional_inventory.species.na2co3` | 炭酸ナトリウム（Na₂CO₃） | `game/scripts/regional_inventory.gd:29` | 表示文 | なし |
| `regional_inventory.species.nahco3` | 炭酸水素ナトリウム（NaHCO₃） | `game/scripts/regional_inventory.gd:30` | 表示文 | なし |
| `regional_inventory.species.caco3` | 炭酸カルシウム（CaCO₃） | `game/scripts/regional_inventory.gd:31` | 表示文 | なし |
| `regional_inventory.species.mgco3` | 炭酸マグネシウム（MgCO₃） | `game/scripts/regional_inventory.gd:32` | 表示文 | なし |
| `regional_inventory.species.ca_oh_2` | 水酸化カルシウム（Ca(OH)₂） | `game/scripts/regional_inventory.gd:33` | 表示文 | なし |
| `regional_inventory.species.mg_oh_2` | 水酸化マグネシウム（Mg(OH)₂） | `game/scripts/regional_inventory.gd:34` | 表示文 | なし |
| `regional_inventory.species.cao` | 酸化カルシウム（CaO） | `game/scripts/regional_inventory.gd:35` | 表示文 | なし |
| `regional_inventory.species.caso4` | 硫酸カルシウム（CaSO₄） | `game/scripts/regional_inventory.gd:36` | 表示文 | なし |
| `regional_inventory.species.na2so4` | 硫酸ナトリウム（Na₂SO₄） | `game/scripts/regional_inventory.gd:37` | 表示文 | なし |
| `regional_inventory.species.mgso4` | 硫酸マグネシウム（MgSO₄） | `game/scripts/regional_inventory.gd:38` | 表示文 | なし |
| `regional_inventory.species.cas` | 硫化カルシウム（CaS） | `game/scripts/regional_inventory.gd:39` | 表示文 | なし |
| `regional_inventory.species.na_ion` | ナトリウムイオン（Na⁺） | `game/scripts/regional_inventory.gd:40` | 表示文 | なし |
| `regional_inventory.species.k_ion` | カリウムイオン（K⁺） | `game/scripts/regional_inventory.gd:41` | 表示文 | なし |
| `regional_inventory.species.ca_ion` | カルシウムイオン（Ca²⁺） | `game/scripts/regional_inventory.gd:42` | 表示文 | なし |
| `regional_inventory.species.mg_ion` | マグネシウムイオン（Mg²⁺） | `game/scripts/regional_inventory.gd:43` | 表示文 | なし |
| `regional_inventory.species.nh4_ion` | アンモニウムイオン（NH₄⁺） | `game/scripts/regional_inventory.gd:44` | 表示文 | なし |
| `regional_inventory.species.h_ion` | 水素イオン（H⁺） | `game/scripts/regional_inventory.gd:45` | 表示文 | なし |
| `regional_inventory.species.cl_ion` | 塩化物イオン（Cl⁻） | `game/scripts/regional_inventory.gd:46` | 表示文 | なし |
| `regional_inventory.species.so4_ion` | 硫酸イオン（SO₄²⁻） | `game/scripts/regional_inventory.gd:47` | 表示文 | なし |
| `regional_inventory.species.co3_ion` | 炭酸イオン（CO₃²⁻） | `game/scripts/regional_inventory.gd:48` | 表示文 | なし |
| `regional_inventory.species.hco3_ion` | 炭酸水素イオン（HCO₃⁻） | `game/scripts/regional_inventory.gd:49` | 表示文 | なし |
| `regional_inventory.species.oh_ion` | 水酸化物イオン（OH⁻） | `game/scripts/regional_inventory.gd:50` | 表示文 | なし |
| `regional_inventory.species.c` | 炭素（C） | `game/scripts/regional_inventory.gd:51` | 表示文 | なし |
| `regional_inventory.species.hso4_ion` | 硫酸水素イオン（HSO₄⁻） | `game/scripts/regional_inventory.gd:52` | 表示文 | なし |
| `regional_inventory.species.n2` | 窒素（N₂） | `game/scripts/regional_inventory.gd:53` | 表示文 | なし |
| `regional_inventory.species.o2` | 酸素（O₂） | `game/scripts/regional_inventory.gd:54` | 表示文 | なし |
| `regional_inventory.species.nahso4` | 硫酸水素ナトリウム（NaHSO₄） | `game/scripts/regional_inventory.gd:55` | 表示文 | なし |
| `regional_inventory.species.no2` | 二酸化窒素（NO₂） | `game/scripts/regional_inventory.gd:56` | 表示文 | なし |
| `regional_inventory.species.no` | 一酸化窒素（NO） | `game/scripts/regional_inventory.gd:57` | 表示文 | なし |
| `regional_inventory.species.n2o` | 一酸化二窒素（N₂O） | `game/scripts/regional_inventory.gd:58` | 表示文 | なし |
| `regional_inventory.species.so2` | 二酸化硫黄（SO₂） | `game/scripts/regional_inventory.gd:59` | 表示文 | なし |
| `regional_inventory.species.nohso4` | ニトロシル硫酸（NOHSO₄） | `game/scripts/regional_inventory.gd:60` | 表示文 | なし |
| `regional_inventory.phase.gas` | 気体 | `game/scripts/regional_inventory.gd:66` | 表示文 | なし |
| `regional_inventory.phase.liquid` | 液体 | `game/scripts/regional_inventory.gd:67` | 表示文 | なし |
| `regional_inventory.phase.aqueous` | 水溶液 | `game/scripts/regional_inventory.gd:68` | 表示文 | なし |
| `regional_inventory.phase.solid` | 固体 | `game/scripts/regional_inventory.gd:69` | 表示文 | なし |

## research_notebook

画面・部品：研究ノート

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `research_notebook.stages.unobserved` | · 未観測 | `game/scripts/research_notebook.gd:10` | 表示文（`STAGES`） | なし |
| `research_notebook.stages.observed` | ◉ 観測済み | `game/scripts/research_notebook.gd:10` | 表示文（`STAGES`） | なし |
| `research_notebook.stages.candidate` | ○ 候補 | `game/scripts/research_notebook.gd:10` | 表示文（`STAGES`） | なし |
| `research_notebook.stages.verified` | ◎ 検証済み | `game/scripts/research_notebook.gd:11` | 表示文（`STAGES`） | なし |
| `research_notebook.stages.reproducible` | ★ 再現性確認済み | `game/scripts/research_notebook.gd:11` | 表示文（`STAGES`） | なし |
| `research_notebook.stages.industrial_established` | ▣ 工業的に確立済み | `game/scripts/research_notebook.gd:11` | 表示文（`STAGES`） | なし |
| `research_notebook.reasons.predicted_pilot_agreement` | パイロットの結果が、事前の予測と一致しました。 | `game/scripts/research_notebook.gd:16` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.pilot_record_required` | パイロットの運転結果を研究ノートに記録し、その記録を証拠に選ぶ必要があります。 | `game/scripts/research_notebook.gd:16` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.reproducibility_required` | 基準にした実験を、予測を登録する前に再現しておく必要があります。 | `game/scripts/research_notebook.gd:16` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.no_hypothesis` | 仮説がまだ登録されていません。 | `game/scripts/research_notebook.gd:17` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.not_supporting` | この証拠は、主張を支持するものとして登録されていません。 | `game/scripts/research_notebook.gd:17` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.prediction_not_prior` | 予測は、結果を記録する前に登録する必要があります。 | `game/scripts/research_notebook.gd:18` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.baseline_not_prior` | 基準の記録が、予測の登録より後になっています。 | `game/scripts/research_notebook.gd:18` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.prediction_mismatch` | 結果が、事前の予測と一致しません。 | `game/scripts/research_notebook.gd:19` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.not_independent` | 基準とは別の日、または別の分取で行う必要があります。 | `game/scripts/research_notebook.gd:19` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.same_method_without_valid_control` | 基準とは別の手法、または有効な対照が必要です。 | `game/scripts/research_notebook.gd:20` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.invalid_control` | 対照の条件が適切ではありません。 | `game/scripts/research_notebook.gd:20` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.uncalibrated_measurement` | 測定に使った計器を校正する必要があります。 | `game/scripts/research_notebook.gd:21` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.baseline_not_supporting` | 基準の証拠が、支持として登録されていません。 | `game/scripts/research_notebook.gd:21` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.baseline_not_validated` | 基準の証拠が、まだ検証済みになっていません。 | `game/scripts/research_notebook.gd:22` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.conditions_differ` | 比べる記録どうしで、操作・条件・手法が異なります。 | `game/scripts/research_notebook.gd:22` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.observable_mismatch` | 比べる観察・測定が異なります。 | `game/scripts/research_notebook.gd:23` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.quantitative_comparison_required` | 数値で測った結果どうしで比べる必要があります。 | `game/scripts/research_notebook.gd:23` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.unit_mismatch` | 測定値の単位が異なります。 | `game/scripts/research_notebook.gd:24` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.outside_uncertainty` | 誤差上限を含めた範囲が重なっていません。 | `game/scripts/research_notebook.gd:24` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.industrial_adapter_required` | 工場の運転結果は、まだ証拠として使えません。 | `game/scripts/research_notebook.gd:25` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.relevant_observable` | 観察・測定を主張に結び付けています。 | `game/scripts/research_notebook.gd:26` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.supports_hypothesis` | 仮説を支持しています。 | `game/scripts/research_notebook.gd:26` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.contradicts_claim` | 主張との矛盾があります。 | `game/scripts/research_notebook.gd:27` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.independent_predicted_validation` | 事前に予測した結果を、独立した実験で確かめられました。 | `game/scripts/research_notebook.gd:27` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.independent_agreement_within_uncertainty` | 同じ条件の独立した再実験で、誤差の範囲内で一致しました。 | `game/scripts/research_notebook.gd:28` | 表示文（`REASONS`） | なし |
| `research_notebook.build_ui.label` | 研究ノート | `game/scripts/research_notebook.gd:82` | 表示文（`_build_ui`） | なし |
| `research_notebook.screen_title.separator` | ／ | `game/scripts/region.gd:200`<br>`game/scripts/research_notebook.gd:1093` | ラベル・本文（`set_display`） | なし |
| `research_notebook.build_ui.text` | アンモニアの回収 | `game/scripts/research_notebook.gd:86`<br>`game/scripts/research_notebook.gd:895` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.text_2` | 化学式ラボ | `game/scripts/research_notebook.gd:88` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.text_3` | 保存 | `game/scripts/research_notebook.gd:89` | 操作結果の表示（`_build_ui`） | なし |
| `research_notebook.build_ui.text_4` | 実験と研究ノートを含む全体を保存しました。 | `game/scripts/research_notebook.gd:89` | 操作結果の表示（`_build_ui`） | なし |
| `research_notebook.build_ui.text_5` | 読込 | `game/scripts/research_notebook.gd:90` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.status_label` | 実験 → 記録 → 比較 → 仮説 → 事前予測 → 検証 | `game/scripts/research_notebook.gd:91` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.left` | 実験記録 | `game/scripts/research_notebook.gd:97` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.sample_filter` | 試料で絞り込み | `game/scripts/research_notebook.gd:99` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.template_filter` | 手順で絞り込み | `game/scripts/research_notebook.gd:101` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.label_2` | 記録の詳細（行を押すと展開） | `game/scripts/research_notebook.gd:109` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.center` | 条件と測定の比較 | `game/scripts/research_notebook.gd:113` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.x_axis` | 横軸（条件） | `game/scripts/research_notebook.gd:116` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.y_axis` | 縦軸（測定） | `game/scripts/research_notebook.gd:117` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.label_3` | 誤差棒は標準不確かさ u を表します。点は実測値だけです。<br>体積の mL 表示は、m³ の値を換算したものです。 | `game/scripts/research_notebook.gd:132` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_6` | 試料と同定候補を編集 | `game/scripts/research_notebook.gd:137` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.right` | 主張と証拠 | `game/scripts/research_notebook.gd:138` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_7` | ＋ 主張を追加 | `game/scripts/research_notebook.gd:143` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.label_4` | 仮説 | `game/scripts/research_notebook.gd:144` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.hypothesis` | 検証したい仮説 | `game/scripts/research_notebook.gd:145` | 入力欄の見出し（`_build_ui`） | なし |
| `research_notebook.build_ui.text_8` | 仮説を更新 | `game/scripts/research_notebook.gd:146` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.text_9` | 仮説を更新しました。 | `game/scripts/research_notebook.gd:147` | 操作結果の表示（`_build_ui`） | なし |
| `research_notebook.build_ui.text_10` | ＋ 事前予測を登録 | `game/scripts/research_notebook.gd:149` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.label_5` | 選んだ記録の観察・測定を証拠にする | `game/scripts/research_notebook.gd:151` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.datum` | 観察・測定 | `game/scripts/research_notebook.gd:152` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.stance` | 主張との関係 | `game/scripts/research_notebook.gd:153` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_11` | 支持 | `game/scripts/research_notebook.gd:154` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_12` | 矛盾 | `game/scripts/research_notebook.gd:154` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_13` | 関連 | `game/scripts/research_notebook.gd:154` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.role` | 証拠の役割 | `game/scripts/research_notebook.gd:156` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_14` | 観測（候補の根拠） | `game/scripts/research_notebook.gd:157` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_15` | 事前予測付き検証 | `game/scripts/research_notebook.gd:157` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_16` | 同条件の再現実験 | `game/scripts/research_notebook.gd:157` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.baseline` | 基準の支持証拠 | `game/scripts/research_notebook.gd:159` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.prediction` | 登録済みの予測 | `game/scripts/research_notebook.gd:160` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.control` | 対照の測定（省略可。予測と同じ結果になるはずのもの） | `game/scripts/research_notebook.gd:161` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.rationale` | 支持・矛盾と判断した理由（必須） | `game/scripts/research_notebook.gd:162` | 入力欄の見出し（`_build_ui`） | なし |
| `research_notebook.build_ui.text_17` | 証拠にする | `game/scripts/research_notebook.gd:163` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.assessment` | 主張を選んでください。 | `game/scripts/research_notebook.gd:164` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.label_6` | △ 段階は、証拠が主張をどこまで支えているかを表します。化学的な正しさの保証ではありません。 | `game/scripts/research_notebook.gd:167` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.refresh.status_label_text` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/research_notebook.gd:175` | 操作結果の表示（`refresh`） | なし |
| `research_notebook.refresh.label` |  ／ 同定候補 | `game/scripts/research_notebook.gd:183` | ラベル・本文（`refresh`） | なし |
| `research_notebook.refresh.label_2` | 候補はまだ記入されていません。 | `game/scripts/research_notebook.gd:184` | ラベル・本文（`refresh`） | なし |
| `research_notebook.refresh.option` | すべての試料 | `game/scripts/research_notebook.gd:189` | 選択肢（`refresh`） | なし |
| `research_notebook.refresh.option_2` | すべての手順 | `game/scripts/research_notebook.gd:190` | 選択肢（`refresh`） | なし |
| `research_notebook.render_records.include_tooltip_text` | 比較グラフに含める | `game/scripts/research_notebook.gd:237` | ツールチップ（`_render_records`） | なし |
| `research_notebook.render_records.entry` | #%03d  第 %d 日 %02d:%02d<br>%s<br>%s ／ 操作 %d 回 | `game/scripts/research_notebook.gd:247` | ボタン（`_render_records`） | `%03d`, `%d`, `%02d`, `%02d`, `%s`, `%s`, `%d` ← `[int(meta.id), int(date.day), int(date.second_of_day) / 3600, (int(date.second_of_day) % 3600) / 60, SavedText.display(meta.purpose), sample_label(meta, record), record.steps.size()]` |
| `research_notebook.render_records.entry_tooltip_text` | %s<br>手法：%s ／ 分取：%s | `game/scripts/research_notebook.gd:730` | 表示文（`method_tooltip`） | `%s`, `%s`, `%s` ← `[SavedText.display(meta.purpose), SavedText.display(meta.method), meta.aliquot]` |
| `research_notebook.render_records.entry_tooltip_text_2` | %s<br>手法：%s | `game/scripts/research_notebook.gd:729` | 表示文（`method_tooltip`） | `%s`, `%s` ← `[SavedText.display(meta.purpose), SavedText.display(meta.method)]` |
| `research_notebook.render_records.label` | 記録はまだありません。<br>実験台の「ノートに記録」で追加できます。 | `game/scripts/research_notebook.gd:260` | ラベル・本文（`_render_records`） | なし |
| `research_notebook.render_detail.label` | 記録を選んでください。 | `game/scripts/research_notebook.gd:318` | ラベル・本文（`_render_detail`） | なし |
| `research_notebook.render_detail.label_2` | %s ／ 手法：%s<br>分取：%s | `game/scripts/research_notebook.gd:724` | 表示文（`method_line`） | `%s`, `%s`, `%s` ← `[sample, SavedText.display(meta.method), meta.aliquot]` |
| `research_notebook.render_detail.label_3` | %s ／ 手法：%s | `game/scripts/research_notebook.gd:723` | 表示文（`method_line`） | `%s`, `%s` ← `[sample, SavedText.display(meta.method)]` |
| `research_notebook.works_axis.named` | %s：%s | `game/scripts/research_notebook.gd:425` | 表示文（`_render_axes`） | `%s`, `%s` ← `[works_names["%d/%d" % [works.region, works.factory]` |
| `research_notebook.render_detail.text` | 校正済み | `game/scripts/research_notebook.gd:336` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.text_2` | 未校正 | `game/scripts/research_notebook.gd:336` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.text_3` | 分解能 %.6f ／ 誤差上限 %.6f %s<br>「±」は標準不確かさ u を表します。 | `game/scripts/research_notebook.gd:337` | 表示文（`_render_detail`） | `%.6f`, `%.6f`, `%s` ← `[float(reading.resolution), float(reading.maximum_error), str(UNITS.get(reading.unit, reading.unit))]` |
| `research_notebook.render_detail.text_4` | 指示薬： | `game/scripts/research_notebook.gd:345` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.text_5` | 未判定 | `game/scripts/research_notebook.gd:345` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.option` | %02d 指示薬 | `game/scripts/research_notebook.gd:346` | 選択肢（`_render_detail`） | `%02d` ← `(index` |
| `research_notebook.update_graph.text` | 比べる記録と、横軸・縦軸を選んでください。 | `game/scripts/research_notebook.gd:469` | 表示文（`update_graph`） | なし |
| `research_notebook.render_controls.option` | 対照なし（別の手法で検証） | `game/scripts/research_notebook.gd:510` | 選択肢（`_render_controls`） | なし |
| `research_notebook.render_controls.option_2` | #%d 操作 %d：%s | `game/scripts/research_notebook.gd:515` | 選択肢（`_render_controls`） | `%d`, `%d`, `%s` ← `[int(record.metadata.id), step + 1, quantity_text(reading)]` |
| `research_notebook.render_claim_detail.assessment_text` | 主張を追加し、観察・測定を結び付けてください。 | `game/scripts/research_notebook.gd:530` | ラベル・本文（`_render_claim_detail`） | なし |
| `research_notebook.render_claim_detail.option` | 証拠 #%d（記録 #%d） | `game/scripts/research_notebook.gd:534` | 選択肢（`_render_claim_detail`） | `%d`, `%d` ← `[int(evidence.id), int(evidence.source.record)]` |
| `research_notebook.render_claim_detail.label` | 予測 #%d：%s | `game/scripts/research_notebook.gd:538` | ラベル・本文（`_render_claim_detail`） | `%d`, `%s` ← `[int(prediction.id), SavedText.display(prediction.statement)]` |
| `research_notebook.render_claim_detail.text` | 証拠 #%d → 記録 #%d ／ 操作 %d | `game/scripts/research_notebook.gd:543` | 表示文（`_render_claim_detail`） | `%d`, `%d`, `%d` ← `[int(explanation.evidence), int(explanation.source.record), int(explanation.source.step) + 1]` |
| `research_notebook.render_claim_detail.text_2` | 根拠を結び付けています。 | `game/scripts/research_notebook.gd:545` | 表示文（`_render_claim_detail`） | なし |
| `research_notebook.render_claim_detail.text_3` | さらに検証が必要です。 | `game/scripts/research_notebook.gd:547` | 表示文（`_render_claim_detail`） | なし |
| `research_notebook.link_selected_evidence.error` | 主張を選び、証拠にする観察・測定を選んでください。 | `game/scripts/research_notebook.gd:554` | エラー表示（`link_selected_evidence`） | なし |
| `research_notebook.link_selected_evidence.error_2` | 検証には、基準にする支持証拠と、登録済みの予測を選ぶ必要があります。 | `game/scripts/research_notebook.gd:559` | エラー表示（`link_selected_evidence`） | なし |
| `research_notebook.link_selected_evidence.error_3` | 再現実験では、基準にする検証済みの証拠を選んでください。 | `game/scripts/research_notebook.gd:569` | エラー表示（`link_selected_evidence`） | なし |
| `research_notebook.link_selected_evidence.text` | 証拠を結び付け、段階を判定し直しました。 | `game/scripts/research_notebook.gd:573` | 操作結果の表示（`link_selected_evidence`） | なし |
| `research_notebook.claim_dialog.dialog` | 主張を追加 | `game/scripts/research_notebook.gd:578` | 表示文（`_claim_dialog`） | なし |
| `research_notebook.claim_dialog.statement` | 主張（例：試料 A は塩化物を含む可能性がある） | `game/scripts/research_notebook.gd:580` | 入力欄の見出し（`_claim_dialog`） | なし |
| `research_notebook.claim_dialog.text` | 主張を追加しました。 | `game/scripts/research_notebook.gd:583` | 操作結果の表示（`_claim_dialog`） | なし |
| `research_notebook.prediction_dialog.error` | 予測を登録する主張を選んでください。 | `game/scripts/research_notebook.gd:593` | エラー表示（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.dialog` | 実験の前に予測を登録 | `game/scripts/research_notebook.gd:595` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.label` | △ 予測は、結果を記録する前に登録します。検証には、基準と別の日または別の分取で行うことと、別の手法または有効な対照が必要です。 | `game/scripts/research_notebook.gd:597` | ラベル・本文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.statement` | 予測の説明（必須） | `game/scripts/research_notebook.gd:598` | 入力欄の見出し（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.kind` | 予測する結果 | `game/scripts/research_notebook.gd:599` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text` | 測定値と誤差上限 | `game/scripts/research_notebook.gd:600` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_2` | 白い沈殿が現れる | `game/scripts/research_notebook.gd:600` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_3` | 白い固体が見える | `game/scripts/research_notebook.gd:600` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_4` | 目立った変化なし | `game/scripts/research_notebook.gd:600`<br>`game/scripts/research_notebook.gd:946`<br>`game/scripts/sulfuric_panel.gd:383` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.unit` | 量・単位 | `game/scripts/research_notebook.gd:602` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_5` | 温度 / K | `game/scripts/research_notebook.gd:603` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_6` | 質量 / kg | `game/scripts/research_notebook.gd:603` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_7` | 体積 / m³ | `game/scripts/research_notebook.gd:603` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.predicted` | 予測値 | `game/scripts/research_notebook.gd:605` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.bound` | 予測の誤差上限 | `game/scripts/research_notebook.gd:606` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_8` | 事前予測を登録しました。この予測を確かめる実験を行ってください。 | `game/scripts/research_notebook.gd:618` | 操作結果の表示（`_prediction_dialog`） | なし |
| `research_notebook.sample_dialog.dialog` | 試料と同定候補 | `game/scripts/research_notebook.gd:625` | 表示文（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.choice` | 試料 | `game/scripts/research_notebook.gd:627` | 表示文（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.option` | ＋ 新しい試料 | `game/scripts/research_notebook.gd:628` | 選択肢（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.sample_name` | 試料のラベル（例：試料 A） | `game/scripts/research_notebook.gd:631` | 入力欄の見出し（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.candidates` | 同定候補（自由記述。複数あるときは ; で区切ります） | `game/scripts/research_notebook.gd:632` | 入力欄の見出し（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.label` | 候補はあなたの仮説です。組成・純度・正体は、自動では判定されません。 | `game/scripts/research_notebook.gd:633` | ラベル・本文（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.text` | 試料のラベルと同定候補を保存しました。 | `game/scripts/research_notebook.gd:647` | 操作結果の表示（`_sample_dialog`） | なし |
| `research_notebook.load_workspace.text` | 保存したデータを読み込みました。 | `game/scripts/research_notebook.gd:654` | 操作結果の表示（`_load_workspace`） | なし |
| `research_notebook.result.text` | この操作はいまはできません。 | `game/scripts/research_notebook.gd:663` | エラー表示（`_result`） | なし |
| `research_notebook.sample_label.text` | 試料の指定なし | `game/scripts/research_notebook.gd:693`<br>`game/scripts/research_notebook.gd:743` | 表示文（`sample_label`） | なし |
| `research_notebook.condition_label.text` | 添加体積（申告値） | `game/scripts/research_notebook.gd:815` | 表示文（`condition_label`） | なし |
| `research_notebook.condition_label.text_2` | 分取割合 | `game/scripts/research_notebook.gd:796` | 表示文（`sample_code`） | なし |
| `research_notebook.condition_label.text_3` | 設定温度 | `game/scripts/research_notebook.gd:798` | 表示文（`sample_code`） | なし |
| `research_notebook.condition_label.text_4` | 風袋（容器の質量） | `game/scripts/research_notebook.gd:804` | 表示文（`sample_code`） | なし |
| `research_notebook.condition_label.text_5` | 操作 %d ／ %s | `game/scripts/research_notebook.gd:819` | 表示文（`condition_label`） | `%d`, `%s` ← `[int(parts[1]` |
| `research_notebook.parameter_name.packing_height_m` | 充填の高さ | `game/scripts/research_notebook.gd:788` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.lime_ratio` | 消石灰（化学量論量の倍率） | `game/scripts/research_notebook.gd:789` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.stages` | 段数 | `game/scripts/research_notebook.gd:793` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.steam_ratio` | 水蒸気の量（供給液に対する比） | `game/scripts/research_notebook.gd:794` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.endpoint_volume_m3` | 終点までの滴下量 | `game/scripts/research_notebook.gd:795` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.mass_kg` | 加えた質量 | `game/scripts/research_notebook.gd:797` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.power_w` | 加熱の出力 | `game/scripts/research_notebook.gd:799` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.evaporation_fraction` | 蒸発させる割合 | `game/scripts/research_notebook.gd:800` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.seconds` | 経過時間 | `game/scripts/research_notebook.gd:801` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.water_kg` | 取り除く溶媒量（水基準） | `game/scripts/research_notebook.gd:802` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.wash_water_kg` | 洗浄水 | `game/scripts/research_notebook.gd:803` | 表示文（`sample_code`） | なし |
| `research_notebook.operation_text.text` | 装置の設定（内容は非公開） | `game/scripts/research_notebook.gd:888` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_2` | 小型の試験塔を運転 | `game/scripts/research_notebook.gd:892` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_3` | 工場の実績（回収率） | `game/scripts/research_notebook.gd:893`<br>`game/scripts/research_notebook.gd:1036` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_4` | 蒸留して気体を吸収瓶へ送る | `game/scripts/research_notebook.gd:894` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_5` | 回収率を計算する | `game/scripts/research_notebook.gd:896` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_6` | %s から %s へ移す（分取割合 %.4f） | `game/scripts/research_notebook.gd:911` | 表示文（`operation_text`） | `%s`, `%s`, `%.4f` ← `[_vessel_or_default(data, "from"), _vessel_or_default(data, "to"), float(data.get("fraction", 0))]` |
| `research_notebook.operation_text.text_7` | 容器 | `game/scripts/research_notebook.gd:936` | 表示文（`_vessel_or_default`） | なし |
| `research_notebook.operation_text.text_8` | 恒温槽 ／ %s K | `game/scripts/research_notebook.gd:916` | 表示文（`operation_text`） | `%s` ← `str(data.temperature_k)` |
| `research_notebook.operation_text.text_9` | 恒温槽を解除 | `game/scripts/research_notebook.gd:915` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_10` | %s ／ 校正 | `game/scripts/research_notebook.gd:917` | 表示文（`operation_text`） | `%s` ← `(instrument_name(str(data.instrument))` |
| `research_notebook.operation_text.text_11` | 計器 | `game/scripts/research_notebook.gd:917` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_12` | %s ／ 測定 %s | `game/scripts/research_notebook.gd:918` | 表示文（`operation_text`） | `%s`, `%s` ← `[vessel_name(str(data.get("vessel", ""))), instrument_name(str(data.get("instrument", "")))]` |
| `research_notebook.operation_text.text_13` | %s ／ 観察 | `game/scripts/research_notebook.gd:919` | 表示文（`operation_text`） | `%s` ← `_vessel_or_default(data` |
| `research_notebook.operation_text.text_14` | %s ／ 混合 | `game/scripts/research_notebook.gd:920` | 表示文（`operation_text`） | `%s` ← `_vessel_or_default(data` |
| `research_notebook.operation_text.text_15` | %.0f s 経過 | `game/scripts/research_notebook.gd:921` | 表示文（`operation_text`） | `%.0f` ← `float(data.get("seconds"` |
| `research_notebook.operation_text.text_16` | 加熱 %.2f W | `game/scripts/research_notebook.gd:922` | 表示文（`operation_text`） | `%.2f` ← `float(data.get("power_w"` |
| `research_notebook.operation_text.text_17` | %.4f kg を秤量して加える | `game/scripts/research_notebook.gd:923` | 表示文（`operation_text`） | `%.4f` ← `float(data.get("mass_kg"` |
| `research_notebook.operation_text.text_18` |  ／ 炎色反応 | `game/scripts/research_notebook.gd:924` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_19` | ろ過（結晶に母液が付着） | `game/scripts/research_notebook.gd:925` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_20` | 結晶の洗浄（水 %.1f mL 相当） | `game/scripts/research_notebook.gd:926` | 表示文（`operation_text`） | `%.1f` ← `(float(data.get("wash_water_kg"` |
| `research_notebook.operation_text.text_21` | 蒸発 %.0f s、加熱 %.0f W | `game/scripts/research_notebook.gd:927` | 表示文（`operation_text`） | `%.0f`, `%.0f` ← `[float(data.get("seconds", 0)), float(data.get("power_w", 0))]` |
| `research_notebook.operation_text.text_22` | ろ過 | `game/scripts/research_notebook.gd:928` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_23` | 指示薬で観測 | `game/scripts/research_notebook.gd:929` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_24` | 蒸発 %.4f kg | `game/scripts/research_notebook.gd:930` | 表示文（`operation_text`） | `%.4f` ← `float(data.get("water_kg"` |
| `research_notebook.operation_text.text_25` | 乾燥 | `game/scripts/research_notebook.gd:931` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_26` | この操作の内容は、まだ表示できません。 | `game/scripts/research_notebook.gd:932` | 表示文（`operation_text`） | なし |
| `research_notebook.observation_text.pungent_gas_evolving` | 刺激臭のある気体が出ている | `game/scripts/recovery_panel.gd:565`<br>`game/scripts/research_notebook.gd:946` | 表示文（`_render_liquor`） | なし |
| `research_notebook.observation_text.gas_evolution_stopped` | 気体が出なくなった | `game/scripts/recovery_panel.gd:565`<br>`game/scripts/research_notebook.gd:946` | 表示文（`_render_liquor`） | なし |
| `research_notebook.observation_text.precipitate_appeared` | 沈殿が現れた | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.solid_present` | 固体が見える | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.turbid` | 濁りが見える | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.solid_disappeared` | 固体が消えた | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.solvent_level_fell` | 液面が下がった | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.flame_color` | 炎の色を観察した | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.flame_masked` | 強い黄色にかくれて、ほかの弱い色の有無は判定できません | `game/scripts/research_notebook.gd:946` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.text` | 観察（内容を表示できません） | `game/scripts/research_notebook.gd:950` | 表示文（`observation_text`） | なし |
| `research_notebook.color_name.white` | 白色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.colorless` | 無色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.red` | 赤色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.orange` | 橙色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.yellow_orange` | 黄橙色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.yellow` | 黄色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.green` | 緑色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.blue` | 青色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.red_violet` | 赤紫色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.violet` | 紫色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.orange_red` | 橙赤色 | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.text` | 色を判定できません | `game/scripts/research_notebook.gd:954` | 表示文（`color_name`） | なし |
| `research_notebook.vessel_name.text` | 塩湖の鹹水  | `game/scripts/research_notebook.gd:1009` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_flask` | 蒸留装置 | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_absorber` | 吸収瓶 | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_lime` | 消石灰（水酸化カルシウム） | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_titrant` | 滴定に使う水酸化ナトリウム（NaOH） | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.paper` | ろ紙（捕集物） | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.gypsum_paper` | 予備ろ紙（捕集物） | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.unknown_a` | 試料 A | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.unknown_b` | 試料 B | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.beaker` | ビーカー | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.filtrate` | ろ液容器 | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.waste` | 排液容器 | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.test_a` | 試験容器 A | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.test_b` | 試験容器 B | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.test_c` | 試験容器 C | `game/scripts/research_notebook.gd:1010` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.text_2` | ビーカー %s | `game/scripts/research_notebook.gd:1018` | 表示文（`vessel_name`） | `%s` ← `id.trim_prefix("beaker` |
| `research_notebook.instrument_name.test_tower_inlet_concentration` | 入口の濃度 | `game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.test_tower_outlet_concentration` | 出口の濃度 | `game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.pilot_feed_concentration` | 供給液の濃度 | `game/scripts/research_notebook.gd:1030` | 表示文（`reading_name`） | なし |
| `research_notebook.instrument_name.pilot_absorber_concentration` | 吸収液の濃度 | `game/scripts/research_notebook.gd:1032` | 表示文（`reading_name`） | なし |
| `research_notebook.instrument_name.test_tower_inferred_stage_efficiency` | 段効率 | `game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.test_tower_inferred_hetp` | 等価段の高さ | `game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.test_tower_measured_stripping_recovery` | 回収率 | `game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1045` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.recovery_volume` | 終点までの滴下量 | `game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1040` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.recovery_ph` | pH計 | `game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1040` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.client_inspection_mass` | 依頼主の天秤 | `game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.balance` | 天秤 | `game/scripts/research_notebook.gd:1036`<br>`game/scripts/research_notebook.gd:1037` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.thermometer` | 温度計 | `game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.cylinder` | メスシリンダー | `game/scripts/research_notebook.gd:1036` | 表示文（`instrument_name`） | なし |
| `research_notebook.notice_text.quantitative_acid_trap_stripping_recovery` | 酸で全量を捕集して測った、追い出し側の回収率です。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.approximate_model` | この結果には、近似を使った計算が含まれます。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.no_kinetics` | 反応は一瞬で平衡に達するものとして計算しています。反応速度は含めていません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.reaction_heat_unevaluated` | 溶解・結晶化・反応の熱は含めていません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.uncalibrated_instrument` | 校正していない計器を使っています。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.ph_unavailable` | この条件では pH を測れません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.equilibrium_unavailable` | この条件は、平衡を計算できる範囲の外です。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.ideal_filter` | ろ過は、結晶に液が付かない理想的な場合として計算しています。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.color_model_unavailable` | この条件では、指示薬の色を判定できません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.indicator_probe_approximation` | 指示薬は、溶液を変化させずに色だけを見るものとして扱っています。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.gas_reactions_not_modeled` | 気体の反応は計算に含めていません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.dry_residue_unidentified` | 乾燥した残留物の成分は、特定されていません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.evaporation_approximation` | 蒸発は、指定した熱の配分で決めた近似です。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.retained_mother_liquor_approximation` | 結晶に付く母液の量は、近似で決めています。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.wash_displacement_approximation` | 洗浄で液が入れ替わる割合は、近似で決めています。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.flame_probe_approximation` | 炎色反応は、色を見る定性的な確認です。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.concentrated_solution_extrapolation` | データのある範囲を超えた濃い溶液です。計算値は定量的には信頼できません。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.text` | 計算上の注意があります（内容はこの画面では表示できません）。 | `game/scripts/research_notebook.gd:1055` | 表示文（`notice_text`） | なし |
| `research_notebook.form_dialog.ok_button_text` | 登録 | `game/scripts/research_notebook.gd:1062` | 確認ダイアログのボタン（`form_dialog`） | なし |
| `research_notebook.form_dialog.cancel_button_text` | 閉じる | `game/scripts/research_notebook.gd:1063` | 確認ダイアログの取消ボタン（`form_dialog`） | なし |
| `research_notebook.field_record.entry` | #%03d 第 %d 日 ▤ %sの踏査 | `game/scripts/research_notebook.gd:278` | 表示文（`field_title`） | `%03d`, `%d`, `%s` ← `[int(record.number), int(record.day), str(TranslationServer.translate(str(record.name_key)))]` |
| `research_notebook.field_record.kind` | 現地の記録 | `game/scripts/research_notebook.gd:310` | ラベル・本文（`_render_detail`） | なし |
| `research_notebook.operation_text.lead_chamber_factory` | 鉛室法の工場の運転 | `game/scripts/research_notebook.gd:907` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.limestone_factory` | 工場の実績（石灰石） | `game/scripts/research_notebook.gd:909`<br>`game/scripts/research_notebook.gd:1036` | 表示文（`operation_text`） | なし |
| `research_notebook.preheater.instrument_ammonia` | アンモニアの量 | `game/scripts/research_notebook.gd:1037` | 表示文（`instrument_name`） | なし |
| `research_notebook.preheater.instrument_co2` | 予熱部で追い出した二酸化炭素 | `game/scripts/research_notebook.gd:1038` | 表示文（`instrument_name`） | なし |
| `research_notebook.preheater.instrument_carbonate` | 石灰を入れる段の液の炭酸 | `game/scripts/research_notebook.gd:1038` | 表示文（`instrument_name`） | なし |
| `research_notebook.preheater.instrument_limestone` | 製品 1 t あたりの石灰石 | `game/scripts/research_notebook.gd:1039` | 表示文（`instrument_name`） | なし |
| `research_notebook.parameter_name.lime_milk` | 石灰乳の濃さ | `game/scripts/research_notebook.gd:790` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.lime_tanks` | 石灰の段の槽の数 | `game/scripts/research_notebook.gd:791` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.lime_residence` | 石灰の段の滞留時間 | `game/scripts/research_notebook.gd:792` | 表示文（`sample_code`） | なし |

## sandbox_bar

画面・部品：上部バー（資金・日付・画面の切り替え）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `sandbox_bar.navigation.text` | 地域 | `game/scripts/sandbox_bar.gd:7` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_2` | 地図 | `game/scripts/region.gd:199`<br>`game/scripts/sandbox_bar.gd:7` | 表示文（`set_display`） | なし |
| `sandbox_bar.navigation.text_3` | 立地 | `game/scripts/sandbox_bar.gd:7` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_4` | 施設 | `game/scripts/sandbox_bar.gd:8` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_5` | 実験台 | `game/scripts/sandbox_bar.gd:8` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_6` | 研究ノート | `game/scripts/sandbox_bar.gd:8` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_7` | 発注 | `game/scripts/sandbox_bar.gd:9` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_8` | 帳簿 | `game/scripts/sandbox_bar.gd:9` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_9` | タイトル | `game/scripts/sandbox_bar.gd:9` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.invoke.message` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/sandbox_bar.gd:48` | エラー表示（`invoke`） | なし |
| `sandbox_bar.money.text` |  銀 | `game/scripts/location_study.gd:1138`<br>`game/scripts/sandbox_bar.gd:54` | 表示文（`_construction_text`） | なし |
| `sandbox_bar.ready.arrears_text` | 返済が滞っています | `game/scripts/sandbox_bar.gd:120` | ラベル・本文（`_ready`） | なし |
| `sandbox_bar.refresh.day_text` | 第 %d 日 | `game/scripts/sandbox_bar.gd:199` | ラベル・本文（`refresh`） | `%d` ← `int(data.get("day"` |
| `sandbox_bar.refresh.funds_text` | 資金  | `game/scripts/sandbox_bar.gd:200` | ラベル・本文（`refresh`） | なし |
| `sandbox_bar.refresh.balance_text` | 本日の収支  | `game/scripts/sandbox_bar.gd:202` | ラベル・本文（`refresh`） | なし |
| `sandbox_bar.navigation.planet` | 惑星 | `game/scripts/sandbox_bar.gd:6` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.region.label` | 表示中の地域 | `game/scripts/sandbox_bar.gd:151` | ラベル・本文（`_ready`） | なし |
| `sandbox_bar.region.tooltip` | 地域・地図・立地の画面は、ここで選んだ地域を表示します。 | `game/scripts/sandbox_bar.gd:152`<br>`game/scripts/sandbox_bar.gd:160` | ツールチップ（`_ready`） | なし |
| `sandbox_bar.navigation.guide` | 手引き | `game/scripts/sandbox_bar.gd:177` | 表示文（`_ready`） | なし |

## sandbox_workspace

画面・部品：サンドボックスの保存・読込

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `sandbox_workspace.delivery_sources.label` | 倉庫（%s） | `game/scripts/sandbox_workspace.gd:271` | 表示文（`delivery_sources`） | `%s` ← `RegionWorkspace.region_name(where)` |

## saved_text

画面・部品：保存データに書き込まれる自動生成の文（研究ノートの記録・手順名・帳簿の摘要）

保存データには原文の固定値（`game/scripts/saved_text.gd`、Rust は `translation.rs` の `mod saved`）が入り、画面はこの文言で表示します。書き換えても保存データ・研究の判定（同じ手法かどうか）は変わらず、旧セーブも新しい文言で表示されます。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `saved_text.challenge.inspection_method` | {client}の品質検査 | `game/scripts/saved_text.gd:204` | 保存された自動生成の文を表示するとき（`display`） | `{client}` |
| `saved_text.challenge.inspection_notes` | 依頼主から受け取った、測定値と品質についての所見。 | `game/scripts/saved_text.gd:42` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.inspection_purpose` | 依頼主の品質検査 #%d | `game/scripts/saved_text.gd:167` | 保存された自動生成の文を表示するとき（`_patterns`） | `%d` |
| `saved_text.challenge.procedure_method` | 提出工程の再現記録 | `game/scripts/saved_text.gd:43` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.procedure_notes` | 依頼主の検査に合格した工程です。唯一の正解という意味ではありません。 | `game/scripts/saved_text.gd:44` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.procedure_purpose` | 塩の精製 ／ 提出工程 #%d | `game/scripts/saved_text.gd:168` | 保存された自動生成の文を表示するとき（`_patterns`） | `%d` |
| `saved_text.challenge.procedure_title` | 塩の精製 ／ 工程 v%d | `game/scripts/saved_text.gd:169` | 保存された自動生成の文を表示するとき（`_patterns`） | `%d` |
| `saved_text.ledger.construction` | 建設 | `game/scripts/saved_text.gd:40` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.transport` | 輸送 | `game/scripts/saved_text.gd:41` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.method` | 工程の定常状態の計算（近似・未校正） | `game/scripts/saved_text.gd:67` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.notes` | あなたが表示させた、工程の計算結果です。実測値ではありません。 | `game/scripts/saved_text.gd:68` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.estimate_note` | 工程の定常状態の計算です。実測値でも、校正した分析の結果でもありません。純度は、計算による推定値です。 | `game/scripts/saved_text.gd:69` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.purpose` | 塩精製（%s）の運転比較 | `game/scripts/saved_text.gd:170` | 保存された自動生成の文を表示するとき（`_patterns`） | `%s` |
| `saved_text.recovery.method_test_tower` | 小型の試験塔 | `game/scripts/saved_text.gd:39` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.method_titration` | 滴定 | `game/scripts/saved_text.gd:38` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.purpose` | アンモニアの回収 | `game/scripts/saved_text.gd:37` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.inspection_summary` | 依頼主の検査 #{attempt}：提出した質量 {mass} kg（はかりの分解能 {mass_resolution} kg、標準不確かさ {mass_uncertainty} kg、最大誤差 ±{mass_error} kg）。{component} の割合 {fraction}%（乾燥物基準。分解能 {fraction_resolution}%、標準不確かさ {fraction_uncertainty}%、最大誤差 ±{fraction_error}%）。判定：{result}。{reasons} | `game/scripts/saved_text.gd:145` | 保存された自動生成の文を表示するとき | `{attempt}`, `{mass}`, `{mass_resolution}`, `{mass_uncertainty}`, `{mass_error}`, `{component}`, `{fraction}`, `{fraction_resolution}`, `{fraction_uncertainty}`, `{fraction_error}`, `{result}`, `{reasons}` |
| `saved_text.challenge.inspection_reasons` | 理由：{reasons}。 | `game/scripts/saved_text.gd:334` | 保存された自動生成の文を表示するとき（`_value`） | `{reasons}` |
| `saved_text.challenge.result_pass` | 合格 | `game/scripts/saved_text.gd:127` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.result_fail` | 不合格 | `game/scripts/saved_text.gd:127` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.reason_mass` | 量が不足 | `game/scripts/saved_text.gd:328` | 保存された自動生成の文を表示するとき（`_value`） | なし |
| `saved_text.challenge.reason_purity` | {component} の純度が不足 | `game/scripts/saved_text.gd:330` | 保存された自動生成の文を表示するとき（`_value`） | `{component}` |
| `saved_text.challenge.reason_separator` | 、 | `game/scripts/saved_text.gd:334` | 保存された自動生成の文を表示するとき（`_value`） | なし |
| `saved_text.challenge.quality_line` | 商人の所見：{finding}。 | `game/scripts/saved_text.gd:147` | 保存された自動生成の文を表示するとき | `{finding}` |
| `saved_text.challenge.finding_bitter` | 苦みがある | `game/scripts/saved_text.gd:132` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.finding_hygroscopic` | 湿気を吸って固まりやすい | `game/scripts/saved_text.gd:133` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.finding_cloudy` | 水に溶かすと濁る | `game/scripts/saved_text.gd:134` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.provisional_note` | 純度の基準・提出量・検査の精度・報酬は、ゲームのために設定した値です。依頼主は、乾燥した提出物について、食塩の純度の推定・量・合否と、商人としての所見を返します。食品としての安全性を保証する基準ではありません。 | `game/scripts/saved_text.gd:66` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_tower` | 試験塔の入口と出口の濃度から性能を求めた | `game/scripts/saved_text.gd:45` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_titration` | 吸収液を逆滴定して回収率を測った | `game/scripts/saved_text.gd:46` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_independent_sample` | 事前の予測と、別の試料で測った値を比べた | `game/scripts/saved_text.gd:47` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_replication` | 同じ条件で独立に行った再実験と比べた | `game/scripts/saved_text.gd:48` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_pilot` | 物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた | `game/scripts/saved_text.gd:49` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.prediction_recovery` | 選んだ運転条件での回収率を、測る前に予測した | `game/scripts/saved_text.gd:50` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.prediction_hetp` | 等価段の高さ {center} m（±{half}） | `game/scripts/saved_text.gd:148` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.recovery.prediction_efficiency` | 段効率 {center}（±{half}） | `game/scripts/saved_text.gd:149` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.ledger.survey` | 調査 | `game/scripts/saved_text.gd:75` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.labor` | 人件費 | `game/scripts/saved_text.gd:76` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.upkeep` | 維持費 | `game/scripts/saved_text.gd:77` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.disposal` | 処分 | `game/scripts/saved_text.gd:78` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.method_sulfate` | 硫酸塩法 | `game/scripts/saved_text.gd:83` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.method_ammonia` | アンモニア法 | `game/scripts/saved_text.gd:84` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_salt` | 食塩 | `game/scripts/saved_text.gd:85` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_brine` | 鹹水 | `game/scripts/saved_text.gd:86` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_limestone` | 石灰石 | `game/scripts/saved_text.gd:87` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_carbon` | 炭 | `game/scripts/saved_text.gd:88` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_water` | 水 | `game/scripts/saved_text.gd:89` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_sulfuric_acid` | 硫酸 | `game/scripts/saved_text.gd:90` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_sulfur` | 硫黄 | `game/scripts/saved_text.gd:91` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_ammonia` | アンモニア | `game/scripts/saved_text.gd:92` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_carbon_dioxide` | 二酸化炭素 | `game/scripts/saved_text.gd:93` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_soda_ash` | ソーダ灰 | `game/scripts/saved_text.gd:94` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_residue` | 残渣 | `game/scripts/saved_text.gd:95` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_liquid_waste` | 廃液 | `game/scripts/saved_text.gd:96` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_recovered_acid` | 回収した塩酸 | `game/scripts/saved_text.gd:97` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.order.client_salt_guild_city` | {city}の塩商組合 | `game/scripts/saved_text.gd:107`<br>`game/scripts/saved_text.gd:117` | 保存された自動生成の文を表示するとき | `{city}` |
| `saved_text.order.client_glass_guild_city` | {city}のガラス工房組合 | `game/scripts/saved_text.gd:108`<br>`game/scripts/saved_text.gd:118` | 保存された自動生成の文を表示するとき | `{city}` |
| `saved_text.order.client_soap_guild_city` | {city}の石けん職人組合 | `game/scripts/saved_text.gd:109`<br>`game/scripts/saved_text.gd:119` | 保存された自動生成の文を表示するとき | `{city}` |
| `saved_text.order.salt_title` | {client}向けの塩 | `game/scripts/saved_text.gd:156` | 保存された自動生成の文を表示するとき | `{client}` |
| `saved_text.order.soda_title` | {client}向けのソーダ灰 | `game/scripts/saved_text.gd:157` | 保存された自動生成の文を表示するとき | `{client}` |
| `saved_text.order.salt_request` | {client}で使う塩が足りない。{quantity} を {deadline} 日以内に納めてほしい。質は {quality} 以上で頼む。 | `game/scripts/saved_text.gd:158` | 保存された自動生成の文を表示するとき | `{client}`, `{quantity}`, `{deadline}`, `{quality}` |
| `saved_text.order.soda_request` | {client}でソーダ灰が不足している。{quantity} を {deadline} 日以内に用意してほしい。純度は {quality} 以上が必要だ。 | `game/scripts/saved_text.gd:159` | 保存された自動生成の文を表示するとき | `{client}`, `{quantity}`, `{deadline}`, `{quality}` |
| `saved_text.sulfuric.purpose` | 硫酸の製造 | `game/scripts/saved_text.gd:51` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.method_bell_jar` | ガラス鐘の中で燃やす | `game/scripts/saved_text.gd:52` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.method_pilot` | 鉛室法 | `game/scripts/saved_text.gd:53` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.method_absorber` | 回収塔の試験 | `game/scripts/saved_text.gd:54` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_bell_jar` | 鐘の中で硫黄を燃やし、水に溶けた酸を滴定した | `game/scripts/saved_text.gd:55` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_precipitate` | 塩化バリウムの沈殿が希塩酸に溶けるかを確かめた | `game/scripts/saved_text.gd:56` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.prediction_sulfate` | 選んだ条件で硫酸になる割合を、測る前に予測した | `game/scripts/saved_text.gd:57` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_pilot` | パイロットの鉛室の運転と、研究室の記録を比べた | `game/scripts/saved_text.gd:58` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_absorber` | 回収塔の入口と出口の窒素酸化物から回収率を求めた | `game/scripts/saved_text.gd:59` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.rationale_free_and_fixed` | 石灰を入れる前と後に分けて蒸留し、出てきたアンモニアをそれぞれ滴定した | `game/scripts/saved_text.gd:61` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.rationale_gas_wash` | 出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた | `game/scripts/saved_text.gd:62` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.rationale_pilot` | 予熱部の段数を変えたパイロットの運転と、研究室の記録を比べた | `game/scripts/saved_text.gd:63` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.prediction_free_ammonia` | 母液の遊離のアンモニア {center} g/L（±{half}） | `game/scripts/saved_text.gd:150` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.preheater.prediction_limestone` | 製品 1 t あたりの石灰石 {center} kg（±{half}） | `game/scripts/saved_text.gd:151` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |

## sulfuric_panel

画面・部品：sulfuric_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `sulfuric_panel.title` | 硫酸の製造 | `game/scripts/facility.gd:65`<br>`game/scripts/lab_bench.gd:212`<br>`game/scripts/research_notebook.gd:87`<br>`game/scripts/sulfuric_panel.gd:74` | ボタン（`_build_ui`） | なし |
| `sulfuric_panel.tab_bench` | 実験台 | `game/scripts/sulfuric_panel.gd:90` | 表示文（`_ready`） | なし |
| `sulfuric_panel.tab_pilot` | パイロット | `game/scripts/sulfuric_panel.gd:91` | 表示文（`_ready`） | なし |
| `sulfuric_panel.tab_absorber` | 回収塔の試験 | `game/scripts/research_notebook.gd:910`<br>`game/scripts/sulfuric_panel.gd:92`<br>`game/scripts/sulfuric_panel.gd:213` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.reagent_sulfur` | 硫黄 | `game/scripts/research_notebook.gd:805`<br>`game/scripts/research_notebook.gd:1013`<br>`game/scripts/sulfuric_panel.gd:427` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.reagent_nitre` | 硝石（ソーダ硝石） | `game/scripts/research_notebook.gd:806`<br>`game/scripts/research_notebook.gd:1013`<br>`game/scripts/saved_text.gd:100`<br>`game/scripts/sulfuric_panel.gd:427` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.reagent_titrant` | 水酸化ナトリウム水溶液（滴定用） | `game/scripts/research_notebook.gd:1017`<br>`game/scripts/sulfuric_panel.gd:142`<br>`game/scripts/sulfuric_panel.gd:428` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.apparatus_jar` | ガラス鐘 | `game/scripts/research_notebook.gd:1014`<br>`game/scripts/sulfuric_panel.gd:430` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.apparatus_spoon` | 燃焼さじ | `game/scripts/research_notebook.gd:1015`<br>`game/scripts/sulfuric_panel.gd:430` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.vessel_jar_water` | 鐘の中の水 | `game/scripts/research_notebook.gd:1015` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.sulfur` | 硫黄 {量} g | `game/scripts/sulfuric_panel.gd:120` | 表示文（`_build_bench`） | `{量}` |
| `sulfuric_panel.nitre` | 硝石 {量} g | `game/scripts/sulfuric_panel.gd:121` | 表示文（`_build_bench`） | `{量}` |
| `sulfuric_panel.water` | 鐘の中の水 {量} mL | `game/scripts/sulfuric_panel.gd:122` | 表示文（`_build_bench`） | `{量}` |
| `sulfuric_panel.minutes` | 置いておく時間 {分} 分 | `game/scripts/sulfuric_panel.gd:123` | 表示文（`_build_bench`） | `{分}` |
| `sulfuric_panel.temperature` | 鐘の温度 {温度} ℃ | `game/scripts/sulfuric_panel.gd:124` | 表示文（`_build_bench`） | `{温度}` |
| `sulfuric_panel.burn` | ガラス鐘の中で燃やす | `game/scripts/research_notebook.gd:902`<br>`game/scripts/sulfuric_panel.gd:131` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.observation.blue_flame` | 青い炎をあげて燃えている | `game/scripts/research_notebook.gd:947` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.pungent_gas_filled` | 刺激臭のある気体が鐘に満ちた | `game/scripts/research_notebook.gd:947` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.reddish_brown_gas` | 赤褐色の気体が見える | `game/scripts/research_notebook.gd:948` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.liquid_drops_on_glass` | 鐘の内側に液の滴がついた | `game/scripts/research_notebook.gd:948` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.white_crystals_on_glass` | 鐘の内側に白い結晶がついた | `game/scripts/research_notebook.gd:949` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.precipitate_dissolved` | 沈殿は溶けた | `game/scripts/research_notebook.gd:949`<br>`game/scripts/sulfuric_panel.gd:381` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.precipitate_remained` | 沈殿は溶けずに残った | `game/scripts/research_notebook.gd:950`<br>`game/scripts/sulfuric_panel.gd:382` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.precipitate_title` | 沈殿の確認 | `game/scripts/sulfuric_panel.gd:136` | ラベル・本文（`_build_bench`） | なし |
| `sulfuric_panel.add_acid` | 希塩酸を加える | `game/scripts/research_notebook.gd:903`<br>`game/scripts/sulfuric_panel.gd:137` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.endpoint_reading` | pH %s<br>終点までの滴下量 %s mL（±0.01 mL） | `game/scripts/recovery_panel.gd:585`<br>`game/scripts/sulfuric_panel.gd:389` | 表示文（`_render_liquor`） | `%s`, `%s` ← `["%.2f" % float(bottle.ph), "%.2f" % float(bottle.used_ml)]` |
| `sulfuric_panel.calculate` | 硫酸になった割合を計算する | `game/scripts/research_notebook.gd:904`<br>`game/scripts/sulfuric_panel.gd:149` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.fraction_result` | 滴定で求めた酸 %s mol ／ 燃やした硫黄 %s mol ＝ %s%% | `game/scripts/sulfuric_panel.gd:398` | ラベル・本文（`refresh`） | `%s`, `%s`, `%s`, `%%` ← `["%.5f" % (float(fraction.value) * basis), "%.5f" % basis, _percent(float(fraction.value))]` |
| `sulfuric_panel.titration_note` | 溶けたままの亜硫酸も酸として滴定に入ります。沈殿の確認と合わせて考えてください。 | `game/scripts/sulfuric_panel.gd:153` | ラベル・本文（`_build_bench`） | なし |
| `sulfuric_panel.source` | 硫黄源 | `game/scripts/location_study.gd:274`<br>`game/scripts/location_study.gd:1145`<br>`game/scripts/sulfuric_panel.gd:158` | 表示文（`_build_lead_controls`） | なし |
| `sulfuric_panel.source_sulfur` | 自然硫黄 | `game/scripts/location_study.gd:276`<br>`game/scripts/research_notebook.gd:738`<br>`game/scripts/sulfuric_panel.gd:159` | 選択肢（`_build_lead_controls`） | なし |
| `sulfuric_panel.source_pyrite` | 黄鉄鉱 | `game/scripts/location_study.gd:276`<br>`game/scripts/mine_panel.gd:18`<br>`game/scripts/research_notebook.gd:738`<br>`game/scripts/sulfuric_panel.gd:160` | 選択肢（`_build_lead_controls`） | なし |
| `sulfuric_panel.sample_absorber` | 吸収塔の入口と出口の気体 | `game/scripts/research_notebook.gd:739` | 表示文（`method_tooltip`） | なし |
| `sulfuric_panel.air` | 空気 理論量の {倍率} 倍 | `game/scripts/sulfuric_panel.gd:161` | 表示文（`_build_pilot`） | `{倍率}` |
| `sulfuric_panel.pilot_nitre` | 硝石 硫黄 100 に対して {量} | `game/scripts/sulfuric_panel.gd:162` | 表示文（`_build_pilot`） | `{量}` |
| `sulfuric_panel.chamber` | 室の容積 {値} m³ | `game/scripts/location_study.gd:1152`<br>`game/scripts/sulfuric_panel.gd:163` | 表示文（`lead_design_text`） | `{値}` |
| `sulfuric_panel.chamber_temperature` | 室の温度 {温度} ℃ | `game/scripts/sulfuric_panel.gd:164` | 表示文（`_build_pilot`） | `{温度}` |
| `sulfuric_panel.steam` | 水蒸気 理論量の {倍率} 倍 | `game/scripts/sulfuric_panel.gd:165` | 表示文（`_build_pilot`） | `{倍率}` |
| `sulfuric_panel.glover` | 脱硝塔 | `game/scripts/location_study.gd:282`<br>`game/scripts/location_study.gd:1146`<br>`game/scripts/sulfuric_panel.gd:167`<br>`game/scripts/sulfuric_panel.gd:170` | 表示文（`_build_lead_controls`） | なし |
| `sulfuric_panel.glover_description` | 熱い炉のガスで酸を濃くし、酸に溶けた窒素酸化物をガスへ戻す塔。 | `game/scripts/sulfuric_panel.gd:168` | ラベル・本文（`_build_pilot`） | なし |
| `sulfuric_panel.absorber` | 窒素酸化物の回収塔 | `game/scripts/location_study.gd:285`<br>`game/scripts/location_study.gd:1151`<br>`game/scripts/research_notebook.gd:1018`<br>`game/scripts/sulfuric_panel.gd:173`<br>`game/scripts/sulfuric_panel.gd:202` | ラベル・本文（`_build_lead_controls`） | なし |
| `sulfuric_panel.absorber_description` | 出口のガスを濃い硫酸に通し、窒素酸化物を取り戻す塔。 | `game/scripts/sulfuric_panel.gd:174` | ラベル・本文（`_build_pilot`） | なし |
| `sulfuric_panel.tower_unused` | 使わない | `game/scripts/location_study.gd:284`<br>`game/scripts/location_study.gd:288`<br>`game/scripts/sulfuric_panel.gd:176` | 選択肢（`_build_lead_controls`） | なし |
| `sulfuric_panel.prediction_unmeasured` | この条件で硫酸になる割合は、まだ測っていません。 | `game/scripts/location_study.gd:387`<br>`game/scripts/sulfuric_panel.gd:184`<br>`game/scripts/sulfuric_panel.gd:447` | 表示文（`lead_prediction_text`） | なし |
| `sulfuric_panel.prediction_estimate` | あなたの記録からの推定：硫酸になる割合 %s%%（±%s）、硝石の消費 硫黄 100 に対して %s | `game/scripts/location_study.gd:384`<br>`game/scripts/sulfuric_panel.gd:443` | 表示文（`lead_prediction_text`） | `%s`, `%%`, `%s`, `%s` ← `["%.1f" % (float(prediction.conversion) * 100.0), Uncertainty.number(float(prediction.standard_uncertainty) * 100.0), "%.2f" % float(prediction.nitre_per_100_sulfur)]` |
| `sulfuric_panel.water_short` | 水蒸気が足りません。室に白い結晶がたまり、硫酸になりません。 | `game/scripts/research_notebook.gd:950`<br>`game/scripts/sulfuric_panel.gd:191` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.result_conversion` | 硫酸になった割合 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:404` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.result_acid_strength` | 酸の濃度 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:405` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.result_nitre` | 硝石の消費 硫黄 100 に対して %s（±%s） | `game/scripts/sulfuric_panel.gd:406` | 表示文（`refresh`） | `%s`, `%s` |
| `sulfuric_panel.result_exit_so2` | 排ガスの二酸化硫黄 %s kg/日（±%s） | `game/scripts/sulfuric_panel.gd:407` | 表示文（`refresh`） | `%s`, `%s` |
| `sulfuric_panel.result_exit_nox` | 排ガスの窒素酸化物 %s kg/日（±%s） | `game/scripts/sulfuric_panel.gd:408` | 表示文（`refresh`） | `%s`, `%s` |
| `sulfuric_panel.result_inlet` | 入口の窒素酸化物 %s | `game/scripts/sulfuric_panel.gd:417` | 表示文（`refresh`） | `%s` ← `("` |
| `sulfuric_panel.result_outlet` | 出口の窒素酸化物 %s | `game/scripts/sulfuric_panel.gd:418` | 表示文（`refresh`） | `%s` ← `("` |
| `sulfuric_panel.result_recovery` | 回収率 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:419` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.claim_example` | 硝石を加えて燃やすと、硫黄は硫酸になる | `game/scripts/sulfuric_panel.gd:227` | 入力欄の例示（`_build_notebook`） | なし |
| `sulfuric_panel.lead_chamber` | 鉛室 | `game/scripts/research_notebook.gd:1003`<br>`game/scripts/research_notebook.gd:1018` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.instrument_conversion` | 硫酸になった割合 | `game/scripts/research_notebook.gd:1041`<br>`game/scripts/research_notebook.gd:1041`<br>`game/scripts/research_notebook.gd:1047` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_acid_strength` | 酸の濃度 | `game/scripts/research_notebook.gd:1042` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_nitre` | 硝石の消費 | `game/scripts/research_notebook.gd:808`<br>`game/scripts/research_notebook.gd:1042`<br>`game/scripts/research_notebook.gd:1047` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.instrument_exit_so2` | 排ガスの二酸化硫黄 | `game/scripts/research_notebook.gd:1043` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_exit_nox` | 排ガスの窒素酸化物 | `game/scripts/research_notebook.gd:1043` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_inlet` | 入口の窒素酸化物 | `game/scripts/research_notebook.gd:1044`<br>`game/scripts/research_notebook.gd:1048` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_outlet` | 出口の窒素酸化物 | `game/scripts/research_notebook.gd:1044` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.parameter_air` | 空気 | `game/scripts/research_notebook.gd:807` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.parameter_chamber` | 室の容積 | `game/scripts/research_notebook.gd:809` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.result_nox_recovery` | 窒素酸化物の回収率 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:411` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.instrument_nox_recovery` | 窒素酸化物の回収率 | `game/scripts/research_notebook.gd:1048` | 表示文（`instrument_name`） | なし |

## title

画面・部品：タイトル

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `title.show_title.button` | はじめから | `game/scripts/title.gd:35` | ボタン（`show_title`） | なし |
| `title.show_title.label` | 研究機関を立ち上げ、自由に発展させます。 | `game/scripts/title.gd:38` | ラベル・本文（`show_title`） | なし |
| `title.show_title.button_2` | つづきから | `game/scripts/title.gd:39` | ボタン（`show_title`） | なし |
| `title.show_title.missing_save` | 保存データがありません | `game/scripts/title.gd:43` | ラベル・本文（`show_title`） | なし |
| `title.show_title.button_3` | 自由実験 | `game/scripts/title.gd:46` | ボタン（`show_title`） | なし |
| `title.show_title.button_4` | 化学式ラボ | `game/scripts/title.gd:49` | ボタン（`show_title`） | なし |
| `title.show_title.label_2` | 化学の計算には、画面に示した近似が含まれます。価格と報酬は、ゲームのために設定した値です。 | `game/scripts/title.gd:52` | ラベル・本文（`show_title`） | なし |
| `title.result.text` | この操作はいまはできません。 | `game/scripts/title.gd:121` | エラー表示（`_result`） | なし |

## transport

画面・部品：transport

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `transport.legend.pipeline` | 青：パイプライン | `game/scripts/region_map.gd:161` | 表示文（`legend_text`） | なし |
| `transport.legend.wagonway` | 橙：馬車軌道 | `game/scripts/region_map.gd:161` | 表示文（`legend_text`） | なし |
| `transport.legend.flow` | 緑の線：今日、荷が通った経路（太いほど多い） | `game/scripts/region_map.gd:162` | 表示文（`legend_text`） | なし |
| `transport.legend.roads` | 荷車道は、急な斜面を除いてどこでも通れます（地図には描きません）。 | `game/scripts/region_map.gd:162` | 表示文（`legend_text`） | なし |
| `transport.tooltip` | %s %s km ／ 今日 %s t（1 日に運べる量 %s t） | `game/scripts/region_map.gd:638`<br>`game/scripts/region_map.gd:642` | 表示文（`transport_tooltip`） | `%s`, `%s`, `%s`, `%s` ← `[kind_name(str(line.get("kind", ""))), _km(float(line.get("length_km", 0))), 				_tonnes(float(line.get("today_t", 0))), _tonnes(float(line.get("cargo_capacity_t_per_day", line.get("capacity_t_per_day", 0))))]` |
| `transport.kind.pipeline` | パイプライン | `game/scripts/region_map.gd:649`<br>`game/scripts/transport_panel.gd:51` | 表示文（`kind_name`） | なし |
| `transport.kind.wagonway` | 馬車軌道 | `game/scripts/region_map.gd:650`<br>`game/scripts/transport_panel.gd:52` | 表示文（`kind_name`） | なし |
| `transport.kind.road` | 荷車道 | `game/scripts/region_map.gd:651` | 表示文（`kind_name`） | なし |
| `transport.panel.heading` | 交通を建設する | `game/scripts/transport_panel.gd:46` | ラベル・本文（`_init`） | なし |
| `transport.panel.cargo` | 運ぶもの | `game/scripts/transport_panel.gd:54` | 表示文（`_init`） | なし |
| `transport.cargo.water` | 水 | `game/scripts/transport_panel.gd:11` | 表示文 | なし |
| `transport.cargo.brine` | 鹹水 | `game/scripts/transport_panel.gd:11` | 表示文 | なし |
| `transport.cargo.sulfuric_acid` | 硫酸 | `game/scripts/transport_panel.gd:11` | 表示文 | なし |
| `transport.description.pipeline` | 液体を管で流します。建設費はかかりますが、大量の水や鹹水を安く運べます。固体は運べません。 | `game/scripts/transport_panel.gd:158` | ラベル・本文（`_kind_changed`） | なし |
| `transport.description.wagonway` | 木や鉄の軌条の上を、馬が貨車を引きます。荷車道より安く、多く運べます。急な坂は越えられません。 | `game/scripts/transport_panel.gd:158` | ラベル・本文（`_kind_changed`） | なし |
| `transport.panel.pick_start` | 始点を選ぶ | `game/scripts/transport_panel.gd:62` | ボタン（`_init`） | なし |
| `transport.panel.pick_end` | 終点を選ぶ | `game/scripts/transport_panel.gd:64` | ボタン（`_init`） | なし |
| `transport.panel.guide_start` | 地図で始点を選んでください。 | `game/scripts/transport_panel.gd:207` | ラベル・本文（`_render_quote`） | なし |
| `transport.panel.guide_end` | 地図で終点を選んでください。 | `game/scripts/transport_panel.gd:207` | ラベル・本文（`_render_quote`） | なし |
| `transport.quote.length` | 長さ %s km | `game/scripts/transport_panel.gd:214` | ラベル・本文（`_render_quote`） | `%s` ← `Map._km(float(quote.length_km))` |
| `transport.quote.construction` | 建設費 %s 銀 | `game/scripts/transport_panel.gd:215` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.construction_silver)))` |
| `transport.quote.capacity` | 1 日に運べる量 %s t | `game/scripts/transport_panel.gd:217` | ラベル・本文（`_render_quote`） | `%s` ← `Map._tonnes(capacity)` |
| `transport.quote.rate` | 運賃 %s 銀/(t·km)（荷車道は %s） | `game/scripts/transport_panel.gd:218` | ラベル・本文（`_render_quote`） | `%s`, `%s` ← `[rate(float(quote.rate_silver_per_t_km)), rate(float(quote.road_rate_silver_per_t_km))]` |
| `transport.quote.upkeep` | 維持費 %s 銀/日 | `game/scripts/transport_panel.gd:219` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.upkeep_silver_per_day)))` |
| `transport.panel.build` | 建設する | `game/scripts/transport_panel.gd:79` | ボタン（`_init`） | なし |
| `transport.panel.cancel` | やめる | `game/scripts/transport_panel.gd:82`<br>`game/scripts/transport_panel.gd:309` | ボタン（`_init`） | なし |
| `transport.list.row_cargo` | %s（%s） %s km ／ 今日 %s t | `game/scripts/transport_panel.gd:276` | 表示文（`line_text`） | `%s`, `%s`, `%s`, `%s` ← `[kind_text, cargo_name(str(line.cargo)), length, today]` |
| `transport.list.row` | %s %s km ／ 今日 %s t | `game/scripts/transport_panel.gd:277` | 表示文（`line_text`） | `%s`, `%s`, `%s` ← `[kind_text, length, today]` |
| `transport.list.remove` | 撤去 | `game/scripts/transport_panel.gd:292`<br>`game/scripts/transport_panel.gd:304`<br>`game/scripts/transport_panel.gd:308` | ボタン（`_render_list`） | なし |
| `transport.error.no_route` | この二つの地点を、%s で結べる経路がありません（勾配が急すぎるか、水域が間にあります）。 | `game/scripts/transport_panel.gd:341` | エラー表示（`error_text`） | `%s` ← `Map.kind_name(line_kind)` |
| `transport.error.no_pipe` | %s を流せる管がありません（腐食に耐える管が必要です）。 | `game/scripts/transport_panel.gd:342` | エラー表示（`error_text`） | `%s` ← `cargo_name(str(error.get("cargo"` |
| `transport.error.in_use` | 荷を運んでいる途中のため、いまは撤去できません。 | `game/scripts/transport_panel.gd:343` | エラー表示（`error_text`） | なし |
| `transport.result.built` | %s を建設しました（%s km、%s 銀）。 | `game/scripts/transport_panel.gd:238` | 表示文（`build`） | `%s`, `%s`, `%s` ← `[Map.kind_name(str(result.kind)), Map._km(float(result.length_km)), Bar.grouped(str(int(result.construction_silver)))]` |
| `transport.confirm.remove` | %s（%s km）を撤去します。建設費は戻りません。 | `game/scripts/transport_panel.gd:307` | 確認ダイアログの本文（`confirm_remove`） | `%s`, `%s` ← `[Map.kind_name(str(line.kind)), Map._km(float(line.length_km))]` |
| `transport.panel.kind` | 種類 | `game/scripts/transport_panel.gd:47` | 表示文（`_init`） | なし |
| `transport.list.heading` | 建てた交通 | `game/scripts/transport_panel.gd:88` | ラベル・本文（`_init`） | なし |
| `transport.result.removed` | %s（%s km）を撤去しました。 | `game/scripts/transport_panel.gd:330` | 操作結果の表示（`remove_line`） | `%s`, `%s` ← `[Map.kind_name(str(line.get("kind", ""))), Map._km(float(line.get("length_km", 0)))]` |

## workspace_archive

画面・部品：保存データの読込（エラー表示）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `workspace_archive.unsupported.unsupported` | この保存データは、このバージョンでは開けません。 | `game/scripts/workspace_archive.gd:10` | 表示文（`UNSUPPORTED`） | なし |
| `workspace_archive.failure.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/workspace_archive.gd:108` | エラー表示（`_failure`） | なし |

## RUST_CHALLENGE

Rust アダプタ（`crates/chemifacta-godot`）の「研究課題」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_CHALLENGE_ERROR_SEED` | 課題を始められませんでした。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:242` | 操作・読込が受け付けられないときのエラー表示（`start`） | なし |
| `RUST_CHALLENGE_ERROR_CLAIM_ID` | 提出する主張を選べませんでした。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:292` | 操作・読込が受け付けられないときのエラー表示（`submit_with_notebook`） | なし |
| `RUST_CHALLENGE_ERROR_CLAIM_INPUT` | 提出する主張の指定が正しくありません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:300` | 操作・読込が受け付けられないときのエラー表示（`submit_with_notebook`） | なし |
| `RUST_CHALLENGE_ERROR_INSPECTION_MISSING` | 依頼主の品質検査が見つかりません。 | 研究ノート<br>研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:330`<br>`crates/chemifacta-godot/src/notebook_session.rs:236` | 操作・読込が受け付けられないときのエラー表示（`record_inspection`） | なし |
| `RUST_CHALLENGE_ERROR_NOT_STARTED` | 研究課題を先に開始してください。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:378` | 操作・読込が受け付けられないときのエラー表示（`session`） | なし |
| `RUST_CHALLENGE_ERROR_VESSEL_MISSING` | 提出する容器が見つかりません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:390` | 操作・読込が受け付けられないときのエラー表示（`target`） | なし |
| `RUST_CHALLENGE_ERROR_LIMIT` | 提出の記録が上限に達したため、これ以上提出できません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:396` | 操作・読込が受け付けられないときのエラー表示（`limit`） | なし |
| `RUST_CHALLENGE_FAILURE_MASS` | 量が足りません。依頼主の測定では {} kg（誤差 ±{} kg）、必要なのは {} kg 以上です。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:198` | Rust から返る表示文（`failure_messages`） | `{}`, `{}`, `{}` ← `report.mass_kg.value.to_string()`, `report.mass_kg.maximum_error.to_string()`, `conditions.minimum_mass_kg.to_string()` |
| `RUST_CHALLENGE_FAILURE_PURITY` | {} の純度が足りません。依頼主の測定では {:.1}%（誤差 ±{:.1}%）、必要なのは {:.1}% 以上です。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:206` | Rust から返る表示文（`failure_messages`） | `{}`, `{:.1}`, `{:.1}`, `{:.1}` ← `report.component.clone()`, `percent(report.nacl_mass_fraction.value)`, `percent(report.nacl_mass_fraction.maximum_error)`, `percent(conditions.minimum_nacl_mass_fraction)` |
| `RUST_CHALLENGE_ERROR_REPLAY` | 課題の記録が現在のデータと一致しません。現在の課題はそのままです。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:402` | 操作・読込が受け付けられないときのエラー表示（`replay`） | なし |
| `RUST_CHALLENGE_ERROR_WET_SAMPLE` | 提出物に水分・液体・気体が残っています。乾燥させてから提出してください。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:413` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_CHALLENGE_ERROR_EMPTY_SAMPLE` | 容器に提出できる乾燥試料がありません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:417` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_CHALLENGE_ERROR_EVIDENCE` | 主張の裏づけにする研究ノートの記録に問題があります。主張と記録の対応を見直してください。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:421` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_CHALLENGE_ERROR_MODEL` | この試料と課題の条件では、検査を行えません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:425` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |

## RUST_COMMON

Rust アダプタ（`crates/chemifacta-godot`）の「共通」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_COMMON_ERROR_INPUT` | この操作は受け付けられませんでした。入力した値を見直してください。 | アンモニア回収パネル・研究ノート・立地の比較<br>サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/acid.rs:72`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:109`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:127`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:180`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:190`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:444`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:99`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:128`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:154`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:164`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:43`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:70`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:77`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:83`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:89`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:95`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:152`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:323`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:481`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:720`<br>`crates/chemifacta-godot/src/economy_session/transport.rs:68`<br>`crates/chemifacta-godot/src/economy_session.rs:143`<br>`crates/chemifacta-godot/src/economy_session.rs:278`<br>`crates/chemifacta-godot/src/economy_session.rs:289`<br>`crates/chemifacta-godot/src/economy_session.rs:299`<br>`crates/chemifacta-godot/src/economy_session.rs:872`<br>`crates/chemifacta-godot/src/economy_session.rs:896`<br>`crates/chemifacta-godot/src/economy_session.rs:1193`<br>`crates/chemifacta-godot/src/economy_session.rs:1477`<br>`crates/chemifacta-godot/src/economy_session.rs:1484`<br>`crates/chemifacta-godot/src/economy_session.rs:1521`<br>`crates/chemifacta-godot/src/economy_session.rs:1542`<br>`crates/chemifacta-godot/src/economy_session.rs:1570`<br>`crates/chemifacta-godot/src/economy_session.rs:1596`<br>`crates/chemifacta-godot/src/economy_session.rs:2165`<br>`crates/chemifacta-godot/src/economy_session.rs:2167`<br>`crates/chemifacta-godot/src/economy_session.rs:2183`<br>`crates/chemifacta-godot/src/economy_session.rs:2197`<br>`crates/chemifacta-godot/src/economy_session.rs:2213`<br>`crates/chemifacta-godot/src/economy_session.rs:2243`<br>`crates/chemifacta-godot/src/economy_session.rs:2283`<br>`crates/chemifacta-godot/src/economy_session.rs:2293`<br>`crates/chemifacta-godot/src/economy_session.rs:2504`<br>`crates/chemifacta-godot/src/economy_session.rs:2684`<br>`crates/chemifacta-godot/src/economy_session.rs:2689`<br>`crates/chemifacta-godot/src/economy_session.rs:2884`<br>`crates/chemifacta-godot/src/planet_view.rs:82`<br>`crates/chemifacta-godot/src/planet_view.rs:99`<br>`crates/chemifacta-godot/src/preheater_session.rs:1006`<br>`crates/chemifacta-godot/src/preheater_session.rs:1011`<br>`crates/chemifacta-godot/src/recovery_session.rs:776`<br>`crates/chemifacta-godot/src/regional_view.rs:720`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:850` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_COMMON_ERROR_SAVE_VERSION` | この保存データは、このバージョンでは開けません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:104`<br>`crates/chemifacta-godot/src/economy_session.rs:269`<br>`crates/chemifacta-godot/src/economy_session.rs:863`<br>`crates/chemifacta-godot/src/economy_session.rs:1321`<br>`crates/chemifacta-godot/src/economy_session.rs:1353`<br>`crates/chemifacta-godot/src/economy_session.rs:1516`<br>`crates/chemifacta-godot/src/economy_session.rs:1643`<br>`crates/chemifacta-godot/src/economy_session.rs:1810`<br>`crates/chemifacta-godot/src/economy_session.rs:1873`<br>`crates/chemifacta-godot/src/economy_session.rs:1881`<br>`crates/chemifacta-godot/src/economy_session.rs:2549` | 操作・読込が受け付けられないときのエラー表示（`planet_ref`） | なし |
| `RUST_COMMON_ERROR_SAVE_LIMIT` | 保存サイズの上限を超えています。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:1662` | 操作・読込が受け付けられないときのエラー表示（`restore_json`） | なし |
| `RUST_COMMON_ERROR_DATA` | データに問題が見つかりました。直前の保存から再開してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>立地の比較<br>`crates/chemifacta-godot/src/economy_session/regions.rs:34`<br>`crates/chemifacta-godot/src/economy_session/transport.rs:145`<br>`crates/chemifacta-godot/src/economy_session.rs:1395`<br>`crates/chemifacta-godot/src/economy_session.rs:2032`<br>`crates/chemifacta-godot/src/economy_session.rs:2573`<br>`crates/chemifacta-godot/src/economy_session.rs:2627`<br>`crates/chemifacta-godot/src/economy_session.rs:2653`<br>`crates/chemifacta-godot/src/industry_session.rs:1739`<br>`crates/chemifacta-godot/src/world_session.rs:999`<br>`game/scripts/mine_panel.gd:167` | 操作・読込が受け付けられないときのエラー表示（`analysis_days`） | なし |

## RUST_ECONOMY

Rust アダプタ（`crates/chemifacta-godot`）の「サンドボックスの経済」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_ECONOMY_RECOVERY_HISTORY` | 実績の回収率 {:.2}%（第 {} 日〜第 {} 日） | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:119`<br>`crates/chemifacta-godot/src/economy_session.rs:3229`<br>`crates/chemifacta-godot/src/translation.rs:329`<br>`crates/chemifacta-godot/src/translation.rs:333` | 工場の回収率の実績（`view`） | `{:.2}`, `{}`, `{}` ← `format!("{:.2}", self.recovery.value*100.0)`, `format!("{}", self.day)`, `format!("{}", self.day)` |
| `RUST_ECONOMY_LIMESTONE_HISTORY` | 実績の石灰石 {:.1} kg/t（第 {} 日〜第 {} 日） | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:79`<br>`crates/chemifacta-godot/src/economy_session.rs:3252` | Rust から返る表示文（`view`） | `{:.1}`, `{}`, `{}` ← `format!("{:.1}", self.limestone.value)`, `format!("{}", self.day)`, `format!("{}", self.day)` |
| `RUST_ECONOMY_ERROR_WAREHOUSE_SAVE` | 倉庫の保存データに問題があります。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:309` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_ECONOMY_ERROR_LOGISTICS_DAY` | 経済と物流の保存データで、日付が合っていません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:321`<br>`crates/chemifacta-godot/src/economy_session.rs:334`<br>`crates/chemifacta-godot/src/economy_session.rs:1499` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_ECONOMY_ERROR_ORDER` | 品目・数量・発注の状態を確かめてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:522`<br>`crates/chemifacta-godot/src/economy_session.rs:2478`<br>`crates/chemifacta-godot/src/economy_session.rs:2545` | 操作・読込が受け付けられないときのエラー表示（`submit_order`） | なし |
| `RUST_ECONOMY_ERROR_DELIVERY_VESSEL` | 納品できる容器がありません。実験台か倉庫に品物を用意してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:526`<br>`crates/chemifacta-godot/src/economy_session.rs:557`<br>`crates/chemifacta-godot/src/economy_session.rs:2539` | 操作・読込が受け付けられないときのエラー表示（`submit_order`） | なし |
| `RUST_ECONOMY_ERROR_LAB_CONNECTION` | 実験台に接続できません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:551`<br>`crates/chemifacta-godot/src/economy_session.rs:606` | 操作・読込が受け付けられないときのエラー表示（`submit_order`） | なし |
| `RUST_ECONOMY_ERROR_OPERATION` | この操作はいまはできません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/transport.rs:80`<br>`crates/chemifacta-godot/src/economy_session/transport.rs:429`<br>`crates/chemifacta-godot/src/economy_session.rs:601`<br>`crates/chemifacta-godot/src/economy_session.rs:2547` | 操作・読込が受け付けられないときのエラー表示（`line_cargo`） | なし |
| `RUST_ECONOMY_ERROR_PROCEDURE` | この手順は実行できません。手順を確かめてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:630`<br>`crates/chemifacta-godot/src/economy_session.rs:633`<br>`crates/chemifacta-godot/src/economy_session.rs:2546` | 操作・読込が受け付けられないときのエラー表示（`run_template`） | なし |
| `RUST_ECONOMY_ERROR_SCALE` | この規模の設備は建てられません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:664`<br>`crates/chemifacta-godot/src/economy_session.rs:2552` | 操作・読込が受け付けられないときのエラー表示（`charge_construction`） | なし |
| `RUST_ECONOMY_ERROR_DRY_PRODUCT` | 条件に合う品がありません。乾いた結晶を倉庫か容器に用意してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:1114`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:1142`<br>`crates/chemifacta-godot/src/economy_session.rs:1535`<br>`crates/chemifacta-godot/src/economy_session.rs:1563`<br>`crates/chemifacta-godot/src/economy_session.rs:1588`<br>`crates/chemifacta-godot/src/economy_session.rs:2540`<br>`crates/chemifacta-godot/src/economy_session.rs:2896`<br>`crates/chemifacta-godot/src/planet_view.rs:101` | 操作・読込が受け付けられないときのエラー表示（`region_quote`） | なし |
| `RUST_ECONOMY_ERROR_SAVE_FORMAT` | 経済の保存データに問題があります。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:1665` | 操作・読込が受け付けられないときのエラー表示（`restore_json`） | なし |
| `RUST_ECONOMY_ERROR_NOT_STARTED` | タイトル画面の「はじめから」で研究機関を立ち上げてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:1702`<br>`crates/chemifacta-godot/src/economy_session.rs:1707`<br>`crates/chemifacta-godot/src/economy_session.rs:2532`<br>`crates/chemifacta-godot/src/planet_view.rs:98` | 操作・読込が受け付けられないときのエラー表示（`live`） | なし |
| `RUST_ECONOMY_ERROR_ROAD_CONNECTION` | この場所は道路につながっていません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2325`<br>`crates/chemifacta-godot/src/economy_session.rs:2536` | 操作・読込が受け付けられないときのエラー表示（`transport_quote`） | なし |
| `RUST_ECONOMY_ERROR_SALE_QUANTITY` | 売る量を、在庫の範囲で指定してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2331`<br>`crates/chemifacta-godot/src/economy_session.rs:2544` | 操作・読込が受け付けられないときのエラー表示（`transport_quote`） | なし |
| `RUST_ECONOMY_ERROR_MARKET_ROAD` | 市場まで品物を運ぶ道がありません。馬車軌道でつなぐか、道の通じている場所に建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2343`<br>`crates/chemifacta-godot/src/economy_session.rs:2534`<br>`crates/chemifacta-godot/src/economy_session.rs:2876` | 操作・読込が受け付けられないときのエラー表示（`transport_quote`） | なし |
| `RUST_ECONOMY_ERROR_WAREHOUSE_FULL` | 倉庫に入りきりません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2355`<br>`crates/chemifacta-godot/src/economy_session.rs:2550` | 操作・読込が受け付けられないときのエラー表示（`merge`） | なし |
| `RUST_ECONOMY_ERROR_REAGENT_EMPTY` | この試薬は残っていません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2384`<br>`crates/chemifacta-godot/src/economy_session.rs:2542` | 操作・読込が受け付けられないときのエラー表示（`charge_reagents`） | なし |
| `RUST_ECONOMY_ERROR_REAGENT_QUANTITY` | 使う量を、残量の範囲で指定してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2422`<br>`crates/chemifacta-godot/src/economy_session.rs:2543` | 操作・読込が受け付けられないときのエラー表示（`charge_reagents`） | なし |
| `RUST_ECONOMY_ERROR_EQUIPMENT_LIMIT` | これ以上の設備は置けません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2435`<br>`crates/chemifacta-godot/src/economy_session.rs:2551` | 操作・読込が受け付けられないときのエラー表示（`equipment_change_cost`） | なし |
| `RUST_ECONOMY_ERROR_EXPORT_CAPACITY` | 輸出商はこれ以上買い取れません（今月の上限 {monthly_cap_kg} kg）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2462`<br>`crates/chemifacta-godot/src/economy_session.rs:2562` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `{monthly_cap_kg}` ← `crate::translation::mass_number(monthly_cap_kg)` |
| `RUST_ECONOMY_ERROR_EXPORT_NOT_BOUGHT` | %s の輸出商は %s を買い取りません。港までの運賃が、遠くの市場での値段を上回るためです。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2459`<br>`crates/chemifacta-godot/src/economy_session.rs:2513`<br>`crates/chemifacta-godot/src/economy_session.rs:2556`<br>`game/scripts/regional_inventory.gd:256` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `%s`, `%s` |
| `RUST_ECONOMY_ERROR_FUNDS` | 資金が足りません（必要 {} 銀 ／ 現在 {} 銀）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2472`<br>`crates/chemifacta-godot/src/economy_session.rs:2560`<br>`crates/chemifacta-godot/src/economy_session.rs:3665`<br>`crates/chemifacta-godot/src/planet_view.rs:107`<br>`crates/chemifacta-godot/src/translation.rs:300`<br>`crates/chemifacta-godot/src/translation.rs:302` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `{}`, `{}` ← `grouped_money(required).to_string()`, `grouped_money(available).to_string()` |
| `RUST_ECONOMY_ERROR_CITY_MISSING` | この地域には取引できる都市がありません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2533`<br>`crates/chemifacta-godot/src/world_session.rs:1155` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_TRANSPORT_ROAD` | 運ぶ道がありません。道路をつないでください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2535`<br>`crates/chemifacta-godot/src/world_session.rs:1164` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_FACILITY_MISSING` | 施設がまだありません。「施設」の画面で建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2537`<br>`crates/chemifacta-godot/src/world_session.rs:1148` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_ORDER_LOAD` | この発注の状態を読み込めませんでした。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2548` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_MISSING_SOURCE` | この場所では {s} の調達先が見つかっていません。地図で調査してから建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2565`<br>`crates/chemifacta-godot/src/economy_session.rs:2640`<br>`crates/chemifacta-godot/src/planet_view.rs:109` | 操作・読込が受け付けられないときのエラー表示（`response`） | `{s}` |
| `RUST_ECONOMY_LOAN_INSUFFICIENT_FUNDS` | 返済に必要な資金が足りません（必要 {} 銀 ／ 現在 {} 銀）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2584` | Rust から返る表示文（`repayment_message`） | `{}`, `{}` ← `chemifacta_economy::format_silver(report.required)`, `chemifacta_economy::format_silver(report.available)` |
| `RUST_ECONOMY_ERROR_INSTITUTION_NAME` | 名前は 1〜20 文字で入力してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:451`<br>`game/scripts/ledger.gd:119`<br>`game/scripts/ledger.gd:154`<br>`game/scripts/title.gd:80` | 操作・読込が受け付けられないときのエラー表示（`set_institution_name`） | なし |

## RUST_ENVIRONMENT

Rust アダプタ（`crates/chemifacta-godot`）の「環境」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_ENVIRONMENT_PH_UNAVAILABLE` | pH は推定できません（この水は、簡略化した計算の対象外です） | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:667` | pH を出せない理由（`environment_view`） | なし |

## RUST_INDUSTRY

Rust アダプタ（`crates/chemifacta-godot`）の「立地の比較」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_INDUSTRY_ROUTE_SULFATE` | 硫酸塩法 | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1656`<br>`crates/chemifacta-godot/src/industry_session.rs:2818`<br>`crates/chemifacta-godot/src/regional_view.rs:324` | 製法の名前（`route_label`） | なし |
| `RUST_INDUSTRY_ROUTE_AMMONIA` | アンモニア法 | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1657`<br>`crates/chemifacta-godot/src/industry_session.rs:2819`<br>`crates/chemifacta-godot/src/regional_view.rs:325` | 製法の名前（`route_label`） | なし |
| `RUST_INDUSTRY_ROUTE_LEAD_CHAMBER` | 鉛室法 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:328`<br>`game/scripts/location_study.gd:764`<br>`game/scripts/region_map.gd:870`<br>`game/scripts/region_world.gd:357`<br>`game/scripts/regional_inventory.gd:374` | 製法の名前（`method_name`） | なし |
| `RUST_INDUSTRY_ERROR_RECOVERY` | アンモニアの回収率は 0〜100% の範囲で指定してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:78` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_ROUTE` | 製法を選び直してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:82` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_ACID` | 硫酸の入手方法を選び直してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:86` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_DISPOSAL` | 処分先を選び直してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:90` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_AMMONIA_PRICE` | アンモニアの単価は 0〜10億の範囲で指定してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:94` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_NOTE_CANDIDATE_COMPARISON` | ここに挙げた候補地どうしの比較です。地域のすべての場所を調べたものではありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:418` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_PROVISIONAL_ECONOMY` | 価格と道路は、比較のために現在の状態で固定しています。建設費・需給・在庫の変化は含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:419` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_REFINING_BOUNDARY` | 原料の精製は比較に含めていません。分析値は、供給できるかの判定にだけ使います。実際の品位による採掘・精製費も含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:420` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_DISPOSAL_BOUNDARY` | 敷地内での処分は、すべての候補で同じ単価として扱います。処分の容量と排水の環境への影響は含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:421` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_EMISSIONS_BOUNDARY` | 二酸化炭素（CO2）は工程からの排出量です。輸送の排出係数がないため、輸送で出る分は含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:422` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_ACID_APPROXIMATION` | 現地での硫酸製造は、原料が完全に反応するものとして大まかに見積もっています。排熱の利用による燃料・費用の減りは含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:423` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_ERROR_CANDIDATES_MISSING` | 比べられる候補地がありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:487` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_ERROR_SHORE_MISSING` | 湖岸が見つかりません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:507`<br>`crates/chemifacta-godot/src/industry_session.rs:521` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_ERROR_PATH_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:678` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_ERROR_WATER_PATH` | 取水の管を引けません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:766` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_TOPOLOGY_SOURCE` | 比較のために仮に引いた道路です。公開されている地形・湖岸・都市・河川にもとづきます。資源への支線は、調査報告のある地点にだけ引いています。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:864` | 地図の出典（`map_view`） | なし |
| `RUST_INDUSTRY_ERROR_QUOTE_MISSING` | 輸送費の見積りがありません。 | 立地の比較<br>`crates/chemifacta-godot/src/economy_session/acid.rs:586`<br>`crates/chemifacta-godot/src/industry_session.rs:1344` | 操作・読込が受け付けられないときのエラー表示（`compare_lead_chamber_sites_in`） | なし |
| `RUST_INDUSTRY_ERROR_LINK_MISSING` | 輸送の経路がありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1365` | 操作・読込が受け付けられないときのエラー表示（`route_points`） | なし |
| `RUST_INDUSTRY_ERROR_LINK_DIRECTION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1369` | 操作・読込が受け付けられないときのエラー表示（`route_points`） | なし |
| `RUST_INDUSTRY_ERROR_SOURCE_MISSING` | 輸送の出発地がありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:812`<br>`crates/chemifacta-godot/src/industry_session.rs:1388` | 操作・読込が受け付けられないときのエラー表示（`routed_over`） | なし |
| `RUST_INDUSTRY_COMPARISON_UNAVAILABLE` | 調べたの供給元につながる輸送経路が足りず、回収前後の最安案を比べられません。調べていない供給元は使いません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1476` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_COMPARISON_RECOVERY` | アンモニアの回収率（あなたの記録からの推定）：研究前 {} ／ 研究後 {}。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1426`<br>`crates/chemifacta-godot/src/industry_session.rs:2956`<br>`crates/chemifacta-godot/src/industry_session.rs:3607` | 比較結果の説明文（`recovery_sentence`） | `{}`, `{}` ← `before`, `after` |
| `RUST_INDUSTRY_SOLVAY_UNESTIMATED` | アンモニア法の費用は、この条件の回収率を測るまで見積もれません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1436`<br>`crates/chemifacta-godot/src/industry_session.rs:2876`<br>`crates/chemifacta-godot/src/industry_session.rs:3529`<br>`crates/chemifacta-godot/src/industry_session.rs:3919` | Rust から返る表示文（`unestimated_sentences`） | なし |
| `RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED` | アンモニア法の費用は、この構成の石灰石の量を測るまで見積もれません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1437`<br>`crates/chemifacta-godot/src/industry_session.rs:2877`<br>`crates/chemifacta-godot/src/industry_session.rs:3921` | Rust から返る表示文（`unestimated_sentences`） | なし |
| `RUST_INDUSTRY_SOLVAY_BRINE_UNESTIMATED` | アンモニア法の費用は、原料の鹹水を分析するまで見積もれません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1438`<br>`crates/chemifacta-godot/src/industry_session.rs:4201` | Rust から返る表示文（`unestimated_sentences`） | なし |
| `RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE` | {:.2}%（±{:.2}%） | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1405`<br>`crates/chemifacta-godot/src/industry_session.rs:2993`<br>`crates/chemifacta-godot/src/industry_session.rs:3686`<br>`crates/chemifacta-godot/src/industry_session.rs:3799` | Rust から返る表示文（`recorded_recovery_text`） | `{:.2}`, `{:.2}` ← `format!("{:.2}", fraction * 100.0)`, `crate::translation::uncertainty_number(uncertainty * 100.0)` |
| `RUST_INDUSTRY_RECOVERY_UNMEASURED` | まだ測っていません | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1422`<br>`crates/chemifacta-godot/src/industry_session.rs:2960`<br>`crates/chemifacta-godot/src/industry_session.rs:3601` | Rust から返る表示文（`recovery_sentence`） | なし |
| `RUST_INDUSTRY_COMPARISON_SUMMARY` | 最安案は {}・{}（候補 {}）→ {}・{}（候補 {}）。費用 {} → {} 銀/t。燃料 {:.3} → {:.3} GJ/t。補給アンモニアの購入費 {} → {} 銀/t。{} | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1510`<br>`crates/chemifacta-godot/src/industry_session.rs:2869` | 比較結果の説明文（`explain_all`） | `{}`, `{}`, `{}`, `{}`, `{}`, `{}`, `{}`, `{}`, `{:.3}`, `{:.3}`, `{}`, `{}`, `{}` ← `route_label(a.route).to_string()`, `acid_label(a.acid_supply).to_string()`, `format!("{}", a.site.0)`, `route_label(b.route).to_string()`, `acid_label(b.acid_supply).to_string()`, `format!("{}", b.site.0)`, `grouped_money(format!("{:.0}", a.total_cost_per_t)).to_string()`, `grouped_money(format!("{:.0}", b.total_cost_per_t)).to_string()`, `format!("{:.3}", a.fuel_energy_gj_per_t)`, `format!("{:.3}", b.fuel_energy_gj_per_t)`, `grouped_money(format!("{:.0}", a.costs["makeup:ammonia"])).to_string()`, `grouped_money(format!("{:.0}", b.costs["makeup:ammonia"])).to_string()`, `(if a.site == b.site { crate::translation::source("RUST_INDUSTRY_COMPARISON_NO_RELOCATION") } else { crate::translation::source("RUST_INDUSTRY_COMPARISON_RELOCATION") }) .to_string()` |
| `RUST_INDUSTRY_COMPARISON_NO_RELOCATION` | この条件では、最安の候補地は変わりません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1539` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_COMPARISON_RELOCATION` | この条件では、最安の候補地が変わります。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1541` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_FLOW_NONE` | 搬入なし（0 kg/t、輸送費 0 銀/t） | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1558` | 比較結果の説明文（物質ごとの行）（`explain_all`） | なし |
| `RUST_INDUSTRY_FLOW_SUMMARY` | {:.3} kg/t・実際の経路 {:.3} km・輸送費 {} 銀/t | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1561`<br>`crates/chemifacta-godot/src/industry_session.rs:2811` | 比較結果の説明文（物質ごとの行）（`explain_all`） | `{:.3}`, `{:.3}`, `{}` ← `format!("{:.3}", t.demand.mass_kg_per_t)`, `format!("{:.3}", t.distance_km)`, `grouped_money(format!("{:.0}", t.cost_per_t)).to_string()` |
| `RUST_INDUSTRY_FREIGHT_TOTAL` | <br>輸送費の合計は {} → {} 銀/t。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1599` | 比較結果の説明文（輸送費）（`explain_all`） | `{}`, `{}` ← `grouped_money(format!("{freight_before:.0}")).to_string()`, `grouped_money(format!("{freight_after:.0}")).to_string()` |
| `RUST_INDUSTRY_FREIGHT_TRADEOFF` | 代わりに、{}の輸送費は増えます。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1613` | 比較結果の説明文（輸送費）（`explain_all`） | `{}` ← `increased .join(crate::translation::source("RUST_INDUSTRY_LIST_SEPARATOR")) .to_string()` |
| `RUST_INDUSTRY_COMPARISON_BASIS` | 原料・湿った廃棄物・製品の量と、実際の経路、購入・処分の単価から合算しています。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1622` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_ACID_PURCHASED` | 購入硫酸 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1662`<br>`crates/chemifacta-godot/src/industry_session.rs:1706` | 硫酸の供給方法の名前（`acid_label`） | なし |
| `RUST_INDUSTRY_ACID_ONSITE` | 現地製酸 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1663` | 硫酸の供給方法の名前（`acid_label`） | なし |
| `RUST_INDUSTRY_ACID_NONE` | 硫酸不要 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1664` | 硫酸の供給方法の名前（`acid_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_DRY_SALT` | 乾燥食塩 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1698` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_WET_BRINE` | 鹹水（水を含む全量） | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1699`<br>`crates/chemifacta-godot/src/industry_session.rs:2813` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_LIMESTONE` | 石灰石 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1700`<br>`crates/chemifacta-godot/src/industry_session.rs:2814` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_REDUCING_CARBON` | 還元炭素 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1702` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_FUEL_CARBON` | 燃料炭素 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1704` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_WATER` | 別途供給水 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1705` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_SULFUR` | 硫黄 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1707`<br>`crates/chemifacta-godot/src/industry_session.rs:2815` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_AMMONIA_MAKEUP` | アンモニア補給 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1708` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_CO2_MAKEUP` | 二酸化炭素補給 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1709` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_PRODUCT` | 製品出荷 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1710` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_SOLID_WASTE` | 固体残渣 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1711` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_LIQUID_WASTE` | 水を含む廃液 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1712` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_RECOVERED_ACID` | 回収塩酸 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1714` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_ERROR_NOT_STARTED` | 先に立地の比較を始めてください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1775`<br>`crates/chemifacta-godot/src/industry_session.rs:1801`<br>`crates/chemifacta-godot/src/industry_session.rs:1834`<br>`crates/chemifacta-godot/src/industry_session.rs:1896`<br>`crates/chemifacta-godot/src/industry_session.rs:1915` | 操作・読込が受け付けられないときのエラー表示（`synchronize_world`） | なし |
| `RUST_INDUSTRY_ERROR_OPTION_NAME` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2032` | 操作・読込が受け付けられないときのエラー表示（`parse_options`） | なし |
| `RUST_INDUSTRY_ERROR_OPTION_NUMBER` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2050` | 操作・読込が受け付けられないときのエラー表示（`parse_options`） | なし |
| `RUST_INDUSTRY_ERROR_OPTION_TYPE` | 条件「{key}」の値が正しくありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2057` | 操作・読込が受け付けられないときのエラー表示（`parse_options`） | `{key}` ← `key.to_string()` |
| `RUST_INDUSTRY_FLOW_COMPARISON` | <br>{}：{} → {}。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1575` | 比較結果の説明文（物質ごとの行）（`explain_all`） | `{}`, `{}`, `{}` ← `material_label(material).to_string()`, `describe(a).to_string()`, `describe(b).to_string()` |
| `RUST_INDUSTRY_LIST_SEPARATOR` | ・ | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1617` | 列挙の区切り（`explain_all`） | なし |

## RUST_LAB

Rust アダプタ（`crates/chemifacta-godot`）の「実験台」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_LAB_ERROR_SCENARIO_MISSING` | 実験台がまだ用意されていません。 | 実験台<br>研究ノート<br>研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:384`<br>`crates/chemifacta-godot/src/lab_session.rs:587`<br>`crates/chemifacta-godot/src/notebook_session.rs:211`<br>`crates/chemifacta-godot/src/translation.rs:306`<br>`crates/chemifacta-godot/src/translation.rs:307`<br>`crates/chemifacta-godot/src/translation.rs:328` | 操作・読込が受け付けられないときのエラー表示（`lab`） | なし |
| `RUST_LAB_ERROR_ALREADY_DELIVERED` | この品はすでに納めたため、扱えません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>実験台<br>`crates/chemifacta-godot/src/economy_session.rs:2541`<br>`crates/chemifacta-godot/src/lab_session.rs:440` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_LAB_APPEARANCE_UNOBSERVED` | 未観察 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:181` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_TURBID` | 濁り・固体あり | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:187` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_SOLID` | 固体あり | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:192` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_NO_SOLID` | 目視できる固体なし | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:197` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_CHANGED` | 外観に変化 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:202` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_INDICATOR_PHENOLPHTHALEIN` | フェノールフタレイン | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:247` | 指示薬の名前（`player_state`） | なし |
| `RUST_LAB_INDICATOR_METHYL_ORANGE` | メチルオレンジ | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:248` | 指示薬の名前（`player_state`） | なし |
| `RUST_LAB_ERROR_SCENARIO_SEED` | 実験台を準備できませんでした。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:386` | 操作・読込が受け付けられないときのエラー表示（`load_scenario`） | なし |
| `RUST_LAB_ERROR_RECORD_LIMIT` | 操作の記録が上限に達しました。実験を保存して、新しい実験を始めてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:417` | 操作・読込が受け付けられないときのエラー表示（`execute_json`） | なし |
| `RUST_LAB_ERROR_OPERATION_LENGTH` | 操作の入力が長すぎます。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:424` | 操作・読込が受け付けられないときのエラー表示（`execute_json`） | なし |
| `RUST_LAB_ERROR_OPERATION_INPUT` | この操作は受け付けられません。量や対象の指定を見直してください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:432` | 操作・読込が受け付けられないときのエラー表示（`execute_json`） | なし |
| `RUST_LAB_ERROR_FILE_LIMIT` | 記録ファイルが大きすぎます。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:471` | 操作・読込が受け付けられないときのエラー表示（`replay_record_json`） | なし |
| `RUST_LAB_ERROR_RECORD_JSON` | 記録ファイルを読み取れません。現在の実験はそのままです。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:479` | 操作・読込が受け付けられないときのエラー表示（`replay_record_json`） | なし |
| `RUST_LAB_ERROR_PROCEDURE_LIMIT` | 手順の操作数が上限を超えています。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:545` | 操作・読込が受け付けられないときのエラー表示（`replay_template_operations`） | なし |
| `RUST_LAB_ERROR_CAPACITY` | 容器の容量を超えます。加える体積または質量を減らしてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:600` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_TEMPERATURE_RANGE` | 温度が、この実験台で扱える範囲（15〜35 ℃）を外れます。出力か時間を減らしてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:604` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_TARGET_MISSING` | 選択した容器・器具が見つかりません。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:608` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_OPERATION_CONDITIONS` | この操作はできません。量は在庫の範囲で、出力は器具の上限以内にしてください。懸濁液は先に撹拌し、移す先には別の容器を選んでください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:612` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_REPLAY` | 記録が、現在の実験台の設定や計算結果と一致しません。現在の実験はそのままです。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:616` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_MODEL` | この条件は、手持ちの化学データの範囲外のため計算できません。条件を変えてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:618` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_CONSERVATION` | 計算結果が保存則を満たさなかったため、操作を取り消しました。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:621` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_SAMPLE_BRINE_B` | 塩湖の鹹水 B | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:111` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_C` | 塩湖の鹹水 C | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:115` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_D` | 塩湖の鹹水 D | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:119` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_E` | 塩湖の鹹水 E | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:123` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_F` | 塩湖の鹹水 F | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:127` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_G` | 塩湖の鹹水 G | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:131` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_H` | 塩湖の鹹水 H | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:135` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_I` | 塩湖の鹹水 I | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:139` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_J` | 塩湖の鹹水 J | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:143` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_A` | 塩湖の鹹水 A | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:167` | 試料の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_BARIUM_CHLORIDE` | 塩化バリウム水溶液 ／ BaCl₂ | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:172`<br>`game/scripts/research_notebook.gd:1010`<br>`game/scripts/research_notebook.gd:1016`<br>`game/scripts/sulfuric_panel.gd:428` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SODIUM_CARBONATE` | 炭酸ナトリウム水溶液 ／ Na₂CO₃ | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:177`<br>`game/scripts/research_notebook.gd:1010` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SODIUM_HYDROXIDE_SOLUTION` | 水酸化ナトリウム水溶液 ／ NaOH | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:182`<br>`game/scripts/research_notebook.gd:1010` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SILVER_NITRATE` | 硝酸銀水溶液 ／ AgNO₃ | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:187`<br>`crates/chemifacta-godot/src/scenario.rs:279`<br>`game/scripts/research_notebook.gd:1010`<br>`game/scripts/research_notebook.gd:1010` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SATURATED_BRINE` | 飽和食塩水相当 ／ NaCl | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:192`<br>`game/scripts/research_notebook.gd:1010` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_WATER` | 純水 ／ H₂O | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:197`<br>`crates/chemifacta-godot/src/scenario.rs:303`<br>`game/scripts/research_notebook.gd:1010`<br>`game/scripts/research_notebook.gd:1014`<br>`game/scripts/sulfuric_panel.gd:429` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_BEAKER` | ビーカー | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:202` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_FILTRATE` | ろ液容器 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:207`<br>`game/scripts/research_notebook.gd:1012` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_WASTE` | 排液容器 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:212` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_TEST_A` | 試験容器 A | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:217`<br>`game/scripts/research_notebook.gd:1016` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_TEST_B` | 試験容器 B | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:222` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_TEST_C` | 試験容器 C | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:227` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_FILTER` | ろ紙 ／ 捕集物 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:232`<br>`crates/chemifacta-godot/src/scenario.rs:360`<br>`game/scripts/research_notebook.gd:1010`<br>`game/scripts/research_notebook.gd:1012` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_SPARE_FILTER` | 予備ろ紙 ／ 捕集物 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:237` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_INSTRUMENT_BALANCE` | 秤 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:254`<br>`crates/chemifacta-godot/src/scenario.rs:381` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SALT` | 食塩水 ／ NaCl | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:285`<br>`game/scripts/research_notebook.gd:1010` | 試薬の名前（`free_bench`） | なし |
| `RUST_LAB_REAGENT_ACID` | 塩酸 ／ HCl | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:291`<br>`game/scripts/research_notebook.gd:1010`<br>`game/scripts/research_notebook.gd:1017`<br>`game/scripts/sulfuric_panel.gd:429` | 試薬の名前（`free_bench`） | なし |
| `RUST_LAB_REAGENT_SODIUM_HYDROXIDE` | 水酸化ナトリウム ／ NaOH | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:297`<br>`game/scripts/research_notebook.gd:1010` | 試薬の名前（`free_bench`） | なし |
| `RUST_LAB_SAMPLE_UNKNOWN_A` | 試料 A | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:309` | 試料の名前（`free_bench`） | なし |
| `RUST_LAB_SAMPLE_UNKNOWN_B` | 試料 B | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:315` | 試料の名前（`free_bench`） | なし |
| `RUST_LAB_VESSEL_BEAKER_ONE` | ビーカー 1 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:348` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_VESSEL_BEAKER_TWO` | ビーカー 2 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:352` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_VESSEL_BEAKER_THREE` | ビーカー 3 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:356` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_INSTRUMENT_THERMOMETER` | 温度計 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:388` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_INSTRUMENT_PH` | pH 計 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:395` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_INSTRUMENT_VOLUME` | 体積計 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:402`<br>`game/scripts/research_notebook.gd:1036` | Rust から返る表示文（`free_bench`） | なし |

## RUST_NOTEBOOK

Rust アダプタ（`crates/chemifacta-godot`）の「研究ノート」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_NOTEBOOK_ERROR_SAVE_FORMAT` | この保存データは、このバージョンでは開けません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:66` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_NOTEBOOK_ERROR_PROCESS_RECORD` | 工程を記録できません。先に「計算」で工程を計算し、記録の内容も見直してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:188` | 操作・読込が受け付けられないときのエラー表示（`insert_process_record`） | なし |
| `RUST_NOTEBOOK_ERROR_READ` | 研究ノートを読み取れません。保存データに問題があります。直前の保存から再開してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:422` | 操作・読込が受け付けられないときのエラー表示（`restore_json`） | なし |
| `RUST_NOTEBOOK_ERROR_PROCEDURE_MISSING` | 指定した手順が見つかりません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:445` | 操作・読込が受け付けられないときのエラー表示（`template_execution`） | なし |
| `RUST_NOTEBOOK_ERROR_ID` | 番号は 0 以上の整数で指定してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:501` | 操作・読込が受け付けられないときのエラー表示（`identifier`） | なし |
| `RUST_NOTEBOOK_ERROR_INPUT` | 入力した値を受け取れませんでした。数値と単位を見直してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:516` | 操作・読込が受け付けられないときのエラー表示（`input`） | なし |
| `RUST_NOTEBOOK_ERROR_LIMIT` | 研究ノートの入力または保存データが大きすぎます。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:522` | 操作・読込が受け付けられないときのエラー表示（`limit`） | なし |
| `RUST_NOTEBOOK_ERROR_ASSOCIATION` | 関連する記録・試料・手順が見つかりません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:528` | 操作・読込が受け付けられないときのエラー表示（`association`） | なし |
| `RUST_NOTEBOOK_ERROR_CONVERSION` | 研究ノートを保存データに変換できません。数値かデータの大きさに問題があります。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:534` | 操作・読込が受け付けられないときのエラー表示（`serialization`） | なし |
| `RUST_NOTEBOOK_ERROR_DATA` | 記録の条件か数値に問題があります。入力を見直してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:547` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_ITEM_MISSING` | 指定した記録・手順・主張・証拠が見つかりません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:551` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_DUPLICATE_ID` | 同じ番号の項目がすでにあります。別の番号にしてください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:555` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_UNITS` | 比較する条件または測定の単位が揃っていません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:559` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_MEASUREMENT_MISSING` | 指定した条件に一致する測定値がありません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:563` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_INTEGER_RANGE` | 番号または数値が大きすぎて扱えません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:664` | 操作・読込が受け付けられないときのエラー表示（`check_integers`） | なし |
| `RUST_NOTEBOOK_STAGE_UNOBSERVED` | 未観測 | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:942`<br>`crates/chemifacta-godot/src/recovery_session.rs:752`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:831` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_OBSERVED` | 観測済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:943`<br>`crates/chemifacta-godot/src/recovery_session.rs:753`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:832` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_CANDIDATE` | 候補 | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:944`<br>`crates/chemifacta-godot/src/recovery_session.rs:754`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:833` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_VERIFIED` | 検証済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:945`<br>`crates/chemifacta-godot/src/recovery_session.rs:755`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:834` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_REPRODUCIBLE` | 再現性確認済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:947`<br>`crates/chemifacta-godot/src/recovery_session.rs:757`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:836` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_INDUSTRIAL` | 工業的に確立済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:950`<br>`crates/chemifacta-godot/src/recovery_session.rs:760`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:839` | 知識の確からしさの段階名（`stage_name`） | なし |

## RUST_PLANET

Rust アダプタ（`crates/chemifacta-godot`）の「惑星」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_PLANET_ROUTE_ROAD` | 街道 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:60` | 地域間の輸送手段の名前（`route_label`） | なし |
| `RUST_PLANET_ROUTE_SEA` | 海路 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:3619`<br>`crates/chemifacta-godot/src/planet_view.rs:61` | 地域間の輸送手段の名前（`planet_refusals_use_the_design_wording`） | なし |
| `RUST_PLANET_CARGO_OTHER` | その他の品目 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:53` | 品目の名前（`cargo_label`） | なし |
| `RUST_PLANET_REASON_NO_CONTAINER` | 合う容器がありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:68` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_REASON_CORROSIVE` | 腐食に耐える容器がありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:70` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_REASON_TEMPERATURE` | 容器が耐えられる温度ではありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:72` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_REASON_PRESSURE` | 容器が耐えられる圧力ではありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:74` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_ERROR_FUNDS` | 資金が足りません（必要 {} 銀）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/transport.rs:49`<br>`crates/chemifacta-godot/src/economy_session.rs:3629`<br>`crates/chemifacta-godot/src/planet_view.rs:124` | 操作・読込が受け付けられないときのエラー表示（`line_refusal`） | `{}` ← `grouped_money(required)` |
| `RUST_PLANET_ERROR_NO_ROUTE` | この二つの地域の間に {} はありません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:3616`<br>`crates/chemifacta-godot/src/planet_view.rs:128` | 操作・読込が受け付けられないときのエラー表示（`planet_refusals_use_the_design_wording`） | `{}` ← `crate::translation::source("RUST_PLANET_ROUTE_SEA").into()` |
| `RUST_PLANET_ERROR_CARGO` | {} は {} では運べません（{}）。 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:136` | 操作・読込が受け付けられないときのエラー表示（`refusal`） | `{}`, `{}`, `{}` ← `cargo_label(&amp;cargo).to_string()`, `route_label(kind).to_string()`, `reason_label(reason).to_string()` |
| `RUST_PLANET_ERROR_CAPACITY` | この経路で今日送れる量を超えています。量を減らすか、翌日に送ってください。 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:143` | 操作・読込が受け付けられないときのエラー表示（`refusal`） | なし |
| `RUST_PLANET_ERROR_UNSUPPORTED` | この地域には、まだ拠点を置けません。 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:145` | 操作・読込が受け付けられないときのエラー表示（`refusal`） | なし |
| `RUST_PLANET_ERROR_AMOUNT` | 送れる量は、倉庫の在庫までです。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:1948`<br>`crates/chemifacta-godot/src/planet_view.rs:100` | 操作・読込が受け付けられないときのエラー表示（`new`） | なし |

## RUST_PREHEATER

Rust アダプタ（`crates/chemifacta-godot`）の「RUST_PREHEATER」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_PREHEATER_CONDITIONS_PILOT` | パイロットの記録（母液）：第 {} 日 | `crates/chemifacta-godot/src/preheater_session.rs:235`<br>`crates/chemifacta-godot/src/preheater_session.rs:1231` | 条件の選択肢（`operating_choices`） | `{}` ← `run.day.to_string()` |

## RUST_PROCESS

Rust アダプタ（`crates/chemifacta-godot`）の「工程計算」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_PROCESS_ERROR_LAYOUT_CHANGED` | 配置を変えたので、「計算」を押して運転の状態を更新してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>施設（工程計算）<br>`crates/chemifacta-godot/src/economy_session.rs:2538`<br>`crates/chemifacta-godot/src/process_session.rs:154` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_PROCESS_ERROR_HANDLE_MISSING` | 計算の実行状態を取得できませんでした。もう一度「計算」を押してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:51`<br>`crates/chemifacta-godot/src/process_session.rs:287` | 操作・読込が受け付けられないときのエラー表示（`join`） | なし |
| `RUST_PROCESS_ERROR_WORKER_PANIC` | 計算が途中で止まりました。結果は使われません。もう一度「計算」を押してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:55`<br>`crates/chemifacta-godot/src/process_session.rs:1104` | 操作・読込が受け付けられないときのエラー表示（`join`） | なし |
| `RUST_PROCESS_ERROR_BUSY` | 工程を計算中です。終わるまでお待ちください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:186`<br>`crates/chemifacta-godot/src/process_session.rs:211` | 操作・読込が受け付けられないときのエラー表示（`solve_layout`） | なし |
| `RUST_PROCESS_ERROR_INTEGER_RANGE` | 記録の番号または数値が大きすぎて扱えません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:248` | 操作・読込が受け付けられないときのエラー表示（`notebook_record_json`） | なし |
| `RUST_PROCESS_ERROR_JSON_LIMIT` | 工程のデータが大きすぎます（上限 1 MiB）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:262`<br>`crates/chemifacta-godot/src/process_session.rs:332` | 操作・読込が受け付けられないときのエラー表示（`spawn_solve`） | なし |
| `RUST_PROCESS_ERROR_THREAD_START` | 計算を始められませんでした（{e}）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:273` | 操作・読込が受け付けられないときのエラー表示（`spawn_solve`） | `{e}` ← `format!("{e}")` |
| `RUST_PROCESS_ERROR_WORKER_MISSING` | 計算中の工程がありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:281` | 操作・読込が受け付けられないときのエラー表示（`poll_worker`） | なし |
| `RUST_PROCESS_ERROR_NOT_SOLVED` | 工程がまだ計算できていません。先に「計算」を押してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:300` | 操作・読込が受け付けられないときのエラー表示（`notebook_record`） | なし |
| `RUST_PROCESS_ERROR_JSON_FORMAT` | 工程のデータを読み取れません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:336`<br>`crates/chemifacta-godot/src/process_session.rs:1166` | 操作・読込が受け付けられないときのエラー表示（`parse_json`） | なし |
| `RUST_PROCESS_ERROR_SCHEMA` | この配置データは、このバージョンでは扱えません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:381` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_EQUIPMENT_COUNT` | 設備は 1〜256 台、配管は 1024 本以下にしてください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:385` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_DISPLAY_MODE` | この表示には対応していません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:392` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_SCALE` | 規模は「研究室」「パイロット」「工場」のいずれかで指定してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:399` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_FRESH_WATER` | 取水量（kg/h）は 0 より大きい数にしてください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:411` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_EQUIPMENT_ID` | 設備の名前が空、重複、長すぎる、または使えない名前です。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:418` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_EQUIPMENT_TYPE` | この種類の設備には対応していません（{}）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:423` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `unit.kind.to_string()` |
| `RUST_PROCESS_ERROR_EQUIPMENT_POSITION` | 設備の位置または向きが正しくありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:431` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_SETTINGS_ID` | 運転条件に、存在しない設備があります（{id}）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:439` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{id}` ← `id.to_string()` |
| `RUST_PROCESS_ERROR_FRACTION` | {id}：割合は 0〜1 の範囲で指定してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:454` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{id}` ← `id.to_string()` |
| `RUST_PROCESS_ERROR_FLOW` | {id}：流量は 0 以上にしてください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:466` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{id}` ← `id.to_string()` |
| `RUST_PROCESS_ERROR_AREA` | {id}：面積は 0 より大きくしてください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:475` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{id}` ← `id.to_string()` |
| `RUST_PROCESS_ERROR_PIPE_ID` | 配管の名前が空、重複、長すぎる、または使えない名前です。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:489` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_PIPE_SOURCE` | {}：この配管のつなぎ元の設備がありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:493` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `pipe.id.to_string()` |
| `RUST_PROCESS_ERROR_PIPE_TARGET` | {}：この配管のつなぎ先の設備がありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:499` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `pipe.id.to_string()` |
| `RUST_PROCESS_ERROR_HEAT_PIPE` | {}：熱を運ぶ仮の配管は、工程計算に使えません。熱は、各蒸発缶・乾燥機の燃料の条件で指定してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:506`<br>`crates/chemifacta-godot/src/process_session.rs:1281` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `pipe.id.to_string()` |
| `RUST_PROCESS_ERROR_OUTPUT_PORT` | {}：この出口には、物質の配管をつなげません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:513` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `pipe.id.to_string()` |
| `RUST_PROCESS_ERROR_INPUT_PORT` | {}：この入口には、物質の配管をつなげません（取水は外部から供給されます）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:521` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `pipe.id.to_string()` |
| `RUST_PROCESS_ERROR_MULTIPLE_INPUTS` | ひとつの入口に、複数の配管はつなげません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:532` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_FANOUT` | ひとつの出口から配管を二本に分けることはできません。循環させるときは、パージ分岐の「出口」からつないでください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:541`<br>`crates/chemifacta-godot/src/process_session.rs:1274` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_INTAKE_MISSING` | 外から原液を取り入れる取水設備が必要です。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:553` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_DISCONNECTED` | 原液の供給につながっていない設備があります。配管でつないでください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:568` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_FEED_PIPE` | {}：入口（in）に、原料の配管をつないでください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:617` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | `{}` ← `u.id.to_string()` |
| `RUST_PROCESS_ERROR_UNKNOWN_EQUIPMENT` | 対応していない種類の設備です。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:731` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_INVALID_EQUIPMENT` | この設備は使えません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:736` | 操作・読込が受け付けられないときのエラー表示（`assemble`） | なし |
| `RUST_PROCESS_ERROR_PIPE_RESULT` | 配管の計算結果がありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:840` | 操作・読込が受け付けられないときのエラー表示（`snapshot`） | なし |
| `RUST_PROCESS_ERROR_EQUIPMENT_RESULT` | 設備の計算結果がありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:859` | 操作・読込が受け付けられないときのエラー表示（`snapshot`） | なし |
| `RUST_PROCESS_ERROR_INPUT_STREAM` | 入口に流れ込む物質の計算結果がありません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:867` | 操作・読込が受け付けられないときのエラー表示（`snapshot`） | なし |
| `RUST_PROCESS_STATE_STEADY` | 定常計算（実測で未校正） | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:885` | 設備の状態（`snapshot`） | なし |
| `RUST_PROCESS_STATE_ZERO_FLOW` | 流量ゼロ（計算値） | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:885` | 設備の状態（`snapshot`） | なし |
| `RUST_PROCESS_ERROR_STREAM_ROLE` | 物質の流れの種類が分かりません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:921` | 操作・読込が受け付けられないときのエラー表示（`snapshot`） | なし |
| `RUST_PROCESS_WARNING_UNCONFIRMED` | 純度・回収率・売上はまだ確定していません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:972`<br>`game/scripts/facility.gd:599` | 計算結果に付く警告（`snapshot`） | なし |
| `RUST_PROCESS_ERROR_NUMBER_RANGE` | 集計した値が大きすぎて扱えません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:1005` | 操作・読込が受け付けられないときのエラー表示（`snapshot`） | なし |

## RUST_RECOVERY

Rust アダプタ（`crates/chemifacta-godot`）の「アンモニア回収」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_RECOVERY_ERROR_ABSORBER_WATER` | この吸収水の量には、工場の設計がまだ対応していません（対応しているのは、供給液の水量の 1 倍だけです）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2531`<br>`crates/chemifacta-godot/src/economy_session.rs:2636` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_RECOVERY_PREDICTION_ESTIMATE` | あなたの記録からの推定：回収率 {:.2}%（±{:.2}%） | アンモニア回収パネル・研究ノート・立地の比較<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1956`<br>`crates/chemifacta-godot/src/industry_session.rs:1978`<br>`crates/chemifacta-godot/src/preheater_session.rs:934`<br>`crates/chemifacta-godot/src/preheater_session.rs:1275`<br>`crates/chemifacta-godot/src/recovery_session.rs:743` | 回収率の推定・未測定の表示（`known_recovery_prediction`） | `{:.2}`, `{:.2}` ← `format!("{:.2}", fraction*100.0)`, `crate::translation::uncertainty_number(standard_uncertainty*100.0)` |
| `RUST_RECOVERY_PREDICTION_UNSUPPORTED` | この条件は、記録の範囲外です。推定できません。 | アンモニア回収パネル・研究ノート・立地の比較<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1986`<br>`crates/chemifacta-godot/src/preheater_session.rs:925`<br>`crates/chemifacta-godot/src/preheater_session.rs:1264`<br>`crates/chemifacta-godot/src/recovery_session.rs:733`<br>`crates/chemifacta-godot/src/recovery_session.rs:769`<br>`game/scripts/location_study.gd:386`<br>`game/scripts/recovery_panel.gd:317`<br>`game/scripts/sulfuric_panel.gd:445` | 回収率の推定・未測定の表示（`known_recovery_prediction`） | なし |
| `RUST_RECOVERY_PREDICTION_UNMEASURED` | この条件の回収率は、まだ測っていません。 | アンモニア回収パネル・研究ノート・立地の比較<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1987`<br>`crates/chemifacta-godot/src/preheater_session.rs:923`<br>`crates/chemifacta-godot/src/preheater_session.rs:1260`<br>`crates/chemifacta-godot/src/recovery_session.rs:730`<br>`game/scripts/recovery_panel.gd:304` | 回収率の推定・未測定の表示（`known_recovery_prediction`） | なし |
| `RUST_RECOVERY_OBSERVATION_GAS_STOPPED` | 気体が出なくなった | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:100` | Rust から返る表示文（`state`） | なし |
| `RUST_RECOVERY_LAB_ENDPOINT` | <br>pH {ph:.2}<br>終点までの滴下量 {volume:.2} mL（±0.01 mL） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:105` | 実験の測定結果（`state`） | `{ph:.2}`, `{volume:.2}` ← `format!("{ph:.2}")`, `format!("{volume:.2}")` |
| `RUST_RECOVERY_LAB_MEASURED` | <br>回収したアンモニア {:.6} mol ／ 仕込んだ塩化アンモニウム {:.3} mol ＝ 回収率 {:.2}% | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:114` | 実験の測定結果（`state`） | `{:.6}`, `{:.3}`, `{:.2}` ← `format!("{:.6}", measured.value * lab::INITIAL_AMMONIUM_MOL)`, `format!("{:.3}", lab::INITIAL_AMMONIUM_MOL)`, `format!("{:.2}", measured.value * 100.0)` |
| `RUST_RECOVERY_PILOT_SUMMARY` | 回収率 {:.2}%<br>アンモニアの損失 {ammonia_loss} kg/日<br>排ガスへの損失 {vent_loss} kg/日<br>回収に使う熱 {:.3} kW | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:132` | パイロット運転の結果（`state`） | `{:.2}`, `{ammonia_loss}`, `{vent_loss}`, `{:.3}` ← `format!("{:.2}", p.recovery_fraction * 100.0)`, `crate::translation::mass_number( (p.residual_ammonia_mol + p.vent_nh3_mol) * 0.01703052 * 86400.0 / seconds, )`, `crate::translation::mass_number( p.vent_nh3_mol * 0.01703052 * 86400.0 / seconds, )`, `format!("{:.3}", p.heat_required_j / seconds / 1000.0)` |
| `RUST_RECOVERY_TOWER_CONCENTRATIONS` | 入口の濃度 {:.6} mol/kg-water<br>出口の濃度 {:.6} mol/kg-water | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:172` | 試験塔の測定結果（`state`） | `{:.6}`, `{:.6}` ← `format!("{:.6}", inlet.value)`, `format!("{:.6}", outlet.value)` |
| `RUST_RECOVERY_TOWER_EFFICIENCY` | <br>段効率 {:.4}（±{:.4}） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:181` | 試験塔の測定結果（`state`） | `{:.4}`, `{:.4}` ← `format!("{:.4}", m.value)`, `format!("{:.4}", m.standard_uncertainty)` |
| `RUST_RECOVERY_TOWER_HETP` | <br>等価段の高さ {:.4} m（±{:.4}） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:190` | 試験塔の測定結果（`state`） | `{:.4}`, `{:.4}` ← `format!("{:.4}", m.value)`, `format!("{:.4}", m.standard_uncertainty)` |
| `RUST_RECOVERY_CONDITIONS_DEFAULT` | 既定の条件（記録なし） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:582`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:656` | 条件の選択肢（`operating_choices`） | なし |
| `RUST_RECOVERY_CONDITIONS_NOTEBOOK` | 研究ノートの検証済みの条件：{} | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:595`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:673` | 条件の選択肢（`operating_choices`） | `{}` ← `claim.statement.to_string()` |
| `RUST_RECOVERY_CONDITIONS_PILOT` | パイロットの記録：第 {} 日 | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:602`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:685` | 条件の選択肢（`operating_choices`） | `{}` ← `format!("{}", pilot.day)` |

## RUST_REGION

Rust アダプタ（`crates/chemifacta-godot`）の「RUST_REGION」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_REGION_ERROR_NO_BASE` | この地域には拠点がありません。惑星の画面で拠点を置いてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:46`<br>`crates/chemifacta-godot/src/economy_session.rs:2553`<br>`crates/chemifacta-godot/src/planet_view.rs:102` | 操作・読込が受け付けられないときのエラー表示（`region_world`） | なし |
| `RUST_REGION_ERROR_FACTORY_SITE` | 工場を建てるには、この地域に工場用地が必要です。惑星の画面で置いてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:196`<br>`crates/chemifacta-godot/src/economy_session.rs:2554`<br>`crates/chemifacta-godot/src/planet_view.rs:103` | 操作・読込が受け付けられないときのエラー表示（`factory_site`） | なし |

## RUST_REGIONAL

Rust アダプタ（`crates/chemifacta-godot`）の「地域の在庫・物流」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_REGIONAL_MATERIAL_SODA` | ソーダ灰 | 地域の在庫・地図（環境）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:47`<br>`crates/chemifacta-godot/src/regional_view.rs:120`<br>`crates/chemifacta-godot/src/regional_view.rs:291`<br>`crates/chemifacta-godot/src/regional_view.rs:481`<br>`crates/chemifacta-godot/src/regional_view.rs:507`<br>`crates/chemifacta-godot/src/regional_view.rs:508` | 物質の名前（`cargo_label`） | なし |
| `RUST_REGIONAL_MATERIAL_SALT` | 食塩 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:121`<br>`crates/chemifacta-godot/src/regional_view.rs:282`<br>`crates/chemifacta-godot/src/regional_view.rs:475`<br>`game/scripts/mine_panel.gd:20` | 物質の名前（`component_label`） | なし |
| `RUST_REGIONAL_MATERIAL_WATER` | 水 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:122`<br>`crates/chemifacta-godot/src/regional_view.rs:286`<br>`game/scripts/mine_panel.gd:21` | 物質の名前（`component_label`） | なし |
| `RUST_REGIONAL_MATERIAL_HYDROGEN_CHLORIDE` | 塩化水素 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:123` | 物質の名前（`component_label`） | なし |
| `RUST_REGIONAL_MATERIAL_BRINE` | 鹹水 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:283`<br>`game/scripts/mine_panel.gd:22` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_LIMESTONE` | 石灰石 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:284`<br>`game/scripts/mine_panel.gd:17` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_CARBON` | 炭 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:285`<br>`game/scripts/mine_panel.gd:17` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_ACID` | 硫酸 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:287`<br>`crates/chemifacta-godot/src/regional_view.rs:484`<br>`crates/chemifacta-godot/src/regional_view.rs:510`<br>`game/scripts/mine_panel.gd:19` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_SULFUR` | 硫黄 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:288`<br>`game/scripts/mine_panel.gd:18` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_AMMONIA` | アンモニア | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:289`<br>`game/scripts/mine_panel.gd:20` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_CO2` | 二酸化炭素 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:290`<br>`game/scripts/mine_panel.gd:21` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_RESIDUE` | 残渣 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:292` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_WASTE` | 廃液 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:293` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_RECOVERED_ACID` | 回収した塩酸 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:3639`<br>`crates/chemifacta-godot/src/planet_view.rs:49`<br>`crates/chemifacta-godot/src/regional_view.rs:294` | 物質の名前（`planet_refusals_use_the_design_wording`） | なし |
| `RUST_REGIONAL_MATERIAL_PYRITE` | 黄鉄鉱（FeS₂） | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1717`<br>`crates/chemifacta-godot/src/regional_view.rs:296`<br>`game/scripts/regional_inventory.gd:61` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_NITRE` | 硝石（ソーダ硝石、NaNO₃） | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1718`<br>`crates/chemifacta-godot/src/regional_view.rs:297` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_SOURCE_LOCATION` | {}：東 {:.2} km・南 {:.2} km | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:144` | 出典・調達元の表示（`quote_sources`） | `{}`, `{:.2}`, `{:.2}` ← `material.to_string()`, `format!("{:.2}", position.x_m as f64/1000.0)`, `format!("{:.2}", position.z_m as f64/1000.0)` |
| `RUST_REGIONAL_ERROR_NO_WATER_INTAKE` | この場所の近くには、工場が使う水を取れる水源がありません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2645` | 操作・読込が受け付けられないときのエラー表示（`regional_error`） | なし |
| `RUST_REGIONAL_ERROR_SITE_TOO_LOW` | この地点は水面に近すぎます。水面より 1 m 以上高い場所に建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2509`<br>`crates/chemifacta-godot/src/economy_session.rs:2555`<br>`crates/chemifacta-godot/src/economy_session.rs:2648`<br>`crates/chemifacta-godot/src/planet_view.rs:104` | 操作・読込が受け付けられないときのエラー表示（`coded_failure`） | なし |

## RUST_SULFURIC

Rust アダプタ（`crates/chemifacta-godot`）の「RUST_SULFURIC」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_SULFURIC_ERROR_NO_ACID` | この条件では硫酸ができません。硝石と水蒸気の量を確かめてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/acid.rs:243`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:245`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:354`<br>`crates/chemifacta-godot/src/economy_session.rs:2517`<br>`crates/chemifacta-godot/src/economy_session.rs:2557` | 操作・読込が受け付けられないときのエラー表示（`conditions_without_acid_and_the_merchant_price`） | なし |

## RUST_WORLD

Rust アダプタ（`crates/chemifacta-godot`）の「地域・調査」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_WORLD_ERROR_SURVEY_POSITION` | ここは調査できません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2530`<br>`crates/chemifacta-godot/src/world_session.rs:289`<br>`crates/chemifacta-godot/src/world_session.rs:292`<br>`crates/chemifacta-godot/src/world_session.rs:297` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_WORLD_ERROR_LAKE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:501`<br>`crates/chemifacta-godot/src/industry_session.rs:515`<br>`crates/chemifacta-godot/src/industry_session.rs:834`<br>`crates/chemifacta-godot/src/world_session.rs:606` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_WORLD_ERROR_CITY_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:530` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_WORLD_ERROR_SURVEY_OUTSIDE` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:602` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_WORLD_ERROR_MAP_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:827` | 操作・読込が受け付けられないときのエラー表示（`map_view`） | なし |
| `RUST_WORLD_ERROR_ELEVATION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:829` | 操作・読込が受け付けられないときのエラー表示（`map_view`） | なし |
| `RUST_WORLD_ERROR_LAKE_MISSING` | この地域には塩湖がありません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:194` | 操作・読込が受け付けられないときのエラー表示（`generate`） | なし |
| `RUST_WORLD_ERROR_LAKE_SHORE_MISSING` | 塩湖の岸に、施設を置ける場所がありません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:211` | 操作・読込が受け付けられないときのエラー表示（`generate`） | なし |
| `RUST_WORLD_ERROR_SURVEY_LIMIT` | 保存できる調査は 1024 件までです。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:281` | 操作・読込が受け付けられないときのエラー表示（`request_survey_with`） | なし |
| `RUST_WORLD_ERROR_PENDING_LIMIT` | 同時に進められる調査は 16 件までです。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:285` | 操作・読込が受け付けられないときのエラー表示（`request_survey_with`） | なし |
| `RUST_WORLD_ERROR_SURVEY_DAY_RANGE` | 調査の日付が、扱える範囲を超えます。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:302`<br>`crates/chemifacta-godot/src/world_session.rs:307`<br>`crates/chemifacta-godot/src/world_session.rs:311` | 操作・読込が受け付けられないときのエラー表示（`request_survey_with`） | なし |
| `RUST_WORLD_ERROR_DAY_INPUT` | 日数は 0〜3650 日の整数で指定してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:345` | 操作・読込が受け付けられないときのエラー表示（`advance_days`） | なし |
| `RUST_WORLD_ERROR_DAY_RANGE` | 日付が、扱える範囲を超えます。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:350` | 操作・読込が受け付けられないときのエラー表示（`advance_days`） | なし |
| `RUST_WORLD_ERROR_SAVE_LIMIT` | 地域の保存データは 32 MiB までです。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:384`<br>`crates/chemifacta-godot/src/world_session.rs:392` | 操作・読込が受け付けられないときのエラー表示（`save_json`） | なし |
| `RUST_WORLD_ERROR_SAVE_VERSION` | この保存データは、このバージョンでは開けません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:397` | 操作・読込が受け付けられないときのエラー表示（`load_json`） | なし |
| `RUST_WORLD_ERROR_REPORT_LIMIT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:429` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_PENDING_SAVE_LIMIT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:433` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_ID` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:449` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_DAY` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:453` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SURVEY_STATUS` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:461` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:465` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_DAY_MISMATCH` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:470` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_SOURCE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:478` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:484` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_QUANTITY` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:488` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_COMPOSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:495` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_SOURCE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:504` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:508` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_QUANTITY` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:512` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_COMPOSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:524` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_WATER_LIMIT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:529`<br>`crates/chemifacta-godot/src/world_session.rs:552` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_CONTENT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:539`<br>`crates/chemifacta-godot/src/world_session.rs:549`<br>`crates/chemifacta-godot/src/world_session.rs:558` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_REPORT_SAMPLE_MISMATCH` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:567` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_PREMATURE_REPORT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:573` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_REPORT_SAMPLE_MISSING` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:579` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_LEDGER` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:592` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_RIVER_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:626` | 操作・読込が受け付けられないときのエラー表示（`view`） | なし |
| `RUST_WORLD_ERROR_RIVER_ELEVATION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:629` | 操作・読込が受け付けられないときのエラー表示（`view`） | なし |
| `RUST_WORLD_GEOLOGY_SOURCE` | 最初の踏査で公開されている地表の地質図です。地下の鉱床の場所・量・深さ・品位は示していません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:709`<br>`crates/chemifacta-godot/src/world_session.rs:1304` | 地質の名前・出典（`view`） | なし |
| `RUST_WORLD_NOTE_PROVISIONAL_MODEL` | 地理・地質・都市の需要は、この世界のために作った設定です。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:715` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_PUBLIC_GEOLOGY` | 地表の地質は、最初の踏査で公開された地図に基づきます。地質だけでは、鉱床があるとは言えません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:716` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_SAMPLE_CUSTODY` | 調査を依頼した時点で、鉱石 1000 g、または溶媒の水に換算して 10 L の鹹水を実際の在庫から出し、試料として保管します。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:717` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_POINT_ANALYSIS` | 分析したのは試料を採った地点だけです（半径 0 m）。周囲の資源の量や深さは分かりません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:718` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_RESOLUTION` | 鉱石の成分は質量分率で 1000 ppm 刻み、鹹水の塩類の総量は溶媒の水 1 L あたり 100 mg 刻みで測ります。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:719` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_UNCERTAINTY` | 示している不確かさは、測定の刻み幅によるものだけです。地質のむら、校正の誤差、試料の偏りは含めていません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:720` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_SALT_CONVENTION` | 塩類の値は、保持している塩類の総量を溶媒の水で割ったものです。すべてが溶けているとは限りません。溶解平衡と析出は計算していません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:721` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_LIMITS` | 上限：同時に進める調査 16 件、保管する試料・調査記録 1024 件、一度に進める日数 3650 日、保存・読込のデータ 32 MiB。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:722` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_COMPONENT_MASS` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:734` | 操作・読込が受け付けられないときのエラー表示（`tally`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_MASS_RANGE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:744` | 操作・読込が受け付けられないときのエラー表示（`tally`） | なし |
| `RUST_WORLD_MINERAL_LIMESTONE` | 石灰岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:807` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_COAL` | 石炭 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:810` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_SULFUR` | 自然硫黄 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:813` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_HEMATITE` | 赤鉄鉱（Fe₂O₃） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:816` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_PYRITE` | 黄鉄鉱（FeS₂） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:819` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_PUMICE` | 軽石 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:822` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_CLAY` | 粘土（カオリナイト） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:825` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_RIVER_SAND` | 川砂（石英） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:828` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_NITRATINE` | ソーダ硝石（NaNO₃） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:831` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_BORAX` | ホウ砂（Na₂B₄O₇·10H₂O） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:834` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_ATACAMITE` | アタカマ石（Cu₂Cl(OH)₃） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:837` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_SURVEY_ORE_SUMMARY` | {name}の鉱石を見つけました。主成分 {} {:.2}%（±{:.2}%）。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:841` | 調査報告の要約（`survey_summary`） | `{name}`, `{}`, `{:.2}`, `{:.2}` ← `name.to_string()`, `component.formula().to_string()`, `format!("{:.2}", m.estimate.value as f64 / 10_000.0)`, `format!("{:.2}", m.estimate.absolute_uncertainty as f64 / 10_000.0)` |
| `RUST_WORLD_GEOLOGY_EVAPORITE` | 蒸発岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:858` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_ALLUVIUM` | 沖積層 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:859` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_CARBONATE` | 炭酸塩岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:861` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_COAL_SEDIMENTS` | 夾炭堆積層 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:864` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_SANDSTONE` | 砂岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:866` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_VOLCANIC` | 火山岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:867` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_SURVEY_GROUND_SUMMARY` | 地表は{name}です。主な成分：{components}。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:887`<br>`crates/chemifacta-godot/src/world_session.rs:1478`<br>`crates/chemifacta-godot/src/world_session.rs:1479` | 調査報告の要約（`survey_summary`） | `{name}`, `{components}` ← `name.to_string()`, `components.to_string()` |
| `RUST_WORLD_SURVEY_WATER_SUMMARY` | 水の試料：塩分 {} mg/L（±{} mg/L）。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:899`<br>`crates/chemifacta-godot/src/world_session.rs:1392` | 調査報告の要約（`survey_summary`） | `{}`, `{}` ← `format!("{}", m.estimate.value)`, `format!("{}", m.estimate.absolute_uncertainty)` |
| `RUST_WORLD_ERROR_INTEGER_RANGE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:975` | 操作・読込が受け付けられないときのエラー表示（`check_godot_numbers`） | なし |
| `RUST_WORLD_ERROR_NOT_STARTED` | 地域がまだ用意されていません。保存データを読み込むか、はじめから始めてください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:1095` | 操作・読込が受け付けられないときのエラー表示（`no_region`） | なし |

## 直書き検査の例外

画面の固定文言の例外はありません。以下は保存データの原文、表示しない識別子・照合用の値、開発ログ、テスト用の入力・検出用トークンです。完全一致の許可リスト `docs/text/inline-exceptions.json` に理由付きで記録し、`python3 tools/check-ui-text.py` が追加の直書きと古くなった例外を検出します。

| ファイル | 文字列 | 理由 |
|---|---|---|
| `crates/chemifacta-godot/src/challenge_session.rs` | 依頼主成分分析 | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `crates/chemifacta-godot/src/challenge_session.rs` | 再結晶条件の仮説 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `crates/chemifacta-godot/src/economy_session.rs` | 硫酸塩法 | 製法指定の受け付け：内部名（leblanc / solvay、sulfate / ammonia）に加え、上流の保存原文 chemifacta_economy::saved::method() の値・旧データの値を別名として照合する（表示ではない）。 |
| `crates/chemifacta-godot/src/economy_session.rs` | アンモニア法 | 製法指定の受け付け：内部名（leblanc / solvay、sulfate / ammonia）に加え、上流の保存原文 chemifacta_economy::saved::method() の値・旧データの値を別名として照合する（表示ではない）。 |
| `crates/chemifacta-godot/src/lab_session.rs` | 検証 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `crates/chemifacta-godot/src/lab_session.rs` | 分別 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `crates/chemifacta-godot/src/translation.rs` | アンモニアの回収 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 滴定する | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 小型の試験塔 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 建設 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 輸送 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | M9 工程定常計算。実測・校正済み分析ではありません。純度はM6規約の計算推定値です。<br> | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 資金が足りません（必要  | translation.rs の単体テスト：埋め込んだ CSV の読み取り結果を原文で照合する期待値。 |
| `crates/chemifacta-godot/src/translation.rs` |  銀 ／ 現在  | translation.rs の単体テスト：埋め込んだ CSV の読み取り結果を原文で照合する期待値。 |
| `crates/chemifacta-godot/src/translation.rs` |  銀）。 | translation.rs の単体テスト：埋め込んだ CSV の読み取り結果を原文で照合する期待値。 |
| `game/scripts/location_capture.gd` | 暫定・ゲーム上の簡略化。明示的な調査済み比較シナリオ。 | キャプチャ用ツールが書き出す検証資料（JSON）の注記。画面には出ない。 |
| `game/scripts/process_test.gd` | 計算 | 保存された原文（SavedText.PROCESS_NOTES）を確かめるテスト。 |
| `game/scripts/recovery_panel.gd` | 倍率 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/recovery_panel.gd` | 温度 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/recovery_panel.gd` | 段数 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/recovery_panel.gd` | 量 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/recovery_panel.gd` | 分 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/recovery_panel.gd` | 値 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/recovery_panel.gd` | {不確かさ} | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sandbox_bar.gd` | Sandbox data diagnostic: サンドボックスに接続できません。 | 開発者向けの診断ログ（push_warning）。画面には出ない。 |
| `game/scripts/saved_text.gd` | 依頼主の品質検査 # | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩商組合の品質検査 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 依頼主から受け取った測定値と品質所見。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩の精製 / 提出工程 # | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 提出工程の再現記録 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 依頼主の検査に合格した工程。任意の方法の正解を保証するものではありません。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩の精製 / 工程 v | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩精製 /  | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` |  運転比較 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 工程定常計算（近似・未校正） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | プレイヤーが表示した工程計算結果。実測ではない。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | M9 工程定常計算。実測・校正済み分析ではありません。純度はM6規約の計算推定値です。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニアの回収 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 滴定する | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 小型の試験塔 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 建設 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 輸送 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/tests/challenge_smoke_test.gd` | 依頼主成分分析 | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `game/tests/challenge_smoke_test.gd` | カルシウム | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `game/tests/challenge_smoke_test.gd` | マグネシウム | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `game/tests/challenge_smoke_test.gd` | カリウム | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `game/tests/challenge_smoke_test.gd` | 硫酸 | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `game/tests/challenge_smoke_test.gd` | 不溶・その他 | 非公開の分析内容が画面・保存データに漏れていないことを確かめる検出用の文字列（表示しない）。 |
| `game/tests/challenge_smoke_test.gd` | この条件の工程で提出物が基準を満たした | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 塩基の添加量と中性付近の変化を比較する | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 25 ℃恒温槽。体積は調製時の設定値。測定と指示薬の結果から考察する。 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 記録された指示薬の色と不確かさ付きpH測定に基づく解釈。科学的真偽の保証ではない。 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 分取-%d | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 未知試料 A | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 塩化物を含む可能性（未検証） | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 規定量の塩基添加で酸性から中性付近に変化する | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | BTB比色・参考pH測定 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 同じ調製条件で塩基10 mLを加えるとpHは7付近になる | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 別分取で10 mL添加時のpHは7.00 ± 0.05となる | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | pH定量測定 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 添加量に関係なく酸性のままである | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 塩基を増やしてもpHは変わらないという仮説 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 中性付近の測定 v1 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_fixture.gd` | 塩基の移送割合を増やす v2 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 未知試料 A | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 塩化物を含む可能性（未検証） | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 容量を超える試行 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 大きな不透明ID | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 事後予測 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | UI-分取-5 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | pH定量測定 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 画面から修正した仮説 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 過剰な塩基では中性の範囲を超えたため、主張の適用条件を再検討する | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 長い主張の全文を保持し、一覧の追加と仮説・証拠の入力が重ならずスクロールできることを確認する #%d | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | UIから測定手順を記録する | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 試料 F | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 測定手順 F v1 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 測定手順 F v2 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 派生した条件で再測定 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | UIから追加した主張 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 次の独立した実験でpH7付近を予測する | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | 保存後の変更 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/notebook_smoke_test.gd` | {"u64":18446744073709551615,"id":9007199254740993,"i64":-9223372036854775808,"f64":1.0000000000000002,"tiny":5e-324,"negative_zero":-0.0,"label":"研究ノート"} | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/r1_smoke_test.gd` | 消石灰を過剰に加えて加熱すると、アンモニアのほとんどを回収できる | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/r2_smoke_test.gd` | 泡鐘棚段は段効率 %.3f 程度 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/tests/text_catalog_test.gd` | 自由な目的 | テスト用の入力（プレイヤーの自由入力・試料名・主張・手順名の代わり）。翻訳対象外の自由文。 |
| `game/scripts/saved_text.gd` | 試験塔の入口と出口の濃度から性能を求めた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 吸収液を逆滴定して回収率を測った | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 事前の予測と、別の試料で測った値を比べた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 同じ条件で独立に行った再実験と比べた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 選んだ運転条件での回収率を、測る前に予測した | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 97質量%・提出量・検査精度・報酬はM6の暫定ゲーム設定。依頼主は乾燥物基準のNaCl推定純度・提出量・合否と商人としての品質所見を返す。品質所見の閾値はゲーム上の簡略化。食品としての安全性や規格適合を保証する基準ではない。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 調査 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 人件費 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 維持費 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 処分 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 小口 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 中口 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 大口 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 長期借入 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硫酸塩法 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニア法 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 食塩 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 鹹水 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 石灰石 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 炭 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 水 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硫酸 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 黄鉄鉱 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硝石 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硫黄 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニア | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 炭酸ガス | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ソーダ灰 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 残渣 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 廃液 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 回収した塩酸 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 交易都市の塩商組合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 地域{region}の塩商組合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 地域{region}のガラス工房組合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 地域{region}の石けん職人組合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 交易都市のガラス工房組合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 交易都市の石けん職人組合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 合格 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 不合格 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 提出量不足 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {component}純度不足 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 苦みがある | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 湿気を吸って固まりやすい | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 水に溶かすと濁る | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 依頼主検査 #{attempt}: 提出質量 {mass} kg（分解能 {mass_resolution} kg、標準不確かさ {mass_uncertainty} kg、最大誤差 ±{mass_error} kg）。{component}測定質量分率 {fraction}（乾燥物基準）（分解能 {fraction_resolution}、標準不確かさ {fraction_uncertainty}、最大誤差 ±{fraction_error}）。判定: {result}。不合格理由: {reasons}。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 商人の品質所見: {finding}。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 等価段の高さ {center} m（±{half}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 段効率 {center}（±{half}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {client}の塩 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {client}向けのソーダ灰 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {client}で使う塩が足りない。{quantity}を{deadline}日以内に納めてほしい。質は{quality}以上で頼む。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {client}でソーダ灰が不足している。{quantity}を{deadline}日以内に用意してほしい。純度は{quality}以上が必要だ。 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `crates/chemifacta-economy/src/saved.rs` | 価格・報酬・条件は暫定のゲーム設定です。 | 保存データの原文（発注の検査の定義に入り、読み込み時の再生で照合する）。画面には出ないため表示の対応はない。 |
| `crates/chemifacta-economy/src/saved.rs` | {component} 純度 {quality}% 以上（乾燥物基準） | 保存データの原文（生成した発注の条件。読み込み時の再生で照合する）。画面は数値から orders.refresh.label_2 で組み立てるため、この文は表示しない。 |
| `crates/chemifacta-economy/src/saved.rs` | 数量 {quantity} kg 以上 | 保存データの原文（生成した発注の条件。読み込み時の再生で照合する）。画面は数値から orders.refresh.label_3 で組み立てるため、この文は表示しない。 |
| `game/tests/text_catalog_test.gd` | 商人の品質所見: 苦みがある。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 交易都市の塩商組合の塩 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 依頼主検査 #1: 提出質量 0.002 kg（分解能 0.00001 kg、標準不確かさ 0.0000058 kg、最大誤差 ±0.00001 kg）。NaCl測定質量分率 0.985（乾燥物基準）（分解能 0.001、標準不確かさ 0.0012、最大誤差 ±0.002）。判定: 合格。不合格理由: 。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | <br>商人の品質所見: 苦みがある。<br>商人の品質所見: 水に溶かすと濁る。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 商人の品質所見: 甘い。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 等価段の高さ 0.4500 m（±0.0500） | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 段効率 0.6000（±0.1000） | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 炭酸ガス | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 輸送 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | の塩 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 向けのソーダ灰 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 交易都市の塩商組合で使う塩が足りない。120 kgを21日以内に納めてほしい。質は98%以上で頼む。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 苦みのない塩 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 見知らぬ組合の塩 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | ガラス用のソーダ灰 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 依頼主検査 #3: 提出質量 0.0005 kg（分解能 0.00001 kg、標準不確かさ 0.000006454972243679029 kg、最大誤差 ±0.000015000000000000002 kg）。NaCl測定質量分率 0.9134（乾燥物基準）（分解能 0.001、標準不確かさ 0.0012, 最大誤差 ±0.002）。判定: 不合格。不合格理由: 提出量不足、NaCl純度不足。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `game/tests/text_catalog_test.gd` | 地域2のガラス工房組合でソーダ灰が不足している。1727 kgを30日以内に用意してほしい。純度は97%以上が必要だ。 | 保存原文の表示を確かめるテストの入力：上流クレート（saved.rs）が書き込む原文と、その形に似せた別の文（プレイヤーの文・データの文）。画面には出ない。 |
| `crates/chemifacta-godot/src/translation.rs` | ガラス鐘の中で燃やす | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 鉛室法 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 回収塔の試験 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `crates/chemifacta-godot/src/translation.rs` | 硫酸の製造 | 保存データに書き込む固定値（原文）。研究ノートの記録・帳簿に保存され、記録の手法の同一性判定にも使うため、カタログの書き換えで変えない。表示は game/scripts/saved_text.gd が saved_text.* キーで翻訳する。 |
| `game/scripts/saved_text.gd` | 硫酸の製造 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ガラス鐘の中で燃やす | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 鉛室法 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 回収塔の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 鐘の中で硫黄を燃やし、水に溶けた酸を滴定した | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩化バリウムの沈殿が希塩酸に溶けるかを確かめた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 選んだ条件で硫酸になる割合を、測る前に予測した | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | パイロットの鉛室の運転と、研究室の記録を比べた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 回収塔の入口と出口の窒素酸化物から回収率を求めた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/sulfuric_panel.gd` | 倍率 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sulfuric_panel.gd` | 温度 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sulfuric_panel.gd` | 段数 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sulfuric_panel.gd` | 量 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sulfuric_panel.gd` | 分 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sulfuric_panel.gd` | 値 | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/sulfuric_panel.gd` | {不確かさ} | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/location_study.gd` | {段数} | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `game/scripts/location_study.gd` | {値} | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `crates/chemifacta-research/src/saved.rs` | 石灰を入れる前と後に分けて蒸留し、出てきたアンモニアをそれぞれ滴定した | R3a の研究ノートに保存する固定値（原文）。設計 r3-preheater.md の研究ノートの自動記入（証拠の説明）1。表示の対応付けは R3b で game/scripts/saved_text.gd とカタログ（saved_text.preheater.*）に足した。 |
| `crates/chemifacta-research/src/saved.rs` | 出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた | R3a の研究ノートに保存する固定値（原文）。設計 r3-preheater.md の研究ノートの自動記入（証拠の説明）2。表示の対応付けは R3b で game/scripts/saved_text.gd とカタログ（saved_text.preheater.*）に足した。 |
| `crates/chemifacta-research/src/saved.rs` | 予熱部の段数を変えたパイロットの運転と、研究室の記録を比べた | R3a の研究ノートに保存する固定値（原文）。設計 r3-preheater.md の研究ノートの自動記入（証拠の説明）3。表示の対応付けは R3b で game/scripts/saved_text.gd とカタログ（saved_text.preheater.*）に足した。 |
| `crates/chemifacta-research/src/saved.rs` | 母液の遊離のアンモニア {center} g/L（±{half}） | R3a の研究ノートに保存する固定値（原文）。研究室の事前予測の文（コーディネーターが確定、R2 の型。{center}・{half} は小数 2 桁で埋める）。表示の対応付けは R3b で game/scripts/saved_text.gd とカタログ（saved_text.preheater.*）に足した。 |
| `crates/chemifacta-research/src/saved.rs` | 製品 1 t あたりの石灰石 {center} kg（±{half}） | R3a の研究ノートに保存する固定値（原文）。パイロットの事前予測の文（コーディネーターが確定、R2 の型。{center}・{half} は小数 1 桁で埋める）。表示の対応付けは R3b で game/scripts/saved_text.gd とカタログ（saved_text.preheater.*）に足した。 |
| `game/scripts/saved_text.gd` | 石灰を入れる前と後に分けて蒸留し、出てきたアンモニアをそれぞれ滴定した | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予熱部の段数を変えたパイロットの運転と、研究室の記録を比べた | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 母液の遊離のアンモニア {center} g/L（±{half}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 製品 1 t あたりの石灰石 {center} kg（±{half}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/recovery_panel.gd` | {段数} | カタログ文中の差し込み名（{倍率} 等）。表示されない識別子で、カタログ側の {…} と一致させる必要がある。 |
| `crates/chemifacta-economy/src/saved.rs` | 中央理化研究院 | NAME1 の保存用の既定名。名前はプレイヤーの自由入力として保持し、既定のときは保存に書かない。新規入力の初期表示は institution.name.default と一致させる。 |
| `game/scripts/recovery_panel.gd` | 数 | 確定文言の差し込み名 {数}。表示する前に槽数で置換する識別子。 |
| `game/scripts/location_study.gd` | {倍率} | 確定文言の差し込み名 {倍率}。表示する前に倍率の値で置換する識別子。 |
| `game/scripts/location_study.gd` | {時間} | 確定文言の差し込み名 {時間}。表示する前に沈降時間で置換する識別子。 |
| `game/scripts/regional_inventory.gd` | {量} | 確定文言の差し込み名 {量}。表示する前に物質量で置換する識別子。 |
