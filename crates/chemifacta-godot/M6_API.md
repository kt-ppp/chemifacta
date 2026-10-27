# M6 gdext 接続仕様

既存の `ClassDB.instantiate("LabSession")` / `NotebookSession` に加え、
`ClassDB.instantiate("ChallengeSession")` を登録する。すべて `RefCounted`。
成功時の各戻り値は以下の Dictionary。失敗は共通して
`{ok:false,error:{kind:String,message:String}}` で、内部診断や未知組成を含まない。

## ChallengeSession

| 署名 | 成功時の戻り値 |
| --- | --- |
| `start(seed:int)` | `{ok:true,state:ChallengeState}` |
| `get_player_state()` | `ChallengeState` |
| `submit(lab:LabSession,vessel:String)` | `{ok:true,report:InspectionReport,failure_messages:Array[String],state:ChallengeState}` |
| `submit_with_notebook(lab:LabSession,vessel:String,notebook:NotebookSession,context:Variant)` | `submit` と同じ。context は `{claim_id:int}` または整数ID |
| `export_json()` | `{ok:true,json:String}` |
| `restore_json(json:String)` | `{ok:true,state:ChallengeState}` |
| `record_inspection(notebook:NotebookSession,attempt:int,metadata:Dictionary)` | `{ok:true,record:NotebookRecord}` |

`ChallengeState` は `ok:true` と公開 `ChallengeView` のフィールド：
`id,title,client,request,provisional_note,component,conditions,inspections,total_funds,completed`。
`conditions` は `{minimum_mass_kg,minimum_nacl_mass_fraction}`。
履歴の各検査に公開測定だけから作った `failure_messages:Array[String]` を追加する。

`InspectionReport` は
`{attempt,component,mass_kg,nacl_mass_fraction,quality_findings,passed,reasons,reward}`。
測定値は `{value,resolution,standard_uncertainty,maximum_error}`。
質量はkg、純度は乾燥物基準の無次元分率。`quality_findings` は
`bitter` / `hygroscopic` / `cloudy_when_dissolved` の文字列配列で、商人の定性的所見だけを表す。
成分別の分析値・原因成分名・判定閾値は公開DTO、ノート、Godotの再生アーカイブに含めない。
`reward` は `{credited_funds,total_funds,knowledge_stage}`。
`reasons` は公開の `MeasuredMassBelowMinimum` /
`MeasuredNaclFractionBelowMinimum`。既存challenge crateのserde表記を維持する。
提出は試料を消費しない。ノートは提出時の公開知識だけを参照する。

## LabSession

`load_scenario("salt-lake-v1",seed:int)` を追加し、`{ok:true,state}` を返す。
`free-bench-v1`、`get_player_state`、`execute_json`、
`export_record_json`、`replay_record_json` は従来の署名を維持する。
両シナリオのstateに `heaters:[{id,maximum_power_w}]` を追加する。

塩湖の容器ID：`unknown-a,beaker,filtrate,waste,test-a,test-b,test-c,paper,gypsum-paper`。
試薬ID：`barium-chloride,sodium-carbonate,sodium-hydroxide,silver-nitrate,saturated-brine,water`。
計器IDは `balance`、加熱器IDは `heater`。表示ラベルには未知組成を使わない。
既存の容器DTO（容量・概算溶媒液量・温度・外観等）を維持する。

追加操作の `execute_json(JSON.stringify(...))` 入力：

```json
{"FlameTest":{"vessel":"unknown-a"}}
{"EvaporateFor":{"vessel":"beaker","seconds":10.0,"power_w":100.0}}
{"FilterWet":{"from":"beaker","filtrate":"filtrate","paper":"paper","retained_liquid_fraction":0.05}}
{"WashCrystals":{"paper":"paper","wash":"saturated-brine","waste":"waste","wash_water_kg":0.004,"displacement_fraction":0.98}}
```

