# CH1c-1 — 硫酸の研究（実験台・研究ノート・パイロット）の画面

2026-11-10。設計・文言は [phase4-sulfuric-acid.md](../design/phase4-sulfuric-acid.md)（遊びの流れ 1〜3、文言）に従う。化学は CH1a（[CH1a.md](../core/CH1a.md)）の共通モデルをそのまま使い、新しい化学法則・研究フラグは足していない。工場・経済・地域（CH1b）と、立地・建設・倉庫・地図（CH1c-2）は含まない。`economy_session` と地域・交通の部分には触れていない。新しい外部クレート・アセット・購入・画像生成はない。

## 1. 設計との対応

| 設計（遊びの流れ・文言） | 実装 |
|---|---|
| 1. 実験台：硫黄をガラス鐘の中で燃やし、水に溶かす | `Operation::BurnInBellJar`。有限の在庫（硫黄 20 g・硝石 20 g・純水 500 mL）から量り取り、core の `bell_jar` を実行。観察は設計の 5 文（コード→カタログ） |
| 塩化バリウムの沈殿が希塩酸に溶けるか | `Operation::TestSulfatePrecipitate`。鐘の水の半分を試験容器へ取り、塩化バリウム水溶液 10 mL → 塩酸 10 mL（有限の在庫）。沈殿が見える量（core の `VISIBLE_PRECIPITATE_MOL`）で「沈殿は溶けた」「沈殿は溶けずに残った」 |
| 水酸化ナトリウムで滴定 | R1 と同じ一般操作（`Transfer`・`Indicate`（フェノールフタレイン）・pH と体積の `Measure`）。水溶液の平衡は CH1a の `speciate`（298.15 K、理想活量） |
| 「硫酸になった割合を計算する」 | `Operation::CalculateSulfateFraction`。ビュレットの読み・測った pH（8.2〜10.0）・記録された量り取った硫黄・記録された分取の割合だけから計算（在庫・真値を読まない） |
| 2. 研究ノート：予測 → 検証 → 再現 | `SulfuricStudy`（R1 と共通の `StudyState`）。自動記入の 5 文は `chemifacta_research::saved` の原文 |
| 3. パイロット：鉛室の運転、回収塔の試験 | `Operation::RunLeadChamberPilot`（process の `LeadChamberSettings::solve`、硫黄 10 kg/日の 1 日）、`Operation::TestNitrousAbsorber`（core の `absorb_nitrous`、既知の試験ガス） |
| 予測は記録から（R2 の規則） | `Notebook::predict_lead_chamber`。パイロットの記録の点か一軸の補間だけ。記録がなければ「この条件で硫酸になる割合は、まだ測っていません。」 |
| 「硫酸の製造」パネル | `game/scripts/sulfuric_panel.gd`。タブ「実験台」「パイロット」「回収塔の試験」、右に研究ノートの列（R1 のパネルと同じ左・中・右の配置）。入口は実験台・研究ノート・施設の画面の見出しのボタン「硫酸の製造」 |

### 画面の構成
- **実験台**：左＝「試薬・器具」の棚（硫黄・硝石（ソーダ硝石）・水酸化ナトリウム水溶液（滴定用）・塩化バリウム水溶液・塩酸・純水の残量、ガラス鐘・燃焼さじ）と入力（硫黄・硝石・鐘の中の水・置いておく時間・鐘の温度・対照）。中央＝「ガラス鐘の中で燃やす」、観察、「沈殿の確認」と「希塩酸を加える」、滴定（滴下量・滴定する・pH と終点までの滴下量）、「硫酸になった割合を計算する」と結果、注記（warning 色）、「この運転を研究ノートに記録」。
- **パイロット**：左＝硫黄源（自然硫黄／黄鉄鉱）、空気・硝石・室の容積・室の温度・水蒸気、脱硝塔（チェックボックス＋設計の説明）、窒素酸化物の回収塔（R2 の形式の選択に「使わない」を加えたもの＋段数）。中央＝記録からの推定、「パイロット運転を実行」、結果 5 行、水不足の注記（warning 色）、「この運転を研究ノートに記録」。
- **回収塔の試験**：左＝塔の形式（R2 の部品）・段数／充填の高さ・温度・対照。中央＝「回収塔の試験」、入口・出口の窒素酸化物と回収率（±不確かさ）、記録。

