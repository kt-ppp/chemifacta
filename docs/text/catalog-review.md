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

全 **5019 キー**（GDScript 4626、Rust 393）。番号・汎用名だけで用途が分からないキー名：992 件（改名は今後の課題。validation.md 参照）。

| 節（キー接頭辞） | 画面・部品 | 件数 |
|---|---|---:|
| [`ceramics_panel`](#ceramics_panel) | ceramics_panel | 148 |
| [`contactor_picker`](#contactor_picker) | 接触塔の選択（アンモニア回収パネル・立地の比較の部品） | 10 |
| [`dyeing_panel`](#dyeing_panel) | dyeing_panel | 158 |
| [`elec_panel`](#elec_panel) | elec_panel | 99 |
| [`facility`](#facility) | 施設（工程の配置・運転条件・計算結果） | 127 |
| [`facility_data`](#facility_data) | 施設：工程データの表示名・既定値 | 67 |
| [`facility_presentation`](#facility_presentation) | 施設：3D 表示の注記 | 2 |
| [`facility_world`](#facility_world) | 施設：3D 現場の設備名 | 8 |
| [`factory_operation`](#factory_operation) | factory_operation | 47 |
| [`fertilizer_panel`](#fertilizer_panel) | fertilizer_panel | 99 |
| [`formula_lab`](#formula_lab) | 化学式ラボ | 36 |
| [`guide_panel`](#guide_panel) | guide_panel | 14 |
| [`hp_panel`](#hp_panel) | hp_panel | 262 |
| [`incident`](#incident) | incident | 3 |
| [`incident_log`](#incident_log) | incident_log | 21 |
| [`institution`](#institution) | institution | 9 |
| [`lab_bench`](#lab_bench) | 実験台 | 193 |
| [`ledger`](#ledger) | 帳簿 | 42 |
| [`legacy_challenge`](#legacy_challenge) | 研究課題（塩湖の依頼） | 52 |
| [`location_cost_chart`](#location_cost_chart) | 立地の比較：費用の内訳グラフ | 6 |
| [`location_map`](#location_map) | 立地の比較：候補地の地図 | 13 |
| [`location_price_chart`](#location_price_chart) | 立地の比較：価格グラフ | 1 |
| [`location_study`](#location_study) | 立地の比較 | 257 |
| [`metallurgy_panel`](#metallurgy_panel) | metallurgy_panel | 96 |
| [`mine`](#mine) | mine | 42 |
| [`nitric_panel`](#nitric_panel) | nitric_panel | 83 |
| [`notebook_bench`](#notebook_bench) | 実験台から研究ノートへの記録フォーム | 37 |
| [`notebook_graph`](#notebook_graph) | 研究ノート：比較グラフ | 14 |
| [`notebook_workspace`](#notebook_workspace) | 研究ノートの保存・読込（エラー表示） | 29 |
| [`orders`](#orders) | 発注 | 23 |
| [`organic_panel`](#organic_panel) | organic_panel | 75 |
| [`pet`](#pet) | pet | 58 |
| [`petroleum_lab`](#petroleum_lab) | petroleum_lab | 159 |
| [`planet`](#planet) | 惑星（地図・地域パネル・別の地域へ送る・輸送中の荷） | 93 |
| [`polymer_panel`](#polymer_panel) | polymer_panel | 4 |
| [`process_conditions`](#process_conditions) | 施設：運転条件の入力 | 11 |
| [`process_runner`](#process_runner) | 施設：工程計算の実行状態 | 3 |
| [`rayon_panel`](#rayon_panel) | rayon_panel | 65 |
| [`recovery_panel`](#recovery_panel) | アンモニア回収パネル（研究ノート・立地の比較から開く） | 86 |
| [`region`](#region) | 地域（3D 画面・調査・保存） | 57 |
| [`region_map`](#region_map) | 地図（地形・地質・水系・資源・都市・環境） | 72 |
| [`region_workspace`](#region_workspace) | 地域の保存・読込（エラー表示） | 8 |
| [`region_world`](#region_world) | 地域：3D 現場のラベル | 11 |
| [`regional_inventory`](#regional_inventory) | 地域の在庫・販売 | 162 |
| [`research_notebook`](#research_notebook) | 研究ノート | 277 |
| [`research_work`](#research_work) | research_work | 87 |
| [`resin_panel`](#resin_panel) | resin_panel | 94 |
| [`rubber_panel`](#rubber_panel) | rubber_panel | 72 |
| [`salt_panel`](#salt_panel) | salt_panel | 109 |
| [`sandbox_bar`](#sandbox_bar) | 上部バー（資金・日付・画面の切り替え） | 20 |
| [`sandbox_workspace`](#sandbox_workspace) | サンドボックスの保存・読込 | 1 |
| [`saved_text`](#saved_text) | 保存データに書き込まれる自動生成の文（研究ノートの記録・手順名・帳簿の摘要） | 201 |
| [`soap_panel`](#soap_panel) | soap_panel | 81 |
| [`study_column`](#study_column) | study_column | 7 |
| [`sulfuric_panel`](#sulfuric_panel) | sulfuric_panel | 67 |
| [`title`](#title) | タイトル | 8 |
| [`transport`](#transport) | transport | 39 |
| [`works`](#works) | works | 699 |
| [`workspace_archive`](#workspace_archive) | 保存データの読込（エラー表示） | 2 |
| [`RUST_CHALLENGE`](#rust_challenge) | 研究課題（Rust） | 14 |
| [`RUST_COMMON`](#rust_common) | 共通（Rust） | 4 |
| [`RUST_ECONOMY`](#rust_economy) | サンドボックスの経済（Rust） | 32 |
| [`RUST_ENVIRONMENT`](#rust_environment) | 環境（Rust） | 1 |
| [`RUST_INDUSTRY`](#rust_industry) | 立地の比較（Rust） | 62 |
| [`RUST_LAB`](#rust_lab) | 実験台（Rust） | 59 |
| [`RUST_NOTEBOOK`](#rust_notebook) | 研究ノート（Rust） | 21 |
| [`RUST_PLANET`](#rust_planet) | 惑星（Rust） | 48 |
| [`RUST_PREHEATER`](#rust_preheater) | RUST_PREHEATER（Rust） | 1 |
| [`RUST_PROCESS`](#rust_process) | 工程計算（Rust） | 43 |
| [`RUST_RECOVERY`](#rust_recovery) | アンモニア回収（Rust） | 14 |
| [`RUST_REGION`](#rust_region) | RUST_REGION（Rust） | 2 |
| [`RUST_REGIONAL`](#rust_regional) | 地域の在庫・物流（Rust） | 20 |
| [`RUST_SULFURIC`](#rust_sulfuric) | RUST_SULFURIC（Rust） | 1 |
| [`RUST_WORLD`](#rust_world) | 地域・調査（Rust） | 71 |

## ceramics_panel

画面・部品：ceramics_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `ceramics_panel.title` | 窯業の実験 | `game/scripts/ceramics_panel.gd:232`<br>`game/scripts/lab_bench.gd:292`<br>`game/scripts/saved_text.gd:42` | ラベル・本文（`_ready`） | なし |
| `ceramics_panel.tab.glass` | ガラス | `game/scripts/ceramics_panel.gd:98`<br>`game/scripts/ceramics_panel.gd:235`<br>`game/scripts/research_notebook.gd:1659` | 表示文 | なし |
| `ceramics_panel.tab.lime` | 石灰と結合材 | `game/scripts/ceramics_panel.gd:236` | 表示文（`_ready`） | なし |
| `ceramics_panel.column.samples` | 試料と配合 | `game/scripts/ceramics_panel.gd:346`<br>`game/scripts/dyeing_view.gd:275`<br>`game/scripts/elec_panel.gd:378`<br>`game/scripts/fertilizer_panel.gd:298`<br>`game/scripts/high_pressure_panel.gd:632`<br>`game/scripts/nitric_view.gd:383`<br>`game/scripts/organic_panel.gd:324`<br>`game/scripts/petroleum_lab_panel.gd:432`<br>`game/scripts/rayon_view.gd:377`<br>`game/scripts/resin_view.gd:403`<br>`game/scripts/rubber_view.gd:333`<br>`game/scripts/salt_cell_view.gd:257`<br>`game/scripts/soap_panel.gd:276` | ラベル・本文（`_build_samples`） | なし |
| `ceramics_panel.observe` | 観察する | `game/scripts/ceramics_panel.gd:108`<br>`game/scripts/ceramics_panel.gd:117`<br>`game/scripts/ceramics_panel.gd:407`<br>`game/scripts/ceramics_panel.gd:439`<br>`game/scripts/elec_panel.gd:93`<br>`game/scripts/elec_panel.gd:389`<br>`game/scripts/elec_panel.gd:472`<br>`game/scripts/elec_panel.gd:502`<br>`game/scripts/high_pressure_panel.gd:116`<br>`game/scripts/high_pressure_panel.gd:640`<br>`game/scripts/organic_panel.gd:82`<br>`game/scripts/organic_panel.gd:336`<br>`game/scripts/rayon_view.gd:83`<br>`game/scripts/rayon_view.gd:385`<br>`game/scripts/research_notebook.gd:1093`<br>`game/scripts/research_notebook.gd:1120`<br>`game/scripts/research_notebook.gd:1132`<br>`game/scripts/research_notebook.gd:1139`<br>`game/scripts/research_notebook.gd:1171`<br>`game/scripts/research_notebook.gd:1200`<br>`game/scripts/research_notebook.gd:1218`<br>`game/scripts/research_notebook.gd:1235`<br>`game/scripts/resin_view.gd:104`<br>`game/scripts/resin_view.gd:411`<br>`game/scripts/rubber_view.gd:66`<br>`game/scripts/rubber_view.gd:341`<br>`game/scripts/salt_cell_view.gd:92`<br>`game/scripts/salt_cell_view.gd:265`<br>`game/scripts/salt_cell_view.gd:329`<br>`game/scripts/saved_text.gd:98`<br>`game/scripts/saved_text.gd:144`<br>`game/scripts/saved_text.gd:153`<br>`game/scripts/saved_text.gd:167`<br>`game/scripts/soap_panel.gd:120`<br>`game/scripts/soap_panel.gd:335` | 表示文 | なし |
| `ceramics_panel.form` | 成形する | `game/scripts/ceramics_panel.gd:105`<br>`game/scripts/ceramics_panel.gd:114`<br>`game/scripts/ceramics_panel.gd:398`<br>`game/scripts/ceramics_panel.gd:428`<br>`game/scripts/research_notebook.gd:1089`<br>`game/scripts/saved_text.gd:95`<br>`game/scripts/saved_text.gd:102` | 表示文 | なし |
| `ceramics_panel.refusal.short` | 材料が足りません。 | `game/scripts/ceramics_panel.gd:61` | 表示文 | なし |
| `ceramics_panel.name.sand` | 川砂 | `game/scripts/ceramics_panel.gd:68`<br>`game/scripts/ceramics_panel.gd:76`<br>`game/scripts/research_notebook.gd:1650` | 表示文 | なし |
| `ceramics_panel.name.soda_ash` | ソーダ灰 | `game/scripts/ceramics_panel.gd:68`<br>`game/scripts/ceramics_panel.gd:76`<br>`game/scripts/research_notebook.gd:1650`<br>`game/scripts/research_notebook.gd:1722`<br>`game/scripts/research_notebook.gd:1985`<br>`game/scripts/soap_panel.gd:32`<br>`game/scripts/soap_panel.gd:53` | 表示文 | なし |
| `ceramics_panel.name.limestone` | 石灰石 | `game/scripts/ceramics_panel.gd:69`<br>`game/scripts/ceramics_panel.gd:70`<br>`game/scripts/research_notebook.gd:1650`<br>`game/scripts/research_notebook.gd:1651` | 表示文 | なし |
| `ceramics_panel.name.cullet` | カレット | `game/scripts/ceramics_panel.gd:69`<br>`game/scripts/ceramics_panel.gd:77`<br>`game/scripts/research_notebook.gd:1651` | 表示文 | なし |
| `ceramics_panel.name.clayey_limestone` | 粘土質の石灰石 | `game/scripts/ceramics_panel.gd:70`<br>`game/scripts/ceramics_panel.gd:77`<br>`game/scripts/research_notebook.gd:1651` | 表示文 | なし |
| `ceramics_panel.name.quicklime` | 生石灰 | `game/scripts/ceramics_panel.gd:71`<br>`game/scripts/ceramics_panel.gd:78`<br>`game/scripts/research_notebook.gd:1652` | 表示文 | なし |
| `ceramics_panel.name.slaked_lime` | 消石灰 | `game/scripts/ceramics_panel.gd:71`<br>`game/scripts/ceramics_panel.gd:78`<br>`game/scripts/research_notebook.gd:1652`<br>`game/scripts/research_notebook.gd:1723`<br>`game/scripts/soap_panel.gd:33`<br>`game/scripts/soap_panel.gd:54` | 表示文 | なし |
| `ceramics_panel.name.lime_sand` | 砂 | `game/scripts/ceramics_panel.gd:72`<br>`game/scripts/research_notebook.gd:1652` | 表示文 | なし |
| `ceramics_panel.name.water` | 水 | `game/scripts/ceramics_panel.gd:72`<br>`game/scripts/research_notebook.gd:1652`<br>`game/scripts/research_notebook.gd:1724`<br>`game/scripts/soap_panel.gd:35`<br>`game/scripts/soap_panel.gd:56` | 表示文 | なし |
| `ceramics_panel.name.burnt` | 焼いたもの | `game/scripts/ceramics_panel.gd:99`<br>`game/scripts/research_notebook.gd:1661` | 表示文 | なし |
| `ceramics_panel.name.slaked` | 消化したもの | `game/scripts/ceramics_panel.gd:99`<br>`game/scripts/research_notebook.gd:1662` | 表示文 | なし |
| `ceramics_panel.name.specimen` | 試験体 | `game/scripts/research_notebook.gd:1668` | 表示文（`ceramics_vessel`） | なし |
| `ceramics_panel.name.specimen_number` | 試験体 %d | `game/scripts/research_notebook.gd:1667` | 表示文（`ceramics_vessel`） | `%d` ← `int(parts` |
| `ceramics_panel.glass.batch` | 配合 | `game/scripts/ceramics_panel.gd:350`<br>`game/scripts/research_notebook.gd:1657` | ラベル・本文（`_build_samples`） | なし |
| `ceramics_panel.glass.sand` | 川砂 %s g | `game/scripts/ceramics_panel.gd:83` | 表示文 | `%s` |
| `ceramics_panel.glass.soda_ash` | ソーダ灰 %s g | `game/scripts/ceramics_panel.gd:84` | 表示文 | `%s` |
| `ceramics_panel.glass.limestone` | 石灰石 %s g | `game/scripts/ceramics_panel.gd:85` | 表示文 | `%s` |
| `ceramics_panel.glass.cullet` | カレット %s g | `game/scripts/ceramics_panel.gd:86` | 表示文 | `%s` |
| `ceramics_panel.glass.weigh_batch` | 配合を量る | `game/scripts/ceramics_panel.gd:103`<br>`game/scripts/ceramics_panel.gd:352`<br>`game/scripts/research_notebook.gd:1087`<br>`game/scripts/saved_text.gd:93` | 表示文 | なし |
| `ceramics_panel.glass.batch_guide` | 配合 %s g（炭酸塩が分解すると、ガラスは約 %s g） | `game/scripts/ceramics_panel.gd:1043` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[Metallurgy._number_text(snappedf(float(batch.grams), 0.1)), Metallurgy._number_text(snappedf(float(batch.glass_grams), 0.1))]` |
| `ceramics_panel.glass.melt` | るつぼで溶かす | `game/scripts/ceramics_panel.gd:104`<br>`game/scripts/ceramics_panel.gd:395`<br>`game/scripts/research_notebook.gd:1088`<br>`game/scripts/saved_text.gd:94` | 表示文 | なし |
| `ceramics_panel.glass.form_temperature` | 成形の温度 %d ℃ | `game/scripts/ceramics_panel.gd:397`<br>`game/scripts/ceramics_panel.gd:753` | 表示文（`_build_operations`） | `%d` |
| `ceramics_panel.glass.anneal` | 徐冷する | `game/scripts/ceramics_panel.gd:106`<br>`game/scripts/ceramics_panel.gd:403`<br>`game/scripts/research_notebook.gd:1092`<br>`game/scripts/saved_text.gd:96` | 表示文 | なし |
| `ceramics_panel.glass.anneal_temperature` | 保持の温度 %d ℃ | `game/scripts/ceramics_panel.gd:400`<br>`game/scripts/ceramics_panel.gd:755` | 表示文（`_build_operations`） | `%d` |
| `ceramics_panel.glass.cool_in_air` | 空気中で冷ます | `game/scripts/ceramics_panel.gd:107`<br>`game/scripts/ceramics_panel.gd:404`<br>`game/scripts/research_notebook.gd:1091`<br>`game/scripts/saved_text.gd:97` | 表示文 | なし |
| `ceramics_panel.glass.observation` | %s：%s。%s。%s。 | `game/scripts/research_notebook.gd:1377` | 表示文（`glass_observation_text`） | `%s`, `%s`, `%s`, `%s` |
| `ceramics_panel.glass.state.not_reacted` | 粉のまま | `game/scripts/research_notebook.gd:1342` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.state.partly_melted` | 溶け切っていない | `game/scripts/research_notebook.gd:1342` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.state.melted` | 溶けた | `game/scripts/research_notebook.gd:1343` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.state.unjudged` | 判定できない組成 | `game/scripts/research_notebook.gd:1343` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.color.colorless` | 無色 | `game/scripts/research_notebook.gd:1344` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.color.pale_green` | 淡い緑 | `game/scripts/research_notebook.gd:1344` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.color.green` | 緑 | `game/scripts/research_notebook.gd:1345` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.color.dark_green` | 濃い緑 | `game/scripts/research_notebook.gd:1345`<br>`game/scripts/works_panel.gd:34` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.stones.none` | 粒はない | `game/scripts/research_notebook.gd:1346` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.stones.few` | 粒が少しある | `game/scripts/research_notebook.gd:1346` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.stones.many` | 粒が多い | `game/scripts/research_notebook.gd:1346` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.bubbles.none` | 泡はない | `game/scripts/research_notebook.gd:1347` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.bubbles.few` | 泡が少しある | `game/scripts/research_notebook.gd:1347` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.bubbles.many` | 泡が多い | `game/scripts/research_notebook.gd:1347` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.shape.lump` | るつぼの中で固まった塊 | `game/scripts/research_notebook.gd:1348` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.shape.formed` | 形になった | `game/scripts/research_notebook.gd:1348` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.shape.too_fluid` | 流れて形にならない | `game/scripts/research_notebook.gd:1349` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.shape.too_stiff` | 硬くて形にならない | `game/scripts/research_notebook.gd:1349` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.glass.cooling.cooled` | 冷えた | `game/scripts/research_notebook.gd:1376` | 表示文（`glass_observation_text`） | なし |
| `ceramics_panel.glass.cooling.cracked` | 割れた | `game/scripts/research_notebook.gd:1373` | 表示文（`glass_observation_text`） | なし |
| `ceramics_panel.glass.cooling.slumped` | 垂れた | `game/scripts/research_notebook.gd:1374` | 表示文（`glass_observation_text`） | なし |
| `ceramics_panel.glass.refusal.not_melted` | まだ溶けていません。先にるつぼで溶かしてください。 | `game/scripts/ceramics_panel.gd:25` | 表示文 | なし |
| `ceramics_panel.glass.refusal.not_judged` | この組成は、溶けるかの判定に使う測定の範囲の外です。 | `game/scripts/ceramics_panel.gd:26` | 表示文 | なし |
| `ceramics_panel.glass.refusal.viscosity_outside` | この組成と温度の粘りけは、測定の範囲の外です。成形できるかは判定できません。 | `game/scripts/ceramics_panel.gd:27` | 表示文 | なし |
| `ceramics_panel.glass.refusal.furnace_range` | この温度は、炉で出せる範囲の外です（1527 ℃まで）。 | `game/scripts/ceramics_panel.gd:28` | 表示文 | なし |
| `ceramics_panel.glass.refusal.above_furnace` | 成形の温度は、溶かした温度より低くしてください。 | `game/scripts/ceramics_panel.gd:29` | 表示文 | なし |
| `ceramics_panel.glass.refusal.already_worked` | もう成形しています。 | `game/scripts/ceramics_panel.gd:30` | 表示文 | なし |
| `ceramics_panel.glass.refusal.already_cooled` | もう冷ましています。 | `game/scripts/ceramics_panel.gd:31` | 表示文 | なし |
| `ceramics_panel.glass.refusal.anneal_range` | この徐冷の温度と時間は、扱える範囲の外です。 | `game/scripts/ceramics_panel.gd:32` | 表示文 | なし |
| `ceramics_panel.glass.refusal.unsupported` | この材料の成分は、ガラスの計算で扱えません。 | `game/scripts/ceramics_panel.gd:33`<br>`game/scripts/ceramics_panel.gd:34` | 表示文 | なし |
| `ceramics_panel.glass.refusal.not_a_melt` | るつぼの中に溶けたガラスがありません。 | `game/scripts/ceramics_panel.gd:35` | 表示文 | なし |
| `ceramics_panel.glass.refusal.occupied` | るつぼが使用中です。 | `game/scripts/ceramics_panel.gd:36` | 表示文 | なし |
| `ceramics_panel.glass.note.liquidus` | 溶けたかどうかは、ソーダ・石灰・ケイ酸の測定点の補間で判定しています。ほかの成分は 5% まで数えていません（暫定）。 | `game/scripts/ceramics_panel.gd:127` | 表示文 | なし |
| `ceramics_panel.glass.note.stones` | 粒と泡の量は、暫定の計算です。 | `game/scripts/ceramics_panel.gd:127` | 表示文 | なし |
| `ceramics_panel.glass.note.heat` | 熱は、炭酸塩の分解と出るガスの分だけを数えています。 | `game/scripts/ceramics_panel.gd:127` | 表示文 | なし |
| `ceramics_panel.glass.note.crack` | 割れは急に冷ましたときだけ判定しています（膨張は数えていません）。 | `game/scripts/ceramics_panel.gd:128` | 表示文 | なし |
| `ceramics_panel.glass.note.color` | 色は、鉄の量だけから決めています。 | `game/scripts/ceramics_panel.gd:128` | 表示文 | なし |
| `ceramics_panel.glass.predict` | 予測するガラスの重さ %s g | `game/scripts/ceramics_panel.gd:482` | 表示文（`_study_spec`） | `%s` ← `("` |
| `ceramics_panel.lime.calcine` | 焼く | `game/scripts/ceramics_panel.gd:111`<br>`game/scripts/ceramics_panel.gd:415`<br>`game/scripts/research_notebook.gd:1094`<br>`game/scripts/saved_text.gd:99` | 表示文 | なし |
| `ceramics_panel.lime.covered` | 蓋をして | `game/scripts/ceramics_panel.gd:414`<br>`game/scripts/ceramics_panel.gd:752`<br>`game/scripts/saved_text.gd:999` | 表示文（`_build_operations`） | なし |
| `ceramics_panel.lime.furnace_air` | 炉の空気の中で | `game/scripts/ceramics_panel.gd:414`<br>`game/scripts/ceramics_panel.gd:752`<br>`game/scripts/saved_text.gd:1000` | 表示文（`_build_operations`） | なし |
| `ceramics_panel.lime.slake` | 消化する | `game/scripts/ceramics_panel.gd:112`<br>`game/scripts/ceramics_panel.gd:420`<br>`game/scripts/research_notebook.gd:1095`<br>`game/scripts/saved_text.gd:100` | 表示文 | なし |
| `ceramics_panel.lime.water` | 水 %s g | `game/scripts/ceramics_panel.gd:94`<br>`game/scripts/ceramics_panel.gd:418`<br>`game/scripts/ceramics_panel.gd:757` | 表示文 | `%s` |
| `ceramics_panel.lime.wait` | 待つ時間 %d 分 | `game/scripts/ceramics_panel.gd:419` | 表示文（`_build_operations`） | `%d` |
| `ceramics_panel.lime.mortar` | 練る | `game/scripts/ceramics_panel.gd:113`<br>`game/scripts/ceramics_panel.gd:423`<br>`game/scripts/research_notebook.gd:1096`<br>`game/scripts/saved_text.gd:101` | 表示文 | なし |
| `ceramics_panel.lime.binder` | 消石灰 %s g | `game/scripts/ceramics_panel.gd:92` | 表示文 | `%s` |
| `ceramics_panel.lime.sand` | 砂 %s g | `game/scripts/ceramics_panel.gd:93` | 表示文 | `%s` |
| `ceramics_panel.lime.shape.briquette` | ブリケット | `game/scripts/ceramics_panel.gd:122`<br>`game/scripts/saved_text.gd:287` | 表示文 | なし |
| `ceramics_panel.lime.shape.prism` | 角柱 | `game/scripts/ceramics_panel.gd:122`<br>`game/scripts/saved_text.gd:287` | 表示文 | なし |
| `ceramics_panel.lime.shape.cylinder` | 円柱 | `game/scripts/ceramics_panel.gd:123`<br>`game/scripts/saved_text.gd:288` | 表示文 | なし |
| `ceramics_panel.lime.shape.slab_one` | 板（片面） | `game/scripts/ceramics_panel.gd:123`<br>`game/scripts/saved_text.gd:288` | 表示文 | なし |
| `ceramics_panel.lime.shape.slab_two` | 板（両面） | `game/scripts/ceramics_panel.gd:123`<br>`game/scripts/saved_text.gd:288` | 表示文 | なし |
| `ceramics_panel.lime.count` | 本数 %d | `game/scripts/ceramics_panel.gd:426`<br>`game/scripts/ceramics_panel.gd:760` | 表示文（`_build_operations`） | `%d` |
| `ceramics_panel.lime.demould` | 型から外すまで %d 時間 | `game/scripts/ceramics_panel.gd:427` | 表示文（`_build_operations`） | `%d` |
| `ceramics_panel.lime.cure` | 養生する | `game/scripts/ceramics_panel.gd:115`<br>`game/scripts/ceramics_panel.gd:433`<br>`game/scripts/research_notebook.gd:1097`<br>`game/scripts/saved_text.gd:103` | 表示文 | なし |
| `ceramics_panel.lime.place.air` | 部屋の空気 | `game/scripts/ceramics_panel.gd:124`<br>`game/scripts/saved_text.gd:289` | 表示文 | なし |
| `ceramics_panel.lime.place.moist` | 湿った箱 | `game/scripts/ceramics_panel.gd:124`<br>`game/scripts/saved_text.gd:289` | 表示文 | なし |
| `ceramics_panel.lime.place.sealed` | 封をして | `game/scripts/ceramics_panel.gd:125`<br>`game/scripts/saved_text.gd:290` | 表示文 | なし |
| `ceramics_panel.lime.place.water` | 水中 | `game/scripts/ceramics_panel.gd:125`<br>`game/scripts/saved_text.gd:290` | 表示文 | なし |
| `ceramics_panel.lime.days` | 日数 %d 日 | `game/scripts/ceramics_panel.gd:432`<br>`game/scripts/ceramics_panel.gd:763` | 表示文（`_build_operations`） | `%d` |
| `ceramics_panel.lime.test` | 強度を試す | `game/scripts/ceramics_panel.gd:116`<br>`game/scripts/ceramics_panel.gd:436`<br>`game/scripts/research_notebook.gd:1098`<br>`game/scripts/saved_text.gd:104` | 表示文 | なし |
| `ceramics_panel.lime.mode.tension` | 引っ張る | `game/scripts/ceramics_panel.gd:126`<br>`game/scripts/saved_text.gd:291` | 表示文 | なし |
| `ceramics_panel.lime.mode.compression` | 押しつぶす | `game/scripts/ceramics_panel.gd:126`<br>`game/scripts/saved_text.gd:291` | 表示文 | なし |
| `ceramics_panel.lime.unburnt.none` | 焼け残りはない | `game/scripts/research_notebook.gd:1350` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.unburnt.few` | 焼け残りが少しある | `game/scripts/research_notebook.gd:1350` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.unburnt.many` | 焼け残りが多い | `game/scripts/research_notebook.gd:1350` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.unslaked.none` | 消化していない塊はない | `game/scripts/research_notebook.gd:1351` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.unslaked.few` | 消化していない塊が少しある | `game/scripts/research_notebook.gd:1351` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.unslaked.many` | 消化していない塊が多い | `game/scripts/research_notebook.gd:1351` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.grit` | 砂粒が混じる | `game/scripts/research_notebook.gd:1393` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.form.dry` | 乾いた粉 | `game/scripts/research_notebook.gd:1352` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.form.damp` | 湿った粉 | `game/scripts/research_notebook.gd:1352` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.form.putty` | パテ | `game/scripts/research_notebook.gd:1352` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.heated` | 熱を出した | `game/scripts/research_notebook.gd:1395` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.firm` | 固まった | `game/scripts/research_notebook.gd:1400` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.cracked` | 割れた | `game/scripts/research_notebook.gd:1404` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.swollen` | ふくれた | `game/scripts/research_notebook.gd:1403` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.in_mould` | 型の中 | `game/scripts/research_notebook.gd:1397` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.under_water` | 水の中 | `game/scripts/research_notebook.gd:1398` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.dry` | 乾いた | `game/scripts/research_notebook.gd:1399` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.specimen.broken` | 壊れた | `game/scripts/research_notebook.gd:1405` | 表示文（`lime_observation_text`） | なし |
| `ceramics_panel.lime.strength.tension_mpa` | 引張の強さ %s MPa | `game/scripts/research_notebook.gd:1521` | 表示文（`strength_text`） | `%s` ← `significant(float(data.load_n)` |
| `ceramics_panel.lime.strength.compression_mpa` | 圧縮の強さ %s MPa | `game/scripts/research_notebook.gd:1521` | 表示文（`strength_text`） | `%s` ← `significant(float(data.load_n)` |
| `ceramics_panel.lime.strength.tension_n` | 引張の破断の荷重 %s N | `game/scripts/research_notebook.gd:1523` | 表示文（`strength_text`） | `%s` ← `significant(float(data.load_n)` |
| `ceramics_panel.lime.strength.unevaluated` | 強さは評価できません（%s）。 | `game/scripts/research_notebook.gd:1526` | 表示文（`strength_text`） | `%s` ← `why` |
| `ceramics_panel.lime.reason.no_series` | 使える測定の系列がありません | `game/scripts/research_notebook.gd:1353` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.reason.binder` | この結合材の系列がありません | `game/scripts/research_notebook.gd:1353` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.reason.cracked` | 試験体が割れています | `game/scripts/research_notebook.gd:1354` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.reason.curing` | 養生の条件が系列と違います | `game/scripts/research_notebook.gd:1354` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.reason.outside_series` | 配合か材齢が系列の外です | `game/scripts/research_notebook.gd:1354` | 表示文（`ceramics_line`） | なし |
| `ceramics_panel.lime.refusal.furnace_range` | この温度は、炉で出せる範囲の外です。 | `game/scripts/ceramics_panel.gd:39` | 表示文 | なし |
| `ceramics_panel.lime.refusal.siliceous_too_hot` | 石英や粘土を含む石は、1200 ℃より高い温度では焼けません（この計算の範囲の外です）。 | `game/scripts/ceramics_panel.gd:40` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_dry` | 乾いていない材料は焼けません。 | `game/scripts/ceramics_panel.gd:41` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_quicklime` | 消化できるのは生石灰だけです。 | `game/scripts/ceramics_panel.gd:42` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_water` | 消化に使えるのは水だけです。 | `game/scripts/ceramics_panel.gd:43` | 表示文 | なし |
| `ceramics_panel.lime.refusal.slake_first` | 先に消化してください。 | `game/scripts/ceramics_panel.gd:44` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_ingredient` | この材料は練る材料に使えません。 | `game/scripts/ceramics_panel.gd:45` | 表示文 | なし |
| `ceramics_panel.lime.refusal.no_binder` | 結合材（消石灰）が入っていません。 | `game/scripts/ceramics_panel.gd:46` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_mortar` | 成形できるのは練ったモルタルだけです。 | `game/scripts/ceramics_panel.gd:47` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_enough_mortar` | この型と本数には、モルタルが足りません。 | `game/scripts/ceramics_panel.gd:48`<br>`game/scripts/ceramics_panel.gd:49` | 表示文 | なし |
| `ceramics_panel.lime.refusal.curing_range` | この養生の条件は、扱える範囲の外です。 | `game/scripts/ceramics_panel.gd:50` | 表示文 | なし |
| `ceramics_panel.lime.refusal.broken` | この試験体はもう壊れています。 | `game/scripts/ceramics_panel.gd:51` | 表示文 | なし |
| `ceramics_panel.lime.refusal.in_mould` | まだ型の中です。型から外してから試してください。 | `game/scripts/ceramics_panel.gd:52` | 表示文 | なし |
| `ceramics_panel.lime.refusal.not_specimen` | 強度を試せるのは試験体だけです。 | `game/scripts/ceramics_panel.gd:53` | 表示文 | なし |
| `ceramics_panel.lime.refusal.nothing_to_observe` | 観察するものがありません。 | `game/scripts/ceramics_panel.gd:54` | 表示文 | なし |
| `ceramics_panel.lime.refusal.unsupported` | この材料の成分は、石灰の計算で扱えません。 | `game/scripts/ceramics_panel.gd:55`<br>`game/scripts/ceramics_panel.gd:56` | 表示文 | なし |
| `ceramics_panel.lime.refusal.occupied` | この器具は使用中です。 | `game/scripts/ceramics_panel.gd:57` | 表示文 | なし |
| `ceramics_panel.lime.note.decomposition` | 分解は、炉の気体が運び出せる量を上限にしています。反応の速さは数えていません。 | `game/scripts/ceramics_panel.gd:129` | 表示文 | なし |
| `ceramics_panel.lime.note.hydraulic` | 水で固まる成分の量は、暫定の配分です。 | `game/scripts/ceramics_panel.gd:129` | 表示文 | なし |
| `ceramics_panel.lime.note.slaking` | 消化の温度は数えていません。乾燥はすぐ終わるとしています。 | `game/scripts/ceramics_panel.gd:129` | 表示文 | なし |
| `ceramics_panel.lime.note.carbonation` | 空気で固まる速さは、Oliveira（2021）の測定から計算しています。 | `game/scripts/ceramics_panel.gd:130` | 表示文 | なし |
| `ceramics_panel.lime.note.strength` | 強さは、Sabin（1896）と NBS（1926）の測定の範囲の中だけで出します。範囲の外は評価できません（ゼロではありません）。水で固まる石灰の強さは、まだ評価できません。 | `game/scripts/ceramics_panel.gd:130` | 表示文 | なし |
| `ceramics_panel.lime.predict` | 予測する強さ %s MPa | `game/scripts/ceramics_panel.gd:482` | 表示文（`_study_spec`） | `%s` ← `("` |
| `ceramics_panel.name.mortar` | モルタル | `game/scripts/research_notebook.gd:1663` | 表示文（`ceramics_vessel`） | なし |
| `ceramics_panel.lime.front` | 壊した面にフェノールフタレインを吹くと、表面から %s mm は色が変わりません（炭酸化した部分）。 | `game/scripts/research_notebook.gd:1533` | 表示文（`front_text`） | `%s` ← `("` |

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

## dyeing_panel

画面・部品：dyeing_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `dyeing_panel.tab` | 染色 | `game/scripts/organic_panel.gd:206` | 表示文（`_ready`） | なし |
| `dyeing_panel.section.cloth` | 布を用意する | `game/scripts/dyeing_view.gd:298` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.section.dye` | 媒染と染色 | `game/scripts/dyeing_view.gd:311` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.section.test` | 堅牢度の試験 | `game/scripts/dyeing_view.gd:347`<br>`game/scripts/saved_text.gd:255` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.name.wool_stock` | 羊毛の原反 | `game/scripts/research_notebook.gd:1978` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.cotton_stock` | 木綿の原反 | `game/scripts/research_notebook.gd:1978` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.madder` | 茜の根 | `game/scripts/dyeing_view.gd:252`<br>`game/scripts/research_notebook.gd:1979`<br>`game/scripts/research_notebook.gd:1995`<br>`game/scripts/saved_text.gd:432` | 表示文（`_lime_base`） | なし |
| `dyeing_panel.name.alizarin_paste` | アリザリンのペースト（20 %） | `game/scripts/dyeing_view.gd:935`<br>`game/scripts/research_notebook.gd:1979`<br>`game/scripts/research_notebook.gd:1995`<br>`game/scripts/saved_text.gd:432` | 表示文（`paste_sent_text`） | なし |
| `dyeing_panel.name.aluminium_sulphate` | 硫酸アルミニウム | `game/scripts/dyeing_view.gd:1122`<br>`game/scripts/research_notebook.gd:1980` | 表示文（`_reagent`） | なし |
| `dyeing_panel.name.potash_alum` | カリ明礬 | `game/scripts/dyeing_view.gd:1123`<br>`game/scripts/dyeing_view.gd:1125`<br>`game/scripts/research_notebook.gd:1980` | 表示文（`_reagent`） | なし |
| `dyeing_panel.name.green_vitriol` | 緑礬 | `game/scripts/dyeing_view.gd:1124`<br>`game/scripts/dyeing_view.gd:1125`<br>`game/scripts/research_notebook.gd:1981` | 表示文（`_reagent`） | なし |
| `dyeing_panel.name.tartar` | 酒石 | `game/scripts/research_notebook.gd:1981` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.lime_acetate` | 酢酸石灰 | `game/scripts/research_notebook.gd:1982` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.chalk` | 白亜 | `game/scripts/research_notebook.gd:1982` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.olive_oil` | 油 | `game/scripts/research_notebook.gd:1983`<br>`game/scripts/research_notebook.gd:2080` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.soap` | 石けん | `game/scripts/research_notebook.gd:1983` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.soda_crystals` | ソーダ結晶 | `game/scripts/research_notebook.gd:1984` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.cloth` | 布 | `game/scripts/dyeing_view.gd:251`<br>`game/scripts/research_notebook.gd:1988` | 表示文（`_lime_base`） | なし |
| `dyeing_panel.name.cloth_numbered` | 布 %d | `game/scripts/research_notebook.gd:1992` | 表示文（`salt_cell_lines`） | `%d` |
| `dyeing_panel.name.piece` | 試験片 | `game/scripts/research_notebook.gd:1988` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.piece_numbered` | 試験片 %d | `game/scripts/research_notebook.gd:1992` | 表示文（`salt_cell_lines`） | `%d` |
| `dyeing_panel.name.oil_liquor` | 油の液 | `game/scripts/research_notebook.gd:1989` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.mordant_liquor` | 媒染の液 | `game/scripts/research_notebook.gd:1989` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.dye_bath` | 染浴 | `game/scripts/research_notebook.gd:1990` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.soap_liquor` | 石けんの液 | `game/scripts/research_notebook.gd:1990` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.waste` | 廃液 | `game/scripts/research_notebook.gd:1985` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.name.liquor_numbered` | %s %d | `game/scripts/research_notebook.gd:2041` | 表示文（`dye_made_name`） | `%s`, `%d` ← `[kind, int(number)]` |
| `dyeing_panel.op.cut` | 布を切る | `game/scripts/dyeing_view.gd:56`<br>`game/scripts/dyeing_view.gd:303`<br>`game/scripts/research_notebook.gd:1141`<br>`game/scripts/saved_text.gd:250` | 表示文 | なし |
| `dyeing_panel.op.oil` | 油を引く | `game/scripts/dyeing_view.gd:57`<br>`game/scripts/dyeing_view.gd:306`<br>`game/scripts/research_notebook.gd:1142`<br>`game/scripts/saved_text.gd:251` | 表示文 | なし |
| `dyeing_panel.op.mordant` | 媒染する | `game/scripts/dyeing_view.gd:58`<br>`game/scripts/dyeing_view.gd:321`<br>`game/scripts/research_notebook.gd:1143` | 表示文 | なし |
| `dyeing_panel.op.dye` | 染める | `game/scripts/dyeing_view.gd:59`<br>`game/scripts/dyeing_view.gd:338`<br>`game/scripts/research_notebook.gd:1144`<br>`game/scripts/saved_text.gd:253` | 表示文 | なし |
| `dyeing_panel.op.brighten` | 艶を出す | `game/scripts/dyeing_view.gd:73` | 表示文 | なし |
| `dyeing_panel.op.soap` | 石けんで洗う | `game/scripts/dyeing_view.gd:74` | 表示文 | なし |
| `dyeing_panel.op.turkey_red` | トルコ赤の仕上げをする | `game/scripts/dyeing_view.gd:75` | 表示文 | なし |
| `dyeing_panel.op.light_test` | 光の試験 | `game/scripts/dyeing_view.gd:61`<br>`game/scripts/dyeing_view.gd:354`<br>`game/scripts/research_notebook.gd:1146` | 表示文 | なし |
| `dyeing_panel.op.washing_test` | 洗濯の試験 | `game/scripts/dyeing_view.gd:62`<br>`game/scripts/dyeing_view.gd:357`<br>`game/scripts/research_notebook.gd:1147` | 表示文 | なし |
| `dyeing_panel.op.rubbing_test` | 摩擦の試験 | `game/scripts/dyeing_view.gd:63`<br>`game/scripts/dyeing_view.gd:358`<br>`game/scripts/research_notebook.gd:1148` | 表示文 | なし |
| `dyeing_panel.op.observe` | 観察する | `game/scripts/dyeing_view.gd:64`<br>`game/scripts/dyeing_view.gd:283`<br>`game/scripts/research_notebook.gd:1149` | 表示文 | なし |
| `dyeing_panel.work.mordant` | 媒染 | `game/scripts/saved_text.gd:252` | 表示文 | なし |
| `dyeing_panel.work.soap` | 石けんの仕上げ | `game/scripts/dyeing_view.gd:60`<br>`game/scripts/research_notebook.gd:1145`<br>`game/scripts/saved_text.gd:254` | 表示文 | なし |
| `dyeing_panel.work.observe` | 観察 | `game/scripts/saved_text.gd:202`<br>`game/scripts/saved_text.gd:219`<br>`game/scripts/saved_text.gd:236`<br>`game/scripts/saved_text.gd:256` | 表示文 | なし |
| `dyeing_panel.note.oil` | トルコ赤と鉄の木綿は、先に油を引きます。 | `game/scripts/dyeing_view.gd:307` | ラベル・本文（`_build_operations`） | なし |
| `dyeing_panel.input.fibre` | 繊維 | `game/scripts/dyeing_view.gd:299` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.fibre.wool` | 羊毛 | `game/scripts/research_notebook.gd:1993`<br>`game/scripts/saved_text.gd:430` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.fibre.cotton` | 木綿 | `game/scripts/research_notebook.gd:1993`<br>`game/scripts/saved_text.gd:430` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.input.cut_grams` | 切る量 %s g | `game/scripts/dyeing_view.gd:302`<br>`game/scripts/dyeing_view.gd:693` | 表示文（`_build_operations`） | `%s` |
| `dyeing_panel.input.mordant` | 媒染 | `game/scripts/dyeing_view.gd:313` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.mordant.none` | なし | `game/scripts/research_notebook.gd:1994`<br>`game/scripts/saved_text.gd:431` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.mordant.alum` | 明礬 | `game/scripts/dyeing_view.gd:1124`<br>`game/scripts/research_notebook.gd:1994`<br>`game/scripts/saved_text.gd:431` | 表示文（`_reagent`） | なし |
| `dyeing_panel.mordant.iron` | 鉄（緑礬） | `game/scripts/research_notebook.gd:1994`<br>`game/scripts/saved_text.gd:431` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.input.mordant_percent` | 媒染の量 %s %%（布に対して） | `game/scripts/dyeing_view.gd:317`<br>`game/scripts/dyeing_view.gd:699`<br>`game/scripts/dyeing_view.gd:1141` | 表示文（`_build_operations`） | `%s`, `%%` |
| `dyeing_panel.input.tartar_percent` | 酒石 %s %% | `game/scripts/dyeing_view.gd:319`<br>`game/scripts/dyeing_view.gd:701` | 表示文（`_build_operations`） | `%s`, `%%` |
| `dyeing_panel.input.dyestuff` | 染料 | `game/scripts/dyeing_view.gd:324` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.input.dye_percent` | 染料の量 %s %%（布に対して） | `game/scripts/dyeing_view.gd:327`<br>`game/scripts/dyeing_view.gd:704`<br>`game/scripts/dyeing_view.gd:1143` | 表示文（`_build_operations`） | `%s`, `%%` |
| `dyeing_panel.input.lime_percent` | 石灰 %s %%（%sに対して） | `game/scripts/dyeing_view.gd:244`<br>`game/scripts/dyeing_view.gd:329` | 表示文（`_lime_text`） | `%s`, `%%`, `%s` ← `[Metallurgy._number_text(value), base]` |
| `dyeing_panel.lime_base.paste` | ペースト | `game/scripts/dyeing_view.gd:252` | 表示文（`_lime_base`） | なし |
| `dyeing_panel.input.cloth` | 対象の布 | `game/scripts/dyeing_view.gd:305`<br>`game/scripts/dyeing_view.gd:312`<br>`game/scripts/dyeing_view.gd:348` | 表示文（`_build_operations`） | なし |
| `dyeing_panel.material.supercritical_co2_madder_extract` | 超臨界の二酸化炭素で抽出した茜の色素 | `game/scripts/dyeing_view.gd:85` | 表示文 | なし |
| `dyeing_panel.material.commercial_madder_dye_alizarin_33_percent` | 市販の茜の染料（アリザリン 33 %） | `game/scripts/dyeing_view.gd:86` | 表示文 | なし |
| `dyeing_panel.material.moroccan_madder_root_extract` | 茜の根の抽出液（市販の根） | `game/scripts/dyeing_view.gd:87` | 表示文 | なし |
| `dyeing_panel.material.madder_root_decoction_20_g_per_l` | 茜の根 20 g/L を軟水で煮出した液 | `game/scripts/dyeing_view.gd:88` | 表示文 | なし |
| `dyeing_panel.input.low_temperature` | 低い温度で染める | `game/scripts/dyeing_view.gd:334`<br>`game/scripts/dyeing_view.gd:711` | ラベル・本文（`_build_operations`） | なし |
| `dyeing_panel.range` | 範囲 %s〜%s %%（%s） | `game/scripts/dyeing_view.gd:524` | 表示文（`_show_range`） | `%s`, `%s`, `%%`, `%s` ← `[Metallurgy._number_text(float(range_percent[0]` |
| `dyeing_panel.basis.historical` | 史料の範囲 | `game/scripts/dyeing_view.gd:78` | 表示文 | なし |
| `dyeing_panel.basis.converted` | 史料からの読み替え | `game/scripts/dyeing_view.gd:79` | 表示文 | なし |
| `dyeing_panel.basis.provisional` | 暫定 | `game/scripts/dyeing_view.gd:80` | 表示文 | なし |
| `dyeing_panel.input.piece_grams` | 試験片 %s g | `game/scripts/dyeing_view.gd:349`<br>`game/scripts/dyeing_view.gd:713` | 表示文（`_build_operations`） | `%s` |
| `dyeing_panel.input.weeks` | 週数 | `game/scripts/dyeing_view.gd:352` | ラベル・本文（`_build_operations`） | なし |
| `dyeing_panel.weeks` | %d 週 | `game/scripts/dyeing_view.gd:474`<br>`game/scripts/dyeing_view.gd:714`<br>`game/scripts/dyeing_view.gd:1092` | 選択肢（`_render_weeks`） | `%d` ← `int(weeks)` |
| `dyeing_panel.state_separator` | ・ | `game/scripts/research_notebook.gd:2083` | 表示文（`dye_cloth_state`） | なし |
| `dyeing_panel.list_separator` | 、 | `game/scripts/dyeing_view.gd:1152`<br>`game/scripts/dyeing_view.gd:1195`<br>`game/scripts/dyeing_view.gd:1246`<br>`game/scripts/research_notebook.gd:2099` | 表示文（`_conditions`） | なし |
| `dyeing_panel.result.pair` | %s：%s | `game/scripts/dyeing_view.gd:1107`<br>`game/scripts/research_notebook.gd:2087` | 表示文（`_render_event`） | `%s`, `%s` ← `[name, View.dye_cloth_state(str(cloth.get("fibre", "")), bool(cloth.get("oiled", false)), mordant, "")]` |
| `dyeing_panel.result.colour` | 色：%s（%s） | `game/scripts/research_notebook.gd:2071` | 表示文（`dye_colour_line`） | `%s`, `%s` ← `[word, dye_citation(shade.source, shade.get("locator"))]` |
| `dyeing_panel.result.colour_unsourced` | 色：%s | `game/scripts/research_notebook.gd:2069` | 表示文（`dye_colour_line`） | `%s` ← `word` |
| `dyeing_panel.result.brightened` | （艶出し後） | `game/scripts/research_notebook.gd:2073` | 表示文（`dye_colour_line`） | なし |
| `dyeing_panel.shade.pale_brown_drab_stain` | 淡い茶色のくすんだ染み | `game/scripts/research_notebook.gd:1997` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.fugitive_orange_brown` | すぐ褪せる橙がかった茶色 | `game/scripts/research_notebook.gd:1998` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.brownish_red` | 茶色がかった赤 | `game/scripts/research_notebook.gd:1999` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.brighter_brownish_red` | 明るめの茶色がかった赤 | `game/scripts/research_notebook.gd:2000` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.very_bluish_red` | とても青みの強い赤 | `game/scripts/research_notebook.gd:2001` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.poor_dull_red` | 冴えないくすんだ赤 | `game/scripts/research_notebook.gd:2002` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.dark_brown` | 濃い茶色 | `game/scripts/research_notebook.gd:2003` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.purplish_brown` | 紫がかった茶色 | `game/scripts/research_notebook.gd:2004` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.hardly_dyed` | ほとんど染まらない | `game/scripts/research_notebook.gd:2005` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.red_before_clearing` | 仕上げ前の赤 | `game/scripts/research_notebook.gd:2006` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.turkey_red` | トルコ赤 | `game/scripts/research_notebook.gd:2007` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.turkey_red_brilliant` | はるかに鮮やかなトルコ赤 | `game/scripts/research_notebook.gd:2008` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.purple_or_lilac` | 紫かライラック色 | `game/scripts/research_notebook.gd:2009` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.shade.not_described` | 史料に記述なし | `game/scripts/research_notebook.gd:2010` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.bath.oil_emulsion` | 油の乳濁液 | `game/scripts/research_notebook.gd:2013` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.bath.mordant` | 媒染の液 | `game/scripts/research_notebook.gd:2013` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.bath.dye_bath` | 染浴 | `game/scripts/research_notebook.gd:2014` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.bath.soap` | 石けんの液 | `game/scripts/research_notebook.gd:2014` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.bath.waste` | 廃液 | `game/scripts/research_notebook.gd:2014` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.bath.coloured` | 色が残っている | `game/scripts/research_notebook.gd:2096` | 表示文（`dye_bath_line`） | なし |
| `dyeing_panel.bath.clear` | 色はほとんど残っていない | `game/scripts/research_notebook.gd:2096` | 表示文（`dye_bath_line`） | なし |
| `dyeing_panel.bath.root_residue` | 根の残りがある | `game/scripts/research_notebook.gd:2098` | 表示文（`dye_bath_line`） | なし |
| `dyeing_panel.test.light` | 光 | `game/scripts/research_notebook.gd:2016`<br>`game/scripts/saved_text.gd:433` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.test.washing` | 洗濯 | `game/scripts/research_notebook.gd:2016`<br>`game/scripts/saved_text.gd:433` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.test.rubbing` | 摩擦 | `game/scripts/research_notebook.gd:2016`<br>`game/scripts/saved_text.gd:433` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.light_fugitive` | 光ですぐ褪せる | `game/scripts/research_notebook.gd:2018` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.light_fast` | 光に強い | `game/scripts/research_notebook.gd:2019` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.fast_to_milling_with_soap` | 石けんの縮絨に強い | `game/scripts/research_notebook.gd:2020` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.fast_to_boiling_soap` | 煮た石けん液に強い | `game/scripts/research_notebook.gd:2021` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.bluer_by_milling` | 縮絨で青みになる | `game/scripts/research_notebook.gd:2022` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.prone_to_rub` | こすると色が移りやすい | `game/scripts/research_notebook.gd:2023` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.fast_to_boiling_alkali` | 煮たアルカリに強い | `game/scripts/research_notebook.gd:2024` | 表示文（`salt_cell_lines`） | なし |
| `dyeing_panel.statement.none` | 史料に記述なし | `game/scripts/research_notebook.gd:2111` | 表示文（`dye_fastness_lines`） | なし |
| `dyeing_panel.statement.other_conditions` | 史料の条件と違うため、記述はありません。 | `game/scripts/research_notebook.gd:2106` | 表示文（`dye_fastness_lines`） | なし |
| `dyeing_panel.result.fastness` | %s：%s（%s） | `game/scripts/research_notebook.gd:2109` | 表示文（`dye_fastness_lines`） | `%s`, `%s`, `%s` ← `[test, _dye_word(DYE_STATEMENTS, str(statement.get("code", ""))), dye_citation(statement.get("source"), statement.get("locator"))]` |
| `dyeing_panel.note.test_result` | 試験の結果は史料の記述です。この実験で測った値ではありません。 | `game/scripts/dyeing_view.gd:1314`<br>`game/scripts/research_notebook.gd:2127` | 表示文（`_render_results`） | なし |
| `dyeing_panel.reference.title` | 参照の色（論文の条件） | `game/scripts/dyeing_view.gd:1239` | 表示文（`_render_references`） | なし |
| `dyeing_panel.reference.lab` | L* %s　a* %s　b* %s | `game/scripts/dyeing_view.gd:1170` | 表示文（`_render_colour`） | `%s`, `%s`, `%s` |
| `dyeing_panel.reference.lch` | L* %s　C* %s　h %s | `game/scripts/dyeing_view.gd:1170` | 表示文（`_render_colour`） | `%s`, `%s`, `%s` |
| `dyeing_panel.reference.conditions` | 条件：%s | `game/scripts/dyeing_view.gd:1152` | 表示文（`_conditions`） | `%s` ← `tr("dyeing_panel.list_separator").join(PackedStringArray(parts))` |
| `dyeing_panel.reference.pre_mordant` | 先媒染 | `game/scripts/dyeing_view.gd:82` | 表示文 | なし |
| `dyeing_panel.reference.in_dye_bath` | 同浴 | `game/scripts/dyeing_view.gd:82` | 表示文 | なし |
| `dyeing_panel.reference.illuminant_observer` | %s・%d° | `game/scripts/dyeing_view.gd:1147` | 表示文（`_conditions`） | `%s`, `%d` ← `[illuminant, observer]` |
| `dyeing_panel.reference.ph` | pH %s | `game/scripts/dyeing_view.gd:1149` | 表示文（`_conditions`） | `%s` |
| `dyeing_panel.reference.temperature` | %s ℃ | `game/scripts/dyeing_view.gd:1151` | 表示文（`_conditions`） | `%s` ← `tr("dyeing_panel.list_separator").join(PackedStringArray(parts))` |
| `dyeing_panel.reference.source` | 出典：%s（%s） | `game/scripts/dyeing_view.gd:1215` | ラベル・本文（`_render_source`） | `%s`, `%s` ← `[str(paper.get("attribution", "")), str(paper.get("licence", ""))]` |
| `dyeing_panel.reference.none` | 色の測定なし | `game/scripts/dyeing_view.gd:1242` | 表示文（`_render_references`） | なし |
| `dyeing_panel.reference.unoiled` | 油を使わない明礬の木綿の測定はあります（%s）。 | `game/scripts/dyeing_view.gd:1246` | 表示文（`_render_references`） | `%s` ← `tr("dyeing_panel.list_separator").join(PackedStringArray(papers))` |
| `dyeing_panel.reference.standards` | %s（%s） | `game/scripts/dyeing_view.gd:1196` | 表示文（`_render_grade`） | `%s`, `%s` ← `[tr(View.DYE_TESTS[test]` |
| `dyeing_panel.reference.grade` | %s %s 級 | `game/scripts/dyeing_view.gd:1190` | 表示文（`_render_grade`） | `%s`, `%s` ← `[tr(GRADES[str(item.item)]` |
| `dyeing_panel.grade.change` | 変退色 | `game/scripts/dyeing_view.gd:93` | 表示文 | なし |
| `dyeing_panel.grade.staining` | 汚染 | `game/scripts/dyeing_view.gd:94` | 表示文 | なし |
| `dyeing_panel.grade.change_after_5_washes` | 5 回洗った後の変退色 | `game/scripts/dyeing_view.gd:95` | 表示文 | なし |
| `dyeing_panel.grade.staining_after_5_washes` | 5 回洗った後の汚染 | `game/scripts/dyeing_view.gd:96` | 表示文 | なし |
| `dyeing_panel.grade.wet` | 湿式 | `game/scripts/dyeing_view.gd:97` | 表示文 | なし |
| `dyeing_panel.grade.dry` | 乾式 | `game/scripts/dyeing_view.gd:98` | 表示文 | なし |
| `dyeing_panel.grade.staining_cotton` | 木綿への汚染 | `game/scripts/dyeing_view.gd:99` | 表示文 | なし |
| `dyeing_panel.grade.staining_wool` | 羊毛への汚染 | `game/scripts/dyeing_view.gd:100` | 表示文 | なし |
| `dyeing_panel.refusal.short` | 材料が足りません。 | `game/scripts/dyeing_view.gd:31` | 表示文 | なし |
| `dyeing_panel.refusal.piece_size` | 試験片の量が扱える範囲の外です。 | `game/scripts/dyeing_view.gd:32` | 表示文 | なし |
| `dyeing_panel.refusal.no_cloth` | 布がありません。 | `game/scripts/dyeing_view.gd:33` | 表示文 | なし |
| `dyeing_panel.refusal.not_a_recipe` | この組み合わせは、史料の手順にありません。 | `game/scripts/dyeing_view.gd:34` | 表示文 | なし |
| `dyeing_panel.refusal.oil_only_cotton` | 油を引くのは木綿だけです。 | `game/scripts/dyeing_view.gd:35` | 表示文 | なし |
| `dyeing_panel.refusal.already_oiled` | この布にはもう油を引いています。 | `game/scripts/dyeing_view.gd:36` | 表示文 | なし |
| `dyeing_panel.refusal.already_mordanted` | この布はもう媒染しています。 | `game/scripts/dyeing_view.gd:37` | 表示文 | なし |
| `dyeing_panel.refusal.already_dyed` | この布はもう染めています。 | `game/scripts/dyeing_view.gd:38` | 表示文 | なし |
| `dyeing_panel.refusal.not_dyed` | まだ染めていない布です。 | `game/scripts/dyeing_view.gd:39` | 表示文 | なし |
| `dyeing_panel.refusal.mordant_range` | 媒染の量が手順の範囲の外です。 | `game/scripts/dyeing_view.gd:40` | 表示文 | なし |
| `dyeing_panel.refusal.mordant_not_for_this_dye` | この媒染の量は、この染料の手順の範囲の外です。 | `game/scripts/dyeing_view.gd:41` | 表示文 | なし |
| `dyeing_panel.refusal.dye_range` | 染料の量が手順の範囲の外です。 | `game/scripts/dyeing_view.gd:42` | 表示文 | なし |
| `dyeing_panel.refusal.lime_range` | 石灰の量が手順の範囲の外です。 | `game/scripts/dyeing_view.gd:43` | 表示文 | なし |
| `dyeing_panel.refusal.lime_required` | この手順では石灰が要ります。 | `game/scripts/dyeing_view.gd:44` | 表示文 | なし |
| `dyeing_panel.refusal.temperature_variant` | この手順では低い温度で染められません。 | `game/scripts/dyeing_view.gd:45` | 表示文 | なし |
| `dyeing_panel.refusal.soap_not_in_recipe` | この手順には石けんの仕上げがありません。 | `game/scripts/dyeing_view.gd:46` | 表示文 | なし |
| `dyeing_panel.refusal.already_soaped` | この布はもう石けんで仕上げています。 | `game/scripts/dyeing_view.gd:47` | 表示文 | なし |
| `dyeing_panel.refusal.weeks` | 光の試験は 1・2・4 週から選んでください。 | `game/scripts/dyeing_view.gd:48` | 表示文 | なし |
| `dyeing_panel.refusal.tested` | 試験に使った布は、ほかの工程に使えません。 | `game/scripts/dyeing_view.gd:49` | 表示文 | なし |
| `dyeing_panel.refusal.occupied` | この器具は使用中です。 | `game/scripts/dyeing_view.gd:50` | 表示文 | なし |
| `dyeing_panel.refusal.nothing_to_see` | 見るものがありません。 | `game/scripts/dyeing_view.gd:51` | 表示文 | なし |
| `dyeing_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/dyeing_view.gd:52` | 表示文 | なし |
| `dyeing_panel.note.historical` | 布の色と堅牢度は史料の記述です。 | `game/scripts/dyeing_view.gd:102` | 表示文 | なし |
| `dyeing_panel.note.reference` | 参照の色は、論文の条件で測った値です（この実験の値ではありません）。 | `game/scripts/dyeing_view.gd:102` | 表示文 | なし |
| `dyeing_panel.note.uptake` | 色素が布に付く割合は暫定の値です。 | `game/scripts/dyeing_view.gd:102` | 表示文 | なし |

## elec_panel

画面・部品：elec_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `elec_panel.title` | 電気の実験 | `game/scripts/elec_panel.gd:245`<br>`game/scripts/elec_panel.gd:1067`<br>`game/scripts/elec_panel.gd:1067`<br>`game/scripts/lab_bench.gd:295`<br>`game/scripts/salt_cell_view.gd:1042`<br>`game/scripts/saved_text.gd:45`<br>`game/scripts/saved_text.gd:48` | ラベル・本文（`_ready`） | なし |
| `elec_panel.tab.battery` | 電池 | `game/scripts/elec_panel.gd:246`<br>`game/scripts/research_notebook.gd:1770`<br>`game/scripts/saved_text.gd:325` | ボタン（`_ready`） | なし |
| `elec_panel.tab.electrolysis` | 電気分解 | `game/scripts/elec_panel.gd:249`<br>`game/scripts/research_notebook.gd:1771` | ボタン（`_ready`） | なし |
| `elec_panel.name.zinc_plate` | 亜鉛の板 | `game/scripts/elec_panel.gd:23`<br>`game/scripts/research_notebook.gd:1750` | 表示文 | なし |
| `elec_panel.name.copper_plate` | 銅の板 | `game/scripts/elec_panel.gd:24`<br>`game/scripts/research_notebook.gd:1751` | 表示文 | なし |
| `elec_panel.name.platinum_strip` | 白金の細板 | `game/scripts/elec_panel.gd:25`<br>`game/scripts/research_notebook.gd:1752` | 表示文 | なし |
| `elec_panel.name.graphite_rod` | 黒鉛の棒 | `game/scripts/elec_panel.gd:26`<br>`game/scripts/research_notebook.gd:1753` | 表示文 | なし |
| `elec_panel.name.cuso4_1m` | 硫酸銅の液（1 mol/kg） | `game/scripts/elec_panel.gd:27`<br>`game/scripts/research_notebook.gd:1754` | 表示文 | なし |
| `elec_panel.name.cuso4_05m` | 硫酸銅の液（0.5 mol/kg） | `game/scripts/elec_panel.gd:28`<br>`game/scripts/research_notebook.gd:1755` | 表示文 | なし |
| `elec_panel.name.cuso4_005m` | 硫酸銅の液（0.05 mol/kg） | `game/scripts/elec_panel.gd:29`<br>`game/scripts/research_notebook.gd:1756` | 表示文 | なし |
| `elec_panel.name.znso4_1m` | 硫酸亜鉛の液（1 mol/kg） | `game/scripts/elec_panel.gd:30`<br>`game/scripts/research_notebook.gd:1757` | 表示文 | なし |
| `elec_panel.name.h2so4_1m` | 薄い硫酸（1 mol/kg） | `game/scripts/elec_panel.gd:31`<br>`game/scripts/research_notebook.gd:1758` | 表示文 | なし |
| `elec_panel.name.na2so4_05m` | 硫酸ナトリウムの液（0.5 mol/kg） | `game/scripts/elec_panel.gd:32`<br>`game/scripts/research_notebook.gd:1759` | 表示文 | なし |
| `elec_panel.name.k2so4_05m` | 硫酸カリウムの液（0.5 mol/kg） | `game/scripts/elec_panel.gd:33`<br>`game/scripts/research_notebook.gd:1760` | 表示文 | なし |
| `elec_panel.name.kcl_1m` | 塩化カリウムの液（1 mol/kg） | `game/scripts/elec_panel.gd:34`<br>`game/scripts/research_notebook.gd:1761` | 表示文 | なし |
| `elec_panel.name.water` | 水 | `game/scripts/elec_panel.gd:35`<br>`game/scripts/research_notebook.gd:1762` | 表示文 | なし |
| `elec_panel.name.chalcanthite` | 胆礬（硫酸銅の結晶） | `game/scripts/elec_panel.gd:36`<br>`game/scripts/research_notebook.gd:1763` | 表示文 | なし |
| `elec_panel.name.goslarite` | 皓礬（硫酸亜鉛の結晶） | `game/scripts/elec_panel.gd:37`<br>`game/scripts/research_notebook.gd:1764` | 表示文 | なし |
| `elec_panel.name.prepared_copper_sulfate` | つくった硫酸銅の液 | `game/scripts/elec_panel.gd:65` | 表示文 | なし |
| `elec_panel.name.prepared_zinc_sulfate` | つくった硫酸亜鉛の液 | `game/scripts/elec_panel.gd:66` | 表示文 | なし |
| `elec_panel.name.used_zinc_plate` | 使った亜鉛の板 | `game/scripts/elec_panel.gd:59` | 表示文 | なし |
| `elec_panel.name.used_copper_plate` | 使った銅の板 | `game/scripts/elec_panel.gd:60` | 表示文 | なし |
| `elec_panel.name.used_platinum_strip` | 使った白金の細板 | `game/scripts/elec_panel.gd:61` | 表示文 | なし |
| `elec_panel.name.used_graphite_rod` | 使った黒鉛の棒 | `game/scripts/elec_panel.gd:62` | 表示文 | なし |
| `elec_panel.name.used_liquid` | 使った液 | `game/scripts/elec_panel.gd:199`<br>`game/scripts/research_notebook.gd:1776` | 表示文（`lot_name`） | なし |
| `elec_panel.instrument_section` | 器具 | `game/scripts/elec_panel.gd:431` | ラベル・本文（`_build_samples`） | なし |
| `elec_panel.calibrate` | 校正する | `game/scripts/elec_panel.gd:94`<br>`game/scripts/elec_panel.gd:441`<br>`game/scripts/saved_text.gd:137` | 表示文 | なし |
| `elec_panel.instrument.voltmeter` | 電圧計 | `game/scripts/elec_panel.gd:52`<br>`game/scripts/research_notebook.gd:2215` | 表示文 | なし |
| `elec_panel.instrument.ammeter` | 電流計 | `game/scripts/elec_panel.gd:53`<br>`game/scripts/research_notebook.gd:2216` | 表示文 | なし |
| `elec_panel.instrument.balance` | 天秤 | `game/scripts/elec_panel.gd:54`<br>`game/scripts/research_notebook.gd:2217` | 表示文 | なし |
| `elec_panel.instrument.thermometer` | 温度計 | `game/scripts/elec_panel.gd:55`<br>`game/scripts/research_notebook.gd:2218` | 表示文 | なし |
| `elec_panel.instrument.gas_burette` | 気体のビュレット | `game/scripts/elec_panel.gd:56`<br>`game/scripts/research_notebook.gd:2219` | 表示文 | なし |
| `elec_panel.prepare_solution` | 液をつくる | `game/scripts/elec_panel.gd:83`<br>`game/scripts/elec_panel.gd:391`<br>`game/scripts/elec_panel.gd:453`<br>`game/scripts/research_notebook.gd:1122`<br>`game/scripts/saved_text.gd:127` | 表示文 | なし |
| `elec_panel.assemble_daniell` | ダニエル電池を組む | `game/scripts/elec_panel.gd:84`<br>`game/scripts/elec_panel.gd:461`<br>`game/scripts/research_notebook.gd:1123`<br>`game/scripts/saved_text.gd:128` | 表示文 | なし |
| `elec_panel.assemble_electrolysis` | 電気分解の槽を組む | `game/scripts/elec_panel.gd:85`<br>`game/scripts/elec_panel.gd:478`<br>`game/scripts/research_notebook.gd:1124`<br>`game/scripts/saved_text.gd:129` | 表示文 | なし |
| `elec_panel.measure_voltage` | 電池の電圧を測る | `game/scripts/elec_panel.gd:86`<br>`game/scripts/elec_panel.gd:462`<br>`game/scripts/research_notebook.gd:1125`<br>`game/scripts/saved_text.gd:130` | 表示文 | なし |
| `elec_panel.discharge` | 電池で電流を流す | `game/scripts/elec_panel.gd:87`<br>`game/scripts/elec_panel.gd:466`<br>`game/scripts/research_notebook.gd:1126`<br>`game/scripts/saved_text.gd:131` | 表示文 | なし |
| `elec_panel.electrolyze_battery` | 電池で電気分解する | `game/scripts/elec_panel.gd:88`<br>`game/scripts/elec_panel.gd:487`<br>`game/scripts/research_notebook.gd:1127`<br>`game/scripts/saved_text.gd:132` | 表示文 | なし |
| `elec_panel.electrolyze_supply` | 電源で電気分解する | `game/scripts/elec_panel.gd:89`<br>`game/scripts/elec_panel.gd:492`<br>`game/scripts/research_notebook.gd:1128`<br>`game/scripts/saved_text.gd:133` | 表示文 | なし |
| `elec_panel.weigh_electrodes` | 電極を量る | `game/scripts/elec_panel.gd:90`<br>`game/scripts/elec_panel.gd:471`<br>`game/scripts/elec_panel.gd:500`<br>`game/scripts/research_notebook.gd:1129`<br>`game/scripts/salt_cell_view.gd:91`<br>`game/scripts/salt_cell_view.gd:328`<br>`game/scripts/saved_text.gd:134`<br>`game/scripts/saved_text.gd:152` | 表示文 | なし |
| `elec_panel.measure_gas` | 気体の量を測る | `game/scripts/elec_panel.gd:91`<br>`game/scripts/elec_panel.gd:501`<br>`game/scripts/research_notebook.gd:1130`<br>`game/scripts/saved_text.gd:135` | 表示文 | なし |
| `elec_panel.disassemble` | 槽をばらす | `game/scripts/elec_panel.gd:92`<br>`game/scripts/elec_panel.gd:473`<br>`game/scripts/elec_panel.gd:503`<br>`game/scripts/research_notebook.gd:1131`<br>`game/scripts/salt_cell_view.gd:88`<br>`game/scripts/salt_cell_view.gd:313`<br>`game/scripts/saved_text.gd:136`<br>`game/scripts/saved_text.gd:149` | 表示文 | なし |
| `elec_panel.input.minutes` | 時間 %s 分 | `game/scripts/elec_panel.gd:464`<br>`game/scripts/elec_panel.gd:486`<br>`game/scripts/elec_panel.gd:491`<br>`game/scripts/elec_panel.gd:766`<br>`game/scripts/elec_panel.gd:771`<br>`game/scripts/elec_panel.gd:774`<br>`game/scripts/high_pressure_panel.gd:809`<br>`game/scripts/high_pressure_panel.gd:1152`<br>`game/scripts/resin_view.gd:516`<br>`game/scripts/resin_view.gd:815`<br>`game/scripts/rubber_view.gd:484`<br>`game/scripts/rubber_view.gd:697` | 表示文（`_build_operations`） | `%s` |
| `elec_panel.input.resistance` | つなぐ抵抗 %s Ω | `game/scripts/elec_panel.gd:465`<br>`game/scripts/elec_panel.gd:767` | 表示文（`_build_operations`） | `%s` |
| `elec_panel.input.battery_count` | 電池の数 %d | `game/scripts/elec_panel.gd:480`<br>`game/scripts/elec_panel.gd:769` | 表示文（`_build_operations`） | `%d` |
| `elec_panel.input.current` | 電流 %s A | `game/scripts/elec_panel.gd:490`<br>`game/scripts/elec_panel.gd:773` | 表示文（`_build_operations`） | `%s` |
| `elec_panel.wiring.series` | 直列 | `game/scripts/elec_panel.gd:484`<br>`game/scripts/elec_panel.gd:770` | 選択肢（`_build_operations`） | なし |
| `elec_panel.wiring.parallel` | 並列 | `game/scripts/elec_panel.gd:485`<br>`game/scripts/elec_panel.gd:770` | 選択肢（`_build_operations`） | なし |
| `elec_panel.source.supply` | 電源 | `game/scripts/saved_text.gd:325` | 表示文 | なし |
| `elec_panel.note.power_supply` | 電源は、決めた電流を流し続ける装置として計算しています。発電機と配線は、のちの研究で扱います。 | `game/scripts/elec_panel.gd:494` | ラベル・本文（`_build_operations`） | なし |
| `elec_panel.note.uncalibrated_meters` | 電圧計と電流計は、校正するまで少しずれた値を示します。 | `game/scripts/elec_panel.gd:442` | ラベル・本文（`_build_samples`） | なし |
| `elec_panel.reading.voltage` | 電圧 %s V | `game/scripts/elec_panel.gd:1047`<br>`game/scripts/elec_panel.gd:1085`<br>`game/scripts/salt_cell_view.gd:979` | 操作結果の表示（`_render_run_readings`） | `%s` ← `_measure_text(run.voltage` |
| `elec_panel.reading.current` | 電流 %s A | `game/scripts/elec_panel.gd:1049`<br>`game/scripts/salt_cell_view.gd:981` | 操作結果の表示（`_render_run_readings`） | `%s` ← `_measure_text(run.current` |
| `elec_panel.reading.charge` | 流した電気の量 %s C | `game/scripts/elec_panel.gd:1051`<br>`game/scripts/research_notebook.gd:1968`<br>`game/scripts/salt_cell_view.gd:983` | 操作結果の表示（`_render_run_readings`） | `%s` ← `View.significant(float(run.charge_c)` |
| `elec_panel.reading.balance` | 天秤 %s g | `game/scripts/dyeing_view.gd:1096`<br>`game/scripts/elec_panel.gd:1103`<br>`game/scripts/high_pressure_panel.gd:1606`<br>`game/scripts/high_pressure_panel.gd:1608`<br>`game/scripts/nitric_view.gd:262`<br>`game/scripts/organic_panel.gd:1113`<br>`game/scripts/rayon_view.gd:248`<br>`game/scripts/resin_view.gd:289`<br>`game/scripts/rubber_view.gd:241`<br>`game/scripts/salt_cell_view.gd:955` | 表示文（`_render_event`） | `%s` ← `Readings._measure_text(balance` |
| `elec_panel.reading.gas` | 気体 %s mL（%s ℃、%s kPa） | `game/scripts/elec_panel.gd:1098` | 操作結果の表示（`_render_batch`） | `%s`, `%s`, `%s` ← `[vol, temp, kpa]` |
| `elec_panel.reading.temperature` | 液の温度 %s ℃ | `game/scripts/elec_panel.gd:1053` | 操作結果の表示（`_render_run_readings`） | `%s` ← `_temp_text(run.temperature)` |
| `elec_panel.obs.silvery_white_metal` | 銀白色の金属 | `game/scripts/research_notebook.gd:1446` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.red_brown_metal` | 赤褐色の金属 | `game/scripts/research_notebook.gd:1447` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.blue_gray_metal` | 青みがかった灰色の金属 | `game/scripts/research_notebook.gd:1448` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.dull_black_rod` | つやのない黒い棒 | `game/scripts/research_notebook.gd:1449` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.deep_blue_liquid` | 濃い青の液 | `game/scripts/research_notebook.gd:1450` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.pale_blue_liquid` | 薄い青の液 | `game/scripts/research_notebook.gd:1451` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.colorless_liquid` | 無色の液 | `game/scripts/research_notebook.gd:1452` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.blue_crystals` | 青い結晶 | `game/scripts/research_notebook.gd:1453` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.white_crystals` | 白い結晶 | `game/scripts/research_notebook.gd:1454` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.colorless_gas` | 無色の気体 | `game/scripts/research_notebook.gd:1455` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.gas_none` | 泡は出ていない | `game/scripts/research_notebook.gd:1458` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.gas_gentle` | 静かに泡が出る | `game/scripts/research_notebook.gd:1459` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.gas_brisk` | さかんに泡が出る | `game/scripts/research_notebook.gd:1460` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.gas_vigorous` | 激しく泡が出る | `game/scripts/research_notebook.gd:1461` | 表示文（`soap_observation_text`） | なし |
| `elec_panel.obs.catholyte` | 陰極の側の液 | `game/scripts/elec_panel.gd:411`<br>`game/scripts/research_notebook.gd:1477` | 表示文（`_build_samples`） | なし |
| `elec_panel.obs.anolyte` | 陽極の側の液 | `game/scripts/elec_panel.gd:408`<br>`game/scripts/research_notebook.gd:1478` | 表示文（`_build_samples`） | なし |
| `elec_panel.obs.anode` | 陽極 | `game/scripts/elec_panel.gd:402`<br>`game/scripts/elec_panel.gd:418`<br>`game/scripts/research_notebook.gd:1479`<br>`game/scripts/research_notebook.gd:1774` | 表示文（`_build_samples`） | なし |
| `elec_panel.obs.cathode` | 陰極 | `game/scripts/elec_panel.gd:405`<br>`game/scripts/elec_panel.gd:421`<br>`game/scripts/research_notebook.gd:1480`<br>`game/scripts/research_notebook.gd:1775` | 表示文（`_build_samples`） | なし |
| `elec_panel.obs.cathode_gas` | 陰極の気体 | `game/scripts/elec_panel.gd:201`<br>`game/scripts/research_notebook.gd:1481`<br>`game/scripts/research_notebook.gd:1772` | 表示文（`lot_name`） | なし |
| `elec_panel.obs.anode_gas` | 陽極の気体 | `game/scripts/elec_panel.gd:203`<br>`game/scripts/research_notebook.gd:1482`<br>`game/scripts/research_notebook.gd:1773` | 表示文（`lot_name`） | なし |
| `elec_panel.obs.fresh_copper_deposit` | 陰極に新しい銅が付いた | `game/scripts/research_notebook.gd:1488` | 表示文（`elec_cell_lines`） | なし |
| `elec_panel.obs.depleted` | 電池が使い切られた | `game/scripts/research_notebook.gd:1490` | 表示文（`elec_cell_lines`） | なし |
| `elec_panel.refusal.short` | 材料が足りません。 | `game/scripts/elec_panel.gd:69` | 表示文 | なし |
| `elec_panel.refusal.temperature_range` | 温度は 0〜100 ℃ にしてください。 | `game/scripts/elec_panel.gd:70` | 表示文 | なし |
| `elec_panel.refusal.pressure_range` | 圧力は 50〜500 kPa にしてください。 | `game/scripts/elec_panel.gd:71` | 表示文 | なし |
| `elec_panel.refusal.concentration_range` | この液は濃すぎて、計算で扱えません（イオンの合計 5 mol/kg まで）。 | `game/scripts/elec_panel.gd:72` | 表示文 | なし |
| `elec_panel.refusal.unsupported_chloride` | 塩化物の液の電気分解は、塩素が出るため、まだ扱えません。 | `game/scripts/elec_panel.gd:73` | 表示文 | なし |
| `elec_panel.refusal.invalid_electrode` | この組み合わせの電極は使えません。 | `game/scripts/elec_panel.gd:74` | 表示文 | なし |
| `elec_panel.refusal.invalid_electrolyte` | この液は、この槽では使えません。 | `game/scripts/elec_panel.gd:75` | 表示文 | なし |
| `elec_panel.refusal.invalid_circuit` | 回路がつながっていません。 | `game/scripts/elec_panel.gd:76` | 表示文 | なし |
| `elec_panel.refusal.current_limit` | この電流は、器具の扱える範囲を超えています。 | `game/scripts/elec_panel.gd:77` | 表示文 | なし |
| `elec_panel.refusal.occupied_or_collector` | この器具は使用中です。 | `game/scripts/elec_panel.gd:78` | 表示文 | なし |
| `elec_panel.refusal.invalid_setting` | 設定を確かめてください。 | `game/scripts/elec_panel.gd:79` | 表示文 | なし |
| `elec_panel.refusal.unknown_mode` | この方法は扱えません。 | `game/scripts/elec_panel.gd:80` | 表示文 | なし |
| `elec_panel.note.exchange_current` | 電極の反応の速さ（交換電流密度）は、出典が見つかるまでの暫定の値です。 | `game/scripts/elec_panel.gd:1123` | 操作結果の表示（`_render_batch`） | なし |
| `elec_panel.note.viscosity` | 濃い硫酸銅・硫酸亜鉛の液の粘りは近似です。 | `game/scripts/elec_panel.gd:1125` | 操作結果の表示（`_render_batch`） | なし |
| `elec_panel.note.heat_capacity` | 液と気体の熱容量は、温度の範囲で一定として計算しています。 | `game/scripts/elec_panel.gd:1127` | 操作結果の表示（`_render_batch`） | なし |
| `elec_panel.predict_emf` | 予測する起電力 %s V | `game/scripts/elec_panel.gd:554` | 表示文（`_study_spec`） | `%s` ← `("` |
| `elec_panel.result_group` | %s（第 %d 日） | `game/scripts/dyeing_view.gd:1288`<br>`game/scripts/elec_panel.gd:1078`<br>`game/scripts/high_pressure_panel.gd:1654`<br>`game/scripts/nitric_view.gd:1135`<br>`game/scripts/organic_panel.gd:1044`<br>`game/scripts/petroleum_lab_panel.gd:1318`<br>`game/scripts/rayon_view.gd:1239`<br>`game/scripts/resin_view.gd:1228`<br>`game/scripts/rubber_view.gd:1066`<br>`game/scripts/salt_cell_view.gd:1050` | 表示文（`_batch_heading`） | `%s`, `%d` ← `[work_name, day]` |
| `elec_panel.prepare_solvent` | 溶かす水 | `game/scripts/elec_panel.gd:392` | 表示文（`_build_samples`） | なし |
| `elec_panel.prepare_salt` | 溶かす結晶 | `game/scripts/elec_panel.gd:395` | 表示文（`_build_samples`） | なし |
| `elec_panel.bath_liquid` | 槽の液 | `game/scripts/elec_panel.gd:424` | 表示文（`_build_samples`） | なし |

## facility

画面・部品：施設（工程の配置・運転条件・計算結果）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `facility.overlays.normal` | 通常 | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.overlays.flow` | 物質流 | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.overlays.temperature` | 温度 | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.overlays.energy` | エネルギー | `game/scripts/facility.gd:12` | 表示文（`OVERLAYS`） | なし |
| `facility.build_ui.label` | 施設 | `game/scripts/facility.gd:60` | 表示文（`_build_ui`） | なし |
| `facility.build_ui.button` | アンモニアの回収 | `game/scripts/facility.gd:64`<br>`game/scripts/saved_text.gd:38`<br>`game/scripts/saved_text.gd:39` | ボタン（`_build_ui`） | なし |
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
| `factory_operation.status.stopped_funds` | 資金不足で停止中 | `game/scripts/mine_panel.gd:28`<br>`game/scripts/petroleum_panel.gd:23`<br>`game/scripts/regional_inventory.gd:38`<br>`game/scripts/regional_inventory.gd:139` | 表示文 | なし |
| `factory_operation.status.paused` | 休止中 | `game/scripts/mine_panel.gd:27`<br>`game/scripts/petroleum_panel.gd:22`<br>`game/scripts/regional_inventory.gd:38` | 表示文 | なし |
| `factory_operation.status.reassembling` | 班を集め直し中 | `game/scripts/mine_panel.gd:28`<br>`game/scripts/petroleum_panel.gd:23`<br>`game/scripts/regional_inventory.gd:38` | 表示文 | なし |
| `factory_operation.reason.water` | %s を取れません。水源の水が、1 日に取れる量に足りません。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.unavailable` | %s の調達先に、もう原料がありません。別の調達先を調べてください。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.deposit` | %s の鉱床の残りが、1 日分に足りません。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.freight_capacity` | %s を運ぶ道の容量が足りません。 | `game/scripts/mine_panel.gd:367`<br>`game/scripts/regional_inventory.gd:40` | 表示文（`reason_lines`） | `%s` ← `item_name(str(item.get("cargo"` |
| `factory_operation.reason.purchase_funds` | %s を買う資金が足りません。 | `game/scripts/planet.gd:439`<br>`game/scripts/regional_inventory.gd:40` | 表示文（`notice_lines`） | `%s` ← `[str(notice.cargo_label), region_name(int(notice.region))]` |
| `factory_operation.reason.in_transit_day` | %s を運んでいます（第 %d 日に届きます）。 | `game/scripts/regional_inventory.gd:1682` | 表示文（`reason_text`） | `%s`, `%d` ← `[material, int(reason.arrival_day)]` |
| `factory_operation.reason.in_transit` | %s を運んでいます。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.outside_cap` | 外から %s を買える量を今年の分まで使ったため、止まっています。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.operating_funds` | 運転費と人件費を払う資金が足りないため、止まっています。資金が戻ると再開します。 | `game/scripts/mine_panel.gd:369`<br>`game/scripts/petroleum_panel.gd:314`<br>`game/scripts/regional_inventory.gd:40`<br>`game/scripts/regional_inventory.gd:1684`<br>`game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:78`<br>`game/scripts/works_panel.gd:86`<br>`game/scripts/works_panel.gd:103`<br>`game/scripts/works_panel.gd:123`<br>`game/scripts/works_panel.gd:130`<br>`game/scripts/works_panel.gd:135`<br>`game/scripts/works_panel.gd:138`<br>`game/scripts/works_panel.gd:139`<br>`game/scripts/works_panel.gd:1809` | 表示文（`reason_lines`） | なし |
| `factory_operation.reason.paused` | 班を解散しています。「再開」を押すと、%d 日後に運転を始めます。 | `game/scripts/mine_panel.gd:361`<br>`game/scripts/regional_inventory.gd:1665`<br>`game/scripts/works_panel.gd:1781` | 表示文（`reason_lines`） | `%d` ← `days` |
| `factory_operation.reason.reassembling` | 班を集め直しています。第 %d 日に運転を始めます。 | `game/scripts/mine_panel.gd:363`<br>`game/scripts/petroleum_panel.gd:316`<br>`game/scripts/regional_inventory.gd:1667`<br>`game/scripts/works_panel.gd:1783` | 表示文（`reason_lines`） | `%d` ← `int(item.get("reassembly_until"` |
| `factory_operation.button.pause` | 休止 | `game/scripts/mine_panel.gd:352`<br>`game/scripts/petroleum_panel.gd:388`<br>`game/scripts/petroleum_panel.gd:443`<br>`game/scripts/regional_inventory.gd:150`<br>`game/scripts/regional_inventory.gd:1708`<br>`game/scripts/works_panel.gd:1759` | ラベル・本文（`_render_mine`） | なし |
| `factory_operation.button.resume` | 再開 | `game/scripts/mine_panel.gd:352`<br>`game/scripts/petroleum_panel.gd:388`<br>`game/scripts/petroleum_panel.gd:443`<br>`game/scripts/regional_inventory.gd:150`<br>`game/scripts/regional_inventory.gd:1708`<br>`game/scripts/works_panel.gd:1759` | ラベル・本文（`_render_mine`） | なし |
| `factory_operation.button.cancel` | やめる | `game/scripts/regional_inventory.gd:1713`<br>`game/scripts/regional_inventory.gd:1898` | ラベル・本文（`confirm_factory_command`） | なし |
| `factory_operation.confirm.pause` | %s を休止します。班を解散し、人件費はかからなくなります。設備の維持費は払い続けます。 | `game/scripts/regional_inventory.gd:1711` | 確認ダイアログの本文（`confirm_factory_command`） | `%s` ← `[factory_name(factory), int(factory.get("reassembly_days", 0))]` |
| `factory_operation.confirm.resume` | %s を再開します。班を集め直すため、%d 日後に運転を始めます。 | `game/scripts/regional_inventory.gd:1711` | 確認ダイアログの本文（`confirm_factory_command`） | `%s`, `%d` ← `[factory_name(factory), int(factory.get("reassembly_days", 0))]` |
| `factory_operation.factory_name` | %sの工場（%s） | `game/scripts/regional_inventory.gd:1698`<br>`game/scripts/research_notebook.gd:1617` | 表示文（`factory_name`） | `%s`, `%s` ← `[method_name(str(factory.get("method_code", ""))), RegionWorkspace.region_name(shown_region())]` |
| `factory_operation.intake.heading` | 取水口 | `game/scripts/location_study.gd:863`<br>`game/scripts/location_study.gd:2323` | ラベル・本文（`_build_details`） | なし |
| `factory_operation.intake.option` | %s 東 %.2f km・南 %.2f km（流量 %s m³/日） | `game/scripts/location_study.gd:2219` | 表示文（`intake_text`） | `%s`, `%.2f`, `%.2f`, `%s` ← `[kind, float(intake.get("x_m", 0)) / 1000.0, float(intake.get("z_m", 0)) / 1000.0, flow_text]` |
| `factory_operation.intake.river` | 川 | `game/scripts/location_study.gd:187`<br>`game/scripts/location_study.gd:2217` | 表示文（`_choice_selection`） | なし |
| `factory_operation.intake.lake` | 湖 | `game/scripts/location_study.gd:187` | 表示文（`_choice_selection`） | なし |
| `factory_operation.intake.low_flow` | この取水口の流量は、工場が使う水の %s 倍しかありません。渇水期やほかの工場と取り合うと足りなくなるおそれがあります。 | `game/scripts/location_study.gd:2228` | 表示文（`intake_warning`） | `%s` ← `("` |
| `factory_operation.reason.arrived_today` | %s は今日届きました。明日から運転します。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.road_flooded` | %s を運ぶ道が、水の下になっています。 | `game/scripts/regional_inventory.gd:40` | 表示文 | `%s` |
| `factory_operation.reason.intake_salted` | 取水口が湖や海の水に近づき、淡水を取れなくなりました。 | `game/scripts/regional_inventory.gd:40`<br>`game/scripts/regional_inventory.gd:1691` | 表示文 | なし |
| `factory_operation.acid_supply.warehouse` | 硫酸：倉庫の硫酸を使います | `game/scripts/regional_inventory.gd:2072` | 表示文（`acid_supply_text`） | なし |
| `factory_operation.acid_supply.depot` | 硫酸：他の地域から届いた硫酸を使います | `game/scripts/regional_inventory.gd:2073` | 表示文（`acid_supply_text`） | なし |
| `factory_operation.acid_supply.merchant` | 硫酸：%s の商人から買います（%s 銀/kg） | `game/scripts/regional_inventory.gd:2078` | 表示文（`acid_supply_text`） | `%s`, `%s` ← `[city, unit]` |
| `factory_operation.keep_cinder` | 焼鉱を倉庫に残す | `game/scripts/regional_inventory.gd:1838` | ラベル・本文（`add_keep_cinder`） | なし |
| `factory_operation.keep_cinder_note` | 黄鉄鉱を焼いた後に残る焼鉱（酸化鉄）を、捨てずに倉庫に残します。製鉄の原料に使えます。 | `game/scripts/regional_inventory.gd:1842` | ラベル・本文（`add_keep_cinder`） | なし |
| `factory_operation.hcl_absorber.button` | 塩酸の吸収塔を付ける（建設費 %s 銀） | `game/scripts/regional_inventory.gd:1868` | ボタン（`add_hcl_absorber`） | `%s` ← `Bar.grouped(str(cost))` |
| `factory_operation.hcl_absorber.confirm` | 塩酸の吸収塔を付けます。建設費 %s 銀。よろしいですか？ | `game/scripts/regional_inventory.gd:1896` | 確認ダイアログの本文（`confirm_hcl_absorber`） | `%s` ← `Bar.grouped(str(cost))` |
| `factory_operation.hcl_absorber.ok` | 付ける | `game/scripts/regional_inventory.gd:1893`<br>`game/scripts/regional_inventory.gd:1897` | ダイアログの題（`confirm_hcl_absorber`） | なし |
| `factory_operation.hcl_absorber.attached` | 塩酸の吸収塔を付けました（%s 銀）。 | `game/scripts/regional_inventory.gd:1905` | 操作結果の表示（`confirm_hcl_absorber`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `factory_operation.hcl_absorber.water_rate` | 吸収塔の水 %s t/日 | `game/scripts/regional_inventory.gd:1878` | 表示文（`add_hcl_absorber`） | `%s` |
| `factory_operation.hcl_absorber.out_of_range` | 吸収塔の水は 0〜%s t/日 にしてください。 | `game/scripts/regional_inventory.gd:1918` | 操作結果の表示（`set_hcl_absorber_water`） | `%s` ← `WorksPanel.tonnes(max_water_t)` |
| `factory_operation.hcl_absorber.recovered` | 回収した塩酸 %s t/日（濃さ %s %%） | `game/scripts/regional_inventory.gd:1871` | ラベル・本文（`add_hcl_absorber`） | `%s`, `%s`, `%%` ← `[WorksPanel.tonnes(float(info.get("recovered_t_per_day", 0.0))), "%.1f" % float(info.get("hcl_percent", 0.0))]` |
| `factory_operation.hcl_absorber.emitted` | 大気へ出る塩化水素 %s kg/日（回収率 %s %%） | `game/scripts/regional_inventory.gd:1874` | ラベル・本文（`add_hcl_absorber`） | `%s`, `%s`, `%%` ← `["%.2f" % emitted_kg, "%.1f" % float(info.get("recovery_percent", 0.0))]` |
| `factory_operation.hcl_absorber.emitted_unequipped` | 大気へ出る塩化水素 %s kg/日 | `game/scripts/regional_inventory.gd:1864` | ラベル・本文（`add_hcl_absorber`） | `%s` ← `("` |
| `factory_operation.hcl_absorber.note` | 吸収塔の回収率は、水の量・冷やし方・接触の強さから計算しています。濃い塩酸の気液平衡は暫定です。 | `game/scripts/regional_inventory.gd:1885` | ラベル・本文（`add_hcl_absorber`） | なし |
| `factory_operation.nox.title` | 窒素の酸化物 | `game/scripts/regional_inventory.gd:716` | 表示文（`add_nox_choice`） | なし |
| `factory_operation.nox.pot` | 硝石の鍋 | `game/scripts/regional_inventory.gd:718` | 選択肢（`add_nox_choice`） | なし |
| `factory_operation.nox.ammonia` | アンモニアの酸化ガス | `game/scripts/regional_inventory.gd:719` | 選択肢（`add_nox_choice`） | なし |
| `factory_operation.nox.ammonia_line` | アンモニア %s kg/日（硝石の代わり） | `game/scripts/regional_inventory.gd:723` | ラベル・本文（`add_nox_choice`） | `%s` ← `Bar.mass_number(float(factory.chamber_ammonia_kg_per_day))` |

## fertilizer_panel

画面・部品：fertilizer_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `fertilizer_panel.title` | 酸と肥料の実験 | `game/scripts/fertilizer_panel.gd:222`<br>`game/scripts/lab_bench.gd:294`<br>`game/scripts/nitric_view.gd:1127`<br>`game/scripts/saved_text.gd:43`<br>`game/scripts/saved_text.gd:65` | ラベル・本文（`_build_ui`） | なし |
| `fertilizer_panel.tab.hcl` | 塩酸 | `game/scripts/fertilizer_panel.gd:227` | ボタン（`_build_ui`） | なし |
| `fertilizer_panel.tab.superphosphate` | 過リン酸石灰 | `game/scripts/fertilizer_panel.gd:230` | ボタン（`_build_ui`） | なし |
| `fertilizer_panel.tab.ammonium_sulfate` | 硫安 | `game/scripts/fertilizer_panel.gd:233` | ボタン（`_build_ui`） | なし |
| `fertilizer_panel.tab.analysis` | リンの分析 | `game/scripts/fertilizer_panel.gd:236` | ボタン（`_build_ui`） | なし |
| `fertilizer_panel.name.salt` | 食塩 | `game/scripts/fertilizer_panel.gd:53`<br>`game/scripts/fertilizer_panel.gd:307`<br>`game/scripts/research_notebook.gd:1677` | 表示文 | なし |
| `fertilizer_panel.name.chamber_acid` | 鉛室の硫酸（50° Bé） | `game/scripts/fertilizer_panel.gd:54`<br>`game/scripts/fertilizer_panel.gd:315`<br>`game/scripts/fertilizer_panel.gd:321`<br>`game/scripts/research_notebook.gd:1678` | 表示文 | なし |
| `fertilizer_panel.name.strong_acid` | 濃い硫酸（60° Bé） | `game/scripts/fertilizer_panel.gd:55`<br>`game/scripts/fertilizer_panel.gd:308`<br>`game/scripts/research_notebook.gd:1679` | 表示文 | なし |
| `fertilizer_panel.name.water` | 水 | `game/scripts/fertilizer_panel.gd:56`<br>`game/scripts/research_notebook.gd:1680` | 表示文 | なし |
| `fertilizer_panel.name.bone_ash` | 骨灰 | `game/scripts/fertilizer_panel.gd:57`<br>`game/scripts/research_notebook.gd:1681` | 表示文 | なし |
| `fertilizer_panel.name.sc_phosphate_rock` | リン鉱石（中品位） | `game/scripts/fertilizer_panel.gd:58`<br>`game/scripts/research_notebook.gd:1682` | 表示文 | なし |
| `fertilizer_panel.name.fl_phosphate_rock` | リン鉱石（高品位） | `game/scripts/fertilizer_panel.gd:59`<br>`game/scripts/fertilizer_panel.gd:314`<br>`game/scripts/research_notebook.gd:1683` | 表示文 | なし |
| `fertilizer_panel.name.ammonia_liquor` | アンモニア水 | `game/scripts/fertilizer_panel.gd:60`<br>`game/scripts/fertilizer_panel.gd:320`<br>`game/scripts/research_notebook.gd:1684`<br>`game/scripts/resin_view.gd:478`<br>`game/scripts/resin_view.gd:826` | 表示文 | なし |
| `fertilizer_panel.name.salt_cake` | 芒硝（塩ケーキ） | `game/scripts/fertilizer_panel.gd:61`<br>`game/scripts/research_notebook.gd:1685`<br>`game/scripts/research_notebook.gd:1702` | 表示文 | なし |
| `fertilizer_panel.name.hcl_gas` | 塩化水素のガス | `game/scripts/fertilizer_panel.gd:62`<br>`game/scripts/research_notebook.gd:1686`<br>`game/scripts/research_notebook.gd:1703` | 表示文 | なし |
| `fertilizer_panel.name.hydrochloric_acid` | 回収した塩酸 | `game/scripts/fertilizer_panel.gd:63`<br>`game/scripts/research_notebook.gd:1687`<br>`game/scripts/research_notebook.gd:1704` | 表示文 | なし |
| `fertilizer_panel.name.tail_gas` | 塔から出るガス | `game/scripts/fertilizer_panel.gd:64`<br>`game/scripts/research_notebook.gd:1688`<br>`game/scripts/research_notebook.gd:1705` | 表示文 | なし |
| `fertilizer_panel.name.superphosphate` | 過リン酸石灰 | `game/scripts/fertilizer_panel.gd:65`<br>`game/scripts/fertilizer_panel.gd:327`<br>`game/scripts/research_notebook.gd:1689`<br>`game/scripts/research_notebook.gd:1706` | 表示文 | なし |
| `fertilizer_panel.name.ammonium_sulfate` | 硫安 | `game/scripts/fertilizer_panel.gd:66`<br>`game/scripts/research_notebook.gd:1690`<br>`game/scripts/research_notebook.gd:1707` | 表示文 | なし |
| `fertilizer_panel.name.mother_liquor` | 硫安の母液 | `game/scripts/fertilizer_panel.gd:67`<br>`game/scripts/fertilizer_panel.gd:322`<br>`game/scripts/research_notebook.gd:1691`<br>`game/scripts/research_notebook.gd:1708` | 表示文 | なし |
| `fertilizer_panel.name.extract` | リンの抽出液 | `game/scripts/fertilizer_panel.gd:68`<br>`game/scripts/research_notebook.gd:1692`<br>`game/scripts/research_notebook.gd:1709` | 表示文 | なし |
| `fertilizer_panel.name.precipitate` | リン酸アンモニウムマグネシウムの沈殿 | `game/scripts/fertilizer_panel.gd:69`<br>`game/scripts/fertilizer_panel.gd:1444`<br>`game/scripts/research_notebook.gd:1693`<br>`game/scripts/research_notebook.gd:1710` | 表示文 | なし |
| `fertilizer_panel.name.ignited` | 強熱した残り（Mg₂P₂O₇） | `game/scripts/fertilizer_panel.gd:70`<br>`game/scripts/fertilizer_panel.gd:1448`<br>`game/scripts/research_notebook.gd:1694`<br>`game/scripts/research_notebook.gd:1711` | 表示文 | なし |
| `fertilizer_panel.hcl.generate` | 塩化水素を出す | `game/scripts/fertilizer_panel.gd:388`<br>`game/scripts/fertilizer_panel.gd:793`<br>`game/scripts/research_notebook.gd:1100`<br>`game/scripts/saved_text.gd:106` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.hcl.temperature` | 炉の温度 %d ℃ | `game/scripts/fertilizer_panel.gd:385` | 表示文（`_build_operations`） | `%d` |
| `fertilizer_panel.hcl.absorb` | 水で吸収する | `game/scripts/fertilizer_panel.gd:397`<br>`game/scripts/fertilizer_panel.gd:810`<br>`game/scripts/research_notebook.gd:1101`<br>`game/scripts/saved_text.gd:107` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.hcl.water` | 水 %s g | `game/scripts/fertilizer_panel.gd:309` | 表示文（`_build_samples`） | `%s` |
| `fertilizer_panel.hcl.inlet_temperature` | 入口の水温 %d ℃ | `game/scripts/fertilizer_panel.gd:390` | 表示文（`_build_operations`） | `%d` |
| `fertilizer_panel.hcl.contact_ntu` | 接触の強さ %s | `game/scripts/fertilizer_panel.gd:393` | 表示文（`_build_operations`） | `%s` |
| `fertilizer_panel.hcl.contact_note` | 接触の強さは、塔の高さと詰め物の多さの目安です。 | `game/scripts/fertilizer_panel.gd:396` | ラベル・本文（`_build_operations`） | なし |
| `fertilizer_panel.superphosphate.mix` | 硫酸と混ぜて固める | `game/scripts/fertilizer_panel.gd:407`<br>`game/scripts/fertilizer_panel.gd:828`<br>`game/scripts/research_notebook.gd:1102`<br>`game/scripts/saved_text.gd:108` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.superphosphate.cure` | 熟成させる | `game/scripts/fertilizer_panel.gd:412`<br>`game/scripts/fertilizer_panel.gd:842`<br>`game/scripts/research_notebook.gd:1103`<br>`game/scripts/saved_text.gd:109` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.superphosphate.days` | 日数 %d 日 | `game/scripts/fertilizer_panel.gd:409` | 表示文（`_build_operations`） | `%d` |
| `fertilizer_panel.ammonium_sulfate.combine` | 母液と混ぜる | `game/scripts/fertilizer_panel.gd:422`<br>`game/scripts/fertilizer_panel.gd:855`<br>`game/scripts/research_notebook.gd:1104`<br>`game/scripts/saved_text.gd:110` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.ammonium_sulfate.crystallize` | 中和して煮詰めて結晶にする | `game/scripts/fertilizer_panel.gd:430`<br>`game/scripts/fertilizer_panel.gd:871`<br>`game/scripts/research_notebook.gd:1105`<br>`game/scripts/saved_text.gd:111` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.ammonium_sulfate.evaporate` | 蒸発させる水の割合 %d %% | `game/scripts/fertilizer_panel.gd:424` | 表示文（`_build_operations`） | `%d`, `%%` |
| `fertilizer_panel.ammonium_sulfate.temperature` | 結晶にする温度 %d ℃ | `game/scripts/fertilizer_panel.gd:427` | 表示文（`_build_operations`） | `%d` |
| `fertilizer_panel.analysis.extract` | リンを溶かし出す | `game/scripts/fertilizer_panel.gd:442`<br>`game/scripts/fertilizer_panel.gd:448`<br>`game/scripts/fertilizer_panel.gd:893`<br>`game/scripts/research_notebook.gd:1106`<br>`game/scripts/saved_text.gd:112` | 表示文（`_build_operations`） | なし |
| `fertilizer_panel.analysis.mode.water` | 水で | `game/scripts/fertilizer_panel.gd:444` | 選択肢（`_build_operations`） | なし |
| `fertilizer_panel.analysis.mode.citrate` | クエン酸で | `game/scripts/fertilizer_panel.gd:445` | 選択肢（`_build_operations`） | なし |
| `fertilizer_panel.analysis.mode.acid` | 強い酸で全部 | `game/scripts/fertilizer_panel.gd:446` | 選択肢（`_build_operations`） | なし |
| `fertilizer_panel.analysis.precipitate` | マグネシア混液で沈める | `game/scripts/fertilizer_panel.gd:449`<br>`game/scripts/fertilizer_panel.gd:906`<br>`game/scripts/research_notebook.gd:1107`<br>`game/scripts/saved_text.gd:113` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.analysis.ignite` | 沈殿を強熱する | `game/scripts/fertilizer_panel.gd:453`<br>`game/scripts/fertilizer_panel.gd:914`<br>`game/scripts/research_notebook.gd:1108`<br>`game/scripts/saved_text.gd:114` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.analysis.ignite_temperature` | 温度 %d ℃ | `game/scripts/fertilizer_panel.gd:450` | 表示文（`_build_operations`） | `%d` |
| `fertilizer_panel.analysis.calculate` | リンの割合を計算する | `game/scripts/fertilizer_panel.gd:454`<br>`game/scripts/fertilizer_panel.gd:925`<br>`game/scripts/research_notebook.gd:1109`<br>`game/scripts/saved_text.gd:115` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.titrate` | 酸を滴定する | `game/scripts/fertilizer_panel.gd:333`<br>`game/scripts/fertilizer_panel.gd:335`<br>`game/scripts/fertilizer_panel.gd:957`<br>`game/scripts/fertilizer_panel.gd:1361`<br>`game/scripts/research_notebook.gd:1110`<br>`game/scripts/research_notebook.gd:1695`<br>`game/scripts/saved_text.gd:116` | 表示文（`_build_samples`） | なし |
| `fertilizer_panel.observe` | 観察する | `game/scripts/fertilizer_panel.gd:336`<br>`game/scripts/fertilizer_panel.gd:980`<br>`game/scripts/research_notebook.gd:1111`<br>`game/scripts/saved_text.gd:117` | ボタン（`_build_samples`） | なし |
| `fertilizer_panel.weigh` | 量る | `game/scripts/fertilizer_panel.gd:337`<br>`game/scripts/fertilizer_panel.gd:991`<br>`game/scripts/saved_text.gd:118` | ボタン（`_build_samples`） | なし |
| `fertilizer_panel.observation.line` | %s：%s。 | `game/scripts/research_notebook.gd:1474`<br>`game/scripts/research_notebook.gd:1504`<br>`game/scripts/research_notebook.gd:1557`<br>`game/scripts/research_notebook.gd:1562` | 表示文（`elec_cell_lines`） | `%s`, `%s` |
| `fertilizer_panel.observation.granular_ore` | 粒の鉱石 | `game/scripts/research_notebook.gd:1537` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.white_powder` | 白い細かい粉 | `game/scripts/research_notebook.gd:1538` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.porous_solid` | 乾いてもろい、穴の多い塊 | `game/scripts/research_notebook.gd:1539` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.sticky_paste` | 酸が残って湿った、べたつく練り物 | `game/scripts/research_notebook.gd:1540` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.white_crystals` | 白い結晶 | `game/scripts/research_notebook.gd:1541` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.clear_liquid` | 無色の澄んだ液 | `game/scripts/research_notebook.gd:1542` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.fuming_acid` | 空気中で白い煙を出す強い酸 | `game/scripts/research_notebook.gd:1543` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.ammonia_liquor` | アンモニアのにおいのする液 | `game/scripts/research_notebook.gd:1544` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.pungent_gas` | 鼻を刺すにおいのガス | `game/scripts/research_notebook.gd:1545` | 表示文（`front_text`） | なし |
| `fertilizer_panel.observation.titrated_at_once` | 滴定を始める前に終点になった（遊離の酸はない） | `game/scripts/fertilizer_panel.gd:1369`<br>`game/scripts/research_notebook.gd:1553` | ラベル・本文（`_add_titration_lines`） | なし |
| `fertilizer_panel.observation.undersaturated` | 液が飽和していないので結晶は出ず、母液だけが残った | `game/scripts/fertilizer_panel.gd:1412`<br>`game/scripts/research_notebook.gd:1555` | ラベル・本文（`_render_as_results`） | なし |
| `fertilizer_panel.reading.p2o5` | P₂O₅ %s %%（%sから） | `game/scripts/fertilizer_panel.gd:1453`<br>`game/scripts/fertilizer_panel.gd:1462` | ラベル・本文（`_render_analysis_results`） | `%s`, `%%`, `%s` ← `["%.1f" % float(phos.p2o5_percent), tr(from_key)]` |
| `fertilizer_panel.reading.from.water` | 水に溶ける分 | `game/scripts/fertilizer_panel.gd:86`<br>`game/scripts/saved_text.gd:304` | 表示文 | なし |
| `fertilizer_panel.reading.from.citrate` | クエン酸に溶ける分 | `game/scripts/fertilizer_panel.gd:87`<br>`game/scripts/fertilizer_panel.gd:1452`<br>`game/scripts/fertilizer_panel.gd:1460`<br>`game/scripts/saved_text.gd:305` | 表示文 | なし |
| `fertilizer_panel.reading.from.acid` | 全部 | `game/scripts/fertilizer_panel.gd:88`<br>`game/scripts/saved_text.gd:306` | 表示文 | なし |
| `fertilizer_panel.reading.p` | P %s %% | `game/scripts/fertilizer_panel.gd:1456` | ラベル・本文（`_render_analysis_results`） | `%s`, `%%` ← `("` |
| `fertilizer_panel.reading.hcl` | 塩酸の濃さ %s %% | `game/scripts/fertilizer_panel.gd:1373` | ラベル・本文（`_add_titration_lines`） | `%s`, `%%` ← `("` |
| `fertilizer_panel.reading.balance` | 天秤 %s g | `game/scripts/fertilizer_panel.gd:1327`<br>`game/scripts/fertilizer_panel.gd:1341`<br>`game/scripts/fertilizer_panel.gd:1362`<br>`game/scripts/fertilizer_panel.gd:1440`<br>`game/scripts/fertilizer_panel.gd:1448` | ラベル・本文（`_add_weighed_lines`） | `%s` ← `_grams(entry.reading)` |
| `fertilizer_panel.reading.burette` | ビュレットの読み %s mL | `game/scripts/fertilizer_panel.gd:1365`<br>`game/scripts/fertilizer_panel.gd:1378` | ラベル・本文（`_add_titration_lines`） | `%s` ← `_ml(titr.burette)` |
| `fertilizer_panel.refusal.short` | 試料の量が足りません。 | `game/scripts/fertilizer_panel.gd:25` | 表示文 | なし |
| `fertilizer_panel.refusal.generator_temperature` | 塩酸発生炉の温度が範囲外です（150〜600 ℃）。 | `game/scripts/fertilizer_panel.gd:26` | 表示文 | なし |
| `fertilizer_panel.refusal.not_salt` | 食塩には塩化ナトリウムが必要です。 | `game/scripts/fertilizer_panel.gd:27` | 表示文 | なし |
| `fertilizer_panel.refusal.not_sulfuric_acid` | 硫酸のロットを選んでください。 | `game/scripts/fertilizer_panel.gd:28` | 表示文 | なし |
| `fertilizer_panel.refusal.absorber_temperature` | 吸収塔に入れる水の温度が範囲外です（0〜60 ℃）。 | `game/scripts/fertilizer_panel.gd:29` | 表示文 | なし |
| `fertilizer_panel.refusal.no_hcl_gas` | ガスに塩化水素が含まれていません。 | `game/scripts/fertilizer_panel.gd:30` | 表示文 | なし |
| `fertilizer_panel.refusal.not_absorbent` | 吸収には水か薄い塩酸を使ってください。 | `game/scripts/fertilizer_panel.gd:31` | 表示文 | なし |
| `fertilizer_panel.refusal.invalid_ntu` | 接触の強さは正の値にしてください。 | `game/scripts/fertilizer_panel.gd:32` | 表示文 | なし |
| `fertilizer_panel.refusal.not_phosphate_feed` | 過リン酸石灰には骨灰かリン鉱石を使ってください。 | `game/scripts/fertilizer_panel.gd:33` | 表示文 | なし |
| `fertilizer_panel.refusal.not_superphosphate` | 熟成できるのは過リン酸石灰だけです。 | `game/scripts/fertilizer_panel.gd:34` | 表示文 | なし |
| `fertilizer_panel.refusal.curing_days` | 熟成の日数が範囲外です（0〜365 日）。 | `game/scripts/fertilizer_panel.gd:35` | 表示文 | なし |
| `fertilizer_panel.refusal.not_ammonia_liquor` | アンモニア水か硫安の母液を選んでください。 | `game/scripts/fertilizer_panel.gd:36` | 表示文 | なし |
| `fertilizer_panel.refusal.evaporate_range` | 蒸発させる水の割合が範囲外です（0〜98 %）。 | `game/scripts/fertilizer_panel.gd:37` | 表示文 | なし |
| `fertilizer_panel.refusal.crystallize_temperature` | 結晶にする温度が範囲外です（0〜100 ℃）。 | `game/scripts/fertilizer_panel.gd:38` | 表示文 | なし |
| `fertilizer_panel.refusal.sample_measure` | 分析に使う試料の量が範囲外です（0.1〜50 g）。 | `game/scripts/fertilizer_panel.gd:39` | 表示文 | なし |
| `fertilizer_panel.refusal.not_phosphate_extract` | 沈殿させるにはリンの抽出液が必要です。 | `game/scripts/fertilizer_panel.gd:40` | 表示文 | なし |
| `fertilizer_panel.refusal.not_precipitate` | 強熱するにはリン酸アンモニウムマグネシウムの沈殿が必要です。 | `game/scripts/fertilizer_panel.gd:41` | 表示文 | なし |
| `fertilizer_panel.refusal.ignition_temperature` | 強熱の温度が範囲外です（600〜1100 ℃）。 | `game/scripts/fertilizer_panel.gd:42` | 表示文 | なし |
| `fertilizer_panel.refusal.reading_overflow` | 天秤の読みから求めたリンの割合が 1 を超えています。量り直しが必要です。 | `game/scripts/fertilizer_panel.gd:43` | 表示文 | なし |
| `fertilizer_panel.refusal.unsupported` | この台では扱えない成分が含まれています。 | `game/scripts/fertilizer_panel.gd:44` | 表示文 | なし |
| `fertilizer_panel.refusal.occupied` | すでに試料が入っている容器には移せません。 | `game/scripts/fertilizer_panel.gd:45` | 表示文 | なし |
| `fertilizer_panel.refusal.input` | 値を確かめてください。 | `game/scripts/fertilizer_panel.gd:46`<br>`game/scripts/fertilizer_panel.gd:1109` | 表示文 | なし |
| `fertilizer_panel.note.hcl` | 塩酸の吸収は、水の量・冷やし方・接触の強さから計算しています。濃い塩酸の気液平衡は、利用条件の確かなデータがそろうまで上限で計算しています（暫定）。 | `game/scripts/fertilizer_panel.gd:1391` | ラベル・本文（`_render_hcl_results`） | なし |
| `fertilizer_panel.note.superphosphate` | 過リン酸石灰の熟成は、出典の範囲の上限で計算しています。 | `game/scripts/fertilizer_panel.gd:1401` | ラベル・本文（`_render_ssp_results`） | なし |
| `fertilizer_panel.note.ammonium_sulfate` | 硫安の結晶の出方は、溶けやすさの値から計算しています。 | `game/scripts/fertilizer_panel.gd:1418` | ラベル・本文（`_render_as_results`） | なし |
| `fertilizer_panel.note.analysis` | リンの量は、強熱した Mg₂P₂O₇ の重さから計算しています。 | `game/scripts/fertilizer_panel.gd:1467` | ラベル・本文（`_render_analysis_results`） | なし |
| `fertilizer_panel.predict` | 予測する可給態の P₂O₅ %s %% | `game/scripts/fertilizer_panel.gd:505` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |
| `fertilizer_panel.analysis.ammonia_button` | アンモニアを定量する | `game/scripts/fertilizer_panel.gd:431`<br>`game/scripts/fertilizer_panel.gd:456`<br>`game/scripts/fertilizer_panel.gd:945` | ボタン（`_build_operations`） | なし |
| `fertilizer_panel.analysis.ammonia_note` | 試料に石灰を加えて蒸留し、出たアンモニアを標準の硫酸に吸わせて、残った酸を滴定します。 | `game/scripts/fertilizer_panel.gd:432`<br>`game/scripts/fertilizer_panel.gd:457` | ラベル・本文（`_build_operations`） | なし |
| `fertilizer_panel.analysis.nh3_line` | アンモニア %s %% | `game/scripts/fertilizer_panel.gd:1425` | ラベル・本文（`_add_ammonia_assay_lines`） | `%s`, `%%` ← `("` |
| `fertilizer_panel.analysis.n_line` | 窒素 %s %% | `game/scripts/fertilizer_panel.gd:1429` | ラベル・本文（`_add_ammonia_assay_lines`） | `%s`, `%%` ← `("` |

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
| `formula_lab.build_elements.legend` | Z    記号   英名 / 標準原子量 | `game/scripts/formula_lab.gd:82` | ラベル・本文（`_build_elements`） | なし |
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
| `guide_panel.close` | 閉じる | `game/scripts/guide_panel.gd:89`<br>`game/scripts/research_jobs.gd:214` | ボタン（`_build_ui`） | なし |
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

## hp_panel

画面・部品：hp_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `hp_panel.name.empty_receiver` | 空の受け器 | `game/scripts/high_pressure_panel.gd:946` | 選択肢（`_fill_titrate`） | なし |
| `hp_panel.title` | 高圧の実験 | `game/scripts/high_pressure_panel.gd:423`<br>`game/scripts/high_pressure_panel.gd:1646`<br>`game/scripts/lab_bench.gd:297`<br>`game/scripts/saved_text.gd:52`<br>`game/scripts/saved_text.gd:54`<br>`game/scripts/saved_text.gd:56`<br>`game/scripts/saved_text.gd:57` | ラベル・本文（`_ready`） | なし |
| `hp_panel.tab.source` | 原料のガス | `game/scripts/high_pressure_panel.gd:424` | 表示文（`_ready`） | なし |
| `hp_panel.tab.synthesis` | 圧縮と合成 | `game/scripts/high_pressure_panel.gd:424` | 表示文（`_ready`） | なし |
| `hp_panel.note.flammable` | 水素は燃えやすく、空気と混ざると爆発します。 | `game/scripts/high_pressure_panel.gd:673` | ラベル・本文（`_build_operations`） | なし |
| `hp_panel.op.wash` | 水で洗う | `game/scripts/high_pressure_panel.gd:105`<br>`game/scripts/research_notebook.gd:1160`<br>`game/scripts/saved_text.gd:156` | 表示文 | なし |
| `hp_panel.op.deoxidize` | 酸素を除く | `game/scripts/high_pressure_panel.gd:106`<br>`game/scripts/research_notebook.gd:1161`<br>`game/scripts/saved_text.gd:157` | 表示文 | なし |
| `hp_panel.op.burn` | 空気と燃やして窒素をつくる | `game/scripts/high_pressure_panel.gd:107`<br>`game/scripts/research_notebook.gd:1162`<br>`game/scripts/saved_text.gd:158` | 表示文 | なし |
| `hp_panel.op.dry` | 乾かす | `game/scripts/high_pressure_panel.gd:109`<br>`game/scripts/research_notebook.gd:1164`<br>`game/scripts/saved_text.gd:160` | 表示文 | なし |
| `hp_panel.op.compress` | 圧縮する | `game/scripts/high_pressure_panel.gd:110`<br>`game/scripts/research_notebook.gd:1165`<br>`game/scripts/saved_text.gd:161` | 表示文 | なし |
| `hp_panel.op.synthesis` | 合成管に通す | `game/scripts/high_pressure_panel.gd:111`<br>`game/scripts/research_notebook.gd:1166`<br>`game/scripts/saved_text.gd:162` | 表示文 | なし |
| `hp_panel.op.titrate` | アンモニアを滴定する | `game/scripts/high_pressure_panel.gd:112`<br>`game/scripts/research_notebook.gd:1167`<br>`game/scripts/saved_text.gd:163` | 表示文 | なし |
| `hp_panel.op.water` | 水分を量る | `game/scripts/high_pressure_panel.gd:113`<br>`game/scripts/research_notebook.gd:1168`<br>`game/scripts/saved_text.gd:164` | 表示文 | なし |
| `hp_panel.op.analyse` | ガスを分析する（Hempel） | `game/scripts/high_pressure_panel.gd:114`<br>`game/scripts/high_pressure_panel.gd:123`<br>`game/scripts/research_notebook.gd:1169`<br>`game/scripts/research_notebook.gd:1180`<br>`game/scripts/saved_text.gd:165` | 表示文 | なし |
| `hp_panel.input.stages` | 段の数 %d | `game/scripts/high_pressure_panel.gd:787`<br>`game/scripts/high_pressure_panel.gd:1144` | 表示文（`_build_compress`） | `%d` |
| `hp_panel.input.outlet_pressure` | 出口の圧力 %s atm | `game/scripts/air_separation_view.gd:116`<br>`game/scripts/air_separation_view.gd:141`<br>`game/scripts/high_pressure_panel.gd:786`<br>`game/scripts/high_pressure_panel.gd:1143`<br>`game/scripts/high_pressure_panel.gd:1178` | 表示文（`_build_liquefy`） | `%s` |
| `hp_panel.input.cooling_water` | 冷却水 %d ℃ | `game/scripts/high_pressure_panel.gd:788`<br>`game/scripts/high_pressure_panel.gd:1145` | 表示文（`_build_compress`） | `%d` |
| `hp_panel.input.cylinder_pressure` | 圧力 %s atm（ボンベの圧力） | `game/scripts/high_pressure_panel.gd:964`<br>`game/scripts/high_pressure_panel.gd:1627` | ラベル・本文（`_render_synthesis_pressure`） | `%s` ← `shown` |
| `hp_panel.input.space_velocity` | 空間速度 %s /時 | `game/scripts/high_pressure_panel.gd:808`<br>`game/scripts/high_pressure_panel.gd:1151` | 表示文（`_build_tube`） | `%s` |
| `hp_panel.input.catalyst` | 触媒 | `game/scripts/high_pressure_panel.gd:802` | 表示文（`_build_tube`） | なし |
| `hp_panel.input.desiccant` | 乾燥剤 | `game/scripts/high_pressure_panel.gd:770` | 表示文（`_build_dry`） | なし |
| `hp_panel.input.amount` | 量 %s mol | `game/scripts/high_pressure_panel.gd:509`<br>`game/scripts/high_pressure_panel.gd:590`<br>`game/scripts/high_pressure_panel.gd:749`<br>`game/scripts/high_pressure_panel.gd:750`<br>`game/scripts/high_pressure_panel.gd:761`<br>`game/scripts/high_pressure_panel.gd:763`<br>`game/scripts/high_pressure_panel.gd:1117`<br>`game/scripts/high_pressure_panel.gd:1132`<br>`game/scripts/high_pressure_panel.gd:1133`<br>`game/scripts/high_pressure_panel.gd:1137`<br>`game/scripts/high_pressure_panel.gd:1138`<br>`game/scripts/nitric_view.gd:365` | ラベル・本文（`_render_burn_amount`） | `%s` |
| `hp_panel.input.cold` | 冷やす温度 %d ℃ | `game/scripts/high_pressure_panel.gd:739`<br>`game/scripts/high_pressure_panel.gd:751`<br>`game/scripts/high_pressure_panel.gd:810`<br>`game/scripts/high_pressure_panel.gd:1128`<br>`game/scripts/high_pressure_panel.gd:1134`<br>`game/scripts/high_pressure_panel.gd:1153` | 表示文（`_build_source`） | `%d` |
| `hp_panel.input.sample` | 試料 %s mL | `game/scripts/coal_gas_view.gd:145`<br>`game/scripts/coke_oven_view.gd:132`<br>`game/scripts/high_pressure_panel.gd:819`<br>`game/scripts/high_pressure_panel.gd:832`<br>`game/scripts/high_pressure_panel.gd:1155`<br>`game/scripts/high_pressure_panel.gd:1158` | 表示文（`_build_coal_analyses`） | `%s` |
| `hp_panel.input.acid` | 受ける酸 %s mL | `game/scripts/high_pressure_panel.gd:833`<br>`game/scripts/high_pressure_panel.gd:1156` | 表示文（`_build_titrate`） | `%s` |
| `hp_panel.drive.steam` | 蒸気で回す | `game/scripts/high_pressure_panel.gd:791` | 選択肢（`_build_compress`） | なし |
| `hp_panel.drive.electric` | 電動機で回す | `game/scripts/high_pressure_panel.gd:790` | 選択肢（`_build_compress`） | なし |
| `hp_panel.name.electrolytic_hydrogen` | 電解の水素 | `game/scripts/high_pressure_panel.gd:45`<br>`game/scripts/high_pressure_panel.gd:502` | 表示文 | なし |
| `hp_panel.name.caustic_soda` | 固形の苛性ソーダ | `game/scripts/high_pressure_panel.gd:49`<br>`game/scripts/high_pressure_panel.gd:772`<br>`game/scripts/high_pressure_panel.gd:1140` | 表示文 | なし |
| `hp_panel.name.fused_catalyst` | 溶融した鉄の触媒 | `game/scripts/high_pressure_panel.gd:50`<br>`game/scripts/high_pressure_panel.gd:89`<br>`game/scripts/high_pressure_panel.gd:803`<br>`game/scripts/high_pressure_panel.gd:1148` | 表示文 | なし |
| `hp_panel.name.reduced_catalyst` | 助触媒のない鉄の触媒 | `game/scripts/high_pressure_panel.gd:51`<br>`game/scripts/high_pressure_panel.gd:804`<br>`game/scripts/high_pressure_panel.gd:1148` | 表示文 | なし |
| `hp_panel.name.washed` | 洗ったガス | `game/scripts/high_pressure_panel.gd:52` | 表示文 | なし |
| `hp_panel.name.washwater` | 洗った後の水 | `game/scripts/high_pressure_panel.gd:53` | 表示文 | なし |
| `hp_panel.name.deoxidized` | 酸素を除いたガス | `game/scripts/high_pressure_panel.gd:54` | 表示文 | なし |
| `hp_panel.name.deoxwater` | 酸素を除いてできた水 | `game/scripts/high_pressure_panel.gd:55` | 表示文 | なし |
| `hp_panel.name.burnt` | 燃やした後のガス | `game/scripts/high_pressure_panel.gd:56` | 表示文 | なし |
| `hp_panel.name.burnwater` | 燃やしてできた水 | `game/scripts/high_pressure_panel.gd:57` | 表示文 | なし |
| `hp_panel.name.mixed` | 混ぜたガス | `game/scripts/high_pressure_panel.gd:58` | 表示文 | なし |
| `hp_panel.name.dried` | 乾いたガス | `game/scripts/high_pressure_panel.gd:59` | 表示文 | なし |
| `hp_panel.name.spent` | 使った乾燥剤 | `game/scripts/high_pressure_panel.gd:60` | 表示文 | なし |
| `hp_panel.name.pressed` | 圧縮したガス | `game/scripts/high_pressure_panel.gd:61` | 表示文 | なし |
| `hp_panel.name.drain` | 冷却器にたまった水 | `game/scripts/high_pressure_panel.gd:62` | 表示文 | なし |
| `hp_panel.name.liquid` | 液体のアンモニア | `game/scripts/high_pressure_panel.gd:63` | 表示文 | なし |
| `hp_panel.name.offgas` | 残りのガス | `game/scripts/high_pressure_panel.gd:64`<br>`game/scripts/high_pressure_panel.gd:206` | 表示文 | なし |
| `hp_panel.name.numbered` | %s %d | `game/scripts/high_pressure_panel.gd:384` | 表示文（`container_name`） | `%s`, `%d` ← `[kind, int(number)]` |
| `hp_panel.material.reduced_iron_catalyst` | 還元した鉄の触媒 | `game/scripts/high_pressure_panel.gd:90` | 表示文 | なし |
| `hp_panel.material.dry_air` | 乾いた空気 | `game/scripts/high_pressure_panel.gd:91` | 表示文 | なし |
| `hp_panel.material.sodium_hydroxide` | 水酸化ナトリウム | `game/scripts/high_pressure_panel.gd:92` | 表示文 | なし |
| `hp_panel.material.dinitrogen_tetroxide` | 四酸化二窒素 | `game/scripts/high_pressure_panel.gd:93` | 表示文 | なし |
| `hp_panel.seen.gas_ammonia_smell` | アンモニアのにおいがする | `game/scripts/high_pressure_panel.gd:272` | 表示文 | なし |
| `hp_panel.seen.gas_no_smell` | においはない | `game/scripts/high_pressure_panel.gd:273` | 表示文 | なし |
| `hp_panel.seen.liquid_boils_off` | 液が沸いて減っていく | `game/scripts/high_pressure_panel.gd:274` | 表示文 | なし |
| `hp_panel.seen.drain_water` | 水がたまっている | `game/scripts/high_pressure_panel.gd:276` | 表示文 | なし |
| `hp_panel.place.acid_charge` | 受けた酸 | `game/scripts/high_pressure_panel.gd:204` | 表示文 | なし |
| `hp_panel.place.alkali_burette` | アルカリのビュレット | `game/scripts/high_pressure_panel.gd:205` | 表示文 | なし |
| `hp_panel.place.off_gas` | 出口のガス | `game/scripts/high_pressure_panel.gd:207` | 表示文 | なし |
| `hp_panel.place.receiver` | 受け器 | `game/scripts/high_pressure_panel.gd:208` | 表示文 | なし |
| `hp_panel.place.synthesis_tube` | 合成管 | `game/scripts/high_pressure_panel.gd:209` | 表示文 | なし |
| `hp_panel.place.drying_tube_before` | 乾燥管（前） | `game/scripts/high_pressure_panel.gd:210` | 表示文 | なし |
| `hp_panel.place.drying_tube_after` | 乾燥管（後） | `game/scripts/high_pressure_panel.gd:211` | 表示文 | なし |
| `hp_panel.place.sample_gas` | 試料のガス | `game/scripts/high_pressure_panel.gd:212` | 表示文 | なし |
| `hp_panel.place.hempel_sample` | Hempel の試料 | `game/scripts/high_pressure_panel.gd:213` | 表示文 | なし |
| `hp_panel.place.hempel_alkali` | アルカリに吸わせた後 | `game/scripts/high_pressure_panel.gd:214` | 表示文 | なし |
| `hp_panel.place.hempel_pyrogallol` | ピロガロールに吸わせた後 | `game/scripts/high_pressure_panel.gd:215` | 表示文 | なし |
| `hp_panel.place.hempel_combustion` | 燃やした後 | `game/scripts/high_pressure_panel.gd:216` | 表示文 | なし |
| `hp_panel.place.cooler_drain` | 冷却器の水 | `game/scripts/high_pressure_panel.gd:217` | 表示文 | なし |
| `hp_panel.place.compressor` | 圧縮機 | `game/scripts/high_pressure_panel.gd:218` | 表示文 | なし |
| `hp_panel.value.ammonia` | アンモニア %s %% | `game/scripts/high_pressure_panel.gd:260` | 表示文 | `%s`, `%%` |
| `hp_panel.value.water` | 水 %s %% | `game/scripts/high_pressure_panel.gd:261` | 表示文 | `%s`, `%%` |
| `hp_panel.value.carbon_dioxide` | 二酸化炭素 %s %% | `game/scripts/high_pressure_panel.gd:262` | 表示文 | `%s`, `%%` |
| `hp_panel.value.oxygen` | 酸素 %s %% | `game/scripts/high_pressure_panel.gd:263` | 表示文 | `%s`, `%%` |
| `hp_panel.value.hydrogen` | 水素 %s %% | `game/scripts/high_pressure_panel.gd:264` | 表示文 | `%s`, `%%` |
| `hp_panel.value.residue` | 残り（窒素など） %s %% | `game/scripts/high_pressure_panel.gd:265` | 表示文 | `%s`, `%%` |
| `hp_panel.instrument.electricity_meter` | 積算の電力計 | `game/scripts/research_notebook.gd:2250` | 表示文（`instrument_name`） | なし |
| `hp_panel.instrument.steam_meter` | 蒸気の流量計 | `game/scripts/research_notebook.gd:2251` | 表示文（`instrument_name`） | なし |
| `hp_panel.instrument.gas_meter` | ガスメーター | `game/scripts/high_pressure_panel.gd:1614`<br>`game/scripts/research_notebook.gd:2249` | 表示文（`reading_line`） | なし |
| `hp_panel.reading.electricity` | 圧縮の電力 %s kWh | `game/scripts/high_pressure_panel.gd:1602` | 表示文（`reading_line`） | `%s` ← `elec._measure_text(reading` |
| `hp_panel.reading.steam` | 圧縮の蒸気 %s kg | `game/scripts/high_pressure_panel.gd:1604` | 表示文（`reading_line`） | `%s` ← `elec._measure_text(reading` |
| `hp_panel.holder_row` | %s　%s atm・%s ℃・%s L（標準状態） | `game/scripts/high_pressure_panel.gd:867` | 表示文（`holder_row`） | `%s`, `%s`, `%s`, `%s` ← `[name, View.significant(pressure, 3), "%.1f" % float(item.get("temperature_c", 0.0)), Bar.grouped("%.1f" % float(item.get("litres_stp", 0.0)))]` |
| `hp_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/high_pressure_panel.gd:157` | 表示文 | なし |
| `hp_panel.refusal.pressure_range` | 圧力が扱える範囲の外です（600 atm まで）。 | `game/scripts/high_pressure_panel.gd:158` | 表示文 | なし |
| `hp_panel.refusal.temperature_range` | 温度が扱える範囲の外です。 | `game/scripts/high_pressure_panel.gd:159` | 表示文 | なし |
| `hp_panel.refusal.space_velocity_range` | 空間速度が扱える範囲の外です（100〜200,000 /時）。 | `game/scripts/high_pressure_panel.gd:160` | 表示文 | なし |
| `hp_panel.refusal.composition_range` | このガスの組成は扱える範囲の外です。 | `game/scripts/high_pressure_panel.gd:161` | 表示文 | なし |
| `hp_panel.refusal.explosive_mixture` | 水素と酸素が混ざったガスは爆発するおそれがあるため、扱えません。 | `game/scripts/high_pressure_panel.gd:162` | 表示文 | なし |
| `hp_panel.refusal.deoxidizer_overheats` | 酸素が多すぎて、脱酸素の管が焼けてしまいます。 | `game/scripts/high_pressure_panel.gd:163` | 表示文 | なし |
| `hp_panel.refusal.oxygen_left` | 酸素が残っています。先に取り除いてください。 | `game/scripts/high_pressure_panel.gd:164` | 表示文 | なし |
| `hp_panel.refusal.wash_water_short` | 洗う水が足りません。 | `game/scripts/high_pressure_panel.gd:165` | 表示文 | なし |
| `hp_panel.refusal.desiccant_short` | 乾燥剤が足りません。 | `game/scripts/high_pressure_panel.gd:166` | 表示文 | なし |
| `hp_panel.refusal.discharge_too_hot` | 圧縮した後のガスが熱くなりすぎます（200 ℃ まで）。段を増やしてください。 | `game/scripts/high_pressure_panel.gd:167` | 表示文 | なし |
| `hp_panel.refusal.stages_range` | 段の数は 1〜8 にしてください。 | `game/scripts/high_pressure_panel.gd:168` | 表示文 | なし |
| `hp_panel.refusal.ammonia_condenses` | この条件ではアンモニアが液になるため、扱えません。 | `game/scripts/high_pressure_panel.gd:169` | 表示文 | なし |
| `hp_panel.refusal.carbon_dioxide` | 二酸化炭素が多すぎます（合成管の入口で 10 ppm まで）。 | `game/scripts/high_pressure_panel.gd:170` | 表示文 | なし |
| `hp_panel.refusal.no_gas` | ガスがありません。 | `game/scripts/high_pressure_panel.gd:171` | 表示文 | なし |
| `hp_panel.refusal.inerts_accumulate` | アルゴンなどがたまりすぎて、循環を続けられません。 | `game/scripts/high_pressure_panel.gd:172` | 表示文 | なし |
| `hp_panel.refusal.unsolved` | 計算が収まりませんでした。条件を変えてください。 | `game/scripts/high_pressure_panel.gd:173` | 表示文 | なし |
| `hp_panel.refusal.occupied` | この器具は使用中です。 | `game/scripts/high_pressure_panel.gd:174` | 表示文 | なし |
| `hp_panel.refusal.short` | 材料が足りません。 | `game/scripts/high_pressure_panel.gd:175` | 表示文 | なし |
| `hp_panel.refusal.wrong_stock` | この材料は、この操作に使えません。 | `game/scripts/high_pressure_panel.gd:176` | 表示文 | なし |
| `hp_panel.refusal.holder_full` | 入れ物がいっぱいです。 | `game/scripts/high_pressure_panel.gd:177` | 表示文 | なし |
| `hp_panel.refusal.rig_pressure` | 実験台の装置は 300 atm までです。 | `game/scripts/high_pressure_panel.gd:178` | 表示文 | なし |
| `hp_panel.refusal.not_catalyst` | 触媒を選んでください。 | `game/scripts/high_pressure_panel.gd:179` | 表示文 | なし |
| `hp_panel.refusal.catalyst_amount` | 触媒の量が扱える範囲の外です。 | `game/scripts/high_pressure_panel.gd:180` | 表示文 | なし |
| `hp_panel.refusal.sample_measure` | 試料の量が分析の範囲の外です。 | `game/scripts/high_pressure_panel.gd:181` | 表示文 | なし |
| `hp_panel.refusal.acid_measure` | 酸の量が範囲の外です。 | `game/scripts/high_pressure_panel.gd:182` | 表示文 | なし |
| `hp_panel.refusal.acid_short` | 受ける酸が足りません。 | `game/scripts/high_pressure_panel.gd:183` | 表示文 | なし |
| `hp_panel.refusal.ammonia_in_sample` | 試料にアンモニアが入っているため、この分析はできません。 | `game/scripts/high_pressure_panel.gd:184` | 表示文 | なし |
| `hp_panel.note.equilibrium` | 平衡は、理想気体に実在気体の補正（Peng–Robinson）をかけて計算しています。 | `game/scripts/coal_gas_view.gd:11`<br>`game/scripts/high_pressure_panel.gd:280` | 表示文 | なし |
| `hp_panel.note.rate` | 反応の速さは、2 点で較正した暫定の式です。300 atm では実測より高めに出ます。 | `game/scripts/coal_gas_view.gd:11`<br>`game/scripts/high_pressure_panel.gd:280` | 表示文 | なし |
| `hp_panel.note.residual` | 冷やした後のガスに残るアンモニアは、実測より多めに出ます。 | `game/scripts/coal_gas_view.gd:11`<br>`game/scripts/high_pressure_panel.gd:280` | 表示文 | なし |
| `hp_panel.note.extrapolated` | 20〜300 atm の外の速さは外挿です。 | `game/scripts/high_pressure_panel.gd:281` | 表示文 | なし |
| `hp_panel.predict_ammonia` | 予測するアンモニア %s %%（出口のガス） | `game/scripts/high_pressure_panel.gd:1369` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |
| `hp_panel.tab.coal` | 石炭のガス | `game/scripts/high_pressure_panel.gd:424` | 表示文（`_ready`） | なし |
| `hp_panel.op.generate` | ガスをつくる | `game/scripts/high_pressure_panel.gd:118`<br>`game/scripts/research_notebook.gd:1175` | 表示文 | なし |
| `hp_panel.op.shift` | CO を転化する | `game/scripts/high_pressure_panel.gd:119`<br>`game/scripts/research_notebook.gd:1176` | 表示文 | なし |
| `hp_panel.op.scrub` | CO₂ を水で洗う | `game/scripts/high_pressure_panel.gd:120`<br>`game/scripts/research_notebook.gd:1177` | 表示文 | なし |
| `hp_panel.op.copper` | 銅の液で洗う | `game/scripts/high_pressure_panel.gd:121`<br>`game/scripts/research_notebook.gd:1178` | 表示文 | なし |
| `hp_panel.op.regenerate` | 銅の液を再生する | `game/scripts/high_pressure_panel.gd:122`<br>`game/scripts/research_notebook.gd:1179` | 表示文 | なし |
| `hp_panel.op.coal_trace` | 微量の CO を測る（五酸化ヨウ素） | `game/scripts/high_pressure_panel.gd:124`<br>`game/scripts/research_notebook.gd:1181` | 表示文 | なし |
| `hp_panel.input.generator` | 炉 | `game/scripts/coal_gas_view.gd:96` | 表示文（`_build_generate`） | なし |
| `hp_panel.generator.water_gas` | 水性ガス（蒸気を吹き込む） | `game/scripts/high_pressure_panel.gd:133` | 表示文 | なし |
| `hp_panel.generator.producer_gas` | 発生炉ガス（空気を吹き込む） | `game/scripts/high_pressure_panel.gd:133` | 表示文 | なし |
| `hp_panel.input.coke` | コークス %s g | `game/scripts/coal_gas_view.gd:100`<br>`game/scripts/high_pressure_panel.gd:1161` | 表示文（`_build_generate`） | `%s` |
| `hp_panel.input.steam_ratio` | 蒸気（乾いたガス 1 に）%s | `game/scripts/coal_gas_view.gd:107`<br>`game/scripts/high_pressure_panel.gd:1163` | 表示文（`_build_shift`） | `%s` |
| `hp_panel.input.inlet` | 入口の温度 %d ℃ | `game/scripts/air_separation_view.gd:119`<br>`game/scripts/air_separation_view.gd:146`<br>`game/scripts/coal_gas_view.gd:108`<br>`game/scripts/high_pressure_panel.gd:1164`<br>`game/scripts/high_pressure_panel.gd:1186` | 表示文（`_build_liquefy`） | `%d` |
| `hp_panel.input.scrub_pressure` | 圧力 %s atm | `game/scripts/air_separation_view.gd:129`<br>`game/scripts/coal_gas_view.gd:115`<br>`game/scripts/coke_oven_view.gd:89`<br>`game/scripts/high_pressure_panel.gd:1166`<br>`game/scripts/high_pressure_panel.gd:1190`<br>`game/scripts/high_pressure_panel.gd:1192` | 表示文（`_build_boil_off`） | `%s` |
| `hp_panel.input.scrub_water` | 水 %s kg | `game/scripts/coal_gas_view.gd:116`<br>`game/scripts/coke_oven_view.gd:90`<br>`game/scripts/high_pressure_panel.gd:1167`<br>`game/scripts/high_pressure_panel.gd:1193` | 表示文（`_build_scrub`） | `%s` |
| `hp_panel.input.water_temperature` | 水の温度 %d ℃ | `game/scripts/coal_gas_view.gd:117`<br>`game/scripts/coke_oven_view.gd:91`<br>`game/scripts/high_pressure_panel.gd:1168`<br>`game/scripts/high_pressure_panel.gd:1194` | 表示文（`_build_scrub`） | `%d` |
| `hp_panel.input.liquor` | 銅の液 %s L | `game/scripts/coal_gas_view.gd:125`<br>`game/scripts/high_pressure_panel.gd:1170` | 表示文（`_build_copper`） | `%s` |
| `hp_panel.input.liquor_temperature` | 液の温度 %d ℃ | `game/scripts/coal_gas_view.gd:126`<br>`game/scripts/coke_oven_view.gd:99`<br>`game/scripts/high_pressure_panel.gd:1171`<br>`game/scripts/high_pressure_panel.gd:1197` | 表示文（`_build_copper`） | `%d` |
| `hp_panel.work.coal_generate` | ガスの発生 | `game/scripts/saved_text.gd:169` | 表示文 | なし |
| `hp_panel.work.coal_shift` | CO の転化 | `game/scripts/saved_text.gd:170` | 表示文 | なし |
| `hp_panel.work.coal_scrub` | 水洗 | `game/scripts/saved_text.gd:171` | 表示文 | なし |
| `hp_panel.work.coal_copper` | 銅の液の洗浄 | `game/scripts/saved_text.gd:172` | 表示文 | なし |
| `hp_panel.work.coal_regenerate` | 銅の液の再生 | `game/scripts/saved_text.gd:173` | 表示文 | なし |
| `hp_panel.work.coal_analyse` | ガスの分析 | `game/scripts/saved_text.gd:174` | 表示文 | なし |
| `hp_panel.work.coal_trace` | 微量の CO の分析 | `game/scripts/saved_text.gd:175` | 表示文 | なし |
| `hp_panel.name.coke` | コークス | `game/scripts/high_pressure_panel.gd:31` | 表示文 | なし |
| `hp_panel.name.copper_liquor` | 銅アンモニアの液 | `game/scripts/high_pressure_panel.gd:32` | 表示文 | なし |
| `hp_panel.name.watergas` | 水性ガス | `game/scripts/high_pressure_panel.gd:33`<br>`game/scripts/saved_text.gd:371` | 表示文 | なし |
| `hp_panel.name.producergas` | 発生炉ガス | `game/scripts/high_pressure_panel.gd:34`<br>`game/scripts/saved_text.gd:371` | 表示文 | なし |
| `hp_panel.name.shifted` | 転化したガス | `game/scripts/high_pressure_panel.gd:35` | 表示文 | なし |
| `hp_panel.name.scrubbed` | 水で洗ったガス | `game/scripts/high_pressure_panel.gd:36` | 表示文 | なし |
| `hp_panel.name.coppered` | 銅の液で洗ったガス | `game/scripts/high_pressure_panel.gd:37` | 表示文 | なし |
| `hp_panel.name.recovered` | 再生で出たガス | `game/scripts/high_pressure_panel.gd:38` | 表示文 | なし |
| `hp_panel.name.gendrain` | 炉の洗いの水 | `game/scripts/high_pressure_panel.gd:39` | 表示文 | なし |
| `hp_panel.name.ash` | 灰 | `game/scripts/high_pressure_panel.gd:40` | 表示文 | なし |
| `hp_panel.name.shiftwater` | 転化の凝縮水 | `game/scripts/high_pressure_panel.gd:41` | 表示文 | なし |
| `hp_panel.name.scrubwater` | 洗いの水 | `game/scripts/high_pressure_panel.gd:42` | 表示文 | なし |
| `hp_panel.name.spentliquor` | 使った銅の液 | `game/scripts/high_pressure_panel.gd:43` | 表示文 | なし |
| `hp_panel.name.leanliquor` | 再生した銅の液 | `game/scripts/high_pressure_panel.gd:44` | 表示文 | なし |
| `hp_panel.place.coal_coke_charge` | コークスの仕込み | `game/scripts/high_pressure_panel.gd:220` | 表示文 | なし |
| `hp_panel.place.coal_steam_water` | 蒸気の水 | `game/scripts/high_pressure_panel.gd:221` | 表示文 | なし |
| `hp_panel.place.coal_generator_gas` | 炉のガス | `game/scripts/high_pressure_panel.gd:222` | 表示文 | なし |
| `hp_panel.place.coal_shift_inlet` | 転化管の入口 | `game/scripts/high_pressure_panel.gd:223` | 表示文 | なし |
| `hp_panel.place.coal_shift_bed` | 触媒の層 | `game/scripts/high_pressure_panel.gd:224` | 表示文 | なし |
| `hp_panel.place.coal_shift_gas` | 転化したガス | `game/scripts/high_pressure_panel.gd:225` | 表示文 | なし |
| `hp_panel.place.coal_scrub_water` | 洗いの水 | `game/scripts/high_pressure_panel.gd:226` | 表示文 | なし |
| `hp_panel.place.coal_scrub_gas` | 水で洗ったガス | `game/scripts/high_pressure_panel.gd:227` | 表示文 | なし |
| `hp_panel.place.coal_scrub_drive` | 洗いのポンプ | `game/scripts/high_pressure_panel.gd:228` | 表示文 | なし |
| `hp_panel.place.coal_copper_tower` | 銅の液の塔 | `game/scripts/high_pressure_panel.gd:229` | 表示文 | なし |
| `hp_panel.place.coal_copper_gas` | 銅の液で洗ったガス | `game/scripts/high_pressure_panel.gd:230` | 表示文 | なし |
| `hp_panel.place.coal_regenerator` | 再生器 | `game/scripts/high_pressure_panel.gd:231` | 表示文 | なし |
| `hp_panel.place.coal_recovered_gas` | 再生で出たガス | `game/scripts/high_pressure_panel.gd:232` | 表示文 | なし |
| `hp_panel.place.coal_hempel_after_cuprous` | 塩化第一銅の後（Hempel） | `game/scripts/high_pressure_panel.gd:233` | 表示文 | なし |
| `hp_panel.place.coal_baryta` | 受けた水酸化バリウム液 | `game/scripts/high_pressure_panel.gd:234` | 表示文 | なし |
| `hp_panel.place.coal_back_acid` | 逆滴定の酸 | `game/scripts/high_pressure_panel.gd:235` | 表示文 | なし |
| `hp_panel.value.carbon_monoxide` | CO %s %% | `game/scripts/high_pressure_panel.gd:266`<br>`game/scripts/high_pressure_panel.gd:267` | 表示文 | `%s`, `%%` |
| `hp_panel.seen.liquid` | 液体 | `game/scripts/high_pressure_panel.gd:277` | 表示文 | なし |
| `hp_panel.refusal.coke_charge` | 1 回に入れるコークスは 1 kg までです。 | `game/scripts/high_pressure_panel.gd:186` | 表示文 | なし |
| `hp_panel.refusal.steam_range` | 蒸気の割合が扱える範囲の外です。 | `game/scripts/high_pressure_panel.gd:187` | 表示文 | なし |
| `hp_panel.refusal.shift_overheats` | この条件では触媒の層が熱くなりすぎます。蒸気を増やすか、入口の温度を下げてください。 | `game/scripts/high_pressure_panel.gd:188` | 表示文 | なし |
| `hp_panel.refusal.copper_liquor_short` | 銅の液が足りません。 | `game/scripts/high_pressure_panel.gd:189` | 表示文 | なし |
| `hp_panel.refusal.carbon_monoxide` | CO が 0.02 % を超えるガスでの合成は、測定がないため扱えません。 | `game/scripts/high_pressure_panel.gd:190` | 表示文 | なし |
| `hp_panel.note.coal_toxic` | 水性ガスと発生炉ガスの CO は有毒で、燃えやすいです。 | `game/scripts/coal_gas_view.gd:68` | ラベル・本文（`_build_warnings`） | なし |
| `hp_panel.note.coal_generator` | 炉のガスの組成は史料の値に固定しています（炉の平衡は計算していません）。 | `game/scripts/coal_gas_view.gd:11` | 表示文 | なし |
| `hp_panel.note.coal_poison` | 触媒の被毒の強さは、水の測定からの類推（暫定）で、史料の記述より敏感です。 | `game/scripts/coal_gas_view.gd:11` | 表示文 | なし |
| `hp_panel.predict_monoxide` | 予測する CO %s %% | `game/scripts/coal_gas_view.gd:207` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |
| `hp_panel.tab.air` | 空気の分離 | `game/scripts/high_pressure_panel.gd:424` | 表示文（`_ready`） | なし |
| `hp_panel.tab.coke` | コークス炉ガス | `game/scripts/high_pressure_panel.gd:424` | 表示文（`_ready`） | なし |
| `hp_panel.op.air_liquefy` | 空気を液化する | `game/scripts/high_pressure_panel.gd:126`<br>`game/scripts/research_notebook.gd:1183`<br>`game/scripts/saved_text.gd:177` | 表示文 | なし |
| `hp_panel.op.air_boil_off` | 液体空気を蒸発させる | `game/scripts/high_pressure_panel.gd:127`<br>`game/scripts/research_notebook.gd:1184`<br>`game/scripts/saved_text.gd:178` | 表示文 | なし |
| `hp_panel.op.air_plant` | 分離装置を運転する | `game/scripts/high_pressure_panel.gd:128`<br>`game/scripts/research_notebook.gd:1185`<br>`game/scripts/saved_text.gd:179` | 表示文 | なし |
| `hp_panel.op.coke_water_wash` | 加圧の水で洗う | `game/scripts/high_pressure_panel.gd:129`<br>`game/scripts/research_notebook.gd:1186`<br>`game/scripts/saved_text.gd:180` | 表示文 | なし |
| `hp_panel.op.coke_ammonia_wash` | アンモニア水で洗う | `game/scripts/high_pressure_panel.gd:130`<br>`game/scripts/research_notebook.gd:1187`<br>`game/scripts/saved_text.gd:181` | 表示文 | なし |
| `hp_panel.op.coke_separate` | 低温で分ける | `game/scripts/high_pressure_panel.gd:131`<br>`game/scripts/research_notebook.gd:1188`<br>`game/scripts/saved_text.gd:182` | 表示文 | なし |
| `hp_panel.input.machine` | 機械 | `game/scripts/air_separation_view.gd:94` | 表示文（`_machine_choice`） | なし |
| `hp_panel.machine.linde` | Linde（絞り膨張） | `game/tests/hp1f22_smoke_test.gd:147`<br>`game/tests/hp1f22_smoke_test.gd:181` | 表示文（`air_bench`） | なし |
| `hp_panel.machine.claude` | Claude（膨張機） | `game/tests/hp1f22_smoke_test.gd:147` | 表示文（`air_bench`） | なし |
| `hp_panel.input.columns` | 塔 | `game/scripts/air_separation_view.gd:136` | 表示文（`_build_plant`） | なし |
| `hp_panel.columns.single` | 単塔 | `game/tests/hp1f22_smoke_test.gd:148` | 表示文（`air_bench`） | なし |
| `hp_panel.columns.double` | 複塔 | `game/tests/hp1f22_smoke_test.gd:148`<br>`game/tests/hp1f22_smoke_test.gd:181` | 表示文（`air_bench`） | なし |
| `hp_panel.input.column_stages` | 段数 %d | `game/scripts/air_separation_view.gd:143`<br>`game/scripts/air_separation_view.gd:143`<br>`game/scripts/high_pressure_panel.gd:1182` | 表示文（`_build_plant`） | `%d` |
| `hp_panel.input.air` | 空気 %s mol | `game/scripts/air_separation_view.gd:115`<br>`game/scripts/air_separation_view.gd:140`<br>`game/scripts/high_pressure_panel.gd:1177` | 表示文（`_build_liquefy`） | `%s` |
| `hp_panel.input.flow` | 流量 %s mol/s | `game/scripts/air_separation_view.gd:117`<br>`game/scripts/air_separation_view.gd:142`<br>`game/scripts/coke_oven_view.gd:106`<br>`game/scripts/high_pressure_panel.gd:1179`<br>`game/scripts/high_pressure_panel.gd:1199` | 表示文（`_build_liquefy`） | `%s` |
| `hp_panel.input.precool` | 予冷する | `game/scripts/air_separation_view.gd:105`<br>`game/scripts/coke_oven_view.gd:119`<br>`game/scripts/high_pressure_panel.gd:1187`<br>`game/scripts/high_pressure_panel.gd:1206` | ラベル・本文（`_precool_check`） | なし |
| `hp_panel.input.engine_fraction` | 膨張機に回す空気 %s %% | `game/scripts/air_separation_view.gd:118`<br>`game/scripts/air_separation_view.gd:145`<br>`game/scripts/high_pressure_panel.gd:1185` | 表示文（`_build_liquefy`） | `%s`, `%%` |
| `hp_panel.input.boil_fraction` | 蒸発させる割合 %s %% | `game/scripts/air_separation_view.gd:128`<br>`game/scripts/high_pressure_panel.gd:1189` | 表示文（`_build_boil_off`） | `%s`, `%%` |
| `hp_panel.input.first_column_stages` | 下の塔の段数 %d | `game/scripts/air_separation_view.gd:143`<br>`game/scripts/high_pressure_panel.gd:1182` | 表示文（`_build_plant`） | `%d` |
| `hp_panel.input.second_column_stages` | 上の塔の段数 %d | `game/scripts/air_separation_view.gd:144`<br>`game/scripts/high_pressure_panel.gd:1183` | 表示文（`_build_plant`） | `%d` |
| `hp_panel.input.ammonia_water` | アンモニア水 %s kg | `game/scripts/coke_oven_view.gd:98`<br>`game/scripts/high_pressure_panel.gd:1196` | 表示文（`_build_ammonia_wash`） | `%s` |
| `hp_panel.input.ethylene_temperature` | エチレン留分の温度 %d ℃ | `game/scripts/coke_oven_view.gd:107`<br>`game/scripts/high_pressure_panel.gd:1200` | 表示文（`_build_separate`） | `%d` |
| `hp_panel.input.methane_temperature` | メタン留分の温度 %d ℃ | `game/scripts/coke_oven_view.gd:108`<br>`game/scripts/high_pressure_panel.gd:1201` | 表示文（`_build_separate`） | `%d` |
| `hp_panel.input.liquid_nitrogen` | 液体窒素 %s mol | `game/scripts/coke_oven_view.gd:109`<br>`game/scripts/high_pressure_panel.gd:1202` | 表示文（`_build_separate`） | `%s` |
| `hp_panel.input.wash_temperature` | 洗いの温度 %d ℃ | `game/scripts/coke_oven_view.gd:110`<br>`game/scripts/high_pressure_panel.gd:1203` | 表示文（`_build_separate`） | `%d` |
| `hp_panel.input.wash_stages` | 洗いの段数 %d | `game/scripts/coke_oven_view.gd:111`<br>`game/scripts/high_pressure_panel.gd:1204` | 表示文（`_build_separate`） | `%d` |
| `hp_panel.input.expand_hydrogen` | 水素を膨張させて冷やす | `game/scripts/coke_oven_view.gd:114`<br>`game/scripts/high_pressure_panel.gd:1205` | ラベル・本文（`_build_separate`） | なし |
| `hp_panel.name.airliquid` | 液体空気 | `game/scripts/high_pressure_panel.gd:67` | 表示文 | なし |
| `hp_panel.name.airgas` | 空気 | `game/scripts/high_pressure_panel.gd:68` | 表示文 | なし |
| `hp_panel.name.airsoda` | ソーダの洗いの液 | `game/scripts/high_pressure_panel.gd:69` | 表示文 | なし |
| `hp_panel.name.airrest` | 残りの液 | `game/scripts/high_pressure_panel.gd:70` | 表示文 | なし |
| `hp_panel.name.airvapour` | 蒸発したガス | `game/scripts/high_pressure_panel.gd:71` | 表示文 | なし |
| `hp_panel.name.airn2` | 窒素 | `game/scripts/high_pressure_panel.gd:72` | 表示文 | なし |
| `hp_panel.name.airo2` | 酸素 | `game/scripts/high_pressure_panel.gd:73` | 表示文 | なし |
| `hp_panel.name.airwaste` | 廃ガス | `game/scripts/high_pressure_panel.gd:74` | 表示文 | なし |
| `hp_panel.name.coke_oven_gas` | コークス炉ガス | `game/scripts/high_pressure_panel.gd:75` | 表示文 | なし |
| `hp_panel.name.ammonia_water` | アンモニア水 | `game/scripts/high_pressure_panel.gd:76` | 表示文 | なし |
| `hp_panel.name.liquid_nitrogen` | 液体窒素 | `game/scripts/high_pressure_panel.gd:77` | 表示文 | なし |
| `hp_panel.name.cokewashed` | 水で洗ったガス | `game/scripts/high_pressure_panel.gd:78` | 表示文 | なし |
| `hp_panel.name.cokesweet` | アンモニア水で洗ったガス | `game/scripts/high_pressure_panel.gd:79` | 表示文 | なし |
| `hp_panel.name.cokeh2` | 水素 | `game/scripts/high_pressure_panel.gd:80` | 表示文 | なし |
| `hp_panel.name.cokec2h4` | エチレン留分 | `game/scripts/high_pressure_panel.gd:81` | 表示文 | なし |
| `hp_panel.name.cokech4` | メタン留分 | `game/scripts/high_pressure_panel.gd:82` | 表示文 | なし |
| `hp_panel.name.coketail` | 残りのガス | `game/scripts/high_pressure_panel.gd:83` | 表示文 | なし |
| `hp_panel.name.cokewater` | 洗いの水 | `game/scripts/high_pressure_panel.gd:84` | 表示文 | なし |
| `hp_panel.name.cokespent` | 使ったアンモニア水 | `game/scripts/high_pressure_panel.gd:85` | 表示文 | なし |
| `hp_panel.place.air_liquid_temperature` | 液体空気の温度 | `game/scripts/high_pressure_panel.gd:237` | 表示文 | なし |
| `hp_panel.place.air_gas_out` | 出るガス | `game/scripts/high_pressure_panel.gd:238` | 表示文 | なし |
| `hp_panel.place.air_nitrogen_out` | 窒素の出口 | `game/scripts/high_pressure_panel.gd:239` | 表示文 | なし |
| `hp_panel.place.air_oxygen_out` | 酸素の出口 | `game/scripts/high_pressure_panel.gd:240` | 表示文 | なし |
| `hp_panel.place.air_waste_out` | 廃ガスの出口 | `game/scripts/high_pressure_panel.gd:241` | 表示文 | なし |
| `hp_panel.place.air_drive` | 圧縮機の動力 | `game/scripts/high_pressure_panel.gd:242` | 表示文 | なし |
| `hp_panel.place.air_still_vapour` | 蒸発したガス | `game/scripts/high_pressure_panel.gd:243` | 表示文 | なし |
| `hp_panel.place.air_still_temperature` | 蒸留器の温度 | `game/scripts/high_pressure_panel.gd:244` | 表示文 | なし |
| `hp_panel.place.air_column_top` | 塔頂 | `game/scripts/high_pressure_panel.gd:245` | 表示文 | なし |
| `hp_panel.place.air_column_bottom` | 塔底 | `game/scripts/high_pressure_panel.gd:246` | 表示文 | なし |
| `hp_panel.place.coke_wash_drive` | 洗いのポンプ | `game/scripts/high_pressure_panel.gd:247` | 表示文 | なし |
| `hp_panel.place.coke_ammonia_regenerator` | アンモニア水の再生 | `game/scripts/high_pressure_panel.gd:248` | 表示文 | なし |
| `hp_panel.place.coke_ethylene_temperature` | エチレン留分の温度 | `game/scripts/high_pressure_panel.gd:249` | 表示文 | なし |
| `hp_panel.place.coke_methane_temperature` | メタン留分の温度 | `game/scripts/high_pressure_panel.gd:250` | 表示文 | なし |
| `hp_panel.place.coke_wash_temperature` | 窒素の洗いの温度 | `game/scripts/high_pressure_panel.gd:251` | 表示文 | なし |
| `hp_panel.place.coke_hydrogen_out` | 水素の出口 | `game/scripts/high_pressure_panel.gd:252` | 表示文 | なし |
| `hp_panel.place.coke_ethylene_out` | エチレン留分の出口 | `game/scripts/high_pressure_panel.gd:253` | 表示文 | なし |
| `hp_panel.place.coke_methane_out` | メタン留分の出口 | `game/scripts/high_pressure_panel.gd:254` | 表示文 | なし |
| `hp_panel.place.coke_tail_out` | 残りのガスの出口 | `game/scripts/high_pressure_panel.gd:255` | 表示文 | なし |
| `hp_panel.place.coke_cold_drive` | 冷やす動力 | `game/scripts/high_pressure_panel.gd:256` | 表示文 | なし |
| `hp_panel.refusal.cold_short` | 寒さが足りず、空気が液化しません。圧力を上げるか、膨張機を使ってください。 | `game/scripts/high_pressure_panel.gd:192` | 表示文 | なし |
| `hp_panel.refusal.exchanger_pinch` | 熱交換器の温度差が足りません。 | `game/scripts/high_pressure_panel.gd:193` | 表示文 | なし |
| `hp_panel.refusal.expander_wet` | 膨張機の中で液が出てしまいます。膨張の条件を変えてください。 | `game/scripts/high_pressure_panel.gd:194` | 表示文 | なし |
| `hp_panel.refusal.condenser_pinch` | 塔の凝縮器の温度差が足りません。上下の塔の圧力を見直してください。 | `game/scripts/high_pressure_panel.gd:195` | 表示文 | なし |
| `hp_panel.refusal.dewar_full` | 液体を入れる容器がいっぱいです。 | `game/scripts/high_pressure_panel.gd:196` | 表示文 | なし |
| `hp_panel.refusal.air_charge` | 空気の量が扱える範囲の外です。 | `game/scripts/high_pressure_panel.gd:197` | 表示文 | なし |
| `hp_panel.refusal.water_freezes` | ガスに水が残っているため、低温で凍ります。 | `game/scripts/high_pressure_panel.gd:198` | 表示文 | なし |
| `hp_panel.refusal.hydrogen_sulfide` | ガスに硫化水素が残っているため、低温で分けられません。 | `game/scripts/high_pressure_panel.gd:199` | 表示文 | なし |
| `hp_panel.refusal.ammonia_left` | ガスにアンモニアが残っているため、低温で分けられません。 | `game/scripts/high_pressure_panel.gd:200` | 表示文 | なし |
| `hp_panel.note.air_cold` | 液体の空気と酸素はとても冷たく、油と触れると燃えやすくなります。 | `game/scripts/air_separation_view.gd:75` | ラベル・本文（`_build_warnings`） | なし |
| `hp_panel.note.coke_toxic` | コークス炉ガスの一酸化炭素は有毒で、燃えやすいです。 | `game/scripts/coke_oven_view.gd:67` | ラベル・本文（`_build_warnings`） | なし |
| `hp_panel.note.coke_equilibrium` | 水素と窒素・メタン・一酸化炭素の平衡は、測定がないため暫定の計算です。 | `game/scripts/coke_oven_view.gd:14` | 表示文 | なし |
| `hp_panel.note.air_provisional` | 熱の漏れと複塔の下塔の圧力は、史料の読み方による暫定の値です。 | `game/scripts/air_separation_view.gd:13` | 表示文 | なし |
| `hp_panel.predict_oxygen` | 予測する酸素の純度 %s %% | `game/scripts/air_separation_view.gd:24` | 表示文 | `%s`, `%%` |
| `hp_panel.predict_nitrogen` | 予測する窒素の純度 %s %% | `game/scripts/air_separation_view.gd:25` | 表示文 | `%s`, `%%` |
| `hp_panel.predict_hydrogen` | 予測する水素の純度 %s %% | `game/scripts/coke_oven_view.gd:174` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |

## incident

画面・部品：incident

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `incident.cause.equipment_failure` | 設備の故障 | `game/scripts/incident_panel.gd:8`<br>`game/scripts/incident_panel.gd:86`<br>`game/scripts/planet.gd:442`<br>`game/scripts/planet.gd:447` | 表示文 | なし |
| `incident.cause.external_fire` | 外からの火 | `game/scripts/incident_panel.gd:9`<br>`game/scripts/planet.gd:443` | 表示文 | なし |
| `incident.cause.transport_accident` | 運搬の事故 | `game/scripts/incident_panel.gd:10`<br>`game/scripts/planet.gd:444` | 表示文 | なし |

## incident_log

画面・部品：incident_log

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `incident_log.title` | 事故の記録 | `game/scripts/incident_panel.gd:41`<br>`game/scripts/research_notebook.gd:135` | ラベル・本文（`_ready`） | なし |
| `incident_log.facility` | %s・%s | `game/scripts/incident_panel.gd:118` | 表示文（`_facility_label`） | `%s`, `%s` ← `[reg, str(TranslationServer.translate(name_key))]` |
| `incident_log.empty` | 記録された事故はありません。 | `game/scripts/incident_panel.gd:79` | ラベル・本文（`_ready`） | なし |
| `incident_log.col_day` | 日 | `game/scripts/incident_panel.gd:56` | 表示文（`_ready`） | なし |
| `incident_log.col_facility` | 施設 | `game/scripts/incident_panel.gd:57` | 表示文（`_ready`） | なし |
| `incident_log.col_cause` | 原因 | `game/scripts/incident_panel.gd:58` | 表示文（`_ready`） | なし |
| `incident_log.col_lost` | 失った在庫 | `game/scripts/incident_panel.gd:59` | 表示文（`_ready`） | なし |
| `incident_log.col_damage` | 施設の損傷 | `game/scripts/incident_panel.gd:60` | 表示文（`_ready`） | なし |
| `incident_log.col_nearby` | 近くの施設への被害 | `game/scripts/incident_panel.gd:61` | 表示文（`_ready`） | なし |
| `incident_log.col_compensation` | 都市への補償 | `game/scripts/incident_panel.gd:62` | 表示文（`_ready`） | なし |
| `incident_log.col_release` | 環境への放出 | `game/scripts/incident_panel.gd:63` | 表示文（`_ready`） | なし |
| `incident_log.col_advice` | 再発を防ぐ工夫 | `game/scripts/incident_panel.gd:64` | 表示文（`_ready`） | なし |
| `incident_log.release` | 気体 %s kg・土地 %s kg・川 %s kg | `game/scripts/incident_panel.gd:94` | ラベル・本文（`_ready`） | `%s`, `%s`, `%s` |
| `incident_log.advice.lightning_conductor` | 避雷針を付けると、外からの火の事故が減ります。 | `game/scripts/incident_panel.gd:17` | 表示文 | なし |
| `incident_log.advice.earth_mound` | 土堤を築くと、近くへの被害が減ります。 | `game/scripts/incident_panel.gd:18` | 表示文 | なし |
| `incident_log.advice.reduce_stock` | 在庫を減らすと、被害が小さくなります。 | `game/scripts/incident_panel.gd:19` | 表示文 | なし |
| `incident_log.advice.separate_storage` | 種類ごとに分けて保管すると、設備の故障の事故が減ります。 | `game/scripts/incident_panel.gd:20` | 表示文 | なし |
| `incident_log.advice.masonry` | 石造にすると、被害が小さくなります。 | `game/scripts/incident_panel.gd:21` | 表示文 | なし |
| `incident_log.advice.bund` | 防油堤を築くと、火災が広がりにくくなります。 | `game/scripts/incident_panel.gd:22` | 表示文 | なし |
| `incident_log.advice.water_seal_tank` | 水封の貯蔵槽にすると、漏れと火災が減ります。 | `game/scripts/incident_panel.gd:24` | 表示文 | なし |
| `incident_log.advice.ventilation_isolation` | 換気と火気を隔離すると、蒸気に火がつく事故が減ります。 | `game/scripts/incident_panel.gd:25` | 表示文 | なし |

## institution

画面・部品：institution

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `institution.name.heading` | 研究機関の名前 | `game/scripts/title.gd:75` | ラベル・本文（`show_name`） | なし |
| `institution.name.default` | 中央理化研究院 | `game/scripts/ledger.gd:176`<br>`game/scripts/research_jobs.gd:84`<br>`game/scripts/title.gd:78` | ラベル・本文（`refresh`） | なし |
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
| `lab_bench.color_names.white` | 白色 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.colorless` | 無色 | `game/scripts/lab_bench.gd:19`<br>`game/scripts/works_panel.gd:34` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.unspecified` | 色は未判定 | `game/scripts/lab_bench.gd:19` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.red` | 赤色 | `game/scripts/lab_bench.gd:20` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.orange` | 橙色 | `game/scripts/lab_bench.gd:20` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.yellow_orange` | 黄橙色 | `game/scripts/lab_bench.gd:20` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.yellow` | 黄色 | `game/scripts/lab_bench.gd:21` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.green` | 緑色 | `game/scripts/lab_bench.gd:21`<br>`game/scripts/works_panel.gd:34` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.blue` | 青色 | `game/scripts/lab_bench.gd:21` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.red_violet` | 赤紫色 | `game/scripts/lab_bench.gd:21` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.violet` | 紫色 | `game/scripts/lab_bench.gd:21` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.orange_red` | 橙赤色 | `game/scripts/lab_bench.gd:21` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.color_names.pale_green` | 淡緑色 | `game/scripts/lab_bench.gd:21`<br>`game/scripts/works_panel.gd:34` | 表示文（`COLOR_NAMES`） | なし |
| `lab_bench.notice_text.quantitative_acid_trap_stripping_recovery` | 酸で全量を捕集して測った、追い出し側の回収率です。 | `game/scripts/lab_bench.gd:26` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.approximate_model` | 近似で計算しています。物性・体積・装置の条件は簡略化しています。 | `game/scripts/lab_bench.gd:27` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.no_kinetics` | 平衡の状態を即座に求めています。反応の速さや到達までの時間は含めていません。 | `game/scripts/lab_bench.gd:28` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.gas_reactions_not_modeled` | 気体が関わる反応は、計算に含めていません。 | `game/scripts/lab_bench.gd:29` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.dry_residue_unidentified` | 乾燥して残った固体が何の物質かは、判別できません。 | `game/scripts/lab_bench.gd:30` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.ideal_filter` | 理想ろ過：固体を完全に分け、ろ紙に残る液体は数えません。 | `game/scripts/lab_bench.gd:31` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.evaporation_approximation` | 蒸発は、指定した熱の配分による近似です。気液平衡は含めていません。 | `game/scripts/lab_bench.gd:32` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.indicator_probe_approximation` | 指示薬は、試料を変化させずに色だけを調べる道具として扱います。 | `game/scripts/lab_bench.gd:33` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.equilibrium_unavailable` | この条件では、平衡の計算結果が得られません。 | `game/scripts/lab_bench.gd:34` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.ph_unavailable` | この条件では pH を測定できません。 | `game/scripts/lab_bench.gd:35` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.uncalibrated_instrument` | 未校正の計器です。測定値が偏っている可能性があります。 | `game/scripts/lab_bench.gd:36` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.color_model_unavailable` | この条件では指示薬の色を判定できません。 | `game/scripts/lab_bench.gd:37` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.reaction_heat_unevaluated` | 溶解熱・結晶化熱・反応熱は含めていません（ゲーム上の簡略化）。 | `game/scripts/lab_bench.gd:38` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.retained_mother_liquor_approximation` | 湿式ろ過で残る母液の量は、装置の設定による近似です。ろ過の速さや粒径は含めていません。 | `game/scripts/lab_bench.gd:39` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.wash_displacement_approximation` | 洗浄で母液が入れ替わる量は近似です。結晶に取り込まれた液や不純物は含めていません。 | `game/scripts/lab_bench.gd:40` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.flame_probe_approximation` | 炎色反応では試料を消費せず、色だけを調べます。検出限界・強度・遮蔽の比は、ゲーム上の仮の値です。 | `game/scripts/lab_bench.gd:41` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.notice_text.concentrated_solution_extrapolation` | 濃い溶液では、計算式の有効範囲の外まで延ばして推算しています。数値は目安として見てください。 | `game/scripts/lab_bench.gd:42` | 表示文（`NOTICE_TEXT`） | なし |
| `lab_bench.ready.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:174` | エラー表示（`_ready`） | なし |
| `lab_bench.ready.text` | 課題の試料を調べられます | `game/scripts/lab_bench.gd:188`<br>`game/scripts/lab_bench.gd:685` | 表示文（`_ready`） | なし |
| `lab_bench.ready.text_2` | 自由に実験を始められます | `game/scripts/lab_bench.gd:188`<br>`game/scripts/lab_bench.gd:685` | 表示文（`_ready`） | なし |
| `lab_bench.build_ui.hint` | ヒント：少量を別の容器に取り分け、必要なら水で薄めて試薬を加えます。観察や測定の結果は、研究ノートに記録します。 | `game/scripts/lab_bench.gd:204` | ラベル・本文（`_build_ui`） | なし |
| `lab_bench.build_ui.button` | 閉じる | `game/scripts/lab_bench.gd:206` | 表示文（`_build_ui`） | なし |
| `lab_bench.build_ui.status_label` | 実験台を準備しています… | `game/scripts/lab_bench.gd:212` | ラベル・本文（`_build_ui`） | なし |
| `lab_bench.build_header.label` | 実験台 | `game/scripts/lab_bench.gd:254` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button` | アンモニアの回収 | `game/scripts/lab_bench.gd:289` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_2` | 化学式ラボ | `game/scripts/lab_bench.gd:300` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_3` | 保存 | `game/scripts/lab_bench.gd:261` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.text` | ✓ 課題・実験・研究ノートを保存しました | `game/scripts/lab_bench.gd:265` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_4` | 読込 | `game/scripts/lab_bench.gd:270` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.text_2` | ✓ 課題・実験・研究ノートを読み込みました | `game/scripts/lab_bench.gd:277` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.button_5` | 初期化 | `game/scripts/lab_bench.gd:282` | 表示文（`_build_header`） | なし |
| `lab_bench.build_header.experiment_screens` | 実験の画面 ▾ | `game/scripts/lab_bench.gd:310` | ラベル・本文（`_build_experiment_menu`） | なし |
| `lab_bench.build_library.content` | 試薬・器具 | `game/scripts/lab_bench.gd:332`<br>`game/scripts/sulfuric_panel.gd:131` | 表示文（`_build_library`） | なし |
| `lab_bench.build_library.label` | 試薬を選ぶと、状態を確認できます | `game/scripts/lab_bench.gd:333` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.label_2` | 試薬棚 | `game/scripts/lab_bench.gd:338` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.label_3` | 測定・操作器具 | `game/scripts/lab_bench.gd:341` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.label_4` | 指示薬 | `game/scripts/lab_bench.gd:344`<br>`game/scripts/lab_bench.gd:462`<br>`game/scripts/lab_bench.gd:1231` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_library.text` | ↕ スクロールで試薬・器具を表示<br>正体のわからない試料は、観察と測定で調べます。 | `game/scripts/lab_bench.gd:346` | ラベル・本文（`_build_library`） | なし |
| `lab_bench.build_bench.content` | 実験台 | `game/scripts/lab_bench.gd:350` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_bench.button` | ノートに記録 | `game/scripts/lab_bench.gd:361` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_bench.button_2` | 混ぜる | `game/scripts/high_pressure_panel.gd:108`<br>`game/scripts/lab_bench.gd:362`<br>`game/scripts/research_notebook.gd:1163`<br>`game/scripts/saved_text.gd:159` | 表示文 | なし |
| `lab_bench.build_bench.button_3` | 観察 | `game/scripts/lab_bench.gd:363` | ボタン（`_build_bench`） | なし |
| `lab_bench.build_bench.text` | ≈ は液量と温度の概算です。正確な値は計器で測ってください。<br>外観だけでは、物質名・純度・組成はわかりません。 | `game/scripts/lab_bench.gd:370` | ラベル・本文（`_build_bench`） | なし |
| `lab_bench.build_bench.button_4` | 手順を保存 | `game/scripts/lab_bench.gd:373` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_bench.button_5` | 条件を 1 つ変えて再実験 | `game/scripts/lab_bench.gd:374` | 表示文（`_build_bench`） | なし |
| `lab_bench.build_operations.content` | 対象と操作 | `game/scripts/lab_bench.gd:378` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button` | 移す・量る | `game/scripts/lab_bench.gd:391` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_2` | 加熱・恒温 | `game/scripts/lab_bench.gd:391` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_3` | 測定 | `game/scripts/lab_bench.gd:391` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option` | 移す元 | `game/scripts/lab_bench.gd:400` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_2` | 移す先 | `game/scripts/lab_bench.gd:401`<br>`game/scripts/nitric_view.gd:495`<br>`game/scripts/petroleum_lab_panel.gd:447`<br>`game/scripts/petroleum_lab_panel.gd:946`<br>`game/scripts/rubber_view.gd:393`<br>`game/scripts/rubber_view.gd:713` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_3` | 取り出す相 | `game/scripts/lab_bench.gd:402` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text` | 液相 | `game/scripts/lab_bench.gd:403` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_2` | 固相 | `game/scripts/lab_bench.gd:403` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_3` | 懸濁液 | `game/scripts/lab_bench.gd:403` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_4` | 分注器具 | `game/scripts/lab_bench.gd:405` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_4` | メスシリンダー（100 mL） | `game/scripts/lab_bench.gd:406` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_5` | メスピペット（10 mL） | `game/scripts/lab_bench.gd:406` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_6` | 駒込ピペット（5 mL） | `game/scripts/lab_bench.gd:406` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_7` | 秤量皿（質量指定） | `game/scripts/lab_bench.gd:406` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.dispensing_tool_tooltip_text` | 器具の許容誤差と残液は数えず、正確に量り取ったものとして扱います。体積は溶媒の液量を基準にした近似です。 | `game/scripts/lab_bench.gd:408` | ツールチップ（`_build_operations`） | なし |
| `lab_bench.build_operations.amount` | 取り出す量 | `game/scripts/lab_bench.gd:409` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_5` | ろ液の受け先 | `game/scripts/lab_bench.gd:415` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_6` | 使用するろ紙 | `game/scripts/lab_bench.gd:416` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_7` | ろ過方式 | `game/scripts/lab_bench.gd:417` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_8` | 湿式ろ過（付着母液あり） | `game/scripts/lab_bench.gd:418` | 選択肢（`_build_operations`） | なし |
| `lab_bench.build_operations.option_9` | 理想ろ過（付着液なし） | `game/scripts/lab_bench.gd:419` | 選択肢（`_build_operations`） | なし |
| `lab_bench.build_operations.button_4` | 選択中の容器をろ過 | `game/scripts/lab_bench.gd:422` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.text_8` | △ 付着母液 5%・洗浄での置換 98% は、装置の仮の近似値です。固体・母液・排液は失われず、ろ紙か容器に残ります。 | `game/scripts/lab_bench.gd:423` | ラベル・本文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_9` | 洗浄液に固体が混じっているときは、液相だけを別の容器に分取してから使います。 | `game/scripts/lab_bench.gd:424` | ラベル・本文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_10` | 洗浄液 | `game/scripts/lab_bench.gd:425` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_11` | 洗浄の排液先 | `game/scripts/lab_bench.gd:426` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.wash_amount` | 洗浄液量（溶媒基準） | `game/scripts/lab_bench.gd:427` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_5` | ろ紙の結晶を洗う | `game/scripts/lab_bench.gd:428` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_6` | 指定量を移す | `game/scripts/lab_bench.gd:431` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_7` | ▸ ろ過 | `game/scripts/lab_bench.gd:434`<br>`game/scripts/lab_bench.gd:517` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.option_12` | 操作 | `game/scripts/lab_bench.gd:436`<br>`game/scripts/lab_bench.gd:1098` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_10` | ヒーターの設定 | `game/scripts/lab_bench.gd:437` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_11` | 時間指定の蒸発 | `game/scripts/lab_bench.gd:437` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_12` | 溶媒量指定の蒸発 | `game/scripts/lab_bench.gd:437` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.text_13` | 選択中の容器を乾燥 | `game/scripts/lab_bench.gd:437` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.evap_water` | 取り除く溶媒量（水基準） | `game/scripts/lab_bench.gd:440` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.evap_seconds` | 蒸発の時間 | `game/scripts/lab_bench.gd:441` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.evap_power` | 蒸発の出力 | `game/scripts/lab_bench.gd:442` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.bath` | 恒温槽 | `game/scripts/lab_bench.gd:443` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_8` | 温度を設定 | `game/scripts/lab_bench.gd:447` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_9` | 槽を外す | `game/scripts/lab_bench.gd:448` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.power` | ヒーター | `game/scripts/lab_bench.gd:449` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_10` | 加熱を設定 | `game/scripts/lab_bench.gd:454`<br>`game/scripts/lab_bench.gd:1072` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_11` | 停止 | `game/scripts/lab_bench.gd:455` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.option_13` | 計器 | `game/scripts/lab_bench.gd:459`<br>`game/scripts/lab_bench.gd:1224` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.tare` | 天秤の風袋 | `game/scripts/lab_bench.gd:460` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_12` | 指示薬の色を調べる | `game/scripts/lab_bench.gd:463` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_13` | 炎色反応を観察 | `game/scripts/lab_bench.gd:464` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.indicator_note` | 指示薬は、試料を変化させずに色を調べるだけです。数値は測りません。 | `game/scripts/lab_bench.gd:466` | ラベル・本文（`_build_operations`） | なし |
| `lab_bench.build_operations.button_14` | 選択中の容器を測定 | `game/scripts/lab_bench.gd:469` | ボタン（`_build_operations`） | なし |
| `lab_bench.build_operations.button_15` | ▸ 測定履歴（未測定） | `game/scripts/lab_bench.gd:470` | 表示文（`_build_operations`） | なし |
| `lab_bench.build_operations.history_toggle_tooltip_text` | 過去の読取値です。いまの状態は測り直してください。最新 3 件を表示。 | `game/scripts/lab_bench.gd:472` | ツールチップ（`_build_operations`） | なし |
| `lab_bench.update_history_heading.text` |  測定履歴（最新 %d 件） | `game/scripts/lab_bench.gd:510` | ラベル・本文（`_update_history_heading`） | `%d` ← `count` |
| `lab_bench.toggle_filter.toggle_text` | ▾ ろ過 | `game/scripts/lab_bench.gd:517` | ラベル・本文（`_toggle_filter`） | なし |
| `lab_bench.build_notebook.label` | 研究ノート | `game/scripts/lab_bench.gd:543` | ラベル・本文（`_build_notebook`） | なし |
| `lab_bench.build_notebook.log_count` | 操作 0 件 | `game/scripts/lab_bench.gd:544` | ラベル・本文（`_build_notebook`） | なし |
| `lab_bench.build_notebook.label_2` | 時間を進める | `game/scripts/lab_bench.gd:552` | ラベル・本文（`_build_notebook`） | なし |
| `lab_bench.perform.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:568`<br>`game/scripts/lab_bench.gd:644` | エラー表示（`perform`） | なし |
| `lab_bench.perform.text` | ✓ 操作を記録しました | `game/scripts/lab_bench.gd:576` | 表示文（`perform`） | なし |
| `lab_bench.save_experiment.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:621` | エラー表示（`save_experiment`） | なし |
| `lab_bench.save_experiment.error_2` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/lab_bench.gd:628` | 表示文（`save_experiment`） | なし |
| `lab_bench.save_experiment.error_3` | 保存できませんでした。保存先の空き容量と書き込み権限を確かめてください。 | `game/scripts/lab_bench.gd:631` | 表示文（`save_experiment`） | なし |
| `lab_bench.save_experiment.error_4` | 実験記録を書き込めませんでした。保存先の空き容量を確かめてください。 | `game/scripts/lab_bench.gd:637` | 表示文（`save_experiment`） | なし |
| `lab_bench.save_experiment.text` | ✓ 実験記録を保存しました | `game/scripts/lab_bench.gd:638` | 表示文（`save_experiment`） | なし |
| `lab_bench.load_experiment.error` | 保存された実験記録がありません。先に「保存」を押してください。 | `game/scripts/lab_bench.gd:646` | エラー表示（`load_experiment`） | なし |
| `lab_bench.load_experiment.error_2` | 保存された実験記録を開けませんでした。 | `game/scripts/lab_bench.gd:649` | 表示文（`load_experiment`） | なし |
| `lab_bench.load_experiment.error_3` | 実験記録を読み込めませんでした。 | `game/scripts/lab_bench.gd:654` | 表示文（`load_experiment`） | なし |
| `lab_bench.load_experiment.text` | ✓ 保存した実験記録を読み込み、操作を再現しました | `game/scripts/lab_bench.gd:664` | 表示文（`load_experiment`） | なし |
| `lab_bench.accept_state.error` | 容器の状態を読み込めませんでした。「初期化」を押してください。 | `game/scripts/lab_bench.gd:691` | エラー表示（`_accept_state`） | なし |
| `lab_bench.render_library.label` | ・恒温槽 ／ ヒーター | `game/scripts/lab_bench.gd:735` | ラベル・本文（`_render_library`） | なし |
| `lab_bench.render_library.label_2` | ・ろ紙 | `game/scripts/lab_bench.gd:736` | ラベル・本文（`_render_library`） | なし |
| `lab_bench.render_library.instrument_item` | ・%s | `game/scripts/lab_bench.gd:734` | ラベル・本文（`_render_library`） | `%s` ← `str(instrument.label)` |
| `lab_bench.render_cards.volume_tooltip_text` | 容量 %.0f mL。液面の高さは容量に対する割合です。数値は溶媒の液量を基準にした概算です。 | `game/scripts/lab_bench.gd:787` | ツールチップ（`_render_cards`） | `%.0f` ← `float(vessel.get("capacity_ml"` |
| `lab_bench.render_cards.bath` | 槽なし | `game/scripts/lab_bench.gd:789`<br>`game/scripts/lab_bench.gd:853` | 表示文（`_render_cards`） | なし |
| `lab_bench.render_cards.bath_2` | 槽 %.1f °C | `game/scripts/lab_bench.gd:791`<br>`game/scripts/lab_bench.gd:855` | 表示文（`_render_cards`） | `%.1f` ← `(float(vessel.bath_k)` |
| `lab_bench.render_cards.appearance_text` | 未観察 | `game/scripts/lab_bench.gd:795`<br>`game/scripts/lab_bench.gd:859` | 表示文（`_render_cards`） | なし |
| `lab_bench.render_cards.text` |  ／ 指示薬  | `game/scripts/lab_bench.gd:800` | 表示文（`_render_cards`） | なし |
| `lab_bench.render_selection.tooltip` | <br>液量と温度は概算です。指示薬の色は、その時点の観測値です。 | `game/scripts/lab_bench.gd:861` | ツールチップ（`_render_selection`） | なし |
| `lab_bench.render_selection.label` | まだ測っていません。計器で測ってください。 | `game/scripts/lab_bench.gd:875` | ラベル・本文（`_render_selection`） | なし |
| `lab_bench.render_log.log_count_text` | 操作 %d 件 ／ 行をクリックすると詳細を表示 | `game/scripts/lab_bench.gd:895` | ラベル・本文（`_render_log`） | `%d` ← `entries.size()` |
| `lab_bench.render_log.text` | △ 注意（初回）： | `game/scripts/lab_bench.gd:912` | 表示文（`_render_log`） | なし |
| `lab_bench.render_log.text_2` | 観察： | `game/scripts/lab_bench.gd:938` | 表示文（`_render_log`） | なし |
| `lab_bench.render_log.text_3` | 指示薬：%s → %s | `game/scripts/lab_bench.gd:944` | 表示文（`_render_log`） | `%s`, `%s` ← `[_indicator_name(str(reading.get("indicator", ""))), _color_name(str(reading.get("color", "Unspecified")))]` |
| `lab_bench.render_log.label` | 記録はまだありません。試薬を移し、混合・観察・測定を試してください。 | `game/scripts/lab_bench.gd:951` | ラベル・本文（`_render_log`） | なし |
| `lab_bench.render_log.warning_band_text` | △ 平衡は 25 °C で計算 ／ 熱は 15〜35 °C の範囲 ／ 分注の誤差は数えていません ／ 注意 %d 種（詳細はマウスを重ねると表示） | `game/scripts/lab_bench.gd:952` | ラベル・本文（`_render_log`） | `%d` ← `warnings.size()` |
| `lab_bench.render_log.warning_band_tooltip_text` | 体積は溶媒の液量を基準にした近似です。器具の許容誤差と残液は数えていません。<br> | `game/scripts/lab_bench.gd:953` | ツールチップ（`_render_log`） | なし |
| `lab_bench.transfer.error` | 固相は体積で分取できません。分注器具で「秤量皿（質量指定）」を選び、g で量を指定してください。 | `game/scripts/lab_bench.gd:1009` | エラー表示（`_transfer`） | なし |
| `lab_bench.transfer.error_2` | 移す元の液量が足りません。取り出す量を減らすか、別の容器を移す元に選んでください。 | `game/scripts/lab_bench.gd:1014` | 表示文（`_transfer`） | なし |
| `lab_bench.sync_heat_mode.heater` | 下の「時間を進める」で加熱が進みます。<br>熱の計算範囲は 15〜35 °C です。ヒーターの熱を蒸発に回す割合は 0% です。 | `game/scripts/lab_bench.gd:1065` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate` | △ 指定した時間、すべての容器と他の加熱器も進みます。蒸発は、出力を潜熱に配分する近似です。反応熱は含めていません。 | `game/scripts/lab_bench.gd:1066` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate_amount` | △ 水を基準にした量の溶媒を取り除きます。気液平衡と反応熱は含めていません。 | `game/scripts/lab_bench.gd:1067` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.dry` | △ 付着した水（自由水）だけを除いた、残りの固体です。結晶水の脱離と、固体の相の同定は扱っていません。 | `game/scripts/lab_bench.gd:1068` | 表示文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate_2` | 指定時間の蒸発 | `game/scripts/lab_bench.gd:1072` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.evaporate_amount_2` | 指定量の蒸発 | `game/scripts/lab_bench.gd:1072` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.dry_2` | 乾燥する | `game/scripts/lab_bench.gd:1072` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.sync_heat_mode.text` | 実行 | `game/scripts/lab_bench.gd:1072` | ラベル・本文（`_sync_heat_mode`） | なし |
| `lab_bench.choose_indicator.text` | 指示薬を選びました | `game/scripts/lab_bench.gd:1089` | 表示文（`_choose_indicator`） | なし |
| `lab_bench.operation_text.text` | 固相 | `game/scripts/lab_bench.gd:1104` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_2` | %s → %s ／ %s を移す | `game/scripts/lab_bench.gd:1105` | 表示文（`_operation_text`） | `%s`, `%s`, `%s` ← `[_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), quantity]` |
| `lab_bench.operation_text.text_3` | %s → %s ／ %.3f g を分取 | `game/scripts/lab_bench.gd:1107` | 表示文（`_operation_text`） | `%s`, `%s`, `%.3f` ← `[_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("to", ""))), float(data.get("mass_kg", 0)) * 1000]` |
| `lab_bench.operation_text.text_4` |  ／ 混合 | `game/scripts/lab_bench.gd:1109` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_5` |  ／ 観察 | `game/scripts/lab_bench.gd:1111` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_6` |  ／ 恒温槽を外す | `game/scripts/lab_bench.gd:1113` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_7` |  ／ 恒温槽を %.1f °C に設定 | `game/scripts/lab_bench.gd:1113` | 表示文（`_operation_text`） | `%.1f` ← `(float(data.temperature_k)` |
| `lab_bench.operation_text.text_8` | %s ／ 加熱 %.0f W | `game/scripts/lab_bench.gd:1115` | 表示文（`_operation_text`） | `%s`, `%.0f` ← `[vessel, float(data.get("power_w", 0))]` |
| `lab_bench.operation_text.text_9` | 時間を %.0f s 進めた | `game/scripts/lab_bench.gd:1117` | 表示文（`_operation_text`） | `%.0f` ← `float(data.get("seconds"` |
| `lab_bench.operation_text.text_10` | %s → %s + ろ紙 ／ ろ過 | `game/scripts/lab_bench.gd:1119` | 表示文（`_operation_text`） | `%s`, `%s` ← `[_vessel_name(str(data.get("from", ""))), _vessel_name(str(data.get("filtrate", "")))]` |
| `lab_bench.operation_text.text_11` |  ／ 炎色反応 | `game/scripts/lab_bench.gd:1123` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_12` |  ／ 湿式ろ過（付着母液あり） | `game/scripts/lab_bench.gd:1125` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_13` | %s ／ %s %.1f mL で洗浄 | `game/scripts/lab_bench.gd:1127` | 表示文（`_operation_text`） | `%s`, `%s`, `%.1f` ← `[_vessel_name(str(data.get("paper", ""))), _vessel_name(str(data.get("wash", ""))), float(data.get("wash_water_kg", 0)) * 1000]` |
| `lab_bench.operation_text.text_14` | %s ／ 蒸発 %.0f s（出力 %.0f W） | `game/scripts/lab_bench.gd:1129` | 表示文（`_operation_text`） | `%s`, `%.0f`, `%.0f` ← `[vessel, float(data.get("seconds", 0)), float(data.get("power_w", 0))]` |
| `lab_bench.operation_text.text_15` | %s ／ 水基準で %.1f mL を蒸発 | `game/scripts/lab_bench.gd:1131` | 表示文（`_operation_text`） | `%s`, `%.1f` ← `[vessel, float(data.get("water_kg", 0)) * 1000]` |
| `lab_bench.operation_text.text_16` |  ／ 乾燥 | `game/scripts/lab_bench.gd:1133` | 表示文（`_operation_text`） | なし |
| `lab_bench.operation_text.text_17` | 記録された操作 | `game/scripts/lab_bench.gd:1136` | 表示文（`_operation_text`） | なし |
| `lab_bench.measurement_parts.calibration` | 校正済み | `game/scripts/elec_panel.gd:651`<br>`game/scripts/elec_panel.gd:1107`<br>`game/scripts/lab_bench.gd:1159` | 操作結果の表示（`_render_instruments`） | なし |
| `lab_bench.measurement_parts.text` | 未校正 | `game/scripts/elec_panel.gd:651`<br>`game/scripts/lab_bench.gd:1159` | 操作結果の表示（`_render_instruments`） | なし |
| `lab_bench.measurement_text.text` | %s：%s<br>分解能 %s ／ %s ／ 測定時刻 t = %.0f s | `game/scripts/lab_bench.gd:1173` | 表示文（`_measurement_text`） | `%s`, `%s`, `%s`, `%s`, `%.0f` |
| `lab_bench.measurement_tooltip.text` | ± は標準不確かさ（u）です。誤差の上限 %s %s ／ 分解能 %s %s ／ %s<br>測定時刻 t = %.0f s。過去の読取値で、いまの値ではありません。 | `game/scripts/lab_bench.gd:1181` | 表示文（`_measurement_tooltip`） | `%s`, `%s`, `%s`, `%s`, `%s`, `%.0f` |
| `lab_bench.observation_text.text` | 観察（この観察の詳細は表示できません） | `game/scripts/lab_bench.gd:1195` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_2` | 刺激臭のある気体が出ている | `game/scripts/lab_bench.gd:1197` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_3` | 気体が出なくなった | `game/scripts/lab_bench.gd:1198` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_4` | 目立った変化なし | `game/scripts/lab_bench.gd:1199` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_5` | 沈殿が現れた（%s） | `game/scripts/lab_bench.gd:1200` | 表示文（`_observation_text`） | `%s` ← `_color_name(str(details.get("color"` |
| `lab_bench.observation_text.text_6` | 固体が見えなくなった | `game/scripts/lab_bench.gd:1201` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_7` | 濁りが見られる（%s） | `game/scripts/lab_bench.gd:1202` | 表示文（`_observation_text`） | `%s` ← `_color_name(str(details.get("color"` |
| `lab_bench.observation_text.text_8` | 固体が見られる（%s） | `game/scripts/lab_bench.gd:1203` | 表示文（`_observation_text`） | `%s` ← `_color_name(str(details.get("color"` |
| `lab_bench.observation_text.text_9` | 液面が下がった | `game/scripts/lab_bench.gd:1204` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_10` | 炎色： | `game/scripts/lab_bench.gd:1205` | 表示文（`_observation_text`） | なし |
| `lab_bench.observation_text.text_11` | 強い黄色の炎にかくれて、ほかの色が出ているかは判別できません | `game/scripts/lab_bench.gd:1206` | 表示文（`_observation_text`） | なし |
| `lab_bench.notice_text.text` | 分注器具の許容誤差と残液は数えず、正確に量り取ったものとして扱います。体積は溶媒の液量を基準にした近似です。 | `game/scripts/lab_bench.gd:1212` | 表示文（`_notice_text`） | なし |
| `lab_bench.notice_text.text_2` | この結果には、近似が含まれています。 | `game/scripts/lab_bench.gd:1216`<br>`game/scripts/lab_bench.gd:1217` | 表示文（`_notice_text`） | なし |
| `lab_bench.vessel_name.text` | 容器 | `game/scripts/lab_bench.gd:1235`<br>`game/scripts/lab_bench.gd:1235` | 表示文（`_vessel_name`） | なし |
| `lab_bench.show_error.status_label_text` | ! 操作できませんでした | `game/scripts/lab_bench.gd:1265` | 操作結果の表示（`_show_error`） | なし |
| `lab_bench.show_result_error.error` | この操作はいまはできません。 | `game/scripts/lab_bench.gd:1273` | エラー表示（`_show_result_error`） | なし |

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
| `ledger.categories.wages` | 人件費 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:15`<br>`game/scripts/ledger.gd:17`<br>`game/scripts/ledger.gd:18`<br>`game/scripts/location_cost_chart.gd:14` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.reagents` | 試薬 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:15`<br>`game/scripts/ledger.gd:17`<br>`game/scripts/ledger.gd:18` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.survey` | 調査 | `game/scripts/ledger.gd:14`<br>`game/scripts/ledger.gd:17` | 表示文（`CATEGORIES`） | なし |
| `ledger.categories.upkeep` | 維持費 | `game/scripts/ledger.gd:19`<br>`game/scripts/ledger.gd:19`<br>`game/scripts/location_cost_chart.gd:14` | 表示文（`CATEGORIES`） | なし |
| `ledger.loan_names.small` | 小口 | `game/scripts/saved_text.gd:555` | 表示文 | なし |
| `ledger.loan_names.medium` | 中口 | `game/scripts/saved_text.gd:556` | 表示文 | なし |
| `ledger.loan_names.large` | 大口 | `game/scripts/saved_text.gd:557` | 表示文 | なし |
| `ledger.loan_names.long` | 長期借入 | `game/scripts/saved_text.gd:558` | 表示文 | なし |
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
| `location_cost_chart.names.names` | 原料 | `game/scripts/location_cost_chart.gd:7`<br>`game/scripts/location_cost_chart.gd:14` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_2` | 燃料 | `game/scripts/location_cost_chart.gd:7`<br>`game/scripts/location_cost_chart.gd:14` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_3` | アンモニア補給 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_4` | 処分 | `game/scripts/location_cost_chart.gd:7`<br>`game/scripts/location_cost_chart.gd:14` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_5` | 熱・排出 | `game/scripts/location_cost_chart.gd:7` | 表示文（`NAMES`） | なし |
| `location_cost_chart.names.names_6` | 輸送 | `game/scripts/location_cost_chart.gd:7`<br>`game/scripts/location_cost_chart.gd:14` | 表示文（`NAMES`） | なし |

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
| `location_map.draw.legend` | 比較に使える、調べた供給源がありません | `game/scripts/location_map.gd:128` | 表示文（`_draw`） | なし |
| `location_map.get_tooltip.text` | 候補 #%d<br>東 %.2f km ／ 南 %.2f km | `game/scripts/location_map.gd:144` | 表示文（`_get_tooltip`） | `%d`, `%.2f`, `%.2f` ← `[int(item.id), float(item.x_m)/1000.0, float(item.z_m)/1000.0]` |
| `location_map.get_tooltip.text_2` | 候補 #%d ／ %s<br>%s 銀/t-Na₂CO₃<br>東 %.2f km ／ 南 %.2f km<br>△ 仮の値（ゲーム上の簡略化） | `game/scripts/location_map.gd:150` | 表示文（`_get_tooltip`） | `%d`, `%s`, `%s`, `%.2f`, `%.2f` ← `[int(item.id), route_label,Bar.grouped(str(roundi(float(item.total_cost_per_t)))),float(item.x_m)/1000.0,float(item.z_m)/1000.0]` |
| `location_map.get_tooltip.text_3` | 硫酸塩法 | `game/scripts/location_map.gd:149` | 表示文（`_get_tooltip`） | なし |
| `location_map.get_tooltip.text_4` | アンモニア法 | `game/scripts/location_map.gd:149` | 表示文（`_get_tooltip`） | なし |
| `location_map.get_tooltip.text_5` | 候補の数値をクリックすると、内訳と調達経路を表示します。 | `game/scripts/location_map.gd:151` | 表示文（`_get_tooltip`） | なし |

## location_price_chart

画面・部品：立地の比較：価格グラフ

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `location_price_chart.draw.legend` | 銀/t | `game/scripts/location_price_chart.gd:40` | 表示文（`_draw`） | なし |

## location_study

画面・部品：立地の比較

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `location_study.build_ui.label` | 立地比較 | `game/scripts/location_study.gd:238`<br>`game/scripts/location_study.gd:238` | 表示文（`_build_ui`） | なし |
| `location_study.build_ui.notice` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 製品 1 t（Na₂CO₃）あたり | `game/scripts/location_study.gd:242`<br>`game/scripts/location_study.gd:741` | ラベル・本文（`_build_ui`） | なし |
| `location_study.build_ui.text` | 研究前 | `game/scripts/location_study.gd:253` | 表示文（`_build_ui`） | なし |
| `location_study.build_ui.text_2` | 研究後 | `game/scripts/location_study.gd:253` | 表示文（`_build_ui`） | なし |
| `location_study.build_ui.text_3` | 経路：すべて | `game/scripts/location_study.gd:263` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_4` | 経路：鹹水 | `game/scripts/location_study.gd:263` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_5` | 経路：石灰石 | `game/scripts/location_study.gd:263` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_6` | 経路：硫黄 | `game/scripts/location_study.gd:263` | 選択肢（`_build_ui`） | なし |
| `location_study.build_ui.text_7` | 経路：燃料 | `game/scripts/location_study.gd:263` | 選択肢（`_build_ui`） | なし |
| `location_study.build_controls.panel` | 比較条件 | `game/scripts/location_study.gd:289` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.option` | 製法 | `game/scripts/location_study.gd:294` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.text` | 両方比較（安い方） | `game/scripts/location_study.gd:296` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_2` | 硫酸塩法 | `game/scripts/location_study.gd:296`<br>`game/scripts/location_study.gd:2019` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_3` | アンモニア法 | `game/scripts/location_study.gd:296`<br>`game/scripts/location_study.gd:2019` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.option_2` | アンモニア回収の運転条件 | `game/scripts/location_study.gd:341` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.label` | アンモニアの回収 | `game/scripts/location_study.gd:353` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.label_2` | アンモニアの吸収 | `game/scripts/location_study.gd:359` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.option_3` | 硫酸塩法の硫酸 | `game/scripts/location_study.gd:374` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.text_4` | 安い方を自動で選ぶ | `game/scripts/location_study.gd:375` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_5` | 硫酸を購入 | `game/scripts/location_study.gd:375` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_6` | 硫黄から現地で製造 | `game/scripts/location_study.gd:375` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.option_4` | 廃棄物の扱い | `game/scripts/location_study.gd:376` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.text_7` | 敷地内で処分（容量は数えない） | `game/scripts/location_study.gd:377` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.text_8` | 都市へ搬出 | `game/scripts/location_study.gd:377` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.label_3` | 調査報告の有無（比較用） | `game/scripts/location_study.gd:378` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.knowledge_text` | 石灰石の調査報告を使用 | `game/scripts/location_study.gd:381` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_controls.label_4` | 調べていない原料は、調達に使えません。<br>調べていない資源の実際の量は、表示しません。 | `game/scripts/location_study.gd:384` | ラベル・本文（`_build_controls`） | なし |
| `location_study.build_details.panel` | 選択地点の費用内訳 | `game/scripts/location_study.gd:814` | 表示文（`_build_details`） | なし |
| `location_study.build_details.button` | この場所に建てる | `game/scripts/location_study.gd:822`<br>`game/scripts/location_study.gd:2253`<br>`game/scripts/location_study.gd:2608` | ボタン（`_build_details`） | なし |
| `location_study.build_details.label` | 調達と出荷（地図上の線） | `game/scripts/location_study.gd:918` | ラベル・本文（`_build_details`） | なし |
| `location_study.build_sensitivity.label` | アンモニア（NH₃）単価の損益分岐 | `game/scripts/location_study.gd:944` | ラベル・本文（`_build_sensitivity`） | なし |
| `location_study.build_sensitivity.price` | 単価（銀/kg） | `game/scripts/location_study.gd:945` | 表示文（`_build_sensitivity`） | なし |
| `location_study.build_sensitivity.label_2` | 紫：研究前 ／ 青緑：研究後 ／ 黄：硫酸塩法 ／ 白：選んだ単価 | `game/scripts/location_study.gd:949` | ラベル・本文（`_build_sensitivity`） | なし |
| `location_study.refresh.text` | この条件の回収率は、まだ測っていません。 | `game/scripts/location_study.gd:1096`<br>`game/scripts/location_study.gd:1504` | ラベル・本文（`_accept_comparison`） | なし |
| `location_study.refresh.status_text` | 比較用の計算 ／ 実現可能 %d 件・候補 %d 件 ／ %s t/日を製品 1 t あたりに換算 | `game/scripts/location_study.gd:1103`<br>`game/scripts/location_study.gd:1136` | 操作結果の表示（`_accept_comparison`） | `%d`, `%d`, `%s` ← `[stage.get("candidates",[]` |
| `location_study.refresh.computing` | 比較を計算しています…（その間も条件を変えられます） | `game/scripts/location_study.gd:1065` | 操作結果の表示（`_set_computing`） | なし |
| `location_study.render_stage.map_title_text` | 回収率 %.1f%% | `game/scripts/location_study.gd:1523` | ラベル・本文（`_render_stage`） | `%.1f`, `%%` ← `(float(estimate)` |
| `location_study.render_stage.selected_title_text` | 調べたの原料が足りないため、候補がありません。 | `game/scripts/location_study.gd:1545` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.selected_total_text` | 算出できません | `game/scripts/location_study.gd:1546` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.energy_text` | 調べていない資源は、供給に数えません。 | `game/scripts/location_study.gd:1547` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.flow_details_text` | 調達経路はありません。 | `game/scripts/location_study.gd:1548` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.legend_text` | 灰色は供給が足りない場所です。数値と最適地は算出できません。「石灰石の調査報告を使用」にチェックを入れると比較できます。 | `game/scripts/location_study.gd:1551` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.selected_title_text_2` | 候補 #%d ／ %s<br>東 %.2f km・南 %.2f km | `game/scripts/location_map.gd:147`<br>`game/scripts/location_study.gd:1554` | 表示文（`_get_tooltip`） | `%d`, `%s`, `%.2f`, `%.2f` ← `[int(item.id), tr("location_study.build_controls.dyestuff"), float(item.x_m)/1000.0, float(item.z_m)/1000.0]` |
| `location_study.render_stage.selected_title_text_3` | 候補 #%d ／ %s%s<br>東 %.2f km・南 %.2f km | `game/scripts/location_study.gd:1580` | ラベル・本文（`_render_stage`） | `%d`, `%s`, `%s`, `%.2f`, `%.2f` ← `[int(item.id),_route_name(item),tr("location_study.render_stage.text") if int(item.id)==_best_id(stage) else "",float(item.x_m)/1000,float(item.z_m)/1000]` |
| `location_study.render_stage.text` |  ／ 最安 | `game/scripts/location_study.gd:1580` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_stage.selected_total_text_2` | %s 銀/t | `game/scripts/location_study.gd:1419` | 表示文（`selected_total_key`） | `%s` |
| `location_study.render_stage.energy_text_2` | エネルギー %.3f GJ/t<br>工程 CO₂ %.2f kg/t（輸送の排出は含めていません） | `game/scripts/location_study.gd:1598` | ラベル・本文（`_render_stage`） | `%.3f`, `%.2f` ← `[float(item.energy_gj_per_t),float(item.co2_kg_per_t)]` |
| `location_study.render_stage.text_2` | %s  %s kg/t<br>  %.2f km・%s 銀/t | `game/scripts/location_study.gd:1603` | 表示文（`_render_stage`） | `%s`, `%s`, `%.2f`, `%s` ← `[_material_name(str(flow.get("material",""))),Bar.grouped("%.1f" % float(flow.get("kg_per_t",0))),float(flow.get("distance_km",0)),whole_silver(float(flow.get("cost_per_t",0)))]` |
| `location_study.render_stage.legend_text_2` | 低費用 ◀ 青緑 — 桃 ▶ 高費用 ／ %s〜%s 銀/t<br>黄枠＝最安 ／ 白枠＝選択中 ／ ×＝経路か供給が足りない ／ 数値をクリックで内訳を表示 | `game/scripts/location_study.gd:1605` | ラベル・本文（`_render_stage`） | `%s`, `%s` |
| `location_study.render_stage.unestimated` | アンモニア法の費用は、この条件の回収率を測るまで見積もれません。 | `game/scripts/location_study.gd:1985` | 表示文（`unestimated_text`） | なし |
| `location_study.render_stage.unestimated_limestone` | アンモニア法の費用は、この構成の石灰石の量を測るまで見積もれません。 | `game/scripts/location_study.gd:1986` | 表示文（`unestimated_text`） | なし |
| `location_study.render_stage.unestimated_brine` | アンモニア法の費用は、原料の鹹水を分析するまで見積もれません。 | `game/scripts/location_study.gd:1987` | 表示文（`unestimated_text`） | なし |
| `location_study.render_stage.recovery_estimate` | アンモニアの回収率（あなたの記録からの推定）：%s | `game/scripts/location_study.gd:1967` | ラベル・本文（`_render_recovery_note`） | `%s` ← `str(estimate)` |
| `location_study.render_stage.brine_analysis_note` | 鹹水の組成は、第 %d 日の分析の値で計算しています。 | `game/scripts/location_study.gd:1977` | ラベル・本文（`_render_recovery_note`） | `%d` ← `int(stage.brine_analysis_day)` |
| `location_study.render_stage.legend_unestimated` | ？：回収率・石灰石の量・鹹水の組成のどれかをまだ測っていないため、見積もれない | `game/scripts/location_study.gd:1578`<br>`game/scripts/location_study.gd:1861` | ラベル・本文（`_render_stage`） | なし |
| `location_study.render_comparison.comparison_text` | 研究前後の最適地：算出できません | `game/scripts/location_study.gd:2025` | ラベル・本文（`_render_comparison`） | なし |
| `location_study.render_comparison.comparison_text_2` | 研究前 #%d → 研究後 #%d<br>%s → %s<br>%s → %s 銀/t（差 %s） | `game/scripts/location_study.gd:2027` | ラベル・本文（`_render_comparison`） | `%d`, `%d`, `%s`, `%s`, `%s`, `%s`, `%s` |
| `location_study.render_comparison.text` | 調べたの供給点が足りません。 | `game/scripts/location_study.gd:2028` | ラベル・本文（`_render_comparison`） | なし |
| `location_study.render_branches.text` | 回収率 %s：%s 銀/kg | `game/scripts/location_study.gd:2043` | 表示文（`_render_branches`） | `%s`, `%s` ← `[str(recovery), threshold_text]` |
| `location_study.render_branches.unmeasured` | 回収率：まだ測っていません | `game/scripts/location_study.gd:2040` | 表示文（`_render_branches`） | なし |
| `location_study.render_branches.text_2` | 分岐なし | `game/scripts/location_study.gd:2042` | 表示文（`_render_branches`） | なし |
| `location_study.render_branches.text_3` | 比較できる製法がありません。 | `game/scripts/location_study.gd:2044` | 表示文（`_render_branches`） | なし |
| `location_study.render_branches.text_4` | アンモニアの単価が分岐の値より安いとき、アンモニア法が有利です。<br>△ 量と経路は固定し、市場と設備費は含めていません。 | `game/scripts/location_study.gd:2045` | 表示文（`_render_branches`） | なし |
| `location_study.show_error.text` | 立地を比べられませんでした。条件を変えて、もう一度試してください。 | `game/scripts/location_study.gd:2049` | エラー表示（`_show_error`） | なし |
| `location_study.material_name.salt` | 食塩 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.brine` | 鹹水 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.limestone` | 石灰石 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.fuel_carbon` | 燃料炭素 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.reducing_carbon` | 還元炭素 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.sulfur` | 硫黄 | `game/scripts/location_study.gd:2053`<br>`game/scripts/location_study.gd:2073`<br>`game/scripts/rubber_view.gd:46` | 表示文（`_material_name`） | なし |
| `location_study.material_name.ammonia` | アンモニア補給 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.water` | 水 | `game/scripts/high_pressure_panel.gd:47`<br>`game/scripts/location_study.gd:2053`<br>`game/scripts/resin_view.gd:545`<br>`game/scripts/resin_view.gd:839` | 表示文 | なし |
| `location_study.material_name.product` | 製品 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.sulfuric_acid` | 硫酸 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.solid_waste` | 固体残渣 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.material_name.liquid_waste` | 廃液 | `game/scripts/location_study.gd:2053`<br>`game/scripts/resin_view.gd:38`<br>`game/scripts/resin_view.gd:39`<br>`game/scripts/resin_view.gd:40`<br>`game/scripts/resin_view.gd:69` | 表示文（`_material_name`） | なし |
| `location_study.material_name.recovered_acid` | 回収塩酸 | `game/scripts/location_study.gd:2053` | 表示文（`_material_name`） | なし |
| `location_study.request_construction.text` | 規模：基準の %s 倍（設計能力 %s kg/日） | `game/scripts/location_study.gd:2307` | 選択肢（`request_construction`） | `%s`, `%s` ← `[str(factor), Bar.mass_number(float(rated_kg))]` |
| `location_study.request_construction.scale_only` | 規模：基準の %s 倍 | `game/scripts/location_study.gd:2295`<br>`game/scripts/location_study.gd:2306` | 選択肢（`request_construction`） | `%s` ← `[str(factor)]` |
| `location_study.request_construction.dialog_text` | <br>アンモニアの回収<br>塔の形式： | `game/scripts/location_study.gd:2511` | 確認ダイアログの本文（`request_construction`） | なし |
| `location_study.request_construction.dialog_text_2` | <br>アンモニアの吸収<br>塔の形式： | `game/scripts/location_study.gd:2511` | 確認ダイアログの本文（`request_construction`） | なし |
| `location_study.request_construction.button` | やめる | `game/scripts/location_study.gd:2609` | ラベル・本文（`request_construction`） | なし |
| `location_study.request_construction.status_text` | %sの工場を建てました。第 %d 日から運転を始めます。 | `game/scripts/location_study.gd:2618` | 操作結果の表示（`request_construction`） | `%s`, `%d` ← `[_route_name(item), int(built.get("start_day", SandboxWorkspace.state().day + 1))]` |
| `location_study.construction_text.coordinates` | 東 %.2f km・南 %.2f km | `game/scripts/location_study.gd:2642` | 表示文（`_construction_text`） | `%.2f`, `%.2f` ← `[float(source.get("x_m", 0))/1000.0, float(source.get("z_m", 0))/1000.0]` |
| `location_study.construction_text.source_lines` | 原料の調達先： | `game/scripts/location_study.gd:2645` | 表示文（`_construction_text`） | なし |
| `location_study.construction_text.text` | %s の工場を、東 %.2f km・南 %.2f km の地点に建てます。建設費 %s。<br>%s | `game/scripts/location_study.gd:2653` | 表示文（`_construction_text`） | `%s`, `%.2f`, `%.2f`, `%s`, `%s` ← `[_route_name(item), float(quote.get("x_m", item.x_m))/1000.0, float(quote.get("z_m", item.z_m))/1000.0, cost_text, "\n".join(source_lines)]` |
| `location_study.transport_note` | 輸送費は、いまの交通（建設済みのパイプライン・馬車軌道を含む）で計算しています。 | `game/scripts/location_study.gd:904` | ラベル・本文（`_build_details`） | なし |
| `location_study.build_controls.lead_chamber` | 鉛室法（硫酸） | `game/scripts/location_study.gd:299` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_acid` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 製品 1 t（H₂SO₄）あたり | `game/scripts/location_study.gd:741` | ラベル・本文（`_sync_route`） | なし |
| `location_study.lead_chamber.product` | 製品：硫酸（%s%%） | `game/scripts/location_study.gd:773` | 表示文（`lead_product_text`） | `%s`, `%%` ← `("` |
| `location_study.lead_chamber.conditions` | 鉛室の運転条件 | `game/scripts/location_study.gd:443` | 表示文（`_build_lead_controls`） | なし |
| `location_study.lead_chamber.tower_used` | 使う（%s） | `game/scripts/location_study.gd:455`<br>`game/scripts/location_study.gd:2664` | 表示文（`_build_lead_controls`） | `%s` |
| `location_study.lead_chamber.glover_used` | 使う | `game/scripts/location_study.gd:450` | 選択肢（`_build_lead_controls`） | なし |
| `location_study.request_construction.lead_chamber_scale` | 規模：基準の %s 倍（硫黄 %s kg/日） | `game/scripts/location_study.gd:2303` | 選択肢（`request_construction`） | `%s`, `%s` ← `[str(factor), Bar.mass_number(float(variant.sulfur_kg_per_day))]` |
| `location_study.render_stage.above_operating_limit` | 推定の回収率が、この運転条件で届く上限を超えています。上限の値で計算しています。 | `game/scripts/location_study.gd:892`<br>`game/scripts/location_study.gd:1971` | ラベル・本文（`_build_details`） | なし |
| `location_study.render_stage.limestone_outside_range` | 推定の石灰石の量が、この構成で計算できる範囲の外です。範囲の端の値で計算しています。 | `game/scripts/location_study.gd:1972` | 表示文（`_render_recovery_note`） | なし |
| `location_study.render_stage.above_operating_limit_lead` | 推定の割合が、この運転条件で届く上限を超えています。上限の値で計算しています。 | `game/scripts/location_study.gd:1959` | ラベル・本文（`_render_recovery_note`） | なし |
| `location_study.investment.amounts` | 建設費 %s 銀 ／ 今の資金 %s 銀 | `game/scripts/location_study.gd:2179` | 表示文（`investment_text`） | `%s`, `%s` ← `[cost_text, whole_silver(float(Bar.read_state(self).get("funds", 0)))]` |
| `location_study.investment.insufficient` | 今の資金では建てられません。帳簿の画面で借りられます。 | `game/scripts/location_study.gd:883`<br>`game/scripts/location_study.gd:2272` | ラベル・本文（`_build_details`） | なし |
| `location_study.investment.computing` | 見積もりを計算しています… | `game/scripts/location_study.gd:2185`<br>`game/scripts/location_study.gd:2521` | ラベル・本文（`_render_investment`） | なし |
| `location_study.purification.heading` | 鹹水の精製 | `game/scripts/location_study.gd:2383` | ラベル・本文（`request_construction`） | なし |
| `location_study.purification.method_label` | 精製の方法 | `game/scripts/location_study.gd:2385` | ラベル・本文（`request_construction`） | なし |
| `location_study.purification.method_lime_soda` | 石灰とソーダ灰で精製する | `game/scripts/location_study.gd:2389` | 選択肢（`request_construction`） | なし |
| `location_study.purification.method_bypass` | 精製しない | `game/scripts/location_study.gd:2391` | 選択肢（`request_construction`） | なし |
| `location_study.purification.lime_ratio` | 石灰の量：化学量論量の {倍率} 倍 | `game/scripts/location_study.gd:2458` | ラベル・本文（`request_construction`） | `{倍率}` |
| `location_study.purification.soda_ratio` | ソーダ灰の量：化学量論量の {倍率} 倍 | `game/scripts/location_study.gd:2459` | ラベル・本文（`request_construction`） | `{倍率}` |
| `location_study.purification.settling_time` | 沈降の時間 {時間} 時間 | `game/scripts/location_study.gd:2460` | ラベル・本文（`request_construction`） | `{時間}` |
| `location_study.purification.description` | 鹹水のマグネシウムとカルシウムを、石灰とソーダ灰で沈めて除きます。除かないと、塔の中の沈殿や製品の不純物になります。 | `game/scripts/location_study.gd:2431` | ラベル・本文（`request_construction`） | なし |
| `location_study.purification.unanalysed` | 鹹水を分析していないため、精製の薬剤の量と日量は見積もれません。 | `game/scripts/location_study.gd:2434` | ラベル・本文（`request_construction`） | なし |
| `location_study.build_controls.saltworks` | 製塩所 | `game/scripts/location_study.gd:300` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_saltworks` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 食塩（塩化ナトリウム）1 t あたり | `game/scripts/location_study.gd:741` | ラベル・本文（`_sync_route`） | なし |
| `location_study.saltworks.heading` | 製塩の条件 | `game/scripts/location_study.gd:627` | ラベル・本文（`_build_saltworks_condition_panel`） | なし |
| `location_study.saltworks.description` | 鹹水の水を、釜で煮詰めるか天日で蒸発させて、塩の結晶を取り出します。石膏は先に、にがりは後に分かれます。 | `game/scripts/location_study.gd:628` | ラベル・本文（`_build_saltworks_condition_panel`） | なし |
| `location_study.saltworks.traditional_button` | 在来の条件にする | `game/scripts/location_study.gd:633` | ボタン（`_build_saltworks_condition_panel`） | なし |
| `location_study.saltworks.solar_fraction` | 天日で蒸発させる割合 {値}% | `game/scripts/location_study.gd:158` | 表示文（`_syncing_blast`） | `{値}` |
| `location_study.saltworks.crystallization_fraction` | 晶析で蒸発させる水の割合 {値}% | `game/scripts/location_study.gd:159` | 表示文（`_syncing_blast`） | `{値}` |
| `location_study.saltworks.bittern_purge_fraction` | にがりとして捨てる母液の割合 {値}% | `game/scripts/location_study.gd:160` | 表示文（`_syncing_blast`） | `{値}` |
| `location_study.saltworks.retained_liquor_fraction` | 結晶に残る母液 {値}% | `game/scripts/location_study.gd:161` | 表示文（`_syncing_blast`） | `{値}` |
| `location_study.saltworks.wash_water_ratio` | 洗いの水：結晶 1 kg あたり {値} kg | `game/scripts/location_study.gd:162` | 表示文（`_syncing_blast`） | `{値}` |
| `location_study.saltworks.fire_drying_fraction` | 火で乾かす割合 {値}% | `game/scripts/location_study.gd:163` | 表示文（`_syncing_blast`） | `{値}` |
| `location_study.saltworks.pond_area` | 塩田の面積 %s m² | `game/scripts/location_study.gd:1596`<br>`game/scripts/location_study.gd:2499` | ラベル・本文（`_render_stage`） | `%s` ← `Bar.area_text(float(item.get("pond_area_m2"` |
| `location_study.saltworks.design_output` | 設計の生産量 %s/日（水分を含む量） | `game/scripts/location_study.gd:2498` | 表示文（`request_construction`） | `%s` ← `Bar.mass_text(float(construction_quote.get("wet_product_kg_per_day"` |
| `location_study.saltworks.dry_nacl_estimate` | 乾いた分の塩化ナトリウムの見積もり %s%% | `game/scripts/location_study.gd:2500` | 表示文（`request_construction`） | `%s`, `%%` ← `dry_pct` |
| `location_study.saltworks.unanalysed_quote` | 鹹水を分析していないため、食塩の量と費用は見積もれません。 | `game/scripts/location_study.gd:2347` | ラベル・本文（`request_construction`） | なし |
| `location_study.raw_salt.heading` | 原料の塩 | `game/scripts/location_study.gd:2369` | ラベル・本文（`request_construction`） | なし |
| `location_study.raw_salt.brine` | 湖や海の鹹水を使う | `game/scripts/location_study.gd:2373` | 選択肢（`request_construction`） | なし |
| `location_study.raw_salt.dissolve` | 塩を水に溶かして使う | `game/scripts/location_study.gd:2374` | 選択肢（`request_construction`） | なし |
| `location_study.raw_salt.dissolve_note` | 倉庫の食塩を使い、なければ都市の商人の食塩を買います。 | `game/scripts/location_study.gd:2377` | ラベル・本文（`request_construction`） | なし |
| `location_study.build_controls.iron_charcoal` | 製鉄（木炭） | `game/scripts/location_study.gd:301`<br>`game/scripts/location_study.gd:1998` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.iron_coke` | 製鉄（コークス） | `game/scripts/location_study.gd:302`<br>`game/scripts/location_study.gd:1999` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_iron` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 銑鉄 1 t あたり | `game/scripts/location_study.gd:741` | ラベル・本文（`_sync_route`） | なし |
| `location_study.iron.slag` | スラグ %s t（銑鉄 1 t あたり） | `game/scripts/location_study.gd:1595` | ラベル・本文（`_render_stage`） | `%s` ← `("` |
| `location_study.iron.unestimated` | 製鉄の費用は、鉱石と燃料を分析するまで見積もれません。 | `game/scripts/location_study.gd:1577`<br>`game/scripts/location_study.gd:1950` | ラベル・本文（`_render_stage`） | なし |
| `location_study.iron.quartz_note` | 鉱石と石灰石は、調査で測った主な成分のほかを石英として計算しています。 | `game/scripts/location_study.gd:1950` | ラベル・本文（`_render_recovery_note`） | なし |
| `location_study.iron.capital` | 建設費 | `game/scripts/location_cost_chart.gd:14` | 表示文（`IRON_NAMES`） | なし |
| `location_study.build_details.iron_button` | この場所に高炉を建てる | `game/scripts/location_study.gd:823` | ボタン（`_build_details`） | なし |
| `location_study.build_controls.glass` | ガラス | `game/scripts/location_study.gd:303`<br>`game/scripts/location_study.gd:2000` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.lime` | 石灰 | `game/scripts/location_study.gd:304`<br>`game/scripts/location_study.gd:2001` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_glass` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ ガラス 1 t あたり | `game/scripts/location_study.gd:742` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_ui.notice_lime` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 生石灰 1 t あたり | `game/scripts/location_study.gd:742` | ラベル・本文（`_sync_route`） | なし |
| `location_study.glass.kiln_crucible` | 窯：るつぼ窯 | `game/scripts/location_study.gd:588` | ラベル・本文（`_sync_kiln_label`） | なし |
| `location_study.glass.kiln_regenerative` | 窯：蓄熱式 | `game/scripts/location_study.gd:588` | ラベル・本文（`_sync_kiln_label`） | なし |
| `location_study.kiln.unestimated_glass` | ガラスの費用は、砂・石灰石・燃料を分析するまで見積もれません。 | `game/scripts/location_study.gd:1398` | 表示文（`kiln_unestimated_text`） | なし |
| `location_study.kiln.unestimated_lime` | 石灰の費用は、石灰石を分析するまで見積もれません。 | `game/scripts/location_study.gd:1398` | 表示文（`kiln_unestimated_text`） | なし |
| `location_study.kiln.quartz_note` | 砂と石灰石は、調査で測った主な成分のほかを石英として計算しています。ソーダ灰は都市の基準の値段で数えています。 | `game/scripts/location_study.gd:1413` | 表示文（`kiln_note`） | なし |
| `location_study.kiln.quartz_note_lime` | 石灰石は、調査で測った主な成分のほかを石英として計算しています。 | `game/scripts/location_study.gd:1413` | 表示文（`kiln_note`） | なし |
| `location_study.build_details.glass_button` | この場所にガラス工房を建てる | `game/scripts/location_study.gd:729`<br>`game/scripts/location_study.gd:826` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_details.lime_button` | この場所に石灰窯を建てる | `game/scripts/location_study.gd:729` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_controls.soap` | 石けん | `game/scripts/location_study.gd:305`<br>`game/scripts/location_study.gd:2002` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_soap` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 石けん 1 t あたり | `game/scripts/location_study.gd:743` | ラベル・本文（`_sync_route`） | なし |
| `location_study.soap.unestimated_water` | 石けんの費用は、工場の地点の水を分析するまで見積もれません。 | `game/scripts/location_study.gd:1577`<br>`game/scripts/location_study.gd:1946` | ラベル・本文（`_render_stage`） | なし |
| `location_study.soap.hardness_line` | 工場の水の硬さ %s mg/L | `game/scripts/location_study.gd:1595` | ラベル・本文（`_render_stage`） | `%s` ← `("` |
| `location_study.soap.feedstock_note` | 獣脂とヤシ油は市場の値段、ソーダ灰は都市の基準の値段で数えています。 | `game/scripts/location_study.gd:1946` | ラベル・本文（`_render_recovery_note`） | なし |
| `location_study.build_details.soap_button` | この場所に石けん工場を建てる | `game/scripts/location_study.gd:829` | ボタン（`_build_details`） | なし |
| `location_study.build_controls.superphosphate` | 過リン酸石灰 | `game/scripts/location_study.gd:307`<br>`game/scripts/location_study.gd:2016` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.ammonium_sulfate` | 硫安 | `game/scripts/location_study.gd:308`<br>`game/scripts/location_study.gd:2017` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_superphosphate` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 過リン酸石灰 1 t あたり | `game/scripts/location_study.gd:754` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_ui.notice_ammonium_sulfate` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 硫安 1 t あたり | `game/scripts/location_study.gd:754` | ラベル・本文（`_sync_route`） | なし |
| `location_study.superphosphate.unestimated` | 過リン酸石灰の費用は、リン酸の原料を分析するまで見積もれません。 | `game/scripts/location_study.gd:1404` | 表示文（`fertilizer_unestimated_text`） | なし |
| `location_study.ammonium_sulfate.unestimated_liquor` | 硫安の費用は、アンモニア水を分析するまで見積もれません。 | `game/scripts/location_study.gd:1407` | 表示文（`fertilizer_unestimated_text`） | なし |
| `location_study.ammonium_sulfate.no_coke_ovens` | この地域にコークス炉がないため、硫安の費用は見積もれません。 | `game/scripts/location_study.gd:1406` | 表示文（`fertilizer_unestimated_text`） | なし |
| `location_study.superphosphate.note` | リン鉱石と骨灰は市場の値段、硫酸は、この工場の 1 日の量を都市の市場で買ったときの平均の値段で数えています。 | `game/scripts/location_study.gd:1942` | 表示文（`_render_recovery_note`） | なし |
| `location_study.ammonium_sulfate.note` | 硫酸は、この工場の 1 日の量を都市の市場で買ったときの平均の値段で数えています。 | `game/scripts/location_study.gd:1942` | 表示文（`_render_recovery_note`） | なし |
| `location_study.fertilizer.pilot_scale_note` | 見積りは、試験工場の大きさ（1 日 %s t）で数えています。 | `game/scripts/location_study.gd:1944` | ラベル・本文（`_render_recovery_note`） | `%s` ← `("` |
| `location_study.build_details.superphosphate_button` | この場所に過リン酸石灰工場を建てる | `game/scripts/location_study.gd:733`<br>`game/scripts/location_study.gd:856` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_details.ammonium_sulfate_button` | この場所に硫安工場を建てる | `game/scripts/location_study.gd:733` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_controls.caustic_soda` | 苛性ソーダ（食塩の電気分解） | `game/scripts/location_study.gd:306`<br>`game/scripts/location_study.gd:2003` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.power` | 動力 | `game/scripts/location_study.gd:332` | 表示文（`_build_controls`） | なし |
| `location_study.build_controls.power_steam` | 蒸気 | `game/scripts/location_study.gd:334` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.power_water` | 水車 | `game/scripts/location_study.gd:335` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_caustic` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 苛性ソーダ 1 t あたり | `game/scripts/location_study.gd:744` | ラベル・本文（`_sync_route`） | なし |
| `location_study.caustic.note_history` | 史料の電力（苛性 1 t に 3.3〜3.8 MWh）で計算した場合も並べています。 | `game/scripts/location_study.gd:1884` | 表示文（`_render_recovery_note`） | なし |
| `location_study.caustic.history_line` | 史料の電力の場合 %s〜%s 銀/t | `game/scripts/location_study.gd:1886` | 表示文（`_render_recovery_note`） | `%s`, `%s` ← `[whole_silver(float(item.historical_low_per_t)), whole_silver(float(item.historical_high_per_t))]` |
| `location_study.caustic.unestimated` | 苛性ソーダの費用は、食塩と石炭（水車なら川）を調べるまで見積もれません。 | `game/scripts/location_study.gd:1569`<br>`game/scripts/location_study.gd:1882` | ラベル・本文（`_render_stage`） | なし |
| `location_study.build_details.caustic_button` | この場所に食塩電解工場を建てる | `game/scripts/location_study.gd:832` | ボタン（`_build_details`） | なし |
| `location_study.caustic.anodes` | 陽極の取り替え | `game/scripts/location_cost_chart.gd:46` | 表示文（`set_costs`） | なし |
| `location_study.build_controls.ammonia_synthesis` | アンモニア（合成） | `game/scripts/location_study.gd:309`<br>`game/scripts/location_study.gd:2004` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_ammonia_synthesis` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ アンモニア 1 t あたり | `game/scripts/location_study.gd:745` | ラベル・本文（`_sync_route`） | なし |
| `location_study.ammonia_synthesis.dc_line` | 直流 %s MWh（アンモニア 1 t あたり） | `game/scripts/location_study.gd:1663`<br>`game/scripts/location_study.gd:1685`<br>`game/scripts/location_study.gd:1716` | 表示文（`coal_ammonia_design_text`） | `%s` |
| `location_study.ammonia_synthesis.unestimated` | アンモニアの費用は、食塩と石炭（水車なら川）を調べるまで見積もれません。 | `game/scripts/location_study.gd:1632`<br>`game/scripts/location_study.gd:1637` | 表示文（`ammonia_unestimated_text`） | なし |
| `location_study.build_details.ammonia_synthesis_button` | この場所にアンモニア合成工場を建てる | `game/scripts/location_study.gd:835` | ボタン（`_build_details`） | なし |
| `location_study.build_controls.ammonia_coal` | アンモニア（石炭） | `game/scripts/location_study.gd:310`<br>`game/scripts/location_study.gd:2005` | 選択肢（`_build_controls`） | なし |
| `location_study.ammonia_coal.unestimated` | アンモニアの費用は、コークスの出どころを調べるまで見積もれません。 | `game/scripts/location_study.gd:1635` | 表示文（`ammonia_unestimated_text`） | なし |
| `location_study.ammonia_coal.no_water` | この地点では、1 日に要る川の水（%s t）が足りません。 | `game/scripts/location_study.gd:1643` | 表示文（`site_shortage_text`） | `%s` ← `Bar.grouped("` |
| `location_study.ammonia_coal.no_road` | この地点には、原料を運ぶ道がありません。 | `game/scripts/location_study.gd:1645` | 表示文（`site_shortage_text`） | なし |
| `location_study.ammonia_coal.no_place` | この地点には、工場を建てられません。 | `game/scripts/location_study.gd:1647` | 表示文（`site_shortage_text`） | なし |
| `location_study.build_controls.dyestuff` | 染料（合成アリザリン） | `game/scripts/location_map.gd:147`<br>`game/scripts/location_study.gd:317`<br>`game/scripts/location_study.gd:2012` | 表示文（`_get_tooltip`） | なし |
| `location_study.dyestuff.per_kg` | アリザリン 1 kg あたり（色素） | `game/scripts/location_study.gd:1753` | 表示文（`dyestuff_design_text`） | なし |
| `location_study.dyestuff.build` | この場所にアリザリン工場を建てる | `game/scripts/location_study.gd:844` | ボタン（`_build_details`） | なし |
| `location_study.dyestuff.unestimated` | アリザリンの費用は、タールの出どころ（コークス炉）がないため見積もれません。 | `game/scripts/location_study.gd:1745` | 表示文（`dyestuff_unestimated_text`） | なし |
| `location_study.dyestuff.note_crude` | 粗アントラセンは、タール蒸留所からの運賃を含めています。 | `game/scripts/location_study.gd:1753` | 表示文（`dyestuff_design_text`） | なし |
| `location_study.dyestuff.total` | %s 銀/kg | `game/scripts/location_map.gd:147`<br>`game/scripts/location_study.gd:1419` | 表示文（`_get_tooltip`） | `%s` ← `[int(item.id), tr("location_study.build_controls.dyestuff"), float(item.x_m)/1000.0, float(item.z_m)/1000.0]` |
| `location_study.dyestuff.flow` | %s  %s kg/kg<br>  %.2f km・%s 銀/kg | `game/scripts/location_study.gd:1602` | 表示文（`_render_stage`） | `%s`, `%s`, `%.2f`, `%s` ← `[_material_name(str(flow.get("material",""))),Bar.mass_number(float(flow.get("kg_per_t",0))),float(flow.get("distance_km",0)),Bar.mass_number(float(flow.get("cost_per_t",0)))]` |
| `location_study.dyestuff.legend` | 低費用 ◀ 青緑 — 桃 ▶ 高費用 ／ %s〜%s 銀/kg<br>黄枠＝最安 ／ 白枠＝選択中 ／ ×＝経路か供給が足りない ／ 数値をクリックで内訳を表示 | `game/scripts/location_study.gd:1605` | ラベル・本文（`_render_stage`） | `%s`, `%s` |
| `location_study.dyestuff.comparison` | 研究前 #%d → 研究後 #%d<br>%s → %s<br>%s → %s 銀/kg（差 %s） | `game/scripts/location_study.gd:2027` | ラベル・本文（`_render_comparison`） | `%d`, `%d`, `%s`, `%s`, `%s`, `%s`, `%s` |
| `location_study.build_controls.nitric_retort` | 硝酸（硝石のレトルト） | `game/scripts/location_study.gd:312`<br>`game/scripts/location_study.gd:2007` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.nitric_oxidation` | 硝酸（アンモニアの酸化） | `game/scripts/location_study.gd:313`<br>`game/scripts/location_study.gd:2008` | 選択肢（`_build_controls`） | なし |
| `location_study.nitric.per_t` | 硝酸 1 t あたり（純分） | `game/scripts/location_study.gd:1730` | 表示文（`nitric_design_text`） | なし |
| `location_study.build_details.nitric_button` | この場所に硝酸工場を建てる | `game/scripts/location_study.gd:838` | ボタン（`_build_details`） | なし |
| `location_study.nitric.unestimated` | 硝酸の費用は、燃料の石炭を調べるまで見積もれません。 | `game/scripts/location_study.gd:1571`<br>`game/scripts/location_study.gd:1923` | ラベル・本文（`_render_stage`） | なし |
| `location_study.build_controls.rubber_goods` | ゴム製品（ゴム工場） | `game/scripts/location_study.gd:318`<br>`game/scripts/location_study.gd:2013` | 選択肢（`_build_controls`） | なし |
| `location_study.build_details.rubber_button` | この場所にゴム工場を建てる | `game/scripts/location_study.gd:847` | ボタン（`_build_details`） | なし |
| `location_study.rubber.per_t` | ゴム製品 1 t あたり | `game/scripts/location_study.gd:1779` | 表示文（`rubber_design_text`） | なし |
| `location_study.rubber.unestimated_port` | ゴム製品の費用は、生ゴムの港からの道がないため見積もれません。 | `game/scripts/location_study.gd:1770` | 表示文（`rubber_unestimated_text`） | なし |
| `location_study.rubber.note` | 生ゴムは港の地域から運び、重さでは石炭がいちばん多い原料です。 | `game/scripts/location_study.gd:1781` | 表示文（`rubber_design_text`） | なし |
| `location_study.rubber.unestimated_coal` | ゴム製品の費用は、燃料の石炭を調べるまで見積もれません。 | `game/scripts/location_study.gd:1769` | 表示文（`rubber_unestimated_text`） | なし |
| `location_study.build_controls.petroleum_lamp_oil` | 灯りの油（製油所） | `game/scripts/location_study.gd:314`<br>`game/scripts/location_study.gd:2009` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.petroleum_lamp_oil_cracking` | 灯りの油（製油所・分解） | `game/scripts/location_study.gd:315`<br>`game/scripts/location_study.gd:2010` | 選択肢（`_build_controls`） | なし |
| `location_study.build_controls.petroleum_shale_oil` | 乾留の粗油（頁岩） | `game/scripts/location_study.gd:316`<br>`game/scripts/location_study.gd:2011` | 選択肢（`_build_controls`） | なし |
| `location_study.build_ui.notice_lamp_oil` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 灯油 1 t あたり | `game/scripts/location_study.gd:750` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_ui.notice_shale_oil` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 粗油 1 t あたり | `game/scripts/location_study.gd:750` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_ui.notice_rubber` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ ゴム製品 1 t あたり | `game/scripts/location_study.gd:751` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_ui.notice_nitric` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 硝酸 1 t あたり（純分） | `game/scripts/location_study.gd:748` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_ui.notice_dyestuff` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ アリザリン 1 kg あたり（色素） | `game/scripts/location_study.gd:749` | ラベル・本文（`_sync_route`） | なし |
| `location_study.petroleum.per_t_lamp_oil` | 灯油 1 t あたり | `game/scripts/location_study.gd:1849` | 表示文（`petroleum_design_text`） | なし |
| `location_study.petroleum.note_other_regions` | ほかの地域の原油は、地域の間の運賃を含めています。 | `game/scripts/location_study.gd:1852` | 表示文（`petroleum_design_text`） | なし |
| `location_study.petroleum.transit_days` | ほかの地域から運ぶ日数 %d 日 | `game/scripts/location_study.gd:1782`<br>`game/scripts/location_study.gd:1854` | 表示文（`rubber_design_text`） | `%d` |
| `location_study.petroleum.per_t_shale_oil` | 粗油 1 t あたり | `game/scripts/location_study.gd:1849` | 表示文（`petroleum_design_text`） | なし |
| `location_study.build_details.refinery_button` | この場所に製油所を建てる | `game/scripts/location_study.gd:723`<br>`game/scripts/location_study.gd:841` | ラベル・本文（`_sync_route`） | なし |
| `location_study.build_details.retort_button` | この場所に乾留工場を建てる | `game/scripts/location_study.gd:723` | ラベル・本文（`_sync_route`） | なし |
| `location_study.petroleum.unestimated_crude` | 灯油の費用は、原油を分析するまで見積もれません。 | `game/scripts/location_study.gd:1762` | 表示文（`petroleum_unestimated_text`） | なし |
| `location_study.petroleum.unestimated_cracking` | この地域の原油は、ゆっくり蒸留したときの記録がないため見積もれません。 | `game/scripts/location_study.gd:1761` | 表示文（`petroleum_unestimated_text`） | なし |
| `location_study.petroleum.unestimated_rock` | 粗油の費用は、岩を分析するまで見積もれません。 | `game/scripts/location_study.gd:1762` | 表示文（`petroleum_unestimated_text`） | なし |
| `location_study.petroleum.unestimated_coal` | 粗油の費用は、燃料の石炭を調べるまで見積もれません。 | `game/scripts/location_study.gd:1759` | 表示文（`petroleum_unestimated_text`） | なし |
| `location_study.build_controls.ammonia_coke_oven` | アンモニア（コークス炉ガス） | `game/scripts/location_study.gd:311`<br>`game/scripts/location_study.gd:2006` | 選択肢（`_build_controls`） | なし |
| `location_study.ammonia_coke_oven.unestimated` | アンモニアの費用は、同じ地点のコークス炉がないため見積もれません。 | `game/scripts/location_study.gd:1630`<br>`game/scripts/location_study.gd:1649` | 表示文（`ammonia_unestimated_text`） | なし |
| `location_study.ammonia_coke_oven.note_separation_power` | 空気の分離の動力は、動力所の燃料で数えています。 | `game/scripts/location_study.gd:1932` | ラベル・本文（`_render_recovery_note`） | なし |
| `location_study.build_controls.resin_methanol` | メタノール（木材乾留所） | `game/scripts/location_study.gd:99` | 表示文（`resin_build_button`） | なし |
| `location_study.build_controls.resin_phenol` | フェノール（合成） | `game/scripts/location_study.gd:99` | 表示文（`resin_build_button`） | なし |
| `location_study.build_controls.resin_casein` | カゼイン樹脂の製品 | `game/scripts/location_study.gd:99` | 表示文（`resin_build_button`） | なし |
| `location_study.build_details.resin_button_methanol` | この場所に木材乾留所を建てる | `game/scripts/location_study.gd:100`<br>`game/scripts/location_study.gd:850` | 表示文（`resin_build_button`） | なし |
| `location_study.build_details.resin_button_phenol` | この場所に合成フェノール工場を建てる | `game/scripts/location_study.gd:100` | 表示文（`resin_build_button`） | なし |
| `location_study.build_details.resin_button_casein` | この場所にカゼイン樹脂工場を建てる | `game/scripts/location_study.gd:100` | 表示文（`resin_build_button`） | なし |
| `location_study.resin.per_t_methanol` | メタノール 1 t あたり | `game/scripts/location_study.gd:102` | 表示文（`resin_build_button`） | なし |
| `location_study.resin.per_t_phenol` | フェノール 1 t あたり | `game/scripts/location_study.gd:102` | 表示文（`resin_build_button`） | なし |
| `location_study.resin.per_t_casein` | カゼイン樹脂 1 t あたり | `game/scripts/location_study.gd:102` | 表示文（`resin_build_button`） | なし |
| `location_study.resin.unestimated_coal` | メタノールの費用は、燃料の石炭を調べるまで見積もれません。 | `game/scripts/location_study.gd:1792` | 表示文（`resin_unestimated_text`） | なし |
| `location_study.resin.unestimated_wood` | メタノールの費用は、木を調べるまで見積もれません。 | `game/scripts/location_study.gd:1792` | 表示文（`resin_unestimated_text`） | なし |
| `location_study.resin.unestimated_tar` | フェノールの費用は、同じ地域にタール蒸留所がないため見積もれません。 | `game/scripts/location_study.gd:1794` | 表示文（`resin_unestimated_text`） | なし |
| `location_study.resin.unestimated_formalin` | カゼイン樹脂の費用は、同じ地域にホルマリン工場がないため見積もれません。 | `game/scripts/location_study.gd:1796` | 表示文（`resin_unestimated_text`） | なし |
| `location_study.resin.unestimated_milk` | カゼイン樹脂の費用は、乳の供給がないため見積もれません。 | `game/scripts/location_study.gd:1796` | 表示文（`resin_unestimated_text`） | なし |
| `location_study.build_ui.notice_resin_methanol` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ メタノール 1 t あたり | `game/scripts/location_study.gd:101` | 表示文（`resin_build_button`） | なし |
| `location_study.build_ui.notice_resin_phenol` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ フェノール 1 t あたり | `game/scripts/location_study.gd:101` | 表示文（`resin_build_button`） | なし |
| `location_study.build_ui.notice_resin_casein` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ カゼイン樹脂 1 t あたり | `game/scripts/location_study.gd:101` | 表示文（`resin_build_button`） | なし |
| `location_study.build_controls.cellulose_viscose_sulfite` | レーヨン（ビスコース・亜硫酸法） | `game/scripts/location_study.gd:119` | 表示文（`cellulose_build_button`） | なし |
| `location_study.build_controls.cellulose_viscose_soda` | レーヨン（ビスコース・ソーダ法） | `game/scripts/location_study.gd:119` | 表示文（`cellulose_build_button`） | なし |
| `location_study.build_controls.cellulose_cuprammonium_plain` | レーヨン（銅アンモニア） | `game/scripts/location_study.gd:119` | 表示文（`cellulose_build_button`） | なし |
| `location_study.build_controls.cellulose_cuprammonium_vats` | レーヨン（銅アンモニア・回収の槽） | `game/scripts/location_study.gd:119` | 表示文（`cellulose_build_button`） | なし |
| `location_study.build_details.cellulose_button_viscose` | この場所にビスコース工場を建てる | `game/scripts/location_study.gd:120`<br>`game/scripts/location_study.gd:120`<br>`game/scripts/location_study.gd:853` | 表示文（`cellulose_build_button`） | なし |
| `location_study.build_details.cellulose_button_cuprammonium` | この場所に銅アンモニア工場を建てる | `game/scripts/location_study.gd:120`<br>`game/scripts/location_study.gd:120` | 表示文（`cellulose_build_button`） | なし |
| `location_study.build_ui.notice_cellulose` | △ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ レーヨン 1 t あたり | `game/scripts/location_study.gd:122` | 表示文（`cellulose_build_button`） | なし |
| `location_study.cellulose.per_t` | レーヨン 1 t あたり | `game/scripts/location_study.gd:1832` | 表示文（`cellulose_design_text`） | なし |
| `location_study.cellulose.unestimated_wood` | レーヨンの費用は、木を調べるまで見積もれません。 | `game/scripts/location_study.gd:1821` | 表示文（`cellulose_unestimated_text`） | なし |
| `location_study.cellulose.unestimated_coal` | レーヨンの費用は、燃料の石炭を調べるまで見積もれません。 | `game/scripts/location_study.gd:1821` | 表示文（`cellulose_unestimated_text`） | なし |
| `location_study.cellulose.water_treatment` | 水の処理 | `game/scripts/location_cost_chart.gd:54` | 表示文（`set_costs`） | なし |
| `location_study.cellulose.water_wheel` | 動力は水車を使っています。 | `game/scripts/location_study.gd:1838` | 表示文（`cellulose_design_text`） | なし |
| `location_study.cellulose.cs2_route` | 二硫化炭素は %s でつくる見積りです。 | `game/scripts/location_study.gd:1836` | 表示文（`cellulose_design_text`） | `%s` |

## metallurgy_panel

画面・部品：metallurgy_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `metallurgy_panel.title` | 冶金の実験 | `game/scripts/lab_bench.gd:291`<br>`game/scripts/metallurgy_panel.gd:208`<br>`game/scripts/saved_text.gd:41` | 表示文（`_build_header`） | なし |
| `metallurgy_panel.column.samples` | 試料と条件 | `game/scripts/metallurgy_panel.gd:276` | ラベル・本文（`_build_samples`） | なし |
| `metallurgy_panel.column.operations` | 操作 | `game/scripts/ceramics_panel.gd:389`<br>`game/scripts/dyeing_view.gd:291`<br>`game/scripts/elec_panel.gd:446`<br>`game/scripts/fertilizer_panel.gd:374`<br>`game/scripts/high_pressure_panel.gd:670`<br>`game/scripts/metallurgy_panel.gd:316`<br>`game/scripts/nitric_view.gd:400`<br>`game/scripts/organic_panel.gd:344`<br>`game/scripts/petroleum_lab_panel.gd:477`<br>`game/scripts/rayon_view.gd:437`<br>`game/scripts/resin_view.gd:449`<br>`game/scripts/rubber_view.gd:369`<br>`game/scripts/salt_cell_view.gd:273`<br>`game/scripts/soap_panel.gd:306` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.samples` | 試料 | `game/scripts/ceramics_panel.gd:359`<br>`game/scripts/metallurgy_panel.gd:277` | ラベル・本文（`_build_samples`） | なし |
| `metallurgy_panel.sample_survey` | %s（%s で採取、第 %d 日） | `game/scripts/ceramics_panel.gd:542`<br>`game/scripts/fertilizer_panel.gd:665`<br>`game/scripts/metallurgy_panel.gd:434` | 表示文（`_items_for`） | `%s`, `%s`, `%d` ← `[tr("metallurgy_panel.name.field_sample"), RegionWorkspace.region_name(HOME_REGION), int(sampled.day)]` |
| `metallurgy_panel.sample_warehouse` | %s（倉庫、%s kg） | `game/scripts/ceramics_panel.gd:549`<br>`game/scripts/fertilizer_panel.gd:659`<br>`game/scripts/metallurgy_panel.gd:439`<br>`game/scripts/soap_panel.gd:416` | 表示文（`_items_for`） | `%s`, `%s` ← `[name, Metallurgy._kg_text(float(lot.kg))]` |
| `metallurgy_panel.no_samples` | 試料がありません。地域の画面で陸の試料を採るか、倉庫に鉱石や石炭を入れてください。 | `game/scripts/metallurgy_panel.gd:286` | ラベル・本文（`_build_samples`） | なし |
| `metallurgy_panel.receive` | 調査の試料を受け取る | `game/scripts/ceramics_panel.gd:442`<br>`game/scripts/fertilizer_panel.gd:329`<br>`game/scripts/metallurgy_panel.gd:289`<br>`game/scripts/research_notebook.gd:1079` | ボタン（`_build_operations`） | なし |
| `metallurgy_panel.weigh_amount` | 量り取る量 %s g | `game/scripts/ceramics_panel.gd:369`<br>`game/scripts/metallurgy_panel.gd:291` | 表示文（`_build_samples`） | `%s` |
| `metallurgy_panel.weigh` | 試料を量り取る | `game/scripts/ceramics_panel.gd:110`<br>`game/scripts/ceramics_panel.gd:371`<br>`game/scripts/metallurgy_panel.gd:90`<br>`game/scripts/metallurgy_panel.gd:292`<br>`game/scripts/research_notebook.gd:1078`<br>`game/scripts/saved_text.gd:80` | 表示文 | なし |
| `metallurgy_panel.crucible.title` | るつぼ炉 | `game/scripts/metallurgy_panel.gd:322` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.crucible.description` | 試料をるつぼに入れて炉で焼きます。空気中で焼くか、炭に埋めて焼くかを選べます。 | `game/scripts/metallurgy_panel.gd:323` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.crucible.temperature` | 温度 %d ℃ | `game/scripts/ceramics_panel.gd:393`<br>`game/scripts/ceramics_panel.gd:412`<br>`game/scripts/ceramics_panel.gd:750`<br>`game/scripts/metallurgy_panel.gd:324`<br>`game/scripts/metallurgy_panel.gd:364`<br>`game/scripts/metallurgy_panel.gd:659`<br>`game/scripts/metallurgy_panel.gd:663`<br>`game/scripts/soap_panel.gd:307`<br>`game/scripts/soap_panel.gd:312`<br>`game/scripts/soap_panel.gd:592`<br>`game/scripts/soap_panel.gd:595` | 表示文（`_build_operations`） | `%d` |
| `metallurgy_panel.crucible.hold` | 保持の時間 %d 分 | `game/scripts/ceramics_panel.gd:394`<br>`game/scripts/ceramics_panel.gd:401`<br>`game/scripts/ceramics_panel.gd:413`<br>`game/scripts/ceramics_panel.gd:751`<br>`game/scripts/ceramics_panel.gd:756`<br>`game/scripts/metallurgy_panel.gd:325`<br>`game/scripts/soap_panel.gd:313`<br>`game/scripts/soap_panel.gd:596` | 表示文（`_build_operations`） | `%d` |
| `metallurgy_panel.crucible.air` | 空気中で | `game/scripts/metallurgy_panel.gd:329`<br>`game/scripts/metallurgy_panel.gd:659` | 選択肢（`_build_operations`） | なし |
| `metallurgy_panel.crucible.charcoal` | 炭に埋めて | `game/scripts/metallurgy_panel.gd:330`<br>`game/scripts/metallurgy_panel.gd:659`<br>`game/scripts/saved_text.gd:994` | 選択肢（`_build_operations`） | なし |
| `metallurgy_panel.crucible.pack` | 詰める炭 %s g | `game/scripts/metallurgy_panel.gd:335` | 表示文（`_build_operations`） | `%s` |
| `metallurgy_panel.crucible.flux` | 融剤（石灰石）%s g | `game/scripts/metallurgy_panel.gd:336` | 表示文（`_build_operations`） | `%s` |
| `metallurgy_panel.crucible.fire` | るつぼ炉で焼く | `game/scripts/metallurgy_panel.gd:91`<br>`game/scripts/metallurgy_panel.gd:338`<br>`game/scripts/research_notebook.gd:1080`<br>`game/scripts/saved_text.gd:81` | 表示文 | なし |
| `metallurgy_panel.crucible.note` | るつぼ炉の結果は、反応が平衡まで進んだときの上限です。反応の速さは含めていません。 | `game/scripts/metallurgy_panel.gd:339`<br>`game/scripts/metallurgy_panel.gd:995` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.retort.title` | 乾留（レトルト） | `game/scripts/metallurgy_panel.gd:343` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.retort.description` | 石炭や木を、空気を断って加熱し、コークスや炭・タール・液・ガスに分けます。 | `game/scripts/metallurgy_panel.gd:344` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.retort.final` | 最終の温度 %d ℃ | `game/scripts/metallurgy_panel.gd:345`<br>`game/scripts/metallurgy_panel.gd:660` | 表示文（`_build_operations`） | `%d` |
| `metallurgy_panel.retort.rate` | 昇温の速さ %s ℃/分 | `game/scripts/metallurgy_panel.gd:346` | 表示文（`_build_operations`） | `%s` |
| `metallurgy_panel.retort.hold` | 保持の時間 %d 分 | `game/scripts/metallurgy_panel.gd:347` | 表示文（`_build_operations`） | `%d` |
| `metallurgy_panel.retort.run` | 乾留する | `game/scripts/metallurgy_panel.gd:92`<br>`game/scripts/metallurgy_panel.gd:349`<br>`game/scripts/research_notebook.gd:1082`<br>`game/scripts/saved_text.gd:82` | 表示文 | なし |
| `metallurgy_panel.retort.heat_note` | 乾留に要る熱は計算していません。 | `game/scripts/metallurgy_panel.gd:350`<br>`game/scripts/metallurgy_panel.gd:1010` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.retort.tar_note` | タールの量には、捕集できずに失われた分も含みます。 | `game/scripts/metallurgy_panel.gd:351` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.retort.note_500` | 500 ℃ の結果は、試験の回帰式による予測です（標準誤差 %s）。 | `game/scripts/metallurgy_panel.gd:1003` | ラベル・本文（`_render_results`） | `%s` ← `"` |
| `metallurgy_panel.retort.note_900` | 900 ℃ の結果は、同じ石炭のパイロット試験の再現です。 | `game/scripts/metallurgy_panel.gd:1007` | ラベル・本文（`_render_results`） | なし |
| `metallurgy_panel.assay.title` | 鉄の分析 | `game/scripts/metallurgy_panel.gd:355`<br>`game/scripts/saved_text.gd:90` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.assay.description` | 試料を塩酸に溶かし、アンモニア水で鉄を水酸化鉄として沈め、ろ過して強熱し、酸化鉄(III) として量ります。 | `game/scripts/metallurgy_panel.gd:356` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.assay.digest` | 塩酸で溶かす | `game/scripts/metallurgy_panel.gd:94`<br>`game/scripts/metallurgy_panel.gd:358`<br>`game/scripts/research_notebook.gd:1083`<br>`game/scripts/saved_text.gd:83` | 表示文 | なし |
| `metallurgy_panel.assay.acid` | 塩酸 %s mL | `game/scripts/metallurgy_panel.gd:357`<br>`game/scripts/metallurgy_panel.gd:661` | 表示文（`_build_operations`） | `%s` |
| `metallurgy_panel.assay.ammonia` | アンモニア水を加える | `game/scripts/metallurgy_panel.gd:95`<br>`game/scripts/metallurgy_panel.gd:360`<br>`game/scripts/saved_text.gd:84` | 表示文 | なし |
| `metallurgy_panel.assay.ammonia_ml` | アンモニア水 %s mL | `game/scripts/metallurgy_panel.gd:359`<br>`game/scripts/metallurgy_panel.gd:662` | 表示文（`_build_operations`） | `%s` |
| `metallurgy_panel.assay.filter` | ろ過する | `game/scripts/metallurgy_panel.gd:96`<br>`game/scripts/metallurgy_panel.gd:362`<br>`game/scripts/saved_text.gd:85` | 表示文 | なし |
| `metallurgy_panel.assay.wash` | 沈殿を洗う | `game/scripts/metallurgy_panel.gd:97`<br>`game/scripts/metallurgy_panel.gd:363`<br>`game/scripts/saved_text.gd:86` | 表示文 | なし |
| `metallurgy_panel.assay.ignite` | 強熱する | `game/scripts/metallurgy_panel.gd:98`<br>`game/scripts/metallurgy_panel.gd:366`<br>`game/scripts/research_notebook.gd:1084`<br>`game/scripts/saved_text.gd:87` | 表示文 | なし |
| `metallurgy_panel.assay.weigh` | 量る | `game/scripts/ceramics_panel.gd:109`<br>`game/scripts/ceramics_panel.gd:118`<br>`game/scripts/ceramics_panel.gd:408`<br>`game/scripts/ceramics_panel.gd:440`<br>`game/scripts/metallurgy_panel.gd:99`<br>`game/scripts/metallurgy_panel.gd:367`<br>`game/scripts/research_notebook.gd:1081`<br>`game/scripts/research_notebook.gd:1113`<br>`game/scripts/saved_text.gd:88`<br>`game/scripts/soap_panel.gd:113`<br>`game/scripts/soap_panel.gd:121`<br>`game/scripts/soap_panel.gd:289`<br>`game/scripts/soap_panel.gd:336` | 表示文 | なし |
| `metallurgy_panel.assay.calculate` | 鉄の割合を計算する | `game/scripts/metallurgy_panel.gd:100`<br>`game/scripts/metallurgy_panel.gd:368`<br>`game/scripts/research_notebook.gd:1085`<br>`game/scripts/saved_text.gd:89` | 表示文 | なし |
| `metallurgy_panel.assay.result` | 鉄の割合 %.2f%%（強熱した酸化鉄(III) %s g から） | `game/scripts/metallurgy_panel.gd:962` | ラベル・本文（`_render_iron`） | `%.2f`, `%%`, `%s` ← `[float(assay.iron.value) * 100.0, _grams(assay.residue)]` |
| `metallurgy_panel.product` | %s　%s g | `game/scripts/ceramics_panel.gd:748`<br>`game/scripts/ceramics_panel.gd:1083`<br>`game/scripts/metallurgy_panel.gd:658`<br>`game/scripts/metallurgy_panel.gd:934`<br>`game/scripts/metallurgy_panel.gd:982`<br>`game/scripts/metallurgy_panel.gd:1002` | 表示文（`_step_text`） | `%s`, `%s` ← `[str(step.get("name", "")), Metallurgy._number_text(float(step.grams))]` |
| `metallurgy_panel.gas_volume` | %s L（0 ℃・1 気圧） | `game/scripts/metallurgy_panel.gd:991` | ラベル・本文（`_render_results`） | `%s` ← `_number_text(snappedf(float(product.litres)` |
| `metallurgy_panel.atmosphere.air` | 空気中 | `game/scripts/saved_text.gd:993` | 表示文（`_value`） | なし |
| `metallurgy_panel.name.coal` | 石炭 | `game/scripts/metallurgy_panel.gd:52` | 表示文 | なし |
| `metallurgy_panel.name.ore` | 鉱石 | `game/scripts/location_study.gd:2055`<br>`game/scripts/metallurgy_panel.gd:53` | 表示文（`_material_name`） | なし |
| `metallurgy_panel.name.pyrite_ore` | 黄鉄鉱の鉱石 | `game/scripts/metallurgy_panel.gd:54` | 表示文 | なし |
| `metallurgy_panel.name.limestone_ore` | 石灰石（採ったまま） | `game/scripts/metallurgy_panel.gd:55` | 表示文 | なし |
| `metallurgy_panel.name.cinder` | 焼鉱 | `game/scripts/metallurgy_panel.gd:58`<br>`game/scripts/mine_panel.gd:24` | 表示文 | なし |
| `metallurgy_panel.name.field_sample` | 地面の試料 | `game/scripts/ceramics_panel.gd:98`<br>`game/scripts/ceramics_panel.gd:541`<br>`game/scripts/ceramics_panel.gd:542`<br>`game/scripts/fertilizer_panel.gd:71`<br>`game/scripts/fertilizer_panel.gd:665`<br>`game/scripts/metallurgy_panel.gd:59`<br>`game/scripts/metallurgy_panel.gd:83`<br>`game/scripts/metallurgy_panel.gd:434`<br>`game/scripts/research_notebook.gd:1664`<br>`game/scripts/research_notebook.gd:1712` | 表示文 | なし |
| `metallurgy_panel.name.charcoal` | 木炭 | `game/scripts/metallurgy_panel.gd:61`<br>`game/scripts/research_notebook.gd:1634` | 表示文 | なし |
| `metallurgy_panel.name.coke` | コークス | `game/scripts/metallurgy_panel.gd:62`<br>`game/scripts/research_notebook.gd:1631` | 表示文 | なし |
| `metallurgy_panel.name.char` | 半成コークス | `game/scripts/metallurgy_panel.gd:63`<br>`game/scripts/research_notebook.gd:1633` | 表示文 | なし |
| `metallurgy_panel.name.tar` | タール | `game/scripts/metallurgy_panel.gd:64` | 表示文 | なし |
| `metallurgy_panel.name.tar_and_light_oil` | タールと軽油 | `game/scripts/metallurgy_panel.gd:65` | 表示文 | なし |
| `metallurgy_panel.name.loss` | 回収できなかった分 | `game/scripts/metallurgy_panel.gd:66` | 表示文 | なし |
| `metallurgy_panel.name.wood_volatiles` | 木から出た揮発分 | `game/scripts/metallurgy_panel.gd:67` | 表示文 | なし |
| `metallurgy_panel.name.liquor` | 乾留の液 | `game/scripts/metallurgy_panel.gd:68` | 表示文 | なし |
| `metallurgy_panel.name.gas` | 乾留のガス | `game/scripts/metallurgy_panel.gd:69` | 表示文 | なし |
| `metallurgy_panel.name.crucible` | るつぼの中身 | `game/scripts/ceramics_panel.gd:98`<br>`game/scripts/metallurgy_panel.gd:70`<br>`game/scripts/metallurgy_panel.gd:85`<br>`game/scripts/research_notebook.gd:1629`<br>`game/scripts/research_notebook.gd:1658` | 表示文 | なし |
| `metallurgy_panel.name.weighed` | 量り取った試料 | `game/scripts/ceramics_panel.gd:99`<br>`game/scripts/metallurgy_panel.gd:84`<br>`game/scripts/metallurgy_panel.gd:934`<br>`game/scripts/research_notebook.gd:1660`<br>`game/scripts/research_notebook.gd:1696`<br>`game/scripts/research_notebook.gd:1713`<br>`game/scripts/research_notebook.gd:1742`<br>`game/scripts/soap_panel.gd:72` | 表示文 | なし |
| `metallurgy_panel.name.pack_residue` | 残った炭 | `game/scripts/metallurgy_panel.gd:86`<br>`game/scripts/research_notebook.gd:1630` | 表示文 | なし |
| `metallurgy_panel.refusal.retort_range` | この石炭とこの条件の乾留は、計算できる範囲の外です（出典のデータがありません）。 | `game/scripts/metallurgy_panel.gd:26` | 表示文 | なし |
| `metallurgy_panel.refusal.temperature_range` | この温度は計算できる範囲の外です。%d〜%d ℃ で試してください。 | `game/scripts/metallurgy_panel.gd:27` | 表示文 | `%d`, `%d` |
| `metallurgy_panel.refusal.acid_short` | 塩酸が足りません。試料をすべて溶かすには、もっと多くの塩酸が要ります。 | `game/scripts/metallurgy_panel.gd:28` | 表示文 | なし |
| `metallurgy_panel.refusal.ignition_cool` | 強熱の温度が低すぎます。600 ℃ 以上にしてください。 | `game/scripts/metallurgy_panel.gd:29` | 表示文 | なし |
| `metallurgy_panel.refusal.unwashed` | 沈殿に塩が残っています。洗ってから強熱してください。 | `game/scripts/metallurgy_panel.gd:30` | 表示文 | なし |
| `metallurgy_panel.refusal.sample_short` | 試料が足りません。 | `game/scripts/metallurgy_panel.gd:31` | 表示文 | なし |
| `metallurgy_panel.refusal.not_reported` | この試料の報告がまだ届いていません。 | `game/scripts/ceramics_panel.gd:62`<br>`game/scripts/fertilizer_panel.gd:47`<br>`game/scripts/metallurgy_panel.gd:32` | 表示文 | なし |
| `metallurgy_panel.refusal.already_received` | この試料はもう受け取っています。 | `game/scripts/ceramics_panel.gd:63`<br>`game/scripts/fertilizer_panel.gd:48`<br>`game/scripts/metallurgy_panel.gd:33` | 表示文 | なし |
| `metallurgy_panel.refusal.water` | 水の試料は冶金の実験に使えません。実験台で調べてください。 | `game/scripts/fertilizer_panel.gd:49`<br>`game/scripts/metallurgy_panel.gd:34` | 表示文 | なし |
| `metallurgy_panel.refusal.unsupported` | この試料の成分は、冶金の実験で扱えません。 | `game/scripts/metallurgy_panel.gd:35` | 表示文 | なし |
| `metallurgy_panel.refusal.coal_outside` | この石炭は、計算に使う試験の石炭の範囲の外です。 | `game/scripts/metallurgy_panel.gd:36` | 表示文 | なし |
| `metallurgy_panel.refusal.prediction_outside` | この条件での予測は、試験で観測された範囲の外です。 | `game/scripts/metallurgy_panel.gd:37` | 表示文 | なし |
| `metallurgy_panel.refusal.element_balance` | この石炭の分析では元素の収支が合いません。分析し直してください。 | `game/scripts/metallurgy_panel.gd:38` | 表示文 | なし |
| `metallurgy_panel.refusal.no_pilot` | この石炭・条件・規模のパイロット試験のデータがありません。 | `game/scripts/metallurgy_panel.gd:39` | 表示文 | なし |
| `metallurgy_panel.refusal.inconsistent` | この石炭の試験のデータに不整合があるため、計算できません。 | `game/scripts/metallurgy_panel.gd:40` | 表示文 | なし |
| `metallurgy_panel.refusal.wood` | 木の乾留は、この温度と時間では計算できません。 | `game/scripts/metallurgy_panel.gd:41` | 表示文 | なし |
| `metallurgy_panel.vessel.ammonia` | アンモニア水 | `game/scripts/research_notebook.gd:1635` | 表示文（`metallurgy_vessel`） | なし |
| `metallurgy_panel.apparatus.crucible` | るつぼ | `game/scripts/research_notebook.gd:1642` | 表示文（`metallurgy_vessel`） | なし |
| `metallurgy_panel.instrument.iron` | 鉄の割合 | `game/scripts/research_notebook.gd:2202` | 表示文（`instrument_name`） | なし |
| `metallurgy_panel.refusal.glassware` | 分析の器具がすべて使用中です。使った器具を洗ってから使ってください。 | `game/scripts/metallurgy_panel.gd:43` | 表示文 | なし |
| `metallurgy_panel.refusal.order` | この手順はまだ行えません。前の手順を先に行ってください。 | `game/scripts/metallurgy_panel.gd:44` | 表示文 | なし |
| `metallurgy_panel.refusal.ammonia_short` | アンモニア水の在庫が足りません。 | `game/scripts/metallurgy_panel.gd:45` | 表示文 | なし |
| `metallurgy_panel.refusal.input` | 入力した数が正しくありません。範囲の中の数を入れてください。 | `game/scripts/ceramics_panel.gd:64`<br>`game/scripts/metallurgy_panel.gd:46`<br>`game/scripts/soap_panel.gd:102` | 表示文 | なし |
| `metallurgy_panel.assay.clean` | 器具を洗う | `game/scripts/metallurgy_panel.gd:93`<br>`game/scripts/metallurgy_panel.gd:370`<br>`game/scripts/saved_text.gd:91` | 表示文 | なし |
| `metallurgy_panel.item_received` | %s（受け取った試料、%s g） | `game/scripts/ceramics_panel.gd:557`<br>`game/scripts/fertilizer_panel.gd:650`<br>`game/scripts/metallurgy_panel.gd:454`<br>`game/scripts/soap_panel.gd:423` | 表示文（`bench_item`） | `%s`, `%s` ← `[name, shown]` |
| `metallurgy_panel.item_standard` | %s（標準の試料、%s g） | `game/scripts/ceramics_panel.gd:556`<br>`game/scripts/elec_panel.gd:216`<br>`game/scripts/fertilizer_panel.gd:650`<br>`game/scripts/metallurgy_panel.gd:455`<br>`game/scripts/soap_panel.gd:422` | 表示文（`bench_item`） | `%s`, `%s` ← `[name, shown]` |
| `metallurgy_panel.item_lot` | %s（%s g） | `game/scripts/ceramics_panel.gd:558`<br>`game/scripts/elec_panel.gd:217`<br>`game/scripts/fertilizer_panel.gd:650`<br>`game/scripts/metallurgy_panel.gd:456`<br>`game/scripts/organic_panel.gd:543`<br>`game/scripts/organic_panel.gd:1067`<br>`game/scripts/organic_panel.gd:1103`<br>`game/scripts/salt_cell_view.gd:417`<br>`game/scripts/soap_panel.gd:424` | 表示文（`bench_item`） | `%s`, `%s` ← `[name, shown]` |
| `metallurgy_panel.observation` | %s：%s。%s。 | `game/scripts/research_notebook.gd:1331`<br>`game/scripts/research_notebook.gd:1409`<br>`game/scripts/research_notebook.gd:1442`<br>`game/scripts/research_notebook.gd:1517`<br>`game/scripts/research_notebook.gd:1938`<br>`game/scripts/research_notebook.gd:1964`<br>`game/scripts/research_notebook.gd:2162` | 表示文（`lot_appearance_text`） | `%s`, `%s`, `%s` ← `[name, color_name(str(seen.get("color", ""))), magnet]` |
| `metallurgy_panel.magnetic` | 磁石に付きます | `game/scripts/research_notebook.gd:1330` | 表示文（`lot_appearance_text`） | なし |
| `metallurgy_panel.not_magnetic` | 磁石に付きません | `game/scripts/research_notebook.gd:1330` | 表示文（`lot_appearance_text`） | なし |
| `metallurgy_panel.predict_iron` | 予測する鉄の割合 %.1f%% | `game/scripts/metallurgy_panel.gd:408` | 表示文（`_study_spec`） | `%.1f`, `%%` ← `v` |
| `metallurgy_panel.fuel_note` | 炉の燃料は数えていません。 | `game/scripts/metallurgy_panel.gd:340`<br>`game/scripts/metallurgy_panel.gd:352`<br>`game/scripts/metallurgy_panel.gd:996`<br>`game/scripts/metallurgy_panel.gd:1011` | ラベル・本文（`_build_operations`） | なし |
| `metallurgy_panel.refusal.water_short` | 洗う水が足りません。 | `game/scripts/metallurgy_panel.gd:48` | 表示文 | なし |

## mine

画面・部品：mine

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `mine.panel.heading` | 採掘所 | `game/scripts/incident_panel.gd:111`<br>`game/scripts/mine_panel.gd:78`<br>`game/scripts/mine_panel.gd:417` | 表示文（`_facility_label`） | なし |
| `mine.panel.description` | 調べて見つけた鉱床から鉱石を掘り、主成分をこの地域の倉庫へ運びます。 | `game/scripts/mine_panel.gd:84` | ラベル・本文（`_init`） | なし |
| `mine.panel.no_deposit` | この地点には、まだ見つけた鉱床がありません。調査で鉱床を見つけてから建ててください。 | `game/scripts/mine_panel.gd:210` | 表示文（`error_text`） | なし |
| `mine.panel.start` | 採掘所を建てる | `game/scripts/mine_panel.gd:87` | ボタン（`_init`） | なし |
| `mine.panel.rate` | 1 日に掘る量 | `game/scripts/mine_panel.gd:178`<br>`game/scripts/petroleum_panel.gd:405` | ラベル・本文（`_rate_row`） | なし |
| `mine.panel.unit` | t | `game/scripts/mine_panel.gd:187`<br>`game/scripts/petroleum_panel.gd:412` | 表示文（`_rate_row`） | なし |
| `mine.panel.build` | 建設する | `game/scripts/mine_panel.gd:108`<br>`game/scripts/works_panel.gd:422` | ボタン（`_init`） | なし |
| `mine.panel.cancel` | やめる | `game/scripts/mine_panel.gd:111`<br>`game/scripts/mine_panel.gd:422`<br>`game/scripts/mine_panel.gd:480`<br>`game/scripts/petroleum_panel.gd:484`<br>`game/scripts/regional_inventory.gd:614`<br>`game/scripts/regional_inventory.gd:640`<br>`game/scripts/regional_inventory.gd:1519`<br>`game/scripts/works_panel.gd:2304`<br>`game/scripts/works_panel.gd:2574`<br>`game/scripts/works_panel.gd:2593`<br>`game/scripts/works_panel.gd:2821`<br>`game/scripts/works_panel.gd:2866`<br>`game/scripts/works_panel.gd:2909`<br>`game/scripts/works_panel.gd:2930`<br>`game/scripts/works_panel.gd:2953` | ボタン（`_init`） | なし |
| `mine.quote.construction` | 建設費 %s 銀 | `game/scripts/mine_panel.gd:294`<br>`game/scripts/works_panel.gd:1680` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.construction_silver)))` |
| `mine.quote.crew` | 人員 %d 人 | `game/scripts/mine_panel.gd:295`<br>`game/scripts/works_panel.gd:1681` | ラベル・本文（`_render_quote`） | `%d` ← `int(quote.crew)` |
| `mine.quote.daily` | 1 日の費用 %s 銀（人件費・維持費・動力・運賃） | `game/scripts/mine_panel.gd:296`<br>`game/scripts/works_panel.gd:1682` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.daily_silver)))` |
| `mine.quote.item` | 倉庫に入る品目：%s（調べた品位 %s%% の鉱石から） | `game/scripts/mine_panel.gd:297` | ラベル・本文（`_render_quote`） | `%s`, `%s`, `%%` ← `[item_name(str(quote.cargo)), "%.1f" % float(quote.surveyed_grade_percent)]` |
| `mine.quote.note` | 鉱石は採掘所で主成分だけに分けて倉庫へ運ぶものとして扱っています（実際の精製の工程は省いています）。 | `game/scripts/mine_panel.gd:101` | ラベル・本文（`_init`） | なし |
| `mine.result.built` | 採掘所を建てました（%s、1 日 %s t）。 | `game/scripts/mine_panel.gd:311` | ラベル・本文（`build`） | `%s`, `%s` ← `[item_name(str(built.mine.cargo)), Map._tonnes(float(built.mine.ore_t_per_day))]` |
| `mine.result.rate_changed` | 班の人数を変えるため、%d 日後から新しい量で掘ります。 | `game/scripts/mine_panel.gd:382` | ラベル・本文（`apply_rate`） | `%d` ← `int(changed_rate.get("days"` |
| `mine.status.stopped` | 停止中 | `game/scripts/mine_panel.gd:29`<br>`game/scripts/mine_panel.gd:319`<br>`game/scripts/petroleum_panel.gd:312`<br>`game/scripts/works_panel.gd:1752` | 表示文 | なし |
| `mine.rate.apply` | 変更する | `game/scripts/mine_panel.gd:191`<br>`game/scripts/petroleum_panel.gd:429`<br>`game/scripts/regional_inventory.gd:874`<br>`game/scripts/regional_inventory.gd:1883`<br>`game/scripts/works_panel.gd:1033`<br>`game/scripts/works_panel.gd:1080`<br>`game/scripts/works_panel.gd:1928`<br>`game/scripts/works_panel.gd:2158`<br>`game/scripts/works_panel.gd:2180`<br>`game/scripts/works_panel.gd:2198`<br>`game/scripts/works_panel.gd:2214`<br>`game/scripts/works_panel.gd:2251`<br>`game/scripts/works_panel.gd:2332`<br>`game/scripts/works_panel.gd:2359`<br>`game/scripts/works_panel.gd:2422`<br>`game/scripts/works_panel.gd:2479`<br>`game/scripts/works_panel.gd:2654`<br>`game/scripts/works_panel.gd:2786`<br>`game/scripts/works_panel.gd:2846` | ボタン（`_rate_row`） | なし |
| `mine.mined` | これまでに掘った量 %s t | `game/scripts/mine_panel.gd:328` | ラベル・本文（`_render_mine`） | `%s` ← `Map._tonnes(float(mine.get("mined_t"` |
| `mine.button.remove` | 撤去 | `game/scripts/mine_panel.gd:167`<br>`game/scripts/mine_panel.gd:475`<br>`game/scripts/mine_panel.gd:479`<br>`game/scripts/petroleum_panel.gd:391`<br>`game/scripts/petroleum_panel.gd:446`<br>`game/scripts/petroleum_panel.gd:479`<br>`game/scripts/petroleum_panel.gd:483` | ボタン（`_init`） | なし |
| `mine.confirm.remove` | 採掘所を撤去します。建設費は戻りません。 | `game/scripts/mine_panel.gd:478` | 確認ダイアログの本文（`confirm_remove`） | なし |
| `mine.reason.exhausted` | 鉱床を掘り尽くしました。 | `game/scripts/mine_panel.gd:366` | 表示文（`reason_lines`） | なし |
| `mine.reason.no_route` | 採掘所から倉庫まで運ぶ道がありません。 | `game/scripts/mine_panel.gd:368` | 表示文（`reason_lines`） | なし |
| `mine.error.unsupported_mineral` | この鉱物は、いまは使い道がないため掘れません。 | `game/scripts/mine_panel.gd:211` | エラー表示（`error_text`） | なし |
| `mine.error.already_mined` | この鉱床には、すでに採掘所があります。 | `game/scripts/mine_panel.gd:212` | エラー表示（`error_text`） | なし |
| `mine.error.no_route` | この地点から倉庫まで運ぶ道がありません。 | `game/scripts/mine_panel.gd:213` | エラー表示（`error_text`） | なし |
| `mine.error.funds` | 資金が足りません（必要 %s 銀）。 | `game/scripts/mine_panel.gd:214`<br>`game/scripts/petroleum_panel.gd:127`<br>`game/scripts/works_panel.gd:1363` | エラー表示（`error_text`） | `%s` ← `Bar.grouped(str(int(error.get("required"` |
| `mine.error.factory_site` | 採掘所を建てるには、この地域に工場用地が必要です。惑星の画面で置いてください。 | `game/scripts/mine_panel.gd:215`<br>`game/scripts/works_panel.gd:1364` | エラー表示（`error_text`） | なし |
| `mine.supply.warehouse` | %s：倉庫の%sを使います | `game/scripts/regional_inventory.gd:1969` | 表示文（`supply_lines`） | `%s`, `%s` ← `[name, name]` |
| `mine.supply.deposit` | %s：鉱床から直接運びます | `game/scripts/regional_inventory.gd:1970` | 表示文（`supply_lines`） | `%s` ← `name` |
| `mine.supply.merchant` | %s：%s の商人から買います（%s 銀/kg） | `game/scripts/regional_inventory.gd:1973` | 表示文（`supply_lines`） | `%s`, `%s`, `%s` ← `[name, city, export_price_text(float(price)) if price != null else "？"]` |
| `mine.output.title` | 採掘したものの扱い | `game/scripts/mine_panel.gd:134` | 表示文（`_init`） | なし |
| `mine.output.separated` | 分けて倉庫へ入れる | `game/scripts/mine_panel.gd:136` | 選択肢（`_init`） | なし |
| `mine.output.lots` | 鉱石のまま置き場に積む | `game/scripts/mine_panel.gd:137` | 選択肢（`_init`） | なし |
| `mine.output.yard` | 置き場の鉱石 %s t | `game/scripts/mine_panel.gd:334` | ラベル・本文（`_render_mine`） | `%s` ← `Map._tonnes(yard)` |
| `mine.output.issue` | 置き場から払い出す | `game/scripts/mine_panel.gd:142` | ボタン（`_init`） | なし |
| `mine.note.sand_washing` | 砂は採掘所で洗って、粘土の細かい粒を除いています（暫定）。洗いの水は数えていません。 | `game/scripts/mine_panel.gd:144` | ラベル・本文（`_init`） | なし |
| `mine.explosive.title` | 発破の火薬 | `game/scripts/mine_panel.gd:147` | 表示文（`_init`） | なし |
| `mine.explosive.none` | 使わない | `game/scripts/mine_panel.gd:149` | 選択肢（`_init`） | なし |
| `mine.explosive.usage` | 火薬 %s kg/日 | `game/scripts/mine_panel.gd:342` | ラベル・本文（`_render_mine`） | `%s` ← `Bar.mass_number(ex_kg)` |
| `mine.explosive.efficiency` | 1 人 1 日に掘る量 %s t（火薬なしの %s 倍） | `game/scripts/mine_panel.gd:345` | ラベル・本文（`_render_mine`） | `%s`, `%s` |
| `mine.explosive.efficiency_missing` | 1 人 1 日に掘る量 %s t（火薬を使えば %s 倍） | `game/scripts/mine_panel.gd:345` | ラベル・本文（`_render_mine`） | `%s`, `%s` |
| `mine.explosive.missing` | 火薬がないため、火薬を使わずに掘っています。 | `game/scripts/mine_panel.gd:159` | ラベル・本文（`_init`） | なし |

## nitric_panel

画面・部品：nitric_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `nitric_panel.tab` | 硝酸 | `game/scripts/fertilizer_panel.gd:239` | ボタン（`_build_ui`） | なし |
| `nitric_panel.op.retort` | レトルトで蒸留する | `game/scripts/nitric_view.gd:56`<br>`game/scripts/research_notebook.gd:1237`<br>`game/scripts/saved_text.gd:184` | 表示文 | なし |
| `nitric_panel.op.oxidize` | アンモニアを酸化する | `game/scripts/nitric_view.gd:57`<br>`game/scripts/research_notebook.gd:1238`<br>`game/scripts/saved_text.gd:185` | 表示文 | なし |
| `nitric_panel.op.absorb` | 吸収の塔に通す | `game/scripts/nitric_view.gd:58`<br>`game/scripts/research_notebook.gd:1239`<br>`game/scripts/saved_text.gd:186` | 表示文 | なし |
| `nitric_panel.op.soda` | ソーダの塔に通す | `game/scripts/nitric_view.gd:59`<br>`game/scripts/research_notebook.gd:1240`<br>`game/scripts/saved_text.gd:187` | 表示文 | なし |
| `nitric_panel.op.titrate` | 酸を滴定する | `game/scripts/nitric_view.gd:60`<br>`game/scripts/research_notebook.gd:1241`<br>`game/scripts/saved_text.gd:188` | 表示文 | なし |
| `nitric_panel.op.hydrometer` | 比重を測る | `game/scripts/nitric_view.gd:61`<br>`game/scripts/research_notebook.gd:1242`<br>`game/scripts/saved_text.gd:189` | 表示文 | なし |
| `nitric_panel.op.pour` | 注ぐ | `game/scripts/nitric_view.gd:62`<br>`game/scripts/research_notebook.gd:1246`<br>`game/scripts/saved_text.gd:190` | 表示文 | なし |
| `nitric_panel.op.vent` | 残りのガスを大気へ出す | `game/scripts/nitric_view.gd:63`<br>`game/scripts/research_notebook.gd:1243`<br>`game/scripts/saved_text.gd:191` | 表示文 | なし |
| `nitric_panel.op.weigh` | 量る | `game/scripts/nitric_view.gd:64`<br>`game/scripts/research_notebook.gd:1244`<br>`game/scripts/saved_text.gd:192` | 表示文 | なし |
| `nitric_panel.op.observe` | 観察する | `game/scripts/nitric_view.gd:65`<br>`game/scripts/research_notebook.gd:1245`<br>`game/scripts/saved_text.gd:193` | 表示文 | なし |
| `nitric_panel.input.pot` | 鍋の温度 %d ℃ | `game/scripts/nitric_view.gd:446`<br>`game/scripts/nitric_view.gd:745` | 表示文（`_build_making`） | `%d` |
| `nitric_panel.input.condenser` | 凝縮の水 %d ℃ | `game/scripts/nitric_view.gd:447`<br>`game/scripts/nitric_view.gd:746` | 表示文（`_build_making`） | `%d` |
| `nitric_panel.input.ammonia` | アンモニア %s %%（空気と） | `game/scripts/nitric_view.gd:452`<br>`game/scripts/nitric_view.gd:749` | 表示文（`_build_making`） | `%s`, `%%` |
| `nitric_panel.input.preheat` | 予熱 %d ℃ | `game/scripts/nitric_view.gd:453`<br>`game/scripts/nitric_view.gd:753` | 表示文（`_build_making`） | `%d` |
| `nitric_panel.input.electric` | 網を電気で温める | `game/scripts/nitric_view.gd:456`<br>`game/scripts/nitric_view.gd:751` | ラベル・本文（`_build_making`） | なし |
| `nitric_panel.input.gauze` | 網の温度 %d ℃ | `game/scripts/nitric_view.gd:460`<br>`game/scripts/nitric_view.gd:752` | 表示文（`_build_making`） | `%d` |
| `nitric_panel.input.cooling` | 冷却の水 %d ℃ | `game/scripts/nitric_view.gd:466`<br>`game/scripts/nitric_view.gd:754` | 表示文（`_build_making`） | `%d` |
| `nitric_panel.input.pour_from` | 注ぐ元 | `game/scripts/nitric_view.gd:494` | 表示文（`_build_gases`） | なし |
| `nitric_panel.input.towers` | 塔の数 %d | `game/scripts/nitric_view.gd:477`<br>`game/scripts/nitric_view.gd:759` | 表示文（`_build_gases`） | `%d` |
| `nitric_panel.input.water_temperature` | 水の温度 %d ℃ | `game/scripts/nitric_view.gd:478`<br>`game/scripts/nitric_view.gd:485`<br>`game/scripts/nitric_view.gd:760`<br>`game/scripts/nitric_view.gd:764` | 表示文（`_build_gases`） | `%d` |
| `nitric_panel.name.nitre` | 硝石 | `game/scripts/nitric_view.gd:23` | 表示文 | なし |
| `nitric_panel.name.sulfuric` | 硫酸 | `game/scripts/nitric_view.gd:24` | 表示文 | なし |
| `nitric_panel.name.water` | 水 | `game/scripts/nitric_view.gd:25` | 表示文 | なし |
| `nitric_panel.name.soda_ash` | ソーダ灰 | `game/scripts/nitric_view.gd:26` | 表示文 | なし |
| `nitric_panel.name.ammonia` | アンモニア | `game/scripts/nitric_view.gd:27` | 表示文 | なし |
| `nitric_panel.name.distillate` | 留出した硝酸 %d | `game/scripts/nitric_view.gd:28` | 表示文 | `%d` |
| `nitric_panel.name.cake` | 硝石かす %d | `game/scripts/nitric_view.gd:29` | 表示文 | `%d` |
| `nitric_panel.name.fumes` | レトルトの排気 %d | `game/scripts/nitric_view.gd:30` | 表示文 | `%d` |
| `nitric_panel.name.oxgas` | 酸化したガス %d | `game/scripts/nitric_view.gd:31` | 表示文 | `%d` |
| `nitric_panel.name.condensate` | 凝縮した水 %d | `game/scripts/nitric_view.gd:32` | 表示文 | `%d` |
| `nitric_panel.name.toweracid` | 塔の酸 %d | `game/scripts/nitric_view.gd:33` | 表示文 | `%d` |
| `nitric_panel.name.tail` | 塔から出るガス %d | `game/scripts/nitric_view.gd:34` | 表示文 | `%d` |
| `nitric_panel.name.liquor` | ソーダの塔の液 %d | `game/scripts/nitric_view.gd:35` | 表示文 | `%d` |
| `nitric_panel.name.washed` | 洗ったガス %d | `game/scripts/nitric_view.gd:36` | 表示文 | `%d` |
| `nitric_panel.material.nitric_acid` | 硝酸 | `game/scripts/nitric_view.gd:47` | 表示文 | なし |
| `nitric_panel.material.dried_soda_nitre` | 乾いた硝石 | `game/scripts/nitric_view.gd:48` | 表示文 | なし |
| `nitric_panel.material.nitre_cake` | 硝石かす（重硫酸ナトリウム） | `game/scripts/nitric_view.gd:49` | 表示文 | なし |
| `nitric_panel.material.platinum_gauze` | 白金の網 | `game/scripts/nitric_view.gd:50` | 表示文 | なし |
| `nitric_panel.material.nitrite_nitrate_liquor` | 亜硝酸と硝酸の塩の液 | `game/scripts/nitric_view.gd:51` | 表示文 | なし |
| `nitric_panel.material.sodium_nitrite` | 亜硝酸ナトリウム | `game/scripts/nitric_view.gd:52` | 表示文 | なし |
| `nitric_panel.seen.gas_brown` | 褐色のガス | `game/scripts/nitric_view.gd:112` | 表示文 | なし |
| `nitric_panel.seen.gas_colourless` | 無色のガス | `game/scripts/nitric_view.gd:113` | 表示文 | なし |
| `nitric_panel.seen.acid_fumes` | 空気中で煙を出す酸 | `game/scripts/nitric_view.gd:114` | 表示文 | なし |
| `nitric_panel.seen.acid_no_fumes` | 煙を出さない酸 | `game/scripts/nitric_view.gd:115` | 表示文 | なし |
| `nitric_panel.seen.solid` | 固体 | `game/scripts/nitric_view.gd:116` | 表示文 | なし |
| `nitric_panel.seen.liquid` | 液体 | `game/scripts/nitric_view.gd:117` | 表示文 | なし |
| `nitric_panel.place.retort_pot` | レトルトの鍋 | `game/scripts/nitric_view.gd:92` | 表示文 | なし |
| `nitric_panel.place.gauze` | 網 | `game/scripts/nitric_view.gd:93` | 表示文 | なし |
| `nitric_panel.place.water_jacket` | 冷却の水 | `game/scripts/nitric_view.gd:94` | 表示文 | なし |
| `nitric_panel.place.sample` | 試料 | `game/scripts/nitric_view.gd:95`<br>`game/scripts/nitric_view.gd:502`<br>`game/scripts/nitric_view.gd:769` | 表示文 | なし |
| `nitric_panel.place.alkali_burette` | アルカリのビュレット | `game/scripts/nitric_view.gd:96` | 表示文 | なし |
| `nitric_panel.place.hydrometer_jar` | 浮ばかりの筒 | `game/scripts/nitric_view.gd:97` | 表示文 | なし |
| `nitric_panel.instrument.balance` | 天秤 | `game/scripts/nitric_view.gd:100`<br>`game/scripts/research_notebook.gd:2261` | 表示文 | なし |
| `nitric_panel.instrument.burette` | ビュレット | `game/scripts/nitric_view.gd:101`<br>`game/scripts/research_notebook.gd:2262` | 表示文 | なし |
| `nitric_panel.instrument.hydrometer` | 浮ばかり | `game/scripts/nitric_view.gd:102`<br>`game/scripts/research_notebook.gd:2263` | 表示文 | なし |
| `nitric_panel.instrument.thermometer` | 温度計 | `game/scripts/nitric_view.gd:103`<br>`game/scripts/research_notebook.gd:2264` | 表示文 | なし |
| `nitric_panel.value.acid` | 硝酸 %s %%（滴定） | `game/scripts/nitric_view.gd:107` | 表示文 | `%s`, `%%` |
| `nitric_panel.value.free_acid` | 遊離の酸 %s %% | `game/scripts/nitric_view.gd:108` | 表示文 | `%s`, `%%` |
| `nitric_panel.value.density` | 硝酸 %s %%（比重から） | `game/scripts/nitric_view.gd:109` | 表示文 | `%s`, `%%` |
| `nitric_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/nitric_view.gd:71` | 表示文 | なし |
| `nitric_panel.refusal.temperature_range` | 温度が扱える範囲の外です。 | `game/scripts/nitric_view.gd:72` | 表示文 | なし |
| `nitric_panel.refusal.composition_range` | この組成は扱える範囲の外です。 | `game/scripts/nitric_view.gd:73` | 表示文 | なし |
| `nitric_panel.refusal.explosive_mixture` | アンモニアが 12 % を超える混合は爆発のおそれがあるため、扱えません。 | `game/scripts/nitric_view.gd:74` | 表示文 | なし |
| `nitric_panel.refusal.oxygen_short` | 酸素が足りません。空気を増やしてください。 | `game/scripts/nitric_view.gd:75` | 表示文 | なし |
| `nitric_panel.refusal.towers_range` | 塔の数は 1〜8 にしてください。 | `game/scripts/nitric_view.gd:76` | 表示文 | なし |
| `nitric_panel.refusal.acid_too_strong` | この条件では、酸はこれ以上濃くなりません（50 %、冷たい水で 65 % まで）。 | `game/scripts/nitric_view.gd:77` | 表示文 | なし |
| `nitric_panel.refusal.no_nitrogen_oxides` | このガスには窒素の酸化物がありません。 | `game/scripts/nitric_view.gd:78` | 表示文 | なし |
| `nitric_panel.refusal.soda_short` | ソーダが足りません。 | `game/scripts/nitric_view.gd:79` | 表示文 | なし |
| `nitric_panel.refusal.unsolved` | 計算が収まりませんでした。条件を変えてください。 | `game/scripts/nitric_view.gd:80` | 表示文 | なし |
| `nitric_panel.refusal.occupied` | この器具は使用中です。 | `game/scripts/nitric_view.gd:81` | 表示文 | なし |
| `nitric_panel.refusal.short` | 材料が足りません。 | `game/scripts/nitric_view.gd:82` | 表示文 | なし |
| `nitric_panel.refusal.charge_too_large` | 仕込みが多すぎます。 | `game/scripts/nitric_view.gd:83` | 表示文 | なし |
| `nitric_panel.refusal.wrong_stock` | この材料は、この操作に使えません。 | `game/scripts/nitric_view.gd:84` | 表示文 | なし |
| `nitric_panel.refusal.not_titratable` | この試料は滴定できません。 | `game/scripts/nitric_view.gd:85` | 表示文 | なし |
| `nitric_panel.refusal.sample_measure` | 試料の量が範囲の外です。 | `game/scripts/nitric_view.gd:86` | 表示文 | なし |
| `nitric_panel.refusal.not_nitric_acid` | 硝酸を選んでください。 | `game/scripts/nitric_view.gd:87` | 表示文 | なし |
| `nitric_panel.refusal.sample_too_small` | 浮ばかりで測るには、液が 100 mL 以上要ります。注いで溜めてください。 | `game/scripts/nitric_view.gd:88` | 表示文 | なし |
| `nitric_panel.note.toxic` | 硝酸の煙と窒素の酸化物は有毒です。 | `game/scripts/nitric_view.gd:403` | ラベル・本文（`_build_operations`） | なし |
| `nitric_panel.note.retort` | レトルトの 2 段目の進み方と硝酸の分解は暫定の値です。 | `game/scripts/nitric_view.gd:132` | 表示文 | なし |
| `nitric_panel.note.gauze` | 網の温度は熱の収支から決まります。 | `game/scripts/nitric_view.gd:132` | 表示文 | なし |
| `nitric_panel.note.ict` | 硝酸の分圧と比重は ICT（1928）の表から計算しています。 | `game/scripts/nitric_view.gd:132` | 表示文 | なし |
| `nitric_panel.predict` | 予測する硝酸 %s %% | `game/scripts/nitric_view.gd:940` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |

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
| `notebook_bench.derive_dialog.text_4` | 新しい手順 #%d で再実験しました。結果をノートに記録してください。 | `game/scripts/notebook_bench.gd:150` | 表示文（`derive_dialog`） | `%d` ← `template_id)` |
| `notebook_bench.dialog.ok_button_text` | 登録 | `game/scripts/notebook_bench.gd:158` | 確認ダイアログのボタン（`_dialog`） | なし |
| `notebook_bench.dialog.cancel_button_text` | 閉じる | `game/scripts/notebook_bench.gd:159` | 確認ダイアログの取消ボタン（`_dialog`） | なし |

## notebook_graph

画面・部品：研究ノート：比較グラフ

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `notebook_graph.units.fraction` | 割合 | `game/scripts/notebook_graph.gd:8` | 表示文（`UNITS`） | なし |
| `notebook_graph.x_title.x_title` | 条件 | `game/scripts/notebook_graph.gd:15` | 表示文（`x_title`） | なし |
| `notebook_graph.y_title.y_title` | 測定値 | `game/scripts/notebook_graph.gd:16`<br>`game/scripts/notebook_graph.gd:27` | 表示文（`y_title`） | なし |
| `notebook_graph.message.message` | 記録と軸を選ぶと、測定値を比較できます。 | `game/scripts/notebook_graph.gd:17` | 表示文（`message`） | なし |
| `notebook_graph.set_series.kelvin` | 温度 | `game/scripts/notebook_graph.gd:27` | 表示文（`set_series`） | なし |
| `notebook_graph.set_series.kilogram` | 質量 | `game/scripts/notebook_graph.gd:27` | 表示文（`set_series`） | なし |
| `notebook_graph.set_series.cubic_metre` | 体積 | `game/scripts/notebook_graph.gd:27` | 表示文（`set_series`） | なし |
| `notebook_graph.draw.legend` | グラフに描ける数値の範囲を超えています。 | `game/scripts/notebook_graph.gd:60`<br>`game/scripts/research_notebook.gd:2474` | 表示文（`_draw`） | なし |
| `notebook_graph.draw.legend_2` | グラフに収まりません。条件の範囲を絞って選び直してください。 | `game/scripts/notebook_graph.gd:75`<br>`game/scripts/notebook_graph.gd:80` | 表示文（`_draw`） | なし |
| `notebook_graph.get_tooltip.text` | 記録 #%d ／ 操作 %d<br>横軸 %.5f ± %.5f %s<br>縦軸 %.5f ± %.5f %s<br>「±」は標準不確かさ u です。誤差上限とは異なります。 | `game/scripts/notebook_graph.gd:121` | 表示文（`_get_tooltip`） | `%d`, `%d`, `%.5f`, `%.5f`, `%s`, `%.5f`, `%.5f`, `%s` |
| `notebook_graph.get_tooltip.text_2` | 誤差棒は標準不確かさ u を表します。点の補間や平均はしていません。 | `game/scripts/notebook_graph.gd:125` | 表示文（`_get_tooltip`） | なし |
| `notebook_graph.units.kilogram_per_day` | kg/日 | `game/scripts/notebook_graph.gd:9` | 表示文（`UNITS`） | なし |
| `notebook_graph.units.gram_per_kg_liquor` | g（母液 1 kg あたり） | `game/scripts/notebook_graph.gd:9` | 表示文（`UNITS`） | なし |
| `notebook_graph.units.theoretical_stages` | 段 | `game/scripts/notebook_graph.gd:11`<br>`game/scripts/organic_panel.gd:854` | 表示文（`UNITS`） | なし |

## notebook_workspace

画面・部品：研究ノートの保存・読込（エラー表示）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `notebook_workspace.record_current.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:331`<br>`game/scripts/notebook_workspace.gd:331` | エラー表示（`record_current`） | なし |
| `notebook_workspace.save_workspace.error` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:350`<br>`game/scripts/notebook_workspace.gd:350` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_2` | 保存データが大きすぎます。 | `game/scripts/notebook_workspace.gd:374`<br>`game/scripts/notebook_workspace.gd:374`<br>`game/scripts/notebook_workspace.gd:377`<br>`game/scripts/notebook_workspace.gd:377`<br>`game/scripts/notebook_workspace.gd:380`<br>`game/scripts/notebook_workspace.gd:380`<br>`game/scripts/notebook_workspace.gd:383`<br>`game/scripts/notebook_workspace.gd:383`<br>`game/scripts/notebook_workspace.gd:386`<br>`game/scripts/notebook_workspace.gd:386`<br>`game/scripts/notebook_workspace.gd:389`<br>`game/scripts/notebook_workspace.gd:389`<br>`game/scripts/notebook_workspace.gd:392`<br>`game/scripts/notebook_workspace.gd:392`<br>`game/scripts/notebook_workspace.gd:395`<br>`game/scripts/notebook_workspace.gd:395`<br>`game/scripts/notebook_workspace.gd:398`<br>`game/scripts/notebook_workspace.gd:398`<br>`game/scripts/notebook_workspace.gd:401`<br>`game/scripts/notebook_workspace.gd:401`<br>`game/scripts/notebook_workspace.gd:404`<br>`game/scripts/notebook_workspace.gd:404`<br>`game/scripts/notebook_workspace.gd:407`<br>`game/scripts/notebook_workspace.gd:407`<br>`game/scripts/notebook_workspace.gd:410`<br>`game/scripts/notebook_workspace.gd:410`<br>`game/scripts/notebook_workspace.gd:413`<br>`game/scripts/notebook_workspace.gd:413`<br>`game/scripts/notebook_workspace.gd:416`<br>`game/scripts/notebook_workspace.gd:416`<br>`game/scripts/notebook_workspace.gd:419`<br>`game/scripts/notebook_workspace.gd:419`<br>`game/scripts/notebook_workspace.gd:422`<br>`game/scripts/notebook_workspace.gd:422`<br>`game/scripts/notebook_workspace.gd:432`<br>`game/scripts/notebook_workspace.gd:432`<br>`game/scripts/notebook_workspace.gd:439`<br>`game/scripts/notebook_workspace.gd:439`<br>`game/scripts/notebook_workspace.gd:443`<br>`game/scripts/notebook_workspace.gd:443`<br>`game/scripts/notebook_workspace.gd:471`<br>`game/scripts/notebook_workspace.gd:471`<br>`game/scripts/notebook_workspace.gd:757` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_3` | 保存先を開けませんでした。保存先の空き容量と書き込み権限を確かめてください。 | `game/scripts/notebook_workspace.gd:450`<br>`game/scripts/notebook_workspace.gd:450` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_4` | 保存データを書き込めませんでした。保存先の空き容量を確かめてください。 | `game/scripts/notebook_workspace.gd:456`<br>`game/scripts/notebook_workspace.gd:456` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.save_workspace.error_5` | 保存データを置き換えられませんでした。前の保存はそのまま残っています。 | `game/scripts/notebook_workspace.gd:458`<br>`game/scripts/notebook_workspace.gd:458` | エラー表示（`save_workspace`） | なし |
| `notebook_workspace.load_workspace.error` | 保存データがありません。先に「保存」で保存してください。 | `game/scripts/notebook_workspace.gd:466`<br>`game/scripts/notebook_workspace.gd:466` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_2` | 保存データを開けませんでした。 | `game/scripts/notebook_workspace.gd:469`<br>`game/scripts/notebook_workspace.gd:469` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_3` | 保存データを読み込めませんでした。 | `game/scripts/notebook_workspace.gd:476`<br>`game/scripts/notebook_workspace.gd:476` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_4` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:482`<br>`game/scripts/notebook_workspace.gd:482` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_5` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:494`<br>`game/scripts/notebook_workspace.gd:494` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_6` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:502`<br>`game/scripts/notebook_workspace.gd:502` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_7` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:505`<br>`game/scripts/notebook_workspace.gd:505` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_8` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:514`<br>`game/scripts/notebook_workspace.gd:514` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_9` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:519`<br>`game/scripts/notebook_workspace.gd:519` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_10` | 施設の配置を復元できません：  | `game/scripts/notebook_workspace.gd:523` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_11` | 配置に問題があります | `game/scripts/notebook_workspace.gd:523` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_12` | 経済・地域の保存データを読み取れません。 | `game/scripts/notebook_workspace.gd:533`<br>`game/scripts/notebook_workspace.gd:533`<br>`game/scripts/notebook_workspace.gd:757` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_13` | 経済と地域の日付が食い違っています。 | `game/scripts/notebook_workspace.gd:543`<br>`game/scripts/notebook_workspace.gd:543`<br>`game/scripts/notebook_workspace.gd:757` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_14` | 保存データの速度の値が正しくありません。 | `game/scripts/notebook_workspace.gd:545`<br>`game/scripts/notebook_workspace.gd:545`<br>`game/scripts/notebook_workspace.gd:757` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_15` | 保存データの経過時間の値が正しくありません。 | `game/scripts/notebook_workspace.gd:547`<br>`game/scripts/notebook_workspace.gd:547`<br>`game/scripts/notebook_workspace.gd:551`<br>`game/scripts/notebook_workspace.gd:551`<br>`game/scripts/notebook_workspace.gd:757` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.load_workspace.error_16` | 操作または保存データの内容を読み取れません。 | `game/scripts/notebook_workspace.gd:562`<br>`game/scripts/notebook_workspace.gd:562`<br>`game/scripts/notebook_workspace.gd:567`<br>`game/scripts/notebook_workspace.gd:567`<br>`game/scripts/notebook_workspace.gd:572`<br>`game/scripts/notebook_workspace.gd:572`<br>`game/scripts/notebook_workspace.gd:577`<br>`game/scripts/notebook_workspace.gd:577`<br>`game/scripts/notebook_workspace.gd:582`<br>`game/scripts/notebook_workspace.gd:582`<br>`game/scripts/notebook_workspace.gd:587`<br>`game/scripts/notebook_workspace.gd:587`<br>`game/scripts/notebook_workspace.gd:592`<br>`game/scripts/notebook_workspace.gd:592`<br>`game/scripts/notebook_workspace.gd:597`<br>`game/scripts/notebook_workspace.gd:597`<br>`game/scripts/notebook_workspace.gd:602`<br>`game/scripts/notebook_workspace.gd:602`<br>`game/scripts/notebook_workspace.gd:607`<br>`game/scripts/notebook_workspace.gd:607`<br>`game/scripts/notebook_workspace.gd:612`<br>`game/scripts/notebook_workspace.gd:612`<br>`game/scripts/notebook_workspace.gd:617`<br>`game/scripts/notebook_workspace.gd:617`<br>`game/scripts/notebook_workspace.gd:623`<br>`game/scripts/notebook_workspace.gd:623`<br>`game/scripts/notebook_workspace.gd:631`<br>`game/scripts/notebook_workspace.gd:631`<br>`game/scripts/notebook_workspace.gd:638`<br>`game/scripts/notebook_workspace.gd:638`<br>`game/scripts/notebook_workspace.gd:644`<br>`game/scripts/notebook_workspace.gd:644`<br>`game/scripts/notebook_workspace.gd:650`<br>`game/scripts/notebook_workspace.gd:650`<br>`game/scripts/notebook_workspace.gd:655`<br>`game/scripts/notebook_workspace.gd:655`<br>`game/scripts/notebook_workspace.gd:661`<br>`game/scripts/notebook_workspace.gd:661`<br>`game/scripts/notebook_workspace.gd:667`<br>`game/scripts/notebook_workspace.gd:667`<br>`game/scripts/notebook_workspace.gd:669`<br>`game/scripts/notebook_workspace.gd:669`<br>`game/scripts/notebook_workspace.gd:757` | エラー表示（`load_workspace`） | なし |
| `notebook_workspace.failure.text` | サンドボックスを開始できません。 | `game/scripts/notebook_workspace.gd:757` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_2` | 実験台を開けません。 | `game/scripts/notebook_workspace.gd:757` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_3` | 倉庫の保存データを読み取れません。 | `game/scripts/notebook_workspace.gd:757` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_4` | 経済の保存データを読み取れません。 | `game/scripts/notebook_workspace.gd:757` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.text_5` | 経済と物流の日付が食い違っています。 | `game/scripts/notebook_workspace.gd:757` | 表示文（`failure`） | なし |
| `notebook_workspace.failure.message` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/notebook_workspace.gd:755`<br>`game/scripts/notebook_workspace.gd:759` | 表示文（`failure`） | なし |
| `notebook_workspace.record_process.error` | 先に「計算」を押してから、「ノートに記録」を押してください。 | `game/scripts/notebook_workspace.gd:766`<br>`game/scripts/notebook_workspace.gd:766` | エラー表示（`record_process`） | なし |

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
| `orders.submit.wrong_region` | この発注は %s で納めます。品物を %s の倉庫へ送ってから納めてください。 | `game/scripts/sandbox_workspace.gd:478` | 表示文（`wrong_region_text`） | `%s`, `%s` ← `[RegionWorkspace.city_name(where), RegionWorkspace.region_name(where)]` |

## organic_panel

画面・部品：organic_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `organic_panel.title` | 有機の実験 | `game/scripts/dyeing_view.gd:1280`<br>`game/scripts/lab_bench.gd:296`<br>`game/scripts/organic_panel.gd:205`<br>`game/scripts/organic_panel.gd:1036`<br>`game/scripts/saved_text.gd:46`<br>`game/scripts/saved_text.gd:50` | 表示文（`_batch_heading`） | なし |
| `organic_panel.tab.tar` | タールの分留 | `game/scripts/organic_panel.gd:206` | 表示文（`_ready`） | なし |
| `organic_panel.tab.spirit` | アルコールの分留 | `game/scripts/organic_panel.gd:206` | 表示文（`_ready`） | なし |
| `organic_panel.tab.stages` | 塔の段数を測る | `game/scripts/organic_panel.gd:206` | 表示文（`_ready`） | なし |
| `organic_panel.name.retort_tar` | レトルトのタール（900 ℃ の乾留） | `game/scripts/organic_panel.gd:26`<br>`game/scripts/organic_panel.gd:182`<br>`game/scripts/research_notebook.gd:2137` | 表示文 | なし |
| `organic_panel.name.ethanol` | エタノール | `game/scripts/organic_panel.gd:27`<br>`game/scripts/research_notebook.gd:2137` | 表示文 | なし |
| `organic_panel.name.water` | 水 | `game/scripts/organic_panel.gd:28`<br>`game/scripts/research_notebook.gd:1984`<br>`game/scripts/research_notebook.gd:2138` | 表示文 | なし |
| `organic_panel.name.flask` | フラスコ | `game/scripts/organic_panel.gd:30`<br>`game/scripts/organic_panel.gd:595` | 表示文 | なし |
| `organic_panel.name.receiver` | 受け器 %d | `game/scripts/organic_panel.gd:181`<br>`game/scripts/research_notebook.gd:2145` | 表示文（`lot_name`） | `%d` ← `int(number)` |
| `organic_panel.name.holdup` | 蒸留器に残った分 | `game/scripts/organic_panel.gd:29`<br>`game/scripts/research_notebook.gd:2138` | 表示文 | なし |
| `organic_panel.name.sample` | 試料 | `game/scripts/organic_panel.gd:31`<br>`game/scripts/organic_panel.gd:596` | 表示文 | なし |
| `organic_panel.product.light_oil` | 軽油 | `game/scripts/organic_panel.gd:35` | 表示文 | なし |
| `organic_panel.product.middle_oil` | 中油 | `game/scripts/organic_panel.gd:36` | 表示文 | なし |
| `organic_panel.product.heavy_oil` | 重油（クレオソート油） | `game/scripts/organic_panel.gd:37` | 表示文 | なし |
| `organic_panel.product.anthracene_oil` | アントラセン油 | `game/scripts/organic_panel.gd:38` | 表示文 | なし |
| `organic_panel.product.pitch` | ピッチ | `game/scripts/organic_panel.gd:39` | 表示文 | なし |
| `organic_panel.product.joined_cut` | まとめて受けた留分 | `game/scripts/organic_panel.gd:40` | 表示文 | なし |
| `organic_panel.product.residue` | 蒸留の残り | `game/scripts/organic_panel.gd:179`<br>`game/scripts/research_notebook.gd:2143` | 表示文（`lot_name`） | なし |
| `organic_panel.product.residue_numbered` | 蒸留の残り %d | `game/scripts/organic_panel.gd:178`<br>`game/scripts/research_notebook.gd:2145` | 表示文（`lot_name`） | `%d` ← `int(number)` |
| `organic_panel.weigh` | 量る | `game/scripts/high_pressure_panel.gd:115`<br>`game/scripts/high_pressure_panel.gd:641`<br>`game/scripts/organic_panel.gd:76`<br>`game/scripts/organic_panel.gd:334`<br>`game/scripts/rayon_view.gd:82`<br>`game/scripts/rayon_view.gd:386`<br>`game/scripts/research_notebook.gd:1134`<br>`game/scripts/research_notebook.gd:1170`<br>`game/scripts/research_notebook.gd:1191`<br>`game/scripts/research_notebook.gd:1203`<br>`game/scripts/research_notebook.gd:1221`<br>`game/scripts/resin_view.gd:103`<br>`game/scripts/resin_view.gd:412`<br>`game/scripts/rubber_view.gd:65`<br>`game/scripts/rubber_view.gd:342`<br>`game/scripts/saved_text.gd:143`<br>`game/scripts/saved_text.gd:166`<br>`game/scripts/saved_text.gd:201`<br>`game/scripts/saved_text.gd:218`<br>`game/scripts/saved_text.gd:235` | 表示文 | なし |
| `organic_panel.distill` | 分留する | `game/scripts/organic_panel.gd:77`<br>`game/scripts/organic_panel.gd:78`<br>`game/scripts/organic_panel.gd:88`<br>`game/scripts/organic_panel.gd:89`<br>`game/scripts/organic_panel.gd:369`<br>`game/scripts/organic_panel.gd:380`<br>`game/scripts/research_notebook.gd:1135`<br>`game/scripts/saved_text.gd:139` | 表示文 | なし |
| `organic_panel.still` | 蒸留器 | `game/scripts/organic_panel.gd:313`<br>`game/scripts/research_notebook.gd:2139` | ラベル・本文（`_still_choice`） | なし |
| `organic_panel.still.retort` | レトルト | `game/scripts/organic_panel.gd:47`<br>`game/scripts/saved_text.gd:333` | 表示文 | なし |
| `organic_panel.still.column` | 分留塔 | `game/scripts/organic_panel.gd:47`<br>`game/scripts/saved_text.gd:333` | 表示文 | なし |
| `organic_panel.cut` | 区切り %d：%s ℃ | `game/scripts/organic_panel.gd:487`<br>`game/scripts/organic_panel.gd:496`<br>`game/scripts/organic_panel.gd:503`<br>`game/scripts/organic_panel.gd:695` | 選択肢（`_render_cuts`） | `%d`, `%s` ← `[index + 1, _celsius(float(value))]` |
| `organic_panel.add_cut` | 区切りを足す | `game/scripts/organic_panel.gd:427` | ボタン（`_cut_buttons`） | なし |
| `organic_panel.remove_cut` | 区切りを消す | `game/scripts/organic_panel.gd:428` | ボタン（`_cut_buttons`） | なし |
| `organic_panel.reflux` | 全還流して少し取る | `game/scripts/organic_panel.gd:79`<br>`game/scripts/organic_panel.gd:90`<br>`game/scripts/organic_panel.gd:395`<br>`game/scripts/research_notebook.gd:1136`<br>`game/scripts/saved_text.gd:141` | 表示文 | なし |
| `organic_panel.reflux_minutes` | 還流の時間 %d 分 | `game/scripts/organic_panel.gd:391`<br>`game/scripts/organic_panel.gd:698` | 表示文（`_build_operations`） | `%d` |
| `organic_panel.sample_grams` | 取る量 %s g | `game/scripts/organic_panel.gd:392`<br>`game/scripts/organic_panel.gd:699` | 表示文（`_build_operations`） | `%s` |
| `organic_panel.measure_strength` | 比重で濃さを測る | `game/scripts/organic_panel.gd:80`<br>`game/scripts/organic_panel.gd:440`<br>`game/scripts/research_notebook.gd:1137`<br>`game/scripts/saved_text.gd:142` | 表示文 | なし |
| `organic_panel.calculate_stages` | 段数を計算する | `game/scripts/organic_panel.gd:81`<br>`game/scripts/organic_panel.gd:396`<br>`game/scripts/research_notebook.gd:1138`<br>`game/scripts/saved_text.gd:140` | 表示文 | なし |
| `organic_panel.reading.cut` | 留分 %d（〜%s ℃） %s g | `game/scripts/organic_panel.gd:1060` | 表示文（`_render_run`） | `%d`, `%s`, `%s` ← `[index, _celsius(float(cut.upper_c)), mass]` |
| `organic_panel.reading.head` | 塔頂の温度 %s ℃ | `game/scripts/organic_panel.gd:1056`<br>`game/scripts/organic_panel.gd:1101` | 表示文（`_render_run`） | `%s` ← `Readings._temp_text(run.first_drop)` |
| `organic_panel.reading.gravity` | 比重 %s（%s ℃） | `game/scripts/organic_panel.gd:1117` | 表示文（`_render_entry`） | `%s`, `%s` ← `[Readings._measure_text(data.gravity, 1.0, 4), _celsius(float(data.get("temperature_c", 15.0)))]` |
| `organic_panel.reading.ethanol` | エタノール %s %%（質量） | `game/scripts/organic_panel.gd:1119` | 表示文（`_render_entry`） | `%s`, `%%` ← `Readings._measure_text(data.fraction` |
| `organic_panel.reading.stages` | 理論段 %s ± %s 段 | `game/scripts/organic_panel.gd:1107` | 表示文（`_render_entry`） | `%s`, `%s` ← `["%.2f" % float(data.value), UncertaintyText.number(float(data.standard_uncertainty), 2)]` |
| `organic_panel.reading.heat` | 加えた熱 %s kJ | `game/scripts/organic_panel.gd:1068`<br>`game/scripts/organic_panel.gd:1105` | 表示文（`_render_run`） | `%s` ← `("` |
| `organic_panel.obs.clear_liquid` | 澄んだ液 | `game/scripts/research_notebook.gd:2166` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.black_tar` | 黒いタール | `game/scripts/research_notebook.gd:2166` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.tar_oil` | タールの油 | `game/scripts/research_notebook.gd:2167` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.green_oil` | 緑がかった油 | `game/scripts/research_notebook.gd:2167` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.tar_residue` | 途中で止めた残り | `game/scripts/research_notebook.gd:2168` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.black_pitch` | 黒いピッチ | `game/scripts/research_notebook.gd:2168` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.floats` | 水に浮く | `game/scripts/research_notebook.gd:2159` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.sinks` | 水に沈む | `game/scripts/research_notebook.gd:2159` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.obs.crystals` | 冷やすと結晶が出る | `game/scripts/research_notebook.gd:2161` | 表示文（`organic_observation_text`） | なし |
| `organic_panel.refusal.short` | 材料が足りません。 | `game/scripts/organic_panel.gd:54` | 表示文 | なし |
| `organic_panel.refusal.no_tar` | この容器にはタールがありません。 | `game/scripts/organic_panel.gd:55` | 表示文 | なし |
| `organic_panel.refusal.tar_cut` | タールの区切りは、測ったことのある温度（170・230・270・360 ℃）から選んでください。 | `game/scripts/organic_panel.gd:56` | 表示文 | なし |
| `organic_panel.refusal.tar_composition` | このタールは、測ったことのある高温のタールと組成が違うため、分留を計算できません。 | `game/scripts/organic_panel.gd:57` | 表示文 | なし |
| `organic_panel.refusal.charge` | 仕込みの量が扱える範囲の外です。 | `game/scripts/organic_panel.gd:58` | 表示文 | なし |
| `organic_panel.refusal.cut_range` | 区切りの温度が扱える範囲の外です。 | `game/scripts/organic_panel.gd:59` | 表示文 | なし |
| `organic_panel.refusal.cut_order` | 区切りの温度は低い順に並べてください。 | `game/scripts/organic_panel.gd:60` | 表示文 | なし |
| `organic_panel.refusal.not_spirit` | この液はエタノールと水だけではないため、計算できません。 | `game/scripts/organic_panel.gd:61` | 表示文 | なし |
| `organic_panel.refusal.above_azeotrope` | エタノールが 96 % 以上の液は分留できません（共沸の点）。 | `game/scripts/organic_panel.gd:62` | 表示文 | なし |
| `organic_panel.refusal.sample` | 取る量が多すぎます（仕込みの 5 % まで）。 | `game/scripts/organic_panel.gd:63` | 表示文 | なし |
| `organic_panel.refusal.reflux_time` | 還流の時間は 10〜240 分にしてください。 | `game/scripts/organic_panel.gd:64` | 表示文 | なし |
| `organic_panel.refusal.no_alcohol` | この液にはエタノールがありません。 | `game/scripts/organic_panel.gd:65` | 表示文 | なし |
| `organic_panel.refusal.not_richer` | 塔頂の試料が缶の液より薄いため、段数を計算できません。 | `game/scripts/organic_panel.gd:66` | 表示文 | なし |
| `organic_panel.refusal.too_rich` | 塔頂の試料が共沸の点に近すぎて、段数を計算できません。 | `game/scripts/organic_panel.gd:67` | 表示文 | なし |
| `organic_panel.refusal.strength_edge` | 比重の読みが表の端にあり、濃さを決められません。 | `game/scripts/organic_panel.gd:68` | 表示文 | なし |
| `organic_panel.refusal.nothing_to_see` | この容器には見るものがありません。 | `game/scripts/organic_panel.gd:70` | 表示文 | なし |
| `organic_panel.refusal.occupied` | この器具は使用中です。 | `game/scripts/organic_panel.gd:71` | 表示文 | なし |
| `organic_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/organic_panel.gd:72` | 表示文 | なし |
| `organic_panel.note.aggregate` | タールの分留は、測ったことのあるタールの留分の量からの集約です（多くの成分の平衡は計算していません）。 | `game/scripts/organic_panel.gd:49` | 表示文 | なし |
| `organic_panel.note.measured_cuts` | タールの区切りは、測ったことのある温度だけ選べます。 | `game/scripts/organic_panel.gd:49` | 表示文 | なし |
| `organic_panel.note.tar_heat` | タールの比熱と蒸発熱は暫定の値です。 | `game/scripts/organic_panel.gd:49` | 表示文 | なし |
| `organic_panel.note.vle` | エタノールと水の平衡は、Rayleigh（1902）の測定の間をつないで計算しています。 | `game/scripts/organic_panel.gd:50`<br>`game/scripts/organic_panel.gd:51` | 表示文 | なし |
| `organic_panel.note.column_stages` | 分留塔の段数は暫定の値です。 | `game/scripts/organic_panel.gd:50`<br>`game/scripts/organic_panel.gd:51` | 表示文 | なし |
| `organic_panel.predict_stages` | 予測する理論段 %s 段 | `game/scripts/organic_panel.gd:864` | 表示文（`_study_spec`） | `%s` ← `("` |
| `organic_panel.name.flask_numbered` | フラスコ %d | `game/scripts/organic_panel.gd:44`<br>`game/scripts/research_notebook.gd:2144` | 表示文 | `%d` |
| `organic_panel.name.sample_numbered` | 試料 %d | `game/scripts/organic_panel.gd:45`<br>`game/scripts/research_notebook.gd:2144` | 表示文 | `%d` |
| `organic_panel.strength_target` | 測る液 | `game/scripts/organic_panel.gd:435` | ラベル・本文（`_strength_row`） | なし |
| `organic_panel.refusal.stage_readings` | 段数を計算するには、缶の液と塔頂の試料の比重を先に測ってください。 | `game/scripts/organic_panel.gd:69` | 表示文 | なし |

## pet

画面・部品：pet

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `pet.bed.oil_shale` | 油母頁岩 | `game/scripts/location_study.gd:2065`<br>`game/scripts/petroleum_panel.gd:21`<br>`game/scripts/works_panel.gd:154` | 表示文（`_material_name`） | なし |
| `pet.bed.cannel_coal` | 燭炭 | `game/scripts/petroleum_panel.gd:21`<br>`game/scripts/works_panel.gd:154` | 表示文 | なし |
| `pet.status.exhausted` | 掘り尽くしました | `game/scripts/petroleum_panel.gd:24` | 表示文 | なし |
| `pet.hole.drilling` | 掘っています | `game/scripts/petroleum_panel.gd:25`<br>`game/scripts/petroleum_panel.gd:332` | 表示文 | なし |
| `pet.hole.analysing` | 中身を分析しています | `game/scripts/petroleum_panel.gd:25` | 表示文 | なし |
| `pet.hole.abandoned` | やめた穴 | `game/scripts/petroleum_panel.gd:26` | 表示文 | なし |
| `pet.result.dry` | 何も出ませんでした。 | `game/scripts/petroleum_panel.gd:27`<br>`game/scripts/petroleum_panel.gd:340` | 表示文 | なし |
| `pet.result.water` | 水が出ました。 | `game/scripts/petroleum_panel.gd:27` | 表示文 | なし |
| `pet.result.gas` | ガスが出ました。 | `game/scripts/petroleum_panel.gd:27` | 表示文 | なし |
| `pet.result.oil` | 油が出ました。 | `game/scripts/petroleum_panel.gd:28` | 表示文 | なし |
| `pet.error.not_on_land` | ここは陸ではありません。 | `game/scripts/petroleum_panel.gd:29` | エラー表示 | なし |
| `pet.error.invalid_depth` | 掘る深さが範囲の外です。 | `game/scripts/petroleum_panel.gd:29` | エラー表示 | なし |
| `pet.error.not_discovered` | この鉱床はまだ見つかっていません。 | `game/scripts/petroleum_panel.gd:30` | エラー表示 | なし |
| `pet.error.results_pending` | 結果が届くまでお待ちください。 | `game/scripts/petroleum_panel.gd:30` | エラー表示 | なし |
| `pet.error.no_oil` | この穴からは油が出ていません。 | `game/scripts/petroleum_panel.gd:31` | エラー表示 | なし |
| `pet.error.already_working` | ここにはもう建っています。 | `game/scripts/petroleum_panel.gd:31` | エラー表示 | なし |
| `pet.error.factory_site` | この地域では、工場用地がないと建てられません。 | `game/scripts/petroleum_panel.gd:33` | エラー表示 | なし |
| `pet.panel.heading` | 油 | `game/scripts/petroleum_panel.gd:58` | ラベル・本文（`_init`） | なし |
| `pet.panel.signs` | この地域には油の兆しがあります。 | `game/scripts/petroleum_panel.gd:61` | ラベル・本文（`_init`） | なし |
| `pet.drill.heading` | 試掘 | `game/scripts/petroleum_panel.gd:69` | ラベル・本文（`_init`） | なし |
| `pet.drill.depth` | 掘る深さ（m） | `game/scripts/petroleum_panel.gd:72` | ラベル・本文（`_init`） | なし |
| `pet.drill.start` | 試掘を始める | `game/scripts/petroleum_panel.gd:80` | ボタン（`_init`） | なし |
| `pet.observe.button` | 地表を観察する（%d 日） | `game/scripts/petroleum_panel.gd:140` | ラベル・本文（`refresh`） | `%d` ← `int(data.get("analysis_days"` |
| `pet.map.button` | 地質を調べる（%s 銀、%d 日） | `game/scripts/petroleum_panel.gd:142` | ラベル・本文（`refresh`） | `%s`, `%d` ← `[Bar.grouped(str(int(mapping.get("silver", 0)))), 		int(mapping.get("days", 0)) + int(data.get("analysis_days", 2))]` |
| `pet.note.header` | 東 %s km・南 %s km の観察（第 %d 日） | `game/scripts/petroleum_panel.gd:200` | 表示文（`_render_results`） | `%s`, `%s`, `%d` ← `[_km(p.x), _km(p.y), int(note.day)]` |
| `pet.note.pending` | 結果は第 %d 日に届きます。 | `game/scripts/petroleum_panel.gd:203`<br>`game/scripts/petroleum_panel.gd:334` | 表示文（`_render_results`） | `%d` ← `int(note.due_day)` |
| `pet.note.nothing` | 油の兆しは見つかりませんでした。 | `game/scripts/petroleum_panel.gd:205` | 表示文（`_render_results`） | なし |
| `pet.map.header` | 東 %s km・南 %s km のまわりの地質図（第 %d 日） | `game/scripts/petroleum_panel.gd:214` | 表示文（`_render_results`） | `%s`, `%s`, `%d` ← `[_km(p.x), _km(p.y), int(sheet.day)]` |
| `pet.map.pending` | 地質図は第 %d 日に届きます。 | `game/scripts/petroleum_panel.gd:217` | 表示文（`_render_results`） | `%d` ← `int(sheet.due_day)` |
| `pet.map.no_anticline` | 背斜は見つかりませんでした。 | `game/scripts/petroleum_panel.gd:221` | 表示文（`_render_results`） | なし |
| `pet.map.anticline` | 背斜：東 %s km・南 %s km、半径 約 %d m、頂の深さ %d〜%d m（推定） | `game/scripts/petroleum_panel.gd:224` | 表示文（`_render_results`） | `%s`, `%s`, `%d`, `%d`, `%d` ← `[_km(q.x), _km(q.y), int(fold.radius_m), 				roundi(float(fold.depth_min_m)), roundi(float(fold.depth_max_m))]` |
| `pet.map.outcrop` | %s の露頭：東 %s km・南 %s km | `game/scripts/petroleum_panel.gd:228` | 表示文（`_render_results`） | `%s`, `%s`, `%s` ← `[tr(BED_KEYS.get(str(outcrop.bed), "")), _km(q.x), _km(q.y)]` |
| `pet.note.outcrop` | %s の露頭：乾留の油 %s ± %s L/t、硫安 %s ± %s kg/t、残りかす %s ± %s %% | `game/scripts/petroleum_panel.gd:236` | 表示文（`finding_text`） | `%s`, `%s`, `%s`, `%s`, `%s`, `%s`, `%s`, `%%` ← `(` |
| `pet.note.oil_seep` | 油の湧き出し：比重 %s ± %s、硫黄 %s ± %s %% | `game/scripts/petroleum_panel.gd:239` | 表示文（`finding_text`） | `%s`, `%s`, `%s`, `%s`, `%%` ← `(_gravity(finding.density_kg_per_m3)` |
| `pet.note.bitumen` | 油のしみた岩：油分 %s ± %s %% | `game/scripts/petroleum_panel.gd:241` | 表示文（`finding_text`） | `%s`, `%s`, `%%` ← `_reading(finding.bitumen_percent` |
| `pet.note.gas_seep` | 燃えるガスが湧き出している。 | `game/scripts/petroleum_panel.gd:243` | 表示文（`finding_text`） | なし |
| `pet.result.observing` | 地表の観察を命じました（%d 日後に届きます）。 | `game/scripts/petroleum_panel.gd:248` | 表示文（`observe`） | `%d` |
| `pet.result.mapping` | 地質の調査を命じました（%d 日後に届きます）。 | `game/scripts/petroleum_panel.gd:252` | 表示文（`draw_map`） | `%d` |
| `pet.drill.quote` | 据え付け %s 銀、掘り賃 合計 %s 銀、約 %d 日、%d 人（1 日 %s 銀） | `game/scripts/petroleum_panel.gd:289` | ラベル・本文（`_render_drill_quote`） | `%s`, `%s`, `%d`, `%d`, `%s` ← `[Bar.grouped(str(int(quote.setup_silver))), 			Bar.grouped(str(int(quote.metres_silver))), int(quote.days), int(quote.crew), 			Bar.grouped(str(int(quote.wages_per_day) + int(quote.fuel_per_day)))]` |
| `pet.hole.line` | 穴 %d：東 %s km・南 %s km、%d / %d m | `game/scripts/petroleum_panel.gd:328` | 表示文（`_render_holes`） | `%d`, `%s`, `%s`, `%d`, `%d` ← `[id, _km(p.x), _km(p.y), roundi(float(hole.drilled_m)), 			roundi(float(hole.target_depth_m))]` |
| `pet.drill.cancel` | 試掘をやめる | `game/scripts/petroleum_panel.gd:338` | 表示文（`_render_holes`） | なし |
| `pet.hole.flow_test` | 流量の試験：%s ± %s kg/日 | `game/scripts/petroleum_panel.gd:343` | 表示文（`_render_holes`） | `%s`, `%s` ← `[_whole(float(flow.value)), _whole(float(flow.uncertainty))]` |
| `pet.hole.crude` | 原油：比重 %s ± %s、硫黄 %s ± %s %% | `game/scripts/petroleum_panel.gd:346` | 表示文（`_render_holes`） | `%s`, `%s`, `%s`, `%s`, `%%` ← `(_gravity(crude.density_kg_per_m3)` |
| `pet.hole.wax` | 冷やすと蝋が出る。 | `game/scripts/petroleum_panel.gd:348` | 表示文（`_render_holes`） | なし |
| `pet.well.quote` | 油井の建設 %s 銀、%d 人（1 日 %s 銀） | `game/scripts/petroleum_panel.gd:354` | 表示文（`_render_holes`） | `%s`, `%d`, `%s` ← `[Bar.grouped(str(int(quote.construction_silver))), 					int(quote.crew), Bar.grouped(str(int(quote.daily_silver)))]` |
| `pet.well.build` | 油井を建てる | `game/scripts/petroleum_panel.gd:356` | 表示文（`_render_holes`） | なし |
| `pet.tank.left` | 撤去した井戸のタンク：東 %s km・南 %s km、%s t | `game/scripts/petroleum_panel.gd:365` | 表示文（`_render_holes`） | `%s`, `%s`, `%s` ← `[_km(p.x), _km(p.y), "%.1f" % float(tank.t)]` |
| `pet.well.output` | 前の日：油 %s kg、水 %s kg（この井戸の累計 %s t） | `game/scripts/petroleum_panel.gd:380` | 表示文（`_render_well`） | `%s`, `%s`, `%s` ← `[_whole(float(well.last_oil_kg)), _whole(float(well.last_water_kg)), 		"%.1f" % float(well.produced_oil_t)]` |
| `pet.well.tank` | タンクの油 %s t | `game/scripts/petroleum_panel.gd:384` | 表示文（`_render_well`） | `%s` ← `("` |
| `pet.pit.heading` | 見つけた鉱床 | `game/scripts/petroleum_panel.gd:398` | 表示文（`_render_beds`） | なし |
| `pet.pit.bed` | %s：東 %s km・南 %s km | `game/scripts/petroleum_panel.gd:402` | 表示文（`_render_beds`） | `%s`, `%s`, `%s` ← `[tr(BED_KEYS.get(str(bed.bed), "")), _km(p.x), _km(p.y)]` |
| `pet.pit.build` | 採掘場を建てる | `game/scripts/petroleum_panel.gd:415` | 表示文（`_render_beds`） | なし |
| `pet.pit.quote` | 採掘場の建設 %s 銀、%d 人（1 日 %s 銀） | `game/scripts/petroleum_panel.gd:423` | ラベル・本文（`_render_beds`） | `%s`, `%d`, `%s` ← `[Bar.grouped(str(int(quote.construction_silver))), 					int(quote.crew), Bar.grouped(str(int(quote.daily_silver)))]` |
| `pet.pit.output` | 掘った累計 %s t、置き場 %s t | `game/scripts/petroleum_panel.gd:439` | 表示文（`_render_beds`） | `%s`, `%s` ← `["%.1f" % float(pit.mined_t), "%.1f" % pile]` |
| `pet.confirm.remove` | 撤去します。タンクの油と置き場の岩は残り、建設費は戻りません。よろしいですか？ | `game/scripts/petroleum_panel.gd:482` | 確認ダイアログの本文（`_confirm_remove`） | なし |
| `pet.report.signs` | 油の兆しが見られる。 | `game/scripts/planet.gd:422` | 表示文（`report_sentence`） | なし |
| `pet.panel.note` | 地下の様子は、調査と試掘で分かったことだけを出しています。背斜の深さは推定です。 | `game/scripts/petroleum_panel.gd:91` | ラベル・本文（`_init`） | なし |
| `pet.map.legend` | ∩ 背斜（推定）　≡ 露頭　⊙ 試掘の穴　⊕ 油井　▣ 採掘場（頁岩・燭炭） | `game/scripts/region_map.gd:161` | 表示文（`legend_text`） | なし |

## petroleum_lab

画面・部品：petroleum_lab

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `petroleum_lab.title` | 石油の実験 | `game/scripts/lab_bench.gd:299`<br>`game/scripts/petroleum_lab_panel.gd:343`<br>`game/scripts/petroleum_lab_panel.gd:1310`<br>`game/scripts/saved_text.gd:67` | 表示文（`_build_header`） | なし |
| `petroleum_lab.send` | 実験台へ送る | `game/scripts/petroleum_lab_panel.gd:1383`<br>`game/scripts/petroleum_panel.gd:461`<br>`game/scripts/regional_inventory.gd:218`<br>`game/scripts/regional_inventory.gd:398` | ダイアログの題（`open_amount_dialog`） | なし |
| `petroleum_lab.sent` | %s %s g を実験台へ送りました。 | `game/scripts/dyeing_view.gd:935`<br>`game/scripts/petroleum_lab_panel.gd:1356` | 表示文（`paste_sent_text`） | `%s`, `%s` ← `[str(TranslationServer.translate("dyeing_panel.name.alizarin_paste")), Bar.grouped(str(int(reply.get("grams", 0))))]` |
| `petroleum_lab.tab.distill` | 蒸留 | `game/scripts/petroleum_lab_panel.gd:22` | 表示文 | なし |
| `petroleum_lab.tab.wash` | 洗浄と蝋 | `game/scripts/petroleum_lab_panel.gd:22` | 表示文 | なし |
| `petroleum_lab.tab.retort` | 乾留 | `game/scripts/petroleum_lab_panel.gd:23` | 表示文 | なし |
| `petroleum_lab.tab.tests` | 試験 | `game/scripts/petroleum_lab_panel.gd:23` | 表示文 | なし |
| `petroleum_lab.name.crude_paraffinic` | 原油 A | `game/scripts/petroleum_lab_panel.gd:43` | 表示文 | なし |
| `petroleum_lab.name.crude_naphthenic` | 原油 B | `game/scripts/petroleum_lab_panel.gd:44` | 表示文 | なし |
| `petroleum_lab.name.crude_sour` | 原油 C | `game/scripts/petroleum_lab_panel.gd:45` | 表示文 | なし |
| `petroleum_lab.name.rock_shale` | 油母頁岩 | `game/scripts/petroleum_lab_panel.gd:46`<br>`game/scripts/petroleum_lab_panel.gd:83` | 表示文 | なし |
| `petroleum_lab.name.rock_cannel` | 燭炭 | `game/scripts/petroleum_lab_panel.gd:47`<br>`game/scripts/petroleum_lab_panel.gd:84` | 表示文 | なし |
| `petroleum_lab.name.acid` | 硫酸 | `game/scripts/petroleum_lab_panel.gd:48`<br>`game/scripts/petroleum_lab_panel.gd:82` | 表示文 | なし |
| `petroleum_lab.name.soda` | 苛性ソーダ液 | `game/scripts/petroleum_lab_panel.gd:49` | 表示文 | なし |
| `petroleum_lab.name.water` | 水 | `game/scripts/petroleum_lab_panel.gd:50`<br>`game/scripts/petroleum_lab_panel.gd:85` | 表示文 | なし |
| `petroleum_lab.name.flask` | フラスコ %d | `game/scripts/petroleum_lab_panel.gd:54` | 表示文 | `%d` |
| `petroleum_lab.name.field` | 受け取った品 %d | `game/scripts/petroleum_lab_panel.gd:54` | 表示文 | `%d` |
| `petroleum_lab.name.cut` | 受け器 %d | `game/scripts/petroleum_lab_panel.gd:55` | 表示文 | `%d` |
| `petroleum_lab.name.residue` | 釜の残り %d | `game/scripts/petroleum_lab_panel.gd:55` | 表示文 | `%d` |
| `petroleum_lab.name.oil` | 油 %d | `game/scripts/petroleum_lab_panel.gd:56` | 表示文 | `%d` |
| `petroleum_lab.name.liquor` | アンモニア水 %d | `game/scripts/petroleum_lab_panel.gd:56` | 表示文 | `%d` |
| `petroleum_lab.name.spent` | 使った液 %d | `game/scripts/petroleum_lab_panel.gd:57` | 表示文 | `%d` |
| `petroleum_lab.name.sludge` | 酸の泥 %d | `game/scripts/petroleum_lab_panel.gd:57` | 表示文 | `%d` |
| `petroleum_lab.name.waste` | 乾留の残り %d | `game/scripts/petroleum_lab_panel.gd:58` | 表示文 | `%d` |
| `petroleum_lab.name.scale` | 蝋 %d | `game/scripts/petroleum_lab_panel.gd:58` | 表示文 | `%d` |
| `petroleum_lab.name.pressed` | 搾った油 %d | `game/scripts/petroleum_lab_panel.gd:59` | 表示文 | `%d` |
| `petroleum_lab.material.petroleum_naphtha` | ナフサ | `game/scripts/petroleum_lab_panel.gd:63` | 表示文 | なし |
| `petroleum_lab.material.petroleum_burning_oil` | 灯油 | `game/scripts/petroleum_lab_panel.gd:64` | 表示文 | なし |
| `petroleum_lab.material.petroleum_middle_oil` | 中間油 | `game/scripts/petroleum_lab_panel.gd:65` | 表示文 | なし |
| `petroleum_lab.material.petroleum_heavy_distillate` | 蝋を含む重油 | `game/scripts/petroleum_lab_panel.gd:66` | 表示文 | なし |
| `petroleum_lab.material.petroleum_fuel_residue` | 燃料の残油 | `game/scripts/petroleum_lab_panel.gd:67` | 表示文 | なし |
| `petroleum_lab.material.petroleum_still_coke` | 釜のコークス | `game/scripts/petroleum_lab_panel.gd:68` | 表示文 | なし |
| `petroleum_lab.material.petroleum_still_residue` | 釜の残り | `game/scripts/petroleum_lab_panel.gd:69` | 表示文 | なし |
| `petroleum_lab.material.petroleum_mixed_distillate` | まとめて受けた留分 | `game/scripts/petroleum_lab_panel.gd:70` | 表示文 | なし |
| `petroleum_lab.material.petroleum_still_loss` | 蒸留のガスと損失 | `game/scripts/petroleum_lab_panel.gd:71` | 表示文 | なし |
| `petroleum_lab.material.petroleum_acid_sludge` | 酸の泥 | `game/scripts/petroleum_lab_panel.gd:72` | 表示文 | なし |
| `petroleum_lab.material.petroleum_spent_soda` | 使ったソーダ液 | `game/scripts/petroleum_lab_panel.gd:73` | 表示文 | なし |
| `petroleum_lab.material.petroleum_wash_soda` | 洗浄用の苛性ソーダ液 | `game/scripts/petroleum_lab_panel.gd:74` | 表示文 | なし |
| `petroleum_lab.material.paraffin_scale` | 粗いパラフィン蝋 | `game/scripts/petroleum_lab_panel.gd:75` | 表示文 | なし |
| `petroleum_lab.material.pressed_heavy_oil` | 蝋を搾った重油 | `game/scripts/petroleum_lab_panel.gd:76` | 表示文 | なし |
| `petroleum_lab.material.crude_retort_oil` | 乾留の粗油 | `game/scripts/petroleum_lab_panel.gd:77` | 表示文 | なし |
| `petroleum_lab.material.shale_retort_gas` | 乾留のガス | `game/scripts/petroleum_lab_panel.gd:78` | 表示文 | なし |
| `petroleum_lab.material.spent_shale` | 乾留の残りの岩 | `game/scripts/petroleum_lab_panel.gd:79` | 表示文 | なし |
| `petroleum_lab.material.crude_oil` | 原油 | `game/scripts/location_study.gd:2065`<br>`game/scripts/petroleum_lab_panel.gd:80`<br>`game/scripts/petroleum_lab_panel.gd:263` | 表示文（`_material_name`） | なし |
| `petroleum_lab.material.retort_liquor` | アンモニア水 | `game/scripts/petroleum_lab_panel.gd:81` | 表示文 | なし |
| `petroleum_lab.op.receive` | 受け取る | `game/scripts/dyeing_view.gd:66`<br>`game/scripts/petroleum_lab_panel.gd:90`<br>`game/scripts/research_notebook.gd:1150`<br>`game/scripts/research_notebook.gd:1248` | 表示文 | なし |
| `petroleum_lab.op.pour` | 注ぐ | `game/scripts/petroleum_lab_panel.gd:90`<br>`game/scripts/petroleum_lab_panel.gd:443`<br>`game/scripts/petroleum_lab_panel.gd:450`<br>`game/scripts/research_notebook.gd:1249` | 表示文 | なし |
| `petroleum_lab.op.weigh` | 量る | `game/scripts/petroleum_lab_panel.gd:91`<br>`game/scripts/petroleum_lab_panel.gd:441`<br>`game/scripts/research_notebook.gd:1250` | 表示文 | なし |
| `petroleum_lab.op.retort` | 乾留する | `game/scripts/petroleum_lab_panel.gd:91`<br>`game/scripts/research_notebook.gd:1251` | 表示文 | なし |
| `petroleum_lab.op.distill` | 蒸留する | `game/scripts/petroleum_lab_panel.gd:92`<br>`game/scripts/research_notebook.gd:1252` | 表示文 | なし |
| `petroleum_lab.op.wash_acid` | 硫酸で洗う | `game/scripts/petroleum_lab_panel.gd:92`<br>`game/scripts/research_notebook.gd:1253` | 表示文 | なし |
| `petroleum_lab.op.wash_soda` | 苛性ソーダで洗う | `game/scripts/petroleum_lab_panel.gd:93`<br>`game/scripts/research_notebook.gd:1254` | 表示文 | なし |
| `petroleum_lab.op.press` | 冷やして蝋を搾る | `game/scripts/petroleum_lab_panel.gd:93`<br>`game/scripts/research_notebook.gd:1255` | 表示文 | なし |
| `petroleum_lab.op.fire_test` | 燃焼点を測る | `game/scripts/petroleum_lab_panel.gd:94`<br>`game/scripts/research_notebook.gd:1256` | 表示文 | なし |
| `petroleum_lab.op.gravity` | 比重を測る | `game/scripts/petroleum_lab_panel.gd:94`<br>`game/scripts/research_notebook.gd:1257` | 表示文 | なし |
| `petroleum_lab.op.observe` | 観察する | `game/scripts/petroleum_lab_panel.gd:95`<br>`game/scripts/petroleum_lab_panel.gd:440`<br>`game/scripts/research_notebook.gd:1258` | 表示文 | なし |
| `petroleum_lab.work.petroleum_retort` | 乾留 | `game/scripts/saved_text.gd:238` | 表示文 | なし |
| `petroleum_lab.work.petroleum_distill` | 蒸留 | `game/scripts/saved_text.gd:239` | 表示文 | なし |
| `petroleum_lab.work.petroleum_press` | 蝋の圧搾 | `game/scripts/saved_text.gd:240` | 表示文 | なし |
| `petroleum_lab.work.petroleum_wash` | 洗浄 | `game/scripts/saved_text.gd:241` | 表示文 | なし |
| `petroleum_lab.work.petroleum_fire_test` | 燃焼点の試験 | `game/scripts/saved_text.gd:242` | 表示文 | なし |
| `petroleum_lab.work.petroleum_gravity` | 比重の測定 | `game/scripts/saved_text.gd:243` | 表示文 | なし |
| `petroleum_lab.work.petroleum_pour` | 注ぐ | `game/scripts/saved_text.gd:244` | 表示文 | なし |
| `petroleum_lab.work.petroleum_weigh` | 量る | `game/scripts/saved_text.gd:245` | 表示文 | なし |
| `petroleum_lab.work.petroleum_observe` | 観察 | `game/scripts/saved_text.gd:246` | 表示文 | なし |
| `petroleum_lab.work.petroleum_receive` | 受け取り | `game/scripts/saved_text.gd:247`<br>`game/scripts/saved_text.gd:249` | 表示文 | なし |
| `petroleum_lab.input.charge` | 仕込み %s g | `game/scripts/petroleum_lab_panel.gd:530`<br>`game/scripts/petroleum_lab_panel.gd:932` | 表示文（`_build_distill`） | `%s` |
| `petroleum_lab.input.cut` | 区切り %d：%s | `game/scripts/petroleum_lab_panel.gd:629`<br>`game/scripts/petroleum_lab_panel.gd:935`<br>`game/scripts/petroleum_lab_panel.gd:1292`<br>`game/scripts/works_panel.gd:798` | 選択肢（`_cut_row`） | `%d`, `%s` ← `[number, tr(CUTS[code]` |
| `petroleum_lab.input.method` | 蒸留のしかた | `game/scripts/petroleum_lab_panel.gd:523` | ラベル・本文（`_build_distill`） | なし |
| `petroleum_lab.method.straight` | ふつうに蒸留する | `game/scripts/petroleum_lab_panel.gd:106` | 表示文 | なし |
| `petroleum_lab.method.slow` | ゆっくり蒸留する（分解） | `game/scripts/petroleum_lab_panel.gd:106` | 表示文 | なし |
| `petroleum_lab.note.slow_cuts` | ゆっくり蒸留するときの区切りは、記録の行（ナフサ・灯油・重油）に決まっています。 | `game/scripts/petroleum_lab_panel.gd:543` | 表示文（`_build_distill`） | なし |
| `petroleum_lab.cut.naphtha` | ナフサ | `game/scripts/petroleum_lab_panel.gd:102`<br>`game/scripts/works_panel.gd:145` | 表示文 | なし |
| `petroleum_lab.cut.kerosene` | 灯油 | `game/scripts/petroleum_lab_panel.gd:102`<br>`game/scripts/works_panel.gd:145` | 表示文 | なし |
| `petroleum_lab.cut.middle` | 中間油 | `game/scripts/petroleum_lab_panel.gd:103`<br>`game/scripts/works_panel.gd:145` | 表示文 | なし |
| `petroleum_lab.cut.heavy` | 重油 | `game/scripts/petroleum_lab_panel.gd:103`<br>`game/scripts/works_panel.gd:145` | 表示文 | なし |
| `petroleum_lab.button.add_cut` | 区切りを足す | `game/scripts/petroleum_lab_panel.gd:537`<br>`game/scripts/works_panel.gd:710` | ボタン（`_build_distill`） | なし |
| `petroleum_lab.button.remove_cut` | 区切りを消す | `game/scripts/petroleum_lab_panel.gd:539`<br>`game/scripts/works_panel.gd:712` | ボタン（`_build_distill`） | なし |
| `petroleum_lab.input.rock` | 岩 %s g | `game/scripts/petroleum_lab_panel.gd:583`<br>`game/scripts/petroleum_lab_panel.gd:938` | 表示文（`_build_retort`） | `%s` |
| `petroleum_lab.input.steam_water` | 水蒸気に使う水 %s g | `game/scripts/petroleum_lab_panel.gd:589` | ラベル・本文（`_build_retort`） | `%s` ← `Metallurgy._number_text(snappedf(float(ratio)` |
| `petroleum_lab.input.acid` | 硫酸 | `game/scripts/petroleum_lab_panel.gd:557` | ラベル・本文（`_build_wash`） | なし |
| `petroleum_lab.input.acid_dose` | 油 1 L あたりの H₂SO₄ %s g | `game/scripts/petroleum_lab_panel.gd:561`<br>`game/scripts/petroleum_lab_panel.gd:941` | 表示文（`_build_wash`） | `%s` |
| `petroleum_lab.input.soda_dose` | 油 1 L あたりの NaOH %s g | `game/scripts/petroleum_lab_panel.gd:568`<br>`game/scripts/petroleum_lab_panel.gd:943` | 表示文（`_build_wash`） | `%s` |
| `petroleum_lab.line.press` | −3.3 ℃（26 °F）で 7 日冷やして搾ります。 | `game/scripts/petroleum_lab_panel.gd:572` | 表示文（`_build_wash`） | なし |
| `petroleum_lab.line.fire_sample` | 試料 20 g（試験で燃えてなくなります） | `game/scripts/petroleum_lab_panel.gd:598` | 表示文（`_build_tests`） | なし |
| `petroleum_lab.look.crude_dark` | 黒っぽい粘い油 | `game/scripts/petroleum_lab_panel.gd:109` | 表示文 | なし |
| `petroleum_lab.look.wax_on_cooling` | 冷やすと蝋が出る | `game/scripts/petroleum_lab_panel.gd:109` | 表示文 | なし |
| `petroleum_lab.look.retort_oil_green` | 緑がかった黒い油 | `game/scripts/petroleum_lab_panel.gd:110` | 表示文 | なし |
| `petroleum_lab.look.light_clear_liquid` | 軽く澄んだ液 | `game/scripts/petroleum_lab_panel.gd:110` | 表示文 | なし |
| `petroleum_lab.look.burning_oil_discoloured` | 黄色く濁った油 | `game/scripts/petroleum_lab_panel.gd:111` | 表示文 | なし |
| `petroleum_lab.look.burning_oil_sour` | 酸が残った油 | `game/scripts/petroleum_lab_panel.gd:111` | 表示文 | なし |
| `petroleum_lab.look.burning_oil_clear_pale` | 淡い色の澄んだ油 | `game/scripts/petroleum_lab_panel.gd:112` | 表示文 | なし |
| `petroleum_lab.look.heavy_oil` | 重く粘い油 | `game/scripts/petroleum_lab_panel.gd:112` | 表示文 | なし |
| `petroleum_lab.look.mixed_distillate` | 色の混じった留分 | `game/scripts/petroleum_lab_panel.gd:113` | 表示文 | なし |
| `petroleum_lab.look.black_residue` | 黒い残り | `game/scripts/petroleum_lab_panel.gd:113` | 表示文 | なし |
| `petroleum_lab.look.still_coke` | 釜にこびりついたコークス | `game/scripts/petroleum_lab_panel.gd:114` | 表示文 | なし |
| `petroleum_lab.look.wax_scale` | 白っぽい蝋の板 | `game/scripts/petroleum_lab_panel.gd:114` | 表示文 | なし |
| `petroleum_lab.look.pressed_oil` | 蝋を搾った油 | `game/scripts/petroleum_lab_panel.gd:115` | 表示文 | なし |
| `petroleum_lab.look.acid` | 無色で重い、油のような液 | `game/scripts/petroleum_lab_panel.gd:115` | 表示文 | なし |
| `petroleum_lab.look.soda` | 無色の液 | `game/scripts/petroleum_lab_panel.gd:116` | 表示文 | なし |
| `petroleum_lab.look.water` | 澄んだ液 | `game/scripts/petroleum_lab_panel.gd:116` | 表示文 | なし |
| `petroleum_lab.look.ammonia_liquor` | アンモニアのにおいのする液 | `game/scripts/petroleum_lab_panel.gd:117` | 表示文 | なし |
| `petroleum_lab.look.spent_soda` | 濁った液 | `game/scripts/petroleum_lab_panel.gd:117` | 表示文 | なし |
| `petroleum_lab.look.acid_tar` | 黒いねばねばした泥 | `game/scripts/petroleum_lab_panel.gd:118` | 表示文 | なし |
| `petroleum_lab.look.oil_shale` | 黒褐色の層になった岩 | `game/scripts/petroleum_lab_panel.gd:118` | 表示文 | なし |
| `petroleum_lab.look.cannel_coal` | 黒く鈍く光る石炭 | `game/scripts/petroleum_lab_panel.gd:119` | 表示文 | なし |
| `petroleum_lab.look.spent_shale` | 灰色の焼けた岩 | `game/scripts/petroleum_lab_panel.gd:119` | 表示文 | なし |
| `petroleum_lab.reading.balance` | 天秤 %s g | `game/scripts/petroleum_lab_panel.gd:316` | 表示文（`reading_line`） | `%s` |
| `petroleum_lab.reading.gravity` | 比重 %s | `game/scripts/petroleum_lab_panel.gd:318` | 表示文（`reading_line`） | `%s` |
| `petroleum_lab.reading.fire` | 燃焼点 %s ℃ | `game/scripts/petroleum_lab_panel.gd:320` | 表示文（`reading_line`） | `%s` |
| `petroleum_lab.reading.temperature` | 温度 %s ℃ | `game/scripts/petroleum_lab_panel.gd:323` | 表示文（`reading_line`） | `%s` |
| `petroleum_lab.reading.heat` | 加えた熱 %s kJ | `game/scripts/petroleum_lab_panel.gd:1299` | 表示文（`_render_entry`） | `%s` ← `Bar.grouped("` |
| `petroleum_lab.refusal.input` | 入力を確かめてください。 | `game/scripts/petroleum_lab_panel.gd:122` | 表示文 | なし |
| `petroleum_lab.refusal.short` | 材料が足りません。 | `game/scripts/petroleum_lab_panel.gd:123` | 表示文 | なし |
| `petroleum_lab.refusal.composition` | この油は、測ったことのある油と組成が違うため、計算できません。 | `game/scripts/petroleum_lab_panel.gd:124` | 表示文 | なし |
| `petroleum_lab.refusal.charge_range` | 仕込みの量が扱える範囲の外です。 | `game/scripts/petroleum_lab_panel.gd:125` | 表示文 | なし |
| `petroleum_lab.refusal.cut_order` | 区切りは軽い留分から順に並べてください。 | `game/scripts/petroleum_lab_panel.gd:126` | 表示文 | なし |
| `petroleum_lab.refusal.cut_absent` | この油の測った記録には、その区切りがありません。 | `game/scripts/petroleum_lab_panel.gd:127` | 表示文 | なし |
| `petroleum_lab.refusal.receivers` | 受け器の数が扱える範囲の外です。 | `game/scripts/petroleum_lab_panel.gd:128` | 表示文 | なし |
| `petroleum_lab.refusal.not_oil` | 油を選んでください。 | `game/scripts/petroleum_lab_panel.gd:129` | 表示文 | なし |
| `petroleum_lab.refusal.not_liquid` | 液体を選んでください。 | `game/scripts/petroleum_lab_panel.gd:130` | 表示文 | なし |
| `petroleum_lab.refusal.not_rock` | 油母頁岩か燭炭を選んでください。 | `game/scripts/petroleum_lab_panel.gd:131` | 表示文 | なし |
| `petroleum_lab.refusal.rock_yield` | この岩の組成では、乾留を計算できません。 | `game/scripts/petroleum_lab_panel.gd:132` | 表示文 | なし |
| `petroleum_lab.refusal.not_water` | 水を選んでください。 | `game/scripts/petroleum_lab_panel.gd:133` | 表示文 | なし |
| `petroleum_lab.refusal.water_short` | 水蒸気に使う水が足りません。 | `game/scripts/petroleum_lab_panel.gd:134` | 表示文 | なし |
| `petroleum_lab.refusal.not_distillate` | 留出した油を選んでください。 | `game/scripts/petroleum_lab_panel.gd:135` | 表示文 | なし |
| `petroleum_lab.refusal.already_acid_washed` | この油はもう硫酸で洗っています。 | `game/scripts/petroleum_lab_panel.gd:136` | 表示文 | なし |
| `petroleum_lab.refusal.nothing_to_wash` | この油には、硫酸で取る分がありません。 | `game/scripts/petroleum_lab_panel.gd:137` | 表示文 | なし |
| `petroleum_lab.refusal.not_acid` | 硫酸を選んでください。 | `game/scripts/petroleum_lab_panel.gd:138` | 表示文 | なし |
| `petroleum_lab.refusal.acid_weak` | この硫酸は薄すぎます（74 % 以上が要ります）。 | `game/scripts/petroleum_lab_panel.gd:139` | 表示文 | なし |
| `petroleum_lab.refusal.acid_dose` | 硫酸の量が範囲の外です（油 1 L に H₂SO₄ 25.7〜53.4 g）。 | `game/scripts/petroleum_lab_panel.gd:140` | 表示文 | なし |
| `petroleum_lab.refusal.acid_first` | 先に硫酸で洗ってください。 | `game/scripts/petroleum_lab_panel.gd:141` | 表示文 | なし |
| `petroleum_lab.refusal.not_sour` | この油には、中和する酸が残っていません。 | `game/scripts/petroleum_lab_panel.gd:142` | 表示文 | なし |
| `petroleum_lab.refusal.not_soda` | 苛性ソーダ液を選んでください。 | `game/scripts/petroleum_lab_panel.gd:143` | 表示文 | なし |
| `petroleum_lab.refusal.soda_dose` | 苛性ソーダの量が範囲の外です（油 1 L に NaOH 0.87〜1.74 g）。 | `game/scripts/petroleum_lab_panel.gd:144` | 表示文 | なし |
| `petroleum_lab.refusal.soda_short` | 苛性ソーダが足りません。 | `game/scripts/petroleum_lab_panel.gd:145` | 表示文 | なし |
| `petroleum_lab.refusal.press_temperature` | 蝋を搾る温度は、測ったことのある −3.3 ℃（26 °F）だけです。 | `game/scripts/petroleum_lab_panel.gd:146` | 表示文 | なし |
| `petroleum_lab.refusal.not_wax_stock` | 蝋を含む重油を選んでください。 | `game/scripts/petroleum_lab_panel.gd:147` | 表示文 | なし |
| `petroleum_lab.refusal.no_cracking_record` | この油をゆっくり蒸留したときの記録はありません。 | `game/scripts/petroleum_lab_panel.gd:148` | 表示文 | なし |
| `petroleum_lab.refusal.cracked_wax` | 分解した重油からは蝋を搾れません（記録がありません）。 | `game/scripts/petroleum_lab_panel.gd:149` | 表示文 | なし |
| `petroleum_lab.refusal.no_wax` | この油には蝋がありません。 | `game/scripts/petroleum_lab_panel.gd:150` | 表示文 | なし |
| `petroleum_lab.refusal.fire_test_range` | 軽い油が多すぎて、燃焼点の記録の範囲の外です。 | `game/scripts/petroleum_lab_panel.gd:151` | 表示文 | なし |
| `petroleum_lab.refusal.not_lamp_oil` | 灯油を選んでください。 | `game/scripts/petroleum_lab_panel.gd:152` | 表示文 | なし |
| `petroleum_lab.refusal.fire_test_unmeasured` | この油の燃焼点は、史料に測定がありません。 | `game/scripts/petroleum_lab_panel.gd:153` | 表示文 | なし |
| `petroleum_lab.refusal.mix_chemicals` | 薬品は、同じ薬品の上にだけ注げます。 | `game/scripts/petroleum_lab_panel.gd:154` | 表示文 | なし |
| `petroleum_lab.refusal.mix_unrefined` | 蒸留前の油は、同じ種類の蒸留前の油とだけ混ぜられます。 | `game/scripts/petroleum_lab_panel.gd:155` | 表示文 | なし |
| `petroleum_lab.refusal.same_container` | 同じ容器は選べません。 | `game/scripts/petroleum_lab_panel.gd:156` | 表示文 | なし |
| `petroleum_lab.refusal.container_busy` | この容器は使用中です。 | `game/scripts/petroleum_lab_panel.gd:157` | 表示文 | なし |
| `petroleum_lab.refusal.amount` | 量が範囲の外です。 | `game/scripts/petroleum_lab_panel.gd:25` | 表示文 | なし |
| `petroleum_lab.refusal.bench` | この実験台には送れません。 | `game/scripts/dyeing_view.gd:917`<br>`game/scripts/dyeing_view.gd:941`<br>`game/scripts/petroleum_lab_panel.gd:25` | 表示文（`send_refusal`） | なし |
| `petroleum_lab.note.flammable` | ナフサと乾留のガスは、とても燃えやすいです。 | `game/scripts/petroleum_lab_panel.gd:483` | 表示文（`_build_operations`） | なし |
| `petroleum_lab.note.cuts` | 隣の区切りを 1 つの受け器にまとめると、混ざった留分になります。途中で止めた分は釜に残り、あとで続けられます。 | `game/scripts/petroleum_lab_panel.gd:542` | 表示文（`_build_distill`） | なし |
| `petroleum_lab.note.aggregate` | 蒸留は、史料の留分の表からの集約です（成分ごとの平衡は計算していません）。区切りは表の節だけ選べます。 | `game/scripts/petroleum_lab_panel.gd:518` | 表示文（`_build_distill`） | なし |
| `petroleum_lab.note.analogy` | 一部の油の酸の泥の割合と、燭炭の油の留分は、ほかの油の表からの類推（暫定）です。 | `game/scripts/petroleum_lab_panel.gd:519` | 表示文（`_build_distill`） | なし |
| `petroleum_lab.note.acid_limit` | 硫酸の濃さの下限（74 %）は暫定の値です（史料の酸は約 93 % だけです）。 | `game/scripts/petroleum_lab_panel.gd:553` | 表示文（`_build_wash`） | なし |
| `petroleum_lab.note.fire_test` | 燃焼点は、測定のある灯油だけ測れます（史料は °F）。 | `game/scripts/petroleum_lab_panel.gd:597` | 表示文（`_build_tests`） | なし |
| `petroleum_lab.note.retort` | 乾留は、史料の 1 通りのやり方（油の段 約 480 ℃、下の段 約 700 ℃、24 時間）だけです。 | `game/scripts/petroleum_lab_panel.gd:579` | 表示文（`_build_retort`） | なし |
| `petroleum_lab.predict_fire` | 予測する燃焼点 %s ℃ | `game/scripts/petroleum_lab_panel.gd:1112` | 表示文（`_study_spec`） | `%s` ← `("` |
| `petroleum_lab.predict_gravity` | 予測する比重 %s | `game/scripts/petroleum_lab_panel.gd:1112` | 表示文（`_study_spec`） | `%s` ← `("` |

## planet

画面・部品：惑星（地図・地域パネル・別の地域へ送る・輸送中の荷）

地域名・都市名のキー（`planet.region.*` `planet.city.*`）は `data/planet/planet.toml` の `name_key` / `city_name_key` が指します。キー名を変えないでください。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `planet.screen.title` | 惑星 | `game/scripts/planet.gd:76` | 表示文（`_ready`） | なし |
| `planet.map.city` | %s 人口 約 %d 万人 | `game/scripts/planet.gd:245`<br>`game/scripts/planet_map.gd:253` | ラベル・本文（`_render_panel`） | `%s`, `%d` ← `[tr(str(item.city_name_key)), int(item.population_ten_thousands)]` |
| `planet.map.note` | 惑星の地図は大まかな配置です。地域の中の地形は、拠点を置いてから分かります。 | `game/scripts/planet.gd:107` | ラベル・本文（`_build_overlays`） | なし |
| `planet.map.shipment_tooltip` | %s %s kg → %s（第 %d 日着） | `game/scripts/planet_map.gd:349` | 表示文（`_get_tooltip`） | `%s`, `%s`, `%s`, `%d` ← `[str(shipment.cargo_label), kg_text(float(shipment.kg)), tr(str(destination.get("name_key", ""))), int(shipment.arrival_day)]` |
| `planet.route.days` | %d 日 | `game/scripts/planet_map.gd:214` | 表示文（`_draw`） | `%d` ← `int(route.days)` |
| `planet.stage.rumor` | 伝聞 | `game/scripts/planet.gd:18` | 表示文（`STAGES`） | なし |
| `planet.stage.surveyed` | 踏査済み | `game/scripts/planet.gd:19` | 表示文（`STAGES`） | なし |
| `planet.stage.established` | 拠点あり | `game/scripts/planet.gd:20` | 表示文（`STAGES`） | なし |
| `planet.legend.title` | 凡例 | `game/scripts/planet.gd:130` | 表示文（`_build_overlays`） | なし |
| `planet.legend.rumor` | ？ 伝聞 | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.legend.surveyed` | ◇ 踏査済み | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.legend.established` | □ 拠点あり | `game/scripts/planet.gd:131` | 表示文（`_build_overlays`） | なし |
| `planet.legend.road` | ── 街道 | `game/scripts/planet.gd:132` | 表示文（`_build_overlays`） | なし |
| `planet.legend.sea` | - - 海路 | `game/scripts/planet.gd:132` | 表示文（`_build_overlays`） | なし |
| `planet.legend.shipment` | ▲ 輸送中の荷 | `game/scripts/planet.gd:132` | 表示文（`_build_overlays`） | なし |
| `planet.legend.expedition` | ◆ 踏査隊 | `game/scripts/planet.gd:132` | 表示文（`_build_overlays`） | なし |
| `planet.panel.none` | 地図の地域を選んでください。 | `game/scripts/planet.gd:239` | ラベル・本文（`_render_panel`） | なし |
| `planet.panel.rumor_note` | 商人から聞いた話しか分かっていません。踏査隊を送ると、気候と地質、主な資源の種類が分かります。 | `game/scripts/planet.gd:286` | ラベル・本文（`_render_rumor`） | なし |
| `planet.panel.send_expedition` | 踏査隊を送る（%s 銀・%d 日） | `game/scripts/planet.gd:294` | ボタン（`_render_rumor`） | `%s`, `%d` ← `[Bar.grouped(str(int(quote.cost))), int(quote.days)]` |
| `planet.panel.expedition_pending` | 踏査隊が向かっています。第 %d 日に報告が届きます。 | `game/scripts/planet.gd:288`<br>`game/scripts/planet.gd:492`<br>`game/scripts/planet_map.gd:352` | ラベル・本文（`_render_rumor`） | `%d` ← `int(item.expedition.arrival_day)` |
| `planet.panel.report_title` | 踏査の報告（第 %d 日） | `game/scripts/planet.gd:309` | ラベル・本文（`_render_report`） | `%d` ← `int(item.report.day)` |
| `planet.panel.climate` | 気候 | `game/scripts/planet.gd:301` | 表示文（`report_rows`） | なし |
| `planet.panel.geology` | 地質 | `game/scripts/planet.gd:302` | 表示文（`report_rows`） | なし |
| `planet.panel.resources` | 資源の種類 | `game/scripts/planet.gd:303` | 表示文（`report_rows`） | なし |
| `planet.panel.establish` | 拠点を置く | `game/scripts/planet.gd:362` | ボタン（`_render_surveyed`） | なし |
| `planet.panel.bases` | 拠点 | `game/scripts/planet.gd:368` | ラベル・本文（`_render_established`） | なし |
| `planet.panel.warehouse` | 倉庫の主な品目 | `game/scripts/planet.gd:379` | ラベル・本文（`_render_established`） | なし |
| `planet.panel.warehouse_empty` | 倉庫は空です。 | `game/scripts/planet.gd:383`<br>`game/scripts/planet.gd:583` | ラベル・本文（`_render_established`） | なし |
| `planet.panel.view_region` | この地域を見る | `game/scripts/planet.gd:392` | ボタン（`_render_established`） | なし |
| `planet.panel.cannot_open` | この地域の画面は、まだ開けません。 | `game/scripts/planet.gd:507`<br>`game/scripts/planet.gd:512` | 表示文（`view_region`） | なし |
| `planet.base.research_station` | 研究支所 | `game/scripts/planet.gd:46` | 表示文（`BASES`） | なし |
| `planet.base.pilot_base` | パイロット拠点 | `game/scripts/planet.gd:47` | 表示文（`BASES`） | なし |
| `planet.base.factory_site` | 工場用地 | `game/scripts/planet.gd:48` | 表示文（`BASES`） | なし |
| `planet.base.research_station_note` | 試料の採取と分析ができる小さな拠点。 | `game/scripts/planet.gd:46` | 表示文（`BASES`） | なし |
| `planet.base.pilot_base_note` | 小さな試験装置を運転できる拠点。 | `game/scripts/planet.gd:47` | 表示文（`BASES`） | なし |
| `planet.base.factory_site_note` | 工場を建てられる用地と倉庫。 | `game/scripts/planet.gd:48` | 表示文（`BASES`） | なし |
| `planet.base.central` | 中央研究所 | `game/scripts/planet.gd:372` | ラベル・本文（`_render_established`） | なし |
| `planet.notice.surveyed` | %sの踏査：気候は%s。地質は%s。見つかった資源の種類：%s。 | `game/scripts/planet.gd:419` | 表示文（`report_sentence`） | `%s`, `%s`, `%s`, `%s` ← `[str(TranslationServer.translate(name_key)), climate_name(str(report.climate)), geology_text(report.geology), resource_text(report.resources)]` |
| `planet.notice.established` | %s に %s を置きました。第 %d 日から地域の様子が分かります。 | `game/scripts/planet.gd:500` | 表示文（`establish`） | `%s`, `%s`, `%d` ← `[region_name(number), BASES[kind]` |
| `planet.notice.sent` | %s %s kg を %s へ送りました。第 %d 日に届く予定です。 | `game/scripts/planet.gd:655` | 表示文（`send_shipment`） | `%s`, `%s`, `%s`, `%d` ← `[str(response.cargo_label), MapView.kg_text(float(response.kg)), region_name(int(response.to)), int(response.arrival_day)]` |
| `planet.notice.arrived` | %s から %s %s kg が届きました。 | `game/scripts/planet.gd:433` | 表示文（`notice_lines`） | `%s`, `%s`, `%s` ← `[region_name(int(notice.from)), str(notice.cargo_label), MapView.kg_text(float(notice.kg))]` |
| `planet.ship.title` | 別の地域へ送る | `game/scripts/planet.gd:393`<br>`game/scripts/planet.gd:534` | ボタン（`_render_established`） | なし |
| `planet.ship.quote` | %d 日で届きます。輸送費 %s 銀。 | `game/scripts/planet.gd:639` | ラベル・本文（`update_quote`） | `%d`, `%s` ← `[int(response.days), Bar.grouped(str(int(response.cost)))]` |
| `planet.ship.send` | 送る | `game/scripts/petroleum_lab_panel.gd:1384`<br>`game/scripts/planet.gd:535` | ラベル・本文（`open_amount_dialog`） | なし |
| `planet.ship.cancel` | やめる | `game/scripts/petroleum_lab_panel.gd:1385`<br>`game/scripts/planet.gd:536` | ラベル・本文（`open_amount_dialog`） | なし |
| `planet.ship.no_destination` | 送り先になる拠点がありません。別の地域に拠点を置いてください。 | `game/scripts/planet.gd:583` | ラベル・本文（`open_send_dialog`） | なし |
| `planet.ship.factory_suffix` | （工場 %d） | `game/scripts/planet.gd:563` | 表示文（`open_send_dialog`） | `%d` ← `int(source.factory)` |
| `planet.field.destination` | 送り先 | `game/scripts/planet.gd:145`<br>`game/scripts/planet.gd:546` | 表示文（`_small`） | なし |
| `planet.field.mode` | 手段 | `game/scripts/planet.gd:145`<br>`game/scripts/planet.gd:550` | 表示文（`_small`） | なし |
| `planet.field.cargo` | 品目 | `game/scripts/planet.gd:144`<br>`game/scripts/planet.gd:555` | 表示文（`_small`） | なし |
| `planet.field.amount` | 量 | `game/scripts/petroleum_lab_panel.gd:1392`<br>`game/scripts/planet.gd:144`<br>`game/scripts/planet.gd:577` | ラベル・本文（`open_amount_dialog`） | なし |
| `planet.field.departure` | 出発 | `game/scripts/planet.gd:144` | 表示文（`_small`） | なし |
| `planet.field.arrival` | 到着予定 | `game/scripts/planet.gd:145` | 表示文（`_small`） | なし |
| `planet.table.empty` | 輸送中の荷はありません。 | `game/scripts/planet.gd:216` | ラベル・本文（`_render_transit`） | なし |
| `planet.day` | 第 %d 日 | `game/scripts/planet.gd:230`<br>`game/scripts/planet.gd:378` | 表示文（`_render_transit`） | `%d` ← `int(shipment.arrival_day)` |
| `planet.kg` | %s kg | `game/scripts/planet.gd:228`<br>`game/scripts/planet.gd:389` | 表示文（`_render_transit`） | `%s` ← `MapView.kg_text(float(shipment.kg))` |
| `planet.list_separator` | ・ | `game/scripts/planet.gd:406`<br>`game/scripts/planet.gd:413`<br>`game/scripts/regional_inventory.gd:1227`<br>`game/scripts/regional_inventory.gd:1268`<br>`game/scripts/regional_inventory.gd:1993` | 表示文（`geology_text`） | なし |
| `planet.climate.semi_arid` | 半乾燥 | `game/scripts/planet.gd:23` | 表示文（`CLIMATES`） | なし |
| `planet.climate.arid` | 乾燥 | `game/scripts/planet.gd:24` | 表示文（`CLIMATES`） | なし |
| `planet.climate.dry_subhumid` | やや乾燥 | `game/scripts/planet.gd:25` | 表示文（`CLIMATES`） | なし |
| `planet.climate.humid` | 湿潤 | `game/scripts/planet.gd:26` | 表示文（`CLIMATES`） | なし |
| `planet.resource.lake_brine` | 湖の鹹水 | `game/scripts/planet.gd:30` | 表示文（`RESOURCES`） | なし |
| `planet.resource.seawater` | 海水 | `game/scripts/planet.gd:31` | 表示文（`RESOURCES`） | なし |
| `planet.resource.limestone` | 石灰岩 | `game/scripts/planet.gd:32` | 表示文（`RESOURCES`） | なし |
| `planet.resource.coal` | 石炭 | `game/scripts/planet.gd:33` | 表示文（`RESOURCES`） | なし |
| `planet.resource.native_sulfur` | 自然硫黄 | `game/scripts/planet.gd:34` | 表示文（`RESOURCES`） | なし |
| `planet.resource.hematite` | 赤鉄鉱 | `game/scripts/planet.gd:35` | 表示文（`RESOURCES`） | なし |
| `planet.resource.pyrite` | 黄鉄鉱 | `game/scripts/planet.gd:36`<br>`game/scripts/saved_text.gd:577` | 表示文（`RESOURCES`） | なし |
| `planet.resource.hot_spring_water` | 温泉水 | `game/scripts/planet.gd:37` | 表示文（`RESOURCES`） | なし |
| `planet.resource.pumice` | 軽石 | `game/scripts/planet.gd:38` | 表示文（`RESOURCES`） | なし |
| `planet.resource.clay` | 粘土 | `game/scripts/planet.gd:39` | 表示文（`RESOURCES`） | なし |
| `planet.resource.river_sand` | 川砂 | `game/scripts/planet.gd:40` | 表示文（`RESOURCES`） | なし |
| `planet.resource.nitratine` | ソーダ硝石 | `game/scripts/planet.gd:41` | 表示文（`RESOURCES`） | なし |
| `planet.resource.borax` | ホウ砂 | `game/scripts/planet.gd:42` | 表示文（`RESOURCES`） | なし |
| `planet.resource.copper_ore` | 銅鉱 | `game/scripts/planet.gd:43` | 表示文（`RESOURCES`） | なし |
| `planet.region.salt_basin` | セラン盆地 | `game/scripts/planet.gd:50`<br>`game/scripts/region_workspace.gd:130` | 表示文（`BASES`） | なし |
| `planet.region.coastal_port` | オルデ湾 | `crates/chemifacta-godot/src/economy_session.rs:3797`<br>`game/scripts/planet.gd:50` | 表示文（`planet_view_shows_the_public_summary_only`） | なし |
| `planet.region.coal_iron_hills` | グラム丘陵 | `game/scripts/planet.gd:50` | 表示文（`BASES`） | なし |
| `planet.region.volcanic_field` | イスカ火山帯 | `game/scripts/planet.gd:51` | 表示文（`BASES`） | なし |
| `planet.region.alluvial_plain` | メネス平野 | `game/scripts/planet.gd:51` | 表示文（`BASES`） | なし |
| `planet.region.arid_plateau` | タル高原 | `game/scripts/planet.gd:51` | 表示文（`BASES`） | なし |
| `planet.city.salt_basin` | セラン | `game/scripts/planet.gd:52`<br>`game/scripts/region_workspace.gd:130`<br>`game/scripts/saved_text.gd:623` | 表示文（`BASES`） | なし |
| `planet.city.coastal_port` | オルデ港 | `game/scripts/planet.gd:52`<br>`game/scripts/saved_text.gd:623` | 表示文（`BASES`） | なし |
| `planet.city.coal_iron_hills` | グラム | `game/scripts/planet.gd:52`<br>`game/scripts/saved_text.gd:623` | 表示文（`BASES`） | なし |
| `planet.city.volcanic_field` | イスカ | `game/scripts/planet.gd:53`<br>`game/scripts/saved_text.gd:624` | 表示文（`BASES`） | なし |
| `planet.city.alluvial_plain` | メネス | `game/scripts/planet.gd:53`<br>`game/scripts/saved_text.gd:624` | 表示文（`BASES`） | なし |
| `planet.city.arid_plateau` | タル | `game/scripts/planet.gd:53`<br>`game/scripts/saved_text.gd:624` | 表示文（`BASES`） | なし |
| `planet.notice.incident_magazine` | 第 %d 日：%s の火薬庫で事故（%s）。失った火薬 %s kg。 | `game/scripts/planet.gd:451` | 表示文（`notice_lines`） | `%d`, `%s`, `%s`, `%s` ← `[int(notice.get("day", 0)), reg, cause, MapView.kg_text(float(notice.get("lost_kg", 0.0)))]` |
| `planet.notice.incident_refinery` | 第 %d 日：%s の製油所で火災（%s）。 | `game/scripts/planet.gd:453` | 表示文（`notice_lines`） | `%d`, `%s`, `%s` ← `[int(notice.get("day", 0)), reg, cause]` |
| `planet.notice.incident_mine` | 第 %d 日：%s の採掘場で発破の事故（%s）。 | `game/scripts/planet.gd:457` | 表示文（`notice_lines`） | `%d`, `%s`, `%s` ← `[int(notice.get("day", 0)), reg, cause]` |
| `planet.notice.incident_nearby` | 近くの施設 %d 件が壊れました。 | `game/scripts/planet.gd:461` | 表示文（`notice_lines`） | `%d` ← `nearby)` |
| `planet.notice.incident_compensation` | 都市に %s 銀を補償しました。 | `game/scripts/planet.gd:464` | 表示文（`notice_lines`） | `%s` ← `Bar.grouped(str(comp)))` |
| `planet.notice.incident_cs2_works` | 第 %d 日：%s の二硫化炭素工場で事故（%s）。 | `game/scripts/planet.gd:455` | 表示文（`notice_lines`） | `%d`, `%s`, `%s` ← `[int(notice.get("day", 0)), reg, cause]` |

## polymer_panel

画面・部品：polymer_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `polymer_panel.title` | 高分子の実験 | `game/scripts/lab_bench.gd:298`<br>`game/scripts/polymer_panel.gd:31`<br>`game/scripts/rayon_view.gd:1231`<br>`game/scripts/resin_view.gd:1220`<br>`game/scripts/rubber_view.gd:1058`<br>`game/scripts/saved_text.gd:59`<br>`game/scripts/saved_text.gd:61`<br>`game/scripts/saved_text.gd:63` | 表示文（`_build_header`） | なし |
| `polymer_panel.tab.rubber` | ゴム | `game/scripts/polymer_panel.gd:32` | ボタン（`_ready`） | なし |
| `polymer_panel.tab.resin` | 樹脂 | `game/scripts/polymer_panel.gd:36`<br>`game/scripts/resin_view.gd:41`<br>`game/scripts/resin_view.gd:42` | ボタン（`_ready`） | なし |
| `polymer_panel.tab.cellulose` | 再生セルロース | `game/scripts/polymer_panel.gd:40` | ボタン（`_ready`） | なし |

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

## rayon_panel

画面・部品：rayon_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `rayon_panel.op.cook_sulfite` | 亜硫酸で蒸解する | `game/scripts/rayon_view.gd:69`<br>`game/scripts/research_notebook.gd:1225`<br>`game/scripts/saved_text.gd:223` | 表示文 | なし |
| `rayon_panel.op.cook_soda` | ソーダで蒸解する | `game/scripts/rayon_view.gd:70`<br>`game/scripts/research_notebook.gd:1225`<br>`game/scripts/saved_text.gd:224` | 表示文 | なし |
| `rayon_panel.op.purify_pulp` | パルプを精製する | `game/scripts/rayon_view.gd:71`<br>`game/scripts/research_notebook.gd:1226`<br>`game/scripts/saved_text.gd:225` | 表示文 | なし |
| `rayon_panel.op.make_cs2_retort` | 二硫化炭素をつくる（レトルト） | `game/scripts/rayon_view.gd:72`<br>`game/scripts/rayon_view.gd:475`<br>`game/scripts/research_notebook.gd:1223`<br>`game/scripts/saved_text.gd:221` | 表示文 | なし |
| `rayon_panel.op.make_cs2_electric` | 二硫化炭素をつくる（電気炉） | `game/scripts/rayon_view.gd:73`<br>`game/scripts/rayon_view.gd:475`<br>`game/scripts/research_notebook.gd:1223`<br>`game/scripts/saved_text.gd:222` | 表示文 | なし |
| `rayon_panel.op.steep_and_age` | アルカリに浸して老成させる | `game/scripts/rayon_view.gd:74`<br>`game/scripts/research_notebook.gd:1227`<br>`game/scripts/saved_text.gd:226` | 表示文 | なし |
| `rayon_panel.op.xanthate` | 二硫化炭素と反応させる | `game/scripts/rayon_view.gd:75`<br>`game/scripts/research_notebook.gd:1228`<br>`game/scripts/saved_text.gd:227` | 表示文 | なし |
| `rayon_panel.op.dissolve_and_ripen` | 溶かして熟成させる | `game/scripts/rayon_view.gd:76`<br>`game/scripts/research_notebook.gd:1229`<br>`game/scripts/saved_text.gd:228` | 表示文 | なし |
| `rayon_panel.op.spin_viscose_rayon` | 酸の浴に紡ぐ | `game/scripts/rayon_view.gd:77`<br>`game/scripts/research_notebook.gd:1230`<br>`game/scripts/saved_text.gd:229` | 表示文 | なし |
| `rayon_panel.op.cast_cellophane` | 膜に流す | `game/scripts/rayon_view.gd:78`<br>`game/scripts/research_notebook.gd:1231`<br>`game/scripts/saved_text.gd:230` | 表示文 | なし |
| `rayon_panel.op.prepare_cuprammonium` | 銅アンモニア液に溶かす | `game/scripts/rayon_view.gd:79`<br>`game/scripts/research_notebook.gd:1232`<br>`game/scripts/saved_text.gd:231` | 表示文 | なし |
| `rayon_panel.op.spin_cuprammonium` | 銅アンモニア液を紡ぐ | `game/scripts/rayon_view.gd:80`<br>`game/scripts/research_notebook.gd:1233`<br>`game/scripts/saved_text.gd:232` | 表示文 | なし |
| `rayon_panel.op.test_properties` | 糸と膜を試験する | `game/scripts/rayon_view.gd:81`<br>`game/scripts/research_notebook.gd:1234`<br>`game/scripts/saved_text.gd:233` | 表示文 | なし |
| `rayon_panel.input.wood_lot` | 木材 | `game/scripts/rayon_view.gd:450`<br>`game/scripts/rayon_view.gd:461` | 表示文（`_build_operations`） | なし |
| `rayon_panel.input.sulfite_acid` | 亜硫酸の液 %s kg | `game/scripts/rayon_view.gd:453`<br>`game/scripts/rayon_view.gd:818` | 表示文（`_build_operations`） | `%s` |
| `rayon_panel.input.limestone` | 石灰石 %s g | `game/scripts/rayon_view.gd:455`<br>`game/scripts/rayon_view.gd:819` | 表示文（`_build_operations`） | `%s` |
| `rayon_panel.input.naoh_wt_pct` | 苛性ソーダの濃さ %s %% | `game/scripts/rayon_view.gd:464`<br>`game/scripts/rayon_view.gd:487`<br>`game/scripts/rayon_view.gd:821`<br>`game/scripts/rayon_view.gd:823` | 表示文（`_build_operations`） | `%s`, `%%` |
| `rayon_panel.input.steep_temp_c` | 浸す温度 %d ℃ | `game/scripts/rayon_view.gd:488`<br>`game/scripts/rayon_view.gd:805`<br>`game/scripts/rayon_view.gd:839` | 表示文（`_build_operations`） | `%d` |
| `rayon_panel.input.aging_hours` | 老成 %d 時間 | `game/scripts/rayon_view.gd:489`<br>`game/scripts/rayon_view.gd:804`<br>`game/scripts/rayon_view.gd:840` | 表示文（`_build_operations`） | `%d` |
| `rayon_panel.input.cs2_charge_pct` | 二硫化炭素 %s %%（セルロースに） | `game/scripts/rayon_view.gd:498`<br>`game/scripts/rayon_view.gd:826` | 表示文（`_build_operations`） | `%s`, `%%` |
| `rayon_panel.input.ripen_hours` | 熟成 %s 時間 | `game/scripts/rayon_view.gd:505`<br>`game/scripts/rayon_view.gd:804`<br>`game/scripts/rayon_view.gd:828` | 表示文（`_build_operations`） | `%s` |
| `rayon_panel.input.glycerin_bath` | グリセリンの浴に通す | `game/scripts/rayon_view.gd:518`<br>`game/scripts/rayon_view.gd:832` | 表示文（`_build_operations`） | なし |
| `rayon_panel.input.wash_temp_c` | 洗いの温度 %d ℃ | `game/scripts/rayon_view.gd:533`<br>`game/scripts/rayon_view.gd:808` | 表示文（`_build_operations`） | `%d` |
| `rayon_panel.input.extra_recovery_vats` | 回収の槽を足す | `game/scripts/rayon_view.gd:532`<br>`game/scripts/rayon_view.gd:835` | 表示文（`_build_operations`） | なし |
| `rayon_panel.input.stretch_pct` | 引き伸ばし %s %% | `game/scripts/rayon_view.gd:512`<br>`game/scripts/rayon_view.gd:531`<br>`game/scripts/rayon_view.gd:830`<br>`game/scripts/rayon_view.gd:834` | 表示文（`_build_operations`） | `%s`, `%%` |
| `rayon_panel.input.wet_test` | ぬらして試験する | `game/scripts/rayon_view.gd:538`<br>`game/scripts/rayon_view.gd:837`<br>`game/scripts/rayon_view.gd:1212` | 表示文（`_build_operations`） | なし |
| `rayon_panel.input.cook_hours` | 蒸解の時間 %d 時間 | `game/scripts/rayon_view.gd:457`<br>`game/scripts/rayon_view.gd:466`<br>`game/scripts/rayon_view.gd:804` | 表示文（`_build_operations`） | `%d` |
| `rayon_panel.material.alkali_cellulose` | アルカリセルロース | `game/scripts/rayon_view.gd:31`<br>`game/scripts/rayon_view.gd:46` | 表示文 | なし |
| `rayon_panel.material.xanthate` | キサントゲン酸セルロース | `game/scripts/rayon_view.gd:32`<br>`game/scripts/rayon_view.gd:47` | 表示文 | なし |
| `rayon_panel.material.viscose` | ビスコース | `game/scripts/rayon_view.gd:33`<br>`game/scripts/rayon_view.gd:48` | 表示文 | なし |
| `rayon_panel.material.cuprammonium_dope` | 銅アンモニアのセルロース液 | `game/scripts/rayon_view.gd:34`<br>`game/scripts/rayon_view.gd:49` | 表示文 | なし |
| `rayon_panel.look.white_pulp` | 白っぽいパルプ | `game/scripts/rayon_view.gd:109` | 表示文 | なし |
| `rayon_panel.look.brown_pulp` | 褐色のパルプ | `game/scripts/rayon_view.gd:107`<br>`game/scripts/rayon_view.gd:108` | 表示文 | なし |
| `rayon_panel.look.viscose` | 橙色の粘い液（ビスコース） | `game/scripts/rayon_view.gd:112` | 表示文 | なし |
| `rayon_panel.look.gel` | ゲルに固まった塊 | `game/scripts/rayon_view.gd:113` | 表示文 | なし |
| `rayon_panel.look.blue_liquid` | 深い青色の液 | `game/scripts/rayon_view.gd:114` | 表示文 | なし |
| `rayon_panel.look.yarn` | つやのある糸 | `game/scripts/rayon_view.gd:115`<br>`game/scripts/rayon_view.gd:116` | 表示文 | なし |
| `rayon_panel.look.brittle_film` | もろい透明な膜 | `game/scripts/rayon_view.gd:117` | 表示文 | なし |
| `rayon_panel.look.flexible_film` | しなやかな透明な膜 | `game/scripts/rayon_view.gd:118` | 表示文 | なし |
| `rayon_panel.look.timber` | 木材の塊 | `game/scripts/rayon_view.gd:105` | 表示文 | なし |
| `rayon_panel.look.clear_liquid` | 透明で揮発しやすい液 | `game/scripts/rayon_view.gd:106` | 表示文 | なし |
| `rayon_panel.look.alkali_crumbs` | ほぐれた白っぽい塊 | `game/scripts/rayon_view.gd:110` | 表示文 | なし |
| `rayon_panel.look.xanthate_crumbs` | 橙色のほぐれた塊 | `game/scripts/rayon_view.gd:111` | 表示文 | なし |
| `rayon_panel.look.spent_liquor` | 使い終わった液 | `game/scripts/rayon_view.gd:119` | 表示文 | なし |
| `rayon_panel.reading.gravity` | 比重 %s | `game/scripts/rayon_view.gd:258` | 表示文（`reading_line`） | `%s` ← `("` |
| `rayon_panel.reading.dry` | 乾いた強さ %s g/d | `game/scripts/rayon_view.gd:252` | 表示文（`reading_line`） | `%s` ← `("` |
| `rayon_panel.reading.wet` | ぬれた強さ %s g/d | `game/scripts/rayon_view.gd:254` | 表示文（`reading_line`） | `%s` ← `("` |
| `rayon_panel.reading.elongation` | 伸び %s %% | `game/scripts/rayon_view.gd:256` | 表示文（`reading_line`） | `%s`, `%%` ← `("` |
| `rayon_panel.reading.ds` | 置換度 %s | `game/scripts/rayon_view.gd:260` | 表示文（`reading_line`） | `%s` ← `("` |
| `rayon_panel.reading.salt` | 塩析の値 %s | `game/scripts/rayon_view.gd:262` | 表示文（`reading_line`） | `%s` ← `("` |
| `rayon_panel.seen.acid_reddish_brown` | 濃硫酸で赤褐色に色づく | `game/scripts/rayon_view.gd:123` | 表示文 | なし |
| `rayon_panel.seen.acid_yellow_brown` | 濃硫酸で黄褐色に色づく | `game/scripts/rayon_view.gd:124` | 表示文 | なし |
| `rayon_panel.seen.acid_none` | 濃硫酸で色づかない | `game/scripts/rayon_view.gd:125` | 表示文 | なし |
| `rayon_panel.seen.burns_paper` | 燃やすと紙の焦げるにおい | `game/scripts/rayon_view.gd:128` | 表示文 | なし |
| `rayon_panel.seen.thiocyanate_dissolves` | チオシアン酸カルシウムの液に溶ける | `game/scripts/rayon_view.gd:126` | 表示文 | なし |
| `rayon_panel.seen.thiocyanate_insoluble` | チオシアン酸カルシウムの液に溶けない | `game/scripts/rayon_view.gd:127` | 表示文 | なし |
| `rayon_panel.refusal.wood_kind` | 木の種類が分からないため、蒸解できません。 | `game/scripts/rayon_view.gd:101` | 表示文 | なし |
| `rayon_panel.refusal.gel` | 熟成しすぎてゲルになりました。 | `game/scripts/rayon_view.gd:99` | 表示文 | なし |
| `rayon_panel.refusal.unripe` | 熟成が足りず、まだ紡げません。 | `game/scripts/rayon_view.gd:100` | 表示文 | なし |
| `rayon_panel.note.cs2` | 二硫化炭素は燃えやすく（引火点 −30 ℃、100 ℃ で自然に燃える）、蒸気は空気より重く、神経に毒です。 | `game/scripts/rayon_view.gd:476`<br>`game/scripts/rayon_view.gd:493` | 表示文（`_build_operations`） | なし |
| `rayon_panel.note.cupra` | 銅とアンモニアの回収は、回収の槽と洗いの温度で決まります。 | `game/scripts/rayon_view.gd:527` | 表示文（`_build_operations`） | なし |
| `rayon_panel.predict.wet` | 予測するぬれた強さ %s g/d | `game/scripts/rayon_view.gd:1017` | 表示文（`number_spec`） | `%s` ← `("` |
| `rayon_panel.predict.gravity` | 予測する比重 %s | `game/scripts/rayon_view.gd:1012` | 表示文（`number_spec`） | `%s` ← `("` |
| `rayon_panel.target.wet` | ぬれた強さ | `game/scripts/rayon_view.gd:146` | 表示文 | なし |
| `rayon_panel.target.gravity` | 比重 | `game/scripts/rayon_view.gd:146` | 表示文 | なし |

## recovery_panel

画面・部品：アンモニア回収パネル（研究ノート・立地の比較から開く）

`{倍率}` `{温度}` `{段数}` `{量}` `{分}` `{mL}` `{値}` `{不確かさ}` は数値に置き換わる差し込み名です。名前を変えないでください。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `recovery_panel.ready.label` | 小型の試験塔 | `game/scripts/recovery_panel.gd:97`<br>`game/scripts/recovery_panel.gd:99`<br>`game/scripts/recovery_panel.gd:189`<br>`game/scripts/recovery_panel.gd:204`<br>`game/scripts/saved_text.gd:71` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_2` | アンモニアの回収 | `game/scripts/recovery_panel.gd:97`<br>`game/scripts/recovery_panel.gd:189` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.button` | 閉じる | `game/scripts/ceramics_panel.gd:241`<br>`game/scripts/elec_panel.gd:258`<br>`game/scripts/fertilizer_panel.gd:242`<br>`game/scripts/high_pressure_panel.gd:432`<br>`game/scripts/incident_panel.gd:45`<br>`game/scripts/metallurgy_panel.gd:212`<br>`game/scripts/organic_panel.gd:214`<br>`game/scripts/petroleum_lab_panel.gd:352`<br>`game/scripts/polymer_panel.gd:47`<br>`game/scripts/recovery_panel.gd:105`<br>`game/scripts/soap_panel.gd:211`<br>`game/scripts/sulfuric_panel.gd:93` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_3` | アンモニア回収の運転条件 | `game/scripts/recovery_panel.gd:131` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.lime` | 消石灰: 化学量論量の {倍率} 倍 | `game/scripts/recovery_panel.gd:132` | 表示文（`_ready`） | `{倍率}` |
| `recovery_panel.ready.temperature` | 温度 {温度} ℃ | `game/scripts/recovery_panel.gd:148`<br>`game/scripts/recovery_panel.gd:162`<br>`game/scripts/sulfuric_panel.gd:230` | 表示文（`_ready`） | `{温度}` |
| `recovery_panel.ready.stages` | 段数 {段数} | `game/scripts/location_study.gd:514`<br>`game/scripts/recovery_panel.gd:149`<br>`game/scripts/recovery_panel.gd:163`<br>`game/scripts/sulfuric_panel.gd:197`<br>`game/scripts/sulfuric_panel.gd:229` | ラベル・本文（`_render_lead_stages`） | `{段数}` |
| `recovery_panel.ready.steam` | 塔の上から出る水蒸気 {量} kg/h | `game/scripts/recovery_panel.gd:155` | 表示文（`_ready`） | `{量}` |
| `recovery_panel.ready.minutes` | 時間 {分} 分 | `game/scripts/recovery_panel.gd:156` | 表示文（`_ready`） | `{分}` |
| `recovery_panel.ready.steam_enabled_text` | 水蒸気を通す | `game/scripts/recovery_panel.gd:158` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_4` | アンモニアの吸収 | `game/scripts/recovery_panel.gd:161` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_5` | 吸収瓶 | `game/scripts/recovery_panel.gd:161` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.text` | 吸収瓶の温度 {温度} ℃ | `game/scripts/recovery_panel.gd:162` | 表示文（`_ready`） | `{温度}` |
| `recovery_panel.ready.absorber_water` | 吸収水: 供給液の水の量の {倍率} 倍 | `game/scripts/recovery_panel.gd:169` | 表示文（`_ready`） | `{倍率}` |
| `recovery_panel.ready.acid_volume` | 吸収液の量 {mL} mL | `game/scripts/recovery_panel.gd:170` | 表示文（`_ready`） | `{mL}` |
| `recovery_panel.ready.prediction_text` | この条件の回収率は、まだ測っていません。 | `game/scripts/recovery_panel.gd:175`<br>`game/scripts/recovery_panel.gd:339` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.button_2` | 運転条件を適用 | `game/scripts/recovery_panel.gd:184` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.run_pilot` | パイロット運転を実行 | `game/scripts/recovery_panel.gd:291`<br>`game/scripts/research_notebook.gd:1046`<br>`game/scripts/research_notebook.gd:1050`<br>`game/scripts/saved_text.gd:72`<br>`game/scripts/sulfuric_panel.gd:210` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_6` | 蒸留装置 → 吸収瓶 | `game/scripts/recovery_panel.gd:189` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_7` | 塩化アンモニウム水溶液<br>消石灰（水酸化カルシウム） | `game/scripts/recovery_panel.gd:190` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.label_8` | <br>希塩酸（吸収用） | `game/scripts/recovery_panel.gd:190` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.blank_text` | 対照 | `game/scripts/recovery_panel.gd:197`<br>`game/scripts/sulfuric_panel.gd:141`<br>`game/scripts/sulfuric_panel.gd:232` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.tower_result_tooltip_text` | 理想的な 1 段分の働きに相当する充填の高さ。小さいほど性能が高い。 | `game/scripts/recovery_panel.gd:207` | ツールチップ（`_ready`） | なし |
| `recovery_panel.ready.button_3` | 蒸留して吸収瓶へ送る | `game/scripts/recovery_panel.gd:210`<br>`game/scripts/saved_text.gd:70` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_9` | 滴定に使う試薬: 水酸化ナトリウム（NaOH） | `game/scripts/recovery_panel.gd:215` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.dose` | 滴下量 {mL} mL | `game/scripts/recovery_panel.gd:223`<br>`game/scripts/sulfuric_panel.gd:161` | 表示文（`_ready`） | `{mL}` |
| `recovery_panel.ready.button_4` | 滴定する | `game/scripts/recovery_panel.gd:224`<br>`game/scripts/sulfuric_panel.gd:162` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.endpoint` | 終点までの滴下量 {値} mL（±{不確かさ}） | `game/scripts/recovery_panel.gd:225`<br>`game/scripts/sulfuric_panel.gd:166` | 表示文（`_ready`） | `{値}`, `{不確かさ}` |
| `recovery_panel.ready.button_5` | 回収率を計算する | `game/scripts/recovery_panel.gd:226` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.analytical_note` | 酸で全量を捕集して測った、追い出し側の回収率です。 | `game/scripts/recovery_panel.gd:235` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.ready.button_6` | この運転を研究ノートに記録 | `game/scripts/recovery_panel.gd:238`<br>`game/scripts/recovery_panel.gd:301`<br>`game/scripts/sulfuric_panel.gd:172`<br>`game/scripts/sulfuric_panel.gd:217`<br>`game/scripts/sulfuric_panel.gd:240` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.label_10` | 研究ノート | `game/scripts/air_separation_view.gd:217`<br>`game/scripts/ceramics_panel.gd:460`<br>`game/scripts/dyeing_view.gd:851`<br>`game/scripts/elec_panel.gd:528`<br>`game/scripts/fertilizer_panel.gd:480`<br>`game/scripts/high_pressure_panel.gd:1343`<br>`game/scripts/metallurgy_panel.gd:386`<br>`game/scripts/nitric_view.gd:908`<br>`game/scripts/organic_panel.gd:838`<br>`game/scripts/petroleum_lab_panel.gd:1083`<br>`game/scripts/rayon_view.gd:981`<br>`game/scripts/recovery_panel.gd:247`<br>`game/scripts/resin_view.gd:977`<br>`game/scripts/rubber_view.gd:854`<br>`game/scripts/salt_cell_view.gd:758`<br>`game/scripts/soap_panel.gd:348`<br>`game/scripts/sulfuric_panel.gd:248` | 表示文（`_build_notebook`） | なし |
| `recovery_panel.ready.claim_placeholder_text` | 例: 泡鐘棚段の段効率は ○ 程度 | `game/scripts/recovery_panel.gd:249` | 入力欄の例示（`_ready`） | なし |
| `recovery_panel.ready.text_2` | 消石灰を過剰に加えて加熱すると、アンモニアのほとんどを回収できる | `game/scripts/recovery_panel.gd:249` | 入力欄の例示（`_ready`） | なし |
| `recovery_panel.ready.button_7` | ＋主張を追加 | `game/scripts/recovery_panel.gd:255`<br>`game/scripts/study_column.gd:50`<br>`game/scripts/sulfuric_panel.gd:254` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.expected` | 予測値 | `game/scripts/recovery_panel.gd:257`<br>`game/scripts/recovery_panel.gd:265`<br>`game/scripts/sulfuric_panel.gd:255` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.expected_2` | 予測する回収率 {値}% | `game/scripts/recovery_panel.gd:257` | 表示文（`_ready`） | `{値}` |
| `recovery_panel.ready.tolerance` | 予測の誤差上限 | `game/scripts/recovery_panel.gd:259`<br>`game/scripts/recovery_panel.gd:268`<br>`game/scripts/study_column.gd:58`<br>`game/scripts/sulfuric_panel.gd:257` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.button_8` | ＋事前予測を登録 | `game/scripts/recovery_panel.gd:280`<br>`game/scripts/study_column.gd:72`<br>`game/scripts/sulfuric_panel.gd:263` | ボタン（`_ready`） | なし |
| `recovery_panel.ready.option` | 証拠の種類 | `game/scripts/recovery_panel.gd:281`<br>`game/scripts/study_column.gd:74`<br>`game/scripts/sulfuric_panel.gd:264` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.text_3` | 観察・測定 | `game/scripts/recovery_panel.gd:282`<br>`game/scripts/study_column.gd:116`<br>`game/scripts/sulfuric_panel.gd:265` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.text_4` | 検証 | `game/scripts/recovery_panel.gd:282`<br>`game/scripts/study_column.gd:117`<br>`game/scripts/sulfuric_panel.gd:265` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.text_5` | 再現実験 | `game/scripts/recovery_panel.gd:282`<br>`game/scripts/study_column.gd:118`<br>`game/scripts/sulfuric_panel.gd:265` | 表示文（`_ready`） | なし |
| `recovery_panel.ready.button_9` | 証拠を結びつける | `game/scripts/recovery_panel.gd:284`<br>`game/scripts/study_column.gd:95`<br>`game/scripts/sulfuric_panel.gd:267` | ボタン（`_ready`） | なし |
| `recovery_panel.preheater.sample` | 試料 | `game/scripts/recovery_panel.gd:116` | 表示文（`_ready`） | なし |
| `recovery_panel.preheater.sample_standard` | 標準の塩化アンモニウム水溶液 | `game/scripts/recovery_panel.gd:118`<br>`game/scripts/research_notebook.gd:877` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.sample_liquor` | 母液（炭酸化塔から） | `game/scripts/recovery_panel.gd:119`<br>`game/scripts/research_notebook.gd:877` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.reagents_liquor` | 母液（炭酸化塔から）<br>消石灰（水酸化カルシウム）<br>希塩酸（吸収用）<br>水酸化バリウム水溶液 | `game/scripts/recovery_panel.gd:192` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.preheater.new_bench` | 新しい試料で始める | `game/scripts/recovery_panel.gd:610` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.distill_without_lime` | 石灰を入れずに蒸留する | `game/scripts/recovery_panel.gd:615`<br>`game/scripts/research_notebook.gd:1043`<br>`game/scripts/saved_text.gd:73` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.distill_with_lime` | 石灰を加えて蒸留を続ける | `game/scripts/recovery_panel.gd:618`<br>`game/scripts/research_notebook.gd:1044`<br>`game/scripts/saved_text.gd:74` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.gas_wash` | 気体を水酸化バリウム水溶液に通す | `game/scripts/recovery_panel.gd:612` | ラベル・本文（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.lime_amount` | 加える消石灰 {量} g | `game/scripts/recovery_panel.gd:616` | 表示文（`_build_liquor_bench`） | `{量}` |
| `recovery_panel.preheater.distillation_count` | 石灰を入れずに蒸留 %d 回<br>石灰を加えて蒸留 %d 回 | `game/scripts/recovery_panel.gd:708` | 表示文（`_render_liquor`） | `%d`, `%d` ← `[without, with_lime]` |
| `recovery_panel.preheater.observation.white_precipitate` | 白い沈殿ができた | `game/scripts/recovery_panel.gd:700`<br>`game/scripts/research_notebook.gd:1321` | 表示文（`_render_liquor`） | なし |
| `recovery_panel.preheater.observation.no_precipitate` | 沈殿はできなかった | `game/scripts/recovery_panel.gd:700`<br>`game/scripts/research_notebook.gd:1321` | 表示文（`_render_liquor`） | なし |
| `recovery_panel.preheater.weigh_precipitate` | 沈殿をろ過して量る | `game/scripts/recovery_panel.gd:622`<br>`game/scripts/saved_text.gd:75` | ボタン（`_build_liquor_bench`） | なし |
| `recovery_panel.preheater.precipitate_mass` | 量った沈殿 %s g | `game/scripts/recovery_panel.gd:710` | 表示文（`_render_liquor`） | `%s` ← `("` |
| `recovery_panel.preheater.bottle_title` | 滴定する吸収瓶 | `game/scripts/recovery_panel.gd:216` | 表示文（`_ready`） | なし |
| `recovery_panel.preheater.bottle_free` | 吸収瓶 1（石灰を入れる前の蒸留） | `game/scripts/recovery_panel.gd:218`<br>`game/scripts/recovery_panel.gd:714` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.bottle_fixed` | 吸収瓶 2（石灰を加えた後の蒸留） | `game/scripts/recovery_panel.gd:219`<br>`game/scripts/recovery_panel.gd:714`<br>`game/scripts/research_notebook.gd:1822` | 選択肢（`_ready`） | なし |
| `recovery_panel.preheater.calculate` | アンモニアの量を計算する | `game/scripts/recovery_panel.gd:228`<br>`game/scripts/research_notebook.gd:1045` | ボタン（`_ready`） | なし |
| `recovery_panel.preheater.free_result` | 遊離のアンモニア %s g/L（±%s） | `game/scripts/recovery_panel.gd:715` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.fixed_result` | 結合のアンモニア %s g/L（±%s） | `game/scripts/recovery_panel.gd:715` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.heading` | 予熱部 | `game/scripts/location_study.gd:395`<br>`game/scripts/recovery_panel.gd:124` | ラベル・本文（`_build_preheater_controls`） | なし |
| `recovery_panel.preheater.description` | 石灰を入れる前に、液を蒸気で温めて、炭酸アンモニウムを追い出す段。 | `game/scripts/location_study.gd:396`<br>`game/scripts/recovery_panel.gd:125` | ラベル・本文（`_build_preheater_controls`） | なし |
| `recovery_panel.preheater.stages_label` | 予熱部の段数 {段数} | `game/scripts/recovery_panel.gd:126`<br>`game/scripts/recovery_panel.gd:628` | 表示文（`_ready`） | `{段数}` |
| `recovery_panel.preheater.none` | 予熱部なし | `game/scripts/recovery_panel.gd:627` | 表示文（`stages_line`） | なし |
| `recovery_panel.preheater.result_co2` | 予熱部で追い出した二酸化炭素：母液 1 kg あたり %s g（±%s） | `game/scripts/recovery_panel.gd:728` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.result_carbonate` | 石灰を入れる段の液の炭酸 %s g/L（±%s） | `game/scripts/recovery_panel.gd:729` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.result_limestone` | 製品 1 t あたりの石灰石 %s kg（±%s） | `game/scripts/recovery_panel.gd:730` | 表示文（`_render_liquor`） | `%s`, `%s` |
| `recovery_panel.preheater.result_recovery` | 回収率 %s%%（±%s） | `game/scripts/recovery_panel.gd:733` | 表示文（`_render_liquor`） | `%s`, `%%`, `%s` |
| `recovery_panel.preheater.prediction_estimate` | あなたの記録からの推定：製品 1 t あたりの石灰石 %s kg（±%s） | `game/scripts/recovery_panel.gd:346` | 表示文（`limestone_prediction_text`） | `%s`, `%s` ← `["%.1f" % float(view.limestone_kg_per_t), Uncertainty.number(float(view.standard_uncertainty))]` |
| `recovery_panel.preheater.prediction_unmeasured` | この構成の石灰石の量は、まだ測っていません。 | `game/scripts/recovery_panel.gd:349` | 表示文（`limestone_prediction_text`） | なし |
| `recovery_panel.preheater.claim_lab` | 母液のアンモニアには、石灰なしで出るものと、石灰を加えて初めて出るものがある | `game/scripts/recovery_panel.gd:670` | 入力欄の例示（`_sync_sample`） | なし |
| `recovery_panel.preheater.claim_pilot` | 石灰を入れる前に炭酸を追い出すと、石灰が少なくて済む | `game/scripts/recovery_panel.gd:670` | 入力欄の例示（`_sync_sample`） | なし |
| `recovery_panel.preheater.gas_wash_reagent` | 水酸化バリウム水溶液 | `game/scripts/research_notebook.gd:1822` | 表示文（`vessel_name`） | なし |
| `recovery_panel.preheater.error_lime_short` | 消石灰が足りません（残り %s g）。新しい試料で始めると、器具と試薬が初めの状態に戻ります。 | `game/scripts/recovery_panel.gd:749` | エラー表示（`error_text`） | `%s` ← `("` |
| `recovery_panel.preheater.error_boiler_short` | ボイラーの水が足りません。新しい試料で始めると、器具と試薬が初めの状態に戻ります。 | `game/scripts/recovery_panel.gd:751` | 表示文（`error_text`） | なし |
| `recovery_panel.lime_stage.heading` | 石灰の段 | `game/scripts/recovery_panel.gd:136` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.lime_stage.milk` | 石灰乳の濃さ（消石灰の質量の割合） {値}% | `game/scripts/recovery_panel.gd:137` | 表示文（`_ready`） | `{値}` |
| `recovery_panel.lime_stage.tanks` | 石灰の段の槽の数 {数} | `game/scripts/recovery_panel.gd:139` | 表示文（`_ready`） | `{数}` |
| `recovery_panel.lime_stage.time` | 石灰の段の滞留時間 {分} 分 | `game/scripts/recovery_panel.gd:141` | 表示文（`_ready`） | `{分}` |
| `recovery_panel.lime_stage.particles` | 消和した石灰の粒の大きさ（見積もり）：細かい粒 5 μm が 50%、中くらい 25 μm が 35%、粗い粒 125 μm が 15% | `game/scripts/recovery_panel.gd:143` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.lime_stage.guidance` | 消石灰の量を変えて運転し、回収率を比べると、入れた石灰がどれだけ働いているかを調べられます。 | `game/scripts/recovery_panel.gd:133` | ラベル・本文（`_ready`） | なし |
| `recovery_panel.lime_stage.unvalidated` | 石灰の溶け方は純水の値からの推算です。濃い母液では確かめていません。 | `game/scripts/recovery_panel.gd:297` | ラベル・本文（`_ready`） | なし |

## region

画面・部品：地域（3D 画面・調査・保存）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `region.modes.terrain` | 地形 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.modes.geology` | 地質 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.modes.water` | 水系 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.modes.resources` | 資源の調査 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.modes.cities` | 都市・需要 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.modes.environment` | 環境 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.environment_modes.water` | 川の塩化物 | `game/scripts/region.gd:17` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.environment_modes.air` | 空気の塩化水素 | `game/scripts/region.gd:17` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.environment_modes.land` | 処分場 | `game/scripts/region.gd:17` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.build_ui.label` | 地域 | `game/scripts/region.gd:79`<br>`game/scripts/region.gd:222` | 表示文（`_build_ui`） | なし |
| `region.build_ui.text` | 地域 | `game/scripts/region.gd:83`<br>`game/scripts/region.gd:214` | 表示文（`_build_ui`） | なし |
| `region.build_ui.text_2` | 地図 | `game/scripts/region.gd:83`<br>`game/scripts/region.gd:215` | 表示文（`_build_ui`） | なし |
| `region.build_ui.button` | 1 日進める | `game/scripts/region.gd:90` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_2` | 2 日進める | `game/scripts/region.gd:91` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_3` | 保存 | `game/scripts/region.gd:92` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_4` | 読込 | `game/scripts/region.gd:93` | ボタン（`_build_ui`） | なし |
| `region.build_ui.subtitle` | %s × %s km ／ %s | `game/scripts/region_workspace.gd:154` | 表示文（`subtitle`） | `%s`, `%s`, `%s` ← `[km, km, terrain]` |
| `region.subtitle.salt_basin` | 乾燥盆地 | `game/scripts/region_workspace.gd:151` | 表示文（`subtitle`） | なし |
| `region.subtitle.coastal_port` | 海に面した湾 | `game/scripts/region_workspace.gd:151` | 表示文（`subtitle`） | なし |
| `region.subtitle.coal_iron_hills` | 炭田と鉄鉱の丘陵 | `game/scripts/region_workspace.gd:151` | 表示文（`subtitle`） | なし |
| `region.subtitle.volcanic_field` | 火山のカルデラ | `game/scripts/region_workspace.gd:152` | 表示文（`subtitle`） | なし |
| `region.subtitle.alluvial_plain` | 大河の流れる平野 | `game/scripts/region_workspace.gd:152` | 表示文（`subtitle`） | なし |
| `region.subtitle.arid_plateau` | 乾燥した高原の盆地 | `game/scripts/region_workspace.gd:152` | 表示文（`subtitle`） | なし |
| `region.build_ui.button_5` | 地域全景 | `game/scripts/region.gd:111` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_6` | 塩湖施設へ | `game/scripts/region.gd:112` | ボタン（`_build_ui`） | なし |
| `region.build_ui.button_7` | 真上 | `game/scripts/region.gd:113` | ボタン（`_build_ui`） | なし |
| `region.build_ui.quality_button_text` | 軽量表示 | `game/scripts/region.gd:118` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.quality_button_tooltip_text` | 地形の細部を減らして軽くします。ブラウザ向けの設定です。世界の状態は変わりません。 | `game/scripts/region.gd:120` | ツールチップ（`_build_ui`） | なし |
| `region.build_ui.surface_tooltip_text` | 移動：WASD、または左・中ボタンのドラッグ　ズーム：ホイール<br>回転：Q/E、または右ボタンのドラッグ　傾き：PgUp・PgDn<br>地点の選択：クリック　施設画面を開く：塩湖施設の表示をクリック | `game/scripts/region.gd:149` | ツールチップ（`_build_ui`） | なし |
| `region.build_ui.panel` | 地点と調査 | `game/scripts/region.gd:156` | 表示文（`_build_ui`） | なし |
| `region.build_ui.button_8` | 試料を採取（%d 日） | `game/scripts/region.gd:165`<br>`game/scripts/region.gd:289` | ボタン（`_build_ui`） | `%d` ← `2` |
| `region.build_ui.button_9` | 塩湖施設を開く | `game/scripts/region.gd:169` | ボタン（`_build_ui`） | なし |
| `region.build_ui.label_2` | 凡例 | `game/scripts/region.gd:191` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.label_3` | △ 地理と気候は、この世界のために作った設定です。<br>地質は概略の地質図です。資源の量は示していません。調査の結果は、採取した地点だけのものです。 | `game/scripts/region.gd:198` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.status` | 地域の地点を選んで試料採取を指示できます。 | `game/scripts/region.gd:199` | ラベル・本文（`_build_ui`） | なし |
| `region.build_ui.label_4` | どの画面を見ていても、地域は同じ計算で毎日更新されます。地形の細部は表示だけの違いです。 | `game/scripts/region.gd:202` | ラベル・本文（`_build_ui`） | なし |
| `region.refresh.day_label_text` | 第 %d 日 | `game/scripts/incident_panel.gd:84`<br>`game/scripts/region.gd:250` | ラベル・本文（`_ready`） | `%d` ← `int(inc.get("day"` |
| `region.legend.extent` | %s km 四方 ／ 北は −Z 方向、東は +X 方向 | `game/scripts/region.gd:300` | 表示文（`legend_text`） | `%s` ← `RegionWorkspace.extent_km()` |
| `region.legend.salt_shore` | 白：塩湖の岸の析出帯（表示のみ） | `game/scripts/region.gd:302` | 表示文（`legend_text`） | なし |
| `region.legend.sand_shore` | 砂色：海岸の砂浜（表示のみ） | `game/scripts/region.gd:304` | 表示文（`legend_text`） | なし |
| `region.legend.water` | 青緑：湖・河道 | `game/scripts/region.gd:306` | 表示文（`legend_text`） | なし |
| `region.legend.sea` | 青：海 | `game/scripts/region.gd:308` | 表示文（`legend_text`） | なし |
| `region.legend.city` | 建物群：都市 | `game/scripts/region.gd:310` | 表示文（`legend_text`） | なし |
| `region.legend.facility` | 青緑の施設の表示：クリックで施設画面へ | `game/scripts/region.gd:313` | 表示文（`legend_text`） | なし |
| `region.legend.controls` | 移動：WASD またはドラッグ<br>ズーム：ホイール<br>回転：右ドラッグまたは Q/E<br>傾き：PgUp・PgDn | `game/scripts/region.gd:314` | 表示文（`legend_text`） | なし |
| `region.refresh.pending_text` | 採取・分析中 #%d<br>完了予定：第 %d 日（あと %d 日）<br> | `game/scripts/region.gd:286` | 表示文（`refresh`） | `%d`, `%d`, `%d` ← `[item.id,int(item.due_day) + (1 if SandboxWorkspace.active else 0),int(item.due_day)-int(dto.day)]` |
| `region.result.text` | この操作はいまはできません。 | `game/scripts/mine_panel.gd:217`<br>`game/scripts/petroleum_panel.gd:130`<br>`game/scripts/region.gd:333`<br>`game/scripts/transport_panel.gd:399`<br>`game/scripts/works_panel.gd:1366` | エラー表示（`error_text`） | なし |
| `region.survey.text` | 東 %.2f km・南 %.2f km の地点で試料を採取します。結果は 2 日後に届きます。 | `game/scripts/region.gd:346` | 操作結果の表示（`survey`） | `%.2f`, `%.2f` ← `[at.x / 1000.0, at.y / 1000.0]` |
| `region.survey.remote_text` | 東 %.2f km・南 %.2f km の地点で試料を採取します。試料を中央研究所へ送って分析するため、結果は第 %d 日に届きます。 | `game/scripts/region.gd:344` | 操作結果の表示（`survey`） | `%.2f`, `%.2f`, `%d` ← `[at.x / 1000.0, at.y / 1000.0, int(result.due_day) + 1]` |
| `region.advance.text` | %d 日進めました。水収支と調査を更新しました。 | `game/scripts/region.gd:352`<br>`game/scripts/region.gd:357` | 表示文（`advance`） | `%d` ← `days` |
| `region.save_world.text` | 保存しました（第 %d 日）。 | `game/scripts/region.gd:360` | 操作結果の表示（`save_world`） | `%d` ← `int(SandboxWorkspace.state().day))` |
| `region.save_world.text_2` | 地域・調査・採取した試料を保存しました。実験と施設の保存とは別の枠です。 | `game/scripts/region.gd:360` | 操作結果の表示（`save_world`） | なし |
| `region.load_world.text` | 第 %d 日の保存から再開しました。 | `game/scripts/region.gd:366` | 操作結果の表示（`load_world`） | `%d` ← `int(SandboxWorkspace.state().day))` |
| `region.load_world.text_2` | 地域と調査を保存した状態に戻しました。 | `game/scripts/region.gd:366` | 操作結果の表示（`load_world`） | なし |
| `region.modes.transport` | 交通 | `game/scripts/region.gd:13` | 表示文（`MODES`） | なし |
| `region.environment_modes.air_so2` | 空気の二酸化硫黄 | `game/scripts/region.gd:17` | 表示文（`ENVIRONMENT_MODES`） | なし |
| `region.environment_modes.air_no2` | 空気の二酸化窒素 | `game/scripts/region.gd:17` | 表示文（`ENVIRONMENT_MODES`） | なし |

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
| `region_map.legend_text.text` | 処分場の堆積量（kg）<br> | `game/scripts/region_map.gd:153` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_2` | 地質区分（この世界のために作った地質）<br>砂白：蒸発岩 ／ 緑灰：沖積層 ／ 青灰：炭酸塩岩の丘<br>暗褐：夾炭堆積層 ／ 黄褐：砂岩 ／ 紫灰：火山岩<br>岩石の種類から、鉱床の品位や埋蔵量は分かりません。 | `game/scripts/region_map.gd:155` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_3` | 青：湖・河道 ／ 矢印：下流の向き<br>湖岸は、地形の標高と現在の湖面から補って描いています。<br>流量は河口での合計です。河道の区間ごとの流量は、ここでは計算していません。 | `game/scripts/region_map.gd:157` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_4` | 灰：未調査 ／ ●：観測報告 ／ ◇：調査予定<br>◇（緑の枠）：採掘所<br>試料の分析は、採取した点だけのものです（半径 0 m）。周囲には広げて当てはめません。<br>「値 ± 絶対不確かさ」の ± は区間の幅で、統計的な信頼区間ではありません。<br>鉱床の全量や深さは、測った報告がなければ分かりません。 | `game/scripts/region_map.gd:161` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_5` | ○：都市 ／ □：研究拠点 ／ ◇：設備<br>塩湖施設：地域のパイロット区画。クリックすると施設画面を開きます。<br>人口と需要は、ゲームのために設定した値です。需要は kg/日で表示します。<br>この地図には、需要の充足・工程の生産・輸送は含めていません。 | `game/scripts/region_map.gd:163` | 表示文（`legend_text`） | なし |
| `region_map.legend_text.text_6` | 標高 %.0f〜%.0f m ／ 明：高地、暗：低地<br>標高による色分けと陰影です（陰影だけ高さを強調しています）。<br>青：水系 ／ ○：都市 ／ □：研究拠点 ／ ◇：設備<br>格子の目盛りは地域内の距離（km）です。地図をクリックすると地点を選べます。 | `game/scripts/region_map.gd:167` | 表示文（`legend_text`） | `%.0f`, `%.0f` ← `[_minimum, _maximum]` |
| `region_map.location_text.text` | 地域データがありません。 | `game/scripts/region_map.gd:172` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_2` | 地域の範囲外です。 | `game/scripts/region_map.gd:175` | 表示文（`location_text`） | なし |
| `region_map.location_text.lines` | 東 %.2f km ／ 南 %.2f km | `game/scripts/region_map.gd:176` | 表示文（`location_text`） | `%.2f`, `%.2f` ← `[pos.x / 1000.0, pos.y / 1000.0]` |
| `region_map.location_text.text_3` | この地点の推定値はありません。 | `game/scripts/region_map.gd:180` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_4` | 未調査：この地点の資源測定値はありません。 | `game/scripts/region_map.gd:187` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_5` | 灰色は、資源がないという意味ではありません。 | `game/scripts/region_map.gd:188` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_6` | 調査予定（結果はまだありません） | `game/scripts/region_map.gd:193` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_7` | 地表の標高 %.1f m（周囲の地形データからの補間値） | `game/scripts/region_map.gd:196` | 表示文（`location_text`） | `%.1f` ← `height)` |
| `region_map.location_text.text_8` | 地質区分： | `game/scripts/region_map.gd:198` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_9` | 地質の表示です。資源の量や品位を測ったものではありません。 | `game/scripts/region_map.gd:199` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_10` | 湖面 %.1f m ／ 地形から求めた水深 約 %.1f m | `game/scripts/region_map.gd:202` | 表示文（`location_text`） | `%.1f`, `%.1f` ← `[_lake_level, _lake_level - height]` |
| `region_map.location_text.text_11` | 湖面より高い地形です。河道の水深は、ここでは扱っていません。 | `game/scripts/region_map.gd:204` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_12` | 河道の矢印は下流の向きです。区間ごとの流量は、ここでは計算していません。 | `game/scripts/region_map.gd:205` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_13` | 研究拠点 #%s ／ %s | `game/scripts/region_map.gd:212` | 表示文（`location_text`） | `%s`, `%s` ← `[str(site.get("id", "—")), str(SITE_NAMES.get(site.get("kind", ""),tr("region_map.location_text.text_14")))]` |
| `region_map.location_text.text_14` | 研究拠点 | `game/scripts/region_map.gd:212` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_15` | 設備（工程の操作は「施設」の画面で行います） | `game/scripts/region_map.gd:216` | 表示文（`location_text`） | なし |
| `region_map.location_text.text_16` | 塩湖施設 ／ パイロットプラント | `game/scripts/region_map.gd:218` | 表示文（`location_text`） | なし |
| `region_map.geology_name.text` | 区分データなし | `game/scripts/region_map.gd:325` | 表示文（`_geology_name`） | なし |
| `region_map.draw.legend` | 地域データを待っています。 | `game/scripts/region_map.gd:366` | 表示文（`_draw`） | なし |
| `region_map.draw_settlements.label` | 塩湖施設 | `game/scripts/region_map.gd:439` | ラベル・本文（`_draw_settlements`） | なし |
| `region_map.draw_settlements.label_2` | 都市 #%s | `game/scripts/region_map.gd:447` | 表示文（`_draw_settlements`） | `%s` ← `str(city.get("id"` |
| `region_map.draw_settlements.text` |   %s 人 | `game/scripts/region_map.gd:449` | 表示文（`_draw_settlements`） | `%s` ← `Bar.grouped(str(int(city.get("population"` |
| `region_map.draw_settlements.label_3` | 研究拠点 #%s | `game/scripts/region_map.gd:461` | ラベル・本文（`_draw_settlements`） | `%s` ← `str(site.get("id"` |
| `region_map.draw_settlements.label_4` | 設備 | `game/scripts/region_map.gd:469` | ラベル・本文（`_draw_settlements`） | なし |
| `region_map.draw_settlements.label_5` | 工場 ·  | `game/scripts/region_map.gd:474` | ラベル・本文（`_draw_settlements`） | なし |
| `region_map.draw_reports.label` | 報告 #%s ／ 半径 %s m | `game/scripts/region_map.gd:494` | 表示文（`_draw_reports`） | `%s`, `%s` ← `[str(report.get("id", "—")), _number(radius)]` |
| `region_map.draw_reports.label_2` | 調査予定 | `game/scripts/region_map.gd:503` | ラベル・本文（`_draw_reports`） | なし |
| `region_map.draw_frame.legend` | 東 → ／ 南 ↓ | `game/scripts/region_map.gd:918` | 表示文（`_draw_frame`） | なし |
| `region_map.report_text.lines` | 報告 #%s ／ 第 %s 日 ／ 観測範囲：半径 %s m | `game/scripts/region_map.gd:1141` | 表示文（`_report_text`） | `%s`, `%s`, `%s` ← `[ 		str(report.get("id", "—")), str(report.get("day", 0)), _number(float(report.get("radius_m", 0.0)))]` |
| `region_map.report_text.text` | 採取・計測点：東 %.2f km ／ 南 %.2f km | `game/scripts/region_map.gd:1143` | 表示文（`_report_text`） | `%.2f`, `%.2f` ← `[center.x / 1000.0, center.y / 1000.0]` |
| `region_map.report_text.text_2` | ± は絶対不確かさの区間幅です。周囲の資源量や深さには広げて当てはめません。 | `game/scripts/region_map.gd:1147` | 表示文（`_report_text`） | なし |
| `region_map.measurement_text.property` | 測定値 | `game/scripts/region_map.gd:1152` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.mass_fraction_ppm` | 試料の質量分率 | `game/scripts/region_map.gd:1155`<br>`game/scripts/region_map.gd:1160` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.bulk_salt_mg_per_water_liter` | 塩類の総量 | `game/scripts/region_map.gd:1155`<br>`game/scripts/region_map.gd:1157` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.depth_mm` | 深さの推定 | `game/scripts/region_map.gd:1156`<br>`game/scripts/region_map.gd:1159` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.resource_mass_grams` | 資源量の推定 | `game/scripts/region_map.gd:1156`<br>`game/scripts/region_map.gd:1158` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.elevation_mm` | 標高 | `game/scripts/region_map.gd:1156`<br>`game/scripts/region_map.gd:1159` | 表示文（`_measurement_text`） | なし |
| `region_map.measurement_text.unit` | mg/L 溶媒水 | `game/scripts/region_map.gd:1164` | 表示文（`_measurement_text`） | なし |
| `region_map.city_text.lines` | 都市 #%s ／ 人口 %s 人 | `game/scripts/region_map.gd:1170` | 表示文（`_city_text`） | `%s`, `%s` ← `[str(city.get("id", "—")), Bar.grouped(str(int(city.get("population", 0))))]` |
| `region_map.city_text.text` | %s の需要：%s kg/日 | `game/scripts/region_map.gd:1175` | 表示文（`_city_text`） | `%s`, `%s` ← `[Formula.format_formula(str(formula),0), Bar.mass_number(float(demand[formula]` |
| `region_map.number.text` | 不明 | `game/scripts/region_map.gd:1181` | 表示文（`_number`） | なし |
| `region_map.environment_text.text` | 塩湖（天然の鹹水） | `game/scripts/region_map.gd:1223` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_2` | 塩化物は推定できません（この地点には川や湖がありません）。 | `game/scripts/region_map.gd:1225` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_3` | 塩化物 %s mg/L（天然の塩湖のため、飲み水の目安は適用しません） | `game/scripts/region_map.gd:1227` | 表示文（`environment_text`） | `%s` ← `_number(float(chloride)))` |
| `region_map.environment_text.text_4` | 塩化物 %s mg/L（目安 250 mg/L） | `game/scripts/region_map.gd:1228` | 表示文（`environment_text`） | `%s` ← `_number(float(chloride)))` |
| `region_map.environment_text.text_5` | pH は推定できません（この水は、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:1230` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_6` | 目安を超えています。 | `game/scripts/region_map.gd:1231`<br>`game/scripts/region_map.gd:1235`<br>`game/scripts/region_map.gd:1243` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_7` | 塩化水素 %s µg/m³（目安 20 µg/m³） | `game/scripts/region_map.gd:1234` | 表示文（`environment_text`） | `%s` ← `_number(float(hcl))` |
| `region_map.environment_text.text_8` | 塩化水素は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:1234` | 表示文（`environment_text`） | なし |
| `region_map.environment_text.text_9` | 処分場の堆積 %s kg | `game/scripts/region_map.gd:1245` | 表示文（`environment_text`） | `%s` ← `Bar.mass_number(float(point.get("mass_kg"` |
| `region_map.draw_water_legend.legend` | 川の塩化物（mg/L） | `game/scripts/region_map.gd:1314` | 表示文（`_draw_water_legend`） | なし |
| `region_map.environment_text.so2` | 二酸化硫黄 %s µg/m³（目安 %s） | `game/scripts/region_map.gd:10` | 表示文 | `%s`, `%s` |
| `region_map.environment_text.no2` | 二酸化窒素 %s µg/m³（目安 %s） | `game/scripts/region_map.gd:10` | 表示文 | `%s`, `%s` |
| `region_map.environment_text.so2_unavailable` | 二酸化硫黄は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:10` | 表示文 | なし |
| `region_map.environment_text.no2_unavailable` | 二酸化窒素は推定できません（排出源から遠いか、簡略化した計算の対象外です）。 | `game/scripts/region_map.gd:10` | 表示文 | なし |

## region_workspace

画面・部品：地域の保存・読込（エラー表示）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `region_workspace.accept.last_error` | この操作はいまはできません。 | `game/scripts/region_workspace.gd:30` | エラー表示（`accept`） | なし |
| `region_workspace.save_world.message` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/region_workspace.gd:169` | エラー表示（`save_world`） | なし |
| `region_workspace.save_world.message_2` | 保存ファイルを開けませんでした。保存先の空き容量と書き込み権限を確かめてください。 | `game/scripts/region_workspace.gd:171` | エラー表示（`save_world`） | なし |
| `region_workspace.save_world.message_3` | 保存ファイルに書き込めませんでした。保存先の空き容量を確かめてください。 | `game/scripts/region_workspace.gd:176` | エラー表示（`save_world`） | なし |
| `region_workspace.save_world.message_4` | 保存ファイルを更新できませんでした。保存先の書き込み権限を確かめてください。 | `game/scripts/region_workspace.gd:178` | エラー表示（`save_world`） | なし |
| `region_workspace.load_world.message` | 地域の保存データがありません。 | `game/scripts/region_workspace.gd:186` | エラー表示（`load_world`） | なし |
| `region_workspace.load_world.message_2` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/region_workspace.gd:187` | エラー表示（`load_world`） | なし |
| `region_workspace.screen_title` | %s（%s） | `game/scripts/region_workspace.gd:163` | 表示文（`screen_title`） | `%s`, `%s` ← `[name, region_name()]` |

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
| `regional_inventory.ready.label` | 工場 | `game/scripts/regional_inventory.gd:112`<br>`game/scripts/research_notebook.gd:1818` | ラベル・本文（`_ready`） | なし |
| `regional_inventory.ready.label_2` | 倉庫 | `game/scripts/regional_inventory.gd:118` | ラベル・本文（`_ready`） | なし |
| `regional_inventory.refresh.running` | 運転中 | `game/scripts/mine_panel.gd:27`<br>`game/scripts/petroleum_panel.gd:22`<br>`game/scripts/regional_inventory.gd:38` | 表示文 | なし |
| `regional_inventory.refresh.waiting` | 原料待ち | `game/scripts/regional_inventory.gd:38` | 表示文 | なし |
| `regional_inventory.refresh.label` | 東 %.2f km・南 %.2f km | `game/scripts/regional_inventory.gd:165`<br>`game/scripts/works_panel.gd:1907` | ラベル・本文（`refresh`） | `%.2f`, `%.2f` ← `[float(factory.get("x_m", 0))/1000.0, float(factory.get("z_m", 0))/1000.0]` |
| `regional_inventory.refresh.label_2` | 製品 %s %s/日 | `game/scripts/regional_inventory.gd:182` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[Formula.format_formula(str(factory.get("component", "Na2CO3")), 0), quantity(float(factory.get("product_kg_per_day", 0)))]` |
| `regional_inventory.refresh.label_3` | 原料 %s %s/日 | `game/scripts/regional_inventory.gd:242` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[stream_name(stream), quantity(float(stream.get("kg_per_day", 0)))]` |
| `regional_inventory.refresh.label_4` | 排出 %s %s/日 | `game/scripts/regional_inventory.gd:245` | ラベル・本文（`refresh`） | `%s`, `%s` ← `[stream_name(stream, multi_phases.has(species_key)), quantity(float(stream.get("kg_per_day", 0)))]` |
| `regional_inventory.refresh.label_5` | アンモニア回収の運転条件 | `game/scripts/regional_inventory.gd:257` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.label_6` | 消石灰：化学量論量の %.2f 倍<br>温度：%.1f ℃<br>%s | `game/scripts/regional_inventory.gd:258` | ラベル・本文（`refresh`） | `%.2f`, `%.1f`, `%s` ← `[float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else tr("regional_inventory.refresh.label_7") % int(conditions.stages))]` |
| `regional_inventory.refresh.label_7` | <br>段数 %d | `game/scripts/regional_inventory.gd:258` | ラベル・本文（`refresh`） | `%d` ← `[float(conditions.lime_stoichiometric_ratio), float(conditions.temperature_k)-273.15, ContactorPicker.design_text(conditions.get("contactor")) + ("" if conditions.get("contactor") is Dictionary else tr("regional_inventory.refresh.label_7") % int(conditions.stages))]` |
| `regional_inventory.refresh.label_8` | アンモニアの吸収<br> | `game/scripts/regional_inventory.gd:259` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.label_9` | 運転費 %s/日 | `game/scripts/regional_inventory.gd:261` | ラベル・本文（`refresh`） | `%s` ← `Bar.money(int(factory.get("operating_cost_per_day"` |
| `regional_inventory.refresh.label_10` | %s が届いていません（%d 日間）。道路と調達先を確かめてください。 | `game/scripts/regional_inventory.gd:40`<br>`game/scripts/regional_inventory.gd:1674`<br>`game/scripts/regional_inventory.gd:1693`<br>`game/scripts/regional_inventory.gd:1694` | 表示文 | `%s`, `%d` |
| `regional_inventory.refresh.label_11` | 倉庫は空です。 | `game/scripts/regional_inventory.gd:279` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.label_12` | 品目       量       品質 | `game/scripts/regional_inventory.gd:281` | ラベル・本文（`refresh`） | なし |
| `regional_inventory.refresh.text` | 品質：まだ測っていません | `game/scripts/regional_inventory.gd:285` | 表示文（`refresh`） | なし |
| `regional_inventory.refresh.button` | 市場で売る | `game/scripts/regional_inventory.gd:295`<br>`game/scripts/regional_inventory.gd:336`<br>`game/scripts/regional_inventory.gd:342`<br>`game/scripts/regional_inventory.gd:348`<br>`game/scripts/regional_inventory.gd:355`<br>`game/scripts/regional_inventory.gd:361`<br>`game/scripts/regional_inventory.gd:365`<br>`game/scripts/regional_inventory.gd:370`<br>`game/scripts/regional_inventory.gd:379`<br>`game/scripts/regional_inventory.gd:385`<br>`game/scripts/regional_inventory.gd:390`<br>`game/scripts/regional_inventory.gd:396`<br>`game/scripts/regional_inventory.gd:680`<br>`game/scripts/regional_inventory.gd:695`<br>`game/scripts/regional_inventory.gd:912`<br>`game/scripts/regional_inventory.gd:926`<br>`game/scripts/regional_inventory.gd:977`<br>`game/scripts/regional_inventory.gd:992`<br>`game/scripts/regional_inventory.gd:1048`<br>`game/scripts/regional_inventory.gd:1066`<br>`game/scripts/regional_inventory.gd:1100`<br>`game/scripts/regional_inventory.gd:1123`<br>`game/scripts/regional_inventory.gd:1154`<br>`game/scripts/regional_inventory.gd:1168`<br>`game/scripts/regional_inventory.gd:1284`<br>`game/scripts/regional_inventory.gd:1302`<br>`game/scripts/regional_inventory.gd:1337`<br>`game/scripts/regional_inventory.gd:1357`<br>`game/scripts/regional_inventory.gd:1383`<br>`game/scripts/regional_inventory.gd:1399`<br>`game/scripts/regional_inventory.gd:1550`<br>`game/scripts/regional_inventory.gd:1579`<br>`game/scripts/regional_inventory.gd:1757`<br>`game/scripts/regional_inventory.gd:1761` | ボタン（`refresh`） | なし |
| `regional_inventory.refresh.button_2` | 輸出商に売る | `game/scripts/regional_inventory.gd:298`<br>`game/scripts/regional_inventory.gd:1628`<br>`game/scripts/regional_inventory.gd:1645` | ボタン（`refresh`） | なし |
| `regional_inventory.refresh.status_text` | %s %s を市場で売りました（%s）。 | `game/scripts/regional_inventory.gd:421`<br>`game/scripts/regional_inventory.gd:702`<br>`game/scripts/regional_inventory.gd:933`<br>`game/scripts/regional_inventory.gd:999`<br>`game/scripts/regional_inventory.gd:1072`<br>`game/scripts/regional_inventory.gd:1129`<br>`game/scripts/regional_inventory.gd:1174`<br>`game/scripts/regional_inventory.gd:1308`<br>`game/scripts/regional_inventory.gd:1363`<br>`game/scripts/regional_inventory.gd:1405`<br>`game/scripts/regional_inventory.gd:1585` | 操作結果の表示（`refresh`） | `%s`, `%s`, `%s` ← `[component_name(str(receipt.component)), quantity(float(receipt.mass_kg)), Bar.money(int(receipt.amount))]` |
| `regional_inventory.refresh.status_text_2` | %s %s を輸出商に %s 銀で売りました。 | `game/scripts/regional_inventory.gd:425` | 操作結果の表示（`refresh`） | `%s`, `%s`, `%s` ← `[component_name(str(export_receipt.component)), quantity(float(export_receipt.mass_kg)), Bar.grouped(str(int(export_receipt.amount)))]` |
| `regional_inventory.sell_export.dialog_dialog_text` | %s %s を輸出商に売ります。買い取り価格は %s 銀/kg。 | `game/scripts/regional_inventory.gd:1636` | ラベル・本文（`sell_export`） | `%s`, `%s`, `%s` ← `[Formula.format_formula(str(quote.component), 0), quantity(float(quote.mass_kg.value)), export_price_text(float(quote.base_price_per_kg))]` |
| `regional_inventory.sell_export.market_comparison` | 同じロットを地域の市場で売ると %s 銀（1 kg あたり %s 銀） | `game/scripts/regional_inventory.gd:1641` | ラベル・本文（`sell_export`） | `%s`, `%s` ← `[Bar.grouped(str(int(market.amount))), export_price_text(market_price_per_kg(market))]` |
| `regional_inventory.sell_export.lot_too_large` | この量では、運賃が遠くの市場での値段を上回ります。量を減らせば買い取れます。 | `game/scripts/regional_inventory.gd:1617` | 表示文（`export_refusal_text`） | なし |
| `regional_inventory.soda_market.incumbents_title` | 在来の生産者（ソーダ灰） | `game/scripts/regional_inventory.gd:468` | ラベル・本文（`soda_market_rows`） | なし |
| `regional_inventory.pig_iron_market.incumbents_title` | 在来の生産者（銑鉄） | `game/scripts/regional_inventory.gd:762` | ラベル・本文（`pig_iron_market_rows`） | なし |
| `regional_inventory.soda_market.incumbents` | 前日の在来の生産 %s kg（能力の %d%%） | `game/scripts/regional_inventory.gd:473`<br>`game/scripts/regional_inventory.gd:508`<br>`game/scripts/regional_inventory.gd:541`<br>`game/scripts/regional_inventory.gd:766`<br>`game/scripts/regional_inventory.gd:787`<br>`game/scripts/regional_inventory.gd:808`<br>`game/scripts/regional_inventory.gd:830`<br>`game/scripts/regional_inventory.gd:954`<br>`game/scripts/regional_inventory.gd:1020`<br>`game/scripts/regional_inventory.gd:1241`<br>`game/scripts/regional_inventory.gd:1470` | ラベル・本文（`soda_market_rows`） | `%s`, `%d`, `%%` ← `[Bar.mass_number(float(incumbents)), share]` |
| `regional_inventory.soda_market.note_day` | 同じ日にたくさん売るほど、1 kg あたりの代金は下がります。値段は日がたつと戻ります。 | `game/scripts/regional_inventory.gd:476`<br>`game/scripts/regional_inventory.gd:521`<br>`game/scripts/regional_inventory.gd:548`<br>`game/scripts/regional_inventory.gd:769`<br>`game/scripts/regional_inventory.gd:790`<br>`game/scripts/regional_inventory.gd:811`<br>`game/scripts/regional_inventory.gd:833`<br>`game/scripts/regional_inventory.gd:957`<br>`game/scripts/regional_inventory.gd:1023`<br>`game/scripts/regional_inventory.gd:1244`<br>`game/scripts/regional_inventory.gd:1473` | 表示文（`soda_market_rows`） | なし |
| `regional_inventory.soda_market.note_incumbents` | 値段が下がると、費用の高い在来の生産者から作るのをやめます。 | `game/scripts/regional_inventory.gd:476`<br>`game/scripts/regional_inventory.gd:521`<br>`game/scripts/regional_inventory.gd:548`<br>`game/scripts/regional_inventory.gd:769`<br>`game/scripts/regional_inventory.gd:790`<br>`game/scripts/regional_inventory.gd:811`<br>`game/scripts/regional_inventory.gd:833`<br>`game/scripts/regional_inventory.gd:1023`<br>`game/scripts/regional_inventory.gd:1244`<br>`game/scripts/regional_inventory.gd:1473` | 表示文（`soda_market_rows`） | なし |
| `regional_inventory.soda_market.remote` | 遠隔の市場の今日の取引 %s kg | `game/scripts/regional_inventory.gd:481` | ラベル・本文（`soda_market_rows`） | `%s` ← `Bar.mass_number(float(remote))` |
| `regional_inventory.soda_market.note_remote` | ほかの港からの輸出も、遠隔の市場の値段を下げます。 | `game/scripts/regional_inventory.gd:484` | ラベル・本文（`soda_market_rows`） | なし |
| `regional_inventory.market_item.sulfuric_acid` | 硫酸 | `game/scripts/regional_inventory.gd:1785` | 表示文（`component_name`） | なし |
| `regional_inventory.market_item.ammonia` | アンモニア | `game/scripts/regional_inventory.gd:1787` | 表示文（`component_name`） | なし |
| `regional_inventory.sulfuric_acid_market.incumbents_title` | 在来の生産者（硫酸） | `game/scripts/regional_inventory.gd:504` | ラベル・本文（`merchant_market_rows`） | なし |
| `regional_inventory.ammonia_market.incumbents_title` | 在来の生産者（アンモニア） | `game/scripts/regional_inventory.gd:504` | ラベル・本文（`merchant_market_rows`） | なし |
| `regional_inventory.sulfuric_acid_market.outside` | 外からの硫酸（緑礬法）%s 銀/kg | `game/scripts/regional_inventory.gd:511` | 表示文（`merchant_market_rows`） | `%s` |
| `regional_inventory.ammonia_market.outside` | 輸入の硇砂 %s 銀/kg（NH₃ として） | `game/scripts/regional_inventory.gd:511` | 表示文（`merchant_market_rows`） | `%s` |
| `regional_inventory.chemical_market.outside_cap` | 今年の残り %s t（年 %s t まで） | `game/scripts/regional_inventory.gd:517` | 表示文（`merchant_market_rows`） | `%s`, `%s` ← `[WorksPanel.tonnes(rem_t), WorksPanel.tonnes(cap_t)]` |
| `regional_inventory.sulfuric_acid_market.note_outside` | 在来の生産者の能力を超えて買うと、外からの高い品を買うことになります。 | `game/scripts/regional_inventory.gd:521`<br>`game/scripts/regional_inventory.gd:548` | 表示文（`merchant_market_rows`） | なし |
| `regional_inventory.merchant_average.sulfuric_acid` | 買った硫酸の平均 %s 銀/kg（外からの分 %s %%） | `game/scripts/regional_inventory.gd:747` | 表示文（`merchant_average_lines`） | `%s`, `%s`, `%%` |
| `regional_inventory.merchant_average.ammonia` | 買ったアンモニアの平均 %s 銀/kg（外からの分 %s %%） | `game/scripts/regional_inventory.gd:748` | 表示文（`merchant_average_lines`） | `%s`, `%s`, `%%` |
| `regional_inventory.sell_export.button` | 閉じる | `game/scripts/regional_inventory.gd:696`<br>`game/scripts/regional_inventory.gd:927`<br>`game/scripts/regional_inventory.gd:993`<br>`game/scripts/regional_inventory.gd:1067`<br>`game/scripts/regional_inventory.gd:1124`<br>`game/scripts/regional_inventory.gd:1169`<br>`game/scripts/regional_inventory.gd:1303`<br>`game/scripts/regional_inventory.gd:1358`<br>`game/scripts/regional_inventory.gd:1400`<br>`game/scripts/regional_inventory.gd:1580`<br>`game/scripts/regional_inventory.gd:1646`<br>`game/scripts/regional_inventory.gd:1762` | ラベル・本文（`nitric_sale_dialog`） | なし |
| `regional_inventory.sell_market.text` | この操作はいまはできません。 | `game/scripts/regional_inventory.gd:1718`<br>`game/scripts/regional_inventory.gd:1753`<br>`game/scripts/regional_inventory.gd:1766` | エラー表示（`confirm_factory_command`） | なし |
| `regional_inventory.sell_market.dialog_dialog_text` | %s %s を %s の市場で売ります。推定価格は %s（純度 %s）。運ぶのに %d 日かかります。 | `game/scripts/regional_inventory.gd:1760` | 確認ダイアログの本文（`sell_market`） | `%s`, `%s`, `%s`, `%s`, `%s`, `%d` ← `[component_name(str(quote.component)), quantity(float(quote.mass_kg.value)), RegionWorkspace.city_name(shown_region()), Bar.money(int(quote.amount)), "%.2f%%" % (float(quote.purity.value)*100), int(quote.transport_days)]` |
| `regional_inventory.method_name.text` | アンモニア法 | `game/scripts/regional_inventory.gd:1803` | 表示文（`method_name`） | なし |
| `regional_inventory.method_name.text_2` | 硫酸塩法 | `game/scripts/regional_inventory.gd:1803` | 表示文（`method_name`） | なし |
| `regional_inventory.acid` | 硫酸（%s%%） | `game/scripts/regional_inventory.gd:2038` | 表示文（`acid_text`） | `%s`, `%%` ← `("` |
| `regional_inventory.nitre` | 硝石 | `game/scripts/mine_panel.gd:19`<br>`game/scripts/regional_inventory.gd:1982` | 表示文 | なし |
| `regional_inventory.cinder` | 焼鉱（酸化鉄） | `game/scripts/regional_inventory.gd:89` | 表示文 | なし |
| `regional_inventory.lead_conditions` | 鉛室の運転条件：室の容積 %s m³ ／ 室の温度 %s ℃ ／ 硝石 硫黄 100 に対して %s | `game/scripts/regional_inventory.gd:2049` | 表示文（`lead_chamber_lines`） | `%s`, `%s`, `%s` ← `["%.1f" % float(work.chamber_volume_m3), "%.1f" % (float(conditions.chamber_temperature_k) - 273.15), "%.2f" % float(conditions.nitre_per_100_sulfur)]` |
| `regional_inventory.lead_actual` | 実績の硫酸になった割合 %s%%（第 %d 日〜第 %d 日） | `game/scripts/regional_inventory.gd:2063` | 表示文（`lead_chamber_lines`） | `%s`, `%%`, `%d`, `%d` ← `["%.1f" % (total / count * 100.0), first_day, last_day]` |
| `regional_inventory.lead_actual_none` | 実績の硫酸になった割合：まだ運転の記録がありません | `game/scripts/regional_inventory.gd:2061` | 表示文（`lead_chamber_lines`） | なし |
| `regional_inventory.purification.lime` | 精製に使った石灰 {量}/日 | `game/scripts/regional_inventory.gd:1952` | 表示文（`purification_lines`） | `{量}` |
| `regional_inventory.purification.soda` | 精製に回したソーダ灰 {量}/日 | `game/scripts/regional_inventory.gd:1953` | 表示文（`purification_lines`） | `{量}` |
| `regional_inventory.purification.sludge` | 精製の泥 {量}/日 | `game/scripts/regional_inventory.gd:1954` | 表示文（`purification_lines`） | `{量}` |
| `regional_inventory.purification.none` | 鹹水を精製していません。 | `game/scripts/regional_inventory.gd:1946` | 表示文（`purification_lines`） | なし |
| `regional_inventory.refresh.trace_streams` | 微量の成分（0.01 kg/日 未満）：%d 種 | `game/scripts/regional_inventory.gd:248` | ラベル・本文（`refresh`） | `%d` ← `trace_count` |
| `regional_inventory.species.h2o` | 水（H₂O） | `game/scripts/regional_inventory.gd:47` | 表示文 | なし |
| `regional_inventory.species.co2` | 二酸化炭素（CO₂） | `game/scripts/regional_inventory.gd:48` | 表示文 | なし |
| `regional_inventory.species.nh3` | アンモニア（NH₃） | `game/scripts/regional_inventory.gd:49` | 表示文 | なし |
| `regional_inventory.species.hcl` | 塩化水素（HCl） | `game/scripts/regional_inventory.gd:50` | 表示文 | なし |
| `regional_inventory.species.nacl` | 塩化ナトリウム（NaCl） | `game/scripts/regional_inventory.gd:51` | 表示文 | なし |
| `regional_inventory.species.cacl2` | 塩化カルシウム（CaCl₂） | `game/scripts/regional_inventory.gd:52` | 表示文 | なし |
| `regional_inventory.species.mgcl2` | 塩化マグネシウム（MgCl₂） | `game/scripts/regional_inventory.gd:53` | 表示文 | なし |
| `regional_inventory.species.nh4cl` | 塩化アンモニウム（NH₄Cl） | `game/scripts/regional_inventory.gd:54` | 表示文 | なし |
| `regional_inventory.species.kcl` | 塩化カリウム（KCl） | `game/scripts/regional_inventory.gd:55` | 表示文 | なし |
| `regional_inventory.species.na2co3` | 炭酸ナトリウム（Na₂CO₃） | `game/scripts/regional_inventory.gd:56` | 表示文 | なし |
| `regional_inventory.species.nahco3` | 炭酸水素ナトリウム（NaHCO₃） | `game/scripts/regional_inventory.gd:57` | 表示文 | なし |
| `regional_inventory.species.caco3` | 炭酸カルシウム（CaCO₃） | `game/scripts/regional_inventory.gd:58` | 表示文 | なし |
| `regional_inventory.species.mgco3` | 炭酸マグネシウム（MgCO₃） | `game/scripts/regional_inventory.gd:59` | 表示文 | なし |
| `regional_inventory.species.ca_oh_2` | 水酸化カルシウム（Ca(OH)₂） | `game/scripts/regional_inventory.gd:60` | 表示文 | なし |
| `regional_inventory.species.mg_oh_2` | 水酸化マグネシウム（Mg(OH)₂） | `game/scripts/regional_inventory.gd:61` | 表示文 | なし |
| `regional_inventory.species.cao` | 酸化カルシウム（CaO） | `game/scripts/regional_inventory.gd:62` | 表示文 | なし |
| `regional_inventory.species.caso4` | 硫酸カルシウム（CaSO₄） | `game/scripts/regional_inventory.gd:63` | 表示文 | なし |
| `regional_inventory.species.na2so4` | 硫酸ナトリウム（Na₂SO₄） | `game/scripts/regional_inventory.gd:64` | 表示文 | なし |
| `regional_inventory.species.mgso4` | 硫酸マグネシウム（MgSO₄） | `game/scripts/regional_inventory.gd:65` | 表示文 | なし |
| `regional_inventory.species.cas` | 硫化カルシウム（CaS） | `game/scripts/regional_inventory.gd:66` | 表示文 | なし |
| `regional_inventory.species.na_ion` | ナトリウムイオン（Na⁺） | `game/scripts/regional_inventory.gd:67` | 表示文 | なし |
| `regional_inventory.species.k_ion` | カリウムイオン（K⁺） | `game/scripts/regional_inventory.gd:68` | 表示文 | なし |
| `regional_inventory.species.ca_ion` | カルシウムイオン（Ca²⁺） | `game/scripts/regional_inventory.gd:69` | 表示文 | なし |
| `regional_inventory.species.mg_ion` | マグネシウムイオン（Mg²⁺） | `game/scripts/regional_inventory.gd:70` | 表示文 | なし |
| `regional_inventory.species.nh4_ion` | アンモニウムイオン（NH₄⁺） | `game/scripts/regional_inventory.gd:71` | 表示文 | なし |
| `regional_inventory.species.h_ion` | 水素イオン（H⁺） | `game/scripts/regional_inventory.gd:72` | 表示文 | なし |
| `regional_inventory.species.cl_ion` | 塩化物イオン（Cl−） | `game/scripts/regional_inventory.gd:73` | 表示文 | なし |
| `regional_inventory.species.so4_ion` | 硫酸イオン（SO₄²−） | `game/scripts/regional_inventory.gd:74` | 表示文 | なし |
| `regional_inventory.species.co3_ion` | 炭酸イオン（CO₃²−） | `game/scripts/regional_inventory.gd:75` | 表示文 | なし |
| `regional_inventory.species.hco3_ion` | 炭酸水素イオン（HCO₃−） | `game/scripts/regional_inventory.gd:76` | 表示文 | なし |
| `regional_inventory.species.oh_ion` | 水酸化物イオン（OH−） | `game/scripts/regional_inventory.gd:77` | 表示文 | なし |
| `regional_inventory.species.c` | 炭素（C） | `game/scripts/regional_inventory.gd:78` | 表示文 | なし |
| `regional_inventory.species.hso4_ion` | 硫酸水素イオン（HSO₄−） | `game/scripts/regional_inventory.gd:79` | 表示文 | なし |
| `regional_inventory.species.n2` | 窒素（N₂） | `game/scripts/regional_inventory.gd:80` | 表示文 | なし |
| `regional_inventory.species.o2` | 酸素（O₂） | `game/scripts/regional_inventory.gd:81` | 表示文 | なし |
| `regional_inventory.species.nahso4` | 硫酸水素ナトリウム（NaHSO₄） | `game/scripts/regional_inventory.gd:82` | 表示文 | なし |
| `regional_inventory.species.no2` | 二酸化窒素（NO₂） | `game/scripts/regional_inventory.gd:83` | 表示文 | なし |
| `regional_inventory.species.no` | 一酸化窒素（NO） | `game/scripts/regional_inventory.gd:84` | 表示文 | なし |
| `regional_inventory.species.n2o` | 一酸化二窒素（N₂O） | `game/scripts/regional_inventory.gd:85` | 表示文 | なし |
| `regional_inventory.species.so2` | 二酸化硫黄（SO₂） | `game/scripts/regional_inventory.gd:86` | 表示文 | なし |
| `regional_inventory.species.nohso4` | ニトロシル硫酸（NOHSO₄） | `game/scripts/regional_inventory.gd:87` | 表示文 | なし |
| `regional_inventory.phase.gas` | 気体 | `game/scripts/regional_inventory.gd:94` | 表示文 | なし |
| `regional_inventory.phase.liquid` | 液体 | `game/scripts/regional_inventory.gd:95` | 表示文 | なし |
| `regional_inventory.phase.aqueous` | 水溶液 | `game/scripts/elec_panel.gd:194`<br>`game/scripts/regional_inventory.gd:96`<br>`game/scripts/research_notebook.gd:1777` | 表示文（`lot_name`） | なし |
| `regional_inventory.phase.solid` | 固体 | `game/scripts/high_pressure_panel.gd:275`<br>`game/scripts/regional_inventory.gd:97` | 表示文 | なし |
| `regional_inventory.saltworks.salt_per_day` | 食塩 %s/日（水分を含む量） | `game/scripts/regional_inventory.gd:170` | 表示文（`refresh`） | `%s` |
| `regional_inventory.saltworks.bittern_per_day` | にがり %s/日 | `game/scripts/regional_inventory.gd:171` | 表示文（`refresh`） | `%s` |
| `regional_inventory.saltworks.gypsum_per_day` | 石膏の泥 %s/日 | `game/scripts/regional_inventory.gd:172` | 表示文（`refresh`） | `%s` |
| `regional_inventory.saltworks.pond_area` | 塩田の面積 %s m² | `game/scripts/regional_inventory.gd:178` | ラベル・本文（`refresh`） | `%s` ← `Bar.area_text(float(factory.pond_area_m2))` |
| `regional_inventory.glass_market.incumbents_title` | 在来の生産者（ガラス） | `game/scripts/regional_inventory.gd:783` | ラベル・本文（`ware_market_rows`） | なし |
| `regional_inventory.lime_market.incumbents_title` | 在来の生産者（石灰） | `game/scripts/regional_inventory.gd:783` | ラベル・本文（`ware_market_rows`） | なし |
| `regional_inventory.fertilizer_market.title` | 肥料 | `game/scripts/regional_inventory.gd:1199` | ラベル・本文（`fertilizer_market_rows`） | なし |
| `regional_inventory.fertilizer_market.incumbents_title` | 在来の肥料（厩肥・骨粉・木灰） | `game/scripts/regional_inventory.gd:1237` | ラベル・本文（`fertilizer_market_rows`） | なし |
| `regional_inventory.fertilizer_market.n_price` | 窒素 %s 銀/kg | `game/scripts/regional_inventory.gd:1203` | 表示文（`fertilizer_market_rows`） | `%s` |
| `regional_inventory.fertilizer_market.p2o5_price` | リン酸 %s 銀/kg | `game/scripts/regional_inventory.gd:1204` | 表示文（`fertilizer_market_rows`） | `%s` |
| `regional_inventory.fertilizer_market.k2o_price` | カリ %s 銀/kg | `game/scripts/regional_inventory.gd:1205` | 表示文（`fertilizer_market_rows`） | `%s` |
| `regional_inventory.fertilizer_market.deficiency` | この地域の土に足りないもの：%s | `game/scripts/regional_inventory.gd:1228` | ラベル・本文（`fertilizer_market_rows`） | `%s` ← `def_text` |
| `regional_inventory.fertilizer_market.deficiency_none` | 特にありません | `game/scripts/regional_inventory.gd:1227` | 表示文（`fertilizer_market_rows`） | なし |
| `regional_inventory.fertilizer_market.nutrient_n` | 窒素 | `game/scripts/regional_inventory.gd:1219` | 表示文（`fertilizer_market_rows`） | なし |
| `regional_inventory.fertilizer_market.nutrient_p2o5` | リン酸 | `game/scripts/regional_inventory.gd:1220` | 表示文（`fertilizer_market_rows`） | なし |
| `regional_inventory.fertilizer_market.nutrient_k2o` | カリ | `game/scripts/regional_inventory.gd:1221` | 表示文（`fertilizer_market_rows`） | なし |
| `regional_inventory.fertilizer_market.note` | 肥料の値段は、窒素・リン酸・カリの量で決まります。土に足りない成分ほど高く売れます。 | `game/scripts/regional_inventory.gd:1231` | ラベル・本文（`fertilizer_market_rows`） | なし |
| `regional_inventory.soap_market.incumbents_title` | 在来の生産者（石けん） | `game/scripts/regional_inventory.gd:1466` | ラベル・本文（`soap_market_rows`） | なし |
| `regional_inventory.species.glycerol` | グリセロール（C₃H₈O₃） | `game/scripts/regional_inventory.gd:90` | 表示文 | なし |
| `regional_inventory.bleach_market.incumbents_title` | 在来の生産者（さらし粉） | `game/scripts/regional_inventory.gd:804` | ラベル・本文（`elec_market_rows`） | なし |
| `regional_inventory.caustic_market.incumbents_title` | 在来の生産者（苛性ソーダ） | `game/scripts/regional_inventory.gd:804` | ラベル・本文（`elec_market_rows`） | なし |
| `regional_inventory.caustic_market.note_price` | 苛性ソーダの値段は、ソーダ灰を石灰で苛性化する費用に合わせて動きます。 | `game/scripts/regional_inventory.gd:812` | 表示文（`elec_market_rows`） | なし |
| `regional_inventory.glycerin_market.incumbents_title` | 在来の生産者（グリセリン） | `game/scripts/regional_inventory.gd:1016` | ラベル・本文（`glycerin_market_rows`） | なし |
| `regional_inventory.ammonia_market.note_buyers` | アンモニアの買い手は少ないため、売る量を増やすほど 1 kg あたりの代金は大きく下がります。 | `game/scripts/regional_inventory.gd:521` | 表示文（`merchant_market_rows`） | なし |
| `regional_inventory.ammonia_makeup` | アンモニアの補給（倉庫から %s kg・商人から %s kg） | `game/scripts/regional_inventory.gd:1189` | 表示文（`ammonia_makeup_text`） | `%s`, `%s` ← `[Bar.mass_number(float(makeup.get("warehouse_kg", 0.0))), Bar.mass_number(float(makeup.get("merchant_kg", 0.0)))]` |
| `regional_inventory.nitric_market.incumbents_title` | 在来の生産者（硝酸） | `game/scripts/regional_inventory.gd:537` | ラベル・本文（`nitric_market_rows`） | なし |
| `regional_inventory.rubber_goods_market.incumbents_title` | 在来の生産者（ゴム製品） | `game/scripts/regional_inventory.gd:10` | 表示文 | なし |
| `regional_inventory.rubber_goods_market.note_incumbents` | ゴム製品の在来の品は、革と油引きの布です。 | `game/scripts/regional_inventory.gd:22` | 表示文 | なし |
| `regional_inventory.ebonite_market.incumbents_title` | 在来の生産者（エボナイト） | `game/scripts/regional_inventory.gd:11` | 表示文 | なし |
| `regional_inventory.ebonite_market.note_incumbents` | エボナイトの在来の品は、角・骨・木の細工です。 | `game/scripts/regional_inventory.gd:23` | 表示文 | なし |
| `regional_inventory.dye_market.incumbents_title` | 在来の生産者（茜） | `game/scripts/regional_inventory.gd:950` | ラベル・本文（`dye_market_rows`） | なし |
| `regional_inventory.dye_market.note_unit` | 量と値段はアリザリン換算で数えています。 | `game/scripts/regional_inventory.gd:433`<br>`game/scripts/regional_inventory.gd:957`<br>`game/scripts/regional_inventory.gd:987` | 表示文（`sale_notice`） | なし |
| `regional_inventory.dye_market.note_madder` | 合成のアリザリンが安く出回ると、費用の高い茜の生産者から作るのをやめます。 | `game/scripts/regional_inventory.gd:957` | 表示文（`dye_market_rows`） | なし |
| `regional_inventory.lamp_oil_market.incumbents_title` | 在来の生産者（灯りの油） | `game/scripts/regional_inventory.gd:7` | 表示文 | なし |
| `regional_inventory.paraffin_wax_market.incumbents_title` | 在来の生産者（パラフィン蝋） | `game/scripts/regional_inventory.gd:8` | 表示文 | なし |
| `regional_inventory.naphtha_market.incumbents_title` | 在来の生産者（ナフサ） | `game/scripts/regional_inventory.gd:9` | 表示文 | なし |
| `regional_inventory.lamp_oil_market.note_standard` | 灯りの油は、燃焼点が 43.3 ℃ 以上の灯油だけを買います。 | `game/scripts/regional_inventory.gd:21` | 表示文 | なし |
| `regional_inventory.lamp_oil_market.note_unmeasured` | 燃焼点の測定がない灯油は、ナフサの混じる割合で判定します（暫定）。 | `game/scripts/regional_inventory.gd:21` | 表示文 | なし |
| `regional_inventory.phenolic_resin_market.incumbents_title` | 在来の生産者（熱硬化性樹脂の製品） | `game/scripts/regional_inventory.gd:13` | 表示文 | なし |
| `regional_inventory.phenolic_resin_market.note_incumbents` | 在来の品は、角・磁器・硬いゴムの細工です。 | `game/scripts/regional_inventory.gd:24` | 表示文 | なし |
| `regional_inventory.casein_plastic_market.incumbents_title` | 在来の生産者（カゼイン樹脂の製品） | `game/scripts/regional_inventory.gd:14` | 表示文 | なし |
| `regional_inventory.casein_plastic_market.note_incumbents` | 在来の品は、角・貝・骨の細工です。 | `game/scripts/regional_inventory.gd:25` | 表示文 | なし |
| `regional_inventory.milk.title` | 乳の注文 | `game/scripts/regional_inventory.gd:869` | ラベル・本文（`milk_order_rows`） | なし |
| `regional_inventory.milk.order` | 1 日の注文 %s kg | `game/scripts/regional_inventory.gd:872` | 表示文（`milk_order_rows`） | `%s` |
| `regional_inventory.milk.price` | 値段 %s 銀/kg | `game/scripts/regional_inventory.gd:875` | 表示文（`milk_order_rows`） | `%s` |
| `regional_inventory.milk.cap` | 1 日の上限 %s kg | `game/scripts/regional_inventory.gd:875` | 表示文（`milk_order_rows`） | `%s` |
| `regional_inventory.milk.today` | 今日買える量 %s kg | `game/scripts/regional_inventory.gd:875` | 表示文（`milk_order_rows`） | `%s` |
| `regional_inventory.milk.climate` | 気候：%s | `game/scripts/regional_inventory.gd:879` | ラベル・本文（`milk_order_rows`） | `%s` ← `tr(str(CLIMATE_KEYS.get(str(m.get("climate_zone"` |
| `regional_inventory.milk.climate_hyper_arid` | 極乾燥 | `game/scripts/regional_inventory.gd:859` | 表示文（`rubber_import_rows`） | なし |
| `regional_inventory.milk.climate_arid` | 乾燥 | `game/scripts/regional_inventory.gd:859` | 表示文（`rubber_import_rows`） | なし |
| `regional_inventory.milk.climate_semi_arid` | 半乾燥 | `game/scripts/regional_inventory.gd:859` | 表示文（`rubber_import_rows`） | なし |
| `regional_inventory.milk.climate_dry_subhumid` | 乾いた半湿潤 | `game/scripts/regional_inventory.gd:859` | 表示文（`rubber_import_rows`） | なし |
| `regional_inventory.milk.climate_humid` | 湿潤 | `game/scripts/regional_inventory.gd:859`<br>`game/scripts/regional_inventory.gd:879` | 表示文（`rubber_import_rows`） | なし |
| `regional_inventory.milk.result_bought` | 買えました（%s kg）。 | `game/scripts/regional_inventory.gd:860` | 表示文（`rubber_import_rows`） | `%s` |
| `regional_inventory.milk.result_short` | 供給が足りず、%s kg だけ買えました。 | `game/scripts/regional_inventory.gd:860` | 表示文（`rubber_import_rows`） | `%s` |
| `regional_inventory.milk.result_funds` | 資金が足りず、買えませんでした。 | `game/scripts/regional_inventory.gd:860` | 表示文（`rubber_import_rows`） | なし |
| `regional_inventory.rayon_fiber_market.incumbents_title` | 在来の生産者（再生セルロースの繊維） | `game/scripts/regional_inventory.gd:16` | 表示文 | なし |
| `regional_inventory.rayon_fiber_market.note_incumbents` | 在来の品は、在来のつやのある植物の糸と、在来の光沢のある長い糸です。 | `game/scripts/regional_inventory.gd:26` | 表示文 | なし |
| `regional_inventory.cellophane_market.incumbents_title` | 在来の生産者（セロハン） | `game/scripts/regional_inventory.gd:17` | 表示文 | なし |
| `regional_inventory.cellophane_market.note_incumbents` | 在来の品は、在来の蠟引きの紙と包みの膜です。 | `game/scripts/regional_inventory.gd:27` | 表示文 | なし |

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
| `research_notebook.reasons.invalid_control` | 結んだ対照は、この主張の対照の条件に合いません。 | `game/scripts/research_notebook.gd:20` | 表示文（`REASONS`） | なし |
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
| `research_notebook.reasons.same_sample` | 同じ試料をもう一度測っただけなので、検証には数えません。作り直した試料で確かめてください。 | `game/scripts/research_notebook.gd:30` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.lineage_unknown` | この記録は、試料の出どころが分からないため、検証に使えません。 | `game/scripts/research_notebook.gd:30` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.missing_blank` | 空試験がありません。同じ回の分析で空試験も行ってください。 | `game/scripts/research_notebook.gd:31` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.missing_control` | 対照の観察がありません。陰性か陽性の対照を結んでください。 | `game/scripts/research_notebook.gd:31` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.prediction_too_wide` | 予測の誤差上限が広すぎます（%s まで）。 | `game/scripts/research_notebook.gd:32` | 表示文（`REASONS`） | `%s` |
| `research_notebook.reasons.measurand_unknown` | 何を測った読みか分からないため、比べられません。 | `game/scripts/research_notebook.gd:32` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.not_after_validation` | 再現の記録は、検証の後の記録にしてください。 | `game/scripts/research_notebook.gd:33` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.same_day` | 再現は、検証と別の日に行ってください。 | `game/scripts/research_notebook.gd:33` | 表示文（`REASONS`） | なし |
| `research_notebook.reasons.repeated_same_sample` | 同じ試料の測り直し：ばらつきの確かめとして残しました（段階は上がりません）。 | `game/scripts/research_notebook.gd:34` | 表示文（`REASONS`） | なし |
| `research_notebook.build_ui.label` | 研究ノート | `game/scripts/research_notebook.gd:129` | 表示文（`_build_ui`） | なし |
| `research_notebook.screen_title.separator` | ／ | `game/scripts/region.gd:223`<br>`game/scripts/research_notebook.gd:2323` | ラベル・本文（`set_display`） | なし |
| `research_notebook.build_ui.text` | アンモニアの回収 | `game/scripts/research_notebook.gd:133`<br>`game/scripts/research_notebook.gd:1040` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.text_2` | 化学式ラボ | `game/scripts/research_notebook.gd:136` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.text_3` | 保存 | `game/scripts/research_notebook.gd:137` | 操作結果の表示（`_build_ui`） | なし |
| `research_notebook.build_ui.text_4` | 実験と研究ノートを含む全体を保存しました。 | `game/scripts/research_notebook.gd:137` | 操作結果の表示（`_build_ui`） | なし |
| `research_notebook.build_ui.text_5` | 読込 | `game/scripts/research_notebook.gd:138` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.status_label` | 実験 → 記録 → 比較 → 仮説 → 事前予測 → 検証 | `game/scripts/research_notebook.gd:139` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.left` | 実験記録 | `game/scripts/research_notebook.gd:145` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.sample_filter` | 試料で絞り込み | `game/scripts/research_notebook.gd:147` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.template_filter` | 手順で絞り込み | `game/scripts/research_notebook.gd:149` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.label_2` | 記録の詳細（行を押すと展開） | `game/scripts/research_notebook.gd:157` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.center` | 条件と測定の比較 | `game/scripts/research_notebook.gd:161` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.x_axis` | 横軸（条件） | `game/scripts/research_notebook.gd:164` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.y_axis` | 縦軸（測定） | `game/scripts/research_notebook.gd:165` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.label_3` | 誤差棒は標準不確かさ u を表します。点は実測値だけです。<br>体積の mL 表示は、m³ の値を換算したものです。 | `game/scripts/research_notebook.gd:180` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_6` | 試料と同定候補を編集 | `game/scripts/research_notebook.gd:185` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.right` | 主張と証拠 | `game/scripts/research_notebook.gd:186` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_7` | ＋ 主張を追加 | `game/scripts/research_notebook.gd:191` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.label_4` | 仮説 | `game/scripts/research_notebook.gd:192` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.hypothesis` | 検証したい仮説 | `game/scripts/research_notebook.gd:193` | 入力欄の見出し（`_build_ui`） | なし |
| `research_notebook.build_ui.text_8` | 仮説を更新 | `game/scripts/research_notebook.gd:194` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.text_9` | 仮説を更新しました。 | `game/scripts/research_notebook.gd:195` | 操作結果の表示（`_build_ui`） | なし |
| `research_notebook.build_ui.text_10` | ＋ 事前予測を登録 | `game/scripts/research_notebook.gd:197` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.label_5` | 選んだ記録の観察・測定を証拠にする | `game/scripts/research_notebook.gd:199` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.datum` | 観察・測定 | `game/scripts/research_notebook.gd:200`<br>`game/scripts/study_column.gd:79` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.stance` | 主張との関係 | `game/scripts/research_notebook.gd:201` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_11` | 支持 | `game/scripts/research_notebook.gd:202` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_12` | 矛盾 | `game/scripts/research_notebook.gd:202` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_13` | 関連 | `game/scripts/research_notebook.gd:202` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.role` | 証拠の役割 | `game/scripts/research_notebook.gd:204` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_14` | 観測（候補の根拠） | `game/scripts/research_notebook.gd:205` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_15` | 事前予測付き検証 | `game/scripts/research_notebook.gd:205` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.text_16` | 同条件の再現実験 | `game/scripts/research_notebook.gd:205` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.baseline` | 基準の支持証拠 | `game/scripts/research_notebook.gd:208`<br>`game/scripts/study_column.gd:83` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.prediction` | 登録済みの予測 | `game/scripts/research_notebook.gd:209` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.control` | 対照（空試験、または陰性・陽性の対照） | `game/scripts/research_notebook.gd:210`<br>`game/scripts/study_column.gd:87` | 表示文（`_build_ui`） | なし |
| `research_notebook.build_ui.rationale` | 支持・矛盾と判断した理由（必須） | `game/scripts/research_notebook.gd:216` | 入力欄の見出し（`_build_ui`） | なし |
| `research_notebook.build_ui.text_17` | 証拠にする | `game/scripts/research_notebook.gd:217` | ボタン（`_build_ui`） | なし |
| `research_notebook.build_ui.assessment` | 主張を選んでください。 | `game/scripts/research_notebook.gd:218` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.build_ui.label_6` | △ 段階は、証拠が主張をどこまで支えているかを表します。化学的な正しさの保証ではありません。 | `game/scripts/research_notebook.gd:221` | ラベル・本文（`_build_ui`） | なし |
| `research_notebook.refresh.status_label_text` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/research_notebook.gd:229` | 操作結果の表示（`refresh`） | なし |
| `research_notebook.refresh.label` |  ／ 同定候補 | `game/scripts/research_notebook.gd:241` | ラベル・本文（`refresh`） | なし |
| `research_notebook.refresh.label_2` | 候補はまだ記入されていません。 | `game/scripts/research_notebook.gd:242` | ラベル・本文（`refresh`） | なし |
| `research_notebook.refresh.option` | すべての試料 | `game/scripts/research_notebook.gd:247` | 選択肢（`refresh`） | なし |
| `research_notebook.refresh.option_2` | すべての手順 | `game/scripts/research_notebook.gd:248` | 選択肢（`refresh`） | なし |
| `research_notebook.render_records.include_tooltip_text` | 比較グラフに含める | `game/scripts/research_notebook.gd:294` | ツールチップ（`_render_records`） | なし |
| `research_notebook.render_records.entry` | #%03d  第 %d 日 %02d:%02d<br>%s<br>%s ／ 操作 %d 回 | `game/scripts/research_notebook.gd:304` | ラベル・本文（`_render_records`） | `%03d`, `%d`, `%02d`, `%02d`, `%s`, `%s`, `%d` ← `[int(meta.id), int(date.day), int(date.second_of_day) / 3600, (int(date.second_of_day) % 3600) / 60, SavedText.display(meta.purpose), sample_label(meta, record), record.steps.size()]` |
| `research_notebook.render_records.entry_tooltip_text` | %s<br>手法：%s ／ 分取：%s | `game/scripts/research_notebook.gd:870` | 表示文（`method_tooltip`） | `%s`, `%s`, `%s` ← `[SavedText.display(meta.purpose), SavedText.display(meta.method), SavedText.display(meta.aliquot)]` |
| `research_notebook.render_records.entry_tooltip_text_2` | %s<br>手法：%s | `game/scripts/research_notebook.gd:869` | 表示文（`method_tooltip`） | `%s`, `%s` ← `[SavedText.display(meta.purpose), SavedText.display(meta.method)]` |
| `research_notebook.render_records.label` | 記録はまだありません。<br>実験台の「ノートに記録」で追加できます。 | `game/scripts/research_notebook.gd:321` | ラベル・本文（`_render_records`） | なし |
| `research_notebook.render_detail.label` | 記録を選んでください。 | `game/scripts/research_notebook.gd:379` | ラベル・本文（`_render_detail`） | なし |
| `research_notebook.render_detail.label_2` | %s ／ 手法：%s<br>分取：%s | `game/scripts/research_notebook.gd:864` | 表示文（`method_line`） | `%s`, `%s`, `%s` ← `[sample, SavedText.display(meta.method), SavedText.display(meta.aliquot)]` |
| `research_notebook.render_detail.label_3` | %s ／ 手法：%s | `game/scripts/research_notebook.gd:862` | 表示文（`method_line`） | `%s`, `%s` ← `[sample, SavedText.display(meta.method)]` |
| `research_notebook.works_axis.named` | %s：%s | `game/scripts/research_notebook.gd:496` | 表示文（`_render_axes`） | `%s`, `%s` ← `[works_names["%d/%d" % [works.region, works.factory]` |
| `research_notebook.render_detail.text` | 校正済み | `game/scripts/research_notebook.gd:407` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.text_2` | 未校正 | `game/scripts/research_notebook.gd:407` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.text_3` | 分解能 %.6f ／ 誤差上限 %.6f %s<br>「±」は標準不確かさ u を表します。 | `game/scripts/research_notebook.gd:408` | 表示文（`_render_detail`） | `%.6f`, `%.6f`, `%s` ← `[float(reading.resolution), float(reading.maximum_error), str(UNITS.get(reading.unit, reading.unit))]` |
| `research_notebook.render_detail.text_4` | 指示薬： | `game/scripts/research_notebook.gd:416` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.text_5` | 未判定 | `game/scripts/research_notebook.gd:416` | 表示文（`_render_detail`） | なし |
| `research_notebook.render_detail.option` | %02d 指示薬 | `game/scripts/research_notebook.gd:417` | 選択肢（`_render_detail`） | `%02d` ← `(index` |
| `research_notebook.update_graph.text` | 比べる記録と、横軸・縦軸を選んでください。 | `game/scripts/research_notebook.gd:540` | 表示文（`update_graph`） | なし |
| `research_notebook.render_controls.option` | 対照なし（別の手法で検証） | `game/scripts/research_notebook.gd:583` | 表示文（`no_control_text`） | なし |
| `research_notebook.render_controls.option_2` | #%d 操作 %d：%s | `game/scripts/research_notebook.gd:608`<br>`game/scripts/research_notebook.gd:616`<br>`game/scripts/study_column.gd:342`<br>`game/scripts/study_column.gd:348`<br>`game/scripts/study_column.gd:373`<br>`game/scripts/study_column.gd:436` | 選択肢（`_render_controls`） | `%d`, `%d`, `%s` ← `[int(candidate.source.record), int(candidate.source.step) + 1, text]` |
| `research_notebook.render_claim_detail.assessment_text` | 主張を追加し、観察・測定を結び付けてください。 | `game/scripts/research_notebook.gd:632` | ラベル・本文（`_render_claim_detail`） | なし |
| `research_notebook.render_claim_detail.option` | 証拠 #%d（記録 #%d） | `game/scripts/research_notebook.gd:637`<br>`game/scripts/study_column.gd:411` | 選択肢（`_render_claim_detail`） | `%d`, `%d` ← `[int(evidence.id), int(evidence.source.record)]` |
| `research_notebook.render_claim_detail.label` | 予測 #%d：%s | `game/scripts/research_notebook.gd:641` | ラベル・本文（`_render_claim_detail`） | `%d`, `%s` ← `[int(prediction.id), SavedText.display(prediction.statement)]` |
| `research_notebook.render_claim_detail.text` | 証拠 #%d → 記録 #%d ／ 操作 %d | `game/scripts/research_notebook.gd:646` | 表示文（`_render_claim_detail`） | `%d`, `%d`, `%d` ← `[int(explanation.evidence), int(explanation.source.record), int(explanation.source.step) + 1]` |
| `research_notebook.render_claim_detail.text_2` | 根拠を結び付けています。 | `game/scripts/research_notebook.gd:648` | 表示文（`_render_claim_detail`） | なし |
| `research_notebook.render_claim_detail.text_3` | さらに検証が必要です。 | `game/scripts/research_notebook.gd:58` | 表示文（`limitation_text`） | なし |
| `research_notebook.link_selected_evidence.error` | 主張を選び、証拠にする観察・測定を選んでください。 | `game/scripts/research_notebook.gd:658`<br>`game/scripts/study_column.gd:297`<br>`game/scripts/study_column.gd:446` | エラー表示（`link_selected_evidence`） | なし |
| `research_notebook.link_selected_evidence.error_2` | 検証には、基準にする支持証拠と、登録済みの予測を選ぶ必要があります。 | `game/scripts/research_notebook.gd:663`<br>`game/scripts/study_column.gd:457` | エラー表示（`link_selected_evidence`） | なし |
| `research_notebook.link_selected_evidence.error_3` | 再現実験では、基準にする検証済みの証拠を選んでください。 | `game/scripts/research_notebook.gd:677`<br>`game/scripts/study_column.gd:461` | エラー表示（`link_selected_evidence`） | なし |
| `research_notebook.link_selected_evidence.text` | 証拠を結び付け、段階を判定し直しました。 | `game/scripts/research_notebook.gd:686` | 操作結果の表示（`link_selected_evidence`） | なし |
| `research_notebook.claim_dialog.dialog` | 主張を追加 | `game/scripts/research_notebook.gd:691` | 表示文（`_claim_dialog`） | なし |
| `research_notebook.claim_dialog.statement` | 主張（例：試料 A は塩化物を含む可能性がある） | `game/scripts/research_notebook.gd:693` | 入力欄の見出し（`_claim_dialog`） | なし |
| `research_notebook.claim_dialog.text` | 主張を追加しました。 | `game/scripts/research_notebook.gd:696` | 操作結果の表示（`_claim_dialog`） | なし |
| `research_notebook.prediction_dialog.error` | 予測を登録する主張を選んでください。 | `game/scripts/research_notebook.gd:706`<br>`game/scripts/study_column.gd:284` | エラー表示（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.dialog` | 実験の前に予測を登録 | `game/scripts/research_notebook.gd:708` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.label` | △ 予測は、結果を記録する前に登録します。検証には、基準と別の日または別の分取で行うことと、別の手法または有効な対照が必要です。 | `game/scripts/research_notebook.gd:710` | ラベル・本文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.statement` | 予測の説明（必須） | `game/scripts/research_notebook.gd:711` | 入力欄の見出し（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.kind` | 予測する結果 | `game/scripts/research_notebook.gd:712` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text` | 測定値と誤差上限 | `game/scripts/research_notebook.gd:713` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_2` | 白い沈殿が現れる | `game/scripts/research_notebook.gd:713` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_3` | 白い固体が見える | `game/scripts/research_notebook.gd:713` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_4` | 目立った変化なし | `game/scripts/research_notebook.gd:713`<br>`game/scripts/research_notebook.gd:1321`<br>`game/scripts/sulfuric_panel.gd:488` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.unit` | 量・単位 | `game/scripts/research_notebook.gd:715` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_5` | 温度 / K | `game/scripts/research_notebook.gd:716` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_6` | 質量 / kg | `game/scripts/research_notebook.gd:716` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_7` | 体積 / m³ | `game/scripts/research_notebook.gd:716` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.volt` | 電圧 / V | `game/scripts/research_notebook.gd:717` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.ampere` | 電流 / A | `game/scripts/research_notebook.gd:717` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.coulomb` | 電気の量 / C | `game/scripts/research_notebook.gd:717` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.joule` | エネルギー / J | `game/scripts/research_notebook.gd:718` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.ohm` | 抵抗 / Ω | `game/scripts/research_notebook.gd:718` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.predicted` | 予測値 | `game/scripts/research_notebook.gd:721` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.bound` | 予測の誤差上限 | `game/scripts/research_notebook.gd:722` | 表示文（`_prediction_dialog`） | なし |
| `research_notebook.prediction_dialog.text_8` | 事前予測を登録しました。この予測を確かめる実験を行ってください。 | `game/scripts/research_notebook.gd:753` | 操作結果の表示（`_prediction_dialog`） | なし |
| `research_notebook.sample_dialog.dialog` | 試料と同定候補 | `game/scripts/research_notebook.gd:760` | 表示文（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.choice` | 試料 | `game/scripts/research_notebook.gd:762` | 表示文（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.option` | ＋ 新しい試料 | `game/scripts/research_notebook.gd:763` | 選択肢（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.sample_name` | 試料のラベル（例：試料 A） | `game/scripts/research_notebook.gd:766` | 入力欄の見出し（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.candidates` | 同定候補（自由記述。複数あるときは ; で区切ります） | `game/scripts/research_notebook.gd:767` | 入力欄の見出し（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.label` | 候補はあなたの仮説です。組成・純度・正体は、自動では判定されません。 | `game/scripts/research_notebook.gd:768` | ラベル・本文（`_sample_dialog`） | なし |
| `research_notebook.sample_dialog.text` | 試料のラベルと同定候補を保存しました。 | `game/scripts/research_notebook.gd:782` | 操作結果の表示（`_sample_dialog`） | なし |
| `research_notebook.load_workspace.text` | 保存したデータを読み込みました。 | `game/scripts/research_notebook.gd:789` | 操作結果の表示（`_load_workspace`） | なし |
| `research_notebook.result.text` | この操作はいまはできません。 | `game/scripts/research_notebook.gd:798` | エラー表示（`_result`） | なし |
| `research_notebook.sample_label.text` | 試料の指定なし | `game/scripts/research_notebook.gd:832`<br>`game/scripts/research_notebook.gd:883` | 表示文（`sample_label`） | なし |
| `research_notebook.condition_label.text` | 添加体積（申告値） | `game/scripts/research_notebook.gd:955` | 表示文（`condition_label`） | なし |
| `research_notebook.condition_label.text_2` | 分取割合 | `game/scripts/research_notebook.gd:936` | 表示文（`sample_code`） | なし |
| `research_notebook.condition_label.text_3` | 設定温度 | `game/scripts/research_notebook.gd:938` | 表示文（`sample_code`） | なし |
| `research_notebook.condition_label.text_4` | 風袋（容器の質量） | `game/scripts/research_notebook.gd:944` | 表示文（`sample_code`） | なし |
| `research_notebook.condition_label.text_5` | 操作 %d ／ %s | `game/scripts/research_notebook.gd:959` | 表示文（`condition_label`） | `%d`, `%s` ← `[int(parts[1]` |
| `research_notebook.parameter_name.packing_height_m` | 充填の高さ | `game/scripts/research_notebook.gd:928` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.lime_ratio` | 消石灰（化学量論量の倍率） | `game/scripts/research_notebook.gd:929` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.stages` | 段数 | `game/scripts/research_notebook.gd:933` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.steam_ratio` | 塔の上から出る水蒸気の量（供給液に対する比） | `game/scripts/research_notebook.gd:934` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.endpoint_volume_m3` | 終点までの滴下量 | `game/scripts/research_notebook.gd:935` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.mass_kg` | 加えた質量 | `game/scripts/research_notebook.gd:937` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.power_w` | 加熱の出力 | `game/scripts/research_notebook.gd:939` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.evaporation_fraction` | 蒸発させる割合 | `game/scripts/research_notebook.gd:940` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.seconds` | 経過時間 | `game/scripts/research_notebook.gd:941` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.water_kg` | 取り除く溶媒量（水基準） | `game/scripts/research_notebook.gd:942` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.wash_water_kg` | 洗浄水 | `game/scripts/research_notebook.gd:943` | 表示文（`sample_code`） | なし |
| `research_notebook.operation_text.text` | 装置の設定（内容は非公開） | `game/scripts/research_notebook.gd:1033` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_2` | 小型の試験塔を運転 | `game/scripts/research_notebook.gd:1037` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_3` | 工場の実績（回収率） | `game/scripts/research_notebook.gd:1038`<br>`game/scripts/research_notebook.gd:2187` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_4` | 蒸留して気体を吸収瓶へ送る | `game/scripts/research_notebook.gd:1039` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_5` | 回収率を計算する | `game/scripts/research_notebook.gd:1041` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_6` | %s から %s へ移す（分取割合 %.4f） | `game/scripts/research_notebook.gd:1056` | 表示文（`operation_text`） | `%s`, `%s`, `%.4f` ← `[_vessel_or_default(data, "from"), _vessel_or_default(data, "to"), float(data.get("fraction", 0))]` |
| `research_notebook.operation_text.text_7` | 容器 | `game/scripts/research_notebook.gd:1263` | 表示文（`_vessel_or_default`） | なし |
| `research_notebook.operation_text.text_8` | 恒温槽 ／ %s K | `game/scripts/research_notebook.gd:1061` | 表示文（`operation_text`） | `%s` ← `str(data.temperature_k)` |
| `research_notebook.operation_text.text_9` | 恒温槽を解除 | `game/scripts/research_notebook.gd:1060` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_10` | %s ／ 校正 | `game/scripts/research_notebook.gd:1062` | 表示文（`operation_text`） | `%s` ← `(instrument_name(str(data.instrument))` |
| `research_notebook.operation_text.text_11` | 計器 | `game/scripts/research_notebook.gd:1062` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_12` | %s ／ 測定 %s | `game/scripts/research_notebook.gd:1063` | 表示文（`operation_text`） | `%s`, `%s` ← `[vessel_name(str(data.get("vessel", ""))), instrument_name(str(data.get("instrument", "")))]` |
| `research_notebook.operation_text.text_13` | %s ／ 観察 | `game/scripts/research_notebook.gd:1064` | 表示文（`operation_text`） | `%s` ← `_vessel_or_default(data` |
| `research_notebook.operation_text.text_14` | %s ／ 混合 | `game/scripts/research_notebook.gd:1065` | 表示文（`operation_text`） | `%s` ← `_vessel_or_default(data` |
| `research_notebook.operation_text.text_15` | %.0f s 経過 | `game/scripts/research_notebook.gd:1066` | 表示文（`operation_text`） | `%.0f` ← `float(data.get("seconds"` |
| `research_notebook.operation_text.text_16` | 加熱 %.2f W | `game/scripts/research_notebook.gd:1067` | 表示文（`operation_text`） | `%.2f` ← `float(data.get("power_w"` |
| `research_notebook.operation_text.text_17` | %.4f kg を秤量して加える | `game/scripts/research_notebook.gd:1068` | 表示文（`operation_text`） | `%.4f` ← `float(data.get("mass_kg"` |
| `research_notebook.operation_text.text_18` |  ／ 炎色反応 | `game/scripts/research_notebook.gd:1069` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_19` | ろ過（結晶に母液が付着） | `game/scripts/research_notebook.gd:1070` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_20` | 結晶の洗浄（水 %.1f mL 相当） | `game/scripts/research_notebook.gd:1071` | 表示文（`operation_text`） | `%.1f` ← `(float(data.get("wash_water_kg"` |
| `research_notebook.operation_text.text_21` | 蒸発 %.0f s、加熱 %.0f W | `game/scripts/research_notebook.gd:1072` | 表示文（`operation_text`） | `%.0f`, `%.0f` ← `[float(data.get("seconds", 0)), float(data.get("power_w", 0))]` |
| `research_notebook.operation_text.text_22` | ろ過 | `game/scripts/research_notebook.gd:1073` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_23` | 指示薬で観測 | `game/scripts/research_notebook.gd:1074` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_24` | 蒸発 %.4f kg | `game/scripts/research_notebook.gd:1075` | 表示文（`operation_text`） | `%.4f` ← `float(data.get("water_kg"` |
| `research_notebook.operation_text.text_25` | 乾燥 | `game/scripts/research_notebook.gd:1076` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.text_26` | この操作の内容は、まだ表示できません。 | `game/scripts/research_notebook.gd:1259` | 表示文（`operation_text`） | なし |
| `research_notebook.observation_text.pungent_gas_evolving` | 刺激臭のある気体が出ている | `game/scripts/recovery_panel.gd:699`<br>`game/scripts/research_notebook.gd:1321` | 表示文（`_render_liquor`） | なし |
| `research_notebook.observation_text.gas_evolution_stopped` | 気体が出なくなった | `game/scripts/recovery_panel.gd:699`<br>`game/scripts/research_notebook.gd:1321` | 表示文（`_render_liquor`） | なし |
| `research_notebook.observation_text.precipitate_appeared` | 沈殿が現れた | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.solid_present` | 固体が見える | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.turbid` | 濁りが見える | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.solid_disappeared` | 固体が消えた | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.solvent_level_fell` | 液面が下がった | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.flame_color` | 炎の色を観察した | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.flame_masked` | 強い黄色にかくれて、ほかの弱い色の有無は判定できません | `game/scripts/research_notebook.gd:1321` | 表示文（`observation_text`） | なし |
| `research_notebook.observation_text.text` | 観察（内容を表示できません） | `game/scripts/research_notebook.gd:1325` | 表示文（`observation_text`） | なし |
| `research_notebook.color_name.white` | 白色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.colorless` | 無色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.red` | 赤色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.orange` | 橙色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.yellow_orange` | 黄橙色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.yellow` | 黄色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.green` | 緑色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.blue` | 青色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.red_violet` | 赤紫色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.violet` | 紫色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.orange_red` | 橙赤色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.text` | 色を判定できません | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.vessel_name.text` | 塩湖の鹹水  | `game/scripts/research_notebook.gd:1820` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_flask` | 蒸留装置 | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_absorber` | 吸収瓶 | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_lime` | 消石灰（水酸化カルシウム） | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.recovery_titrant` | 滴定に使う水酸化ナトリウム（NaOH） | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.paper` | ろ紙（捕集物） | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.gypsum_paper` | 予備ろ紙（捕集物） | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.unknown_a` | 試料 A | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.unknown_b` | 試料 B | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.beaker` | ビーカー | `game/scripts/research_notebook.gd:1638`<br>`game/scripts/research_notebook.gd:1821` | 表示文（`metallurgy_vessel`） | なし |
| `research_notebook.vessel_name.filtrate` | ろ液容器 | `game/scripts/research_notebook.gd:1639`<br>`game/scripts/research_notebook.gd:1821` | 表示文（`metallurgy_vessel`） | なし |
| `research_notebook.vessel_name.waste` | 排液容器 | `game/scripts/research_notebook.gd:1640`<br>`game/scripts/research_notebook.gd:1821` | 表示文（`metallurgy_vessel`） | なし |
| `research_notebook.vessel_name.test_a` | 試験容器 A | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.test_b` | 試験容器 B | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.test_c` | 試験容器 C | `game/scripts/research_notebook.gd:1821` | 表示文（`vessel_name`） | なし |
| `research_notebook.vessel_name.text_2` | ビーカー %s | `game/scripts/research_notebook.gd:1829` | 表示文（`vessel_name`） | `%s` ← `id.trim_prefix("beaker` |
| `research_notebook.instrument_name.test_tower_inlet_concentration` | 入口の濃度 | `game/scripts/research_notebook.gd:2187` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.test_tower_outlet_concentration` | 出口の濃度 | `game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2187` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.pilot_feed_concentration` | 供給液の濃度 | `game/scripts/research_notebook.gd:2181` | 表示文（`reading_name`） | なし |
| `research_notebook.instrument_name.pilot_absorber_concentration` | 吸収液の濃度 | `game/scripts/research_notebook.gd:2183` | 表示文（`reading_name`） | なし |
| `research_notebook.instrument_name.test_tower_inferred_stage_efficiency` | 段効率 | `game/scripts/research_notebook.gd:2187` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.test_tower_inferred_hetp` | 等価段の高さ | `game/scripts/research_notebook.gd:2187` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.test_tower_measured_stripping_recovery` | 回収率 | `game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2196` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.recovery_volume` | 終点までの滴下量 | `game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2191`<br>`game/scripts/research_notebook.gd:2207`<br>`game/scripts/research_notebook.gd:2268` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.recovery_ph` | pH計 | `game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2191`<br>`game/scripts/research_notebook.gd:2201` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.client_inspection_mass` | 依頼主の天秤 | `game/scripts/research_notebook.gd:2187` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.balance` | 天秤 | `game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2188`<br>`game/scripts/research_notebook.gd:2201`<br>`game/scripts/research_notebook.gd:2204`<br>`game/scripts/research_notebook.gd:2204`<br>`game/scripts/research_notebook.gd:2206`<br>`game/scripts/research_notebook.gd:2211`<br>`game/scripts/research_notebook.gd:2221`<br>`game/scripts/research_notebook.gd:2222`<br>`game/scripts/research_notebook.gd:2229`<br>`game/scripts/research_notebook.gd:2232`<br>`game/scripts/research_notebook.gd:2238`<br>`game/scripts/research_notebook.gd:2245`<br>`game/scripts/research_notebook.gd:2246` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.thermometer` | 温度計 | `game/scripts/research_notebook.gd:2187`<br>`game/scripts/research_notebook.gd:2208`<br>`game/scripts/research_notebook.gd:2223`<br>`game/scripts/research_notebook.gd:2230`<br>`game/scripts/research_notebook.gd:2233`<br>`game/scripts/research_notebook.gd:2239`<br>`game/scripts/research_notebook.gd:2247` | 表示文（`instrument_name`） | なし |
| `research_notebook.instrument_name.cylinder` | メスシリンダー | `game/scripts/research_notebook.gd:2187` | 表示文（`instrument_name`） | なし |
| `research_notebook.notice_text.quantitative_acid_trap_stripping_recovery` | 酸で全量を捕集して測った、追い出し側の回収率です。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.approximate_model` | この結果には、近似を使った計算が含まれます。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.no_kinetics` | 反応は一瞬で平衡に達するものとして計算しています。反応速度は含めていません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.reaction_heat_unevaluated` | 溶解・結晶化・反応の熱は含めていません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.uncalibrated_instrument` | 校正していない計器を使っています。 | `game/scripts/elec_panel.gd:996`<br>`game/scripts/research_notebook.gd:2285` | ラベル・本文（`_render_records`） | なし |
| `research_notebook.notice_text.ph_unavailable` | この条件では pH を測れません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.equilibrium_unavailable` | この条件は、平衡を計算できる範囲の外です。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.ideal_filter` | ろ過は、結晶に液が付かない理想的な場合として計算しています。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.color_model_unavailable` | この条件では、指示薬の色を判定できません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.indicator_probe_approximation` | 指示薬は、溶液を変化させずに色だけを見るものとして扱っています。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.gas_reactions_not_modeled` | 気体の反応は計算に含めていません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.dry_residue_unidentified` | 乾燥した残留物の成分は、特定されていません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.evaporation_approximation` | 蒸発は、指定した熱の配分で決めた近似です。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.retained_mother_liquor_approximation` | 結晶に付く母液の量は、近似で決めています。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.wash_displacement_approximation` | 洗浄で液が入れ替わる割合は、近似で決めています。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.flame_probe_approximation` | 炎色反応は、色を見る定性的な確認です。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.concentrated_solution_extrapolation` | データのある範囲を超えた濃い溶液です。計算値は定量的には信頼できません。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.notice_text.text` | 計算上の注意があります（内容はこの画面では表示できません）。 | `game/scripts/research_notebook.gd:2285` | 表示文（`notice_text`） | なし |
| `research_notebook.form_dialog.ok_button_text` | 登録 | `game/scripts/research_notebook.gd:2292` | 確認ダイアログのボタン（`form_dialog`） | なし |
| `research_notebook.form_dialog.cancel_button_text` | 閉じる | `game/scripts/research_notebook.gd:2293` | 確認ダイアログの取消ボタン（`form_dialog`） | なし |
| `research_notebook.field_record.entry` | #%03d 第 %d 日 ▤ %sの踏査 | `game/scripts/research_notebook.gd:339` | 表示文（`field_title`） | `%03d`, `%d`, `%s` ← `[int(record.number), int(record.day), str(TranslationServer.translate(str(record.name_key)))]` |
| `research_notebook.field_record.kind` | 現地の記録 | `game/scripts/research_notebook.gd:371` | ラベル・本文（`_render_detail`） | なし |
| `research_notebook.operation_text.lead_chamber_factory` | 鉛室法の工場の運転 | `game/scripts/research_notebook.gd:1052` | 表示文（`operation_text`） | なし |
| `research_notebook.operation_text.limestone_factory` | 工場の実績（石灰石） | `game/scripts/research_notebook.gd:1054`<br>`game/scripts/research_notebook.gd:2187` | 表示文（`operation_text`） | なし |
| `research_notebook.preheater.instrument_ammonia` | アンモニアの量 | `game/scripts/research_notebook.gd:2188` | 表示文（`instrument_name`） | なし |
| `research_notebook.preheater.instrument_co2` | 予熱部で追い出した二酸化炭素 | `game/scripts/research_notebook.gd:2189` | 表示文（`instrument_name`） | なし |
| `research_notebook.preheater.instrument_carbonate` | 石灰を入れる段の液の炭酸 | `game/scripts/research_notebook.gd:2189` | 表示文（`instrument_name`） | なし |
| `research_notebook.preheater.instrument_limestone` | 製品 1 t あたりの石灰石 | `game/scripts/research_notebook.gd:2190` | 表示文（`instrument_name`） | なし |
| `research_notebook.parameter_name.lime_milk` | 石灰乳の濃さ | `game/scripts/research_notebook.gd:930` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.lime_tanks` | 石灰の段の槽の数 | `game/scripts/research_notebook.gd:931` | 表示文（`sample_code`） | なし |
| `research_notebook.parameter_name.lime_residence` | 石灰の段の滞留時間 | `game/scripts/research_notebook.gd:932` | 表示文（`sample_code`） | なし |
| `research_notebook.color_name.red_brown` | 赤褐色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.black` | 黒色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.grey` | 灰色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.color_name.silver_grey` | 銀灰色 | `game/scripts/research_notebook.gd:1574` | 表示文（`color_name`） | なし |
| `research_notebook.prediction_dialog.theoretical_stages` | 段数 / 段 | `game/scripts/research_notebook.gd:719` | 表示文（`_prediction_dialog`） | なし |

## research_work

画面・部品：research_work

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `research_work.time.minutes` | %d 分 | `game/scripts/research_jobs.gd:74` | 表示文（`time_text`） | `%d` ← `int(ceil(seconds` |
| `research_work.time.hours` | %.1f 時間 | `game/scripts/research_jobs.gd:76` | 表示文（`time_text`） | `%.1f` ← `(seconds` |
| `research_work.time.days` | %d 日 %d 時間 | `game/scripts/research_jobs.gd:78` | 表示文（`time_text`） | `%d`, `%d` ← `[hours / 24, hours % 24]` |
| `research_work.lab.station` | 研究支所（%s） | `game/scripts/research_jobs.gd:90` | 表示文（`lab_name`） | `%s` ← `RegionWorkspace.region_name(int(laboratory.get("region"` |
| `research_work.bench_name` | %s 実験台 %d | `game/scripts/research_jobs.gd:101` | 表示文（`bench_name`） | `%s`, `%d` ← `[lab_name(laboratory(research, lab_id)), bench]` |
| `research_work.status.queued` | 待ち | `game/scripts/research_jobs.gd:39` | 表示文 | なし |
| `research_work.status.running` | 作業中 | `game/scripts/research_jobs.gd:40` | 表示文 | なし |
| `research_work.status.completed` | 終わりました | `game/scripts/research_jobs.gd:41` | 表示文 | なし |
| `research_work.status.cancelled` | 取り消しました | `game/scripts/research_jobs.gd:42` | 表示文 | なし |
| `research_work.wait.bench` | 空いている実験台を待っています | `game/scripts/research_jobs.gd:45` | 表示文 | なし |
| `research_work.wait.sample_in_transit` | 試料が届くのを待っています | `game/scripts/research_jobs.gd:46` | 表示文 | なし |
| `research_work.wait.funds` | 資金が足りません | `game/scripts/research_jobs.gd:47` | 表示文 | なし |
| `research_work.wait.researchers` | 空いている研究員を待っています | `game/scripts/research_jobs.gd:48` | 表示文 | なし |
| `research_work.wait.sample_elsewhere` | 試料が別の場所にあります | `game/scripts/research_jobs.gd:49` | 表示文 | なし |
| `research_work.wait.conditions` | この試料では、この手順を行えません | `game/scripts/research_jobs.gd:50` | 表示文 | なし |
| `research_work.notice.no_funds` | 資金が足りないため、この作業を始められません。 | `game/scripts/research_jobs.gd:191` | 表示文（`notice_lines`） | なし |
| `research_work.notice.finished` | %s の作業が終わりました。結果を研究ノートに記録しました。 | `game/scripts/research_jobs.gd:189` | 表示文（`notice_lines`） | `%s` ← `bench_name(research` |
| `research_work.bar.status` | 研究 %d 件作業中 ／ %d 件待ち | `game/scripts/sandbox_bar.gd:263` | ラベル・本文（`_refresh_research`） | `%d`, `%d` ← `[running, waiting]` |
| `research_work.bar.idle` | 研究 作業なし | `game/scripts/sandbox_bar.gd:263` | ラベル・本文（`_refresh_research`） | なし |
| `research_work.window.title` | 研究所の作業 | `game/scripts/research_jobs.gd:210`<br>`game/scripts/research_jobs.gd:333` | ラベル・本文（`_ready`） | なし |
| `research_work.window.lab_line` | %s　実験台 %d 台　研究員 %d 人（日給 %s 銀） | `game/scripts/research_jobs.gd:277` | ラベル・本文（`_render_laboratory`） | `%s`, `%d`, `%d`, `%s` ← `[lab_name(lab), lab.benches.size(), int(lab.researchers), Bar.grouped(str(int(research.daily_wage)))]` |
| `research_work.window.expand` | 実験台を増やす（%s 銀） | `game/scripts/research_jobs.gd:282` | ボタン（`_render_laboratory`） | `%s` ← `cost` |
| `research_work.window.hire` | 研究員を雇う | `game/scripts/research_jobs.gd:283` | ボタン（`_render_laboratory`） | なし |
| `research_work.window.dismiss` | 研究員を解雇する | `game/scripts/research_jobs.gd:284` | ボタン（`_render_laboratory`） | なし |
| `research_work.confirm.expand` | 実験台を 1 台増やしますか？器具の費用は %s 銀です。 | `game/scripts/research_jobs.gd:282` | ボタン（`_render_laboratory`） | `%s` ← `cost` |
| `research_work.confirm.hire` | 研究員を 1 人雇いますか？日給 %s 銀を毎日払います。 | `game/scripts/research_jobs.gd:283` | ボタン（`_render_laboratory`） | `%s` ← `Bar.grouped(str(int(research.daily_wage)))` |
| `research_work.confirm.dismiss` | 研究員を 1 人解雇しますか？ | `game/scripts/research_jobs.gd:284` | ボタン（`_render_laboratory`） | なし |
| `research_work.job.line` | %s　%s | `game/scripts/research_jobs.gd:296`<br>`game/scripts/research_jobs.gd:312` | ラベル・本文（`_render_job`） | `%s`, `%s` ← `[job_name(job), status_text(str(job.status))]` |
| `research_work.job.detail` | 実験台 %d　第 %d 日に開始　第 %d 日に終わる見込み | `game/scripts/research_jobs.gd:177` | 表示文（`job_detail`） | `%d`, `%d`, `%d` ← `[bench, int(job.started_day), int(job.expected_day)]` |
| `research_work.job.detail_waiting` | 実験台 %d　%s | `game/scripts/research_jobs.gd:174` | 表示文（`job_detail`） | `%d`, `%s` ← `[bench, reason]` |
| `research_work.job.earlier` | 先にする | `game/scripts/research_jobs.gd:300` | ボタン（`_render_job`） | なし |
| `research_work.job.later` | 後にする | `game/scripts/research_jobs.gd:301` | ボタン（`_render_job`） | なし |
| `research_work.job.cancel` | 取り消す | `game/scripts/research_jobs.gd:302`<br>`game/scripts/research_jobs.gd:304` | ボタン（`_render_job`） | なし |
| `research_work.confirm.cancel_waiting` | この作業を取り消しますか？まだ始まっていないので、費用はかかりません。 | `game/scripts/research_jobs.gd:302` | ボタン（`_render_job`） | なし |
| `research_work.confirm.cancel_running` | この作業を取り消しますか？使った試薬と燃料は戻りません。ここまでの観察は研究ノートに残ります。 | `game/scripts/research_jobs.gd:304` | ボタン（`_render_job`） | なし |
| `research_work.refusal.researcher_working` | 作業中の研究員は解雇できません。 | `game/scripts/research_jobs.gd:21` | 表示文 | なし |
| `research_work.refusal.researcher_limit` | これ以上、研究員を雇えません。 | `game/scripts/research_jobs.gd:22` | 表示文 | なし |
| `research_work.refusal.bench_limit` | これ以上、実験台を増やせません。 | `game/scripts/research_jobs.gd:23` | 表示文 | なし |
| `research_work.refusal.bench_running` | 作業中の実験台は片付けられません。 | `game/scripts/research_jobs.gd:24` | 表示文 | なし |
| `research_work.refusal.queue_limit` | この実験台の待ちの作業がいっぱいです。 | `game/scripts/research_jobs.gd:25` | 表示文 | なし |
| `research_work.refusal.queue_order` | 入れ替える作業がありません。 | `game/scripts/research_jobs.gd:26` | 表示文 | なし |
| `research_work.refusal.already_stopping` | この作業は取り消しの途中です。 | `game/scripts/research_jobs.gd:27` | 表示文 | なし |
| `research_work.refusal.job_settled` | この作業はもう終わっています。 | `game/scripts/research_jobs.gd:28` | 表示文 | なし |
| `research_work.refusal.specimen_limit` | 保管できる試料の数がいっぱいです。 | `game/scripts/research_jobs.gd:29` | 表示文 | なし |
| `research_work.refusal.transport` | この試料は運べません。 | `game/scripts/research_jobs.gd:30` | 表示文 | なし |
| `research_work.refusal.batch` | 同じ手順を行う試料の指定が正しくありません。器具の数を超えているか、同じ試料が 2 回入っています。 | `game/scripts/research_jobs.gd:31` | 表示文 | なし |
| `research_work.refusal.procedure` | この手順は依頼できません。手順を見直してください。 | `game/scripts/research_jobs.gd:32` | 表示文 | なし |
| `research_work.refusal.description` | 作業の内容が正しくありません。手順を見直してください。 | `game/scripts/research_jobs.gd:33` | 表示文 | なし |
| `research_work.refusal.funds` | 実験台を増やす資金が足りません。 | `game/scripts/research_jobs.gd:34` | 表示文 | なし |
| `research_work.bench.laboratory` | 研究所 | `game/scripts/lab_bench.gd:1455` | ラベル・本文（`_build_research_header`） | なし |
| `research_work.bench.bench` | 実験台 | `game/scripts/lab_bench.gd:1460` | ラベル・本文（`_build_research_header`） | なし |
| `research_work.bench.free` | 実験台 %d（空き） | `game/scripts/lab_bench.gd:1705` | 表示文（`_render_research`） | `%d` |
| `research_work.bench.running` | 実験台 %d（作業中） | `game/scripts/lab_bench.gd:1707` | 表示文（`_render_research`） | `%d` |
| `research_work.bench.occupied` | 実験台 %d（試料あり） | `game/scripts/lab_bench.gd:1709` | 表示文（`_render_research`） | `%d` |
| `research_work.draft.title` | 下書きの手順 | `game/scripts/ceramics_panel.gd:374`<br>`game/scripts/dyeing_view.gd:361`<br>`game/scripts/elec_panel.gd:506`<br>`game/scripts/fertilizer_panel.gd:468`<br>`game/scripts/high_pressure_panel.gd:705`<br>`game/scripts/lab_bench.gd:1468`<br>`game/scripts/metallurgy_panel.gd:296`<br>`game/scripts/nitric_view.gd:417`<br>`game/scripts/organic_panel.gd:399`<br>`game/scripts/petroleum_lab_panel.gd:495`<br>`game/scripts/rayon_view.gd:542`<br>`game/scripts/resin_view.gd:560`<br>`game/scripts/rubber_view.gd:433`<br>`game/scripts/salt_cell_view.gd:350`<br>`game/scripts/soap_panel.gd:291` | ラベル・本文（`_build_samples`） | なし |
| `research_work.draft.number` | %d. | `game/scripts/ceramics_panel.gd:781`<br>`game/scripts/dyeing_view.gd:723`<br>`game/scripts/elec_panel.gd:783`<br>`game/scripts/fertilizer_panel.gd:1045`<br>`game/scripts/high_pressure_panel.gd:1215`<br>`game/scripts/lab_bench.gd:1559`<br>`game/scripts/metallurgy_panel.gd:674`<br>`game/scripts/nitric_view.gd:780`<br>`game/scripts/organic_panel.gd:710`<br>`game/scripts/petroleum_lab_panel.gd:955`<br>`game/scripts/rayon_view.gd:853`<br>`game/scripts/resin_view.gd:849`<br>`game/scripts/rubber_view.gd:726`<br>`game/scripts/salt_cell_view.gd:630`<br>`game/scripts/soap_panel.gd:618` | ラベル・本文（`_render_draft`） | `%d` ← `(index` |
| `research_work.draft.remove` | × | `game/scripts/ceramics_panel.gd:784`<br>`game/scripts/dyeing_view.gd:726`<br>`game/scripts/elec_panel.gd:786`<br>`game/scripts/high_pressure_panel.gd:1218`<br>`game/scripts/lab_bench.gd:1562`<br>`game/scripts/metallurgy_panel.gd:676`<br>`game/scripts/nitric_view.gd:783`<br>`game/scripts/organic_panel.gd:713`<br>`game/scripts/petroleum_lab_panel.gd:958`<br>`game/scripts/rayon_view.gd:856`<br>`game/scripts/resin_view.gd:852`<br>`game/scripts/rubber_view.gd:729`<br>`game/scripts/salt_cell_view.gd:633`<br>`game/scripts/soap_panel.gd:621` | ボタン（`_render_draft`） | なし |
| `research_work.draft.samples` | 同じ手順を行う試料の数 | `game/scripts/lab_bench.gd:1493` | ラベル・本文（`_build_draft`） | なし |
| `research_work.estimate.parts` | 見込み：準備 %s ／ 操作 %s ／ 分析 %s ／ 片付け %s | `game/scripts/lab_bench.gd:1632` | ラベル・本文（`_show_estimate`） | `%s`, `%s`, `%s`, `%s` ← `[ResearchJobs.time_text(float(t.prepare_seconds)), ResearchJobs.time_text(operating), ResearchJobs.time_text(float(t.analysis_seconds)), ResearchJobs.time_text(float(t.cleanup_seconds))]` |
| `research_work.estimate.hidden_note` | 乾燥・蒸発・ろ過の時間は、試料の水分と液の量で変わります。 | `game/scripts/lab_bench.gd:1509`<br>`game/scripts/research_panel_work.gd:96` | ラベル・本文（`_build_draft`） | なし |
| `research_work.draft.request` | 依頼する | `game/scripts/ceramics_panel.gd:384`<br>`game/scripts/dyeing_view.gd:370`<br>`game/scripts/elec_panel.gd:515`<br>`game/scripts/fertilizer_panel.gd:475`<br>`game/scripts/high_pressure_panel.gd:714`<br>`game/scripts/lab_bench.gd:1515`<br>`game/scripts/metallurgy_panel.gd:304`<br>`game/scripts/nitric_view.gd:426`<br>`game/scripts/organic_panel.gd:408`<br>`game/scripts/petroleum_lab_panel.gd:504`<br>`game/scripts/rayon_view.gd:551`<br>`game/scripts/resin_view.gd:569`<br>`game/scripts/rubber_view.gd:442`<br>`game/scripts/salt_cell_view.gd:359`<br>`game/scripts/soap_panel.gd:301` | ボタン（`_build_samples`） | なし |
| `research_work.draft.clear` | 下書きを消す | `game/scripts/ceramics_panel.gd:385`<br>`game/scripts/dyeing_view.gd:371`<br>`game/scripts/elec_panel.gd:516`<br>`game/scripts/fertilizer_panel.gd:476`<br>`game/scripts/high_pressure_panel.gd:715`<br>`game/scripts/lab_bench.gd:1517`<br>`game/scripts/metallurgy_panel.gd:305`<br>`game/scripts/nitric_view.gd:427`<br>`game/scripts/organic_panel.gd:409`<br>`game/scripts/petroleum_lab_panel.gd:505`<br>`game/scripts/rayon_view.gd:552`<br>`game/scripts/resin_view.gd:570`<br>`game/scripts/rubber_view.gd:443`<br>`game/scripts/salt_cell_view.gd:360`<br>`game/scripts/soap_panel.gd:302` | ボタン（`_build_samples`） | なし |
| `research_work.request.preparing` | 依頼の準備をしています… | `game/scripts/research_jobs.gd:121` | ラベル・本文（`preparing_label`） | なし |
| `research_work.bench.running_until` | 作業中：第 %d 日に終わる見込み | `game/scripts/lab_bench.gd:1718` | ラベル・本文（`_render_research`） | `%d` ← `int(job.expected_day)` |
| `research_work.bench.clear` | 試料を片付ける | `game/scripts/lab_bench.gd:1476` | 表示文（`_build_draft`） | なし |
| `research_work.bench.elsewhere` | この試料は %s にあります。研究所へ運ぶと第 %d 日に届きます。 | `game/scripts/lab_bench.gd:1731` | ラベル・本文（`_render_research`） | `%s`, `%d` ← `[RegionWorkspace.region_name(int(where.region)), int(quote.get("arrival_day", 0))]` |
| `research_work.bench.transport` | 運ぶ | `game/scripts/lab_bench.gd:1481` | 表示文（`_build_draft`） | なし |
| `research_work.panel.arrives` | 結果は第 %d 日に届きます | `game/scripts/research_panel_work.gd:80` | 表示文（`pending_text`） | `%d` ← `int(job.expected_day)` |
| `research_work.panel.run_days` | 運転の日数 | `game/scripts/research_panel_work.gd:127` | ラベル・本文（`run_days`） | なし |
| `research_work.panel.run_days_suffix` | 日 | `game/scripts/research_panel_work.gd:134` | 表示文（`run_days`） | なし |
| `research_work.panel.pilot_estimate` | 見込み：始動 %s ＋ 運転 %d 日 ＋ 分析 %s（第 %d 日に結果） | `game/scripts/research_panel_work.gd:93` | 表示文（`estimate_text`） | `%s`, `%d`, `%s`, `%d` ← `[ResearchJobs.time_text(float(t.startup_seconds)), pilot_days, ResearchJobs.time_text(float(t.analysis_seconds)), int(estimate.result_day)]` |
| `research_work.notebook.dates` | 第 %d 日 開始 → 第 %d 日 完了 | `game/scripts/ceramics_panel.gd:1019`<br>`game/scripts/dyeing_view.gd:1010`<br>`game/scripts/elec_panel.gd:990`<br>`game/scripts/fertilizer_panel.gd:1278`<br>`game/scripts/high_pressure_panel.gd:1528`<br>`game/scripts/metallurgy_panel.gd:901`<br>`game/scripts/nitric_view.gd:1043`<br>`game/scripts/organic_panel.gd:970`<br>`game/scripts/petroleum_lab_panel.gd:1226`<br>`game/scripts/rayon_view.gd:1141`<br>`game/scripts/research_jobs.gd:180`<br>`game/scripts/research_notebook.gd:307`<br>`game/scripts/research_notebook.gd:385`<br>`game/scripts/resin_view.gd:1144`<br>`game/scripts/rubber_view.gd:976`<br>`game/scripts/salt_cell_view.gd:894`<br>`game/scripts/soap_panel.gd:834` | ラベル・本文（`_render_records`） | `%d`, `%d` ← `[int(span.started_day), int(span.completed_day)]` |
| `research_work.notebook.cancelled` | 途中で取り消しました（ここまでの観察） | `game/scripts/research_notebook.gd:389` | ラベル・本文（`_render_detail`） | なし |
| `research_work.notebook.entry` | #%03d  %s<br>%s<br>%s ／ 操作 %d 回 | `game/scripts/research_notebook.gd:307` | ラベル・本文（`_render_records`） | `%03d`, `%s`, `%s`, `%s`, `%d` ← `[int(meta.id), tr("research_work.notebook.dates") % [int(worked.started_day), int(worked.completed_day)]` |
| `research_work.job.bench_name` | %s の実験（%d 操作） | `game/scripts/research_jobs.gd:147` | 表示文（`job_name`） | `%s`, `%d` ← `[sample, int(name.get("operations", 0))]` |
| `research_work.job.bench_name_many` | %s ほか %d 試料の実験（%d 操作） | `game/scripts/research_jobs.gd:146` | 表示文（`job_name`） | `%s`, `%d`, `%d` ← `[sample, int(name.samples) - 1, int(name.get("operations", 0))]` |
| `research_work.job.panel_name` | %s：%s | `game/scripts/dyeing_view.gd:1280`<br>`game/scripts/elec_panel.gd:1067`<br>`game/scripts/high_pressure_panel.gd:1646`<br>`game/scripts/nitric_view.gd:1127`<br>`game/scripts/organic_panel.gd:1036`<br>`game/scripts/petroleum_lab_panel.gd:1310`<br>`game/scripts/rayon_view.gd:1231`<br>`game/scripts/research_jobs.gd:143`<br>`game/scripts/resin_view.gd:1220`<br>`game/scripts/rubber_view.gd:1058`<br>`game/scripts/salt_cell_view.gd:1042` | 表示文（`_batch_heading`） | `%s`, `%s` ← `[tr("organic_panel.title"), SavedText.action_name(action)]` |
| `research_work.refusal.panel_busy` | この画面の作業が終わるまで、次の実験は依頼できません。 | `game/scripts/research_jobs.gd:35` | 表示文 | なし |
| `research_work.refusal.specimen_busy` | 作業に使っている試料は片付けられません。 | `game/scripts/research_jobs.gd:36` | 表示文 | なし |
| `research_work.bar.short` | 研究 %d／%d | `game/scripts/sandbox_bar.gd:268` | ラベル・本文（`_refresh_research`） | `%d`, `%d` ← `[running, waiting]` |
| `research_work.bar.tooltip` | 作業中 %d 件、待ち %d 件。押すと研究所の作業を開きます。 | `game/scripts/sandbox_bar.gd:269` | ツールチップ（`_refresh_research`） | `%d`, `%d` ← `[running, waiting]` |
| `research_work.estimate.total_line` | 合計 %s（第 %d 日に結果） | `game/scripts/lab_bench.gd:1635` | 表示文（`_show_estimate`） | `%s`, `%d` ← `SandboxBar.grouped(str(int(estimate.cost)))` |
| `research_work.estimate.total_line_minimum` | 合計 %s 以上（第 %d 日以降に結果） | `game/scripts/lab_bench.gd:1635` | 表示文（`_show_estimate`） | `%s`, `%d` ← `SandboxBar.grouped(str(int(estimate.cost)))` |
| `research_work.estimate.materials` | 試薬と燃料 約 %s 銀 | `game/scripts/lab_bench.gd:1637` | ラベル・本文（`_show_estimate`） | `%s` ← `SandboxBar.grouped(str(int(estimate.cost)))` |
| `research_work.panel.estimate_time` | 見込み：%s（第 %d 日に結果） | `game/scripts/research_panel_work.gd:97` | 表示文（`estimate_text`） | `%s`, `%d` ← `[ResearchJobs.time_text(total), int(estimate.result_day)]` |
| `research_work.panel.estimate_time_minimum` | 見込み：%s 以上（第 %d 日以降に結果） | `game/scripts/research_panel_work.gd:96` | 表示文（`estimate_text`） | `%s`, `%d` ← `[ResearchJobs.time_text(total), int(estimate.result_day)]` |
| `research_work.panel.materials` | 材料 約 %s 銀 | `game/scripts/research_panel_work.gd:91` | 表示文（`estimate_text`） | `%s` ← `Bar.grouped(str(int(estimate.cost)))` |

## resin_panel

画面・部品：resin_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `resin_panel.op.distill` | 木を乾留する | `game/scripts/research_notebook.gd:1204`<br>`game/scripts/resin_view.gd:92` | 表示文（`operation_text`） | なし |
| `resin_panel.op.oxidize` | メタノールを酸化する | `game/scripts/research_notebook.gd:1205`<br>`game/scripts/resin_view.gd:93` | 表示文（`operation_text`） | なし |
| `resin_panel.op.hexa` | ヘキサをつくる | `game/scripts/research_notebook.gd:1206`<br>`game/scripts/resin_view.gd:94`<br>`game/scripts/saved_text.gd:206` | 表示文（`operation_text`） | なし |
| `resin_panel.op.condense` | フェノールとホルマリンを縮合する | `game/scripts/research_notebook.gd:1207`<br>`game/scripts/resin_view.gd:95`<br>`game/scripts/saved_text.gd:207` | 表示文（`operation_text`） | なし |
| `resin_panel.op.compound` | 木粉を混ぜる | `game/scripts/research_notebook.gd:1208`<br>`game/scripts/resin_view.gd:96`<br>`game/scripts/saved_text.gd:208` | 表示文（`operation_text`） | なし |
| `resin_panel.op.cure` | 硬化させる | `game/scripts/research_notebook.gd:1211`<br>`game/scripts/resin_view.gd:97`<br>`game/scripts/saved_text.gd:209` | 表示文（`operation_text`） | なし |
| `resin_panel.op.milk` | 乳からカゼインを取る | `game/scripts/research_notebook.gd:1212`<br>`game/scripts/resin_view.gd:98` | 表示文（`operation_text`） | なし |
| `resin_panel.op.harden` | カゼインをホルマリンで硬化させる | `game/scripts/research_notebook.gd:1213`<br>`game/scripts/resin_view.gd:99` | 表示文（`operation_text`） | なし |
| `resin_panel.op.solvent` | 溶剤に浸す | `game/scripts/research_notebook.gd:1214`<br>`game/scripts/resin_view.gd:100` | 表示文（`operation_text`） | なし |
| `resin_panel.op.heat` | 加熱して軟らかさを見る | `game/scripts/research_notebook.gd:1215`<br>`game/scripts/resin_view.gd:101` | 表示文（`operation_text`） | なし |
| `resin_panel.op.absorption` | 水に浸して吸水を測る | `game/scripts/research_notebook.gd:2240` | 表示文（`instrument_name`） | なし |
| `resin_panel.op.strength` | 強さと比重を測る | `game/scripts/research_notebook.gd:2241`<br>`game/scripts/research_notebook.gd:2242` | 表示文（`instrument_name`） | なし |
| `resin_panel.op.insulation` | 絶縁を測る | `game/scripts/research_notebook.gd:2243` | 表示文（`instrument_name`） | なし |
| `resin_panel.op.measure` | 試験片を測る（吸水・強さ・表面抵抗） | `game/scripts/research_notebook.gd:1217`<br>`game/scripts/resin_view.gd:102`<br>`game/scripts/saved_text.gd:217` | 表示文（`operation_text`） | なし |
| `resin_panel.input.catalyst` | 触媒 | `game/scripts/resin_view.gd:487`<br>`game/scripts/resin_view.gd:830` | 表示文（`_build_operations`） | なし |
| `resin_panel.catalyst.none` | なし | `game/scripts/resin_view.gd:154`<br>`game/scripts/resin_view.gd:489`<br>`game/scripts/resin_view.gd:657` | 表示文 | なし |
| `resin_panel.catalyst.ammonia` | アンモニア | `game/scripts/resin_view.gd:154`<br>`game/scripts/resin_view.gd:490` | 表示文 | なし |
| `resin_panel.catalyst.acid` | 酸 | `game/scripts/resin_view.gd:154`<br>`game/scripts/resin_view.gd:491` | 表示文 | なし |
| `resin_panel.input.ratio` | ホルマリンとフェノールの比 %s | `game/scripts/resin_view.gd:486`<br>`game/scripts/resin_view.gd:829` | 表示文（`_build_operations`） | `%s` |
| `resin_panel.input.pressure` | 圧力 | `game/scripts/resin_view.gd:508` | 表示文（`_build_operations`） | なし |
| `resin_panel.pressure.normal` | 常圧 | `game/scripts/resin_view.gd:511`<br>`game/scripts/resin_view.gd:814` | 表示文（`_build_operations`） | なし |
| `resin_panel.pressure.raised` | 加圧（%s atm） | `game/scripts/resin_view.gd:511`<br>`game/scripts/resin_view.gd:814` | 表示文（`_build_operations`） | `%s` ← `Metallurgy._number_text(float(atm))` |
| `resin_panel.input.filler` | 木粉 %s %% | `game/scripts/resin_view.gd:500`<br>`game/scripts/resin_view.gd:832` | 表示文（`_build_operations`） | `%s`, `%%` |
| `resin_panel.input.bath` | ホルマリンの濃さ %s %% | `game/scripts/resin_view.gd:532`<br>`game/scripts/resin_view.gd:533`<br>`game/scripts/resin_view.gd:837` | 選択肢（`_build_operations`） | `%s`, `%%` ← `"20"` |
| `resin_panel.input.days` | 浸す日数 %d 日 | `game/scripts/resin_view.gd:537`<br>`game/scripts/resin_view.gd:816` | 選択肢（`_build_operations`） | `%d` ← `int(round(float(days)))` |
| `resin_panel.material.wood_broadleaf` | 木材（広葉樹） | `game/scripts/rayon_view.gd:24`<br>`game/scripts/rayon_view.gd:40`<br>`game/scripts/resin_view.gd:24`<br>`game/scripts/resin_view.gd:49` | 表示文 | なし |
| `resin_panel.material.wood_conifer` | 木材（針葉樹） | `game/scripts/rayon_view.gd:25`<br>`game/scripts/rayon_view.gd:41`<br>`game/scripts/resin_view.gd:25`<br>`game/scripts/resin_view.gd:50` | 表示文 | なし |
| `resin_panel.material.skim_milk` | 脱脂乳 | `game/scripts/resin_view.gd:31`<br>`game/scripts/resin_view.gd:51` | 表示文 | なし |
| `resin_panel.material.pyroligneous` | 木酢液 | `game/scripts/resin_view.gd:34`<br>`game/scripts/resin_view.gd:52` | 表示文 | なし |
| `resin_panel.material.wood_tar` | 木タール | `game/scripts/resin_view.gd:35`<br>`game/scripts/resin_view.gd:53` | 表示文 | なし |
| `resin_panel.material.methanol` | メタノール | `game/scripts/resin_view.gd:26`<br>`game/scripts/resin_view.gd:54`<br>`game/scripts/resin_view.gd:546`<br>`game/scripts/resin_view.gd:839` | 表示文 | なし |
| `resin_panel.material.formalin` | ホルマリン（約 40 %） | `game/scripts/resin_view.gd:27`<br>`game/scripts/resin_view.gd:36`<br>`game/scripts/resin_view.gd:55` | 表示文 | なし |
| `resin_panel.material.formalin_20` | ホルマリン（約 20 %） | `game/scripts/resin_view.gd:28`<br>`game/scripts/resin_view.gd:56`<br>`game/scripts/resin_view.gd:534` | 表示文 | なし |
| `resin_panel.material.hexa` | ヘキサ | `game/scripts/resin_view.gd:30`<br>`game/scripts/resin_view.gd:37`<br>`game/scripts/resin_view.gd:57`<br>`game/scripts/resin_view.gd:502` | 表示文 | なし |
| `resin_panel.material.phenol` | フェノール | `game/scripts/resin_view.gd:29`<br>`game/scripts/resin_view.gd:58` | 表示文 | なし |
| `resin_panel.material.resol_a` | 初期の縮合物（A） | `game/scripts/resin_view.gd:59` | 表示文 | なし |
| `resin_panel.material.resol_b` | 中間の樹脂（B） | `game/scripts/resin_view.gd:60` | 表示文 | なし |
| `resin_panel.material.novolak` | ノボラック | `game/scripts/resin_view.gd:61` | 表示文 | なし |
| `resin_panel.material.cured_foamed` | 泡だらけの樹脂 | `game/scripts/resin_view.gd:62` | 表示文 | なし |
| `resin_panel.material.cured` | 硬化したフェノール樹脂 | `game/scripts/resin_view.gd:63` | 表示文 | なし |
| `resin_panel.material.cured_filled` | 木粉入りのフェノール樹脂 | `game/scripts/resin_view.gd:64` | 表示文 | なし |
| `resin_panel.material.dry_casein` | 乾燥カゼイン | `game/scripts/resin_view.gd:43`<br>`game/scripts/resin_view.gd:65` | 表示文 | なし |
| `resin_panel.material.casein_plastic` | 硬化したカゼイン樹脂 | `game/scripts/resin_view.gd:44`<br>`game/scripts/resin_view.gd:66` | 表示文 | なし |
| `resin_panel.material.charcoal` | 木炭 | `game/scripts/rayon_view.gd:26`<br>`game/scripts/rayon_view.gd:42`<br>`game/scripts/resin_view.gd:33`<br>`game/scripts/resin_view.gd:67` | 表示文 | なし |
| `resin_panel.material.acetic_acid` | 酢酸 | `game/scripts/resin_view.gd:32`<br>`game/scripts/resin_view.gd:68`<br>`game/scripts/resin_view.gd:523`<br>`game/scripts/resin_view.gd:835` | 表示文 | なし |
| `resin_panel.look.viscous` | 琥珀色の粘い液 | `game/scripts/resin_view.gd:128` | 表示文 | なし |
| `resin_panel.look.brittle_solid` | もろい固体 | `game/scripts/resin_view.gd:129` | 表示文 | なし |
| `resin_panel.look.elastic_b` | 弾力のある中間体 | `game/scripts/resin_view.gd:130` | 表示文 | なし |
| `resin_panel.look.foam` | 泡だらけで穴の多い塊 | `game/scripts/resin_view.gd:131` | 表示文 | なし |
| `resin_panel.look.plate` | 硬く光沢のある板 | `game/scripts/resin_view.gd:132`<br>`game/scripts/resin_view.gd:133` | 表示文 | なし |
| `resin_panel.look.milky` | 白い液 | `game/scripts/resin_view.gd:134` | 表示文 | なし |
| `resin_panel.look.curd` | 白い凝乳 | `game/scripts/resin_view.gd:135` | 表示文 | なし |
| `resin_panel.look.horn` | 角のような半透明の板 | `game/scripts/resin_view.gd:136` | 表示文 | なし |
| `resin_panel.look.charcoal` | 黒い炭 | `game/scripts/resin_view.gd:137`<br>`game/scripts/resin_view.gd:138` | 表示文 | なし |
| `resin_panel.look.pyroligneous` | 褐色の液 | `game/scripts/resin_view.gd:259` | 表示文（`seen_text`） | なし |
| `resin_panel.look.tar` | 黒い粘い液 | `game/scripts/resin_view.gd:139` | 表示文 | なし |
| `resin_panel.solvent.dissolves` | 溶ける | `game/scripts/resin_view.gd:142` | 表示文 | なし |
| `resin_panel.solvent.swells` | 膨れる | `game/scripts/resin_view.gd:143`<br>`game/scripts/resin_view.gd:144` | 表示文 | なし |
| `resin_panel.solvent.insoluble` | 溶けない | `game/scripts/resin_view.gd:145` | 表示文 | なし |
| `resin_panel.heat.melts` | 溶ける | `game/scripts/resin_view.gd:148` | 表示文 | なし |
| `resin_panel.heat.softens` | 軟らかくなる | `game/scripts/resin_view.gd:149`<br>`game/scripts/resin_view.gd:150` | 表示文 | なし |
| `resin_panel.heat.rigid` | 軟らかくならない | `game/scripts/resin_view.gd:151`<br>`game/scripts/resin_view.gd:152` | 表示文 | なし |
| `resin_panel.reading.gravity` | 比重 %s | `game/scripts/resin_view.gd:297` | 表示文（`reading_line`） | `%s` ← `("` |
| `resin_panel.reading.tensile` | 引張強さ %s MPa | `game/scripts/resin_view.gd:295` | 表示文（`reading_line`） | `%s` ← `("` |
| `resin_panel.reading.absorption` | 24 時間の吸水 %s %% | `game/scripts/resin_view.gd:293` | 表示文（`reading_line`） | `%s`, `%%` ← `("` |
| `resin_panel.reading.resistance` | 表面抵抗 %s Ω | `game/scripts/research_notebook.gd:1021`<br>`game/scripts/resin_view.gd:299` | 表示文（`quantity_text`） | `%s` ← `str(resin._scientific_text(float(reading.get("value"` |
| `resin_panel.refusal.catalyst` | 触媒が扱える範囲の外です。 | `game/scripts/resin_view.gd:121` | 表示文 | なし |
| `resin_panel.refusal.temperature` | 温度が扱える範囲の外です。 | `game/scripts/rayon_view.gd:98`<br>`game/scripts/resin_view.gd:118` | 表示文 | なし |
| `resin_panel.refusal.pressure` | 圧力が扱える範囲の外です。 | `game/scripts/resin_view.gd:119` | 表示文 | なし |
| `resin_panel.refusal.ratio` | 比が扱える範囲の外です。 | `game/scripts/resin_view.gd:120` | 表示文 | なし |
| `resin_panel.refusal.kind` | この試料は、この操作に使えません。 | `game/scripts/rayon_view.gd:95`<br>`game/scripts/resin_view.gd:114`<br>`game/scripts/resin_view.gd:115` | 表示文 | なし |
| `resin_panel.refusal.unmeasured` | この条件は、史料に測定がありません。 | `game/scripts/resin_view.gd:122`<br>`game/scripts/resin_view.gd:123` | 表示文 | なし |
| `resin_panel.refusal.busy` | この容器は使用中です。 | `game/scripts/rayon_view.gd:96`<br>`game/scripts/rayon_view.gd:97`<br>`game/scripts/resin_view.gd:116`<br>`game/scripts/resin_view.gd:117` | 表示文 | なし |
| `resin_panel.refusal.short` | 材料が足りません。 | `game/scripts/rayon_view.gd:94`<br>`game/scripts/resin_view.gd:113` | 表示文 | なし |
| `resin_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/rayon_view.gd:92`<br>`game/scripts/rayon_view.gd:93`<br>`game/scripts/resin_view.gd:110`<br>`game/scripts/resin_view.gd:111`<br>`game/scripts/resin_view.gd:112` | 表示文 | なし |
| `resin_panel.note.toxic` | フェノールとホルムアルデヒドは有毒です。 | `game/scripts/resin_view.gd:455` | 表示文（`_build_operations`） | なし |
| `resin_panel.note.density` | 木粉を入れない樹脂の比重は、史料に測定がありません。 | `game/scripts/resin_view.gd:555` | 表示文（`_build_operations`） | なし |
| `resin_panel.note.conifer` | 針葉樹の乾留の収率は、史料からの推算（暫定）です。 | `game/scripts/resin_view.gd:463` | 表示文（`_build_operations`） | なし |
| `resin_panel.note.casein` | カゼインの硬化には、ホルマリンに長く浸す必要があります。 | `game/scripts/resin_view.gd:528` | 表示文（`_build_operations`） | なし |
| `resin_panel.method.distill` | 木の乾留 | `game/scripts/saved_text.gd:204` | 表示文 | なし |
| `resin_panel.method.oxidize` | メタノールの酸化 | `game/scripts/saved_text.gd:205` | 表示文 | なし |
| `resin_panel.method.milk` | カゼインの分離 | `game/scripts/saved_text.gd:210` | 表示文 | なし |
| `resin_panel.method.harden` | カゼインの硬化 | `game/scripts/saved_text.gd:211` | 表示文 | なし |
| `resin_panel.method.solvent` | 溶剤の試験 | `game/scripts/saved_text.gd:212` | 表示文 | なし |
| `resin_panel.method.heat` | 加熱の試験 | `game/scripts/saved_text.gd:213` | 表示文 | なし |
| `resin_panel.method.absorption` | 吸水の試験 | `game/scripts/saved_text.gd:214`<br>`game/scripts/saved_text.gd:526` | 表示文 | なし |
| `resin_panel.method.strength` | 強さの測定 | `game/scripts/saved_text.gd:215`<br>`game/scripts/saved_text.gd:527` | 表示文 | なし |
| `resin_panel.method.insulation` | 絶縁の測定 | `game/scripts/saved_text.gd:216` | 表示文 | なし |
| `resin_panel.predict.gravity` | 予測する比重 %s | `game/scripts/resin_view.gd:1018` | 表示文（`number_spec`） | `%s` ← `("` |
| `resin_panel.predict.absorption` | 予測する吸水 %s %% | `game/scripts/resin_view.gd:1007` | 表示文（`number_spec`） | `%s`, `%%` ← `("` |
| `resin_panel.predict.tensile` | 予測する引張強さ %s MPa | `game/scripts/resin_view.gd:1013` | 表示文（`number_spec`） | `%s` ← `("` |
| `resin_panel.target.gravity` | 比重 | `game/scripts/resin_view.gd:155` | 表示文 | なし |
| `resin_panel.target.absorption` | 吸水 | `game/scripts/resin_view.gd:155` | 表示文 | なし |
| `resin_panel.target.tensile` | 引張強さ | `game/scripts/resin_view.gd:155` | 表示文 | なし |

## rubber_panel

画面・部品：rubber_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `rubber_panel.op.pour` | 注ぐ | `game/scripts/rayon_view.gd:1203`<br>`game/scripts/research_notebook.gd:1190`<br>`game/scripts/research_notebook.gd:1202`<br>`game/scripts/research_notebook.gd:1220`<br>`game/scripts/rubber_view.gd:60`<br>`game/scripts/saved_text.gd:200`<br>`game/scripts/saved_text.gd:234` | 表示文（`_render_entry`） | なし |
| `rubber_panel.op.coagulate` | 酢酸で凝固させる | `game/scripts/research_notebook.gd:1192`<br>`game/scripts/rubber_view.gd:58` | 表示文（`operation_text`） | なし |
| `rubber_panel.op.mill` | 硫黄を練り込む | `game/scripts/research_notebook.gd:1193`<br>`game/scripts/rubber_view.gd:59` | 表示文（`operation_text`） | なし |
| `rubber_panel.op.cure` | 加硫する | `game/scripts/research_notebook.gd:1196`<br>`game/scripts/rubber_view.gd:61` | 表示文（`operation_text`） | なし |
| `rubber_panel.op.assay` | 結合硫黄を定量する | `game/scripts/research_notebook.gd:1197`<br>`game/scripts/rubber_view.gd:62` | 表示文（`operation_text`） | なし |
| `rubber_panel.op.swell` | 溶媒に浸す | `game/scripts/research_notebook.gd:1198`<br>`game/scripts/rubber_view.gd:63` | 表示文（`operation_text`） | なし |
| `rubber_panel.op.stretch` | 手で伸ばす | `game/scripts/research_notebook.gd:1199`<br>`game/scripts/rubber_view.gd:64` | 表示文（`operation_text`） | なし |
| `rubber_panel.work.cure` | 加硫 | `game/scripts/saved_text.gd:195` | 表示文 | なし |
| `rubber_panel.work.assay` | 結合硫黄の定量 | `game/scripts/saved_text.gd:196` | 表示文 | なし |
| `rubber_panel.work.mill` | 硫黄の練り込み | `game/scripts/saved_text.gd:197` | 表示文 | なし |
| `rubber_panel.work.coagulate` | 凝固 | `game/scripts/saved_text.gd:198` | 表示文 | なし |
| `rubber_panel.work.trial` | 膨れと伸びの試験 | `game/scripts/saved_text.gd:199` | 表示文 | なし |
| `rubber_panel.material.rubber_latex` | 乳液の木の乳液 | `game/scripts/rubber_view.gd:38` | 表示文 | なし |
| `rubber_panel.material.latex_serum` | 乳漿 | `game/scripts/rubber_view.gd:30`<br>`game/scripts/rubber_view.gd:39` | 表示文 | なし |
| `rubber_panel.material.raw_rubber` | 生ゴム | `game/scripts/rubber_view.gd:29`<br>`game/scripts/rubber_view.gd:40` | 表示文 | なし |
| `rubber_panel.material.rubber_sulfur_mix` | 硫黄を練り込んだゴム | `game/scripts/rubber_view.gd:41` | 表示文 | なし |
| `rubber_panel.material.soft_vulcanized_rubber` | 加硫ゴム | `game/scripts/rubber_view.gd:42` | 表示文 | なし |
| `rubber_panel.material.ebonite` | エボナイト | `game/scripts/rubber_view.gd:43` | 表示文 | なし |
| `rubber_panel.material.rubber_acetone_extract` | アセトンの抽出液 | `game/scripts/rubber_view.gd:44` | 表示文 | なし |
| `rubber_panel.material.acetic_acid` | 酢酸 | `game/scripts/rubber_view.gd:45` | 表示文 | なし |
| `rubber_panel.name.latex_stock` | 乳液の在庫 | `game/scripts/rubber_view.gd:22` | 表示文 | なし |
| `rubber_panel.name.acid_stock` | 酢酸の在庫 | `game/scripts/rubber_view.gd:23` | 表示文 | なし |
| `rubber_panel.name.sulphur_stock` | 硫黄の在庫 | `game/scripts/rubber_view.gd:24` | 表示文 | なし |
| `rubber_panel.kind.mix` | 練った生地 | `game/scripts/rubber_view.gd:31` | 表示文 | なし |
| `rubber_panel.kind.piece` | 試料 | `game/scripts/rubber_view.gd:32` | 表示文 | なし |
| `rubber_panel.kind.extract` | 抽出液 | `game/scripts/rubber_view.gd:33` | 表示文 | なし |
| `rubber_panel.kind.received` | 受け取った品 | `game/scripts/rubber_view.gd:34` | 表示文 | なし |
| `rubber_panel.name.numbered` | %s %d | `game/scripts/rayon_view.gd:199`<br>`game/scripts/resin_view.gd:224`<br>`game/scripts/rubber_view.gd:185` | 表示文（`container_name`） | `%s`, `%d` ← `[kind, int(number)]` |
| `rubber_panel.look.latex` | 白い乳液 | `game/scripts/rubber_view.gd:106` | 表示文 | なし |
| `rubber_panel.look.serum` | 澄んだ乳漿 | `game/scripts/rubber_view.gd:107` | 表示文 | なし |
| `rubber_panel.look.raw_rubber` | 黄褐色のかたまり | `game/scripts/rubber_view.gd:108` | 表示文 | なし |
| `rubber_panel.look.sulphur_mix` | 黄色い粉の混じった生地 | `game/scripts/rubber_view.gd:109` | 表示文 | なし |
| `rubber_panel.look.soft_rubber` | 弾力のある灰褐色のゴム | `game/scripts/rubber_view.gd:110` | 表示文 | なし |
| `rubber_panel.look.ebonite` | 黒く硬い板 | `game/scripts/rubber_view.gd:111` | 表示文 | なし |
| `rubber_panel.look.acetone_extract` | 黄色みのある液 | `game/scripts/rubber_view.gd:112` | 表示文 | なし |
| `rubber_panel.look.acetic_acid` | 酢のにおいのする無色の液 | `game/scripts/rubber_view.gd:113` | 表示文 | なし |
| `rubber_panel.look.sulphur` | 黄色い粉 | `game/scripts/rubber_view.gd:114` | 表示文 | なし |
| `rubber_panel.look.unknown` | 見分けられない | `game/scripts/rubber_view.gd:115` | 表示文 | なし |
| `rubber_panel.line.swelling` | 溶媒に浸すと：%s | `game/scripts/rubber_view.gd:228` | 表示文（`seen_text`） | `%s` ← `str(TranslationServer.translate(SWELLING` |
| `rubber_panel.line.stretch` | 手で伸ばすと：%s | `game/scripts/rubber_view.gd:230` | 表示文（`seen_text`） | `%s` ← `str(TranslationServer.translate(STRETCH` |
| `rubber_panel.swelling.swells_and_dissolves` | 膨れて溶ける | `game/scripts/rubber_view.gd:118` | 表示文 | なし |
| `rubber_panel.swelling.swells_undissolved` | 膨れるが溶けない | `game/scripts/rubber_view.gd:119` | 表示文 | なし |
| `rubber_panel.swelling.hardly_swells` | ほとんど膨れない | `game/scripts/rubber_view.gd:120` | 表示文 | なし |
| `rubber_panel.stretch.plastic_tacky` | 伸びたまま戻らず、べたつく | `game/scripts/rubber_view.gd:123` | 表示文 | なし |
| `rubber_panel.stretch.weak_stretchy` | よく伸びるが弱い | `game/scripts/rubber_view.gd:124` | 表示文 | なし |
| `rubber_panel.stretch.elastic` | よく伸びて元に戻る | `game/scripts/rubber_view.gd:125` | 表示文 | なし |
| `rubber_panel.stretch.stiffer` | 硬めで、伸びにくい | `game/scripts/rubber_view.gd:126` | 表示文 | なし |
| `rubber_panel.stretch.hard` | 硬く、ほとんど伸びない | `game/scripts/rubber_view.gd:127` | 表示文 | なし |
| `rubber_panel.reading.sulphur` | 結合硫黄 %s %% | `game/scripts/rubber_view.gd:245` | 表示文（`reading_line`） | `%s`, `%%` ← `elec._measure_text(reading` |
| `rubber_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/rubber_view.gd:85` | 表示文 | なし |
| `rubber_panel.refusal.short` | 材料が足りません。 | `game/scripts/rubber_view.gd:86` | 表示文 | なし |
| `rubber_panel.refusal.charge_range` | 量が扱える範囲の外です。 | `game/scripts/rubber_view.gd:87` | 表示文 | なし |
| `rubber_panel.refusal.not_latex` | 乳液を選んでください。 | `game/scripts/rubber_view.gd:88` | 表示文 | なし |
| `rubber_panel.refusal.not_acid` | 酢酸を選んでください。 | `game/scripts/rubber_view.gd:89` | 表示文 | なし |
| `rubber_panel.refusal.acid_dose` | 酢酸の量が範囲の外です。 | `game/scripts/rubber_view.gd:90` | 表示文 | なし |
| `rubber_panel.refusal.not_raw_rubber` | 生ゴムを選んでください。 | `game/scripts/rubber_view.gd:91` | 表示文 | なし |
| `rubber_panel.refusal.not_sulphur` | 硫黄を選んでください。 | `game/scripts/rubber_view.gd:92` | 表示文 | なし |
| `rubber_panel.refusal.not_mix` | 硫黄を練り込んだゴムを選んでください。 | `game/scripts/rubber_view.gd:93` | 表示文 | なし |
| `rubber_panel.refusal.already_cured` | このゴムはもう加硫しています。 | `game/scripts/rubber_view.gd:94` | 表示文 | なし |
| `rubber_panel.refusal.recipe_unmeasured` | この硫黄の割合は、史料に測定がありません。 | `game/scripts/rubber_view.gd:95` | 表示文 | なし |
| `rubber_panel.refusal.temperature_unmeasured` | この温度は、史料に測定がありません。 | `game/scripts/rubber_view.gd:96` | 表示文 | なし |
| `rubber_panel.refusal.time_unmeasured` | この時間は、史料に測定がありません。 | `game/scripts/rubber_view.gd:97` | 表示文 | なし |
| `rubber_panel.refusal.source_conflict` | この条件は、史料の表と図の値が食い違うため扱えません。 | `game/scripts/rubber_view.gd:98` | 表示文 | なし |
| `rubber_panel.refusal.not_rubber` | ゴムの試料を選んでください。 | `game/scripts/rubber_view.gd:99` | 表示文 | なし |
| `rubber_panel.refusal.sample_range` | 試料の量が範囲の外です。 | `game/scripts/rubber_view.gd:100` | 表示文 | なし |
| `rubber_panel.refusal.same_container` | 同じ容器は選べません。 | `game/scripts/rubber_view.gd:101` | 表示文 | なし |
| `rubber_panel.refusal.container_busy` | この容器は使用中です。 | `game/scripts/rubber_view.gd:102` | 表示文 | なし |
| `rubber_panel.refusal.mix_rubber` | ゴムのかたまりは注ぎ足せません。先に切り分けてください。 | `game/scripts/rubber_view.gd:103` | 表示文 | なし |
| `rubber_panel.note.cure` | 加硫は、史料（Weber 1902）に測定のある条件だけを選べます。 | `game/scripts/rubber_view.gd:401` | 表示文（`_build_operations`） | なし |
| `rubber_panel.note.trial` | 膨れと伸びは観察の段階で、数値ではありません。 | `game/scripts/rubber_view.gd:424` | 表示文（`_build_operations`） | なし |
| `rubber_panel.note.assay` | 結合硫黄の読みは、抽出に残るたんぱく質のぶん少なめに出ます。 | `game/scripts/rubber_view.gd:412` | 表示文（`_build_operations`） | なし |
| `rubber_panel.predict_sulphur` | 予測する結合硫黄 %s %% | `game/scripts/rubber_view.gd:880` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |

## salt_panel

画面・部品：salt_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `salt_panel.tab` | 食塩の電気分解 | `game/scripts/elec_panel.gd:252` | ボタン（`_ready`） | なし |
| `salt_panel.section.cell` | 槽 | `game/scripts/research_notebook.gd:1901`<br>`game/scripts/salt_cell_view.gd:284`<br>`game/scripts/salt_cell_view.gd:329`<br>`game/scripts/salt_cell_view.gd:964` | 表示文（`salt_vessel`） | なし |
| `salt_panel.section.analysis` | 分析 | `game/scripts/high_pressure_panel.gd:424`<br>`game/scripts/salt_cell_view.gd:315` | 表示文（`_ready`） | なし |
| `salt_panel.section.bleach` | さらし粉 | `game/scripts/salt_cell_view.gd:331` | 表示文（`_build_operations`） | なし |
| `salt_panel.name.salt` | 食塩 | `game/scripts/research_notebook.gd:1901`<br>`game/scripts/salt_cell_view.gd:20` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.water` | 水 | `game/scripts/research_notebook.gd:1901`<br>`game/scripts/salt_cell_view.gd:21` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.slaked_lime` | 消石灰 | `game/scripts/research_notebook.gd:1902`<br>`game/scripts/salt_cell_view.gd:22` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.magnetite_anode` | 磁鉄鉱の陽極 | `game/scripts/research_notebook.gd:1902`<br>`game/scripts/salt_cell_view.gd:23` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.carbon_anode` | 炭素の陽極 | `game/scripts/research_notebook.gd:1903`<br>`game/scripts/salt_cell_view.gd:24` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.iron_cathode` | 鉄の陰極 | `game/scripts/research_notebook.gd:1903`<br>`game/scripts/salt_cell_view.gd:25` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.brine` | 食塩水 | `game/scripts/research_notebook.gd:1909`<br>`game/scripts/salt_cell_view.gd:26` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.anode` | 陽極 | `game/scripts/research_notebook.gd:1909`<br>`game/scripts/salt_cell_view.gd:27`<br>`game/scripts/salt_cell_view.gd:289` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.cathode` | 陰極 | `game/scripts/research_notebook.gd:1909`<br>`game/scripts/salt_cell_view.gd:28`<br>`game/scripts/salt_cell_view.gd:290` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.anolyte` | 陽極の側の液 | `game/scripts/research_notebook.gd:1910`<br>`game/scripts/research_notebook.gd:1964`<br>`game/scripts/salt_cell_view.gd:29` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.catholyte` | 陰極の側の液 | `game/scripts/research_notebook.gd:1905`<br>`game/scripts/research_notebook.gd:1910`<br>`game/scripts/salt_cell_view.gd:30` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.anode_gas` | 陽極のガス | `game/scripts/research_notebook.gd:1910`<br>`game/scripts/salt_cell_view.gd:31` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.cathode_gas` | 陰極のガス | `game/scripts/research_notebook.gd:1911`<br>`game/scripts/salt_cell_view.gd:32` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.powder` | さらし粉 | `game/scripts/research_notebook.gd:1911`<br>`game/scripts/salt_cell_view.gd:33` | 表示文（`salt_vessel`） | なし |
| `salt_panel.name.off_gas` | 吸われなかったガス | `game/scripts/research_notebook.gd:1911`<br>`game/scripts/salt_cell_view.gd:34` | 表示文（`salt_vessel`） | なし |
| `salt_panel.anode.magnetite` | 磁鉄鉱 | `game/scripts/saved_text.gd:342` | 表示文 | なし |
| `salt_panel.anode.carbon` | 炭素 | `game/scripts/saved_text.gd:342` | 表示文 | なし |
| `salt_panel.prepare_brine` | 食塩水をつくる | `game/scripts/research_notebook.gd:1152`<br>`game/scripts/salt_cell_view.gd:85`<br>`game/scripts/salt_cell_view.gd:287`<br>`game/scripts/saved_text.gd:146` | 表示文（`operation_text`） | なし |
| `salt_panel.input.water` | 水 %s g | `game/scripts/high_pressure_panel.gd:738`<br>`game/scripts/high_pressure_panel.gd:1127`<br>`game/scripts/salt_cell_view.gd:285`<br>`game/scripts/salt_cell_view.gd:594` | 表示文（`_build_source`） | `%s` |
| `salt_panel.input.salt` | 食塩 %s g | `game/scripts/salt_cell_view.gd:286`<br>`game/scripts/salt_cell_view.gd:595` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.assemble` | 隔膜の槽を組む | `game/scripts/research_notebook.gd:1153`<br>`game/scripts/salt_cell_view.gd:86`<br>`game/scripts/salt_cell_view.gd:298`<br>`game/scripts/saved_text.gd:147` | 表示文（`operation_text`） | なし |
| `salt_panel.input.catholyte` | 陰極の側の液 %s g | `game/scripts/salt_cell_view.gd:291`<br>`game/scripts/salt_cell_view.gd:600` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.input.anolyte` | 陽極の側の液 %s g | `game/scripts/salt_cell_view.gd:294`<br>`game/scripts/salt_cell_view.gd:601` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.input.box_salt` | 陽極の箱に足す食塩 %s g | `game/scripts/salt_cell_view.gd:297`<br>`game/scripts/salt_cell_view.gd:602` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.run` | 通電する | `game/scripts/research_notebook.gd:1154`<br>`game/scripts/salt_cell_view.gd:87`<br>`game/scripts/salt_cell_view.gd:312`<br>`game/scripts/saved_text.gd:148` | 表示文（`operation_text`） | なし |
| `salt_panel.input.current` | 電流 %s A | `game/scripts/salt_cell_view.gd:303`<br>`game/scripts/salt_cell_view.gd:604` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.input.hours` | 時間 %s 時間 | `game/scripts/salt_cell_view.gd:304`<br>`game/scripts/salt_cell_view.gd:337`<br>`game/scripts/salt_cell_view.gd:605`<br>`game/scripts/salt_cell_view.gd:621` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.input.temperature` | 温度 %d ℃ | `game/scripts/coal_gas_view.gd:133`<br>`game/scripts/high_pressure_panel.gd:744`<br>`game/scripts/high_pressure_panel.gd:807`<br>`game/scripts/high_pressure_panel.gd:1130`<br>`game/scripts/high_pressure_panel.gd:1150`<br>`game/scripts/high_pressure_panel.gd:1173`<br>`game/scripts/nitric_view.gd:508`<br>`game/scripts/nitric_view.gd:771`<br>`game/scripts/rayon_view.gd:456`<br>`game/scripts/rayon_view.gd:465`<br>`game/scripts/rayon_view.gd:479`<br>`game/scripts/rayon_view.gd:805`<br>`game/scripts/resin_view.gd:442`<br>`game/scripts/resin_view.gd:811`<br>`game/scripts/rubber_view.gd:468`<br>`game/scripts/rubber_view.gd:697`<br>`game/scripts/salt_cell_view.gd:305`<br>`game/scripts/salt_cell_view.gd:336`<br>`game/scripts/salt_cell_view.gd:606`<br>`game/scripts/salt_cell_view.gd:620` | 表示文（`_build_regenerate`） | `%d` |
| `salt_panel.vent_hydrogen` | 水素は外へ出す | `game/scripts/salt_cell_view.gd:308`<br>`game/scripts/salt_cell_view.gd:607` | ラベル・本文（`_build_operations`） | なし |
| `salt_panel.note.partition` | 仕切りは素焼きの板です。計算は工場のセメントの隔膜の値を使っています。 | `game/scripts/salt_cell_view.gd:299` | ラベル・本文（`_build_operations`） | なし |
| `salt_panel.analyse_gas` | ガスを調べる | `game/scripts/research_notebook.gd:1155`<br>`game/scripts/salt_cell_view.gd:89`<br>`game/scripts/salt_cell_view.gd:319`<br>`game/scripts/saved_text.gd:150` | 表示文（`operation_text`） | なし |
| `salt_panel.titrate` | 陰極の側の液を滴定する | `game/scripts/research_notebook.gd:1156`<br>`game/scripts/salt_cell_view.gd:90`<br>`game/scripts/salt_cell_view.gd:324`<br>`game/scripts/saved_text.gd:151` | 表示文（`operation_text`） | なし |
| `salt_panel.absorb` | 塩素を消石灰に吸わせる | `game/scripts/research_notebook.gd:1157`<br>`game/scripts/salt_cell_view.gd:93`<br>`game/scripts/salt_cell_view.gd:338`<br>`game/scripts/saved_text.gd:154` | 表示文（`operation_text`） | なし |
| `salt_panel.input.lime` | 消石灰 %s g | `game/scripts/salt_cell_view.gd:333`<br>`game/scripts/salt_cell_view.gd:619` | 表示文（`_build_operations`） | `%s` |
| `salt_panel.assay` | 有効塩素を測る | `game/scripts/research_notebook.gd:1158`<br>`game/scripts/salt_cell_view.gd:94`<br>`game/scripts/salt_cell_view.gd:343`<br>`game/scripts/saved_text.gd:155` | 表示文（`operation_text`） | なし |
| `salt_panel.note.strength` | 55 ℃ を超えると、さらし粉の強さが落ちます。 | `game/scripts/salt_cell_view.gd:345` | ラベル・本文（`_build_operations`） | なし |
| `salt_panel.note.chlorine` | 塩素は毒です。陽極のガスはすべて集めて、消石灰に吸わせます。 | `game/scripts/salt_cell_view.gd:276` | ラベル・本文（`_build_operations`） | なし |
| `salt_panel.reading.voltage_range` | 電圧 %s → %s V | `game/scripts/salt_cell_view.gd:977` | 表示文（`_render_run`） | `%s`, `%s` ← `[_reading(start, 1.0, 3), _reading(end, 1.0, 3)]` |
| `salt_panel.reading.sodium_hydroxide` | 苛性ソーダ %s mol/L | `game/scripts/salt_cell_view.gd:1015` | 表示文（`_render_entry`） | `%s` ← `_reading(data.naoh_concentration)` |
| `salt_panel.reading.sodium_chloride` | 食塩 %s g/L | `game/scripts/salt_cell_view.gd:1017` | 表示文（`_render_entry`） | `%s` ← `_reading(data.nacl_concentration` |
| `salt_panel.reading.available_chlorine` | 有効塩素 %s %% | `game/scripts/salt_cell_view.gd:1029` | 表示文（`_render_entry`） | `%s`, `%%` ← `_reading(data.available_chlorine` |
| `salt_panel.reading.chlorine` | 塩素 %s %%（陽極のガス） | `game/scripts/salt_cell_view.gd:1001`<br>`game/scripts/salt_cell_view.gd:1003` | 表示文（`_render_entry`） | `%s`, `%%` |
| `salt_panel.reading.oxygen` | 酸素 %s %%（陽極のガス） | `game/scripts/salt_cell_view.gd:1001`<br>`game/scripts/salt_cell_view.gd:1003` | 表示文（`_render_entry`） | `%s`, `%%` |
| `salt_panel.reading.carbon_dioxide` | 二酸化炭素 %s %%（陽極のガス） | `game/scripts/salt_cell_view.gd:1001`<br>`game/scripts/salt_cell_view.gd:1003` | 表示文（`_render_entry`） | `%s`, `%%` |
| `salt_panel.reading.hydrogen` | 水素 %s %%（陰極のガス） | `game/scripts/salt_cell_view.gd:1001`<br>`game/scripts/salt_cell_view.gd:1005` | 表示文（`_render_entry`） | `%s`, `%%` |
| `salt_panel.reading.current_efficiency` | 電流効率 %s %%（読みから計算） | `game/scripts/salt_cell_view.gd:1019` | 表示文（`_render_entry`） | `%s`, `%%` ← `_reading(data.current_efficiency` |
| `salt_panel.obs.colorless_liquid` | 無色の液 | `game/scripts/research_notebook.gd:1922` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.yellowish_liquid` | 黄色みがかった液 | `game/scripts/research_notebook.gd:1922` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.white_crystals` | 白い結晶 | `game/scripts/research_notebook.gd:1923` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.white_powder` | 白い粉 | `game/scripts/research_notebook.gd:1923` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.greenish_yellow_gas` | 黄緑色のガス | `game/scripts/research_notebook.gd:1924` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.colorless_gas` | 無色のガス | `game/scripts/research_notebook.gd:1924` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.black_solid` | 黒い固まり | `game/scripts/research_notebook.gd:1925` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.iron_sheet` | 鉄の板 | `game/scripts/research_notebook.gd:1925` | 表示文（`salt_vessel`） | なし |
| `salt_panel.obs.undissolved_crystals` | 溶け残りの結晶がある | `game/scripts/research_notebook.gd:1936` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.obs.black_particles` | 黒い粒が混じる | `game/scripts/research_notebook.gd:1936` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.obs.damp` | 湿っている | `game/scripts/research_notebook.gd:1936` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.obs.anode_crumbling` | 陽極が崩れ始めている | `game/scripts/research_notebook.gd:1965` | 表示文（`salt_cell_lines`） | なし |
| `salt_panel.obs.salt_in_anode_box` | 陽極の箱に食塩が残っている | `game/scripts/research_notebook.gd:1965` | 表示文（`salt_cell_lines`） | なし |
| `salt_panel.obs.salt_in_cathode_chamber` | 陰極の側に食塩が出ている | `game/scripts/research_notebook.gd:1965` | 表示文（`salt_cell_lines`） | なし |
| `salt_panel.obs.temperature` | 温度 %s ℃ | `game/scripts/high_pressure_panel.gd:1610`<br>`game/scripts/nitric_view.gd:266`<br>`game/scripts/rayon_view.gd:250`<br>`game/scripts/research_notebook.gd:1970`<br>`game/scripts/resin_view.gd:291`<br>`game/scripts/rubber_view.gd:243`<br>`game/scripts/salt_cell_view.gd:985`<br>`game/scripts/salt_cell_view.gd:1024` | 表示文（`reading_line`） | `%s` ← `elec._temp_text(reading)` |
| `salt_panel.obs.titrated_at_once` | 滴定を始める前に終点になった | `game/scripts/research_notebook.gd:1945`<br>`game/scripts/salt_cell_view.gd:1013`<br>`game/scripts/salt_cell_view.gd:1027` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.obs.gas_burns` | 残ったガスは燃える | `game/scripts/research_notebook.gd:1948`<br>`game/scripts/salt_cell_view.gd:1010` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.obs.gas_not_burns` | 残ったガスは燃えない | `game/scripts/research_notebook.gd:1948`<br>`game/scripts/salt_cell_view.gd:1010` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.stopped.anode_consumed` | 陽極が尽きたため、通電を止めました。 | `game/scripts/research_notebook.gd:1950`<br>`game/scripts/salt_cell_view.gd:76` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.stopped.salt_exhausted` | 食塩がなくなったため、通電を止めました。 | `game/scripts/research_notebook.gd:1950`<br>`game/scripts/salt_cell_view.gd:77` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.stopped.water_exhausted` | 水がなくなったため、通電を止めました。 | `game/scripts/research_notebook.gd:1951`<br>`game/scripts/salt_cell_view.gd:78` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.stopped.concentration_range` | 液が濃くなりすぎたため、通電を止めました（計算できる範囲の外）。 | `game/scripts/research_notebook.gd:1951`<br>`game/scripts/research_notebook.gd:1952`<br>`game/scripts/salt_cell_view.gd:79`<br>`game/scripts/salt_cell_view.gd:80` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.stopped.boiling` | 液が沸いたため、通電を止めました。 | `game/scripts/research_notebook.gd:1952`<br>`game/scripts/salt_cell_view.gd:81` | 表示文（`salt_observation_text`） | なし |
| `salt_panel.refusal.short` | 材料が足りません。 | `game/scripts/salt_cell_view.gd:47` | 表示文 | なし |
| `salt_panel.refusal.input` | 入力を確かめてください。 | `game/scripts/salt_cell_view.gd:48` | 表示文 | なし |
| `salt_panel.refusal.current` | この電流は、この槽では流せません。 | `game/scripts/salt_cell_view.gd:49` | 表示文 | なし |
| `salt_panel.refusal.temperature_range` | 温度は 0〜100 ℃ にしてください。 | `game/scripts/salt_cell_view.gd:50` | 表示文 | なし |
| `salt_panel.refusal.pressure_range` | 圧力が扱える範囲の外です。 | `game/scripts/salt_cell_view.gd:51` | 表示文 | なし |
| `salt_panel.refusal.concentration_range` | この液は濃すぎて計算できません。 | `game/scripts/salt_cell_view.gd:52` | 表示文 | なし |
| `salt_panel.refusal.activity_range` | この液は計算できる範囲の外です。 | `game/scripts/salt_cell_view.gd:53` | 表示文 | なし |
| `salt_panel.refusal.boiling` | 液が沸く温度です。 | `game/scripts/salt_cell_view.gd:54` | 表示文 | なし |
| `salt_panel.refusal.salt_exhausted` | 食塩が足りません。 | `game/scripts/salt_cell_view.gd:55` | 表示文 | なし |
| `salt_panel.refusal.water_exhausted` | 水が足りません。 | `game/scripts/salt_cell_view.gd:56` | 表示文 | なし |
| `salt_panel.refusal.anode_consumed` | 陽極が尽きています。 | `game/scripts/salt_cell_view.gd:57` | 表示文 | なし |
| `salt_panel.refusal.unsupported_electrolyte` | この液は、この槽では使えません。 | `game/scripts/salt_cell_view.gd:58` | 表示文 | なし |
| `salt_panel.refusal.invalid_electrode` | この電極は使えません。 | `game/scripts/salt_cell_view.gd:59` | 表示文 | なし |
| `salt_panel.refusal.not_solid_salt` | 固体の食塩を選んでください。 | `game/scripts/salt_cell_view.gd:60` | 表示文 | なし |
| `salt_panel.refusal.not_brine` | 食塩水を選んでください。 | `game/scripts/salt_cell_view.gd:61` | 表示文 | なし |
| `salt_panel.refusal.not_liquor` | 陰極の側の液を選んでください。 | `game/scripts/salt_cell_view.gd:62` | 表示文 | なし |
| `salt_panel.refusal.no_cell` | 槽がありません。 | `game/scripts/salt_cell_view.gd:63` | 表示文 | なし |
| `salt_panel.refusal.occupied` | この器具は使用中です。 | `game/scripts/salt_cell_view.gd:64` | 表示文 | なし |
| `salt_panel.refusal.no_chlorine` | 塩素がありません。 | `game/scripts/salt_cell_view.gd:65` | 表示文 | なし |
| `salt_panel.refusal.not_chlorine_gas` | 陽極のガスを選んでください。 | `game/scripts/salt_cell_view.gd:66` | 表示文 | なし |
| `salt_panel.refusal.not_lime` | 消石灰を選んでください。 | `game/scripts/salt_cell_view.gd:67` | 表示文 | なし |
| `salt_panel.refusal.not_cell_gas` | 槽のガスを選んでください。 | `game/scripts/salt_cell_view.gd:68` | 表示文 | なし |
| `salt_panel.refusal.sample_measure` | 試料の量が分析の範囲の外です。 | `game/scripts/salt_cell_view.gd:69` | 表示文 | なし |
| `salt_panel.refusal.sludge_in_sample` | 試料に泥が混じっていて分析できません。 | `game/scripts/salt_cell_view.gd:70` | 表示文 | なし |
| `salt_panel.refusal.time` | 時間が扱える範囲の外です。 | `game/scripts/salt_cell_view.gd:71` | 表示文 | なし |
| `salt_panel.refusal.unsolved` | 計算が収まりませんでした。条件を変えてください。 | `game/scripts/salt_cell_view.gd:72` | 表示文 | なし |
| `salt_panel.note.kinetics` | 電極の反応の速さは暫定の値です。 | `game/scripts/salt_cell_view.gd:98` | 表示文 | なし |
| `salt_panel.note.conductivity` | 濃い液の伝導度は International Critical Tables（1929）の表から、活量は Pitzer の式から計算しています。 | `game/scripts/salt_cell_view.gd:98` | 表示文 | なし |
| `salt_panel.note.voltage` | 槽の電圧は史料より低く出ます（母線・気泡・接点の抵抗を数えていません）。 | `game/scripts/salt_cell_view.gd:98` | 表示文 | なし |
| `salt_panel.predict_efficiency` | 予測する電流効率 %s %% | `game/scripts/salt_cell_view.gd:783` | 表示文（`_study_spec`） | `%s`, `%%` ← `("` |
| `salt_panel.name.brine_numbered` | 食塩水 %d | `game/scripts/research_notebook.gd:1912`<br>`game/scripts/salt_cell_view.gd:38` | 表示文（`salt_vessel`） | `%d` |
| `salt_panel.name.anode_gas_numbered` | 陽極のガス %d | `game/scripts/research_notebook.gd:1912`<br>`game/scripts/salt_cell_view.gd:39` | 表示文（`salt_vessel`） | `%d` |
| `salt_panel.name.cathode_gas_numbered` | 陰極のガス %d | `game/scripts/research_notebook.gd:1913`<br>`game/scripts/salt_cell_view.gd:40` | 表示文（`salt_vessel`） | `%d` |
| `salt_panel.name.anolyte_numbered` | 陽極の側の液 %d | `game/scripts/research_notebook.gd:1913`<br>`game/scripts/salt_cell_view.gd:41` | 表示文（`salt_vessel`） | `%d` |
| `salt_panel.name.catholyte_numbered` | 陰極の側の液 %d | `game/scripts/research_notebook.gd:1914`<br>`game/scripts/salt_cell_view.gd:42` | 表示文（`salt_vessel`） | `%d` |
| `salt_panel.name.powder_numbered` | さらし粉 %d | `game/scripts/research_notebook.gd:1914`<br>`game/scripts/salt_cell_view.gd:43` | 表示文（`salt_vessel`） | `%d` |

## sandbox_bar

画面・部品：上部バー（資金・日付・画面の切り替え）

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `sandbox_bar.navigation.text` | 地域 | `game/scripts/sandbox_bar.gd:7` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_2` | 地図 | `game/scripts/region.gd:222`<br>`game/scripts/sandbox_bar.gd:7` | 表示文（`set_display`） | なし |
| `sandbox_bar.navigation.text_3` | 立地 | `game/scripts/sandbox_bar.gd:7` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_4` | 施設 | `game/scripts/sandbox_bar.gd:8` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_5` | 実験台 | `game/scripts/sandbox_bar.gd:8` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_6` | 研究ノート | `game/scripts/sandbox_bar.gd:8` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_7` | 発注 | `game/scripts/sandbox_bar.gd:9` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_8` | 帳簿 | `game/scripts/sandbox_bar.gd:9` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.navigation.text_9` | タイトル | `game/scripts/sandbox_bar.gd:9` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.invoke.message` | データに問題が見つかりました。直前の保存から再開してください。 | `game/scripts/sandbox_bar.gd:53`<br>`game/scripts/sandbox_workspace.gd:816` | エラー表示（`invoke`） | なし |
| `sandbox_bar.money.text` |  銀 | `game/scripts/location_study.gd:2652`<br>`game/scripts/sandbox_bar.gd:59` | 表示文（`_construction_text`） | なし |
| `sandbox_bar.ready.arrears_text` | 返済が滞っています | `game/scripts/sandbox_bar.gd:138` | ラベル・本文（`_ready`） | なし |
| `sandbox_bar.refresh.day_text` | 第 %d 日 | `game/scripts/sandbox_bar.gd:221` | ラベル・本文（`refresh`） | `%d` ← `int(data.get("day"` |
| `sandbox_bar.refresh.advancing` | 日を進めています… | `game/scripts/sandbox_bar.gd:128` | ラベル・本文（`_ready`） | なし |
| `sandbox_bar.refresh.funds_text` | 資金  | `game/scripts/sandbox_bar.gd:222` | ラベル・本文（`refresh`） | なし |
| `sandbox_bar.refresh.balance_text` | 本日の収支  | `game/scripts/sandbox_bar.gd:224` | ラベル・本文（`refresh`） | なし |
| `sandbox_bar.navigation.planet` | 惑星 | `game/scripts/sandbox_bar.gd:6` | 表示文（`NAVIGATION`） | なし |
| `sandbox_bar.region.label` | 表示中の地域 | `game/scripts/sandbox_bar.gd:169` | ラベル・本文（`_ready`） | なし |
| `sandbox_bar.region.tooltip` | 地域・地図・立地の画面は、ここで選んだ地域を表示します。 | `game/scripts/sandbox_bar.gd:170`<br>`game/scripts/sandbox_bar.gd:178` | ツールチップ（`_ready`） | なし |
| `sandbox_bar.navigation.guide` | 手引き | `game/scripts/sandbox_bar.gd:195` | 表示文（`_ready`） | なし |

## sandbox_workspace

画面・部品：サンドボックスの保存・読込

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `sandbox_workspace.delivery_sources.label` | 倉庫（%s） | `game/scripts/sandbox_workspace.gd:500` | 表示文（`delivery_sources`） | `%s` ← `RegionWorkspace.region_name(where)` |

## saved_text

画面・部品：保存データに書き込まれる自動生成の文（研究ノートの記録・手順名・帳簿の摘要）

保存データには原文の固定値（`game/scripts/saved_text.gd`、Rust は `translation.rs` の `mod saved`）が入り、画面はこの文言で表示します。書き換えても保存データ・研究の判定（同じ手法かどうか）は変わらず、旧セーブも新しい文言で表示されます。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `saved_text.challenge.inspection_method` | {client}の品質検査 | `game/scripts/saved_text.gd:866` | 保存された自動生成の文を表示するとき（`display`） | `{client}` |
| `saved_text.challenge.inspection_notes` | 依頼主から受け取った、測定値と品質についての所見。 | `game/scripts/saved_text.gd:446` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.inspection_purpose` | 依頼主の品質検査 #%d | `game/scripts/saved_text.gd:724` | 保存された自動生成の文を表示するとき（`_patterns`） | `%d` |
| `saved_text.challenge.procedure_method` | 提出工程の再現記録 | `game/scripts/saved_text.gd:447` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.procedure_notes` | 依頼主の検査に合格した工程です。唯一の正解という意味ではありません。 | `game/scripts/saved_text.gd:448` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.procedure_purpose` | 塩の精製 ／ 提出工程 #%d | `game/scripts/saved_text.gd:725` | 保存された自動生成の文を表示するとき（`_patterns`） | `%d` |
| `saved_text.challenge.procedure_title` | 塩の精製 ／ 工程 v%d | `game/scripts/saved_text.gd:726` | 保存された自動生成の文を表示するとき（`_patterns`） | `%d` |
| `saved_text.ledger.construction` | 建設 | `game/scripts/saved_text.gd:444` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.transport` | 輸送 | `game/scripts/saved_text.gd:445` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.method` | 工程の定常状態の計算（近似・未校正） | `game/scripts/saved_text.gd:471` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.notes` | あなたが表示させた、工程の計算結果です。実測値ではありません。 | `game/scripts/saved_text.gd:472` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.estimate_note` | 工程の定常状態の計算です。実測値でも、校正した分析の結果でもありません。純度は、計算による推定値です。 | `game/scripts/saved_text.gd:543` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.process.purpose` | 塩精製（%s）の運転比較 | `game/scripts/saved_text.gd:727` | 保存された自動生成の文を表示するとき（`_patterns`） | `%s` |
| `saved_text.recovery.method_test_tower` | 小型の試験塔 | `game/scripts/saved_text.gd:443` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.method_titration` | 滴定 | `game/scripts/saved_text.gd:442` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.purpose` | アンモニアの回収 | `game/scripts/saved_text.gd:441` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.inspection_summary` | 依頼主の検査 #{attempt}：提出した質量 {mass} kg（はかりの分解能 {mass_resolution} kg、標準不確かさ {mass_uncertainty} kg、最大誤差 ±{mass_error} kg）。{component} の割合 {fraction}%（乾燥物基準。分解能 {fraction_resolution}%、標準不確かさ {fraction_uncertainty}%、最大誤差 ±{fraction_error}%）。判定：{result}。{reasons} | `game/scripts/saved_text.gd:649` | 保存された自動生成の文を表示するとき | `{attempt}`, `{mass}`, `{mass_resolution}`, `{mass_uncertainty}`, `{mass_error}`, `{component}`, `{fraction}`, `{fraction_resolution}`, `{fraction_uncertainty}`, `{fraction_error}`, `{result}`, `{reasons}` |
| `saved_text.challenge.inspection_reasons` | 理由：{reasons}。 | `game/scripts/saved_text.gd:1059` | 保存された自動生成の文を表示するとき（`_value`） | `{reasons}` |
| `saved_text.challenge.result_pass` | 合格 | `game/scripts/saved_text.gd:628` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.result_fail` | 不合格 | `game/scripts/saved_text.gd:628` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.reason_mass` | 量が不足 | `game/scripts/saved_text.gd:1053` | 保存された自動生成の文を表示するとき（`_value`） | なし |
| `saved_text.challenge.reason_purity` | {component} の純度が不足 | `game/scripts/saved_text.gd:1055` | 保存された自動生成の文を表示するとき（`_value`） | `{component}` |
| `saved_text.challenge.reason_separator` | 、 | `game/scripts/saved_text.gd:1059` | 保存された自動生成の文を表示するとき（`_value`） | なし |
| `saved_text.challenge.quality_line` | 商人の所見：{finding}。 | `game/scripts/saved_text.gd:651` | 保存された自動生成の文を表示するとき | `{finding}` |
| `saved_text.challenge.finding_bitter` | 苦みがある | `game/scripts/saved_text.gd:633` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.finding_hygroscopic` | 湿気を吸って固まりやすい | `game/scripts/saved_text.gd:634` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.finding_cloudy` | 水に溶かすと濁る | `game/scripts/saved_text.gd:635` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.challenge.provisional_note` | 純度の基準・提出量・検査の精度・報酬は、ゲームのために設定した値です。依頼主は、乾燥した提出物について、食塩の純度の推定・量・合否と、商人としての所見を返します。食品としての安全性を保証する基準ではありません。 | `game/scripts/saved_text.gd:470` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_tower` | 試験塔の入口と出口の濃度から性能を求めた | `game/scripts/saved_text.gd:449` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_titration` | 吸収液を逆滴定して回収率を測った | `game/scripts/saved_text.gd:450` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_independent_sample` | 事前の予測と、別の試料で測った値を比べた | `game/scripts/saved_text.gd:451` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_replication` | 同じ条件で独立に行った再実験と比べた | `game/scripts/saved_text.gd:452` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.rationale_pilot` | 物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた | `game/scripts/saved_text.gd:453` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.prediction_recovery` | 選んだ運転条件での回収率を、測る前に予測した | `game/scripts/saved_text.gd:454` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.recovery.prediction_hetp` | 等価段の高さ {center} m（±{half}） | `game/scripts/saved_text.gd:652` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.recovery.prediction_efficiency` | 段効率 {center}（±{half}） | `game/scripts/saved_text.gd:653` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.ledger.survey` | 調査 | `game/scripts/saved_text.gd:549` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.labor` | 人件費 | `game/scripts/saved_text.gd:550` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.researcher_wages` | 研究員の給与 | `game/scripts/saved_text.gd:551` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.bench_apparatus` | 実験台の器具 | `game/scripts/saved_text.gd:552` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.research.specimen` | 試料 %d | `game/scripts/research_jobs.gd:165`<br>`game/scripts/saved_text.gd:729`<br>`game/scripts/saved_text.gd:985` | 保存された自動生成の文を表示するとき（`sample_name`） | `%d` ← `int(name.get("specimen"` |
| `saved_text.ledger.upkeep` | 維持費 | `game/scripts/saved_text.gd:553` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.disposal` | 処分 | `game/scripts/saved_text.gd:554` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.method_sulfate` | 硫酸塩法 | `game/scripts/saved_text.gd:559` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.method_ammonia` | アンモニア法 | `game/scripts/saved_text.gd:560` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.method_saltworks` | 製塩所 | `game/scripts/saved_text.gd:562` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_salt` | 食塩 | `game/scripts/saved_text.gd:563` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_brine` | 鹹水 | `game/scripts/saved_text.gd:564` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_limestone` | 石灰石 | `game/scripts/saved_text.gd:565` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_carbon` | 炭 | `game/scripts/saved_text.gd:566` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_water` | 水 | `game/scripts/saved_text.gd:567` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_sulfuric_acid` | 硫酸 | `game/scripts/saved_text.gd:568` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_sulfur` | 硫黄 | `game/scripts/saved_text.gd:569` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_ammonia` | アンモニア | `game/scripts/saved_text.gd:570` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_carbon_dioxide` | 二酸化炭素 | `game/scripts/saved_text.gd:571` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_soda_ash` | ソーダ灰 | `game/scripts/saved_text.gd:572` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_residue` | 残渣 | `game/scripts/saved_text.gd:573` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_liquid_waste` | 廃液 | `game/scripts/saved_text.gd:574` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_recovered_acid` | 回収した塩酸 | `game/scripts/saved_text.gd:575` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.order.client_salt_guild_city` | {city}の塩商組合 | `game/scripts/saved_text.gd:608`<br>`game/scripts/saved_text.gd:618` | 保存された自動生成の文を表示するとき | `{city}` |
| `saved_text.order.client_glass_guild_city` | {city}のガラス工房組合 | `game/scripts/saved_text.gd:609`<br>`game/scripts/saved_text.gd:619` | 保存された自動生成の文を表示するとき | `{city}` |
| `saved_text.order.client_soap_guild_city` | {city}の石けん職人組合 | `game/scripts/saved_text.gd:610`<br>`game/scripts/saved_text.gd:620` | 保存された自動生成の文を表示するとき | `{city}` |
| `saved_text.order.salt_title` | {client}向けの塩 | `game/scripts/saved_text.gd:713` | 保存された自動生成の文を表示するとき | `{client}` |
| `saved_text.order.soda_title` | {client}向けのソーダ灰 | `game/scripts/saved_text.gd:714` | 保存された自動生成の文を表示するとき | `{client}` |
| `saved_text.order.salt_request` | {client}で使う塩が足りない。{quantity} を {deadline} 日以内に納めてほしい。質は {quality} 以上で頼む。 | `game/scripts/saved_text.gd:715` | 保存された自動生成の文を表示するとき | `{client}`, `{quantity}`, `{deadline}`, `{quality}` |
| `saved_text.order.soda_request` | {client}でソーダ灰が不足している。{quantity} を {deadline} 日以内に用意してほしい。純度は {quality} 以上が必要だ。 | `game/scripts/saved_text.gd:716` | 保存された自動生成の文を表示するとき | `{client}`, `{quantity}`, `{deadline}`, `{quality}` |
| `saved_text.sulfuric.purpose` | 硫酸の製造 | `game/scripts/saved_text.gd:455` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.method_bell_jar` | ガラス鐘の中で燃やす | `game/scripts/saved_text.gd:456` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.method_pilot` | 鉛室法 | `game/scripts/saved_text.gd:457` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.method_absorber` | 回収塔の試験 | `game/scripts/saved_text.gd:458` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_bell_jar` | 鐘の中で硫黄を燃やし、水に溶けた酸を滴定した | `game/scripts/saved_text.gd:459` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_precipitate` | 塩化バリウムの沈殿が希塩酸に溶けるかを確かめた | `game/scripts/saved_text.gd:460` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.prediction_sulfate` | 選んだ条件で硫酸になる割合を、測る前に予測した | `game/scripts/saved_text.gd:461` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_pilot` | パイロットの鉛室の運転と、研究室の記録を比べた | `game/scripts/saved_text.gd:462` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.sulfuric.rationale_absorber` | 回収塔の入口と出口の窒素酸化物から回収率を求めた | `game/scripts/saved_text.gd:463` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.rationale_free_and_fixed` | 石灰を入れる前と後に分けて蒸留し、出てきたアンモニアをそれぞれ滴定した | `game/scripts/saved_text.gd:465` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.rationale_gas_wash` | 出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた | `game/scripts/saved_text.gd:466` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.rationale_pilot` | 予熱部の段数を変えたパイロットの運転と、研究室の記録を比べた | `game/scripts/saved_text.gd:467` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.preheater.prediction_free_ammonia` | 母液の遊離のアンモニア {center} g/L（±{half}） | `game/scripts/saved_text.gd:654` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.preheater.prediction_limestone` | 製品 1 t あたりの石灰石 {center} kg（±{half}） | `game/scripts/saved_text.gd:655` | 保存された自動生成の文を表示するとき | `{center}`, `{half}` |
| `saved_text.research.bench_name` | {sample} の実験（{operations} 操作） | `game/scripts/saved_text.gd:657` | 保存された自動生成の文を表示するとき | `{sample}`, `{operations}` |
| `saved_text.research.bench_name_many` | {sample} ほか {others} 試料の実験（{operations} 操作） | `game/scripts/saved_text.gd:656` | 保存された自動生成の文を表示するとき | `{sample}`, `{others}`, `{operations}` |
| `saved_text.research.panel_name` | {panel}：{action} | `game/scripts/saved_text.gd:658` | 保存された自動生成の文を表示するとき | `{panel}`, `{action}` |
| `saved_text.metallurgy.crucible` | るつぼ炉（{temperature} ℃、{atmosphere}、{minutes} 分） | `game/scripts/saved_text.gd:659` | 保存された自動生成の文を表示するとき | `{temperature}`, `{atmosphere}`, `{minutes}` |
| `saved_text.metallurgy.retort` | 乾留（最終 {temperature} ℃、{rate} ℃/分） | `game/scripts/saved_text.gd:660` | 保存された自動生成の文を表示するとき | `{temperature}`, `{rate}` |
| `saved_text.metallurgy.assay` | 重量分析（鉄） | `game/scripts/saved_text.gd:636` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.metallurgy.prediction` | 予測する鉄の割合 {value}% | `game/scripts/saved_text.gd:661` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.metallurgy.rationale_crucible` | るつぼ炉の試験 | `game/scripts/saved_text.gd:637` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.metallurgy.rationale_retort` | 乾留の試験 | `game/scripts/saved_text.gd:638` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ceramics.glass_melt` | ガラスの溶融（{temperature} ℃、{minutes} 分） | `game/scripts/saved_text.gd:662` | 保存された自動生成の文を表示するとき | `{temperature}`, `{minutes}` |
| `saved_text.ceramics.glass_form` | 成形（{temperature} ℃） | `game/scripts/saved_text.gd:663` | 保存された自動生成の文を表示するとき | `{temperature}` |
| `saved_text.ceramics.glass_anneal` | 徐冷（{temperature} ℃、{minutes} 分） | `game/scripts/saved_text.gd:664` | 保存された自動生成の文を表示するとき | `{temperature}`, `{minutes}` |
| `saved_text.ceramics.lime_calcine` | 石灰の焼成（{temperature} ℃、{minutes} 分、{ventilation}） | `game/scripts/saved_text.gd:665` | 保存された自動生成の文を表示するとき | `{temperature}`, `{minutes}`, `{ventilation}` |
| `saved_text.ceramics.lime_slake` | 消化 | `game/scripts/saved_text.gd:474` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ceramics.lime_mould` | モルタルの成形（{shape}、{count} 本） | `game/scripts/saved_text.gd:666` | 保存された自動生成の文を表示するとき | `{shape}`, `{count}` |
| `saved_text.ceramics.lime_cure` | 養生（{place}、{days} 日） | `game/scripts/saved_text.gd:667` | 保存された自動生成の文を表示するとき | `{place}`, `{days}` |
| `saved_text.ceramics.lime_test` | 強度の試験（{mode}） | `game/scripts/saved_text.gd:668` | 保存された自動生成の文を表示するとき | `{mode}` |
| `saved_text.ceramics.prediction_glass_mass` | 予測するガラスの重さ {value} g | `game/scripts/saved_text.gd:669` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.ceramics.prediction_strength` | 予測する強さ {value} MPa | `game/scripts/saved_text.gd:670` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.ceramics.rationale_glass_mass` | ガラスの重さの測定 | `game/scripts/saved_text.gd:475` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ceramics.rationale_calcine` | 焼成の試験 | `game/scripts/saved_text.gd:476` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ceramics.rationale_strength` | 強度の試験 | `game/scripts/saved_text.gd:477` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.fertilizer.hcl_generate` | 塩化水素の発生（{temperature} ℃） | `game/scripts/saved_text.gd:671` | 保存された自動生成の文を表示するとき | `{temperature}` |
| `saved_text.fertilizer.hcl_absorb` | 塩酸の吸収 | `game/scripts/saved_text.gd:479` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.fertilizer.ssp_mix` | 過リン酸石灰の混合 | `game/scripts/saved_text.gd:480` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.fertilizer.ssp_cure` | 熟成（{days} 日） | `game/scripts/saved_text.gd:672` | 保存された自動生成の文を表示するとき | `{days}` |
| `saved_text.fertilizer.ammonium_sulfate` | 硫安の晶析 | `game/scripts/saved_text.gd:481` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.fertilizer.phosphorus_assay` | リンの重量分析（{mode}） | `game/scripts/saved_text.gd:673` | 保存された自動生成の文を表示するとき | `{mode}` |
| `saved_text.fertilizer.titration` | 酸の滴定 | `game/scripts/saved_text.gd:482` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.fertilizer.prediction_p2o5` | 予測する可給態の P₂O₅ {value} % | `game/scripts/saved_text.gd:674` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.fertilizer.rationale_phosphorus` | リンの重量分析 | `game/scripts/research_notebook.gd:2209`<br>`game/scripts/saved_text.gd:483` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.soap.causticize` | 苛性化（{temperature} ℃、{minutes} 分） | `game/scripts/saved_text.gd:675` | 保存された自動生成の文を表示するとき | `{temperature}`, `{minutes}` |
| `saved_text.soap.saponify` | けん化（{temperature} ℃、{minutes} 分） | `game/scripts/saved_text.gd:676` | 保存された自動生成の文を表示するとき | `{temperature}`, `{minutes}` |
| `saved_text.soap.salt_out` | 塩析（食塩 {grams} g） | `game/scripts/saved_text.gd:677` | 保存された自動生成の文を表示するとき | `{grams}` |
| `saved_text.soap.hardness` | 硬度の試験（Clark） | `game/scripts/saved_text.gd:486` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.soap.titrate` | 滴定（{method}） | `game/scripts/saved_text.gd:678` | 保存された自動生成の文を表示するとき | `{method}` |
| `saved_text.soap.prediction_sv` | 予測するけん化価 {value} mg KOH/g | `game/scripts/saved_text.gd:679` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.soap.rationale_sv` | けん化価の滴定 | `game/scripts/saved_text.gd:487` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.soap.rationale_hardness` | 硬度の試験 | `game/scripts/saved_text.gd:488` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.fertilizer` | 肥料 | `game/scripts/saved_text.gd:580` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_phosphate_rock` | リン鉱石 | `game/scripts/saved_text.gd:581` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.material_bone_ash` | 骨灰 | `game/scripts/saved_text.gd:582` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.elec.emf` | 起電力の測定 | `game/scripts/saved_text.gd:490` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.elec.discharge` | 電池の放電 | `game/scripts/saved_text.gd:491` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.elec.electrolysis` | 電気分解（{source}） | `game/scripts/saved_text.gd:680` | 保存された自動生成の文を表示するとき | `{source}` |
| `saved_text.elec.weigh` | 電極の秤量 | `game/scripts/saved_text.gd:492` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.elec.gas_volume` | 気体の体積の測定 | `game/scripts/saved_text.gd:493` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.elec.prediction_emf` | 予測する起電力 {value} V | `game/scripts/saved_text.gd:681` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.fertilizer.ammonia_assay` | アンモニアの定量 | `game/scripts/saved_text.gd:484` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.organic.tar` | タールの分留（{still}） | `game/scripts/saved_text.gd:682` | 保存された自動生成の文を表示するとき | `{still}` |
| `saved_text.organic.spirit` | アルコールの分留 | `game/scripts/saved_text.gd:495` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.organic.stages` | 塔の段数の測定 | `game/scripts/research_notebook.gd:2226`<br>`game/scripts/saved_text.gd:496` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.organic.gravity` | 比重の測定 | `game/scripts/research_notebook.gd:2224`<br>`game/scripts/research_notebook.gd:2225`<br>`game/scripts/research_notebook.gd:2234`<br>`game/scripts/research_notebook.gd:2267`<br>`game/scripts/saved_text.gd:497` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.organic.prediction_stages` | 予測する理論段 {value} 段 | `game/scripts/saved_text.gd:683` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.salt.electrolysis` | 食塩の電気分解（{anode}の陽極） | `game/scripts/saved_text.gd:686` | 保存された自動生成の文を表示するとき | `{anode}` |
| `saved_text.salt.gas` | ガスの分析 | `game/scripts/research_notebook.gd:1907`<br>`game/scripts/research_notebook.gd:2254`<br>`game/scripts/research_notebook.gd:2255`<br>`game/scripts/research_notebook.gd:2256`<br>`game/scripts/research_notebook.gd:2257`<br>`game/scripts/research_notebook.gd:2258`<br>`game/scripts/research_notebook.gd:2275`<br>`game/scripts/research_notebook.gd:2276`<br>`game/scripts/research_notebook.gd:2277`<br>`game/scripts/research_notebook.gd:2278`<br>`game/scripts/saved_text.gd:502` | 保存された自動生成の文を表示するとき（`salt_vessel`） | なし |
| `saved_text.salt.catholyte` | 陰極の側の液の滴定 | `game/scripts/research_notebook.gd:1904`<br>`game/scripts/research_notebook.gd:1904`<br>`game/scripts/research_notebook.gd:2269`<br>`game/scripts/research_notebook.gd:2270`<br>`game/scripts/research_notebook.gd:2271`<br>`game/scripts/research_notebook.gd:2272`<br>`game/scripts/research_notebook.gd:2273`<br>`game/scripts/saved_text.gd:503` | 保存された自動生成の文を表示するとき（`salt_vessel`） | なし |
| `saved_text.salt.bleach` | さらし粉づくり | `game/scripts/saved_text.gd:504` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.salt.chlorine` | 有効塩素の測定 | `game/scripts/research_notebook.gd:1905`<br>`game/scripts/research_notebook.gd:2274`<br>`game/scripts/saved_text.gd:505` | 保存された自動生成の文を表示するとき（`salt_vessel`） | なし |
| `saved_text.salt.prediction_efficiency` | 予測する電流効率 {value} % | `game/scripts/saved_text.gd:687` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.dyeing.dye` | 染色（{fibre}・{mordant}・{dyestuff}） | `game/scripts/saved_text.gd:684` | 保存された自動生成の文を表示するとき | `{fibre}`, `{mordant}`, `{dyestuff}` |
| `saved_text.dyeing.test` | 堅牢度の試験（{tests}） | `game/scripts/saved_text.gd:685` | 保存された自動生成の文を表示するとき | `{tests}` |
| `saved_text.dyeing.rationale_dye` | 染色 | `game/scripts/saved_text.gd:499` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.dyeing.rationale_test` | 堅牢度の試験 | `game/scripts/saved_text.gd:500` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.hp.synthesis` | アンモニアの合成（{pressure} atm・{temperature} ℃） | `game/scripts/saved_text.gd:688` | 保存された自動生成の文を表示するとき | `{pressure}`, `{temperature}` |
| `saved_text.hp.titrate` | アンモニアの滴定 | `game/scripts/research_notebook.gd:2252`<br>`game/scripts/saved_text.gd:507` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.hp.water` | 水分の測定 | `game/scripts/research_notebook.gd:2253`<br>`game/scripts/saved_text.gd:508` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.hp.prediction_ammonia` | 予測するアンモニア {value} %（出口のガス） | `game/scripts/saved_text.gd:689` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.coal.generate` | ガスの発生（{gas}） | `game/scripts/saved_text.gd:690` | 保存された自動生成の文を表示するとき | `{gas}` |
| `saved_text.coal.shift` | CO の転化 | `game/scripts/saved_text.gd:510` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.coal.scrub` | 水洗 | `game/scripts/saved_text.gd:511` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.coal.copper` | 銅の液の洗浄 | `game/scripts/saved_text.gd:512` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.coal.monoxide` | 微量の CO の分析 | `game/scripts/research_notebook.gd:2259`<br>`game/scripts/saved_text.gd:513` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.coal.prediction_monoxide` | 予測する CO {value} % | `game/scripts/saved_text.gd:691` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.rubber.cure` | 加硫（{temperature} ℃・{minutes} 分） | `game/scripts/saved_text.gd:699` | 保存された自動生成の文を表示するとき | `{temperature}`, `{minutes}` |
| `saved_text.rubber.assay` | 結合硫黄の定量 | `game/scripts/research_notebook.gd:2236`<br>`game/scripts/saved_text.gd:521` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.rubber.trial` | 膨れと伸びの試験 | `game/scripts/saved_text.gd:522` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rubber.prediction_sulphur` | 予測する結合硫黄 {value} % | `game/scripts/saved_text.gd:700` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.petroleum.distill` | 石油の蒸留 | `game/scripts/saved_text.gd:537` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.petroleum.distill_cracking` | 石油の蒸留（分解） | `game/scripts/saved_text.gd:538` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.rubber_materials` | 布と配合剤 | `game/scripts/saved_text.gd:593` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.merchant_chemicals` | 薬品代 | `game/scripts/saved_text.gd:596` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.petroleum.retort` | 乾留 | `game/scripts/saved_text.gd:539` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.petroleum.acid_wash` | 硫酸の洗浄 | `game/scripts/saved_text.gd:540` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.petroleum.press` | 蝋の圧搾 | `game/scripts/saved_text.gd:541` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.petroleum.fire_test` | 燃焼点の試験 | `game/scripts/research_notebook.gd:2235`<br>`game/scripts/saved_text.gd:542` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.petroleum.prediction_fire` | 予測する燃焼点 {value} ℃ | `game/scripts/saved_text.gd:707` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.petroleum.prediction_gravity` | 予測する比重 {value} | `game/scripts/saved_text.gd:708` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.nitric.retort` | 硝酸の蒸留（{temperature} ℃） | `game/scripts/saved_text.gd:697` | 保存された自動生成の文を表示するとき | `{temperature}` |
| `saved_text.nitric.oxidation` | アンモニアの酸化 | `game/scripts/saved_text.gd:516` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.nitric.titrate` | 硝酸の滴定 | `game/scripts/research_notebook.gd:2265`<br>`game/scripts/saved_text.gd:517` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.nitric.sulfuric_titrate` | 硫酸の滴定 | `game/scripts/saved_text.gd:518` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.nitric.cake_titrate` | 遊離の酸の滴定 | `game/scripts/research_notebook.gd:2266`<br>`game/scripts/saved_text.gd:519` | 保存された自動生成の文を表示するとき（`instrument_name`） | なし |
| `saved_text.nitric.prediction` | 予測する硝酸 {value} % | `game/scripts/saved_text.gd:698` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.ledger.repair` | 修理費 | `game/scripts/saved_text.gd:600` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.ledger.compensation` | 都市への補償 | `game/scripts/saved_text.gd:601` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.air.liquefy` | 空気の液化（{machine}） | `game/scripts/saved_text.gd:692` | 保存された自動生成の文を表示するとき | `{machine}` |
| `saved_text.air.plant` | 空気の分離（{machine}・{columns}） | `game/scripts/saved_text.gd:693` | 保存された自動生成の文を表示するとき | `{machine}`, `{columns}` |
| `saved_text.air.machine.linde` | Linde | `game/scripts/saved_text.gd:369` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.air.machine.claude` | Claude | `game/scripts/saved_text.gd:369` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.air.columns.single` | 単塔 | `game/scripts/saved_text.gd:370` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.air.columns.double` | 複塔 | `game/scripts/saved_text.gd:370` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.air.prediction_oxygen` | 予測する酸素の純度 {value} % | `game/scripts/saved_text.gd:694` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.air.prediction_nitrogen` | 予測する窒素の純度 {value} % | `game/scripts/saved_text.gd:695` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.coke.separate` | コークス炉ガスの低温分離 | `game/scripts/saved_text.gd:514` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.coke.prediction_hydrogen` | 予測する水素の純度 {value} % | `game/scripts/saved_text.gd:696` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.resin.condense_ammonia` | 樹脂の縮合（アンモニア） | `game/scripts/saved_text.gd:524` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.resin.condense_acid` | 樹脂の縮合（酸） | `game/scripts/saved_text.gd:525` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.resin.cure` | 樹脂の硬化（{temperature} ℃） | `game/scripts/saved_text.gd:701` | 保存された自動生成の文を表示するとき | `{temperature}` |
| `saved_text.resin.prediction_gravity` | 予測する比重 {value} | `game/scripts/saved_text.gd:702` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.resin.prediction_absorption` | 予測する吸水 {value} % | `game/scripts/saved_text.gd:703` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.resin.prediction_tensile` | 予測する引張強さ {value} MPa | `game/scripts/saved_text.gd:704` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.rayon.cook_sulfite` | 蒸解（亜硫酸法） | `game/scripts/saved_text.gd:529` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.cook_soda` | 蒸解（ソーダ法） | `game/scripts/saved_text.gd:530` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.viscose` | ビスコースの調製 | `game/scripts/saved_text.gd:531` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.spin_viscose` | 紡糸（ビスコース法） | `game/scripts/saved_text.gd:532` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.spin_cupra` | 紡糸（銅アンモニア法） | `game/scripts/saved_text.gd:533` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.cast` | 膜の製造 | `game/scripts/saved_text.gd:534` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.test` | 糸と膜の試験 | `game/scripts/saved_text.gd:535` | 保存された自動生成の文を表示するとき | なし |
| `saved_text.rayon.prediction_wet` | 予測するぬれた強さ {value} g/d | `game/scripts/saved_text.gd:705` | 保存された自動生成の文を表示するとき | `{value}` |
| `saved_text.rayon.prediction_gravity` | 予測する比重 {value} | `game/scripts/saved_text.gd:706` | 保存された自動生成の文を表示するとき | `{value}` |

## soap_panel

画面・部品：soap_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `soap_panel.title` | 油脂の実験 | `game/scripts/lab_bench.gd:293`<br>`game/scripts/saved_text.gd:44`<br>`game/scripts/soap_panel.gd:207` | 表示文（`_build_header`） | なし |
| `soap_panel.samples` | 原料の選択 | `game/scripts/soap_panel.gd:277` | ラベル・本文（`_build_samples`） | なし |
| `soap_panel.name.tallow` | 獣脂 | `game/scripts/research_notebook.gd:1721`<br>`game/scripts/soap_panel.gd:29`<br>`game/scripts/soap_panel.gd:50` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.olive_oil` | オリーブ油 | `game/scripts/research_notebook.gd:1721`<br>`game/scripts/soap_panel.gd:30`<br>`game/scripts/soap_panel.gd:51` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.coconut_oil` | ヤシ油 | `game/scripts/research_notebook.gd:1722`<br>`game/scripts/soap_panel.gd:31`<br>`game/scripts/soap_panel.gd:52` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.salt` | 食塩 | `game/scripts/research_notebook.gd:1723`<br>`game/scripts/soap_panel.gd:34`<br>`game/scripts/soap_panel.gd:55` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.hard_water` | 硬水（カルシウム） | `game/scripts/research_notebook.gd:1724`<br>`game/scripts/soap_panel.gd:36` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.magnesia_water` | 硬水（マグネシウム） | `game/scripts/research_notebook.gd:1725`<br>`game/scripts/soap_panel.gd:37` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.soap_test` | Clark の石けん液 | `game/scripts/research_notebook.gd:1725`<br>`game/scripts/soap_panel.gd:38` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.lye` | 苛性液 | `game/scripts/research_notebook.gd:1726`<br>`game/scripts/research_notebook.gd:1736`<br>`game/scripts/soap_panel.gd:57`<br>`game/scripts/soap_panel.gd:65` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.mud` | 石灰泥 | `game/scripts/research_notebook.gd:1727`<br>`game/scripts/research_notebook.gd:1737`<br>`game/scripts/soap_panel.gd:58`<br>`game/scripts/soap_panel.gd:66` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.soap` | 石けん | `game/scripts/research_notebook.gd:1728`<br>`game/scripts/research_notebook.gd:1739`<br>`game/scripts/soap_panel.gd:59`<br>`game/scripts/soap_panel.gd:68` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.spent` | 下の液 | `game/scripts/research_notebook.gd:1728`<br>`game/scripts/research_notebook.gd:1740`<br>`game/scripts/soap_panel.gd:60`<br>`game/scripts/soap_panel.gd:69` | 表示文（`soap_vessel`） | なし |
| `soap_panel.name.solution` | 石けん液のフラスコ | `game/scripts/research_notebook.gd:1729`<br>`game/scripts/soap_panel.gd:61`<br>`game/scripts/soap_panel.gd:71` | 表示文（`soap_vessel`） | なし |
| `soap_panel.into` | 入れる容器 | `game/scripts/soap_panel.gd:287` | ラベル・本文（`_build_samples`） | なし |
| `soap_panel.into.pot` | 苛性化の釜 | `game/scripts/research_notebook.gd:1726`<br>`game/scripts/research_notebook.gd:1735`<br>`game/scripts/soap_panel.gd:64`<br>`game/scripts/soap_panel.gd:75` | 表示文（`soap_vessel`） | なし |
| `soap_panel.into.kettle` | 石けん釜 | `game/scripts/research_notebook.gd:1727`<br>`game/scripts/research_notebook.gd:1738`<br>`game/scripts/soap_panel.gd:67`<br>`game/scripts/soap_panel.gd:76` | 表示文（`soap_vessel`） | なし |
| `soap_panel.into.bottle` | 試験の瓶 | `game/scripts/research_notebook.gd:1729`<br>`game/scripts/research_notebook.gd:1741`<br>`game/scripts/soap_panel.gd:70`<br>`game/scripts/soap_panel.gd:77`<br>`game/scripts/soap_panel.gd:898` | 表示文（`soap_vessel`） | なし |
| `soap_panel.weigh_amount` | 量る量 %s g | `game/scripts/high_pressure_panel.gd:774`<br>`game/scripts/high_pressure_panel.gd:806`<br>`game/scripts/high_pressure_panel.gd:1141`<br>`game/scripts/high_pressure_panel.gd:1149`<br>`game/scripts/organic_panel.gd:362`<br>`game/scripts/organic_panel.gd:687`<br>`game/scripts/organic_panel.gd:691`<br>`game/scripts/petroleum_lab_panel.gd:331`<br>`game/scripts/rayon_view.gd:328`<br>`game/scripts/resin_view.gd:365`<br>`game/scripts/rubber_view.gd:312`<br>`game/scripts/salt_cell_view.gd:321`<br>`game/scripts/salt_cell_view.gd:340`<br>`game/scripts/salt_cell_view.gd:614`<br>`game/scripts/soap_panel.gd:286` | 表示文（`_build_dry`） | `%s` |
| `soap_panel.grams` | %s g | `game/scripts/soap_panel.gd:590` | 表示文（`_step_text`） | `%s` ← `Metallurgy._number_text(float(step.grams)))` |
| `soap_panel.causticize` | 苛性化する | `game/scripts/research_notebook.gd:1114`<br>`game/scripts/saved_text.gd:120`<br>`game/scripts/soap_panel.gd:114`<br>`game/scripts/soap_panel.gd:309` | 表示文（`operation_text`） | なし |
| `soap_panel.stir_minutes` | かき混ぜる時間 %d 分 | `game/scripts/soap_panel.gd:308`<br>`game/scripts/soap_panel.gd:593` | 表示文（`_build_operations`） | `%d` |
| `soap_panel.saponify` | けん化する | `game/scripts/research_notebook.gd:1115`<br>`game/scripts/saved_text.gd:121`<br>`game/scripts/soap_panel.gd:115`<br>`game/scripts/soap_panel.gd:314` | 表示文（`operation_text`） | なし |
| `soap_panel.salt_out` | 塩析する | `game/scripts/research_notebook.gd:1116`<br>`game/scripts/saved_text.gd:122`<br>`game/scripts/soap_panel.gd:116`<br>`game/scripts/soap_panel.gd:320` | 表示文（`operation_text`） | なし |
| `soap_panel.salt_grams` | 食塩 %s g | `game/scripts/soap_panel.gd:317`<br>`game/scripts/soap_panel.gd:598` | 表示文（`_build_operations`） | `%s` |
| `soap_panel.rest_minutes` | 休ませる時間 %d 分 | `game/scripts/soap_panel.gd:318`<br>`game/scripts/soap_panel.gd:599` | 表示文（`_build_operations`） | `%d` |
| `soap_panel.take_out` | 石けんを取り出す | `game/scripts/research_notebook.gd:1117`<br>`game/scripts/saved_text.gd:123`<br>`game/scripts/soap_panel.gd:117`<br>`game/scripts/soap_panel.gd:322` | 表示文（`operation_text`） | なし |
| `soap_panel.dose` | 硬水で試す | `game/scripts/research_notebook.gd:1118`<br>`game/scripts/saved_text.gd:124`<br>`game/scripts/soap_panel.gd:118`<br>`game/scripts/soap_panel.gd:326` | 表示文（`operation_text`） | なし |
| `soap_panel.dose_ml` | 一回に入れる石けん液 %s mL | `game/scripts/soap_panel.gd:325`<br>`game/scripts/soap_panel.gd:601` | 表示文（`_build_operations`） | `%s` |
| `soap_panel.titrate` | 滴定する | `game/scripts/research_notebook.gd:1119`<br>`game/scripts/saved_text.gd:125`<br>`game/scripts/soap_panel.gd:119`<br>`game/scripts/soap_panel.gd:331` | 表示文（`operation_text`） | なし |
| `soap_panel.method.saponification` | けん化価 | `game/scripts/research_notebook.gd:2212`<br>`game/scripts/saved_text.gd:317`<br>`game/scripts/soap_panel.gd:80` | 表示文（`instrument_name`） | なし |
| `soap_panel.method.acid` | 酸価 | `game/scripts/research_notebook.gd:2212`<br>`game/scripts/saved_text.gd:317`<br>`game/scripts/soap_panel.gd:81` | 表示文（`instrument_name`） | なし |
| `soap_panel.method.free_alkali` | 遊離アルカリ | `game/scripts/research_notebook.gd:2213`<br>`game/scripts/saved_text.gd:317`<br>`game/scripts/soap_panel.gd:82` | 表示文（`instrument_name`） | なし |
| `soap_panel.sample_grams` | 試料 %s g | `game/scripts/soap_panel.gd:330`<br>`game/scripts/soap_panel.gd:605` | 表示文（`_build_operations`） | `%s` |
| `soap_panel.obs.oil_none` | 油は残っていない | `game/scripts/research_notebook.gd:1412` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.oil_few` | 油が少し残る | `game/scripts/research_notebook.gd:1412` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.oil_many` | 油が多く残る | `game/scripts/research_notebook.gd:1412` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.soap` | 石けんができた | `game/scripts/research_notebook.gd:1429` | 表示文（`soap_observation_text`） | なし |
| `soap_panel.obs.two_layers` | 二層に分かれた | `game/scripts/research_notebook.gd:1430` | 表示文（`soap_observation_text`） | なし |
| `soap_panel.obs.curd` | かすが浮く | `game/scripts/research_notebook.gd:1431` | 表示文（`soap_observation_text`） | なし |
| `soap_panel.obs.sediment` | 沈殿がある | `game/scripts/research_notebook.gd:1432` | 表示文（`soap_observation_text`） | なし |
| `soap_panel.obs.lather_none` | 泡が立たない | `game/scripts/research_notebook.gd:1413` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.lather_breaks` | 泡がすぐ消える | `game/scripts/research_notebook.gd:1413` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.lather_persists` | 泡が 5 分続く | `game/scripts/research_notebook.gd:1413` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.hard_curd` | かすが出た | `game/scripts/research_notebook.gd:1437` | 表示文（`soap_observation_text`） | なし |
| `soap_panel.obs.at_once_saponification` | 煮たあと赤くない（すぐに終点） | `game/scripts/research_notebook.gd:1414` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.at_once_acid` | すぐに赤くなる（すぐに終点） | `game/scripts/research_notebook.gd:1414` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.obs.at_once_free_alkali` | すぐに色が消える（すぐに終点） | `game/scripts/research_notebook.gd:1414` | 表示文（`lime_observation_text`） | なし |
| `soap_panel.reading.sv` | けん化価 %s mg KOH/g | `game/scripts/soap_panel.gd:882`<br>`game/scripts/soap_panel.gd:909` | 表示文（`blank_reading_line`） | `%s` ← `("` |
| `soap_panel.reading.av` | 酸価 %s mg KOH/g | `game/scripts/soap_panel.gd:883`<br>`game/scripts/soap_panel.gd:911` | 表示文（`blank_reading_line`） | `%s` ← `("` |
| `soap_panel.reading.free_alkali` | 遊離アルカリ %s %%（NaOH として） | `game/scripts/soap_panel.gd:884`<br>`game/scripts/soap_panel.gd:913` | 表示文（`blank_reading_line`） | `%s`, `%%` ← `("` |
| `soap_panel.reading.clark` | 硬度 %s 度（Clark の表から） | `game/scripts/soap_panel.gd:900` | 操作結果の表示（`_render_results`） | `%s` ← `("` |
| `soap_panel.reading.burette` | ビュレットの読み %s mL | `game/scripts/high_pressure_panel.gd:1612`<br>`game/scripts/nitric_view.gd:264`<br>`game/scripts/soap_panel.gd:881`<br>`game/scripts/soap_panel.gd:901`<br>`game/scripts/soap_panel.gd:915`<br>`game/scripts/soap_panel.gd:917` | 表示文（`reading_line`） | `%s` ← `elec._measure_text(reading` |
| `soap_panel.reading.balance` | 天秤 %s g | `game/scripts/soap_panel.gd:919`<br>`game/scripts/soap_panel.gd:927` | 操作結果の表示（`_render_results`） | `%s` ← `Metallurgy._grams(titration.balance)` |
| `soap_panel.refusal.short` | 材料が足りません。 | `game/scripts/soap_panel.gd:85` | 表示文 | なし |
| `soap_panel.refusal.causticize_temperature` | この温度では苛性化を計算できません。%d〜%d ℃ で試してください。 | `game/scripts/soap_panel.gd:86` | 表示文 | `%d`, `%d` |
| `soap_panel.refusal.lye_too_strong` | 苛性液が濃すぎて、計算できる範囲の外です。水を足してください。 | `game/scripts/soap_panel.gd:87` | 表示文 | なし |
| `soap_panel.refusal.lye_unsolved` | この苛性化は計算できませんでした。配合を見直してください。 | `game/scripts/soap_panel.gd:88` | 表示文 | なし |
| `soap_panel.refusal.not_causticizing_charge` | 苛性化の釜にソーダ灰と消石灰と水を入れてください。 | `game/scripts/soap_panel.gd:89` | 表示文 | なし |
| `soap_panel.refusal.no_water` | 水が入っていません。 | `game/scripts/soap_panel.gd:90` | 表示文 | なし |
| `soap_panel.refusal.kettle_temperature` | この温度ではけん化を扱えません。 | `game/scripts/soap_panel.gd:91` | 表示文 | なし |
| `soap_panel.refusal.not_salt` | 塩析に使えるのは食塩だけです。 | `game/scripts/soap_panel.gd:92` | 表示文 | なし |
| `soap_panel.refusal.nothing_to_salt_out` | 塩析するもの（石けん）がありません。 | `game/scripts/soap_panel.gd:93` | 表示文 | なし |
| `soap_panel.refusal.no_soap` | 石けんがありません。 | `game/scripts/soap_panel.gd:94` | 表示文 | なし |
| `soap_panel.refusal.bottle_measure` | 試験の瓶の水の量が、試験の決まりと違います。 | `game/scripts/soap_panel.gd:95` | 表示文 | なし |
| `soap_panel.refusal.not_soap_solution` | この試験に使えるのは Clark の石けん液だけです。 | `game/scripts/soap_panel.gd:96` | 表示文 | なし |
| `soap_panel.refusal.sample_measure` | 試料の量が、滴定に使える範囲の外です。 | `game/scripts/soap_panel.gd:97` | 表示文 | なし |
| `soap_panel.refusal.time` | この時間は扱える範囲の外です。 | `game/scripts/soap_panel.gd:98` | 表示文 | なし |
| `soap_panel.refusal.unsupported` | この材料の成分は、石けんの計算で扱えません。 | `game/scripts/soap_panel.gd:99` | 表示文 | なし |
| `soap_panel.refusal.occupied` | この器具は使用中です。 | `game/scripts/soap_panel.gd:100` | 表示文 | なし |
| `soap_panel.refusal.unknown_method` | この分析の方法は扱えません。 | `game/scripts/soap_panel.gd:101` | 表示文 | なし |
| `soap_panel.note.saponify` | けん化は、最後まで進んだ上限として計算しています。速さは数えていません。 | `game/scripts/soap_panel.gd:105` | 表示文 | なし |
| `soap_panel.note.causticize` | 苛性化は平衡で計算しています（15〜100 ℃）。 | `game/scripts/soap_panel.gd:106` | 表示文 | なし |
| `soap_panel.note.salt_out` | 塩析の分かれ方は暫定の計算です。 | `game/scripts/soap_panel.gd:107` | 表示文 | なし |
| `soap_panel.note.hardness` | 硬水で沈む石けんの量は、化学量論の上限です。 | `game/scripts/soap_panel.gd:108` | 表示文 | なし |
| `soap_panel.note.clark` | Clark の石けん液は、Clark（1847）の表から検定しています。 | `game/scripts/soap_panel.gd:109` | 表示文 | なし |
| `soap_panel.note.fats` | 油脂の組成は、USDA FoodData Central（CC0）の代表の食品から取っています。 | `game/scripts/soap_panel.gd:110` | 表示文 | なし |
| `soap_panel.predict_sv` | 予測するけん化価 %s mg KOH/g | `game/scripts/soap_panel.gd:370` | 表示文（`_study_spec`） | `%s` ← `("` |
| `soap_panel.instrument.burette` | ビュレット | `game/scripts/research_notebook.gd:2211`<br>`game/scripts/research_notebook.gd:2248` | 表示文（`instrument_name`） | なし |
| `soap_panel.instrument.titration_sample` | 試料 | `game/scripts/research_notebook.gd:1730` | 表示文（`soap_vessel`） | なし |
| `soap_panel.instrument.blank` | 空試験 | `game/scripts/research_notebook.gd:1730` | 表示文（`soap_vessel`） | なし |

## study_column

画面・部品：study_column

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `study_column.blank_check` | 空試験も行う | `game/scripts/study_column.gd:540` | ラベル・本文（`blank_check`） | なし |
| `study_column.blank_note` | 空試験は、試料を入れずに同じ操作をして、試薬や器具から出る分を確かめます。 | `game/scripts/study_column.gd:543` | ラベル・本文（`blank_check`） | なし |
| `study_column.blank_line` | 空試験　%s | `game/scripts/research_notebook.gd:45` | 表示文（`blank_text`） | `%s` ← `text` |
| `study_column.role_negative` | 陰性の対照 | `game/scripts/research_notebook.gd:206`<br>`game/scripts/research_notebook.gd:607`<br>`game/scripts/study_column.gd:119` | 表示文（`_build_ui`） | なし |
| `study_column.role_positive` | 陽性の対照 | `game/scripts/research_notebook.gd:206`<br>`game/scripts/research_notebook.gd:607`<br>`game/scripts/study_column.gd:120` | 表示文（`_build_ui`） | なし |
| `study_column.no_control` | 対照なし | `game/scripts/research_notebook.gd:584` | 表示文（`no_control_text`） | なし |
| `study_column.tolerance_limit` | 誤差上限は %s まで（器具の誤差の 5 倍か、予測の値の 10 %% の大きいほう）。 | `game/scripts/research_notebook.gd:736`<br>`game/scripts/study_column.gd:196`<br>`game/scripts/study_column.gd:259` | ラベル・本文（`_prediction_dialog`） | `%s`, `%%` ← `limit_text(float(response.limit)` |

## sulfuric_panel

画面・部品：sulfuric_panel

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `sulfuric_panel.title` | 硫酸の製造 | `game/scripts/facility.gd:65`<br>`game/scripts/lab_bench.gd:290`<br>`game/scripts/research_notebook.gd:134`<br>`game/scripts/saved_text.gd:40`<br>`game/scripts/sulfuric_panel.gd:89` | ボタン（`_build_ui`） | なし |
| `sulfuric_panel.tab_bench` | 実験台 | `game/scripts/sulfuric_panel.gd:105` | 表示文（`_ready`） | なし |
| `sulfuric_panel.tab_pilot` | パイロット | `game/scripts/sulfuric_panel.gd:106` | 表示文（`_ready`） | なし |
| `sulfuric_panel.tab_absorber` | 回収塔の試験 | `game/scripts/research_notebook.gd:1055`<br>`game/scripts/saved_text.gd:78`<br>`game/scripts/sulfuric_panel.gd:107`<br>`game/scripts/sulfuric_panel.gd:236` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.reagent_sulfur` | 硫黄 | `game/scripts/research_notebook.gd:945`<br>`game/scripts/research_notebook.gd:1824`<br>`game/scripts/sulfuric_panel.gd:533` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.reagent_nitre` | 硝石（ソーダ硝石） | `game/scripts/research_notebook.gd:946`<br>`game/scripts/research_notebook.gd:1824`<br>`game/scripts/saved_text.gd:578`<br>`game/scripts/sulfuric_panel.gd:533` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.reagent_titrant` | 水酸化ナトリウム水溶液（滴定用） | `game/scripts/research_notebook.gd:1828`<br>`game/scripts/sulfuric_panel.gd:160`<br>`game/scripts/sulfuric_panel.gd:534` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.apparatus_jar` | ガラス鐘 | `game/scripts/research_notebook.gd:1825`<br>`game/scripts/sulfuric_panel.gd:536` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.apparatus_spoon` | 燃焼さじ | `game/scripts/research_notebook.gd:1826`<br>`game/scripts/sulfuric_panel.gd:536` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.vessel_jar_water` | 鐘の中の水 | `game/scripts/research_notebook.gd:1826` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.sulfur` | 硫黄 {量} g | `game/scripts/sulfuric_panel.gd:135` | 表示文（`_build_bench`） | `{量}` |
| `sulfuric_panel.nitre` | 硝石 {量} g | `game/scripts/sulfuric_panel.gd:136` | 表示文（`_build_bench`） | `{量}` |
| `sulfuric_panel.water` | 鐘の中の水 {量} mL | `game/scripts/sulfuric_panel.gd:137` | 表示文（`_build_bench`） | `{量}` |
| `sulfuric_panel.minutes` | 置いておく時間 {分} 分 | `game/scripts/sulfuric_panel.gd:138` | 表示文（`_build_bench`） | `{分}` |
| `sulfuric_panel.temperature` | 鐘の温度 {温度} ℃ | `game/scripts/sulfuric_panel.gd:139` | 表示文（`_build_bench`） | `{温度}` |
| `sulfuric_panel.burn` | ガラス鐘の中で燃やす | `game/scripts/research_notebook.gd:1047`<br>`game/scripts/saved_text.gd:76`<br>`game/scripts/sulfuric_panel.gd:149` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.observation.blue_flame` | 青い炎をあげて燃えている | `game/scripts/research_notebook.gd:1322` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.pungent_gas_filled` | 刺激臭のある気体が鐘に満ちた | `game/scripts/research_notebook.gd:1322` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.reddish_brown_gas` | 赤褐色の気体が見える | `game/scripts/research_notebook.gd:1323` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.liquid_drops_on_glass` | 鐘の内側に液の滴がついた | `game/scripts/research_notebook.gd:1323` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.white_crystals_on_glass` | 鐘の内側に白い結晶がついた | `game/scripts/research_notebook.gd:1324` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.precipitate_dissolved` | 沈殿は溶けた | `game/scripts/research_notebook.gd:1324`<br>`game/scripts/sulfuric_panel.gd:486` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.observation.precipitate_remained` | 沈殿は溶けずに残った | `game/scripts/research_notebook.gd:1325`<br>`game/scripts/sulfuric_panel.gd:487` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.precipitate_title` | 沈殿の確認 | `game/scripts/sulfuric_panel.gd:154` | ラベル・本文（`_build_bench`） | なし |
| `sulfuric_panel.add_acid` | 希塩酸を加える | `game/scripts/research_notebook.gd:1048`<br>`game/scripts/saved_text.gd:77`<br>`game/scripts/sulfuric_panel.gd:155` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.endpoint_reading` | pH %s<br>終点までの滴下量 %s mL（±0.01 mL） | `game/scripts/recovery_panel.gd:719`<br>`game/scripts/sulfuric_panel.gd:494` | 表示文（`_render_liquor`） | `%s`, `%s` ← `["%.2f" % float(bottle.ph), "%.2f" % float(bottle.used_ml)]` |
| `sulfuric_panel.calculate` | 硫酸になった割合を計算する | `game/scripts/research_notebook.gd:1049`<br>`game/scripts/sulfuric_panel.gd:167` | 表示文（`operation_text`） | なし |
| `sulfuric_panel.fraction_result` | 滴定で求めた酸 %s mol ／ 燃やした硫黄 %s mol ＝ %s%% | `game/scripts/sulfuric_panel.gd:503` | ラベル・本文（`refresh`） | `%s`, `%s`, `%s`, `%%` ← `["%.5f" % (float(fraction.value) * basis), "%.5f" % basis, _percent(float(fraction.value))]` |
| `sulfuric_panel.titration_note` | 溶けたままの亜硫酸も酸として滴定に入ります。沈殿の確認と合わせて考えてください。 | `game/scripts/sulfuric_panel.gd:171` | ラベル・本文（`_build_bench`） | なし |
| `sulfuric_panel.source` | 硫黄源 | `game/scripts/location_study.gd:440`<br>`game/scripts/location_study.gd:2659`<br>`game/scripts/sulfuric_panel.gd:176` | 表示文（`_build_lead_controls`） | なし |
| `sulfuric_panel.source_sulfur` | 自然硫黄 | `game/scripts/location_study.gd:442`<br>`game/scripts/research_notebook.gd:878`<br>`game/scripts/sulfuric_panel.gd:177` | 選択肢（`_build_lead_controls`） | なし |
| `sulfuric_panel.source_pyrite` | 黄鉄鉱 | `game/scripts/location_study.gd:442`<br>`game/scripts/mine_panel.gd:18`<br>`game/scripts/research_notebook.gd:878`<br>`game/scripts/sulfuric_panel.gd:178` | 選択肢（`_build_lead_controls`） | なし |
| `sulfuric_panel.sample_absorber` | 吸収塔の入口と出口の気体 | `game/scripts/research_notebook.gd:879` | 表示文（`method_tooltip`） | なし |
| `sulfuric_panel.air` | 空気 理論量の {倍率} 倍 | `game/scripts/sulfuric_panel.gd:179` | 表示文（`_build_pilot`） | `{倍率}` |
| `sulfuric_panel.pilot_nitre` | 硝石 硫黄 100 に対して {量} | `game/scripts/sulfuric_panel.gd:180` | 表示文（`_build_pilot`） | `{量}` |
| `sulfuric_panel.chamber` | 室の容積 {値} m³ | `game/scripts/location_study.gd:2666`<br>`game/scripts/sulfuric_panel.gd:181` | 表示文（`lead_design_text`） | `{値}` |
| `sulfuric_panel.chamber_temperature` | 室の温度 {温度} ℃ | `game/scripts/sulfuric_panel.gd:182` | 表示文（`_build_pilot`） | `{温度}` |
| `sulfuric_panel.steam` | 水蒸気 理論量の {倍率} 倍 | `game/scripts/sulfuric_panel.gd:183` | 表示文（`_build_pilot`） | `{倍率}` |
| `sulfuric_panel.glover` | 脱硝塔 | `game/scripts/location_study.gd:448`<br>`game/scripts/location_study.gd:2660`<br>`game/scripts/sulfuric_panel.gd:185`<br>`game/scripts/sulfuric_panel.gd:188` | 表示文（`_build_lead_controls`） | なし |
| `sulfuric_panel.glover_description` | 熱い炉のガスで酸を濃くし、酸に溶けた窒素酸化物をガスへ戻す塔。 | `game/scripts/sulfuric_panel.gd:186` | ラベル・本文（`_build_pilot`） | なし |
| `sulfuric_panel.absorber` | 窒素酸化物の回収塔 | `game/scripts/location_study.gd:451`<br>`game/scripts/location_study.gd:2665`<br>`game/scripts/research_notebook.gd:1829`<br>`game/scripts/sulfuric_panel.gd:191`<br>`game/scripts/sulfuric_panel.gd:225` | ラベル・本文（`_build_lead_controls`） | なし |
| `sulfuric_panel.absorber_description` | 出口のガスを濃い硫酸に通し、窒素酸化物を取り戻す塔。 | `game/scripts/sulfuric_panel.gd:192` | ラベル・本文（`_build_pilot`） | なし |
| `sulfuric_panel.tower_unused` | 使わない | `game/scripts/location_study.gd:450`<br>`game/scripts/location_study.gd:454`<br>`game/scripts/sulfuric_panel.gd:194` | 選択肢（`_build_lead_controls`） | なし |
| `sulfuric_panel.prediction_unmeasured` | この条件で硫酸になる割合は、まだ測っていません。 | `game/scripts/location_study.gd:769`<br>`game/scripts/sulfuric_panel.gd:202`<br>`game/scripts/sulfuric_panel.gd:553` | 表示文（`lead_prediction_text`） | なし |
| `sulfuric_panel.prediction_estimate` | あなたの記録からの推定：硫酸になる割合 %s%%（±%s）、硝石の消費 硫黄 100 に対して %s | `game/scripts/location_study.gd:766`<br>`game/scripts/sulfuric_panel.gd:549` | 表示文（`lead_prediction_text`） | `%s`, `%%`, `%s`, `%s` ← `["%.1f" % (float(prediction.conversion) * 100.0), Uncertainty.number(float(prediction.standard_uncertainty) * 100.0), "%.2f" % float(prediction.nitre_per_100_sulfur)]` |
| `sulfuric_panel.water_short` | 水蒸気が足りません。室に白い結晶がたまり、硫酸になりません。 | `game/scripts/research_notebook.gd:1325`<br>`game/scripts/sulfuric_panel.gd:214` | 表示文（`observation_text`） | なし |
| `sulfuric_panel.result_conversion` | 硫酸になった割合 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:509` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.result_acid_strength` | 酸の濃度 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:510` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.result_nitre` | 硝石の消費 硫黄 100 に対して %s（±%s） | `game/scripts/sulfuric_panel.gd:511` | 表示文（`refresh`） | `%s`, `%s` |
| `sulfuric_panel.result_exit_so2` | 排ガスの二酸化硫黄 %s kg/日（±%s） | `game/scripts/sulfuric_panel.gd:512` | 表示文（`refresh`） | `%s`, `%s` |
| `sulfuric_panel.result_exit_nox` | 排ガスの窒素酸化物 %s kg/日（±%s） | `game/scripts/sulfuric_panel.gd:513` | 表示文（`refresh`） | `%s`, `%s` |
| `sulfuric_panel.result_inlet` | 入口の窒素酸化物 %s | `game/scripts/sulfuric_panel.gd:522` | 表示文（`refresh`） | `%s` ← `("` |
| `sulfuric_panel.result_outlet` | 出口の窒素酸化物 %s | `game/scripts/sulfuric_panel.gd:523` | 表示文（`refresh`） | `%s` ← `("` |
| `sulfuric_panel.result_recovery` | 回収率 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:524` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.claim_example` | 硝石を加えて燃やすと、硫黄は硫酸になる | `game/scripts/sulfuric_panel.gd:250` | 入力欄の例示（`_build_notebook`） | なし |
| `sulfuric_panel.lead_chamber` | 鉛室 | `game/scripts/research_notebook.gd:1814`<br>`game/scripts/research_notebook.gd:1829` | 表示文（`vessel_name`） | なし |
| `sulfuric_panel.instrument_conversion` | 硫酸になった割合 | `game/scripts/research_notebook.gd:2192`<br>`game/scripts/research_notebook.gd:2192`<br>`game/scripts/research_notebook.gd:2198` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_acid_strength` | 酸の濃度 | `game/scripts/research_notebook.gd:2193` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_nitre` | 硝石の消費 | `game/scripts/research_notebook.gd:948`<br>`game/scripts/research_notebook.gd:2193`<br>`game/scripts/research_notebook.gd:2198` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.instrument_exit_so2` | 排ガスの二酸化硫黄 | `game/scripts/research_notebook.gd:2194` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_exit_nox` | 排ガスの窒素酸化物 | `game/scripts/research_notebook.gd:2194` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_inlet` | 入口の窒素酸化物 | `game/scripts/research_notebook.gd:2195`<br>`game/scripts/research_notebook.gd:2199` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.instrument_outlet` | 出口の窒素酸化物 | `game/scripts/research_notebook.gd:2195` | 表示文（`instrument_name`） | なし |
| `sulfuric_panel.parameter_air` | 空気 | `game/scripts/high_pressure_panel.gd:46`<br>`game/scripts/high_pressure_panel.gd:750`<br>`game/scripts/high_pressure_panel.gd:1133`<br>`game/scripts/nitric_view.gd:476`<br>`game/scripts/nitric_view.gd:758`<br>`game/scripts/research_notebook.gd:947` | 表示文 | なし |
| `sulfuric_panel.parameter_chamber` | 室の容積 | `game/scripts/research_notebook.gd:949` | 表示文（`sample_code`） | なし |
| `sulfuric_panel.result_nox_recovery` | 窒素酸化物の回収率 %s%%（±%s） | `game/scripts/sulfuric_panel.gd:516` | 表示文（`refresh`） | `%s`, `%%`, `%s` |
| `sulfuric_panel.instrument_nox_recovery` | 窒素酸化物の回収率 | `game/scripts/research_notebook.gd:2199` | 表示文（`instrument_name`） | なし |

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
| `transport.legend.pipeline` | 青：パイプライン | `game/scripts/region_map.gd:165` | 表示文（`legend_text`） | なし |
| `transport.legend.wagonway` | 橙：馬車軌道 | `game/scripts/region_map.gd:165` | 表示文（`legend_text`） | なし |
| `transport.legend.flow` | 緑の線：今日、荷が通った経路（太いほど多い） | `game/scripts/region_map.gd:166` | 表示文（`legend_text`） | なし |
| `transport.legend.roads` | 荷車道は、急な斜面を除いてどこでも通れます（地図には描きません）。 | `game/scripts/region_map.gd:166` | 表示文（`legend_text`） | なし |
| `transport.tooltip` | %s %s km ／ 今日 %s t（1 日に運べる量 %s t） | `game/scripts/region_map.gd:982`<br>`game/scripts/region_map.gd:986` | 表示文（`transport_tooltip`） | `%s`, `%s`, `%s`, `%s` ← `[kind_name(str(line.get("kind", ""))), _km(float(line.get("length_km", 0))), 				_tonnes(float(line.get("today_t", 0))), _tonnes(float(line.get("cargo_capacity_t_per_day", line.get("capacity_t_per_day", 0))))]` |
| `transport.kind.pipeline` | パイプライン | `game/scripts/region_map.gd:993`<br>`game/scripts/transport_panel.gd:54` | 表示文（`kind_name`） | なし |
| `transport.kind.wagonway` | 馬車軌道 | `game/scripts/region_map.gd:994`<br>`game/scripts/transport_panel.gd:55` | 表示文（`kind_name`） | なし |
| `transport.kind.road` | 荷車道 | `game/scripts/region_map.gd:995` | 表示文（`kind_name`） | なし |
| `transport.panel.heading` | 交通を建設する | `game/scripts/transport_panel.gd:49` | ラベル・本文（`_init`） | なし |
| `transport.panel.cargo` | 運ぶもの | `game/scripts/transport_panel.gd:57` | 表示文（`_init`） | なし |
| `transport.cargo.water` | 水 | `game/scripts/transport_panel.gd:11` | 表示文 | なし |
| `transport.cargo.brine` | 鹹水 | `game/scripts/transport_panel.gd:11` | 表示文 | なし |
| `transport.cargo.sulfuric_acid` | 硫酸 | `game/scripts/transport_panel.gd:11` | 表示文 | なし |
| `transport.description.pipeline` | 液体を管で流します。建設費はかかりますが、大量の水や鹹水を安く運べます。固体は運べません。 | `game/scripts/transport_panel.gd:199` | ラベル・本文（`_kind_changed`） | なし |
| `transport.description.wagonway` | 木や鉄の軌条の上を、馬が貨車を引きます。荷車道より安く、多く運べます。急な坂は越えられません。 | `game/scripts/transport_panel.gd:199` | ラベル・本文（`_kind_changed`） | なし |
| `transport.panel.pick_start` | 始点を選ぶ | `game/scripts/transport_panel.gd:74` | ボタン（`_init`） | なし |
| `transport.panel.pick_end` | 終点を選ぶ | `game/scripts/transport_panel.gd:76` | ボタン（`_init`） | なし |
| `transport.panel.guide_start` | 地図で始点を選んでください。 | `game/scripts/transport_panel.gd:256` | ラベル・本文（`_render_quote`） | なし |
| `transport.panel.guide_end` | 地図で終点を選んでください。 | `game/scripts/transport_panel.gd:256` | ラベル・本文（`_render_quote`） | なし |
| `transport.quote.length` | 長さ %s km | `game/scripts/transport_panel.gd:263` | ラベル・本文（`_render_quote`） | `%s` ← `Map._km(float(quote.length_km))` |
| `transport.quote.construction` | 建設費 %s 銀 | `game/scripts/transport_panel.gd:264` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.construction_silver)))` |
| `transport.quote.capacity` | 1 日に運べる量 %s t | `game/scripts/transport_panel.gd:266` | ラベル・本文（`_render_quote`） | `%s` ← `Map._tonnes(capacity)` |
| `transport.quote.rate` | 運賃 %s 銀/(t·km)（荷車道は %s） | `game/scripts/transport_panel.gd:267` | ラベル・本文（`_render_quote`） | `%s`, `%s` ← `[rate(float(quote.rate_silver_per_t_km)), rate(float(quote.road_rate_silver_per_t_km))]` |
| `transport.quote.upkeep` | 維持費 %s 銀/日 | `game/scripts/transport_panel.gd:268` | ラベル・本文（`_render_quote`） | `%s` ← `Bar.grouped(str(int(quote.upkeep_silver_per_day)))` |
| `transport.panel.build` | 建設する | `game/scripts/transport_panel.gd:91` | ボタン（`_init`） | なし |
| `transport.panel.cancel` | やめる | `game/scripts/transport_panel.gd:94`<br>`game/scripts/transport_panel.gd:364` | ボタン（`_init`） | なし |
| `transport.list.row_cargo` | %s（%s） %s km ／ 今日 %s t | `game/scripts/transport_panel.gd:331` | 表示文（`line_text`） | `%s`, `%s`, `%s`, `%s` ← `[kind_text, cargo_name(str(line.cargo)), length, today]` |
| `transport.list.row` | %s %s km ／ 今日 %s t | `game/scripts/transport_panel.gd:332` | 表示文（`line_text`） | `%s`, `%s`, `%s` ← `[kind_text, length, today]` |
| `transport.list.remove` | 撤去 | `game/scripts/transport_panel.gd:347`<br>`game/scripts/transport_panel.gd:359`<br>`game/scripts/transport_panel.gd:363` | ボタン（`_render_list`） | なし |
| `transport.error.no_route` | この二つの地点を、%s で結べる経路がありません（勾配が急すぎるか、水域が間にあります）。 | `game/scripts/transport_panel.gd:396` | エラー表示（`error_text`） | `%s` ← `Map.kind_name(line_kind)` |
| `transport.error.no_pipe` | %s を流せる管がありません（腐食に耐える管が必要です）。 | `game/scripts/transport_panel.gd:397` | エラー表示（`error_text`） | `%s` ← `cargo_name(str(error.get("cargo"` |
| `transport.error.in_use` | 荷を運んでいる途中のため、いまは撤去できません。 | `game/scripts/transport_panel.gd:398` | エラー表示（`error_text`） | なし |
| `transport.result.built` | %s を建設しました（%s km、%s 銀）。 | `game/scripts/transport_panel.gd:292` | 表示文（`build`） | `%s`, `%s`, `%s` ← `[Map.kind_name(str(result.kind)), Map._km(float(result.length_km)), Bar.grouped(str(int(result.construction_silver)))]` |
| `transport.confirm.remove` | %s（%s km）を撤去します。建設費は戻りません。 | `game/scripts/transport_panel.gd:362` | 確認ダイアログの本文（`confirm_remove`） | `%s`, `%s` ← `[Map.kind_name(str(line.kind)), Map._km(float(line.length_km))]` |
| `transport.panel.kind` | 種類 | `game/scripts/transport_panel.gd:50` | 表示文（`_init`） | なし |
| `transport.panel.diameter` | 口径 | `game/scripts/transport_panel.gd:63` | 表示文（`_init`） | なし |
| `transport.diameter.option` | %d mm（1 日 %s t） | `game/scripts/transport_panel.gd:174` | 選択肢（`_fill_diameters`） | `%d`, `%s` ← `[mm, cap]` |
| `transport.list.heading` | 建てた交通 | `game/scripts/transport_panel.gd:100` | ラベル・本文（`_init`） | なし |
| `transport.result.removed` | %s（%s km）を撤去しました。 | `game/scripts/transport_panel.gd:385` | 操作結果の表示（`remove_line`） | `%s`, `%s` ← `[Map.kind_name(str(line.get("kind", ""))), Map._km(float(line.get("length_km", 0)))]` |

## works

画面・部品：works

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `works.panel.heading` | 施設を建てる | `game/scripts/works_panel.gd:233` | ラベル・本文（`_init`） | なし |
| `works.panel.description` | 選んだ地点に、伐採所・炭焼き窯・コークス炉・高炉・ガラス工房・石灰窯・石けん工場・過リン酸石灰工場・硫安工場・動力所・食塩電解工場・アンモニア合成工場・硝酸工場・頁岩の乾留工場・製油所・タール蒸留所・アリザリン工場・ゴム工場・木材乾留所・ホルマリン工場・タール酸の抽出所・合成フェノール工場・フェノール樹脂工場・カゼイン樹脂工場を建てます。伐採所のほかは、この地域の倉庫から材料を取り、できたものを倉庫に戻します。 | `game/scripts/works_panel.gd:236` | ラベル・本文（`_init`） | なし |
| `works.name.logging_camp` | 伐採所 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.charcoal_kiln` | 炭焼き窯 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.coke_ovens` | コークス炉 | `game/scripts/works_panel.gd:18`<br>`game/scripts/works_panel.gd:2816` | 表示文 | なし |
| `works.error.no_forest` | この地点には森林がありません。 | `game/scripts/works_panel.gd:251`<br>`game/scripts/works_panel.gd:1321` | エラー表示（`_init`） | なし |
| `works.camp.rate` | 伐る量 %s t/日（乾いた木の量） | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.camp.stock` | 森林の残り %s t | `game/scripts/works_panel.gd:1936` | 表示文（`add_details`） | `%s` |
| `works.camp.growth` | 年の成長 %s t | `game/scripts/works_panel.gd:1937` | 表示文（`add_details`） | `%s` |
| `works.reason.exhausted` | この区画の木は伐り尽くしました。森林が戻るまで待つか、別の区画に移してください。 | `game/scripts/works_panel.gd:1807` | 表示文（`reason_lines`） | なし |
| `works.kiln.temperature` | 最終の温度 %d ℃ | `game/scripts/works_panel.gd:462` | 選択肢（`fill_temperatures`） | `%d` ← `int(t)` |
| `works.kiln.rate` | 1 日に焼く木の量 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.kiln.charcoal` | 木炭 %s t/日 | `game/scripts/works_panel.gd:1947` | 表示文（`add_details`） | `%s` |
| `works.kiln.wood` | 木 %s t/日 | `game/scripts/works_panel.gd:1948` | 表示文（`add_details`） | `%s` |
| `works.kiln.yield` | 炭の収率 %.1f%% | `game/scripts/works_panel.gd:1949` | 表示文（`add_details`） | `%.1f`, `%%` |
| `works.ovens.rate` | 1 日に乾留する原炭の量 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.ovens.coke` | コークス %s t/日 | `game/scripts/works_panel.gd:2030` | 表示文（`add_details`） | `%s` |
| `works.ovens.coal` | 原炭 %s t/日 | `game/scripts/works_panel.gd:2031` | 表示文（`add_details`） | `%s` |
| `works.ovens.tar` | タール %s t/日 | `game/scripts/works_panel.gd:2032` | 表示文（`add_details`） | `%s` |
| `works.ovens.liquor` | アンモニア水 %s t/日 | `game/scripts/works_panel.gd:2033` | 表示文（`add_details`） | `%s` |
| `works.ovens.gas` | ガス %s m³/日（うち炉の加熱に %s m³、残りは燃やして捨てています） | `game/scripts/works_panel.gd:2034` | 表示文（`add_details`） | `%s`, `%s` |
| `works.ovens.note` | 副産物は倉庫にたまります。アンモニア水は硫安工場で使えます。 | `game/scripts/works_panel.gd:2084` | ラベル・本文（`add_details`） | なし |
| `works.reason.coal_out_of_range` | この石炭は、コークス炉で計算できる範囲の外です（900 ℃ の試験のデータがありません）。 | `game/scripts/works_panel.gd:1808` | 表示文（`reason_lines`） | なし |
| `works.item.wood` | 木材 | `game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:60`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25`<br>`game/scripts/works_panel.gd:32` | 表示文（`_draw`） | なし |
| `works.item.wood_broadleaf` | 木材（広葉樹） | `game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.wood_conifer` | 木材（針葉樹） | `game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.charcoal` | 木炭 | `game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2055`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25`<br>`game/scripts/works_panel.gd:32` | 表示文（`_draw`） | なし |
| `works.item.coke` | コークス | `game/scripts/location_study.gd:2055`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.tar` | タール | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.liquor` | アンモニア水 | `game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.seam.main` | 石炭（主層） | `game/scripts/metallurgy_panel.gd:78`<br>`game/scripts/works_panel.gd:52` | 表示文 | なし |
| `works.seam.pyritic_bench` | 石炭（黄鉄鉱を含む層） | `game/scripts/metallurgy_panel.gd:78`<br>`game/scripts/works_panel.gd:52` | 表示文 | なし |
| `works.result.built` | %sを建てました（%s）。 | `game/scripts/works_panel.gd:1732` | ラベル・本文（`build`） | `%s`, `%s` ← `[kind_name(kind), place_text(float(built.works.x_m), float(built.works.z_m))]` |
| `works.result.place` | 東 %s km・南 %s km | `game/scripts/works_panel.gd:1371` | 表示文（`place_text`） | `%s`, `%s` ← `["%.2f" % (x_m / 1000.0), "%.2f" % (z_m / 1000.0)]` |
| `works.result.rate_changed` | 次の日から新しい量で動かします。 | `game/scripts/regional_inventory.gd:1924`<br>`game/scripts/works_panel.gd:1034`<br>`game/scripts/works_panel.gd:1081`<br>`game/scripts/works_panel.gd:1928`<br>`game/scripts/works_panel.gd:2159`<br>`game/scripts/works_panel.gd:2182`<br>`game/scripts/works_panel.gd:2199`<br>`game/scripts/works_panel.gd:2215`<br>`game/scripts/works_panel.gd:2252`<br>`game/scripts/works_panel.gd:2333`<br>`game/scripts/works_panel.gd:2360`<br>`game/scripts/works_panel.gd:2423`<br>`game/scripts/works_panel.gd:2480`<br>`game/scripts/works_panel.gd:2655`<br>`game/scripts/works_panel.gd:2787`<br>`game/scripts/works_panel.gd:2847` | 操作結果の表示（`set_hcl_absorber_water`） | なし |
| `works.reason.no_wood` | 倉庫に木材がないため、止まっています。 | `game/scripts/works_panel.gd:123`<br>`game/scripts/works_panel.gd:1811` | 表示文（`crude_names`） | なし |
| `works.reason.no_coal` | 倉庫にコークスに向く石炭がないため、止まっています。 | `game/scripts/works_panel.gd:1811` | 表示文（`reason_lines`） | なし |
| `works.error.not_land` | この地点には建てられません（陸ではありません）。 | `game/scripts/works_panel.gd:1322` | エラー表示（`error_text`） | なし |
| `works.error.temperature` | この温度では計算できません。%d〜%d ℃ で選んでください。 | `game/scripts/works_panel.gd:1334`<br>`game/scripts/works_panel.gd:1353` | エラー表示（`error_text`） | `%d`, `%d` ← `[low, high]` |
| `works.button.remove` | 撤去する | `game/scripts/works_panel.gd:2104`<br>`game/scripts/works_panel.gd:2945`<br>`game/scripts/works_panel.gd:2952` | ボタン（`add_details`） | なし |
| `works.confirm.remove` | %sを撤去します。建設費は戻りません。よろしいですか？ | `game/scripts/works_panel.gd:2948` | 確認ダイアログの本文（`confirm_remove`） | `%s` ← `kind_name(kind)` |
| `works.legend` | △ 伐採所　□ 炭焼き窯　◆ コークス炉　▲ 高炉　◎ ガラス工房　▽ 石灰窯　○ 石けん工場　◁ 過リン酸石灰工場　▷ 硫安工場　☆ 動力所　❖ 食塩電解工場　◩ アンモニア合成工場　■ 硝酸工場　▤ 頁岩の乾留工場　▦ 製油所　▼ タール蒸留所　✚ アリザリン工場　◇ 木材乾留所　◉ ホルマリン工場　▨ タール酸の抽出所　⊗ 合成フェノール工場　▥ フェノール樹脂工場　⊘ カゼイン樹脂工場　◐ ゴム工場　★ 火薬庫　◑ パルプ工場　◒ 二硫化炭素工場　◓ ビスコース工場　▩ 銅アンモニア工場 | `game/scripts/region_map.gd:161` | 表示文（`legend_text`） | なし |
| `works.note.simplified` | 窯と炉の収率は、研究室とパイロットの試験の値をそのまま使っています。運賃は数えていますが、運ぶ日数は数えていません。 | `game/scripts/works_panel.gd:2108`<br>`game/scripts/works_panel.gd:2129` | 表示文（`add_details`） | なし |
| `works.name.blast_furnace` | 高炉 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.furnace.rate` | 1 日に装入する鉱石の量 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.furnace.fuel` | 燃料 | `game/scripts/works_panel.gd:496`<br>`game/scripts/works_panel.gd:528`<br>`game/scripts/works_panel.gd:570`<br>`game/scripts/works_panel.gd:1203` | 表示文（`furnace_inputs`） | なし |
| `works.furnace.limestone` | 石灰石（鉱石 1 t あたり）%s t | `game/scripts/location_study.gd:596`<br>`game/scripts/works_panel.gd:500` | 表示文（`_build_iron_controls`） | `%s` |
| `works.furnace.blast` | 送風の温度 %d ℃ | `game/scripts/location_study.gd:593`<br>`game/scripts/works_panel.gd:509` | 表示文（`_build_iron_controls`） | `%d` |
| `works.furnace.stove_check` | 熱風炉をつける（建設費 %s 銀） | `game/scripts/works_panel.gd:1519` | ラベル・本文（`requote`） | `%s` ← `Bar.grouped(str(int(read.stove_silver)))` |
| `works.furnace.stove_button` | 熱風炉をつける | `game/scripts/works_panel.gd:2163`<br>`game/scripts/works_panel.gd:2925`<br>`game/scripts/works_panel.gd:2929` | ボタン（`add_furnace_settings`） | なし |
| `works.furnace.stove_confirm` | 熱風炉をつけます。建設費 %s 銀。よろしいですか？ | `game/scripts/works_panel.gd:2928` | 確認ダイアログの本文（`confirm_stove`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.furnace.cold_blast` | 熱風炉がないので、送風は外気の温度です。 | `game/scripts/works_panel.gd:512` | ラベル・本文（`furnace_inputs`） | なし |
| `works.furnace.pig_iron` | 銑鉄 %s t/日 | `game/scripts/works_panel.gd:1955` | 表示文（`add_details`） | `%s` |
| `works.furnace.slag` | スラグ %s t/日 | `game/scripts/works_panel.gd:1956` | 表示文（`add_details`） | `%s` |
| `works.furnace.fuel_line` | 燃料 %s t/日（銑鉄 1 t あたり %s t） | `game/scripts/works_panel.gd:1957` | 表示文（`add_details`） | `%s`, `%s` |
| `works.furnace.limestone_line` | 石灰石 %s t/日 | `game/scripts/works_panel.gd:1958` | 表示文（`add_details`） | `%s` |
| `works.furnace.top_gas` | 炉頂ガス %s m³/日（うち熱風炉で燃やす %s m³） | `game/scripts/works_panel.gd:1959` | 表示文（`add_details`） | `%s`, `%s` |
| `works.furnace.slag_stiff` | スラグが流れにくく、炉の働きが落ちています。石灰石の量を見直してください。 | `game/scripts/works_panel.gd:1833` | 表示文（`reason_lines`） | なし |
| `works.furnace.heat_short` | 炉の熱が足りず、生産が落ちています。 | `game/scripts/works_panel.gd:1838` | 表示文（`reason_lines`） | なし |
| `works.furnace.note_model` | 高炉は、反応が平衡に近づく上限と熱の収支から計算しています。炉の中の詳しい流れは計算していません。 | `game/scripts/works_panel.gd:2108` | 表示文（`add_details`） | なし |
| `works.furnace.note_liquidus` | スラグが流れるかどうかは、組成から液になる温度を補間して判定しています。粘りけは数えていません。 | `game/scripts/works_panel.gd:2108` | 表示文（`add_details`） | なし |
| `works.furnace.slag_out_of_range` | このスラグの組成は、判定に使う測定の範囲の外です。 | `game/scripts/works_panel.gd:1836` | 表示文（`reason_lines`） | なし |
| `works.slag.dispose` | スラグを処分する（%s 銀） | `game/scripts/regional_inventory.gd:375` | ボタン（`refresh`） | `%s` ← `Bar.grouped(str(int(works_read.get("slag_disposal_silver"` |
| `works.result.slag_disposed` | スラグを処分しました（%s 銀）。 | `game/scripts/regional_inventory.gd:1421` | 操作結果の表示（`dispose_works_slag`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.reason.no_ore` | 倉庫に鉱石がないため、止まっています。 | `game/scripts/works_panel.gd:50` | 表示文（`crude_names`） | なし |
| `works.reason.no_fuel` | 倉庫に燃料がないため、止まっています。 | `game/scripts/works_panel.gd:45`<br>`game/scripts/works_panel.gd:50`<br>`game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:65`<br>`game/scripts/works_panel.gd:78`<br>`game/scripts/works_panel.gd:86`<br>`game/scripts/works_panel.gd:103`<br>`game/scripts/works_panel.gd:123`<br>`game/scripts/works_panel.gd:130`<br>`game/scripts/works_panel.gd:135`<br>`game/scripts/works_panel.gd:138`<br>`game/scripts/works_panel.gd:139`<br>`game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.reason.no_limestone` | 倉庫に石灰石がないため、止まっています。 | `game/scripts/works_panel.gd:50`<br>`game/scripts/works_panel.gd:130` | 表示文（`crude_names`） | なし |
| `works.reason.ore_out_of_range` | この鉱石は、高炉で計算できる範囲の外です。 | `game/scripts/works_panel.gd:50` | 表示文（`crude_names`） | なし |
| `works.reason.furnace_out_of_range` | この装入は、高炉で計算できる範囲の外です。 | `game/scripts/works_panel.gd:50` | 表示文（`crude_names`） | なし |
| `works.result.stove` | 熱風炉をつけました（%s 銀）。送風の温度は %d ℃ から始めます。 | `game/scripts/works_panel.gd:2934` | 表示文（`confirm_stove`） | `%s`, `%d` ← `[Bar.grouped(str(int(done.get("silver", 0)))), int(done.get("blast_c", 0))]` |
| `works.item.pig_iron` | 銑鉄 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.slag` | スラグ | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.pig_iron.sell_dialog` | 銑鉄 %s を %s の市場で売ります。代金の見込みは %s 銀（1 kg あたり %s 銀）。 | `game/scripts/regional_inventory.gd:1391` | ラベル・本文（`sell_pig_iron`） | `%s`, `%s`, `%s`, `%s` ← `[quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))]` |
| `works.detail.daily` | 1 日の費用 %s 銀（人件費・維持費・運搬） | `game/scripts/works_panel.gd:2080` | ラベル・本文（`add_details`） | `%s` ← `Bar.grouped(str(daily))` |
| `works.lot_place` | %s（東 %s km・南 %s km） | `game/scripts/petroleum_lab_panel.gd:263`<br>`game/scripts/planet.gd:566`<br>`game/scripts/regional_inventory.gd:1832` | 表示文（`listed_name`） | `%s`, `%s`, `%s` |
| `works.pig_iron.sell_freight` | 都市までの運賃 %s 銀（代金から引きます） | `game/scripts/regional_inventory.gd:922`<br>`game/scripts/regional_inventory.gd:987`<br>`game/scripts/regional_inventory.gd:1062`<br>`game/scripts/regional_inventory.gd:1119`<br>`game/scripts/regional_inventory.gd:1164`<br>`game/scripts/regional_inventory.gd:1298`<br>`game/scripts/regional_inventory.gd:1353`<br>`game/scripts/regional_inventory.gd:1395`<br>`game/scripts/regional_inventory.gd:1575` | ラベル・本文（`petroleum_sale_dialog`） | `%s` ← `Bar.grouped(str(int(quote.get("freight_silver"` |
| `works.name.glassworks` | ガラス工房 | `game/scripts/works_panel.gd:18`<br>`game/scripts/works_panel.gd:2904` | 表示文 | なし |
| `works.name.lime_kiln` | 石灰窯 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.glass.rate` | 1 日に溶かす配合の量 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.glass.sand` | 砂（配合 1 t あたり）%s t | `game/scripts/works_panel.gd:33` | 表示文（`crude_names`） | `%s` |
| `works.glass.soda_ash` | ソーダ灰（同）%s t | `game/scripts/works_panel.gd:33` | 表示文（`crude_names`） | `%s` |
| `works.glass.limestone` | 石灰石（同）%s t | `game/scripts/works_panel.gd:33` | 表示文（`crude_names`） | `%s` |
| `works.glass.cullet` | カレット（同）%s t | `game/scripts/works_panel.gd:33` | 表示文（`crude_names`） | `%s` |
| `works.kiln_fuel.coal` | 石炭 | `game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2057`<br>`game/scripts/works_panel.gd:32` | 表示文（`_draw`） | なし |
| `works.glass.glass` | ガラス %s t/日 | `game/scripts/works_panel.gd:1967` | 表示文（`add_details`） | `%s` |
| `works.glass.fuel_line` | 燃料 %s t/日（ガラス 1 t あたり %s t） | `game/scripts/works_panel.gd:1968` | 表示文（`add_details`） | `%s`, `%s` |
| `works.glass.color` | ガラスの色：%s | `game/scripts/works_panel.gd:1969` | 表示文（`add_details`） | `%s` |
| `works.glass.regenerative_button` | 蓄熱式の窯にする（建設費 %s 銀） | `game/scripts/works_panel.gd:2186` | ボタン（`add_kiln_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.glass.regenerative_confirm` | 蓄熱式の窯に改造します。建設費 %s 銀。よろしいですか？ | `game/scripts/works_panel.gd:2907` | 確認ダイアログの本文（`confirm_regenerative`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.result.regenerative` | 蓄熱式の窯にしました（%s 銀）。 | `game/scripts/works_panel.gd:2913` | 表示文（`confirm_regenerative`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.lime.rate` | 1 日に焼く石灰石の量 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.lime.quicklime` | 生石灰 %s t/日 | `game/scripts/works_panel.gd:1971` | 表示文（`add_details`） | `%s` |
| `works.lime.fuel_line` | 燃料 %s t/日（生石灰 1 t あたり %s t） | `game/scripts/works_panel.gd:1972` | 表示文（`add_details`） | `%s`, `%s` |
| `works.reason.no_sand` | 倉庫に砂がないため、止まっています。 | `game/scripts/works_panel.gd:36` | 表示文（`crude_names`） | なし |
| `works.reason.no_soda_ash` | 倉庫にソーダ灰がないため、止まっています。 | `game/scripts/works_panel.gd:36`<br>`game/scripts/works_panel.gd:45`<br>`game/scripts/works_panel.gd:78`<br>`game/scripts/works_panel.gd:130`<br>`game/scripts/works_panel.gd:138` | 表示文（`crude_names`） | なし |
| `works.reason.not_melting` | この配合は溶けきりません。配合を見直すか、蓄熱式の窯にしてください。 | `game/scripts/works_panel.gd:1824` | 表示文（`reason_lines`） | なし |
| `works.item.glass` | ガラス | `game/scripts/location_study.gd:2057`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.quicklime` | 生石灰 | `game/scripts/high_pressure_panel.gd:48`<br>`game/scripts/high_pressure_panel.gd:771`<br>`game/scripts/high_pressure_panel.gd:1140`<br>`game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2057`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.sand` | 砂 | `game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:57` | 表示文（`_material_name`） | なし |
| `works.kiln.note_heat` | 窯の燃料は熱の収支から出しています。窯の壁からの熱の逃げは史料の値を使った暫定です。 | `game/scripts/works_panel.gd:2110`<br>`game/scripts/works_panel.gd:2111` | 表示文（`add_details`） | なし |
| `works.lime.note_burn` | 窯の中で石灰石はすべて焼けるとしています（速さは数えていません）。 | `game/scripts/works_panel.gd:2111` | 表示文（`add_details`） | なし |
| `works.glass.sell_dialog` | ガラス %s を %s の市場で売ります。代金の見込みは %s 銀（1 kg あたり %s 銀）。 | `game/scripts/regional_inventory.gd:1343` | 表示文（`ware_sale_dialog`） | `%s`, `%s`, `%s`, `%s` |
| `works.lime.sell_dialog` | 生石灰 %s を %s の市場で売ります。代金の見込みは %s 銀（1 kg あたり %s 銀）。 | `game/scripts/regional_inventory.gd:1343` | 表示文（`ware_sale_dialog`） | `%s`, `%s`, `%s`, `%s` |
| `works.glass.grade` | 品位の係数 %s（色・粒・泡から） | `game/scripts/regional_inventory.gd:1349` | ラベル・本文（`ware_sale_dialog`） | `%s` ← `("` |
| `works.name.superphosphate_works` | 過リン酸石灰工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.superphosphate.rate` | 1 日に混ぜるリン酸の原料 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.superphosphate.feed` | 原料 | `game/scripts/works_panel.gd:548` | 表示文（`superphosphate_inputs`） | なし |
| `works.superphosphate.days` | 熟成の日数 %d 日 | `game/scripts/works_panel.gd:552` | 表示文（`superphosphate_inputs`） | `%d` |
| `works.superphosphate.output` | 過リン酸石灰 %s t/日 | `game/scripts/works_panel.gd:2065` | 表示文（`add_details`） | `%s` |
| `works.superphosphate.acid` | 硫酸 %s t/日 | `game/scripts/works_panel.gd:2066` | 表示文（`add_details`） | `%s` |
| `works.superphosphate.den` | 熟成中 %s t（%d 日後から倉庫へ） | `game/scripts/works_panel.gd:2067` | 表示文（`add_details`） | `%s`, `%d` |
| `works.superphosphate.fluorine_gas` | 出るガス（ふっ素の化合物） %s kg/日 | `game/scripts/works_panel.gd:2068` | 表示文（`add_details`） | `%s` |
| `works.superphosphate.note_power` | 混ぜるときの動力は数えていません。 | `game/scripts/works_panel.gd:2112` | 表示文（`add_details`） | なし |
| `works.superphosphate.note_fluorine` | 出るふっ素の化合物は大気へ出しています。 | `game/scripts/works_panel.gd:2112` | 表示文（`add_details`） | なし |
| `works.reason.no_phosphate_rock` | 倉庫にリン鉱石がないため、止まっています。 | `game/scripts/works_panel.gd:39` | 表示文（`crude_names`） | なし |
| `works.reason.no_bone_ash` | 倉庫に骨灰がないため、止まっています。 | `game/scripts/works_panel.gd:39` | 表示文（`crude_names`） | なし |
| `works.reason.no_sulfuric_acid` | 倉庫に硫酸がないため、止まっています。 | `game/scripts/works_panel.gd:39`<br>`game/scripts/works_panel.gd:86`<br>`game/scripts/works_panel.gd:130` | 表示文（`crude_names`） | なし |
| `works.item.phosphate_rock` | リン鉱石 | `game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:71`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.bone_ash` | 骨灰 | `game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:72`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.superphosphate` | 肥料（過リン酸石灰） | `game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:73`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.fertilizer.sell_dialog` | %s %s を %s の市場で売ります。代金の見込みは %s 銀（1 kg あたり %s 銀）。 | `game/scripts/regional_inventory.gd:687`<br>`game/scripts/regional_inventory.gd:918`<br>`game/scripts/regional_inventory.gd:983`<br>`game/scripts/regional_inventory.gd:1054`<br>`game/scripts/regional_inventory.gd:1106`<br>`game/scripts/regional_inventory.gd:1160`<br>`game/scripts/regional_inventory.gd:1290` | ラベル・本文（`nitric_sale_dialog`） | `%s`, `%s`, `%s`, `%s`, `%s` ← `[WorksPanel.item_name("nitric_acid"), quantity(float(quote.hno3_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.amount))), export_price_text(float(quote.price_per_kg))]` |
| `works.fertilizer.sell_composition` | 成分：%s | `game/scripts/regional_inventory.gd:1268` | 表示文（`fertilizer_composition_text`） | `%s` ← `str(TranslationServer.translate("planet.list_separator")).join(parts)` |
| `works.fertilizer.comp_n` | 窒素 %s %% | `game/scripts/regional_inventory.gd:1259` | 表示文（`fertilizer_composition_text`） | `%s`, `%%` ← `_assay_percent_text(float(quote.n_percent)))` |
| `works.fertilizer.comp_p2o5` | リン酸 %s %%（%s） | `game/scripts/regional_inventory.gd:1263` | 表示文（`fertilizer_composition_text`） | `%s`, `%%`, `%s` ← `[_assay_percent_text(float(quote.p2o5_percent)), str(TranslationServer.translate(from_key))]` |
| `works.fertilizer.comp_k2o` | カリ %s %% | `game/scripts/regional_inventory.gd:1265` | 表示文（`fertilizer_composition_text`） | `%s`, `%%` ← `_assay_percent_text(float(quote.k2o_percent)))` |
| `works.fertilizer.sell_unassayed` | 成分：まだ分析していません（値段は買い手が自分で量った成分で決まります） | `game/scripts/regional_inventory.gd:1256`<br>`game/scripts/regional_inventory.gd:1267` | 表示文（`fertilizer_composition_text`） | なし |
| `works.kiln.heat_short` | 窯の熱が足りず、生産が落ちています。 | `game/scripts/works_panel.gd:1843` | 表示文（`reason_lines`） | なし |
| `works.glass.regenerative_ok` | 改造する | `game/scripts/works_panel.gd:2908` | ラベル・本文（`confirm_regenerative`） | なし |
| `works.feed.phosphate_rock_row` | リン鉱石（港への到着 %s t/年まで） | `game/scripts/regional_inventory.gd:1235` | 表示文（`fertilizer_market_rows`） | `%s` |
| `works.feed.bone_ash_row` | 骨灰（買える量 %s t/年） | `game/scripts/regional_inventory.gd:1236` | 表示文（`fertilizer_market_rows`） | `%s` |
| `works.name.soap_works` | 石けん工場 | `game/scripts/saved_text.gd:590`<br>`game/scripts/works_panel.gd:18`<br>`game/scripts/works_panel.gd:2861` | 表示文 | なし |
| `works.item.soap` | 石けん | `game/scripts/location_study.gd:2057`<br>`game/scripts/saved_text.gd:589`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.tallow` | 獣脂 | `game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2057`<br>`game/scripts/saved_text.gd:584`<br>`game/scripts/works_panel.gd:25` | 表示文（`_draw`） | なし |
| `works.item.coconut_oil` | ヤシ油 | `game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2057`<br>`game/scripts/saved_text.gd:588`<br>`game/scripts/works_panel.gd:25` | 表示文（`_draw`） | なし |
| `works.item.mud_scum` | 泥とかす | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.soap.rate` | 1 回の仕込みで使う油脂 %s t（4 日ごと） | `game/scripts/works_panel.gd:21`<br>`game/scripts/works_panel.gd:2838` | 表示文 | `%s` |
| `works.soap.tallow_percent` | 獣脂の割合 %d %% | `game/scripts/works_panel.gd:564` | 表示文（`soap_inputs`） | `%d`, `%%` |
| `works.soap.tallow_note` | 残りはヤシ油です。 | `game/scripts/works_panel.gd:567` | ラベル・本文（`soap_inputs`） | なし |
| `works.soap.soap_line` | 石けん %s t/仕込み（活性分 %d %%・苛性化槽 %d 槽） | `game/scripts/works_panel.gd:2016` | 表示文（`add_details`） | `%s`, `%d`, `%%`, `%d` |
| `works.soap.fuel_line` | 燃料 %s t/日（石けん 1 t あたり %s t） | `game/scripts/works_panel.gd:2021` | 表示文（`add_details`） | `%s`, `%s` |
| `works.soap.mud_line` | 泥とかす %s t/仕込み | `game/scripts/works_panel.gd:2017` | 表示文（`add_details`） | `%s` |
| `works.soap.hardness_loss` | 水の硬さで失われる石けん %s kg/仕込み | `game/scripts/works_panel.gd:2018` | 表示文（`add_details`） | `%s` |
| `works.soap.next_end` | 次の仕込みの終わり：%d 日 | `game/scripts/works_panel.gd:2011` | 表示文（`add_details`） | `%d` |
| `works.soap.in_batch` | 仕込みの途中です。 | `game/scripts/works_panel.gd:2010` | 表示文（`add_details`） | なし |
| `works.soap.note_heat` | 熱の収支と釜の放熱は暫定です（反応熱は未評価）。 | `game/scripts/works_panel.gd:2133` | 表示文（`add_details`） | なし |
| `works.soap.note_glycerin` | 廃液のグリセリンは回収せず、川へ出しています。 | `game/scripts/works_panel.gd:2133` | 表示文（`add_details`） | なし |
| `works.soap.dispose` | 泥とかすを処分する（%s 銀） | `game/scripts/regional_inventory.gd:402` | ボタン（`refresh`） | `%s` ← `Bar.grouped(str(int(works_read.get("mud_scum_disposal_silver"` |
| `works.result.mud_disposed` | 泥とかすを処分しました（%s 銀）。 | `game/scripts/regional_inventory.gd:1432` | 操作結果の表示（`dispose_works_mud_scum`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.soap.sell_dialog` | 石けん %s を %s の市場で売ります。代金の見込みは %s 銀（1 kg あたり %s 銀）。 | `game/scripts/regional_inventory.gd:1556` | ラベル・本文（`soap_sale_dialog`） | `%s`, `%s`, `%s`, `%s` ← `[quantity(float(quote.mass_kg)), RegionWorkspace.city_name(shown_region()), Bar.grouped(str(int(quote.silver))), export_price_text(float(quote.effective_price_per_kg))]` |
| `works.soap.sell_hardness` | この都市の水の硬さ %s mg/L（CaCO₃ として） | `game/scripts/regional_inventory.gd:1565` | 表示文（`soap_sale_dialog`） | `%s` ← `("` |
| `works.soap.sell_washes` | この量で洗える回数 %s 回 | `game/scripts/regional_inventory.gd:1571` | ラベル・本文（`soap_sale_dialog`） | `%s` ← `Bar.grouped(str(roundi(float(quote.get("washes"` |
| `works.soap.sell_hardness_unmeasured` | この都市の水の硬さ：まだ分析していません | `game/scripts/regional_inventory.gd:1565` | 表示文（`soap_sale_dialog`） | なし |
| `works.soap.sell_active` | 活性分 %s %%（在来品 70 %%） | `game/scripts/regional_inventory.gd:1560` | ラベル・本文（`soap_sale_dialog`） | `%s`, `%%`, `%%` ← `roundi(float(quote.get("active_fraction"` |
| `works.reason.no_fat` | 倉庫に油脂がないため、止まっています。 | `game/scripts/works_panel.gd:45` | 表示文（`crude_names`） | なし |
| `works.reason.no_tallow` | 倉庫に獣脂が足りないため、止まっています。 | `game/scripts/works_panel.gd:45` | 表示文（`crude_names`） | なし |
| `works.reason.no_coconut_oil` | 倉庫にヤシ油が足りないため、止まっています。 | `game/scripts/works_panel.gd:45` | 表示文（`crude_names`） | なし |
| `works.reason.no_quicklime` | 倉庫に生石灰がないため、止まっています。 | `game/scripts/works_panel.gd:45`<br>`game/scripts/works_panel.gd:78`<br>`game/scripts/works_panel.gd:130`<br>`game/scripts/works_panel.gd:138` | 表示文（`crude_names`） | なし |
| `works.reason.no_salt` | 倉庫に塩がないため、止まっています。 | `game/scripts/works_panel.gd:45` | 表示文（`crude_names`） | なし |
| `works.soap.reason.salt_short` | 塩が足りないため、石けんが塩析しません（グリセリンを取れません）。 | `game/scripts/works_panel.gd:1897`<br>`game/scripts/works_panel.gd:2026` | 表示文（`reason_lines`） | なし |
| `works.reason.no_water` | 取れる川の水がないため、止まっています。 | `game/scripts/works_panel.gd:45` | 表示文（`crude_names`） | なし |
| `works.feed.tallow_row` | 獣脂（買える量 %s t/年） | `game/scripts/regional_inventory.gd:1463` | 表示文（`soap_market_rows`） | `%s` |
| `works.feed.coconut_row` | ヤシ油（港への到着 %s t/年まで） | `game/scripts/regional_inventory.gd:1465` | 表示文（`soap_market_rows`） | `%s` |
| `works.feed.configure_button` | 買い付けを設定する | `game/scripts/regional_inventory.gd:566`<br>`game/scripts/regional_inventory.gd:590`<br>`game/scripts/regional_inventory.gd:1453` | ボタン（`nitre_purchase_rows`） | なし |
| `works.feed.dialog_title` | %s を買う（%s） | `game/scripts/regional_inventory.gd:599`<br>`game/scripts/regional_inventory.gd:1496` | ダイアログの題（`configure_explosive_order`） | `%s`, `%s` ← `[item_label, city]` |
| `works.feed.rate_label` | 毎日買う量 %s t | `game/scripts/regional_inventory.gd:605`<br>`game/scripts/regional_inventory.gd:1502` | 表示文（`configure_explosive_order`） | `%s` |
| `works.feed.stop_note` | 0 にすると買い付けを止めます。 | `game/scripts/regional_inventory.gd:607`<br>`game/scripts/regional_inventory.gd:1504` | ラベル・本文（`configure_explosive_order`） | なし |
| `works.feed.price_line` | 値段 1 kg あたり %s 銀 | `game/scripts/regional_inventory.gd:609`<br>`game/scripts/regional_inventory.gd:1507` | ラベル・本文（`configure_explosive_order`） | `%s` ← `export_price_text(float(order.get("price_per_kg"` |
| `works.feed.available_line` | 今日買える量 %s t | `game/scripts/regional_inventory.gd:1512` | ラベル・本文（`_configure_feedstock`） | `%s` ← `WorksPanel.tonnes(float(market.get(feedstock` |
| `works.feed.destination_line` | 届け先：%s の倉庫 | `game/scripts/regional_inventory.gd:1515` | ラベル・本文（`_configure_feedstock`） | `%s` ← `city` |
| `works.feed.confirm_button` | 設定する | `game/scripts/regional_inventory.gd:613`<br>`game/scripts/regional_inventory.gd:1518` | ラベル・本文（`configure_explosive_order`） | なし |
| `works.feed.notice_set` | %s の買い付けを、毎日 %s t にしました。 | `game/scripts/regional_inventory.gd:621`<br>`game/scripts/regional_inventory.gd:1526` | 操作結果の表示（`configure_explosive_order`） | `%s`, `%s` ← `item_label)` |
| `works.feed.notice_stopped` | %s の買い付けを止めました。 | `game/scripts/regional_inventory.gd:621`<br>`game/scripts/regional_inventory.gd:1526` | 操作結果の表示（`configure_explosive_order`） | `%s` ← `item_label)` |
| `works.feed.notice_short` | %s が足りず、今日は %s t だけ買いました。 | `game/scripts/planet.gd:437` | 表示文（`notice_lines`） | `%s`, `%s` ← `[str(notice.cargo_label), ("%.2f" % (float(notice.bought_kg) / 1000.0)).trim_suffix("0").trim_suffix(".")]` |
| `works.ovens.dispose_tar` | タールを処分する（%s 銀） | `game/scripts/works_panel.gd:2092` | ボタン（`add_details`） | `%s` ← `Bar.grouped(str(tar_silver))` |
| `works.ovens.dispose_liquor` | アンモニア水を処分する（%s 銀） | `game/scripts/works_panel.gd:2096` | ボタン（`add_details`） | `%s` ← `Bar.grouped(str(liquor_silver))` |
| `works.result.disposed_tar` | タールを処分しました（%s 銀）。 | `game/scripts/works_panel.gd:2092` | ボタン（`add_details`） | `%s` ← `Bar.grouped(str(tar_silver))` |
| `works.result.disposed_liquor` | アンモニア水を処分しました（%s 銀）。 | `game/scripts/works_panel.gd:2096` | ボタン（`add_details`） | `%s` ← `Bar.grouped(str(liquor_silver))` |
| `works.ovens.scrubber_button` | ガスの洗浄塔を付ける（建設費 %s 銀） | `game/scripts/works_panel.gd:2089` | ボタン（`add_details`） | `%s` ← `Bar.grouped(str(scrubber_silver))` |
| `works.ovens.scrubber_confirm` | ガスの洗浄塔を付けます。建設費 %s 銀。よろしいですか？ | `game/scripts/works_panel.gd:2819` | 確認ダイアログの本文（`confirm_scrubber`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.ovens.scrubber_ok` | 付ける | `game/scripts/works_panel.gd:2820` | ラベル・本文（`confirm_scrubber`） | なし |
| `works.result.scrubber` | ガスの洗浄塔を付けました（%s 銀）。 | `game/scripts/works_panel.gd:2825` | 表示文（`confirm_scrubber`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.ovens.scrubber_nh3` | ガスから回収したアンモニア %s kg/日 | `game/scripts/works_panel.gd:2036` | 表示文（`add_details`） | `%s` |
| `works.ovens.scrubber_note` | 洗浄塔の回収率は暫定の値です。 | `game/scripts/works_panel.gd:2129` | 表示文（`add_details`） | なし |
| `works.name.ammonium_sulfate_works` | 硫安工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.ammonium_sulfate.rate` | 1 日に処理するアンモニア水 %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.ammonium_sulfate.output` | 硫安 %s t/日 | `game/scripts/works_panel.gd:2044` | 表示文（`add_details`） | `%s` |
| `works.ammonium_sulfate.acid` | 硫酸 %s t/日 | `game/scripts/works_panel.gd:2045` | 表示文（`add_details`） | `%s` |
| `works.ammonium_sulfate.fuel_consumed` | 燃料 %s t/日（硫安 1 t あたり %s t） | `game/scripts/works_panel.gd:2046` | 表示文（`add_details`） | `%s`, `%s` |
| `works.ammonium_sulfate.volatilized_nh3` | 大気へ出るアンモニア %s kg/日 | `game/scripts/works_panel.gd:2047` | 表示文（`add_details`） | `%s` |
| `works.ammonium_sulfate.mother_liquor` | 飽和槽の母液 %s t | `game/scripts/works_panel.gd:2048` | 表示文（`add_details`） | `%s` |
| `works.ammonium_sulfate.effluent` | 川へ出す廃液 %s t/日 | `game/scripts/works_panel.gd:2049` | 表示文（`add_details`） | `%s` |
| `works.ammonium_sulfate.quicklime` | 生石灰 %s t/日（固定のアンモニアを追い出す分） | `game/scripts/works_panel.gd:2052` | 表示文（`add_details`） | `%s` |
| `works.reason.no_ammonia_liquor` | 倉庫にアンモニア水がないため、止まっています。 | `game/scripts/works_panel.gd:41` | 表示文（`crude_names`） | なし |
| `works.ammonium_sulfate.note_heat` | アンモニアを追い出す蒸気の燃料は、熱の収支から出しています。 | `game/scripts/works_panel.gd:2113` | 表示文（`add_details`） | なし |
| `works.item.ammonium_sulfate` | 肥料（硫安） | `game/scripts/location_study.gd:2057`<br>`game/scripts/metallurgy_panel.gd:75`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.hydrochloric_acid` | 塩酸 | `game/scripts/metallurgy_panel.gd:74`<br>`game/scripts/metallurgy_panel.gd:80`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.name.power_house` | 動力所 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.chlor_alkali_works` | 食塩電解工場 | `game/scripts/works_panel.gd:18`<br>`game/scripts/works_panel.gd:2299` | 表示文 | なし |
| `works.item.caustic_liquor` | 苛性ソーダの液 | `game/scripts/location_study.gd:2059`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.caustic_soda` | 苛性ソーダ | `game/scripts/location_study.gd:2059`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.bleaching_powder` | さらし粉 | `game/scripts/location_study.gd:2059`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.slaked_lime` | 消石灰 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.power.engine` | 種類 | `game/scripts/works_panel.gd:1186` | 表示文（`power_inputs`） | なし |
| `works.power.engine.single_exhaust` | 蒸気機関（単式・小） | `game/scripts/works_panel.gd:58` | 表示文（`crude_names`） | なし |
| `works.power.engine.corliss` | 蒸気機関（コーリス式） | `game/scripts/works_panel.gd:58` | 表示文（`crude_names`） | なし |
| `works.power.engine.compound` | 蒸気機関（複式・復水） | `game/scripts/works_panel.gd:58` | 表示文（`crude_names`） | なし |
| `works.power.engine.water_wheel` | 水車 | `game/scripts/works_panel.gd:58` | 表示文（`crude_names`） | なし |
| `works.power.rating` | 定格 %s kW | `game/scripts/location_study.gd:1615`<br>`game/scripts/location_study.gd:1662`<br>`game/scripts/location_study.gd:1684`<br>`game/scripts/location_study.gd:1711`<br>`game/scripts/works_panel.gd:1189`<br>`game/scripts/works_panel.gd:2209` | 表示文（`caustic_design_text`） | `%s` |
| `works.power.dc_line` | 直流 %s kW（定格 %s kW） | `game/scripts/works_panel.gd:2226` | 表示文（`power_lines`） | `%s`, `%s` |
| `works.power.fuel_line` | 燃料 %s t/日（直流 1 kWh あたり %s kg） | `game/scripts/works_panel.gd:2231` | 表示文（`power_lines`） | `%s`, `%s` |
| `works.power.water_line` | 水 %s t/日 | `game/scripts/works_panel.gd:2232` | 表示文（`power_lines`） | `%s` |
| `works.power.exhaust_line` | 排気の熱 %s GJ/日（蒸発に使えます） | `game/scripts/works_panel.gd:2234` | 表示文（`power_lines`） | `%s` |
| `works.power.head_line` | 落差 %s m、流量 %s m³/s | `game/scripts/location_study.gd:1622`<br>`game/scripts/location_study.gd:1665`<br>`game/scripts/location_study.gd:1687`<br>`game/scripts/location_study.gd:1718`<br>`game/scripts/works_panel.gd:2228` | 表示文（`caustic_design_text`） | `%s`, `%s` |
| `works.power.reason.water` | 川の水が足りないため、出力が落ちています。 | `game/scripts/works_panel.gd:1804`<br>`game/scripts/works_panel.gd:1893` | 表示文（`reason_lines`） | なし |
| `works.power.error.not_river` | この地点は川ではないため、水車は建てられません。 | `game/scripts/works_panel.gd:1323` | エラー表示（`error_text`） | なし |
| `works.power.note` | 直流は同じ地点の工場にだけ送れます。 | `game/scripts/works_panel.gd:1196`<br>`game/scripts/works_panel.gd:2134` | ラベル・本文（`power_inputs`） | なし |
| `works.elec.cells` | 槽の数 %d | `game/scripts/location_study.gd:1616`<br>`game/scripts/location_study.gd:1712`<br>`game/scripts/works_panel.gd:1219`<br>`game/scripts/works_panel.gd:2244` | 表示文（`caustic_design_text`） | `%d` |
| `works.elec.anode` | 陽極 | `game/scripts/location_study.gd:1616`<br>`game/scripts/location_study.gd:1712`<br>`game/scripts/works_panel.gd:1222`<br>`game/scripts/works_panel.gd:2244` | 表示文（`caustic_design_text`） | なし |
| `works.elec.anode.magnetite` | 磁鉄鉱 | `game/scripts/works_panel.gd:60`<br>`game/scripts/works_panel.gd:2244` | 表示文（`crude_names`） | なし |
| `works.elec.anode.carbon` | 炭素 | `game/scripts/works_panel.gd:60` | 表示文（`crude_names`） | なし |
| `works.elec.draw` | 抜き出す苛性の濃さ %s mol/L | `game/scripts/location_study.gd:1617`<br>`game/scripts/location_study.gd:1713`<br>`game/scripts/works_panel.gd:1223`<br>`game/scripts/works_panel.gd:2247` | 表示文（`caustic_design_text`） | `%s` |
| `works.elec.finish` | 仕上げ | `game/scripts/location_study.gd:1618`<br>`game/scripts/location_study.gd:1714`<br>`game/scripts/works_panel.gd:1225`<br>`game/scripts/works_panel.gd:2249` | 表示文（`caustic_design_text`） | なし |
| `works.elec.finish.liquor` | 陰極液のまま | `game/scripts/works_panel.gd:62` | 表示文（`crude_names`） | なし |
| `works.elec.finish.open_pan` | 開放鍋で 50 % まで | `game/scripts/works_panel.gd:62` | 表示文（`crude_names`） | なし |
| `works.elec.naoh_line` | 苛性ソーダ %s t/日（純分） | `game/scripts/works_panel.gd:2281` | 表示文（`cell_lines`） | `%s` |
| `works.elec.bleach_line` | さらし粉 %s t/日 | `game/scripts/works_panel.gd:2282` | 表示文（`cell_lines`） | `%s` |
| `works.elec.salt_line` | 食塩 %s t/日 | `game/scripts/works_panel.gd:2283` | 表示文（`cell_lines`） | `%s` |
| `works.elec.dc_line` | 直流 %s kWh/日（苛性 1 t あたり %s MWh） | `game/scripts/location_study.gd:1620`<br>`game/scripts/works_panel.gd:2284` | 表示文（`caustic_design_text`） | `%s`, `%s` |
| `works.elec.efficiency_line` | 電流効率 %s %% | `game/scripts/works_panel.gd:2285` | 表示文（`cell_lines`） | `%s`, `%%` |
| `works.elec.hours_line` | 今日の通電 %s 時間 | `game/scripts/works_panel.gd:2286` | 表示文（`cell_lines`） | `%s` |
| `works.elec.anode_line` | 陽極の残り %s %% | `game/scripts/works_panel.gd:2287` | 表示文（`cell_lines`） | `%s`, `%%` |
| `works.elec.reason.power` | 動力所の直流が足りないため、通電の時間が減っています。 | `game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:65` | 表示文（`crude_names`） | なし |
| `works.elec.reason.chamber_full` | さらし粉の室がいっぱいのため、通電を止めています。 | `game/scripts/works_panel.gd:65` | 表示文（`crude_names`） | なし |
| `works.elec.reason.no_quicklime` | 倉庫に生石灰がないため、通電を止めています。 | `game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:65` | 表示文（`crude_names`） | なし |
| `works.elec.reason.no_salt` | 倉庫に食塩がないため、止まっています。 | `game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:65` | 表示文（`crude_names`） | なし |
| `works.elec.reason.anode_spent` | 陽極が尽きたため、止まっています。 | `game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:65` | 表示文（`crude_names`） | なし |
| `works.elec.reason.no_chamber` | さらし粉の室がないため、通電を止めています。 | `game/scripts/works_panel.gd:64` | 表示文（`crude_names`） | なし |
| `works.elec.replace_button` | 陽極を取り替える（%s 銀） | `game/scripts/works_panel.gd:2268` | ボタン（`add_cell_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.elec.replaced` | 陽極を取り替えました（%s 銀）。 | `game/scripts/works_panel.gd:2268` | ボタン（`add_cell_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.chamber.attach_button` | さらし粉の室を付ける（建設費 %s 銀） | `game/scripts/works_panel.gd:2260`<br>`game/scripts/works_panel.gd:2262` | ボタン（`add_cell_settings`） | `%s` ← `Bar.grouped(str(per_m2` |
| `works.chamber.confirm` | さらし粉の室を付けます。建設費 %s 銀。よろしいですか？ | `game/scripts/works_panel.gd:2302` | 確認ダイアログの本文（`confirm_chamber`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.chamber.ok` | 付ける | `game/scripts/works_panel.gd:2303` | ラベル・本文（`confirm_chamber`） | なし |
| `works.chamber.attached` | さらし粉の室を付けました（%s 銀）。 | `game/scripts/works_panel.gd:2308` | 表示文（`confirm_chamber`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.chamber.floor` | 室の床 %s m² | `game/scripts/location_study.gd:1619`<br>`game/scripts/location_study.gd:1715`<br>`game/scripts/works_panel.gd:2256`<br>`game/scripts/works_panel.gd:2264` | 表示文（`caustic_design_text`） | `%s` |
| `works.chamber.chlorine_line` | 室に吸わせた塩素 %s t/日 | `game/scripts/works_panel.gd:2289` | 表示文（`cell_lines`） | `%s` |
| `works.chamber.quicklime_line` | 生石灰 %s t/日 | `game/scripts/works_panel.gd:2290` | 表示文（`cell_lines`） | `%s` |
| `works.elec.note_hydrogen` | 水素は大気へ出しています。 | `game/scripts/works_panel.gd:2135` | 表示文（`add_details`） | なし |
| `works.elec.note_voltage` | 槽の電圧は史料より低く出ます。 | `game/scripts/works_panel.gd:2135` | 表示文（`add_details`） | なし |
| `works.soap.caustic_line` | 苛性ソーダ（倉庫から） %s t/仕込み | `game/scripts/works_panel.gd:2024` | 表示文（`add_details`） | `%s` |
| `works.soap.note_caustic` | 倉庫に苛性ソーダがあれば、ソーダ灰を苛性化する代わりに使います。 | `game/scripts/works_panel.gd:2133` | 表示文（`add_details`） | なし |
| `works.soap.confirm_remove_loss` | 釜の中身と回収中の食塩は失われます。 | `game/scripts/works_panel.gd:2951` | 表示文（`confirm_remove`） | なし |
| `works.power.error.no_head` | この川の区画には落差がないため、水車は建てられません。 | `game/scripts/works_panel.gd:1325` | エラー表示（`error_text`） | なし |
| `works.error.power_range` | 定格は %s〜%s kW にしてください。 | `game/scripts/works_panel.gd:1326` | エラー表示（`error_text`） | `%s`, `%s` ← `[str(int(error.get("min", 0))), Bar.grouped(str(int(error.get("max", 0))))]` |
| `works.error.cells_range` | 槽の数は %d〜%d にしてください。 | `game/scripts/works_panel.gd:1327` | エラー表示（`error_text`） | `%d`, `%d` ← `[int(error.get("min", 0)), int(error.get("max", 0))]` |
| `works.error.draw_range` | 抜き出す苛性の濃さは 1〜2 mol/L にしてください。 | `game/scripts/works_panel.gd:1328` | エラー表示（`error_text`） | なし |
| `works.error.floor_range` | 室の床は %s〜%s m² にしてください。 | `game/scripts/works_panel.gd:1330` | エラー表示（`error_text`） | `%s`, `%s` ← `[str(int(error.get("min", 0))), Bar.grouped(str(int(error.get("max", 0))))]` |
| `works.elec.sell_pure_note` | 量と値段は NaOH の純分で数えています。 | `game/scripts/regional_inventory.gd:1112` | 表示文（`elec_sale_dialog`） | なし |
| `works.elec.sell_bleach_grade` | 有効塩素 %s %%（基準 36 %%、品位の係数 %s） | `game/scripts/regional_inventory.gd:1114` | 表示文（`elec_sale_dialog`） | `%s`, `%%`, `%%`, `%s` ← `["%.1f" % float(quote.get("available_chlorine_percent", 0.0)), "%.2f" % float(quote.get("quality_coefficient", 1.0))]` |
| `works.item.crude_glycerin` | 粗グリセリン | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.market_item.glycerin` | グリセリン | `game/scripts/regional_inventory.gd:1780` | 表示文（`component_name`） | なし |
| `works.glycerin.attach_button` | グリセリンの回収を付ける（建設費 %s 銀） | `game/scripts/works_panel.gd:2852` | ボタン（`add_soap_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.glycerin.confirm` | グリセリンの回収を付けます。建設費 %s 銀。よろしいですか？ | `game/scripts/works_panel.gd:2864` | 確認ダイアログの本文（`confirm_glycerin_recovery`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.glycerin.ok` | 付ける | `game/scripts/works_panel.gd:2865` | ラベル・本文（`confirm_glycerin_recovery`） | なし |
| `works.glycerin.attached` | グリセリンの回収を付けました（%s 銀）。 | `game/scripts/works_panel.gd:2870` | 表示文（`confirm_glycerin_recovery`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.glycerin.crude_line` | 粗グリセリン %s kg/仕込み（純分 %s %%） | `game/scripts/works_panel.gd:2892` | 表示文（`glycerin_lines`） | `%s`, `%s`, `%%` |
| `works.glycerin.acid_line` | 中和に使う酸 %s kg/仕込み | `game/scripts/works_panel.gd:2893` | 表示文（`glycerin_lines`） | `%s` |
| `works.glycerin.salt_line` | 戻した食塩 %s kg/仕込み | `game/scripts/works_panel.gd:2894` | 表示文（`glycerin_lines`） | `%s` |
| `works.glycerin.fuel_line` | 回収の燃料 %s t/仕込み | `game/scripts/works_panel.gd:2895` | 表示文（`glycerin_lines`） | `%s` |
| `works.glycerin.reason.no_acid` | 倉庫に中和の酸がないため、グリセリンを回収していません。 | `game/scripts/works_panel.gd:2885` | 表示文（`glycerin_lines`） | なし |
| `works.glycerin.note_recovered` | 廃液のグリセリンは回収しています。 | `game/scripts/works_panel.gd:2133` | 表示文（`add_details`） | なし |
| `works.glycerin.sell_composition` | 成分：まだ分析していません（値段は買い手が自分で量った成分で決まります） | `game/scripts/regional_inventory.gd:1058` | ラベル・本文（`glycerin_sale_dialog`） | なし |
| `works.glycerin.sell_pure_note` | 量と値段はグリセリンの純分で数えています。 | `game/scripts/regional_inventory.gd:431`<br>`game/scripts/regional_inventory.gd:1028` | 表示文（`sale_notice`） | なし |
| `works.name.ammonia_works` | アンモニア合成工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.item.liquid_ammonia` | 液体アンモニア | `game/scripts/location_study.gd:2061`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.ammonia.rate` | 1 日につくるアンモニア %s kg | `game/scripts/location_study.gd:1666`<br>`game/scripts/location_study.gd:1688`<br>`game/scripts/location_study.gd:1719`<br>`game/scripts/works_panel.gd:605`<br>`game/scripts/works_panel.gd:2342` | 表示文（`coal_ammonia_design_text`） | `%s` |
| `works.ammonia.pressure` | 圧力 %s atm | `game/scripts/location_study.gd:1669`<br>`game/scripts/location_study.gd:1695`<br>`game/scripts/location_study.gd:1720`<br>`game/scripts/works_panel.gd:627` | 表示文（`coal_ammonia_design_text`） | `%s` |
| `works.ammonia.temperature` | 温度 %d ℃ | `game/scripts/location_study.gd:1669`<br>`game/scripts/location_study.gd:1695`<br>`game/scripts/location_study.gd:1720`<br>`game/scripts/works_panel.gd:630` | 表示文（`coal_ammonia_design_text`） | `%d` |
| `works.ammonia.drive` | 圧縮の動力 | `game/scripts/location_study.gd:1670`<br>`game/scripts/location_study.gd:1696`<br>`game/scripts/location_study.gd:1721`<br>`game/scripts/works_panel.gd:633` | 表示文（`coal_ammonia_design_text`） | なし |
| `works.ammonia.drive.steam` | 蒸気で回す | `game/scripts/works_panel.gd:75` | 表示文（`crude_names`） | なし |
| `works.ammonia.drive.electric` | 電動機で回す | `game/scripts/works_panel.gd:75` | 表示文（`crude_names`） | なし |
| `works.ammonia.output_line` | 液体アンモニア %s kg/日 | `game/scripts/works_panel.gd:2375` | 表示文（`ammonia_lines`） | `%s` |
| `works.ammonia.hydrogen_line` | 水素 %s kg/日（燃やして窒素にした分 %s kg/日） | `game/scripts/works_panel.gd:2390` | 表示文（`ammonia_lines`） | `%s`, `%s` |
| `works.ammonia.power_line` | 圧縮の電力 %s kWh/日 | `game/scripts/works_panel.gd:2398` | 表示文（`ammonia_lines`） | `%s` |
| `works.ammonia.steam_line` | 圧縮の蒸気 %s t/日 | `game/scripts/works_panel.gd:2400` | 表示文（`ammonia_lines`） | `%s` |
| `works.ammonia.outlet_line` | 出口のアンモニア %s %% | `game/scripts/works_panel.gd:2401` | 表示文（`ammonia_lines`） | `%s`, `%%` |
| `works.ammonia.catalyst_line` | 触媒の入れ替えまで %d 日 | `game/scripts/works_panel.gd:2402` | 表示文（`ammonia_lines`） | `%d` |
| `works.ammonia.reason.hydrogen` | 水素が足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.no_electrolysis` | 同じ場所に食塩電解工場がないため、止まっています。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.power` | 動力所の直流が足りないため、圧縮の時間が減っています。 | `game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.no_hydrogen` | 水素がないため、止まっています。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.no_power` | 動力所の直流がないため、止まっています。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.catalyst` | 触媒を入れ替えてください。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.ammonia.replace_button` | 触媒を入れ替える（%s 銀） | `game/scripts/works_panel.gd:2363` | ボタン（`add_ammonia_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.ammonia.replaced` | 触媒を入れ替えました（%s 銀）。 | `game/scripts/works_panel.gd:2363` | ボタン（`add_ammonia_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.ammonia.note_nitrogen` | 窒素は水素の一部を空気で燃やしてつくっています。 | `game/scripts/works_panel.gd:2115` | 表示文（`add_details`） | なし |
| `works.ammonia.note_vessel` | 高圧の容器の寿命と点検の費用は暫定の値です。 | `game/scripts/works_panel.gd:2115`<br>`game/scripts/works_panel.gd:2117`<br>`game/scripts/works_panel.gd:2119` | 表示文（`add_details`） | なし |
| `works.ammonia.source` | 水素の出どころ | `game/scripts/location_study.gd:1659`<br>`game/scripts/location_study.gd:1680`<br>`game/scripts/works_panel.gd:603`<br>`game/scripts/works_panel.gd:2346` | 表示文（`coal_ammonia_design_text`） | なし |
| `works.ammonia.source.electrolysis` | 食塩電解 | `game/scripts/works_panel.gd:71` | 表示文（`crude_names`） | なし |
| `works.ammonia.source.coal` | 石炭の合成ガス | `game/scripts/location_study.gd:1659`<br>`game/scripts/works_panel.gd:71` | 表示文（`coal_ammonia_design_text`） | なし |
| `works.ammonia.coke_line` | コークス %s t/日 | `game/scripts/location_study.gd:1667`<br>`game/scripts/works_panel.gd:2379` | 表示文（`coal_ammonia_design_text`） | `%s` |
| `works.ammonia.steam_coal_line` | 蒸気をつくる石炭 %s t/日 | `game/scripts/location_study.gd:1668`<br>`game/scripts/location_study.gd:1694`<br>`game/scripts/works_panel.gd:2380` | 表示文（`coal_ammonia_design_text`） | `%s` |
| `works.ammonia.wash_water_line` | 洗いの水 %s t/日 | `game/scripts/works_panel.gd:2381` | 表示文（`ammonia_lines`） | `%s` |
| `works.ammonia.copper_line` | 銅の液の補給 %s kg/日 | `game/scripts/works_panel.gd:2382` | 表示文（`ammonia_lines`） | `%s` |
| `works.reason.no_coke` | 倉庫にコークスがないため、止まっています。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.coke_short` | コークスが足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.causticize_short` | ソーダ灰か生石灰が足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:155`<br>`game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.ammonium_sulfate.feed` | 原料 | `game/scripts/works_panel.gd:584` | 表示文（`ammonium_sulfate_inputs`） | なし |
| `works.ammonium_sulfate.rate_liquid` | 1 日に使う液体アンモニア %s kg | `game/scripts/works_panel.gd:270`<br>`game/scripts/works_panel.gd:1916` | 表示文（`_init`） | `%s` |
| `works.reason.no_liquid_ammonia` | 倉庫に液体アンモニアがないため、止まっています。 | `game/scripts/regional_inventory.gd:1687`<br>`game/scripts/works_panel.gd:41`<br>`game/scripts/works_panel.gd:86`<br>`game/scripts/works_panel.gd:103` | 表示文（`reason_text`） | なし |
| `works.name.nitric_works` | 硝酸工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.nitric.method` | 製法 | `game/scripts/location_study.gd:1731`<br>`game/scripts/works_panel.gd:652`<br>`game/scripts/works_panel.gd:2412` | 表示文（`nitric_design_text`） | なし |
| `works.nitric.method.retort` | 硝石のレトルト | `game/scripts/works_panel.gd:85` | 表示文（`crude_names`） | なし |
| `works.nitric.method.oxidation` | アンモニアの酸化 | `game/scripts/works_panel.gd:85` | 表示文（`crude_names`） | なし |
| `works.nitric.rate` | 1 日につくる硝酸 %s kg（純分） | `game/scripts/location_study.gd:1732`<br>`game/scripts/works_panel.gd:653`<br>`game/scripts/works_panel.gd:2415` | 表示文（`nitric_design_text`） | `%s` |
| `works.nitric.towers` | 吸収の塔の数 %d | `game/scripts/location_study.gd:1733`<br>`game/scripts/works_panel.gd:663` | 表示文（`nitric_design_text`） | `%d` |
| `works.nitric.water` | 塔の水の温度 %d ℃ | `game/scripts/location_study.gd:1733`<br>`game/scripts/works_panel.gd:666` | 表示文（`nitric_design_text`） | `%d` |
| `works.nitric.soda_check` | 残りのガスをソーダの塔に通す | `game/scripts/works_panel.gd:671` | ラベル・本文（`nitric_condition_inputs`） | なし |
| `works.nitric.output_line` | 硝酸 %s kg/日（濃さ %s %%） | `game/scripts/works_panel.gd:2440` | 表示文（`nitric_lines`） | `%s`, `%s`, `%%` |
| `works.nitric.nitre_line` | 硝石 %s kg/日 | `game/scripts/works_panel.gd:2442` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.acid_line` | 鉛室の酸 %s kg/日 | `game/scripts/works_panel.gd:2443` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.cake_line` | 硝石かす %s kg/日 | `game/scripts/works_panel.gd:2444` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.ammonia_line` | 液体アンモニア %s kg/日 | `game/scripts/works_panel.gd:2446` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.oxides_line` | 大気へ出る窒素の酸化物 %s kg/日 | `game/scripts/works_panel.gd:2447` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.fuel_line` | 燃料 %s t/日 | `game/scripts/works_panel.gd:2449` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.concentration_line` | 硫酸を 92 %% に濃縮（燃料 %s t/日） | `game/scripts/works_panel.gd:2450` | 表示文（`nitric_lines`） | `%%`, `%s` |
| `works.nitric.chiller_line` | 冷たい水をつくる燃料 %s t/日 | `game/scripts/works_panel.gd:2452` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.soda_line` | ソーダ灰 %s kg/日（ソーダの塔） | `game/scripts/works_panel.gd:2454` | 表示文（`nitric_lines`） | `%s` |
| `works.nitric.gauze_line` | 網の入れ替えまで %d 日 | `game/scripts/works_panel.gd:2456` | 表示文（`nitric_lines`） | `%d` |
| `works.nitric.soda_short` | ソーダ灰が足りないため、残りのガスの一部を大気へ出しています。 | `game/scripts/works_panel.gd:1858` | 表示文（`reason_lines`） | なし |
| `works.nitric.reason.gauze` | 網を入れ替えてください。 | `game/scripts/works_panel.gd:86` | 表示文（`crude_names`） | なし |
| `works.nitric.replace_button` | 網を入れ替える（%s 銀） | `game/scripts/works_panel.gd:2427` | ボタン（`add_nitric_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.nitric.replaced` | 網を入れ替えました（%s 銀）。 | `game/scripts/works_panel.gd:2427` | ボタン（`add_nitric_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.nitric.note_toxic` | 硝酸の煙と窒素の酸化物は有毒です。 | `game/scripts/works_panel.gd:2127` | 表示文（`add_details`） | なし |
| `works.nitric.note_leak` | 工場の漏れの割合は暫定の値です。 | `game/scripts/works_panel.gd:2128` | 表示文（`add_details`） | なし |
| `works.reason.no_nitre` | 倉庫に硝石がないため、止まっています。 | `game/scripts/works_panel.gd:86` | 表示文（`crude_names`） | なし |
| `works.item.nitre` | 硝石 | `game/scripts/location_study.gd:2063`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.nitric_acid` | 硝酸 | `crates/chemifacta-godot/src/economy_session.rs:2583`<br>`game/scripts/location_study.gd:2063`<br>`game/scripts/works_panel.gd:25` | 表示文（`econ_error`） | なし |
| `works.item.nitre_cake` | 硝石かす | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.nitrite_liquor` | 亜硝酸と硝酸の塩の液 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.feed.nitre_row` | 硝石（都市の商人から買う） | `game/scripts/regional_inventory.gd:563` | ラベル・本文（`nitre_purchase_rows`） | なし |
| `works.reason.water_short` | 川の水が足りないため、止まっています。 | `game/scripts/works_panel.gd:64`<br>`game/scripts/works_panel.gd:78`<br>`game/scripts/works_panel.gd:86`<br>`game/scripts/works_panel.gd:103`<br>`game/scripts/works_panel.gd:123`<br>`game/scripts/works_panel.gd:130`<br>`game/scripts/works_panel.gd:135`<br>`game/scripts/works_panel.gd:138`<br>`game/scripts/works_panel.gd:139` | 表示文（`crude_names`） | なし |
| `works.nitric.reduced` | 原料か燃料が足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:83`<br>`game/scripts/works_panel.gd:83`<br>`game/scripts/works_panel.gd:83`<br>`game/scripts/works_panel.gd:83`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:136`<br>`game/scripts/works_panel.gd:136`<br>`game/scripts/works_panel.gd:136`<br>`game/scripts/works_panel.gd:140`<br>`game/scripts/works_panel.gd:140`<br>`game/scripts/works_panel.gd:140`<br>`game/scripts/works_panel.gd:141`<br>`game/scripts/works_panel.gd:141` | 表示文（`crude_names`） | なし |
| `works.reduced.water` | 川の水が足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:65`<br>`game/scripts/works_panel.gd:83`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:136`<br>`game/scripts/works_panel.gd:140`<br>`game/scripts/works_panel.gd:141`<br>`game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.reduced.funds` | 資金が足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:65`<br>`game/scripts/works_panel.gd:83`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:124`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:136`<br>`game/scripts/works_panel.gd:140`<br>`game/scripts/works_panel.gd:141`<br>`game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.nitric.pure_note` | 量と値段は硝酸の純分で数えています。 | `game/scripts/regional_inventory.gd:545`<br>`game/scripts/regional_inventory.gd:691` | ラベル・本文（`nitric_market_rows`） | なし |
| `works.name.refinery` | 製油所 | `game/scripts/incident_panel.gd:115`<br>`game/scripts/works_panel.gd:18` | 表示文（`_facility_label`） | なし |
| `works.name.shale_retort_works` | 頁岩の乾留工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.petroleum.description_refinery` | 原油を蒸留して洗い、灯油と蝋をつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.petroleum.description_retort` | 油母頁岩や燭炭を乾留して、粗油とアンモニア水をとります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.refinery.source` | 原油の出どころ | `game/scripts/works_panel.gd:690` | 表示文（`refinery_inputs`） | なし |
| `works.refinery.method` | 蒸留のしかた | `game/scripts/works_panel.gd:697` | 表示文（`refinery_inputs`） | なし |
| `works.refinery.method_straight` | ふつうに蒸留する（直留） | `game/scripts/works_panel.gd:151` | 表示文（`crude_names`） | なし |
| `works.refinery.method_cracking` | ゆっくり蒸留する（分解） | `game/scripts/works_panel.gd:151` | 表示文（`crude_names`） | なし |
| `works.refinery.method_next_day` | 次の日から変わります。 | `game/scripts/works_panel.gd:701`<br>`game/scripts/works_panel.gd:966`<br>`game/scripts/works_panel.gd:1053`<br>`game/scripts/works_panel.gd:1112` | ラベル・本文（`refinery_inputs`） | なし |
| `works.name.rubber_works` | ゴム工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.rubber.description` | 輸入の生ゴムを洗って硫黄と練り、加硫してゴム製品とエボナイトをつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.rubber.rate` | 1 日に使う生ゴム %s kg（洗う前） | `game/scripts/location_study.gd:1780`<br>`game/scripts/works_panel.gd:1105`<br>`game/scripts/works_panel.gd:2780` | 表示文（`rubber_design_text`） | `%s` |
| `works.rubber.cure` | 加硫の条件 | `game/scripts/works_panel.gd:1108` | 表示文（`rubber_inputs`） | なし |
| `works.rubber.cure_item` | 硫黄 %s 部・%d ℃・%d 分 | `game/scripts/works_panel.gd:1137` | 選択肢（`fill_cures`） | `%s`, `%d`, `%d` ← `[str(int(cure.sulphur_parts)), int(cure.temperature_c), int(cure.minutes)]` |
| `works.rubber.note_cures` | 加硫の条件は、史料に測定のある組み合わせだけ選べます。 | `game/scripts/works_panel.gd:1111` | 表示文（`rubber_inputs`） | なし |
| `works.rubber.off_standard_cure` | この加硫の条件では加硫係数が 2〜4 の外になるため、規格外のゴムになります。 | `game/scripts/works_panel.gd:1113`<br>`game/scripts/works_panel.gd:1872` | 表示文（`rubber_inputs`） | なし |
| `works.rubber.crude_line` | 生ゴム %s kg/日（洗う前） | `game/scripts/works_panel.gd:2798` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.sulphur_line` | 硫黄 %s kg/日 | `game/scripts/works_panel.gd:2799` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.coal_line` | 石炭 %s t/日 | `game/scripts/works_panel.gd:2800` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.water_line` | 洗いの水 %s t/日 | `game/scripts/works_panel.gd:2801` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.loss_line` | 洗いで出た水と土砂 %s kg/日（川へ） | `game/scripts/works_panel.gd:2802` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.goods_line` | ゴム製品 %s kg/日 | `game/scripts/works_panel.gd:2804` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.ebonite_line` | エボナイト %s kg/日 | `game/scripts/works_panel.gd:2804` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.off_standard_line` | 規格外のゴム %s kg/日（捨て場へ） | `game/scripts/works_panel.gd:2804` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.vulcanisation_line` | 結合硫黄 %s %%・加硫係数 %s | `game/scripts/works_panel.gd:2807` | 表示文（`rubber_lines`） | `%s`, `%%`, `%s` |
| `works.rubber.materials_line` | 布と配合剤 %s 銀/日 | `game/scripts/works_panel.gd:2808` | 表示文（`rubber_lines`） | `%s` |
| `works.rubber.reason.no_crude_rubber` | 倉庫に生ゴムがないため、止まっています。 | `game/scripts/works_panel.gd:135` | 表示文（`crude_names`） | なし |
| `works.rubber.reason.no_sulfur_road` | 硫黄を運ぶ道がないため、止まっています。 | `game/scripts/works_panel.gd:135` | 表示文（`crude_names`） | なし |
| `works.rubber.note_fuel` | 燃料と処理量は、加硫の条件によらない値です（簡略化）。 | `game/scripts/works_panel.gd:137` | 表示文（`crude_names`） | なし |
| `works.rubber.note_materials` | 布と配合剤は、費用だけを数えています。 | `game/scripts/works_panel.gd:137` | 表示文（`crude_names`） | なし |
| `works.rubber.note_provisional` | 洗いの減りと、工場の人数・建設費は暫定の値です。 | `game/scripts/works_panel.gd:137` | 表示文（`crude_names`） | なし |
| `works.item.crude_rubber` | 生ゴム（洗う前） | `game/scripts/location_study.gd:2069`<br>`game/scripts/saved_text.gd:592`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.skim_milk` | 脱脂乳 | `game/scripts/location_study.gd:2071`<br>`game/scripts/saved_text.gd:595`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.rubber_goods` | ゴム製品 | `game/scripts/location_study.gd:2069`<br>`game/scripts/regional_inventory.gd:10`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.ebonite` | エボナイト | `game/scripts/regional_inventory.gd:11`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.off_standard_rubber` | 規格外のゴム | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.feed.crude_rubber_row` | 生ゴム（洗う前）（港への到着 %s t/年まで） | `game/scripts/regional_inventory.gd:854` | 表示文（`rubber_import_rows`） | `%s` |
| `works.refinery.source_tank` | 油井のタンク（%s） | `game/scripts/planet.gd:531`<br>`game/scripts/works_panel.gd:825`<br>`game/scripts/works_panel.gd:842` | 表示文（`open_send_dialog`） | `%s` ← `WorksPanel.place_text(float(source.tank_x_m)` |
| `works.refinery.source_retort_oil` | 倉庫の乾留の粗油 | `game/scripts/works_panel.gd:826` | 選択肢（`fill_sources`） | なし |
| `works.refinery.rate` | 1 日に処理する原油 %s t | `game/scripts/location_study.gd:1850`<br>`game/scripts/works_panel.gd:694`<br>`game/scripts/works_panel.gd:2465` | 表示文（`petroleum_design_text`） | `%s` |
| `works.refinery.blend` | 灯油に混ぜるナフサの割合 %d %% | `game/scripts/works_panel.gd:715` | 表示文（`refinery_inputs`） | `%d`, `%%` |
| `works.refinery.burn_naphtha` | ナフサを燃料にする | `game/scripts/works_panel.gd:726` | 表示文（`refinery_inputs`） | なし |
| `works.refinery.press_wax` | 重油から蝋を搾る | `game/scripts/works_panel.gd:726` | 表示文（`refinery_inputs`） | なし |
| `works.refinery.sludge` | 酸の泥 | `game/scripts/works_panel.gd:735` | 表示文（`refinery_inputs`） | なし |
| `works.refinery.sludge_discard` | 捨てる | `game/scripts/works_panel.gd:148` | 表示文（`crude_names`） | なし |
| `works.refinery.sludge_recover` | 酸を取り戻す | `game/scripts/works_panel.gd:148` | 表示文（`crude_names`） | なし |
| `works.refinery.crude_line` | 原油 %s t/日 | `game/scripts/works_panel.gd:2618` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.lamp_line` | 灯油 %s kg/日（燃焼点 %s ℃） | `game/scripts/works_panel.gd:2622` | 表示文（`refinery_lines`） | `%s`, `%s` |
| `works.refinery.lamp_unmeasured_line` | 灯油 %s kg/日（燃焼点の測定なし。ナフサの割合で判定） | `game/scripts/works_panel.gd:2624` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.off_spec_line` | 基準外の灯油 %s kg/日（燃料に回す） | `game/scripts/works_panel.gd:2620` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.wax_line` | パラフィン蝋 %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.naphtha_line` | ナフサ %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.heavy_line` | 重油と残油 %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.coke_line` | 釜のコークス %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.acid_line` | 鉛室の酸 %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.acid_strength` | 倉庫の硫酸の濃さ %s %%（74 %% 以上が要ります） | `game/scripts/works_panel.gd:2613` | 表示文（`refinery_lines`） | `%s`, `%%`, `%%` |
| `works.refinery.soda_line` | 苛性ソーダ %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.soda_ash_line` | ソーダ灰 %s kg/日（苛性化） | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.quicklime_line` | 生石灰 %s kg/日（苛性化） | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.cracked_gas_line` | 分解のガス %s kg/日（釜の燃料に） | `game/scripts/works_panel.gd:2632` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.cracked_flared_line` | 余った分解のガス %s kg/日（燃やして煙突へ） | `game/scripts/works_panel.gd:2632` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.sludge_line` | 酸の泥 %s kg/日 | `game/scripts/works_panel.gd:2625` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.recovered_line` | 取り戻した酸 %s kg/日（%s %%） | `game/scripts/works_panel.gd:2629` | 表示文（`refinery_lines`） | `%s`, `%s`, `%%` |
| `works.refinery.spent_soda_line` | 使ったソーダ液 %s kg/日（川へ） | `game/scripts/works_panel.gd:2631` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.own_fuel_line` | 燃料にした自家の油 %s t/日 | `game/scripts/works_panel.gd:2635` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.coal_line` | 石炭 %s t/日 | `game/scripts/works_panel.gd:2636` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.chiller_line` | 冷やす燃料 %s t/日 | `game/scripts/works_panel.gd:2638` | 表示文（`refinery_lines`） | `%s` |
| `works.refinery.reason.no_crude` | 倉庫に原油がないため、止まっています。 | `game/scripts/works_panel.gd:138` | 表示文（`crude_names`） | なし |
| `works.refinery.reason.no_wash_acid` | 使える硫酸（74 % 以上）がないため、止まっています。脱硝塔のある鉛室の酸が要ります。 | `game/scripts/works_panel.gd:138` | 表示文（`crude_names`） | なし |
| `works.refinery.reason.off_spec` | 灯油の燃焼点が基準（43.3 ℃）に届かないため、灯りの油として売れません。ナフサの割合を減らしてください。 | `game/scripts/works_panel.gd:1865` | 表示文（`reason_lines`） | なし |
| `works.refinery.reason.no_cracking_record` | この原油は、ゆっくり蒸留したときの記録がないため、ふつうに蒸留しています。 | `game/scripts/works_panel.gd:1863` | 表示文（`reason_lines`） | なし |
| `works.refinery.reduced_causticize` | ソーダ灰か生石灰が足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:131`<br>`game/scripts/works_panel.gd:140`<br>`game/scripts/works_panel.gd:140` | 表示文（`crude_names`） | なし |
| `works.retort.rock` | 岩 | `game/scripts/works_panel.gd:856` | 表示文（`retort_inputs`） | なし |
| `works.retort.rate` | 1 日に乾留する岩 %s t | `game/scripts/location_study.gd:1850`<br>`game/scripts/works_panel.gd:859`<br>`game/scripts/works_panel.gd:2649` | 表示文（`petroleum_design_text`） | `%s` |
| `works.retort.rock_line` | 岩 %s t/日 | `game/scripts/works_panel.gd:2665` | 表示文（`retort_lines`） | `%s` |
| `works.retort.oil_line` | 乾留の粗油 %s kg/日 | `game/scripts/works_panel.gd:2666` | 表示文（`retort_lines`） | `%s` |
| `works.retort.liquor_line` | アンモニア水 %s kg/日 | `game/scripts/works_panel.gd:2667` | 表示文（`retort_lines`） | `%s` |
| `works.retort.spent_line` | 乾留の残り %s t/日（捨て場へ） | `game/scripts/works_panel.gd:2668` | 表示文（`retort_lines`） | `%s` |
| `works.retort.gas_line` | 燃料にした乾留のガス %s kg/日 | `game/scripts/works_panel.gd:2669` | 表示文（`retort_lines`） | `%s` |
| `works.retort.flared_line` | 余ったガス %s kg/日（燃やして煙突へ） | `game/scripts/works_panel.gd:2672` | 表示文（`retort_lines`） | `%s` |
| `works.retort.coal_line` | 石炭 %s t/日 | `game/scripts/works_panel.gd:2673` | 表示文（`retort_lines`） | `%s` |
| `works.retort.water_line` | 水 %s t/日 | `game/scripts/works_panel.gd:2674` | 表示文（`retort_lines`） | `%s` |
| `works.retort.reason.no_rock` | 採掘場に岩がないため、止まっています。 | `game/scripts/works_panel.gd:139` | 表示文（`crude_names`） | なし |
| `works.petroleum.note_fire` | ナフサと灯油はとても燃えやすいです。 | `game/scripts/works_panel.gd:2120` | 表示文（`add_details`） | なし |
| `works.petroleum.note_cracked_standard` | 分解した灯油の燃焼点は基準ちょうどなので、ナフサを混ぜると売れなくなります。 | `game/scripts/works_panel.gd:719` | 表示文（`refinery_inputs`） | なし |
| `works.petroleum.note_cracked_price` | 分解した灯油は、同じ値段で売れるものとして数えています（質の違いは数えていません）。 | `game/scripts/works_panel.gd:719` | 表示文（`refinery_inputs`） | なし |
| `works.petroleum.note_provisional` | 酸の泥から取り戻す酸の割合と、乾留工場の規模と費用は暫定の値です。 | `game/scripts/works_panel.gd:2120`<br>`game/scripts/works_panel.gd:2122` | 表示文（`add_details`） | なし |
| `works.item.lamp_oil` | 灯油 | `game/scripts/location_study.gd:2065`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.paraffin_wax` | パラフィン蝋 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.naphtha` | ナフサ | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.heavy_oil` | 重油 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.petroleum_coke` | 釜のコークス | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.retort_crude_oil` | 乾留の粗油 | `game/scripts/location_study.gd:2065`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.sludge_acid` | 硫酸（酸の泥から） | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.off_spec_lamp_oil` | 基準外の灯油 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.crude_from` | 原油（%s） | `crates/chemifacta-godot/src/planet_view.rs:147`<br>`crates/chemifacta-godot/src/translation.rs:338`<br>`game/scripts/works_panel.gd:1293` | 表示文（`crude_name`） | `%s` |
| `works.item.crude_from_numbered` | 原油（%s・%d） | `crates/chemifacta-godot/src/planet_view.rs:143`<br>`crates/chemifacta-godot/src/translation.rs:339` | 表示文（`crude_name`） | `%s`, `%d` |
| `works.item.crude_anthracene` | 粗アントラセン（40 %） | `game/scripts/location_study.gd:2067`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.anthracene_mother_liquor` | アントラセンの母油 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.tar_light_oil` | タールの軽油 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.tar_middle_oil` | タールの中油 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.tar_heavy_oil` | タールの重油 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.pitch` | ピッチ | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.alizarin_paste` | アリザリンのペースト（20 %） | `game/scripts/location_study.gd:2067`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.potassium_dichromate` | 重クロム酸カリ | `game/scripts/location_study.gd:2067`<br>`game/scripts/saved_text.gd:585` | 表示文（`_material_name`） | なし |
| `works.item.fuming_sulfuric_acid` | 発煙硫酸 | `game/scripts/location_study.gd:2067`<br>`game/scripts/saved_text.gd:586` | 表示文（`_material_name`） | なし |
| `works.item.potassium_chlorate` | 塩素酸カリ | `game/scripts/location_study.gd:2067`<br>`game/scripts/saved_text.gd:587` | 表示文（`_material_name`） | なし |
| `works.market_item.dye` | 染料 | `game/scripts/regional_inventory.gd:1790` | 表示文（`component_name`） | なし |
| `works.name.tar_distillery` | タール蒸留所 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.alizarin_works` | アリザリン工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.dyestuff.description_tar` | コークス炉のタールを蒸留して、油とピッチ、粗アントラセンを取ります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.dyestuff.description_alizarin` | 粗アントラセンから、アリザリンのペーストをつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.tar_distillery.rate` | 1 日に蒸留するタール %s t | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.alizarin.rate` | 1 日につくるアリザリン %s kg（色素） | `game/scripts/location_study.gd:1753`<br>`game/scripts/works_panel.gd:21` | 表示文（`dyestuff_design_text`） | `%s` |
| `works.tar_distillery.tar` | タール %s t/日 | `game/scripts/works_panel.gd:2684` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.crude` | 粗アントラセン %s kg/日（40 %%） | `game/scripts/works_panel.gd:2685` | 表示文（`tar_distillery_lines`） | `%s`, `%%` |
| `works.tar_distillery.mother_liquor` | アントラセンの母油 %s kg/日 | `game/scripts/works_panel.gd:2685` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.light_oil` | タールの軽油 %s kg/日 | `game/scripts/works_panel.gd:2685` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.middle_oil` | タールの中油 %s kg/日 | `game/scripts/works_panel.gd:2685` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.heavy_oil` | タールの重油 %s kg/日 | `game/scripts/works_panel.gd:2685` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.pitch` | ピッチ %s t/日 | `game/scripts/works_panel.gd:2687` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.own_fuel` | 燃料にした重い油とピッチ %s kg/日 | `game/scripts/works_panel.gd:2688` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.coal` | 石炭 %s t/日 | `game/scripts/works_panel.gd:2689` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.tar_distillery.water` | 水 %s t/日 | `game/scripts/works_panel.gd:2690` | 表示文（`tar_distillery_lines`） | `%s` |
| `works.alizarin.crude` | 粗アントラセン %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.dichromate` | 重クロム酸カリ %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.acid` | 鉛室の酸 %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.oleum` | 発煙硫酸 %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.caustic` | 苛性ソーダ %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.soda_ash` | ソーダ灰 %s kg/日（苛性化） | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.quicklime` | 生石灰 %s kg/日（苛性化） | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.neutralizing_soda` | 中和のソーダ灰 %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.limestone` | 石灰石 %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.chlorate` | 塩素酸カリ %s kg/日 | `game/scripts/works_panel.gd:2765` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.reagent_silver` | 商人の薬品代 %s 銀/日 | `game/scripts/works_panel.gd:2768` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.paste` | アリザリンのペースト %s kg/日（20 %%） | `game/scripts/works_panel.gd:2769` | 表示文（`alizarin_lines`） | `%s`, `%%` |
| `works.alizarin.chrome_liquor` | クロムの廃液 %s kg/日（川へ） | `game/scripts/works_panel.gd:2770` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.coal` | 石炭 %s t/日 | `game/scripts/works_panel.gd:2771` | 表示文（`alizarin_lines`） | `%s` |
| `works.alizarin.water` | 水 %s t/日 | `game/scripts/works_panel.gd:2772` | 表示文（`alizarin_lines`） | `%s` |
| `works.tar_distillery.reason.no_tar` | 倉庫にタールがないため、止まっています。 | `game/scripts/works_panel.gd:130` | 表示文（`crude_names`） | なし |
| `works.alizarin.reason.no_crude_anthracene` | 倉庫に粗アントラセンがないため、止まっています。 | `game/scripts/works_panel.gd:130` | 表示文（`crude_names`） | なし |
| `works.alizarin.reason.no_reagent_funds` | 薬品を買う資金が足りないため、止まっています。 | `game/scripts/works_panel.gd:103`<br>`game/scripts/works_panel.gd:123`<br>`game/scripts/works_panel.gd:130` | 表示文（`crude_names`） | なし |
| `works.alizarin.reason.no_reagent_road` | 商人の薬品を運ぶ道がないため、止まっています。 | `game/scripts/works_panel.gd:103`<br>`game/scripts/works_panel.gd:123`<br>`game/scripts/works_panel.gd:130` | 表示文（`crude_names`） | なし |
| `works.tar_distillery.note_aggregate` | タールの蒸留は、測ったことのあるタールの留分からの集約です。 | `game/scripts/works_panel.gd:132` | 表示文（`crude_names`） | なし |
| `works.alizarin.note_recipe` | 配合と収率は史料の工場の値です。 | `game/scripts/works_panel.gd:132` | 表示文（`crude_names`） | なし |
| `works.alizarin.note_prices` | 発煙硫酸と薬品の値段は暫定の値です。 | `game/scripts/works_panel.gd:132` | 表示文（`crude_names`） | なし |
| `works.alizarin.note_toxic` | 重クロム酸塩とクロムの廃液は有毒です。 | `game/scripts/works_panel.gd:132` | 表示文（`crude_names`） | なし |
| `works.dyestuff.note_provisional` | 工場の人数・建設費・熱・水は暫定の値です。 | `game/scripts/works_panel.gd:132`<br>`game/scripts/works_panel.gd:132` | 表示文（`crude_names`） | なし |
| `works.error.tar_distillery_range` | タールの量が扱える範囲の外です（0.1〜200 t/日）。 | `game/scripts/works_panel.gd:1336` | エラー表示（`error_text`） | なし |
| `works.error.alizarin_range` | アリザリンの量が扱える範囲の外です（0.5〜200 kg/日）。 | `game/scripts/works_panel.gd:1337` | エラー表示（`error_text`） | なし |
| `works.error.no_alizarin_paste` | 倉庫にアリザリンのペーストがありません。 | `game/scripts/works_panel.gd:1338` | エラー表示（`error_text`） | なし |
| `works.market_item.lamp_oil` | 灯りの油 | `game/scripts/regional_inventory.gd:7` | 表示文 | なし |
| `works.market_item.paraffin_wax` | パラフィン蝋 | `game/scripts/regional_inventory.gd:8` | 表示文 | なし |
| `works.market_item.naphtha` | ナフサ | `game/scripts/regional_inventory.gd:9` | 表示文 | なし |
| `works.name.powder_magazine` | 火薬庫 | `game/scripts/incident_panel.gd:113`<br>`game/scripts/works_panel.gd:18` | 表示文（`_facility_label`） | なし |
| `works.powder_magazine.description` | 市販の火薬を買って保管し、採掘場へ出します。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.powder_magazine.size` | 保管の大きさ | `game/scripts/works_panel.gd:2499`<br>`game/scripts/works_panel.gd:2553` | 表示文（`magazine_inputs`） | なし |
| `works.powder_magazine.size_small` | 小（500 kg） | `game/scripts/works_panel.gd:91`<br>`game/scripts/works_panel.gd:2552` | 表示文（`crude_names`） | なし |
| `works.powder_magazine.size_standard` | 標準（2,000 kg） | `game/scripts/works_panel.gd:91` | 表示文（`crude_names`） | なし |
| `works.powder_magazine.size_large` | 大（10,000 kg） | `game/scripts/works_panel.gd:91` | 表示文（`crude_names`） | なし |
| `works.powder_magazine.structure` | つくり | `game/scripts/works_panel.gd:2500` | 表示文（`magazine_inputs`） | なし |
| `works.powder_magazine.masonry` | 石造 | `game/scripts/works_panel.gd:93` | 表示文（`crude_names`） | なし |
| `works.powder_magazine.wooden` | 木造 | `game/scripts/works_panel.gd:93` | 表示文（`crude_names`） | なし |
| `works.powder_magazine.lightning_check` | 避雷針を付ける | `game/scripts/works_panel.gd:2503` | ラベル・本文（`magazine_inputs`） | なし |
| `works.powder_magazine.mound_check` | 土堤を築く | `game/scripts/works_panel.gd:2507` | ラベル・本文（`magazine_inputs`） | なし |
| `works.powder_magazine.separate_check` | 種類ごとに分けて保管する | `game/scripts/works_panel.gd:2511` | ラベル・本文（`magazine_inputs`） | なし |
| `works.powder_magazine.error.city` | 火薬庫は、都市から 1,500 m 以上離れた場所にしか建てられません。 | `game/scripts/works_panel.gd:1354` | エラー表示（`error_text`） | なし |
| `works.powder_magazine.error.facility` | ほかの施設や採掘場から %s m 以上離してください（土堤があれば %s m）。 | `game/scripts/works_panel.gd:1357` | エラー表示（`error_text`） | `%s`, `%s` ← `[int(ex.get("min_facility_distance_m", 250)), int(ex.get("min_facility_distance_mounded_m", 125))]` |
| `works.powder_magazine.error.magazine` | ほかの火薬庫から %s m 以上離してください（土堤があれば %s m）。 | `game/scripts/works_panel.gd:1360` | エラー表示（`error_text`） | `%s`, `%s` ← `[int(ex.get("min_magazine_distance_m", 100)), int(ex.get("min_magazine_distance_mounded_m", 50))]` |
| `works.powder_magazine.error.safeguard` | 500 kg を超えて保管するには、石造にするか避雷針を付けてください。 | `game/scripts/works_panel.gd:1361` | エラー表示（`error_text`） | なし |
| `works.powder_magazine.error.size` | 保管の大きさが扱える範囲の外です。 | `game/scripts/works_panel.gd:1362` | エラー表示（`error_text`） | なし |
| `works.powder_magazine.black_powder` | 黒色火薬 %s kg | `game/scripts/works_panel.gd:2538` | 表示文（`magazine_lines`） | `%s` |
| `works.powder_magazine.dynamite` | ダイナマイト %s kg | `game/scripts/works_panel.gd:2539` | 表示文（`magazine_lines`） | `%s` |
| `works.powder_magazine.free` | 空き %s kg | `game/scripts/regional_inventory.gd:611`<br>`game/scripts/works_panel.gd:2540` | ラベル・本文（`configure_explosive_order`） | `%s` ← `Bar.mass_number(float(order.get("free_kg"` |
| `works.safety.line` | %s：%s | `game/scripts/works_panel.gd:1002`<br>`game/scripts/works_panel.gd:1007`<br>`game/scripts/works_panel.gd:1026`<br>`game/scripts/works_panel.gd:2488`<br>`game/scripts/works_panel.gd:2541`<br>`game/scripts/works_panel.gd:2542`<br>`game/scripts/works_panel.gd:2543`<br>`game/scripts/works_panel.gd:2544`<br>`game/scripts/works_panel.gd:2553` | ラベル・本文（`add_cellulose_settings`） | `%s`, `%s` ← `[str(TranslationServer.translate("works.cellulose.route")), str(TranslationServer.translate(CS2_ROUTE_KEYS.get(str(cs2.get("route", "retort")), "works.cellulose.route.retort")))]` |
| `works.safety.masonry` | 石造 | `game/scripts/works_panel.gd:2541` | 表示文（`magazine_lines`） | なし |
| `works.safety.lightning` | 避雷針 | `game/scripts/works_panel.gd:2485`<br>`game/scripts/works_panel.gd:2542` | 表示文（`add_refinery_settings`） | なし |
| `works.safety.mound` | 土堤 | `game/scripts/works_panel.gd:2543` | 表示文（`magazine_lines`） | なし |
| `works.safety.separate` | 分けて保管 | `game/scripts/works_panel.gd:2544` | 表示文（`magazine_lines`） | なし |
| `works.safety.bund` | 防油堤 | `game/scripts/works_panel.gd:2484` | 表示文（`add_refinery_settings`） | なし |
| `works.safety.yes` | あり | `game/scripts/works_panel.gd:1007`<br>`game/scripts/works_panel.gd:1026`<br>`game/scripts/works_panel.gd:2488`<br>`game/scripts/works_panel.gd:2541`<br>`game/scripts/works_panel.gd:2542`<br>`game/scripts/works_panel.gd:2543`<br>`game/scripts/works_panel.gd:2544` | ラベル・本文（`add_cellulose_settings`） | なし |
| `works.safety.no` | なし | `game/scripts/works_panel.gd:1007`<br>`game/scripts/works_panel.gd:1026`<br>`game/scripts/works_panel.gd:2488`<br>`game/scripts/works_panel.gd:2541`<br>`game/scripts/works_panel.gd:2542`<br>`game/scripts/works_panel.gd:2543`<br>`game/scripts/works_panel.gd:2544` | ラベル・本文（`add_cellulose_settings`） | なし |
| `works.safety.lightning_button` | 避雷針を付ける（%s 銀） | `game/scripts/works_panel.gd:2485`<br>`game/scripts/works_panel.gd:2557` | 表示文（`add_refinery_settings`） | `%s` |
| `works.safety.mound_button` | 土堤を築く（%s 銀） | `game/scripts/works_panel.gd:2558` | 表示文（`add_magazine_settings`） | `%s` |
| `works.safety.bund_button` | 防油堤を築く（%s 銀） | `game/scripts/works_panel.gd:2484` | 表示文（`add_refinery_settings`） | `%s` |
| `works.safety.confirm` | %s。費用は %s 銀です。よろしいですか。 | `game/scripts/works_panel.gd:2572` | 確認ダイアログの本文（`confirm_safeguard`） | `%s`, `%s` ← `[str(TranslationServer.translate(action_key)), Bar.grouped(str(silver))]` |
| `works.safety.action_lightning` | 避雷針を付けます | `game/scripts/works_panel.gd:2485`<br>`game/scripts/works_panel.gd:2557` | 表示文（`add_refinery_settings`） | なし |
| `works.safety.action_mound` | 土堤を築きます | `game/scripts/works_panel.gd:2558` | 表示文（`add_magazine_settings`） | なし |
| `works.safety.action_bund` | 防油堤を築きます | `game/scripts/works_panel.gd:2484` | 表示文（`add_refinery_settings`） | なし |
| `works.safety.result_lightning` | 避雷針を付けました（%s 銀）。 | `game/scripts/works_panel.gd:2485`<br>`game/scripts/works_panel.gd:2557` | 表示文（`add_refinery_settings`） | `%s` |
| `works.safety.result_mound` | 土堤を築きました（%s 銀）。 | `game/scripts/works_panel.gd:2558` | 表示文（`add_magazine_settings`） | `%s` |
| `works.safety.result_bund` | 防油堤を築きました（%s 銀）。 | `game/scripts/works_panel.gd:2484` | 表示文（`add_refinery_settings`） | `%s` |
| `works.powder_magazine.note_trade` | 火薬の製造や配合は扱いません。市販の火薬を買って保管する仕組みです。 | `game/scripts/works_panel.gd:2121` | 表示文（`add_details`） | なし |
| `works.powder_magazine.note_probability` | 事故の起こる確率はゲーム上の設定値で、現実の予測ではありません。 | `game/scripts/works_panel.gd:2121` | 表示文（`add_details`） | なし |
| `works.item.black_powder` | 黒色火薬 | `game/scripts/mine_panel.gd:150`<br>`game/scripts/saved_text.gd:598`<br>`game/scripts/works_panel.gd:25` | 選択肢（`_init`） | なし |
| `works.item.dynamite` | ダイナマイト | `game/scripts/mine_panel.gd:151`<br>`game/scripts/saved_text.gd:599`<br>`game/scripts/works_panel.gd:25` | 選択肢（`_init`） | なし |
| `works.feed.black_powder_row` | 黒色火薬（都市の商人から買う） | `game/scripts/regional_inventory.gd:582` | 表示文（`explosive_purchase_rows`） | なし |
| `works.feed.dynamite_row` | ダイナマイト（都市の商人から買う） | `game/scripts/regional_inventory.gd:582` | 表示文（`explosive_purchase_rows`） | なし |
| `works.feed.stopped_full` | 火薬庫に空きがないため、買い付けを止めています。 | `game/scripts/regional_inventory.gd:587` | ラベル・本文（`explosive_purchase_rows`） | なし |
| `works.refinery.note_stock_fire` | ナフサと灯油の在庫が多いほど、火災の危険が高くなります。 | `game/scripts/works_panel.gd:2120` | 表示文（`add_details`） | なし |
| `works.reason.damaged` | 事故で壊れたため、止まっています。 | `game/scripts/mine_panel.gd:370`<br>`game/scripts/regional_inventory.gd:1689`<br>`game/scripts/works_panel.gd:1806` | 表示文（`reason_lines`） | なし |
| `works.repair.button` | 修理する（%s 銀） | `game/scripts/mine_panel.gd:350`<br>`game/scripts/mine_panel.gd:421`<br>`game/scripts/regional_inventory.gd:264`<br>`game/scripts/regional_inventory.gd:635`<br>`game/scripts/regional_inventory.gd:639`<br>`game/scripts/works_panel.gd:2101`<br>`game/scripts/works_panel.gd:2592` | ラベル・本文（`_render_mine`） | `%s` ← `Bar.grouped(str(int(repair_cost)))` |
| `works.repair.confirm` | 修理しますか。費用は %s 銀です。 | `game/scripts/mine_panel.gd:420`<br>`game/scripts/regional_inventory.gd:638`<br>`game/scripts/works_panel.gd:2591` | 確認ダイアログの本文（`confirm_repair`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.repair.result` | 修理しました（%s 銀）。 | `game/scripts/mine_panel.gd:428`<br>`game/scripts/regional_inventory.gd:646`<br>`game/scripts/works_panel.gd:2597` | ラベル・本文（`confirm_repair`） | `%s` ← `Bar.grouped(str(int(done.get("silver"` |
| `works.repair.funds` | 修理する資金が足りません。 | `game/scripts/mine_panel.gd:433`<br>`game/scripts/regional_inventory.gd:623`<br>`game/scripts/regional_inventory.gd:648`<br>`game/scripts/regional_inventory.gd:1528`<br>`game/scripts/works_panel.gd:2599` | ラベル・本文（`confirm_repair`） | なし |
| `works.damage.minor` | 軽い損傷 | `game/scripts/incident_panel.gd:13`<br>`game/scripts/incident_panel.gd:89` | 表示文 | なし |
| `works.damage.major` | 大きな損傷 | `game/scripts/incident_panel.gd:14` | 表示文 | なし |
| `works.ammonia.source.coke_oven_gas` | コークス炉ガス | `game/scripts/location_study.gd:1680`<br>`game/scripts/works_panel.gd:71` | 表示文（`coke_oven_ammonia_design_text`） | なし |
| `works.ammonia.nitrogen` | 窒素の出どころ | `game/scripts/location_study.gd:1681`<br>`game/scripts/works_panel.gd:604`<br>`game/scripts/works_panel.gd:2352` | 表示文（`coke_oven_ammonia_design_text`） | なし |
| `works.ammonia.nitrogen.hydrogen_combustion` | 水素の一部を空気で燃やす | `game/scripts/works_panel.gd:74` | 表示文（`crude_names`） | なし |
| `works.ammonia.nitrogen.air_separation` | 空気の分離 | `game/scripts/location_study.gd:1681`<br>`game/scripts/works_panel.gd:74` | 表示文（`coke_oven_ammonia_design_text`） | なし |
| `works.ammonia.air_line` | 空気 %s t/日 | `game/scripts/works_panel.gd:2394` | 表示文（`ammonia_lines`） | `%s` |
| `works.ammonia.liquid_oxygen_line` | 液体酸素 %s kg/日（倉庫へ） | `game/scripts/location_study.gd:1691`<br>`game/scripts/works_panel.gd:2395` | 表示文（`coke_oven_ammonia_design_text`） | `%s` |
| `works.ammonia.coke_gas_line` | コークス炉ガス %s m³/日 | `game/scripts/location_study.gd:1689`<br>`game/scripts/works_panel.gd:2386` | 表示文（`coke_oven_ammonia_design_text`） | `%s` |
| `works.ammonia.returned_gas_line` | 炉へ戻すガス %s m³/日 | `game/scripts/location_study.gd:1690`<br>`game/scripts/works_panel.gd:2387` | 表示文（`coke_oven_ammonia_design_text`） | `%s` |
| `works.ammonia.ethylene_line` | エチレン留分 %s kg/日（倉庫へ） | `game/scripts/location_study.gd:1692`<br>`game/scripts/works_panel.gd:2388` | 表示文（`coke_oven_ammonia_design_text`） | `%s` |
| `works.ammonia.separation_power_line` | 分離の動力 %s kW | `game/scripts/location_study.gd:1693`<br>`game/scripts/works_panel.gd:2396` | 表示文（`coke_oven_ammonia_design_text`） | `%s` |
| `works.ammonia.reason.no_coke_ovens` | 同じ地点にコークス炉がないため、止まっています。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.ammonia.reason.coke_oven_gas_short` | コークス炉ガスが足りないため、つくる量が減っています。 | `game/scripts/works_panel.gd:155` | 表示文（`crude_names`） | なし |
| `works.item.oxygen` | 酸素 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.ethylene_fraction` | エチレン留分 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.ammonia.reason.no_coke_oven_gas` | コークス炉ガスがないため、止まっています。 | `game/scripts/works_panel.gd:78` | 表示文（`crude_names`） | なし |
| `works.name.wood_distillery` | 木材乾留所 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.formalin_works` | ホルマリン工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.tar_phenol_works` | タール酸の抽出所 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.synthetic_phenol_works` | 合成フェノール工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.phenolic_resin_works` | フェノール樹脂工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.casein_plastic_works` | カゼイン樹脂工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.resin.description.wood_distillery` | 木を乾留して、木炭・メタノール・酢酸・木タールをとります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.resin.description.formalin_works` | メタノールを空気で酸化して、ホルマリンをつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.resin.description.tar_phenol_works` | タールの中油からフェノールを取り出します。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.resin.description.synthetic_phenol_works` | ベンゼンからフェノールを合成します。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.resin.description.phenolic_resin_works` | フェノールとホルマリンから樹脂の成形品をつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.resin.description.casein_plastic_works` | 乳のカゼインとホルマリンから樹脂の細工品をつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.resin.rate.wood_distillery` | 1 日に乾留する木 %s t | `game/scripts/location_study.gd:1810`<br>`game/scripts/works_panel.gd:21` | 表示文（`resin_design_text`） | `%s` |
| `works.resin.rate.formalin_works` | 1 日に使うメタノール %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.resin.rate.tar_phenol_works` | 1 日に処理する中油 %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.resin.rate.synthetic_phenol_works` | 1 日に使うベンゼン %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.resin.rate.phenolic_resin_works` | 1 日につくる樹脂 %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.resin.rate.casein_plastic_works` | 1 日につくるカゼイン樹脂 %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.resin.method` | 方法 | `game/scripts/works_panel.gd:1042` | 表示文（`resin_inputs`） | なし |
| `works.resin.method.resol` | 一段（レゾール） | `game/scripts/works_panel.gd:129` | 表示文（`crude_names`） | なし |
| `works.resin.method.novolak_hexa` | 二段（ノボラックとヘキサ） | `game/scripts/works_panel.gd:129` | 表示文（`crude_names`） | なし |
| `works.resin.filled` | 木粉を混ぜる | `game/scripts/works_panel.gd:1049` | ラベル・本文（`resin_inputs`） | なし |
| `works.resin.row.wood` | 木 %s t/日 | `game/scripts/works_panel.gd:105` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.charcoal` | 木炭 %s kg/日 | `game/scripts/works_panel.gd:125`<br>`game/scripts/works_panel.gd:2709` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.methanol` | メタノール %s kg/日 | `game/scripts/works_panel.gd:105`<br>`game/scripts/works_panel.gd:2709` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.acetic_acid` | 酢酸 %s kg/日 | `game/scripts/works_panel.gd:2709` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.wood_tar` | 木タール %s kg/日 | `game/scripts/works_panel.gd:2709` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.formalin` | ホルマリン %s kg/日 | `game/scripts/works_panel.gd:2708`<br>`game/scripts/works_panel.gd:2709` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.middle_oil` | 中油 %s kg/日 | `game/scripts/works_panel.gd:105` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.benzene` | ベンゼン %s kg/日 | `game/scripts/works_panel.gd:105` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.phenol` | フェノール %s kg/日 | `game/scripts/works_panel.gd:105`<br>`game/scripts/works_panel.gd:2709` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.phenolic_resin` | 熱硬化性樹脂の製品 %s kg/日 | `game/scripts/works_panel.gd:2709` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.skim_milk` | 脱脂乳 %s kg/日 | `game/scripts/works_panel.gd:105` | 表示文（`crude_names`） | `%s` |
| `works.resin.row.casein_plastic` | カゼイン樹脂の製品 %s kg/日 | `game/scripts/works_panel.gd:2709` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.sulfuric_acid` | 硫酸 %s kg/日 | `game/scripts/works_panel.gd:2713`<br>`game/scripts/works_panel.gd:2742` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.soda_ash` | ソーダ灰 %s kg/日 | `game/scripts/works_panel.gd:2713` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.caustic_soda` | 苛性ソーダ %s kg/日 | `game/scripts/works_panel.gd:2713`<br>`game/scripts/works_panel.gd:2742` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.slaked_lime` | 消石灰 %s kg/日 | `game/scripts/works_panel.gd:2713` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.coal` | 石炭 %s t/日 | `game/scripts/works_panel.gd:2716`<br>`game/scripts/works_panel.gd:2745` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.water` | 水 %s t/日 | `game/scripts/works_panel.gd:2717`<br>`game/scripts/works_panel.gd:2748` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.merchant_silver` | 商人の薬品代 %s 銀/日 | `game/scripts/works_panel.gd:2719`<br>`game/scripts/works_panel.gd:2752` | 表示文（`resin_lines`） | `%s` |
| `works.resin.row.slaked_lime_name` | 消石灰 | `game/scripts/location_study.gd:2071` | 表示文（`_material_name`） | なし |
| `works.resin.material.light_oil` | 軽油（ベンゼン） | `game/scripts/location_study.gd:2071` | 表示文（`_material_name`） | なし |
| `works.resin.reason.no_methanol` | 倉庫にメタノールがないため、止まっています。 | `game/scripts/works_panel.gd:103` | 表示文（`crude_names`） | なし |
| `works.resin.reason.no_middle_oil` | 倉庫に中油がないため、止まっています。 | `game/scripts/works_panel.gd:103` | 表示文（`crude_names`） | なし |
| `works.resin.reason.no_light_oil` | 倉庫に軽油（ベンゼン）がないため、止まっています。 | `game/scripts/works_panel.gd:103` | 表示文（`crude_names`） | なし |
| `works.resin.reason.no_phenol` | 倉庫にフェノールがないため、止まっています。 | `game/scripts/works_panel.gd:103` | 表示文（`crude_names`） | なし |
| `works.resin.reason.no_formalin` | 倉庫にホルマリンがないため、止まっています。 | `game/scripts/works_panel.gd:103` | 表示文（`crude_names`） | なし |
| `works.resin.reason.no_skim_milk` | 脱脂乳が届かないため、止まっています。 | `game/scripts/works_panel.gd:103` | 表示文（`crude_names`） | なし |
| `works.resin.reduced_reagent_road` | 商人の薬品を運ぶ道がないため、つくる量が減っています。 | `game/scripts/works_panel.gd:104`<br>`game/scripts/works_panel.gd:124` | 表示文（`crude_names`） | なし |
| `works.resin.error.rate` | 量が扱える範囲の外です。 | `game/scripts/works_panel.gd:1340` | エラー表示（`error_text`） | なし |
| `works.resin.error.method` | この方法は、この工場では選べません。 | `game/scripts/works_panel.gd:1341` | エラー表示（`error_text`） | なし |
| `works.resin.error.no_phenolic_resin` | 倉庫に熱硬化性樹脂の製品がありません。 | `game/scripts/works_panel.gd:1342` | エラー表示（`error_text`） | なし |
| `works.resin.error.no_casein_plastic` | 倉庫にカゼイン樹脂の製品がありません。 | `game/scripts/works_panel.gd:1343` | エラー表示（`error_text`） | なし |
| `works.item.methanol` | メタノール | `game/scripts/location_study.gd:2071`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.acetic_acid` | 酢酸 | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.wood_tar` | 木タール | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.formalin` | ホルマリン | `game/scripts/location_study.gd:2071`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.phenol` | フェノール | `game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.phenolic_resin` | 熱硬化性樹脂の製品 | `game/scripts/regional_inventory.gd:13`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.casein_plastic` | カゼイン樹脂の製品 | `game/scripts/regional_inventory.gd:14`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.name.pulp_mill` | パルプ工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.carbon_disulfide_works` | 二硫化炭素工場 | `game/scripts/incident_panel.gd:117`<br>`game/scripts/works_panel.gd:18` | 表示文（`_facility_label`） | なし |
| `works.name.viscose_works` | ビスコース工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.name.cuprammonium_works` | 銅アンモニア工場 | `game/scripts/works_panel.gd:18` | 表示文 | なし |
| `works.cellulose.description.pulp_mill` | 木を蒸解してパルプをつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.cellulose.description.carbon_disulfide_works` | 木炭と硫黄から二硫化炭素をつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.cellulose.description.viscose_works` | パルプからレーヨンの糸とセロハンをつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.cellulose.description.cuprammonium_works` | パルプを銅アンモニア液に溶かして糸をつくります。 | `game/scripts/works_panel.gd:89` | 表示文（`crude_names`） | なし |
| `works.cellulose.method` | 蒸解の方法 | `game/scripts/works_panel.gd:937` | 表示文（`cellulose_inputs`） | なし |
| `works.cellulose.method.sulfite` | 亜硫酸法（針葉樹） | `game/scripts/works_panel.gd:110` | 表示文（`crude_names`） | なし |
| `works.cellulose.method.soda` | ソーダ法（広葉樹） | `game/scripts/works_panel.gd:110` | 表示文（`crude_names`） | なし |
| `works.cellulose.pulp` | パルプ | `game/scripts/works_panel.gd:938` | 表示文（`cellulose_inputs`） | なし |
| `works.cellulose.pulp.dissolving` | 溶解用（精製） | `game/scripts/works_panel.gd:112` | 表示文（`crude_names`） | なし |
| `works.cellulose.pulp.unbleached` | 未晒し | `game/scripts/works_panel.gd:112` | 表示文（`crude_names`） | なし |
| `works.cellulose.route` | つくり方 | `game/scripts/works_panel.gd:940`<br>`game/scripts/works_panel.gd:1002` | 表示文（`cellulose_inputs`） | なし |
| `works.cellulose.route.retort` | レトルト | `game/scripts/works_panel.gd:114`<br>`game/scripts/works_panel.gd:1002` | 表示文（`crude_names`） | なし |
| `works.cellulose.route.electric` | 電気炉 | `game/scripts/works_panel.gd:114` | 表示文（`crude_names`） | なし |
| `works.cellulose.product` | 製品 | `game/scripts/works_panel.gd:949` | 表示文（`cellulose_inputs`） | なし |
| `works.cellulose.product.rayon` | レーヨンの糸 | `game/scripts/works_panel.gd:116` | 表示文（`crude_names`） | なし |
| `works.cellulose.product.cellophane` | セロハン | `game/scripts/works_panel.gd:116` | 表示文（`crude_names`） | なし |
| `works.cellulose.vats` | 回収の槽を足す | `game/scripts/works_panel.gd:954`<br>`game/scripts/works_panel.gd:1026` | ラベル・本文（`cellulose_inputs`） | なし |
| `works.cellulose.vats_button` | 回収の槽を足す（%s 銀） | `game/scripts/works_panel.gd:1031` | ボタン（`add_cellulose_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.cellulose.vats_action` | 回収の槽を足します | `game/scripts/works_panel.gd:1031` | ボタン（`add_cellulose_settings`） | なし |
| `works.cellulose.vats_result` | 回収の槽を足しました（%s 銀）。 | `game/scripts/works_panel.gd:1031` | ボタン（`add_cellulose_settings`） | `%s` ← `Bar.grouped(str(silver))` |
| `works.cellulose.wash_temp` | 洗いの温度 %d ℃ | `game/scripts/works_panel.gd:957` | 表示文（`cellulose_inputs`） | `%d` |
| `works.cellulose.rate.pulp_mill` | 1 日につくるパルプ %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.cellulose.rate.carbon_disulfide_works` | 1 日につくる二硫化炭素 %s kg | `game/scripts/works_panel.gd:21` | 表示文 | `%s` |
| `works.cellulose.rate.viscose_works` | 1 日につくる製品 %s kg | `game/scripts/location_study.gd:1834`<br>`game/scripts/works_panel.gd:21` | 表示文（`cellulose_design_text`） | `%s` |
| `works.cellulose.rate.cuprammonium_works` | 1 日につくるレーヨンの糸 %s kg | `game/scripts/location_study.gd:1834`<br>`game/scripts/works_panel.gd:21` | 表示文（`cellulose_design_text`） | `%s` |
| `works.cellulose.safety.water_seal_tank` | 水封の貯蔵槽 | `game/scripts/works_panel.gd:119` | 表示文（`crude_names`） | なし |
| `works.cellulose.safety.ventilation_isolation` | 換気と火気の隔離 | `game/scripts/works_panel.gd:120` | 表示文（`crude_names`） | なし |
| `works.cellulose.safety.lightning_conductor` | 避雷針 | `game/scripts/works_panel.gd:121` | 表示文（`crude_names`） | なし |
| `works.cellulose.safety.water_seal_button` | 水封の貯蔵槽を付ける（%s 銀） | `game/scripts/works_panel.gd:119` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.safety.ventilation_button` | 換気と火気の隔離を付ける（%s 銀） | `game/scripts/works_panel.gd:120` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.safety.lightning_button` | 避雷針を付ける（%s 銀） | `game/scripts/works_panel.gd:121` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.safety.water_seal_action` | 水封の貯蔵槽を付けます | `game/scripts/works_panel.gd:119` | 表示文（`crude_names`） | なし |
| `works.cellulose.safety.ventilation_action` | 換気と火気の隔離を付けます | `game/scripts/works_panel.gd:120` | 表示文（`crude_names`） | なし |
| `works.cellulose.safety.lightning_action` | 避雷針を付けます | `game/scripts/works_panel.gd:121` | 表示文（`crude_names`） | なし |
| `works.cellulose.safety.water_seal_result` | 水封の貯蔵槽を付けました（%s 銀）。 | `game/scripts/works_panel.gd:119` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.safety.ventilation_result` | 換気と火気の隔離を付けました（%s 銀）。 | `game/scripts/works_panel.gd:120` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.safety.lightning_result` | 避雷針を付けました（%s 銀）。 | `game/scripts/works_panel.gd:121` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.reason.no_charcoal` | 倉庫に木炭がないため、止まっています。 | `game/scripts/works_panel.gd:123` | 表示文（`crude_names`） | なし |
| `works.cellulose.reason.no_dissolving_pulp` | 倉庫に溶解用のパルプがないため、止まっています。 | `game/scripts/works_panel.gd:123` | 表示文（`crude_names`） | なし |
| `works.cellulose.reason.no_carbon_disulfide` | 倉庫に二硫化炭素がないため、止まっています。 | `game/scripts/works_panel.gd:123` | 表示文（`crude_names`） | なし |
| `works.cellulose.reason.wood_kind_unknown` | 木の種類が分からないため、止まっています。 | `game/scripts/works_panel.gd:123` | 表示文（`crude_names`） | なし |
| `works.cellulose.reason.no_power` | 動力が足りないため、止まっています。 | `game/scripts/works_panel.gd:123` | 表示文（`crude_names`） | なし |
| `works.cellulose.error.rate` | 量が扱える範囲の外です。 | `game/scripts/works_panel.gd:1345` | エラー表示（`error_text`） | なし |
| `works.cellulose.error.method` | この方法は、この工場では選べません。 | `game/scripts/works_panel.gd:1346` | エラー表示（`error_text`） | なし |
| `works.cellulose.error.conditions` | この条件は扱える範囲の外です。 | `game/scripts/works_panel.gd:1347` | エラー表示（`error_text`） | なし |
| `works.cellulose.error.safeguard` | この安全の工夫は、この工場には付けられません。 | `game/scripts/works_panel.gd:1348` | エラー表示（`error_text`） | なし |
| `works.cellulose.error.no_rayon_fiber` | 倉庫にレーヨンの糸がありません。 | `game/scripts/works_panel.gd:1349` | エラー表示（`error_text`） | なし |
| `works.cellulose.error.no_cellophane` | 倉庫にセロハンがありません。 | `game/scripts/works_panel.gd:1350` | エラー表示（`error_text`） | なし |
| `works.cellulose.row.wood` | 木 %s kg/日 | `game/scripts/works_panel.gd:125` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.dissolving_pulp` | 溶解用のパルプ %s kg/日 | `game/scripts/works_panel.gd:125`<br>`game/scripts/works_panel.gd:125` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.dissolving_pulp_out` | 溶解用のパルプ %s kg/日 | `game/scripts/works_panel.gd:126` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.unbleached_pulp` | 未晒しのパルプ %s kg/日 | `game/scripts/works_panel.gd:126` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.carbon_disulfide` | 二硫化炭素 %s kg/日 | `game/scripts/works_panel.gd:126`<br>`game/scripts/works_panel.gd:2738` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.rayon_fiber` | レーヨンの糸 %s kg/日 | `game/scripts/works_panel.gd:126` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.cellophane` | セロハン %s kg/日 | `game/scripts/works_panel.gd:126` | 表示文（`crude_names`） | `%s` |
| `works.cellulose.row.electric` | 電力 %s kWh/日 | `game/scripts/works_panel.gd:2747` | 表示文（`cellulose_lines`） | `%s` |
| `works.cellulose.row.recovery` | 銅の回収 %s %%・アンモニアの回収 %s %% | `game/scripts/works_panel.gd:2750` | 表示文（`cellulose_lines`） | `%s`, `%%`, `%s`, `%%` |
| `works.cellulose.note_cs2` | 二硫化炭素は燃えやすく（引火点 −30 ℃、100 ℃ で自然に燃える）、蒸気は空気より重く、神経に毒です。 | `game/scripts/works_panel.gd:127`<br>`game/scripts/works_panel.gd:127`<br>`game/scripts/works_panel.gd:962` | 表示文（`crude_names`） | なし |
| `works.cellulose.note_cupra` | 銅とアンモニアの回収は、回収の槽と洗いの温度で決まります。 | `game/scripts/works_panel.gd:127` | 表示文（`crude_names`） | なし |
| `works.cellulose.note_provisional` | 工場の人数・建設費・熱・水・商人の薬品代は暫定の値です。 | `game/scripts/works_panel.gd:127`<br>`game/scripts/works_panel.gd:127`<br>`game/scripts/works_panel.gd:127`<br>`game/scripts/works_panel.gd:127` | 表示文（`crude_names`） | なし |
| `works.item.unbleached_pulp` | 未晒しのパルプ | `game/scripts/rayon_view.gd:29`<br>`game/scripts/rayon_view.gd:44`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.dissolving_pulp` | 溶解用のパルプ | `game/scripts/rayon_view.gd:27`<br>`game/scripts/rayon_view.gd:30`<br>`game/scripts/rayon_view.gd:45`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.carbon_disulfide` | 二硫化炭素 | `game/scripts/rayon_view.gd:28`<br>`game/scripts/rayon_view.gd:43`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.item.rayon_fiber` | レーヨンの糸 | `game/scripts/location_study.gd:2073`<br>`game/scripts/rayon_view.gd:35`<br>`game/scripts/rayon_view.gd:50`<br>`game/scripts/works_panel.gd:25` | 表示文（`_material_name`） | なし |
| `works.item.cellophane` | セロハン | `game/scripts/rayon_view.gd:36`<br>`game/scripts/rayon_view.gd:51`<br>`game/scripts/works_panel.gd:25` | 表示文 | なし |
| `works.market_item.rayon_fiber` | 再生セルロースの繊維 | `game/scripts/regional_inventory.gd:16` | 表示文 | なし |
| `works.market_item.cellophane` | セロハン | `game/scripts/regional_inventory.gd:17` | 表示文 | なし |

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
| `RUST_CHALLENGE_ERROR_SEED` | 課題を始められませんでした。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:249` | 操作・読込が受け付けられないときのエラー表示（`start`） | なし |
| `RUST_CHALLENGE_ERROR_CLAIM_ID` | 提出する主張を選べませんでした。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:299` | 操作・読込が受け付けられないときのエラー表示（`submit_with_notebook`） | なし |
| `RUST_CHALLENGE_ERROR_CLAIM_INPUT` | 提出する主張の指定が正しくありません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:307` | 操作・読込が受け付けられないときのエラー表示（`submit_with_notebook`） | なし |
| `RUST_CHALLENGE_ERROR_INSPECTION_MISSING` | 依頼主の品質検査が見つかりません。 | 研究ノート<br>研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:337`<br>`crates/chemifacta-godot/src/notebook_session.rs:262` | 操作・読込が受け付けられないときのエラー表示（`record_inspection`） | なし |
| `RUST_CHALLENGE_ERROR_NOT_STARTED` | 研究課題を先に開始してください。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:385` | 操作・読込が受け付けられないときのエラー表示（`session`） | なし |
| `RUST_CHALLENGE_ERROR_VESSEL_MISSING` | 提出する容器が見つかりません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:397` | 操作・読込が受け付けられないときのエラー表示（`target`） | なし |
| `RUST_CHALLENGE_ERROR_LIMIT` | 提出の記録が上限に達したため、これ以上提出できません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:403` | 操作・読込が受け付けられないときのエラー表示（`limit`） | なし |
| `RUST_CHALLENGE_FAILURE_MASS` | 量が足りません。依頼主の測定では {} kg（誤差 ±{} kg）、必要なのは {} kg 以上です。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:205` | Rust から返る表示文（`failure_messages`） | `{}`, `{}`, `{}` ← `report.mass_kg.value.to_string()`, `report.mass_kg.maximum_error.to_string()`, `conditions.minimum_mass_kg.to_string()` |
| `RUST_CHALLENGE_FAILURE_PURITY` | {} の純度が足りません。依頼主の測定では {:.1}%（誤差 ±{:.1}%）、必要なのは {:.1}% 以上です。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:213` | Rust から返る表示文（`failure_messages`） | `{}`, `{:.1}`, `{:.1}`, `{:.1}` ← `report.component.clone()`, `percent(report.nacl_mass_fraction.value)`, `percent(report.nacl_mass_fraction.maximum_error)`, `percent(conditions.minimum_nacl_mass_fraction)` |
| `RUST_CHALLENGE_ERROR_REPLAY` | 課題の記録が現在のデータと一致しません。現在の課題はそのままです。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:409` | 操作・読込が受け付けられないときのエラー表示（`replay`） | なし |
| `RUST_CHALLENGE_ERROR_WET_SAMPLE` | 提出物に水分・液体・気体が残っています。乾燥させてから提出してください。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:420` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_CHALLENGE_ERROR_EMPTY_SAMPLE` | 容器に提出できる乾燥試料がありません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:424` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_CHALLENGE_ERROR_EVIDENCE` | 主張の裏づけにする研究ノートの記録に問題があります。主張と記録の対応を見直してください。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:428` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_CHALLENGE_ERROR_MODEL` | この試料と課題の条件では、検査を行えません。 | 研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:432` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |

## RUST_COMMON

Rust アダプタ（`crates/chemifacta-godot`）の「共通」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_COMMON_ERROR_INPUT` | この操作は受け付けられませんでした。入力した値を見直してください。 | アンモニア回収パネル・研究ノート・立地の比較<br>サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>地域・地図（調査）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/background.rs:271`<br>`crates/chemifacta-godot/src/background.rs:279`<br>`crates/chemifacta-godot/src/background.rs:285`<br>`crates/chemifacta-godot/src/background.rs:290`<br>`crates/chemifacta-godot/src/background.rs:298`<br>`crates/chemifacta-godot/src/background.rs:303`<br>`crates/chemifacta-godot/src/cellulose_lab_session.rs:1293`<br>`crates/chemifacta-godot/src/cellulose_lab_session.rs:1302`<br>`crates/chemifacta-godot/src/ceramics_session.rs:1252`<br>`crates/chemifacta-godot/src/ceramics_session.rs:1256`<br>`crates/chemifacta-godot/src/chlor_alkali_session.rs:1248`<br>`crates/chemifacta-godot/src/chlor_alkali_session.rs:1257`<br>`crates/chemifacta-godot/src/dyeing_session.rs:969`<br>`crates/chemifacta-godot/src/dyeing_session.rs:978`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:72`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:109`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:127`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:180`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:190`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:771`<br>`crates/chemifacta-godot/src/economy_session/background.rs:382`<br>`crates/chemifacta-godot/src/economy_session/background.rs:389`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:99`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:128`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:154`<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:164`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:43`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:74`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:81`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:87`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:93`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:99`<br>`crates/chemifacta-godot/src/economy_session/purification.rs:163`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:344`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:734`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:1343`<br>`crates/chemifacta-godot/src/economy_session/research.rs:159`<br>`crates/chemifacta-godot/src/economy_session/salt.rs:33`<br>`crates/chemifacta-godot/src/economy_session/salt.rs:56`<br>`crates/chemifacta-godot/src/economy_session/transport.rs:68`<br>`crates/chemifacta-godot/src/economy_session.rs:172`<br>`crates/chemifacta-godot/src/economy_session.rs:312`<br>`crates/chemifacta-godot/src/economy_session.rs:326`<br>`crates/chemifacta-godot/src/economy_session.rs:336`<br>`crates/chemifacta-godot/src/economy_session.rs:987`<br>`crates/chemifacta-godot/src/economy_session.rs:1011`<br>`crates/chemifacta-godot/src/economy_session.rs:1376`<br>`crates/chemifacta-godot/src/economy_session.rs:1581`<br>`crates/chemifacta-godot/src/economy_session.rs:1599`<br>`crates/chemifacta-godot/src/economy_session.rs:1627`<br>`crates/chemifacta-godot/src/economy_session.rs:1656`<br>`crates/chemifacta-godot/src/economy_session.rs:2276`<br>`crates/chemifacta-godot/src/economy_session.rs:2278`<br>`crates/chemifacta-godot/src/economy_session.rs:2294`<br>`crates/chemifacta-godot/src/economy_session.rs:2308`<br>`crates/chemifacta-godot/src/economy_session.rs:2324`<br>`crates/chemifacta-godot/src/economy_session.rs:2354`<br>`crates/chemifacta-godot/src/economy_session.rs:2394`<br>`crates/chemifacta-godot/src/economy_session.rs:2404`<br>`crates/chemifacta-godot/src/economy_session.rs:2627`<br>`crates/chemifacta-godot/src/economy_session.rs:2888`<br>`crates/chemifacta-godot/src/economy_session.rs:2893`<br>`crates/chemifacta-godot/src/economy_session.rs:3088`<br>`crates/chemifacta-godot/src/elec_session.rs:1143`<br>`crates/chemifacta-godot/src/elec_session.rs:1152`<br>`crates/chemifacta-godot/src/fertilizer_session.rs:1908`<br>`crates/chemifacta-godot/src/fertilizer_session.rs:1912`<br>`crates/chemifacta-godot/src/high_pressure_session.rs:1574`<br>`crates/chemifacta-godot/src/high_pressure_session.rs:1583`<br>`crates/chemifacta-godot/src/metallurgy_session.rs:1395`<br>`crates/chemifacta-godot/src/metallurgy_session.rs:1401`<br>`crates/chemifacta-godot/src/nitric_session.rs:889`<br>`crates/chemifacta-godot/src/nitric_session.rs:898`<br>`crates/chemifacta-godot/src/organic_session.rs:1075`<br>`crates/chemifacta-godot/src/organic_session.rs:1084`<br>`crates/chemifacta-godot/src/petroleum_lab_session.rs:1059`<br>`crates/chemifacta-godot/src/petroleum_lab_session.rs:1068`<br>`crates/chemifacta-godot/src/planet_view.rs:230`<br>`crates/chemifacta-godot/src/planet_view.rs:247`<br>`crates/chemifacta-godot/src/preheater_session.rs:799`<br>`crates/chemifacta-godot/src/preheater_session.rs:1131`<br>`crates/chemifacta-godot/src/preheater_session.rs:1136`<br>`crates/chemifacta-godot/src/recovery_session.rs:515`<br>`crates/chemifacta-godot/src/recovery_session.rs:867`<br>`crates/chemifacta-godot/src/regional_view.rs:876`<br>`crates/chemifacta-godot/src/resin_lab_session.rs:1146`<br>`crates/chemifacta-godot/src/resin_lab_session.rs:1155`<br>`crates/chemifacta-godot/src/rubber_lab_session.rs:848`<br>`crates/chemifacta-godot/src/rubber_lab_session.rs:857`<br>`crates/chemifacta-godot/src/soap_session.rs:1003`<br>`crates/chemifacta-godot/src/soap_session.rs:1019`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:501`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:949`<br>`crates/chemifacta-godot/src/world_session.rs:483` | 操作・読込が受け付けられないときのエラー表示（`read`） | なし |
| `RUST_COMMON_ERROR_SAVE_VERSION` | この保存データは、このバージョンでは開けません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/background.rs:76`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:117`<br>`crates/chemifacta-godot/src/economy_session.rs:303`<br>`crates/chemifacta-godot/src/economy_session.rs:978`<br>`crates/chemifacta-godot/src/economy_session.rs:1535`<br>`crates/chemifacta-godot/src/economy_session.rs:1576`<br>`crates/chemifacta-godot/src/economy_session.rs:1703`<br>`crates/chemifacta-godot/src/economy_session.rs:1886`<br>`crates/chemifacta-godot/src/economy_session.rs:1960`<br>`crates/chemifacta-godot/src/economy_session.rs:1968`<br>`crates/chemifacta-godot/src/economy_session.rs:2672` | 操作・読込が受け付けられないときのエラー表示（`day_inputs`） | なし |
| `RUST_COMMON_ERROR_SAVE_LIMIT` | 保存サイズの上限を超えています。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/research.rs:99`<br>`crates/chemifacta-godot/src/economy_session/research.rs:130`<br>`crates/chemifacta-godot/src/economy_session.rs:1725` | 操作・読込が受け付けられないときのエラー表示（`parse_exports`） | なし |
| `RUST_COMMON_ERROR_DATA` | データに問題が見つかりました。直前の保存から再開してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>研究ノート<br>立地の比較<br>`crates/chemifacta-godot/src/economy_session/background.rs:182`<br>`crates/chemifacta-godot/src/economy_session/background.rs:588`<br>`crates/chemifacta-godot/src/economy_session/regions.rs:34`<br>`crates/chemifacta-godot/src/economy_session/research.rs:23`<br>`crates/chemifacta-godot/src/economy_session/research.rs:52`<br>`crates/chemifacta-godot/src/economy_session/research.rs:62`<br>`crates/chemifacta-godot/src/economy_session/research.rs:144`<br>`crates/chemifacta-godot/src/economy_session/research.rs:195`<br>`crates/chemifacta-godot/src/economy_session/research.rs:228`<br>`crates/chemifacta-godot/src/economy_session/research.rs:362`<br>`crates/chemifacta-godot/src/economy_session/research.rs:388`<br>`crates/chemifacta-godot/src/economy_session/research.rs:420`<br>`crates/chemifacta-godot/src/economy_session/research.rs:457`<br>`crates/chemifacta-godot/src/economy_session/research.rs:489`<br>`crates/chemifacta-godot/src/economy_session/research.rs:522`<br>`crates/chemifacta-godot/src/economy_session/research.rs:535`<br>`crates/chemifacta-godot/src/economy_session/research.rs:562`<br>`crates/chemifacta-godot/src/economy_session/research.rs:587`<br>`crates/chemifacta-godot/src/economy_session/research.rs:707`<br>`crates/chemifacta-godot/src/economy_session/research.rs:728`<br>`crates/chemifacta-godot/src/economy_session/research.rs:749`<br>`crates/chemifacta-godot/src/economy_session/transport.rs:161`<br>`crates/chemifacta-godot/src/economy_session.rs:2119`<br>`crates/chemifacta-godot/src/economy_session.rs:2697`<br>`crates/chemifacta-godot/src/economy_session.rs:2827`<br>`crates/chemifacta-godot/src/economy_session.rs:2857`<br>`crates/chemifacta-godot/src/industry_session.rs:1827`<br>`crates/chemifacta-godot/src/notebook_session.rs:186`<br>`crates/chemifacta-godot/src/world_session.rs:1061`<br>`game/scripts/mine_panel.gd:216`<br>`game/scripts/petroleum_panel.gd:32`<br>`game/scripts/petroleum_panel.gd:32`<br>`game/scripts/works_panel.gd:1365` | 操作・読込が受け付けられないときのエラー表示（`compute_day`） | なし |

## RUST_ECONOMY

Rust アダプタ（`crates/chemifacta-godot`）の「サンドボックスの経済」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_ECONOMY_RECOVERY_HISTORY` | 実績の回収率 {:.2}%（第 {} 日〜第 {} 日） | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:148`<br>`crates/chemifacta-godot/src/economy_session.rs:3442`<br>`crates/chemifacta-godot/src/translation.rs:361`<br>`crates/chemifacta-godot/src/translation.rs:365` | 工場の回収率の実績（`view`） | `{:.2}`, `{}`, `{}` ← `format!("{:.2}", self.recovery.value*100.0)`, `format!("{}", self.day)`, `format!("{}", self.day)` |
| `RUST_ECONOMY_LIMESTONE_HISTORY` | 実績の石灰石 {:.1} kg/t（第 {} 日〜第 {} 日） | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/limestone.rs:79`<br>`crates/chemifacta-godot/src/economy_session.rs:3465` | Rust から返る表示文（`view`） | `{:.1}`, `{}`, `{}` ← `format!("{:.1}", self.limestone.value)`, `format!("{}", self.day)`, `format!("{}", self.day)` |
| `RUST_ECONOMY_ERROR_WAREHOUSE_SAVE` | 倉庫の保存データに問題があります。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:346` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_ECONOMY_ERROR_LOGISTICS_DAY` | 経済と物流の保存データで、日付が合っていません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/background.rs:404`<br>`crates/chemifacta-godot/src/economy_session.rs:358`<br>`crates/chemifacta-godot/src/economy_session.rs:371` | 操作・読込が受け付けられないときのエラー表示（`compute_day`） | なし |
| `RUST_ECONOMY_ERROR_ORDER` | 品目・数量・発注の状態を確かめてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:606`<br>`crates/chemifacta-godot/src/economy_session.rs:2601`<br>`crates/chemifacta-godot/src/economy_session.rs:2668` | 操作・読込が受け付けられないときのエラー表示（`submit_order`） | なし |
| `RUST_ECONOMY_ERROR_DELIVERY_VESSEL` | 納品できる容器がありません。実験台か倉庫に品物を用意してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:610`<br>`crates/chemifacta-godot/src/economy_session.rs:647`<br>`crates/chemifacta-godot/src/economy_session.rs:2662` | 操作・読込が受け付けられないときのエラー表示（`submit_order`） | なし |
| `RUST_ECONOMY_ERROR_LAB_CONNECTION` | 実験台に接続できません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>実験台<br>`crates/chemifacta-godot/src/economy_session/research.rs:252`<br>`crates/chemifacta-godot/src/economy_session.rs:637`<br>`crates/chemifacta-godot/src/economy_session.rs:641`<br>`crates/chemifacta-godot/src/economy_session.rs:699`<br>`crates/chemifacta-godot/src/lab_session.rs:516` | 操作・読込が受け付けられないときのエラー表示（`research_deposit`） | なし |
| `RUST_ECONOMY_ERROR_OPERATION` | この操作はいまはできません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/transport.rs:80`<br>`crates/chemifacta-godot/src/economy_session/transport.rs:448`<br>`crates/chemifacta-godot/src/economy_session.rs:694`<br>`crates/chemifacta-godot/src/economy_session.rs:2670` | 操作・読込が受け付けられないときのエラー表示（`line_cargo`） | なし |
| `RUST_ECONOMY_ERROR_PROCEDURE` | この手順は実行できません。手順を確かめてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/research.rs:207`<br>`crates/chemifacta-godot/src/economy_session/research.rs:210`<br>`crates/chemifacta-godot/src/economy_session.rs:726`<br>`crates/chemifacta-godot/src/economy_session.rs:729`<br>`crates/chemifacta-godot/src/economy_session.rs:2669` | 操作・読込が受け付けられないときのエラー表示（`parse_draft`） | なし |
| `RUST_ECONOMY_ERROR_SCALE` | この規模の設備は建てられません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:766`<br>`crates/chemifacta-godot/src/economy_session.rs:2675` | 操作・読込が受け付けられないときのエラー表示（`charge_construction`） | なし |
| `RUST_ECONOMY_ERROR_DRY_PRODUCT` | 条件に合う品がありません。乾いた結晶を倉庫か容器に用意してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:109`<br>`crates/chemifacta-godot/src/economy_session.rs:1592`<br>`crates/chemifacta-godot/src/economy_session.rs:1620`<br>`crates/chemifacta-godot/src/economy_session.rs:1648`<br>`crates/chemifacta-godot/src/economy_session.rs:2663`<br>`crates/chemifacta-godot/src/economy_session.rs:3100`<br>`crates/chemifacta-godot/src/planet_view.rs:249` | 操作・読込が受け付けられないときのエラー表示（`check_remote_market_component`） | なし |
| `RUST_ECONOMY_ERROR_SAVE_FORMAT` | 経済の保存データに問題があります。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:1728` | 操作・読込が受け付けられないときのエラー表示（`restore_json`） | なし |
| `RUST_ECONOMY_ERROR_NOT_STARTED` | タイトル画面の「はじめから」で研究機関を立ち上げてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:1769`<br>`crates/chemifacta-godot/src/economy_session.rs:1774`<br>`crates/chemifacta-godot/src/economy_session.rs:2655`<br>`crates/chemifacta-godot/src/planet_view.rs:246` | 操作・読込が受け付けられないときのエラー表示（`live`） | なし |
| `RUST_ECONOMY_ERROR_ROAD_CONNECTION` | この場所は道路につながっていません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2436`<br>`crates/chemifacta-godot/src/economy_session.rs:2659` | 操作・読込が受け付けられないときのエラー表示（`transport_quote`） | なし |
| `RUST_ECONOMY_ERROR_SALE_QUANTITY` | 売る量を、在庫の範囲で指定してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2442`<br>`crates/chemifacta-godot/src/economy_session.rs:2667` | 操作・読込が受け付けられないときのエラー表示（`transport_quote`） | なし |
| `RUST_ECONOMY_ERROR_MARKET_ROAD` | 市場まで品物を運ぶ道がありません。馬車軌道でつなぐか、道の通じている場所に建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2454`<br>`crates/chemifacta-godot/src/economy_session.rs:2657`<br>`crates/chemifacta-godot/src/economy_session.rs:3080` | 操作・読込が受け付けられないときのエラー表示（`transport_quote`） | なし |
| `RUST_ECONOMY_ERROR_WAREHOUSE_FULL` | 倉庫に入りきりません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2466`<br>`crates/chemifacta-godot/src/economy_session.rs:2673` | 操作・読込が受け付けられないときのエラー表示（`merge`） | なし |
| `RUST_ECONOMY_ERROR_REAGENT_EMPTY` | この試薬は残っていません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2495`<br>`crates/chemifacta-godot/src/economy_session.rs:2665` | 操作・読込が受け付けられないときのエラー表示（`charge_reagents`） | なし |
| `RUST_ECONOMY_ERROR_REAGENT_QUANTITY` | 使う量を、残量の範囲で指定してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2533`<br>`crates/chemifacta-godot/src/economy_session.rs:2666` | 操作・読込が受け付けられないときのエラー表示（`charge_reagents`） | なし |
| `RUST_ECONOMY_ERROR_EQUIPMENT_LIMIT` | これ以上の設備は置けません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2546`<br>`crates/chemifacta-godot/src/economy_session.rs:2674` | 操作・読込が受け付けられないときのエラー表示（`equipment_change_cost`） | なし |
| `RUST_ECONOMY_ERROR_EXPORT_CAPACITY` | 輸出商はこれ以上買い取れません（今月の上限 {monthly_cap_kg} kg）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2573`<br>`crates/chemifacta-godot/src/economy_session.rs:2686` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `{monthly_cap_kg}` ← `crate::translation::mass_number(monthly_cap_kg)` |
| `RUST_ECONOMY_ERROR_CHEMICAL_OUTSIDE_CAP` | 外からの {s} は、今年の上限に達しました。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2587` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `{s}` ← `label` |
| `RUST_ECONOMY_ERROR_EXPORT_NOT_BOUGHT` | %s の輸出商は %s を買い取りません。港までの運賃が、遠くの市場での値段を上回るためです。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2570`<br>`crates/chemifacta-godot/src/economy_session.rs:2636`<br>`crates/chemifacta-godot/src/economy_session.rs:2680`<br>`game/scripts/regional_inventory.gd:1608` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `%s`, `%s` |
| `RUST_ECONOMY_ERROR_FUNDS` | 資金が足りません（必要 {} 銀 ／ 現在 {} 銀）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2595`<br>`crates/chemifacta-godot/src/economy_session.rs:2684`<br>`crates/chemifacta-godot/src/economy_session.rs:3878`<br>`crates/chemifacta-godot/src/planet_view.rs:255`<br>`crates/chemifacta-godot/src/translation.rs:321`<br>`crates/chemifacta-godot/src/translation.rs:323` | 操作・読込が受け付けられないときのエラー表示（`econ_error`） | `{}`, `{}` ← `grouped_money(required).to_string()`, `grouped_money(available).to_string()` |
| `RUST_ECONOMY_ERROR_CITY_MISSING` | この地域には取引できる都市がありません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2656`<br>`crates/chemifacta-godot/src/world_session.rs:1245` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_TRANSPORT_ROAD` | 運ぶ道がありません。道路をつないでください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2658`<br>`crates/chemifacta-godot/src/world_session.rs:1254` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_FACILITY_MISSING` | 施設がまだありません。「施設」の画面で建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2660`<br>`crates/chemifacta-godot/src/world_session.rs:1238` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_ORDER_LOAD` | この発注の状態を読み込めませんでした。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2671` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_ECONOMY_ERROR_MISSING_SOURCE` | この場所では {s} の調達先が見つかっていません。地図で調査してから建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2689`<br>`crates/chemifacta-godot/src/economy_session.rs:2840`<br>`crates/chemifacta-godot/src/planet_view.rs:257` | 操作・読込が受け付けられないときのエラー表示（`response`） | `{s}` |
| `RUST_ECONOMY_LOAN_INSUFFICIENT_FUNDS` | 返済に必要な資金が足りません（必要 {} 銀 ／ 現在 {} 銀）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2708` | Rust から返る表示文（`repayment_message`） | `{}`, `{}` ← `chemifacta_economy::format_silver(report.required)`, `chemifacta_economy::format_silver(report.available)` |
| `RUST_ECONOMY_ERROR_INSTITUTION_NAME` | 名前は 1〜20 文字で入力してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:520`<br>`game/scripts/ledger.gd:119`<br>`game/scripts/ledger.gd:154`<br>`game/scripts/title.gd:80` | 操作・読込が受け付けられないときのエラー表示（`set_institution_name`） | なし |
| `RUST_ECONOMY_ERROR_ADVANCING` | 日を進めている間は、この操作はできません。 | `crates/chemifacta-godot/src/economy_session/background.rs:61`<br>`crates/chemifacta-godot/src/economy_session/mines.rs:756`<br>`game/scripts/sandbox_workspace.gd:261`<br>`game/scripts/sandbox_workspace.gd:268` | 操作・読込が受け付けられないときのエラー表示（`refuse_while_busy`） | なし |

## RUST_ENVIRONMENT

Rust アダプタ（`crates/chemifacta-godot`）の「環境」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_ENVIRONMENT_PH_UNAVAILABLE` | pH は推定できません（この水は、簡略化した計算の対象外です） | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:823` | pH を出せない理由（`environment_view`） | なし |

## RUST_INDUSTRY

Rust アダプタ（`crates/chemifacta-godot`）の「立地の比較」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_INDUSTRY_ROUTE_SULFATE` | 硫酸塩法 | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1744`<br>`crates/chemifacta-godot/src/industry_session.rs:3137`<br>`crates/chemifacta-godot/src/regional_view.rs:412` | 製法の名前（`route_label`） | なし |
| `RUST_INDUSTRY_ROUTE_AMMONIA` | アンモニア法 | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1745`<br>`crates/chemifacta-godot/src/industry_session.rs:3138`<br>`crates/chemifacta-godot/src/regional_view.rs:413` | 製法の名前（`route_label`） | なし |
| `RUST_INDUSTRY_ROUTE_LEAD_CHAMBER` | 鉛室法 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:416`<br>`game/scripts/location_map.gd:149`<br>`game/scripts/location_study.gd:2018`<br>`game/scripts/region_world.gd:357`<br>`game/scripts/regional_inventory.gd:1802` | 製法の名前（`method_name`） | なし |
| `RUST_INDUSTRY_ROUTE_SALTWORKS` | 製塩所 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:419`<br>`game/scripts/location_map.gd:149`<br>`game/scripts/location_study.gd:1997`<br>`game/scripts/region_world.gd:357`<br>`game/scripts/regional_inventory.gd:1801` | 製法の名前（`method_name`） | なし |
| `RUST_INDUSTRY_ERROR_RECOVERY` | アンモニアの回収率は 0〜100% の範囲で指定してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:78` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_ROUTE` | 製法を選び直してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:82` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_ACID` | 硫酸の入手方法を選び直してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:86` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_DISPOSAL` | 処分先を選び直してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:90` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_ERROR_AMMONIA_PRICE` | アンモニアの単価は 0〜10億の範囲で指定してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:94` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_INDUSTRY_NOTE_CANDIDATE_COMPARISON` | ここに挙げた候補地どうしの比較です。地域のすべての場所を調べたものではありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:466` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_PROVISIONAL_ECONOMY` | 価格と道路は、比較のために現在の状態で固定しています。建設費・需給・在庫の変化は含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:467` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_REFINING_BOUNDARY` | 原料の精製は比較に含めていません。分析値は、供給できるかの判定にだけ使います。実際の品位による採掘・精製費も含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:468` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_DISPOSAL_BOUNDARY` | 敷地内での処分は、すべての候補で同じ単価として扱います。処分の容量と排水の環境への影響は含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:469` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_EMISSIONS_BOUNDARY` | 二酸化炭素（CO2）は工程からの排出量です。輸送の排出係数がないため、輸送で出る分は含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:470` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_NOTE_ACID_APPROXIMATION` | 現地での硫酸製造は、原料が完全に反応するものとして大まかに見積もっています。排熱の利用による燃料・費用の減りは含めていません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:471` | 画面の注記（モデルの前提・制約）（`evaluate_at`） | なし |
| `RUST_INDUSTRY_ERROR_CANDIDATES_MISSING` | 比べられる候補地がありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:535` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_ERROR_SHORE_MISSING` | 湖岸が見つかりません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:555`<br>`crates/chemifacta-godot/src/industry_session.rs:569` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_ERROR_PATH_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:726` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_ERROR_WATER_PATH` | 取水の管を引けません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:814` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_INDUSTRY_TOPOLOGY_SOURCE` | 比較のために仮に引いた道路です。公開されている地形・湖岸・都市・河川にもとづきます。資源への支線は、調査報告のある地点にだけ引いています。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:912` | 地図の出典（`map_view`） | なし |
| `RUST_INDUSTRY_ERROR_QUOTE_MISSING` | 輸送費の見積りがありません。 | 立地の比較<br>`crates/chemifacta-godot/src/economy_session/acid.rs:570`<br>`crates/chemifacta-godot/src/economy_session/salt.rs:112`<br>`crates/chemifacta-godot/src/industry_session.rs:1432` | 操作・読込が受け付けられないときのエラー表示（`compare_lead_chamber_sites_in`） | なし |
| `RUST_INDUSTRY_ERROR_LINK_MISSING` | 輸送の経路がありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1453` | 操作・読込が受け付けられないときのエラー表示（`route_points`） | なし |
| `RUST_INDUSTRY_ERROR_LINK_DIRECTION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1457` | 操作・読込が受け付けられないときのエラー表示（`route_points`） | なし |
| `RUST_INDUSTRY_ERROR_SOURCE_MISSING` | 輸送の出発地がありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:860`<br>`crates/chemifacta-godot/src/industry_session.rs:1476` | 操作・読込が受け付けられないときのエラー表示（`routed_over`） | なし |
| `RUST_INDUSTRY_COMPARISON_UNAVAILABLE` | 調べたの供給元につながる輸送経路が足りず、回収前後の最安案を比べられません。調べていない供給元は使いません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1564` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_COMPARISON_RECOVERY` | アンモニアの回収率（あなたの記録からの推定）：研究前 {} ／ 研究後 {}。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1514`<br>`crates/chemifacta-godot/src/industry_session.rs:3275`<br>`crates/chemifacta-godot/src/industry_session.rs:3967` | 比較結果の説明文（`recovery_sentence`） | `{}`, `{}` ← `before`, `after` |
| `RUST_INDUSTRY_SOLVAY_UNESTIMATED` | アンモニア法の費用は、この条件の回収率を測るまで見積もれません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1524`<br>`crates/chemifacta-godot/src/industry_session.rs:3195`<br>`crates/chemifacta-godot/src/industry_session.rs:3889`<br>`crates/chemifacta-godot/src/industry_session.rs:4279` | Rust から返る表示文（`unestimated_sentences`） | なし |
| `RUST_INDUSTRY_SOLVAY_LIMESTONE_UNESTIMATED` | アンモニア法の費用は、この構成の石灰石の量を測るまで見積もれません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1525`<br>`crates/chemifacta-godot/src/industry_session.rs:3196`<br>`crates/chemifacta-godot/src/industry_session.rs:4281` | Rust から返る表示文（`unestimated_sentences`） | なし |
| `RUST_INDUSTRY_SOLVAY_BRINE_UNESTIMATED` | アンモニア法の費用は、原料の鹹水を分析するまで見積もれません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1526`<br>`crates/chemifacta-godot/src/industry_session.rs:4563` | Rust から返る表示文（`unestimated_sentences`） | なし |
| `RUST_INDUSTRY_RECOVERY_ESTIMATE_VALUE` | {:.2}%（±{:.2}%） | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1493`<br>`crates/chemifacta-godot/src/industry_session.rs:3312`<br>`crates/chemifacta-godot/src/industry_session.rs:4046`<br>`crates/chemifacta-godot/src/industry_session.rs:4159` | Rust から返る表示文（`recorded_recovery_text`） | `{:.2}`, `{:.2}` ← `format!("{:.2}", fraction * 100.0)`, `crate::translation::uncertainty_number(uncertainty * 100.0)` |
| `RUST_INDUSTRY_RECOVERY_UNMEASURED` | まだ測っていません | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1510`<br>`crates/chemifacta-godot/src/industry_session.rs:3279`<br>`crates/chemifacta-godot/src/industry_session.rs:3961` | Rust から返る表示文（`recovery_sentence`） | なし |
| `RUST_INDUSTRY_COMPARISON_SUMMARY` | 最安案は {}・{}（候補 {}）→ {}・{}（候補 {}）。費用 {} → {} 銀/t。燃料 {:.3} → {:.3} GJ/t。補給アンモニアの購入費 {} → {} 銀/t。{} | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1598`<br>`crates/chemifacta-godot/src/industry_session.rs:3188` | 比較結果の説明文（`explain_all`） | `{}`, `{}`, `{}`, `{}`, `{}`, `{}`, `{}`, `{}`, `{:.3}`, `{:.3}`, `{}`, `{}`, `{}` ← `route_label(a.route).to_string()`, `acid_label(a.acid_supply).to_string()`, `format!("{}", a.site.0)`, `route_label(b.route).to_string()`, `acid_label(b.acid_supply).to_string()`, `format!("{}", b.site.0)`, `grouped_money(format!("{:.0}", a.total_cost_per_t)).to_string()`, `grouped_money(format!("{:.0}", b.total_cost_per_t)).to_string()`, `format!("{:.3}", a.fuel_energy_gj_per_t)`, `format!("{:.3}", b.fuel_energy_gj_per_t)`, `grouped_money(format!("{:.0}", a.costs["makeup:ammonia"])).to_string()`, `grouped_money(format!("{:.0}", b.costs["makeup:ammonia"])).to_string()`, `(if a.site == b.site { crate::translation::source("RUST_INDUSTRY_COMPARISON_NO_RELOCATION") } else { crate::translation::source("RUST_INDUSTRY_COMPARISON_RELOCATION") }) .to_string()` |
| `RUST_INDUSTRY_COMPARISON_NO_RELOCATION` | この条件では、最安の候補地は変わりません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1627` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_COMPARISON_RELOCATION` | この条件では、最安の候補地が変わります。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1629` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_FLOW_NONE` | 搬入なし（0 kg/t、輸送費 0 銀/t） | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1646` | 比較結果の説明文（物質ごとの行）（`explain_all`） | なし |
| `RUST_INDUSTRY_FLOW_SUMMARY` | {:.3} kg/t・実際の経路 {:.3} km・輸送費 {} 銀/t | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1649`<br>`crates/chemifacta-godot/src/industry_session.rs:3130` | 比較結果の説明文（物質ごとの行）（`explain_all`） | `{:.3}`, `{:.3}`, `{}` ← `format!("{:.3}", t.demand.mass_kg_per_t)`, `format!("{:.3}", t.distance_km)`, `grouped_money(format!("{:.0}", t.cost_per_t)).to_string()` |
| `RUST_INDUSTRY_FREIGHT_TOTAL` | <br>輸送費の合計は {} → {} 銀/t。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1687` | 比較結果の説明文（輸送費）（`explain_all`） | `{}`, `{}` ← `grouped_money(format!("{freight_before:.0}")).to_string()`, `grouped_money(format!("{freight_after:.0}")).to_string()` |
| `RUST_INDUSTRY_FREIGHT_TRADEOFF` | 代わりに、{}の輸送費は増えます。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1701` | 比較結果の説明文（輸送費）（`explain_all`） | `{}` ← `increased .join(crate::translation::source("RUST_INDUSTRY_LIST_SEPARATOR")) .to_string()` |
| `RUST_INDUSTRY_COMPARISON_BASIS` | 原料・湿った廃棄物・製品の量と、実際の経路、購入・処分の単価から合算しています。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1710` | 比較結果の説明文（`explain_all`） | なし |
| `RUST_INDUSTRY_ACID_PURCHASED` | 購入硫酸 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1750`<br>`crates/chemifacta-godot/src/industry_session.rs:1794` | 硫酸の供給方法の名前（`acid_label`） | なし |
| `RUST_INDUSTRY_ACID_ONSITE` | 現地製酸 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1751` | 硫酸の供給方法の名前（`acid_label`） | なし |
| `RUST_INDUSTRY_ACID_NONE` | 硫酸不要 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1752` | 硫酸の供給方法の名前（`acid_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_DRY_SALT` | 乾燥食塩 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1786` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_WET_BRINE` | 鹹水（水を含む全量） | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1787`<br>`crates/chemifacta-godot/src/industry_session.rs:3132` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_LIMESTONE` | 石灰石 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1788`<br>`crates/chemifacta-godot/src/industry_session.rs:3133` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_REDUCING_CARBON` | 還元炭素 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1790` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_FUEL_CARBON` | 燃料炭素 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1792` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_WATER` | 別途供給水 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1793` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_SULFUR` | 硫黄 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1795`<br>`crates/chemifacta-godot/src/industry_session.rs:3134` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_AMMONIA_MAKEUP` | アンモニア補給 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1796` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_CO2_MAKEUP` | 二酸化炭素補給 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1797` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_PRODUCT` | 製品出荷 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1798` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_SOLID_WASTE` | 固体残渣 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1799` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_LIQUID_WASTE` | 水を含む廃液 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1800` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_MATERIAL_RECOVERED_ACID` | 回収塩酸 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1802` | 物質の名前（`material_label`） | なし |
| `RUST_INDUSTRY_ERROR_NOT_STARTED` | 先に立地の比較を始めてください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1882`<br>`crates/chemifacta-godot/src/industry_session.rs:1891`<br>`crates/chemifacta-godot/src/industry_session.rs:2048` | 操作・読込が受け付けられないときのエラー表示（`state_mut`） | なし |
| `RUST_INDUSTRY_ERROR_OPTION_NAME` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2342` | 操作・読込が受け付けられないときのエラー表示（`parse_options`） | なし |
| `RUST_INDUSTRY_ERROR_OPTION_NUMBER` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2360` | 操作・読込が受け付けられないときのエラー表示（`parse_options`） | なし |
| `RUST_INDUSTRY_ERROR_OPTION_TYPE` | 条件「{key}」の値が正しくありません。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2367` | 操作・読込が受け付けられないときのエラー表示（`parse_options`） | `{key}` ← `key.to_string()` |
| `RUST_INDUSTRY_FLOW_COMPARISON` | <br>{}：{} → {}。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1663` | 比較結果の説明文（物質ごとの行）（`explain_all`） | `{}`, `{}`, `{}` ← `material_label(material).to_string()`, `describe(a).to_string()`, `describe(b).to_string()` |
| `RUST_INDUSTRY_LIST_SEPARATOR` | ・ | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1705` | 列挙の区切り（`explain_all`） | なし |
| `RUST_INDUSTRY_SALTWORKS_BRINE_UNESTIMATED` | 製塩所の費用は、原料の鹹水を分析するまで見積もれません。 | `crates/chemifacta-godot/src/economy_session/salt.rs:155`<br>`game/scripts/location_study.gd:1155`<br>`game/scripts/location_study.gd:1566`<br>`game/scripts/location_study.gd:1963` | Rust から返る表示文（`compare_saltworks_sites_in`） | なし |

## RUST_LAB

Rust アダプタ（`crates/chemifacta-godot`）の「実験台」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_LAB_ERROR_SCENARIO_MISSING` | 実験台がまだ用意されていません。 | 実験台<br>研究ノート<br>研究課題（塩湖の依頼）<br>`crates/chemifacta-godot/src/challenge_session.rs:391`<br>`crates/chemifacta-godot/src/lab_session.rs:779`<br>`crates/chemifacta-godot/src/notebook_session.rs:237`<br>`crates/chemifacta-godot/src/translation.rs:327`<br>`crates/chemifacta-godot/src/translation.rs:328`<br>`crates/chemifacta-godot/src/translation.rs:360` | 操作・読込が受け付けられないときのエラー表示（`lab`） | なし |
| `RUST_LAB_ERROR_ALREADY_DELIVERED` | この品はすでに納めたため、扱えません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>実験台<br>`crates/chemifacta-godot/src/economy_session.rs:2664`<br>`crates/chemifacta-godot/src/lab_session.rs:548` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_LAB_APPEARANCE_UNOBSERVED` | 未観察 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:261` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_TURBID` | 濁り・固体あり | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:267` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_SOLID` | 固体あり | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:272` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_NO_SOLID` | 目視できる固体なし | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:277` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_APPEARANCE_CHANGED` | 外観に変化 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:282` | 容器の外観（`player_state`） | なし |
| `RUST_LAB_INDICATOR_PHENOLPHTHALEIN` | フェノールフタレイン | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:327` | 指示薬の名前（`player_state`） | なし |
| `RUST_LAB_INDICATOR_METHYL_ORANGE` | メチルオレンジ | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:328` | 指示薬の名前（`player_state`） | なし |
| `RUST_LAB_ERROR_SCENARIO_SEED` | 実験台を準備できませんでした。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:470` | 操作・読込が受け付けられないときのエラー表示（`load_scenario`） | なし |
| `RUST_LAB_ERROR_RECORD_LIMIT` | 操作の記録が上限に達しました。実験を保存して、新しい実験を始めてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:525` | 操作・読込が受け付けられないときのエラー表示（`execute_json`） | なし |
| `RUST_LAB_ERROR_OPERATION_LENGTH` | 操作の入力が長すぎます。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:532` | 操作・読込が受け付けられないときのエラー表示（`execute_json`） | なし |
| `RUST_LAB_ERROR_OPERATION_INPUT` | この操作は受け付けられません。量や対象の指定を見直してください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:540` | 操作・読込が受け付けられないときのエラー表示（`execute_json`） | なし |
| `RUST_LAB_ERROR_FILE_LIMIT` | 記録ファイルが大きすぎます。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:579` | 操作・読込が受け付けられないときのエラー表示（`replay_record_json`） | なし |
| `RUST_LAB_ERROR_RECORD_JSON` | 記録ファイルを読み取れません。現在の実験はそのままです。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:587` | 操作・読込が受け付けられないときのエラー表示（`replay_record_json`） | なし |
| `RUST_LAB_ERROR_PROCEDURE_LIMIT` | 手順の操作数が上限を超えています。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:736` | 操作・読込が受け付けられないときのエラー表示（`replay_template_operations`） | なし |
| `RUST_LAB_ERROR_CAPACITY` | 容器の容量を超えます。加える体積または質量を減らしてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:792` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_TEMPERATURE_RANGE` | 温度が、この実験台で扱える範囲（15〜35 ℃）を外れます。出力か時間を減らしてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:796` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_TARGET_MISSING` | 選択した容器・器具が見つかりません。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:800` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_OPERATION_CONDITIONS` | この操作はできません。量は在庫の範囲で、出力は器具の上限以内にしてください。懸濁液は先に撹拌し、移す先には別の容器を選んでください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:804` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_REPLAY` | 記録が、現在の実験台の設定や計算結果と一致しません。現在の実験はそのままです。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:808` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_MODEL` | この条件は、手持ちの化学データの範囲外のため計算できません。条件を変えてください。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:810` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_ERROR_CONSERVATION` | 計算結果が保存則を満たさなかったため、操作を取り消しました。 | 実験台<br>`crates/chemifacta-godot/src/lab_session.rs:813` | 操作・読込が受け付けられないときのエラー表示（`lab_failure`） | なし |
| `RUST_LAB_SAMPLE_BRINE_B` | 塩湖の鹹水 B | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:113` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_C` | 塩湖の鹹水 C | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:117` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_D` | 塩湖の鹹水 D | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:121` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_E` | 塩湖の鹹水 E | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:125` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_F` | 塩湖の鹹水 F | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:129` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_G` | 塩湖の鹹水 G | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:133` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_H` | 塩湖の鹹水 H | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:137` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_I` | 塩湖の鹹水 I | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:141` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_J` | 塩湖の鹹水 J | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:145` | 試料の名前（`load`） | なし |
| `RUST_LAB_SAMPLE_BRINE_A` | 塩湖の鹹水 A | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:169` | 試料の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_BARIUM_CHLORIDE` | 塩化バリウム水溶液 ／ BaCl₂ | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:174`<br>`game/scripts/research_notebook.gd:1821`<br>`game/scripts/research_notebook.gd:1827`<br>`game/scripts/sulfuric_panel.gd:534` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SODIUM_CARBONATE` | 炭酸ナトリウム水溶液 ／ Na₂CO₃ | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:179`<br>`game/scripts/research_notebook.gd:1821` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SODIUM_HYDROXIDE_SOLUTION` | 水酸化ナトリウム水溶液 ／ NaOH | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:184`<br>`game/scripts/research_notebook.gd:1821` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SILVER_NITRATE` | 硝酸銀水溶液 ／ AgNO₃ | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:189`<br>`crates/chemifacta-godot/src/scenario.rs:281`<br>`game/scripts/research_notebook.gd:1821`<br>`game/scripts/research_notebook.gd:1821` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SATURATED_BRINE` | 飽和食塩水相当 ／ NaCl | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:194`<br>`game/scripts/research_notebook.gd:1821` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_WATER` | 純水 ／ H₂O | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:199`<br>`crates/chemifacta-godot/src/scenario.rs:305`<br>`game/scripts/research_notebook.gd:1637`<br>`game/scripts/research_notebook.gd:1821`<br>`game/scripts/research_notebook.gd:1825`<br>`game/scripts/sulfuric_panel.gd:535` | 試薬の名前（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_BEAKER` | ビーカー | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:204` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_FILTRATE` | ろ液容器 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:209`<br>`game/scripts/research_notebook.gd:1823` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_WASTE` | 排液容器 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:214` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_TEST_A` | 試験容器 A | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:219`<br>`game/scripts/research_notebook.gd:1827` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_TEST_B` | 試験容器 B | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:224` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_TEST_C` | 試験容器 C | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:229` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_FILTER` | ろ紙 ／ 捕集物 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:234`<br>`crates/chemifacta-godot/src/scenario.rs:362`<br>`game/scripts/research_notebook.gd:1641`<br>`game/scripts/research_notebook.gd:1821`<br>`game/scripts/research_notebook.gd:1823` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_VESSEL_SPARE_FILTER` | 予備ろ紙 ／ 捕集物 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:239` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_INSTRUMENT_BALANCE` | 秤 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:256`<br>`crates/chemifacta-godot/src/scenario.rs:383` | Rust から返る表示文（`salt_lake_scenario`） | なし |
| `RUST_LAB_REAGENT_SALT` | 食塩水 ／ NaCl | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:287`<br>`game/scripts/research_notebook.gd:1821` | 試薬の名前（`free_bench`） | なし |
| `RUST_LAB_REAGENT_ACID` | 塩酸 ／ HCl | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:293`<br>`game/scripts/research_notebook.gd:1636`<br>`game/scripts/research_notebook.gd:1821`<br>`game/scripts/research_notebook.gd:1828`<br>`game/scripts/sulfuric_panel.gd:535` | 試薬の名前（`free_bench`） | なし |
| `RUST_LAB_REAGENT_SODIUM_HYDROXIDE` | 水酸化ナトリウム ／ NaOH | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:299`<br>`game/scripts/research_notebook.gd:1821` | 試薬の名前（`free_bench`） | なし |
| `RUST_LAB_SAMPLE_UNKNOWN_A` | 試料 A | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:311` | 試料の名前（`free_bench`） | なし |
| `RUST_LAB_SAMPLE_UNKNOWN_B` | 試料 B | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:317` | 試料の名前（`free_bench`） | なし |
| `RUST_LAB_VESSEL_BEAKER_ONE` | ビーカー 1 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:350` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_VESSEL_BEAKER_TWO` | ビーカー 2 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:354` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_VESSEL_BEAKER_THREE` | ビーカー 3 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:358` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_INSTRUMENT_THERMOMETER` | 温度計 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:390` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_INSTRUMENT_PH` | pH 計 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:397` | Rust から返る表示文（`free_bench`） | なし |
| `RUST_LAB_INSTRUMENT_VOLUME` | 体積計 | 実験台（試料・試薬・器具の名前）<br>`crates/chemifacta-godot/src/scenario.rs:404`<br>`game/scripts/research_notebook.gd:2187` | Rust から返る表示文（`free_bench`） | なし |

## RUST_NOTEBOOK

Rust アダプタ（`crates/chemifacta-godot`）の「研究ノート」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_NOTEBOOK_ERROR_SAVE_FORMAT` | この保存データは、このバージョンでは開けません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:74` | 操作・読込が受け付けられないときのエラー表示（`validate`） | なし |
| `RUST_NOTEBOOK_ERROR_PROCESS_RECORD` | 工程を記録できません。先に「計算」で工程を計算し、記録の内容も見直してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:214` | 操作・読込が受け付けられないときのエラー表示（`insert_process_record`） | なし |
| `RUST_NOTEBOOK_ERROR_READ` | 研究ノートを読み取れません。保存データに問題があります。直前の保存から再開してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:511` | 操作・読込が受け付けられないときのエラー表示（`restore_json`） | なし |
| `RUST_NOTEBOOK_ERROR_PROCEDURE_MISSING` | 指定した手順が見つかりません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:534` | 操作・読込が受け付けられないときのエラー表示（`template_execution`） | なし |
| `RUST_NOTEBOOK_ERROR_ID` | 番号は 0 以上の整数で指定してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:590` | 操作・読込が受け付けられないときのエラー表示（`identifier`） | なし |
| `RUST_NOTEBOOK_ERROR_INPUT` | 入力した値を受け取れませんでした。数値と単位を見直してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:605` | 操作・読込が受け付けられないときのエラー表示（`input`） | なし |
| `RUST_NOTEBOOK_ERROR_LIMIT` | 研究ノートの入力または保存データが大きすぎます。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:611` | 操作・読込が受け付けられないときのエラー表示（`limit`） | なし |
| `RUST_NOTEBOOK_ERROR_ASSOCIATION` | 関連する記録・試料・手順が見つかりません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:617` | 操作・読込が受け付けられないときのエラー表示（`association`） | なし |
| `RUST_NOTEBOOK_ERROR_CONVERSION` | 研究ノートを保存データに変換できません。数値かデータの大きさに問題があります。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:623` | 操作・読込が受け付けられないときのエラー表示（`serialization`） | なし |
| `RUST_NOTEBOOK_ERROR_DATA` | 記録の条件か数値に問題があります。入力を見直してください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:636` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_ITEM_MISSING` | 指定した記録・手順・主張・証拠が見つかりません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:640` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_DUPLICATE_ID` | 同じ番号の項目がすでにあります。別の番号にしてください。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:644` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_UNITS` | 比較する条件または測定の単位が揃っていません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:648` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_MEASUREMENT_MISSING` | 指定した条件に一致する測定値がありません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:652` | 操作・読込が受け付けられないときのエラー表示（`from`） | なし |
| `RUST_NOTEBOOK_ERROR_INTEGER_RANGE` | 番号または数値が大きすぎて扱えません。 | 研究ノート<br>`crates/chemifacta-godot/src/notebook_session.rs:753` | 操作・読込が受け付けられないときのエラー表示（`check_integers`） | なし |
| `RUST_NOTEBOOK_STAGE_UNOBSERVED` | 未観測 | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:1067`<br>`crates/chemifacta-godot/src/recovery_session.rs:843`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:930` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_OBSERVED` | 観測済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:1068`<br>`crates/chemifacta-godot/src/recovery_session.rs:844`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:931` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_CANDIDATE` | 候補 | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:1069`<br>`crates/chemifacta-godot/src/recovery_session.rs:845`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:932` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_VERIFIED` | 検証済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:1070`<br>`crates/chemifacta-godot/src/recovery_session.rs:846`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:933` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_REPRODUCIBLE` | 再現性確認済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:1072`<br>`crates/chemifacta-godot/src/recovery_session.rs:848`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:935` | 知識の確からしさの段階名（`stage_name`） | なし |
| `RUST_NOTEBOOK_STAGE_INDUSTRIAL` | 工業的に確立済み | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/preheater_session.rs:1075`<br>`crates/chemifacta-godot/src/recovery_session.rs:851`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:938` | 知識の確からしさの段階名（`stage_name`） | なし |

## RUST_PLANET

Rust アダプタ（`crates/chemifacta-godot`）の「惑星」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_PLANET_ROUTE_ROAD` | 街道 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:208` | 地域間の輸送手段の名前（`route_label`） | なし |
| `RUST_PLANET_ROUTE_SEA` | 海路 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:3832`<br>`crates/chemifacta-godot/src/planet_view.rs:209` | 地域間の輸送手段の名前（`planet_refusals_use_the_design_wording`） | なし |
| `RUST_PLANET_CARGO_OTHER` | その他の品目 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:201` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_REASON_NO_CONTAINER` | 合う容器がありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:216` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_REASON_CORROSIVE` | 腐食に耐える容器がありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:218` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_REASON_TEMPERATURE` | 容器が耐えられる温度ではありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:220` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_REASON_PRESSURE` | 容器が耐えられる圧力ではありません | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:222` | 地域間で運べない理由（`reason_label`） | なし |
| `RUST_PLANET_ERROR_FUNDS` | 資金が足りません（必要 {} 銀）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/transport.rs:49`<br>`crates/chemifacta-godot/src/economy_session.rs:3842`<br>`crates/chemifacta-godot/src/planet_view.rs:272` | 操作・読込が受け付けられないときのエラー表示（`line_refusal`） | `{}` ← `grouped_money(required)` |
| `RUST_PLANET_ERROR_NO_ROUTE` | この二つの地域の間に {} はありません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:3829`<br>`crates/chemifacta-godot/src/planet_view.rs:276` | 操作・読込が受け付けられないときのエラー表示（`planet_refusals_use_the_design_wording`） | `{}` ← `crate::translation::source("RUST_PLANET_ROUTE_SEA").into()` |
| `RUST_PLANET_ERROR_CARGO` | {} は {} では運べません（{}）。 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:284` | 操作・読込が受け付けられないときのエラー表示（`refusal`） | `{}`, `{}`, `{}` ← `cargo_label(None, &amp;cargo)`, `route_label(kind).to_string()`, `reason_label(reason).to_string()` |
| `RUST_PLANET_ERROR_CAPACITY` | この経路で今日送れる量を超えています。量を減らすか、翌日に送ってください。 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:291` | 操作・読込が受け付けられないときのエラー表示（`refusal`） | なし |
| `RUST_PLANET_ERROR_UNSUPPORTED` | この地域には、まだ拠点を置けません。 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:293` | 操作・読込が受け付けられないときのエラー表示（`refusal`） | なし |
| `RUST_PLANET_ERROR_AMOUNT` | 送れる量は、倉庫の在庫までです。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2035`<br>`crates/chemifacta-godot/src/planet_view.rs:248` | 操作・読込が受け付けられないときのエラー表示（`new`） | なし |
| `RUST_PLANET_CARGO_HEMATITE_ORE` | 鉱石 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:159` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_LIMESTONE_ORE` | 石灰石（採ったまま） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:161` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_COAL` | 石炭 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:162` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_COAL_MAIN` | 石炭（主層） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:355` | 品目の名前（`source_label`） | なし |
| `RUST_PLANET_CARGO_COAL_PYRITIC` | 石炭（黄鉄鉱を含む層） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:358` | 品目の名前（`source_label`） | なし |
| `RUST_PLANET_CARGO_CHARCOAL` | 木炭 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:163` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_COKE` | コークス | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:164` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_PIG_IRON` | 銑鉄 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:165` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_PHOSPHATE_ROCK` | リン鉱石 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:167` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_BONE_ASH` | 骨灰 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:168` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_SUPERPHOSPHATE` | 肥料（過リン酸石灰） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:169` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_RIVER_SAND` | 砂 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:160` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_TALLOW` | 獣脂 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:173` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_COCONUT_OIL` | ヤシ油 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:174` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_SOAP` | 石けん | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:175` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_QUICKLIME` | 生石灰 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:176` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_AMMONIUM_SULFATE` | 肥料（硫安） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:170` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_HYDROCHLORIC_ACID` | 塩酸 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:171` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_CAUSTIC_LIQUOR` | 苛性ソーダの液 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:178` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_CAUSTIC_SODA` | 苛性ソーダ | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:179` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_BLEACHING_POWDER` | さらし粉 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:186` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_SLAKED_LIME` | 消石灰 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:187` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_CRUDE_GLYCERIN` | 粗グリセリン | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:189` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_RETORT_CRUDE` | 乾留の粗油 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:191` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_LAMP_OIL` | 灯油 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:192` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_PARAFFIN_WAX` | パラフィン蝋 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:193` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_NAPHTHA` | ナフサ | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:194` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_HEAVY_OIL` | 重油 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:195` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_CRUDE_ANTHRACENE` | 粗アントラセン（40 %） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:197` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_ALIZARIN_PASTE` | アリザリンのペースト（20 %） | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:198` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_LIQUID_AMMONIA` | 液体アンモニア | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:180` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_NITRE` | 硝石 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:182` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_NITRIC_ACID` | 硝酸 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:183` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_NITRE_CAKE` | 硝石かす | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:184` | 品目の名前（`fixed_cargo_label`） | なし |
| `RUST_PLANET_CARGO_NITRITE_LIQUOR` | 亜硝酸と硝酸の塩の液 | 惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:185` | 品目の名前（`fixed_cargo_label`） | なし |

## RUST_PREHEATER

Rust アダプタ（`crates/chemifacta-godot`）の「RUST_PREHEATER」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_PREHEATER_CONDITIONS_PILOT` | パイロットの記録（母液）：第 {} 日 | `crates/chemifacta-godot/src/preheater_session.rs:235`<br>`crates/chemifacta-godot/src/preheater_session.rs:1356` | 条件の選択肢（`operating_choices`） | `{}` ← `run.day.to_string()` |

## RUST_PROCESS

Rust アダプタ（`crates/chemifacta-godot`）の「工程計算」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_PROCESS_ERROR_LAYOUT_CHANGED` | 配置を変えたので、「計算」を押して運転の状態を更新してください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>施設（工程計算）<br>`crates/chemifacta-godot/src/economy_session.rs:2661`<br>`crates/chemifacta-godot/src/process_session.rs:154` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_PROCESS_ERROR_HANDLE_MISSING` | 計算の実行状態を取得できませんでした。もう一度「計算」を押してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/background.rs:155`<br>`crates/chemifacta-godot/src/process_session.rs:51`<br>`crates/chemifacta-godot/src/process_session.rs:287` | 操作・読込が受け付けられないときのエラー表示（`poll`） | なし |
| `RUST_PROCESS_ERROR_WORKER_PANIC` | 計算が途中で止まりました。結果は使われません。もう一度「計算」を押してください。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/background.rs:151`<br>`crates/chemifacta-godot/src/process_session.rs:55`<br>`crates/chemifacta-godot/src/process_session.rs:1104` | 操作・読込が受け付けられないときのエラー表示（`poll`） | なし |
| `RUST_PROCESS_ERROR_BUSY` | 工程を計算中です。終わるまでお待ちください。 | アンモニア回収パネル・研究ノート・立地の比較<br>施設（工程計算）<br>立地の比較<br>`crates/chemifacta-godot/src/cellulose_lab_session.rs:1165`<br>`crates/chemifacta-godot/src/ceramics_session.rs:1024`<br>`crates/chemifacta-godot/src/chlor_alkali_session.rs:1138`<br>`crates/chemifacta-godot/src/dyeing_session.rs:768`<br>`crates/chemifacta-godot/src/dyeing_session.rs:841`<br>`crates/chemifacta-godot/src/economy_session/research.rs:325`<br>`crates/chemifacta-godot/src/elec_session.rs:1007`<br>`crates/chemifacta-godot/src/fertilizer_session.rs:1468`<br>`crates/chemifacta-godot/src/high_pressure_session.rs:1462`<br>`crates/chemifacta-godot/src/industry_session.rs:1879`<br>`crates/chemifacta-godot/src/industry_session.rs:1885`<br>`crates/chemifacta-godot/src/industry_session.rs:1999`<br>`crates/chemifacta-godot/src/industry_session.rs:2021`<br>`crates/chemifacta-godot/src/industry_session.rs:2043`<br>`crates/chemifacta-godot/src/industry_session.rs:2086`<br>`crates/chemifacta-godot/src/metallurgy_session.rs:1165`<br>`crates/chemifacta-godot/src/nitric_session.rs:777`<br>`crates/chemifacta-godot/src/organic_session.rs:947`<br>`crates/chemifacta-godot/src/petroleum_lab_session.rs:869`<br>`crates/chemifacta-godot/src/petroleum_lab_session.rs:931`<br>`crates/chemifacta-godot/src/preheater_session.rs:771`<br>`crates/chemifacta-godot/src/process_session.rs:186`<br>`crates/chemifacta-godot/src/process_session.rs:211`<br>`crates/chemifacta-godot/src/recovery_session.rs:492`<br>`crates/chemifacta-godot/src/resin_lab_session.rs:1018`<br>`crates/chemifacta-godot/src/rubber_lab_session.rs:720`<br>`crates/chemifacta-godot/src/soap_session.rs:821`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:485` | 操作・読込が受け付けられないときのエラー表示（`start_work`） | なし |
| `RUST_PROCESS_ERROR_INTEGER_RANGE` | 記録の番号または数値が大きすぎて扱えません。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:248` | 操作・読込が受け付けられないときのエラー表示（`notebook_record_json`） | なし |
| `RUST_PROCESS_ERROR_JSON_LIMIT` | 工程のデータが大きすぎます（上限 1 MiB）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/process_session.rs:262`<br>`crates/chemifacta-godot/src/process_session.rs:332` | 操作・読込が受け付けられないときのエラー表示（`spawn_solve`） | なし |
| `RUST_PROCESS_ERROR_THREAD_START` | 計算を始められませんでした（{e}）。 | 施設（工程計算）<br>`crates/chemifacta-godot/src/background.rs:118`<br>`crates/chemifacta-godot/src/process_session.rs:273` | 操作・読込が受け付けられないときのエラー表示（`spawn`） | `{e}` ← `format!("{e}")` |
| `RUST_PROCESS_ERROR_WORKER_MISSING` | 計算中の工程がありません。 | アンモニア回収パネル・研究ノート・立地の比較<br>施設（工程計算）<br>立地の比較<br>`crates/chemifacta-godot/src/background.rs:230`<br>`crates/chemifacta-godot/src/cellulose_lab_session.rs:1194`<br>`crates/chemifacta-godot/src/ceramics_session.rs:1053`<br>`crates/chemifacta-godot/src/chlor_alkali_session.rs:1167`<br>`crates/chemifacta-godot/src/dyeing_session.rs:870`<br>`crates/chemifacta-godot/src/economy_session/background.rs:579`<br>`crates/chemifacta-godot/src/economy_session/research.rs:300`<br>`crates/chemifacta-godot/src/economy_session/research.rs:353`<br>`crates/chemifacta-godot/src/elec_session.rs:1037`<br>`crates/chemifacta-godot/src/fertilizer_session.rs:1497`<br>`crates/chemifacta-godot/src/high_pressure_session.rs:1491`<br>`crates/chemifacta-godot/src/industry_session.rs:2130`<br>`crates/chemifacta-godot/src/metallurgy_session.rs:1231`<br>`crates/chemifacta-godot/src/nitric_session.rs:806`<br>`crates/chemifacta-godot/src/organic_session.rs:976`<br>`crates/chemifacta-godot/src/petroleum_lab_session.rs:960`<br>`crates/chemifacta-godot/src/preheater_session.rs:821`<br>`crates/chemifacta-godot/src/process_session.rs:281`<br>`crates/chemifacta-godot/src/recovery_session.rs:536`<br>`crates/chemifacta-godot/src/resin_lab_session.rs:1047`<br>`crates/chemifacta-godot/src/rubber_lab_session.rs:749`<br>`crates/chemifacta-godot/src/soap_session.rs:850`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:522` | 操作・読込が受け付けられないときのエラー表示（`poll`） | なし |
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
| `RUST_RECOVERY_ERROR_ABSORBER_WATER` | この吸収水の量には、工場の設計がまだ対応していません（対応しているのは、供給液の水量の 1 倍だけです）。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2654`<br>`crates/chemifacta-godot/src/economy_session.rs:2836` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_RECOVERY_PREDICTION_ESTIMATE` | あなたの記録からの推定：回収率 {:.2}%（±{:.2}%） | アンモニア回収パネル・研究ノート・立地の比較<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2265`<br>`crates/chemifacta-godot/src/industry_session.rs:2287`<br>`crates/chemifacta-godot/src/preheater_session.rs:1059`<br>`crates/chemifacta-godot/src/preheater_session.rs:1400`<br>`crates/chemifacta-godot/src/recovery_session.rs:755` | 回収率の推定・未測定の表示（`known_recovery_prediction`） | `{:.2}`, `{:.2}` ← `format!("{:.2}", fraction*100.0)`, `crate::translation::uncertainty_number(standard_uncertainty*100.0)` |
| `RUST_RECOVERY_PREDICTION_UNSUPPORTED` | この条件は、記録の範囲外です。推定できません。 | アンモニア回収パネル・研究ノート・立地の比較<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2295`<br>`crates/chemifacta-godot/src/preheater_session.rs:1050`<br>`crates/chemifacta-godot/src/preheater_session.rs:1389`<br>`crates/chemifacta-godot/src/recovery_session.rs:745`<br>`crates/chemifacta-godot/src/recovery_session.rs:860`<br>`game/scripts/location_study.gd:768`<br>`game/scripts/recovery_panel.gd:348`<br>`game/scripts/sulfuric_panel.gd:551` | 回収率の推定・未測定の表示（`known_recovery_prediction`） | なし |
| `RUST_RECOVERY_PREDICTION_UNMEASURED` | この条件の回収率は、まだ測っていません。 | アンモニア回収パネル・研究ノート・立地の比較<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:2296`<br>`crates/chemifacta-godot/src/preheater_session.rs:1048`<br>`crates/chemifacta-godot/src/preheater_session.rs:1385`<br>`crates/chemifacta-godot/src/recovery_session.rs:742`<br>`game/scripts/recovery_panel.gd:335` | 回収率の推定・未測定の表示（`known_recovery_prediction`） | なし |
| `RUST_RECOVERY_OBSERVATION_GAS_STOPPED` | 気体が出なくなった | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:100` | Rust から返る表示文（`state`） | なし |
| `RUST_RECOVERY_LAB_ENDPOINT` | <br>pH {ph:.2}<br>終点までの滴下量 {volume:.2} mL（±0.01 mL） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:105` | 実験の測定結果（`state`） | `{ph:.2}`, `{volume:.2}` ← `format!("{ph:.2}")`, `format!("{volume:.2}")` |
| `RUST_RECOVERY_LAB_MEASURED` | <br>回収したアンモニア {:.6} mol ／ 仕込んだ塩化アンモニウム {:.3} mol ＝ 回収率 {:.2}% | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:114` | 実験の測定結果（`state`） | `{:.6}`, `{:.3}`, `{:.2}` ← `format!("{:.6}", measured.value * lab::INITIAL_AMMONIUM_MOL)`, `format!("{:.3}", lab::INITIAL_AMMONIUM_MOL)`, `format!("{:.2}", measured.value * 100.0)` |
| `RUST_RECOVERY_PILOT_SUMMARY` | 回収率 {:.2}%<br>アンモニアの損失 {ammonia_loss} kg/日<br>排ガスへの損失 {vent_loss} kg/日<br>回収に使う熱 {:.3} kW | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:132` | パイロット運転の結果（`state`） | `{:.2}`, `{ammonia_loss}`, `{vent_loss}`, `{:.3}` ← `format!("{:.2}", p.recovery_fraction * 100.0)`, `crate::translation::mass_number( (p.residual_ammonia_mol + p.vent_nh3_mol) * 0.01703052 * 86400.0 / seconds, )`, `crate::translation::mass_number( p.vent_nh3_mol * 0.01703052 * 86400.0 / seconds, )`, `format!("{:.3}", p.heat_required_j / seconds / 1000.0)` |
| `RUST_RECOVERY_TOWER_CONCENTRATIONS` | 入口の濃度 {:.6} mol/kg-water<br>出口の濃度 {:.6} mol/kg-water | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:172` | 試験塔の測定結果（`state`） | `{:.6}`, `{:.6}` ← `format!("{:.6}", inlet.value)`, `format!("{:.6}", outlet.value)` |
| `RUST_RECOVERY_TOWER_EFFICIENCY` | <br>段効率 {:.4}（±{:.4}） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:181` | 試験塔の測定結果（`state`） | `{:.4}`, `{:.4}` ← `format!("{:.4}", m.value)`, `format!("{:.4}", m.standard_uncertainty)` |
| `RUST_RECOVERY_TOWER_HETP` | <br>等価段の高さ {:.4} m（±{:.4}） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:190` | 試験塔の測定結果（`state`） | `{:.4}`, `{:.4}` ← `format!("{:.4}", m.value)`, `format!("{:.4}", m.standard_uncertainty)` |
| `RUST_RECOVERY_CONDITIONS_DEFAULT` | 既定の条件（記録なし） | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:594`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:755` | 条件の選択肢（`operating_choices`） | なし |
| `RUST_RECOVERY_CONDITIONS_NOTEBOOK` | 研究ノートの検証済みの条件：{} | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:607`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:772` | 条件の選択肢（`operating_choices`） | `{}` ← `claim.statement.to_string()` |
| `RUST_RECOVERY_CONDITIONS_PILOT` | パイロットの記録：第 {} 日 | アンモニア回収パネル・研究ノート・立地の比較<br>`crates/chemifacta-godot/src/recovery_session.rs:614`<br>`crates/chemifacta-godot/src/sulfuric_session.rs:784` | 条件の選択肢（`operating_choices`） | `{}` ← `format!("{}", pilot.day)` |

## RUST_REGION

Rust アダプタ（`crates/chemifacta-godot`）の「RUST_REGION」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_REGION_ERROR_NO_BASE` | この地域には拠点がありません。惑星の画面で拠点を置いてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:46`<br>`crates/chemifacta-godot/src/economy_session.rs:2676`<br>`crates/chemifacta-godot/src/planet_view.rs:250` | 操作・読込が受け付けられないときのエラー表示（`region_world`） | なし |
| `RUST_REGION_ERROR_FACTORY_SITE` | 工場を建てるには、この地域に工場用地が必要です。惑星の画面で置いてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session/regions.rs:212`<br>`crates/chemifacta-godot/src/economy_session.rs:2677`<br>`crates/chemifacta-godot/src/planet_view.rs:251` | 操作・読込が受け付けられないときのエラー表示（`factory_site`） | なし |

## RUST_REGIONAL

Rust アダプタ（`crates/chemifacta-godot`）の「地域の在庫・物流」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_REGIONAL_MATERIAL_SODA` | ソーダ灰 | 地域の在庫・地図（環境）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/planet_view.rs:153`<br>`crates/chemifacta-godot/src/regional_view.rs:182`<br>`crates/chemifacta-godot/src/regional_view.rs:379`<br>`crates/chemifacta-godot/src/regional_view.rs:634`<br>`game/scripts/location_map.gd:62`<br>`game/scripts/location_study.gd:2057`<br>`game/scripts/mine_panel.gd:20` | 物質の名前（`fixed_cargo_label`） | なし |
| `RUST_REGIONAL_MATERIAL_SALT` | 食塩 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:4502`<br>`crates/chemifacta-godot/src/planet_view.rs:157`<br>`crates/chemifacta-godot/src/regional_view.rs:183`<br>`crates/chemifacta-godot/src/regional_view.rs:370`<br>`crates/chemifacta-godot/src/regional_view.rs:640`<br>`game/scripts/mine_panel.gd:20`<br>`game/scripts/regional_inventory.gd:1782` | 物質の名前（`salt1c_warehouse_market_and_saltworks_details_preserve_knowledge_boundaries`） | なし |
| `RUST_REGIONAL_MATERIAL_WATER` | 水 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:184`<br>`crates/chemifacta-godot/src/regional_view.rs:374`<br>`game/scripts/mine_panel.gd:21` | 物質の名前（`component_label`） | なし |
| `RUST_REGIONAL_MATERIAL_HYDROGEN_CHLORIDE` | 塩化水素 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:185` | 物質の名前（`component_label`） | なし |
| `RUST_REGIONAL_MATERIAL_BRINE` | 鹹水 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:371`<br>`game/scripts/mine_panel.gd:22` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_LIMESTONE` | 石灰石 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:372`<br>`game/scripts/mine_panel.gd:17` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_CARBON` | 炭 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:373`<br>`game/scripts/mine_panel.gd:17` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_ACID` | 硫酸 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/economy_session.rs:2581`<br>`crates/chemifacta-godot/src/regional_view.rs:375`<br>`crates/chemifacta-godot/src/regional_view.rs:637`<br>`game/scripts/mine_panel.gd:19` | 物質の名前（`econ_error`） | なし |
| `RUST_REGIONAL_MATERIAL_SULFUR` | 硫黄 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:376`<br>`game/scripts/mine_panel.gd:18` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_AMMONIA` | アンモニア | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/economy_session.rs:2582`<br>`crates/chemifacta-godot/src/regional_view.rs:377`<br>`game/scripts/mine_panel.gd:20` | 物質の名前（`econ_error`） | なし |
| `RUST_REGIONAL_MATERIAL_CO2` | 二酸化炭素 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:378`<br>`game/scripts/mine_panel.gd:21` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_RESIDUE` | 残渣 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:380` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_WASTE` | 廃液 | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:381` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_RECOVERED_ACID` | 回収した塩酸 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域の在庫・地図（環境）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:3852`<br>`crates/chemifacta-godot/src/planet_view.rs:155`<br>`crates/chemifacta-godot/src/regional_view.rs:382` | 物質の名前（`planet_refusals_use_the_design_wording`） | なし |
| `RUST_REGIONAL_MATERIAL_PYRITE` | 黄鉄鉱（FeS₂） | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1805`<br>`crates/chemifacta-godot/src/regional_view.rs:384`<br>`game/scripts/regional_inventory.gd:88` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_MATERIAL_NITRE` | 硝石（ソーダ硝石、NaNO₃） | 地域の在庫・地図（環境）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:1806`<br>`crates/chemifacta-godot/src/regional_view.rs:385` | 物質の名前（`material_label`） | なし |
| `RUST_REGIONAL_SOURCE_LOCATION` | {}：東 {:.2} km・南 {:.2} km | 地域の在庫・地図（環境）<br>`crates/chemifacta-godot/src/regional_view.rs:206` | 出典・調達元の表示（`quote_sources`） | `{}`, `{:.2}`, `{:.2}` ← `material.to_string()`, `format!("{:.2}", position.x_m as f64/1000.0)`, `format!("{:.2}", position.z_m as f64/1000.0)` |
| `RUST_REGIONAL_ERROR_NO_WATER_INTAKE` | この場所の近くには、工場が使う水を取れる水源がありません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2845` | 操作・読込が受け付けられないときのエラー表示（`regional_error`） | なし |
| `RUST_REGIONAL_ERROR_SITE_TOO_LOW` | この地点は水面に近すぎます。水面より 1 m 以上高い場所に建ててください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>惑星（地図・地域パネル・別の地域へ送る）<br>`crates/chemifacta-godot/src/economy_session.rs:2632`<br>`crates/chemifacta-godot/src/economy_session.rs:2678`<br>`crates/chemifacta-godot/src/economy_session.rs:2848`<br>`crates/chemifacta-godot/src/planet_view.rs:252` | 操作・読込が受け付けられないときのエラー表示（`coded_failure`） | なし |
| `RUST_REGIONAL_ERROR_NO_SALT` | この水源と運転条件では、塩ができません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session.rs:2679`<br>`crates/chemifacta-godot/src/economy_session.rs:2852` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |

## RUST_SULFURIC

Rust アダプタ（`crates/chemifacta-godot`）の「RUST_SULFURIC」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_SULFURIC_ERROR_NO_ACID` | この条件では硫酸ができません。硝石と水蒸気の量を確かめてください。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>`crates/chemifacta-godot/src/economy_session/acid.rs:243`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:245`<br>`crates/chemifacta-godot/src/economy_session/acid.rs:359`<br>`crates/chemifacta-godot/src/economy_session.rs:2640`<br>`crates/chemifacta-godot/src/economy_session.rs:2681` | 操作・読込が受け付けられないときのエラー表示（`conditions_without_acid_and_the_merchant_price`） | なし |

## RUST_WORLD

Rust アダプタ（`crates/chemifacta-godot`）の「地域・調査」の文言。表示される画面は各行の「画面と場所」を参照。

| キー | 現在の文言 | 画面と場所（ファイル:行） | 表示される状況 | 差し込みの変数 |
|---|---|---|---|---|
| `RUST_WORLD_ERROR_SURVEY_POSITION` | ここは調査できません。 | サンドボックス全般（発注・納品・販売・施設建設・帳簿）<br>地域・地図（調査）<br>`crates/chemifacta-godot/src/economy_session.rs:2653`<br>`crates/chemifacta-godot/src/world_session.rs:299`<br>`crates/chemifacta-godot/src/world_session.rs:302`<br>`crates/chemifacta-godot/src/world_session.rs:307` | 操作・読込が受け付けられないときのエラー表示（`response`） | なし |
| `RUST_WORLD_ERROR_LAKE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:549`<br>`crates/chemifacta-godot/src/industry_session.rs:563`<br>`crates/chemifacta-godot/src/industry_session.rs:882`<br>`crates/chemifacta-godot/src/world_session.rs:668` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_WORLD_ERROR_CITY_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:578` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_WORLD_ERROR_SURVEY_OUTSIDE` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:650` | 操作・読込が受け付けられないときのエラー表示（`build`） | なし |
| `RUST_WORLD_ERROR_MAP_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:875` | 操作・読込が受け付けられないときのエラー表示（`map_view`） | なし |
| `RUST_WORLD_ERROR_ELEVATION` | データに問題が見つかりました。直前の保存から再開してください。 | 立地の比較<br>`crates/chemifacta-godot/src/industry_session.rs:877` | 操作・読込が受け付けられないときのエラー表示（`map_view`） | なし |
| `RUST_WORLD_ERROR_LAKE_MISSING` | この地域には塩湖がありません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:204` | 操作・読込が受け付けられないときのエラー表示（`generate`） | なし |
| `RUST_WORLD_ERROR_LAKE_SHORE_MISSING` | 塩湖の岸に、施設を置ける場所がありません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:221` | 操作・読込が受け付けられないときのエラー表示（`generate`） | なし |
| `RUST_WORLD_ERROR_SURVEY_LIMIT` | 保存できる調査は 1024 件までです。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:291` | 操作・読込が受け付けられないときのエラー表示（`request_survey_with`） | なし |
| `RUST_WORLD_ERROR_PENDING_LIMIT` | 同時に進められる調査は 16 件までです。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:295` | 操作・読込が受け付けられないときのエラー表示（`request_survey_with`） | なし |
| `RUST_WORLD_ERROR_SURVEY_DAY_RANGE` | 調査の日付が、扱える範囲を超えます。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:312`<br>`crates/chemifacta-godot/src/world_session.rs:317`<br>`crates/chemifacta-godot/src/world_session.rs:321` | 操作・読込が受け付けられないときのエラー表示（`request_survey_with`） | なし |
| `RUST_WORLD_ERROR_DAY_INPUT` | 日数は 0〜3650 日の整数で指定してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:356` | 操作・読込が受け付けられないときのエラー表示（`advance_days`） | なし |
| `RUST_WORLD_ERROR_DAY_RANGE` | 日付が、扱える範囲を超えます。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:361` | 操作・読込が受け付けられないときのエラー表示（`advance_days`） | なし |
| `RUST_WORLD_ERROR_SAVE_LIMIT` | 地域の保存データは 32 MiB までです。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:396`<br>`crates/chemifacta-godot/src/world_session.rs:404` | 操作・読込が受け付けられないときのエラー表示（`save_json`） | なし |
| `RUST_WORLD_ERROR_SAVE_VERSION` | この保存データは、このバージョンでは開けません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:409` | 操作・読込が受け付けられないときのエラー表示（`load_json`） | なし |
| `RUST_WORLD_ERROR_REPORT_LIMIT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:491` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_PENDING_SAVE_LIMIT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:495` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_ID` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:511` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_DAY` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:515` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SURVEY_STATUS` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:523` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:527` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_DAY_MISMATCH` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:532` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_SOURCE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:540` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:546` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_QUANTITY` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:550` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_ORE_COMPOSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:557` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_SOURCE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:566` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:570` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_QUANTITY` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:574` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_BRINE_COMPOSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:586` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_WATER_LIMIT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:591`<br>`crates/chemifacta-godot/src/world_session.rs:614` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_CONTENT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:601`<br>`crates/chemifacta-godot/src/world_session.rs:611`<br>`crates/chemifacta-godot/src/world_session.rs:620` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_REPORT_SAMPLE_MISMATCH` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:629` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_PREMATURE_REPORT` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:635` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_REPORT_SAMPLE_MISSING` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:641` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_LEDGER` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:654` | 操作・読込が受け付けられないときのエラー表示（`validate_samples`） | なし |
| `RUST_WORLD_ERROR_RIVER_POSITION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:688` | 操作・読込が受け付けられないときのエラー表示（`view`） | なし |
| `RUST_WORLD_ERROR_RIVER_ELEVATION` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:691` | 操作・読込が受け付けられないときのエラー表示（`view`） | なし |
| `RUST_WORLD_GEOLOGY_SOURCE` | 最初の踏査で公開されている地表の地質図です。地下の鉱床の場所・量・深さ・品位は示していません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:771`<br>`crates/chemifacta-godot/src/world_session.rs:1438` | 地質の名前・出典（`view`） | なし |
| `RUST_WORLD_NOTE_PROVISIONAL_MODEL` | 地理・地質・都市の需要は、この世界のために作った設定です。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:777` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_PUBLIC_GEOLOGY` | 地表の地質は、最初の踏査で公開された地図に基づきます。地質だけでは、鉱床があるとは言えません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:778` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_SAMPLE_CUSTODY` | 調査を依頼した時点で、鉱石 1000 g、または溶媒の水に換算して 10 L の鹹水を実際の在庫から出し、試料として保管します。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:779` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_POINT_ANALYSIS` | 分析したのは試料を採った地点だけです（半径 0 m）。周囲の資源の量や深さは分かりません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:780` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_RESOLUTION` | 鉱石の成分は質量分率で 1000 ppm 刻み、鹹水の塩類の総量は溶媒の水 1 L あたり 100 mg 刻みで測ります。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:781` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_UNCERTAINTY` | 示している不確かさは、測定の刻み幅によるものだけです。地質のむら、校正の誤差、試料の偏りは含めていません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:782` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_SALT_CONVENTION` | 塩類の値は、保持している塩類の総量を溶媒の水で割ったものです。すべてが溶けているとは限りません。溶解平衡と析出は計算していません。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:783` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_NOTE_LIMITS` | 上限：同時に進める調査 16 件、保管する試料・調査記録 1024 件、一度に進める日数 3650 日、保存・読込のデータ 32 MiB。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:784` | 画面の注記（モデルの前提・制約）（`view`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_COMPONENT_MASS` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:796` | 操作・読込が受け付けられないときのエラー表示（`tally`） | なし |
| `RUST_WORLD_ERROR_SAMPLE_MASS_RANGE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:806` | 操作・読込が受け付けられないときのエラー表示（`tally`） | なし |
| `RUST_WORLD_MINERAL_LIMESTONE` | 石灰岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:869` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_COAL` | 石炭 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:872` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_SULFUR` | 自然硫黄 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:875` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_HEMATITE` | 赤鉄鉱（Fe₂O₃） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:878` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_PYRITE` | 黄鉄鉱（FeS₂） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:881` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_PUMICE` | 軽石 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:884` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_CLAY` | 粘土（カオリナイト） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:887` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_RIVER_SAND` | 川砂（石英） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:890` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_NITRATINE` | ソーダ硝石（NaNO₃） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:893` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_BORAX` | ホウ砂（Na₂B₄O₇·10H₂O） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:896` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_MINERAL_ATACAMITE` | アタカマ石（Cu₂Cl(OH)₃） | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:899` | 鉱物の名前（`survey_summary`） | なし |
| `RUST_WORLD_SURVEY_ORE_SUMMARY` | {name}の鉱石を見つけました。主成分 {} {:.2}%（±{:.2}%）。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:903` | 調査報告の要約（`survey_summary`） | `{name}`, `{}`, `{:.2}`, `{:.2}` ← `name.to_string()`, `component.formula().to_string()`, `format!("{:.2}", m.estimate.value as f64 / 10_000.0)`, `format!("{:.2}", m.estimate.absolute_uncertainty as f64 / 10_000.0)` |
| `RUST_WORLD_GEOLOGY_EVAPORITE` | 蒸発岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:920` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_ALLUVIUM` | 沖積層 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:921` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_CARBONATE` | 炭酸塩岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:923` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_COAL_SEDIMENTS` | 夾炭堆積層 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:926` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_SANDSTONE` | 砂岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:928` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_GEOLOGY_VOLCANIC` | 火山岩 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:929` | 地質の名前・出典（`survey_summary`） | なし |
| `RUST_WORLD_SURVEY_GROUND_SUMMARY` | 地表は{name}です。主な成分：{components}。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:949`<br>`crates/chemifacta-godot/src/world_session.rs:1612`<br>`crates/chemifacta-godot/src/world_session.rs:1613` | 調査報告の要約（`survey_summary`） | `{name}`, `{components}` ← `name.to_string()`, `components.to_string()` |
| `RUST_WORLD_SURVEY_WATER_SUMMARY` | 水の試料：塩分 {} mg/L（±{} mg/L）。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:961`<br>`crates/chemifacta-godot/src/world_session.rs:1526` | 調査報告の要約（`survey_summary`） | `{}`, `{}` ← `format!("{}", m.estimate.value)`, `format!("{}", m.estimate.absolute_uncertainty)` |
| `RUST_WORLD_ERROR_INTEGER_RANGE` | データに問題が見つかりました。直前の保存から再開してください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:1037` | 操作・読込が受け付けられないときのエラー表示（`check_godot_numbers`） | なし |
| `RUST_WORLD_ERROR_NOT_STARTED` | 地域がまだ用意されていません。保存データを読み込むか、はじめから始めてください。 | 地域・地図（調査）<br>`crates/chemifacta-godot/src/world_session.rs:1168` | 操作・読込が受け付けられないときのエラー表示（`no_region`） | なし |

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
| `game/scripts/saved_text.gd` | 製塩所 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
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
| `game/scripts/saved_text.gd` | 研究員の給与 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 実験台の器具 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 試料  | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {sample} の実験（{operations} 操作） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | {sample} ほか {others} 試料の実験（{operations} 操作） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | るつぼ炉（{temperature} ℃、{atmosphere}、{minutes} 分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 乾留（最終 {temperature} ℃、{rate} ℃/分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 重量分析（鉄） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する鉄の割合 {value}% | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | るつぼ炉の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 乾留の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ガラスの溶融（{temperature} ℃、{minutes} 分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 成形（{temperature} ℃） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 徐冷（{temperature} ℃、{minutes} 分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 石灰の焼成（{temperature} ℃、{minutes} 分、{ventilation}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 消化 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | モルタルの成形（{shape}、{count} 本） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 養生（{place}、{days} 日） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 強度の試験（{mode}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測するガラスの重さ {value} g | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する強さ {value} MPa | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ガラスの重さの測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 焼成の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 強度の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩化水素の発生（{temperature} ℃） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩酸の吸収 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 過リン酸石灰の混合 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 熟成（{days} 日） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硫安の晶析 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | リンの重量分析（{mode}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 酸の滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する可給態の P₂O₅ {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | リンの重量分析 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 苛性化（{temperature} ℃、{minutes} 分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | けん化（{temperature} ℃、{minutes} 分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩析（食塩 {grams} g） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硬度の試験（Clark） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 滴定（{method}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測するけん化価 {value} mg KOH/g | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | けん化価の滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硬度の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 肥料 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | リン鉱石 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 骨灰 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 獣脂 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ヤシ油 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 生ゴム（洗う前） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 布と配合剤 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 重クロム酸カリ | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 発煙硫酸 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塩素酸カリ | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 石けん | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 石けん工場 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 起電力の測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 電池の放電 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 電気分解（{source}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 電極の秤量 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 気体の体積の測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する起電力 {value} V | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | タールの分留（{still}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アルコールの分留 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 塔の段数の測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 比重の測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する理論段 {value} 段 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 食塩の電気分解（{anode}の陽極） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ガスの分析 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 陰極の側の液の滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | さらし粉づくり | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 有効塩素の測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する電流効率 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニアの合成（{pressure} atm・{temperature} ℃） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニアの滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 水分の測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 加硫（{temperature} ℃・{minutes} 分） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 結合硫黄の定量 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 石油の蒸留 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 石油の蒸留（分解） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 乾留 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硫酸の洗浄 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 蝋の圧搾 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 燃焼点の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する燃焼点 {value} ℃ | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する比重 {value} | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 膨れと伸びの試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する結合硫黄 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測するアンモニア {value} %（出口のガス） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ガスの発生（{gas}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | CO の転化 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 水洗 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 銅の液の洗浄 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 微量の CO の分析 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する CO {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニアの定量 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 染色（{fibre}・{mordant}・{dyestuff}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 堅牢度の試験（{tests}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 染色 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 堅牢度の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ・ | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硝酸の蒸留（{temperature} ℃） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | アンモニアの酸化 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硝酸の滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する硝酸 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 硫酸の滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 遊離の酸の滴定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 黒色火薬 | 保存データの固定値（原文）と表示用キー works.item.black_powder の対応表。上流クレートの saved.rs の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ダイナマイト | 保存データの固定値（原文）と表示用キー works.item.dynamite の対応表。上流クレートの saved.rs の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 修理 | 保存データの固定値（原文）と表示用キー saved_text.ledger.repair の対応表。上流クレートの saved.rs の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 事故の補償 | 保存データの固定値（原文）と表示用キー saved_text.ledger.compensation の対応表。上流クレートの saved.rs の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 空気の液化（{machine}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 空気の分離（{machine}・{columns}） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | コークス炉ガスの低温分離 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する酸素の純度 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する窒素の純度 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する水素の純度 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 脱脂乳 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 薬品代 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 樹脂の縮合（アンモニア） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 樹脂の縮合（酸） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 樹脂の硬化（{temperature} ℃） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 吸水の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 強さの測定 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する吸水 {value} % | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測する引張強さ {value} MPa | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。上流クレートの saved.rs（chemifacta-challenge・chemifacta-economy・chemifacta-research）と data/challenges/salt_lake.toml の原文もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 蒸解（亜硫酸法） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 蒸解（ソーダ法） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | ビスコースの調製 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 紡糸（ビスコース法） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 紡糸（銅アンモニア法） | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 膜の製造 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 糸と膜の試験 | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
| `game/scripts/saved_text.gd` | 予測するぬれた強さ {value} g/d | 保存データの固定値（原文）と表示用キー saved_text.* の対応表。Rust 側の同じ原文（translation.rs の mod saved）もここで対応付ける。 |