数値は操作形式の例であり、製法・実測校正値を指定しない。
`execute_json` の結果は `{ok:true,report:PlayerReport,state}`。
表示ログの操作は `PlayerOperation` に射影し、母液付着率・置換効率を省く。
初期モデル設定は表示ログ・ノート・再生操作列に出さず、シナリオ構築時に復元する。
`ConfigureEquilibrium` 等のbackend設定はUI操作として受理しない。

## NotebookSession

`insert_challenge_record(challenge:ChallengeSession,attempt:int,metadata:Dictionary)` を追加。
`ChallengeSession.record_inspection` と同じ公開検査登録経路を使う。
metadataは既存 `insert_record` と共通：

```json
{
  "id":1,"date":{"day":1,"second_of_day":0},
  "purpose":"依頼主検査","method":"依頼主の品質検査","aliquot":"paper",
  "conditions":{},"notes":"",
  "sample_id":null,"template_id":null
}
```

公表された質量だけをkgの測定として登録する。純度・不確かさ・合否と原因名を含まない所見は
`InspectionReport.to_notebook_record` により数値付きノートに保持し、pH単位等へ偽装しない。

`save_template` / `derive_template` / `run_template` は署名を維持する。
新しい記録には元シナリオと各湿式操作の装置設定を公開レコードとは別に保存する。
再実験時はシナリオを作り直し、派生した公開条件と各操作の元装置設定を組み合わせる。
ノート保存ファイルには任意の `record_contexts` / `template_contexts` を追加する。
従来の両フィールドがないノートも読める。外部由来の湿式手順に装置設定がない場合は
推測で補わずエラーにする。

## 保存と検証

課題JSON形式は `chemifacta-m6-challenge-replay-v1`。
外形は `{format,seed:String,definition_fingerprint,attempts,verification}`。
各attemptは `{lab_replay:String,vessel,notebook:null|{notebook,claim_id},report}`。
`lab_replay` は既存の未知組成を含まない実験再生JSON、notebookは公開知識。
backendの `ChallengeSession`、提出在庫、真の純度、真の質量、RNG状態は公開しない。
内部状態から導く値は一方向の整合性チェックサムだけ。
復元は各実験・提出・測定・報酬を再計算し、全検査と最終チェックサムが一致してから置き換える。

1実験5000操作、操作入力16KiB、実験読込8MiB、課題1000提出、課題保存・読込8MiB。
課題の無効な提出・不正復元・保存上限エラーは乱数・資金・履歴を変更しない。
復元保証は同じモデル・ビルド・実行環境。チェックサムは不正防止機能ではない。

M6.1では飽和洗浄液を調製時に実験台と同じ25℃ Auto/Pitzer平衡で準備する。
時間蒸発は全容器の周囲熱交換と既存加熱器を進めるが、非加熱容器から水は蒸発しない。
自然蒸発は未実装。LABモデルをUI独自の計算で補正しない。

検証コマンド：`cargo test -p chemifacta-godot`（7件）、
`cargo clippy -p chemifacta-godot --all-targets -- -D warnings`、
`cargo fmt -p chemifacta-godot --check`。
Godot側の統合テスト・画面検証は親担当の `game/tests/challenge_smoke_test.gd` を使用する。

この担当の最終実行結果（2026-10-27）：Rustテスト7件成功、依存込み・全ターゲットの
Clippy警告0、fmt成功、所有範囲の差分空白検査成功。
修正版soをビルド後、Godot 4.7.2 headlessで親担当のM6テスト227項目と
既存M5.2テスト418項目が終了0で成功し、`SCRIPT ERROR:` / `ERROR:` / `FAIL:` はなかった。
途中の失敗は、塩湖の外観取得に通常Labを使ったCp非対応と、公開再生一覧キー名の
検査用禁止語との衝突で、いずれも修正後に上記を再実行した。
実描画・キャプチャは親担当が実施する。追加画像・外部素材・有料物は不要、commitは未実施。