## 2. lab（`chemifacta-lab`）

- `Lab::new_sulfuric(bench, seed)`：M3c の熱の代理（brine モード）＋CH1a の水溶液の平衡。manifest に `CH1a-sulfur-aqueous-ideal-298.15K` と CH1a データの指紋を足し、`Lab::replay` はこの印で硫酸モードを選ぶ（brine の判定より先）。process の `ProcessModel::lead_chamber()` は一度だけ読み込む（`OnceLock`）。
- 硫酸モードの平衡：水のある容器は core の `speciate(mix, 0.0)`。298.15 K 以外・扱えない化学種は平衡を出さず警告（pH なし）。沈殿の白色に BaSO3・NOHSO4・NaNO3 を足した（ほかのモードでは現れない）。
- **鐘の空気と部屋の大気**：鐘の空気（指定温度・1 atm）は部屋の空気で、持ち上げると鐘の中の気体は部屋へ戻る。ベンチの元素の収支は、この交換量（空気の O・N − 残った気体の元素）を `Warning::SulfuricAcid(BellJar)` に持たせ、`execute` の保存則の期待値に足す（M3c の CO2 交換と同じ仕組み）。core の `bell_jar` 自身も元素の保存を確かめている。熱は既存の流儀で等温の湯浴として計上し、物理的な発熱は backend の評価にだけ残す。
- 新しい `Operation`：`BurnInBellJar{sulfur_stock,nitre_stock,water_stock,jar,spoon,dish,sulfur_kg,nitre_kg,water_kg,seconds,temperature_k}`（SI 単位）、`TestSulfatePrecipitate{from,tube,barium,acid,aliquot_fraction,barium_m3,acid_m3}`、`CalculateSulfateFraction{dish,titrant,titrant_mol_per_m3,sulfur_basis_kg,endpoint_tolerance_mol,endpoint_volume_m3}`、`RunLeadChamberPilot{conditions}`、`TestNitrousAbsorber{conditions}`。
- 新しい `ObservationKind`：`BlueFlame`・`PungentGasFilled`・`ReddishBrownGas`・`LiquidDropsOnGlass`・`WhiteCrystalsOnGlass`・`PrecipitateDissolvedInAcid`・`PrecipitateRemainedInAcid`・`ChamberCrystals`。`Unit::KilogramPerDay`。`Warning::SulfuricAcid(Box<SulfuricEvaluation>)` は backend の真値（`player_view` では ApproximateModel の注記になる）。
- 割合の計算：`値 = 終点の体積 × c(NaOH) / 2 / 滴定した割合 / (量り取った硫黄 / M(S))`。最大誤差 = 体積の読み 2 回の最大誤差 ＋ 終点法の許容差 0.00005 mol（R1 と同じ暫定値）。量り取った硫黄と違う基準、記録された分取以外に鐘の水を取り出した場合、pH の後に物理操作をした場合、ビュレットの読みと違う終点は拒否する。対照（硫黄 0 g）は、比べる実験の硫黄の量を基準に計算できる。
- 計器（すべて [暫定] のシナリオの仮定）：体積計 分解能 0.01 mL、pH 計 0.01。パイロットの「硫酸になった割合」分解能 0.001・乱雑誤差 ±0.001、「酸の濃度」0.001・±0.002、「硝石の消費」0.0001（量った値）、排ガス 0.001 kg/日・±0.002。窒素酸化物の分析計 分解能 1e−5・±1e−5（モル分率）。
- 回収塔の試験：空気 1 mol に NO・NO2 各 0.005 mol、78% の硫酸 1 kg、10 分 [暫定]。回収率は入口・出口の読みだけから `1 − [y出/(1−y出)]/[y入/(1−y入)]`（担体の空気は吸収で変わらない）、誤差は読みの区間から。対照は窒素酸化物を含まない空気（入口の読みが 0 と誤差内）。
- 在庫：`stock_mol(bench)`（S・NaNO3・H2O・BaCl2・HCl・NaOH の残り mol）。操作の前後の差が「この操作で使った試薬の量」。

## 3. research（`chemifacta-research`）

### 共通にしたもの（方針）
- **研究の状態**：R1 の `RecoveryStudy` の 7 欄（claim・prediction・baseline・validation・control・latest・readings）と、主張・事前予測・検証・再現・パイロットの前提の扱いを `study::StudyState` に切り出した。`RecoveryStudy` と `SulfuricStudy` はどちらも `#[serde(transparent)]` でこれを包むので、R1 の保存は 1 バイトも変わらない（R1 の research・Godot のテストで確認）。
- **パイロットの規則**：`EvidenceRole::Pilot{prediction,baseline}` を新設した（パイロットの**測定値**を指す）。`pilot_limits` の共通部分（ラボの検証と再現が予測より前、予測がパイロットより前、独立性、予測との一致）は R1 の `RecoveryPilot` と同じコードを通り、分野ごとの照合（記録の種類・条件・比べる量）だけを分けた。R1 の判定の順序と内容は変えていない。
- **予測の補間**：R2 の集約（独立な読みの平均と不確かさ）と一軸の線形補間を `measured_estimate` に移し、R2 の `predict_recovery` と `predict_lead_chamber` が同じ関数を使う（R2 のテストで確認）。
- 共通にしなかったもの：R1 の `RecoveryRun`（モデルの推定値の要約）と R1/R2 の読みの種類の照合は R1 専用のまま。無理に統合すると R1 の保存の照合が変わるため。

### 硫酸の記録
- `Notebook::insert_sulfuric_lab` / `insert_sulfuric_pilot` / `insert_nitrous_test`：`Lab::replay` で完全に再生してから取り込む。ノートの `sulfuric_runs`（空なら保存に出ない。旧保存はバイト一致）に鐘の条件・パイロットの条件・試験塔の条件を持ち、読み込み時に記録の操作と照合する。
- `SulfuricStudy`：`record_lab(note, record, metadata, control)`（読み＝計算した割合。計算していなければ沈殿の結果。対照は沈殿の結果）、`record_absorber_test`、`add_claim`、`predict(low, high)`、`validate`、`reproduce`、`link_precipitate`（「観察・測定」：沈殿の結果を関連の証拠として結ぶ。段階は上げない）、`record_pilot`（パイロットの証拠）、`record_pilot_run`（証拠にしない記録）、`assessment`。
- 段階（R1 と同じ規則）：主張と基準の読み→候補。事前予測→（予測の後の）対照：硝石なしで燃やし沈殿が溶ける（`ExpectedOutcome::Observation(PrecipitateDissolvedInAcid)`）→別の日の独立な実験が予測の区間に入る→検証済み。同じ手順・別の分取の再実験が最大誤差の区間で重なる→再現性確認済み。その後のパイロットの事前予測→予測の後のパイロット運転の「硫酸になった割合」が予測に入る→工業的に確立済み。パイロットはラボと同じく硝石ありで運転していること（なしならば ConditionsDiffer）。閉じた鐘と流れの室は条件が違うので、パイロットの値をラボの値と直接は比べない（R1 の酸の捕集とパイロットの総回収率と同じ扱い）。
- 回収塔の試験の主張は、窒素酸化物を含まない空気の対照で検証済み・再現性確認済みまで進む。パイロットは回収率を測らないので、回収塔の主張は工業的に確立済みにならない（残課題）。

### 予測（R2 の規則）
- `Notebook::predict_lead_chamber(&LeadChamberQuery) -> LeadChamberPrediction`：`Unmeasured`（パイロットの記録が 1 つもない）、`Unsupported`（記録はあるが同じ点も一軸の挟み込みもない）、`Estimate{conversion, conversion_standard_uncertainty, conversion_maximum_error, nitre_per_100_sulfur, nitre_standard_uncertainty, records}`。
- 硫黄源・脱硝塔の有無・回収塔の形式と段数（高さ）は一致が必要。座標は空気比・硝石（硫黄 100 あたり）・**室の容積 ÷ 硫黄 kg/日**・室の温度・水蒸気比で、規模によらない（CH1a で t あたりの値が規模不変であることを確認済み）。
- 真のモデルを呼ばない。記録がない・範囲外のときは値を返さない（Rust のテスト `lead_chamber_predictions_come_from_records_only`、Godot のブリッジのテスト `predictions_are_never_filled_with_model_values`、Godot のスモークテスト）。推定値はプレイヤーの読み（計器の誤差つき）そのもので、真値とは一致しない。

## 4. Godot（`crates/chemifacta-godot`・`game/`）

- `SulfuricSession`（`src/sulfuric_session.rs`）：**数値とコードだけを返す**。文はパネルがカタログから組み立てる。`get_state`・`burn(setup_json, control)`・`test_precipitate`・`titrate(dose_ml)`・`calculate(endpoint_ml, sulfur_g)`・`record_lab(notebook, day)`・`create_claim`・`predict(expected, tolerance)`・`link_evidence(role)`（observation／validation／reproduction）・`run_pilot(conditions_json, day)`・`record_pilot`・`run_absorber_test(conditions_json, day)`・`record_absorber_test`・`prediction_view(notebook, conditions_json)`・`plant_prediction_view(notebook, conditions_json, sulfur_kg_per_day)`・`study_state`・`export_json`・`restore_json`。
- 予測の順序は R1 と同じ（予測の世代番号）。検証には「予測の後に燃やした実験」が要る。予測の前に運転したパイロットは、記録はできるが証拠にはならない（「この運転を研究ノートに記録」で記録だけになる）。
- 保存：`notebook_workspace.gd` の保存に `sulfuric_json` を足した（ない古い保存はそのまま読める）。読み込みは全記録の再生と、ノートの公開記録との一致を確かめてから確定する。
- 研究ノートの画面：操作名・観察・容器・計器・条件名・単位（kg/日、m³）に硫酸の項目を足した。保存に入る原文（目的「硫酸の製造」、手法「ガラス鐘の中で燃やす」「鉛室法」「回収塔の試験」、自動記入の 5 文）は `saved_text.gd` でカタログの表示に対応付けた。
- 共有部品の小さな変更：`contactor_picker.gd` に `none_label`（指定したときだけ最初の項目を「使わない」として選べる。R2 の画面は従来どおり）。

## 5. 保存と再生

- 実験台・パイロット・回収塔の試験はどれも `ExperimentRecord`（初期のベンチ・乱数の種・manifest・全操作と結果）として保存し、`Lab::replay` で同じ操作を実行して結果をビット単位で照合する（改ざんした測定値・保存は拒否。Rust と Godot のテストで確認）。
- ノートには公開の操作と読みだけが入る（`NotebookRecord::from_lab`）。真値（`SulfuricEvaluation`）・在庫・乱数の種はノートに入らない。
- 決定論：同じ条件・同じ種で同じ結果（lab のテスト）。計器の乱雑誤差は種つきの SplitMix64。

## 6. テスト

### Rust（追加）
| 確かめたこと | テスト |
|---|---|
| 硫黄だけ→沈殿は溶ける、硝石あり→赤褐色の気体と残る沈殿。公開の結果に真値がない | lab `bench_precipitate_dissolves_without_nitre_and_remains_with_nitre` |
| 滴定の割合はプレイヤーの算術（真値でない）、基準・終点の不一致の拒否、真値は誤差の範囲、保存→読込→同じ結果、改ざんの拒否、有限の在庫 | lab `titration_fraction_uses_readings_and_replays_exactly` |
| 硝石なしの割合（亜硫酸の分）、硫黄 0 g の対照は 0 と誤差内 | lab `blank_and_no_nitre_titrations` |
| パイロットと回収塔の試験の再生・決定論、硝石なしで 0、水不足で結晶、回収率の読みは真値を区間に含む、対照、普通のベンチでは実行できない | lab `pilot_and_absorber_test_are_replayable_measurements` |
| 知識の段階：候補→検証済み→再現性確認済み→工業的に確立済み、保存の往復とサイドカーの照合、改ざんの拒否 | research `knowledge_stages_follow_the_r1_rules_up_to_industrial` |
| 予測より前の記録は検証にならない（PredictionNotPrior）、対照なしの同じ手法は検証にならない | research `validation_needs_a_prior_prediction_and_the_pilot_a_prior_pilot_prediction` |
| 記録なし→Unmeasured、点は読みそのもの（真値でない）、工場規模の同じ点、範囲外・塔の違い→Unsupported、一軸の補間、決定論 | research `lead_chamber_predictions_come_from_records_only` |
| 回収塔の試験の主張の検証、旧ノートに新しい欄が出ない、別種の記録の拒否 | research `absorber_tests_and_old_notebooks` |
| 公開の状態に真値がない、予測を真値で埋めない | godot `public_state_holds_no_model_truth`、`predictions_are_never_filled_with_model_values` |

R1/R2 の既存テストは変更していない（共通化の後もすべて通る）。

### Godot（`game/tests/ch1c1_smoke_test.gd`、`tools/test-godot.sh` に登録）
硫黄だけを燃やす → 沈殿は溶ける／硝石を加えて燃やす → 沈殿は残る → 滴定（pH の読みだけで滴下量を決める）→ 割合を計算 → 研究ノートに記録 → 主張と事前予測 → 対照（硝石なし）→ 再実験で検証 → 再現 → 観察の証拠（段階は上がらない）→ パイロット（記録なし→「まだ測っていません」、予測の前の運転は証拠にならない、予測の後の運転→工業的に確立済み）→ 水不足の注記 → 範囲外の条件は推定しない → 回収塔の試験 → 研究ノートの画面に主張と段階 → 保存の往復（セッション・ワークスペース）と改ざんの拒否。各画面で、表示中の文字に内部名・コード・TODO・差し込み記号が出ないことを確かめる。

### 実行した確認（最終）
§9 の最終記録を参照。

## 7. スクリーンショット（1280×720、`tools/capture-ch1c1.sh [--skip-build]`）

| 内容 | ファイル |
|---|---|
| 実験台：硫黄だけ（青い炎・刺激臭、沈殿は溶けた） | [ch1c1-bench-sulfur-only.png](screenshots/ch1c1-bench-sulfur-only.png) |
| 実験台：硝石あり（赤褐色の気体・液の滴） | [ch1c1-bench-nitre.png](screenshots/ch1c1-bench-nitre.png) |
| 沈殿の確認（沈殿は溶けずに残った） | [ch1c1-precipitate.png](screenshots/ch1c1-precipitate.png) |
| 滴定と割合の計算 | [ch1c1-titration.png](screenshots/ch1c1-titration.png) |
| パイロット（記録からの推定、結果、工業的に確立済み） | [ch1c1-pilot.png](screenshots/ch1c1-pilot.png) |
| 水不足の注記（範囲外の条件は推定しない） | [ch1c1-water-short.png](screenshots/ch1c1-water-short.png) |
| 回収塔の試験（入口・出口・回収率±） | [ch1c1-absorber-test.png](screenshots/ch1c1-absorber-test.png) |
| 研究ノートの段階（パネル） | [ch1c1-notebook-stage.png](screenshots/ch1c1-notebook-stage.png) |
| 研究ノートの画面（主張と段階の一覧） | [ch1c1-notebook-claims.png](screenshots/ch1c1-notebook-claims.png) |

## 8. TODO(仮) と仮の判断

画面に `TODO(仮)` の文言は **0 件**（設計書と既存カタログの文言だけを使った）。次は設計書にない **配置・書式の仮の判断**で、コーディネーターの確認が要る：

1. パイロットの結果 5 行に「（±{不確かさ}）」を付けた（設計書の回収塔の結果と同じ形。指示書の「測定には不確かさを付ける」に合わせた）。例：「硫酸になった割合 100.0%（±0.06）」。
2. 回収塔の試験の「入口の窒素酸化物 {値}」「出口の窒素酸化物 {値}」の値は体積分率の %（例「0.990%」）で表示した。
3. 記録からの推定の「（±{不確かさ}）」は % の数値だけ（「（±0.06）」）。
4. 脱硝塔は形式の選択がないので、「使わない／使う（{形式}）」ではなく、見出し「脱硝塔」＋設計の説明＋チェックボックス「脱硝塔」にした。
5. 窒素酸化物の回収塔は R2 の形式の選択の最初の項目を「使わない」にした（R2 の画面では従来どおり選べない「既定の条件（記録なし）」）。
6. 実験台の棚の見出しは既存の「試薬・器具」、残量は「19.50 g」「500.00 mL」の書式。塩化バリウム・塩酸・純水は既存の試薬名（「塩化バリウム水溶液 ／ BaCl₂」「塩酸 ／ HCl」「純水 ／ H₂O」）。
7. 滴定の操作の上の試薬名は設計の「水酸化ナトリウム水溶液（滴定用）」。滴定の読みは R1 と同じ文（「pH …／終点までの滴下量 … mL（±0.01 mL）」）をカタログに別キーで置いた。
8. 沈殿ができなかったとき（水がない等）は既存の「目立った変化なし」。
9. 研究ノートの条件名：「硫黄」「硝石（ソーダ硝石）」「空気」「室の容積」（設計の入力欄の語）、硫黄 100 あたりの硝石は「硝石の消費」。試験管は既存の「試験容器 A」、鉛室の運転の容器名は「鉛室」、試験塔は「窒素酸化物の回収塔」。
10. 予測の入力は R1 の「予測値」「予測の誤差上限」に % の単位を付けた。回収塔の試験の実行ボタンはタブ名「回収塔の試験」。
11. 研究ノートでパイロットの観察「室の結晶」は、水不足の注記の文（設計）で表示した。
12. 検証・再現の自動記入は R1 の汎用文（「事前の予測と、別の試料で測った値を比べた」「同じ条件で独立に行った再実験と比べた」）。回収塔の試験の事前予測は R1 の「選んだ運転条件での回収率を、測る前に予測した」。
13. 「この操作で使った試薬の量」は状態（`reagents_used`）として返すだけで、画面には出していない（課金は CH1b）。

## 9. 最終記録（2026-11-10、main 5e69eb1 を取り込んだ後）

- `cargo build --workspace` 成功。`cargo test --workspace`：84 個のテストバイナリで 696 件成功・失敗 0（無視 1 件は既存の perf1 の記録用テスト `record_full_region_hashes`）。
- `cargo clippy --workspace --all-targets -- -D warnings` 警告なし、`cargo fmt --all -- --check` 差分なし。
- `python3 tools/check-ui-text.py`：UI TEXT PASS（1819 キー、未登録の日本語 0）。
- `tools/test-godot.sh` 全スイート終了 0：T1 TEXT、M2-G、M5 739、M5.2 536、M6-UI 730、M8 DATA 263／VIEW 75、M9 PROCESS 53／VIEW 23、M9.1 終了 5 ケース、M10G 90、M12UI 555、S SANDBOX 243、M14 121、SX1 85、OPS1 93、R1 263、R2 70、**CH1C1 339**、W2 88、W3 180。SCRIPT ERROR / ERROR / FAIL は 0。CH1c-1 の WARNING 1 件は、改ざんした保存を拒否したときの意図した診断。
- `tools/capture-ch1c1.sh --skip-build`：348 チェック成功（撮影時はスクロールの確認が増える）、9 枚を目視で確認。Godot 4.7.2 Compatibility／Mesa llvmpipe、1280×720。V-Sync 非対応のドライバーの WARNING のみ。
- 撮影時の値（参考。読みには計器の誤差を含む）：鐘（硫黄 0.5 g・硝石 0.2 g・水 20 mL・30 分・25 ℃）の割合 92.5%（終点 144.20 mL）。パイロット既定（硫黄・塔なし・硝石 8・12 m³・50 ℃・水蒸気 4 倍）で硫酸になった割合 100.0%、酸の濃度 64.3%。水蒸気 0.5 倍では 15.0% と水不足の注記。回収塔の試験（充填 2 m、25 ℃）の回収率 74.8%。
- Windows・Web/Wasm・実 GPU は未確認。

## 10. 残課題
- **課金の接続（CH1b）**：下の「CH1b へ渡す事項」。
- 回収塔の主張は工業的に確立済みまで進まない（パイロットが回収率を測らない）。パイロットに回収率の読みを足すかは設計の判断。
- パイロットの計器は [暫定] の仮定。乱雑誤差のため「硫酸になった割合」が 100% を少し超えて読めることがある（そのまま表示）。
- 鐘の熱は M3c の代理（等温の湯浴）。物理の発熱は backend の評価にだけある。
- 沈殿の確認は鐘の水の半分を使う固定の手順（割合の計算は記録された分取から）。分取の割合を選ぶ入力はない。
- 工場の運転の記録を予測に足す口（`insert_lead_chamber_factory` 相当）は CH1b／CH1c-2 で作る。
- 研究ノートの画面の条件の単位 `ChamberCubicMetre`（m³）を追加した。ほかの体積（mL 表示）とは別の単位として扱う。
- CH1a の残課題（室の容積・硝石の消費が史料より小さい、回収塔の背圧なし等）はそのまま。

## 11. CH1c-2 が使う API

- 予測：`chemifacta_research::sulfuric_acid::{LeadChamberQuery, LeadChamberPrediction}`、`Notebook::predict_lead_chamber(&LeadChamberQuery::plant(&conditions, sulfur_kg_per_day))`。`conditions.chamber_volume_m3` に工場の室の容積を入れる。Godot では `SulfuricSession.plant_prediction_view(notebook, conditions_json, sulfur_kg_per_day)`（`status`＝unmeasured／unsupported／estimate、`conversion`・`standard_uncertainty`・`maximum_error`・`nitre_per_100_sulfur`・`records`）。文言は設計の「あなたの記録からの推定：…」「この条件で硫酸になる割合は、まだ測っていません。」（カタログ `sulfuric_panel.prediction_estimate`／`sulfuric_panel.prediction_unmeasured`）と R2 の範囲外の文。
- 運転条件の選択肢：`Notebook::lead_chamber_records()`（記録 ID と条件）、`Notebook::sulfuric_pilot_conditions(record)`、主張の段階は `Notebook::assess_claim`（「研究ノートの検証済みの条件」「パイロットの記録：第 {日} 日」の候補づくり）。
- 工場の設定：`chemifacta_lab::sulfuric_acid::LeadChamberPilotConditions::settings(model)` が CH1a の `LeadChamberSettings`（パイロット規模）を返す。工場は `sulfur_kg_per_day` と室の容積を置き換えて同じ型で解く。

## 12. CH1b へ渡す事項（案 A：在庫と使用量まで。課金は CH1b）

- 返すもの：`SulfuricSession.get_state()` の `reagents_used`（実験台：ガラス鐘で燃やしてからの累計）、`pilot.reagents_used`、`absorber.reagents_used`。どれも `[{formula, mol}]`。
- 必要な関数の形（economy_session.rs）：
  ```rust
  /// The reagents of one bench operation or plant run, charged at the
  /// configured unit prices; returns the ledger entries.
  fn charge_sulfuric_reagents(economy: &mut Economy, used: &[(String /*formula*/, f64 /*mol*/)])
      -> Result<Vec<LedgerEntry>, EconomyError> // calls Economy::charge_reagent(formula, mol)
  ```
- 単位はすべて mol。入力欄は g／mL、セッションが mol に換算する。
  | 試薬 | formula | 単価の根拠 |
  |---|---|---|
  | 硫黄 | S | BAL2 の粗硫黄 6.30 銀/kg（史料 S2）→ 試薬の流儀（純分 kg 単価 × kg/mol × 5）で 6.30 × 0.03206 × 5 ≈ **1.0099 銀/mol** |
  | 硝石（ソーダ硝石） | NaNO3 | BAL2 に史料値なし → **推算が要る**（CH1b で出典を調べて決める。決めるまでは「推算」と明記） |
  | 塩化バリウム水溶液 | BaCl2 | 既存 50 銀/mol |
  | 塩酸 | HCl | 既存 0.3646 銀/mol |
  | 水酸化ナトリウム水溶液 | NaOH | 既存 0.79994 銀/mol |
  | 純水 | H2O | 既存 |
  | パイロットの原料 | S／FeS2、NaNO3、H2SO4（硝石の鍋の 78% の酸）、H2O（ボイラー水） | 試薬ではなく原料の単価（BAL2：硫黄 6.30 銀/kg、黄鉄鉱 1.18 銀/kg（鉱石）、H2SO4 純分 6 銀/kg、水 0.001 銀/kg）。×5 はしない |
- config.toml に S・NaNO3（試薬）の単価が要る。

## 13. 変更ファイル

- lab：`Cargo.toml`（process への依存）、`src/lib.rs`（硫酸モード・再生の判定・大気との交換・操作の振り分け）、`src/model.rs`（操作・観察・単位・警告）、`src/sulfuric_acid.rs`（ベンチ・在庫・操作の実装・パイロット・試験塔）、`src/test_tower.rs`（導出値の関数を crate 内に公開）、`tests/sulfuric_acid.rs`
- research：`src/study.rs`（新規、共通の研究の状態）、`src/measured_estimate.rs`（新規、共通の補間）、`src/sulfuric_acid.rs`（新規）、`src/ammonia_recovery.rs`・`src/recovery_prediction.rs`（共通化。動作と保存は不変）、`src/evidence.rs`（`EvidenceRole::Pilot`、パイロットの規則の分割、検証の照合）、`src/notebook.rs`（`sulfuric_runs`）、`src/operation.rs`・`src/procedure.rs`・`src/record.rs`（網羅 match、条件、単位）、`src/saved.rs`、`src/lib.rs`、`tests/sulfuric_acid.rs`
- godot：`src/sulfuric_session.rs`（新規）、`src/lib.rs`、`src/translation.rs`（保存の原文）
- game：`scripts/sulfuric_panel.gd`（新規）、`scripts/contactor_picker.gd`、`scripts/lab_bench.gd`・`scripts/research_notebook.gd`・`scripts/facility.gd`（入口・名前の表）、`scripts/notebook_workspace.gd`（保存）、`scripts/notebook_graph.gd`（単位）、`scripts/saved_text.gd`、`text/ja.csv`（74 キー追記）、`text/ja.ja.translation`（取り込みで再生成）、`tests/ch1c1_smoke_test.gd`（新規）
- tools：`capture-ch1c1.sh`（新規）、`test-godot.sh`（登録）
- docs：本書、`text/inline-exceptions.json`（保存の原文・差し込み名）、`text/catalog-review.md`（再生成）、`godot/screenshots/ch1c1-*.png`
