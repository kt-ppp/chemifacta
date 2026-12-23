# TUT3 選んだ物を確かめて進むチュートリアル — 実装の記録

設計：[docs/design/ph3i-materials-and-tut3.md](../design/ph3i-materials-and-tut3.md) 3 章。前提：[TUT1.md](TUT1.md)・[TUT2.md](TUT2.md)。

## 1. 決まりと仕組み

- 本文が決まった物を選ぶよう求める手順は、**その物が選ばれたときだけ**進む。違う物のときは、手順はそのまま（もう一度押せば、そのときの選びを確かめ直す）。
- 手順の定義（`data/tutorial/*.toml`）に 2 つの項目を足した。
  - `expect = "check:<名前>"`：押して進む手順（`advance = "press"`、または `press`）で、押した後（その押した操作が済んだ後）にこの確かめが成り立っているときだけ進む。
  - `[[tutorial.step.keep]]`（`check`・`back`）：この手順にいる間、確かめが成り立ち続けていること。成り立たなくなったら `back` 番目の手順（その物を選ぶ手順）へ戻る。確かめは画面を見るたび（6 フレームごと）に、手順の画面が開いている間だけ行う。手順を見返しているとき・アドバイザーから開いたときは戻さない（自由に見られる）。
  - Rust（`crates/chemifacta-godot/src/tutorial_data.rs`）が読み込み時に検査する：`expect`・`keep.check` は知っている確かめで、`keep.back` は手順より前の番号。試験もある。
- 確かめ（`tutorial_manager.gd` の `_check`）：

| 確かめ | 中身 |
|---|---|
| `bench_source_sample` | 実験台の「移す元」が試料の容器（試薬棚の `unknown-…`） |
| `bench_destination_empty` | 「移す先」が空のビーカー（`beaker…` で中身がない） |
| `bench_observe_drafted` | 下書きに、試料の観察が入っている |
| `bench_transfer_drafted` | 下書きに、試料から空のビーカーへの移す操作（量りながら加える操作も）が入っている |
| `works_kind_logging_camp` | 建てる欄で選んでいる施設が伐採所 |
| `great_work_chosen` | 大事業を 1 つ受けている |
| `routes_material_page` | 製法の画面で、図の材料を押して開いた品のページにいる |
| `routes_route_chosen` | 製法の画面で開いた最初の品の製法を、選んでいる |

## 2. 直した手順（設計 3.2）

| 手順 | 前 | 今 |
|---|---|---|
| `first_experiment` 2 観察する | 押せば進む | 試料の観察が下書きに入ったとき（ビーカーの観察では進まない） |
| `first_split` 1 移す元を選ぶ | どの容器でも進む | 試料の容器を選んだとき |
| `first_split` 2 移す先を選ぶ | どの容器でも進む | 空のビーカーを選んだとき。移す元を変えたら 1 へ戻る |
| `first_split` 3 移す | 押せば進む | 上の 2 つが選ばれていて、移す操作が下書きに入ったとき。変えたら 1・2 へ戻る |
| `first_build` 2 施設を選ぶ（伐採所） | 何を選んでも進む | 伐採所を選んだとき。地点が森でなくなったら 1 へ戻る |
| `first_build` 3 建てる | 建ったとき | 同じ。施設を変えたら 2 へ、地点が森でなくなったら 1 へ戻る（建てる手順の間に別の施設へ変えたら戻る） |

| `great_works` 3 大事業を選ぶ（3.3） | ▶か `GreatWorkPick` で進む | 大事業を 1 つ受けたときだけ進む（▶は出ない）。受けると、その大事業の最初の品の「製法」の画面が開き、続く 3 手順（図を見る・材料の名前を押す・製法を選ぶ）が出る |

`great_works` は 6 手順になった：フェーズ → 次のフェーズ → 大事業を選ぶ → 作り方を見る → 材料の手に入れ方（`routes_material_page`）→ 製法を選ぶ（`routes_route_chosen`）。後ろの 3 つは `screen = "routes"`。「製法を選ぶ」では、材料のページを開いているときは「戻る」に枠が付き、品のページに戻ると「この製法で進める」に枠が付く。

## 3. 全部の手順の照合表

全 124 手順（はじめの手順 と 画面ごとの手順）を 1 つずつ見て、本文が求めることと進む条件が合っているかを確かめた。**合わなかったもの**は上の表の「直した」だけ。
本文が「どれでもよい」「見るだけ」の手順（記録の行を押す、表示を切り替える、など）は今のまま。実験の画面ごとの手順は、本文が名指しするボタン（`press`）を押しても進むが、試料・原料の選びは確かめない（本文が物を指定しないため）。
「都市に近い森」（`first_build` 1）の「都市に近い」は確かめていない（`forest_site` は森があるかだけ）。

| 手順 | 題 | 本文が求めること | 進む条件 | 判定 |
|---|---|---|---|---|
| `first_camera` 1 | CHEMIFACTA へようこそ | 読む | ▶／OK | 合う |
| `first_camera` 2 | カメラを動かす | タスク：地図を動かす | タスクの状態：地図を動かす（`camera_pan`）・向きを変える（`camera_rotate`）・拡大・縮小する（`camera_zoom`） | 合う |
| `first_lab` 1 | 実験台を開く | 画面が開く | `screen:lab_bench` | 合う |
| `first_experiment` 1 | 試料を選ぶ | 名指しのボタンを押す | `Reagent_unknown-a` を押す | 合う |
| `first_experiment` 2 | 観察する | 観察が下書きに入る（試料の観察） | `ObserveButton` を押し、試料の観察が下書きに入ったとき | **直した**（前：押せば進む（容器は何でも）） |
| `first_experiment` 3 | 実行する | 状態の変化 | `check:research_requested` | 合う |
| `first_experiment` 4 | 結果を見る | タスク：実験を実行する | タスクの状態：実験を実行する（`check:research_finished`）・研究ノートを開く（`screen:research_notebook`） | 合う |
| `first_records` 1 | 記録を選ぶ | どれでもよい（押す対象を指定しない） | `Record_*` を押す | 合う |
| `first_records` 2 | 詳しく読む | 読む | ▶／OK | 合う |
| `first_split` 1 | 移す元を選ぶ | 移す元に試料の容器を選ぶ | `SourceVessel` で試料の容器を選んだとき | **直した**（前：どの容器でも進む） |
| `first_split` 2 | 移す先を選ぶ | 移す先に空いているビーカーを選ぶ | `DestinationVessel` で空のビーカーを選んだとき。移す元が試料でなくなったら 1 へ戻る | **直した**（前：どの容器でも進む） |
| `first_split` 3 | 移す | 指定量を移す | `TransferButton` を押し、試料から空のビーカーへの移す操作が下書きに入ったとき。移す元・先が変わったら 1・2 へ戻る | **直した**（前：押せば進む） |
| `first_split` 4 | 実行する | 状態の変化 | `check:research_requested` | 合う |
| `first_split` 5 | 試料を分ける | タスク：試料をビーカーへ移す | タスクの状態：試料をビーカーへ移す（`seen`） | 合う |
| `first_survey` 1 | 地図を開く | 画面が開く | `screen:region_map` | 合う |
| `first_survey` 2 | 地点を選ぶ | どれでもよい（押す対象を指定しない） | `RegionMap` を押す | 合う |
| `first_survey` 3 | 試料を採る | タスク：試料の採取を頼む | タスクの状態：試料の採取を頼む（`check:survey_requested`）・報告を受け取る（`check:survey_received`） | 合う |
| `first_build` 1 | 地点を選ぶ | 状態の変化 | `check:forest_site` | 合う |
| `first_build` 2 | 施設を選ぶ | 伐採所を選ぶ | `WorksKind` で伐採所を選んだとき。地点が森でなくなったら 1 へ戻る | **直した**（前：何を選んでも進む） |
| `first_build` 3 | 建てる | 建てる | 伐採所が増えたとき。選んだ施設が伐採所でなくなったら 2 へ、地点が森でなくなったら 1 へ戻る | **直した**（前：伐採所が増えたとき（施設の変更では戻らなかった）） |
| `first_warehouse` 1 | 木材を売る | タスク：時間を進める | タスクの状態：時間を進める（`check:day_advanced`）・倉庫の木材を売る（`check:wood_sold`） | 合う |
| `first_ledger` 1 | 帳簿を開く | 画面が開く | `screen:ledger` | 合う |
| `first_ledger` 2 | 帳簿を読む | 読む | ▶／OK | 合う |
| `first_orders` 1 | 発注を開く | 画面が開く | `screen:orders` | 合う |
| `first_orders` 2 | 特別発注とは | 読む | ▶／OK | 合う |
| `first_planet` 1 | 惑星の地図を開く | 画面が開く | `screen:planet` | 合う |
| `first_planet` 2 | ほかの地域 | 読む | ▶／OK | 合う |
| `first_planet` 3 | はじめの手順はここまで | 読む | ▶／OK | 合う |
| `first_planet` 4 | 大事業 | 読む | ▶／OK | 合う |
| `region` 1 | 地点を調べる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `RequestRegionSurvey` を押す | 合う（選ぶ物の指定なし） |
| `region` 2 | 施設へ移動する | 名指しのボタンを押す | `FocusSaltFacility` を押す | 合う |
| `region` 3 | 施設を開く | 読む（名指しのボタンは押してもよい） | ▶／OK、または `OpenSaltFacility` を押す | 合う（選ぶ物の指定なし） |
| `region_map` 1 | 表示を切り替える | 読む（名指しのボタンは押してもよい） | ▶／OK、または `MapMode_*` を押す | 合う（選ぶ物の指定なし） |
| `region_map` 2 | 地点を選ぶ | どれでもよい（押す対象を指定しない） | `RegionMap` を押す | 合う |
| `region_map` 3 | 凡例 | 読む | ▶／OK | 合う |
| `lab_bench` 1 | 試薬棚 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `Reagent_*` を押す | 合う（選ぶ物の指定なし） |
| `lab_bench` 2 | 容器 | 読む | ▶／OK | 合う |
| `lab_bench` 3 | 操作 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `OperationTabs/*` を押す | 合う（選ぶ物の指定なし） |
| `lab_bench` 4 | 下書きの手順 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `ResearchRequest` を押す | 合う（選ぶ物の指定なし） |
| `lab_bench` 5 | この実験の記録 | 読む | ▶／OK | 合う |
| `lab_bench` 6 | 実験の画面 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `ExperimentScreens` を押す | 合う（選ぶ物の指定なし） |
| `notebook` 1 | 記録の詳細 | 読む | ▶／OK | 合う |
| `notebook` 2 | 比べる | 読む | ▶／OK | 合う |
| `notebook` 3 | わかったことを記録する | 読む | ▶／OK | 合う |
| `notebook` 4 | 事故の記録 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `OpenIncidentLog` を押す | 合う（選ぶ物の指定なし） |
| `research_jobs` 1 | 研究所の作業 | 読む | ▶／OK | 合う |
| `research_jobs` 2 | 作業の一覧 | 読む | ▶／OK | 合う |
| `location` 1 | 研究の前と後を比べる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `LocationStage_*` を押す | 合う（選ぶ物の指定なし） |
| `location` 2 | 候補地 | 読む | ▶／OK | 合う |
| `location` 3 | 合計 | 読む | ▶／OK | 合う |
| `location` 4 | 建てる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `BuildRegionalFactory` を押す | 合う（選ぶ物の指定なし） |
| `factories` 1 | 工場の一覧 | どれでもよい（押す対象を指定しない） | `RegionalFactory_*|RegionalWorks_*` を押す | 合う |
| `factories` 2 | 工場の詳細 | 読む | ▶／OK | 合う |
| `transport` 1 | 交通の種類 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `TransportKind` を押す | 合う（選ぶ物の指定なし） |
| `transport` 2 | 起点 | どれでもよい（押す対象を指定しない） | `TransportPickStart` を押す | 合う |
| `transport` 3 | 終点 | どれでもよい（押す対象を指定しない） | `TransportPickEnd` を押す | 合う |
| `transport` 4 | 建設 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `TransportBuild` を押す | 合う（選ぶ物の指定なし） |
| `facility` 1 | 装置を置く | 読む（名指しのボタンは押してもよい） | ▶／OK、または `PlaceUnit` を押す | 合う（選ぶ物の指定なし） |
| `facility` 2 | 計算する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `CalculateProcess` を押す | 合う（選ぶ物の指定なし） |
| `facility` 3 | 売り先 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `SellMarket` を押す | 合う（選ぶ物の指定なし） |
| `orders` 1 | 発注の一覧 | 読む | ▶／OK | 合う |
| `orders` 2 | 受注する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `AcceptOrder` を押す | 合う（選ぶ物の指定なし） |
| `orders` 3 | 納める | 読む（名指しのボタンは押してもよい） | ▶／OK、または `SubmitChallenge` を押す | 合う（選ぶ物の指定なし） |
| `ledger` 1 | 帳簿 | 読む | ▶／OK | 合う |
| `ledger` 2 | 借入れ | 読む | ▶／OK | 合う |
| `planet` 1 | 地域を選ぶ | どれでもよい（押す対象を指定しない） | `PlanetMap` を押す | 合う |
| `planet` 2 | 調査隊を送る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `SendExpedition` を押す | 合う（選ぶ物の指定なし） |
| `planet` 3 | 拠点を置く | 読む（名指しのボタンは押してもよい） | ▶／OK、または `EstablishBase` を押す | 合う（選ぶ物の指定なし） |
| `planet` 4 | 物を送る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `OpenSendDialog` を押す | 合う（選ぶ物の指定なし） |
| `exp_ammonia` 1 | 条件を決める | 読む（名指しのボタンは押してもよい） | ▶／OK、または `ApplyRecoveryConditions` を押す | 合う（選ぶ物の指定なし） |
| `exp_ammonia` 2 | 蒸留する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `DistillAmmonia` を押す | 合う（選ぶ物の指定なし） |
| `exp_ammonia` 3 | 回収率を読む | 読む（名指しのボタンは押してもよい） | ▶／OK、または `CalculateAmmoniaRecovery` を押す | 合う（選ぶ物の指定なし） |
| `exp_sulfuric` 1 | 原料を確かめる | 読む | ▶／OK | 合う |
| `exp_sulfuric` 2 | 燃やす | 読む（名指しのボタンは押してもよい） | ▶／OK、または `BurnInBellJar` を押す | 合う（選ぶ物の指定なし） |
| `exp_sulfuric` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `TestSulfatePrecipitate|TitrateSulfuric` を押す | 合う（選ぶ物の指定なし） |
| `exp_metallurgy` 1 | 試料を量る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `WeighSample` を押す | 合う（選ぶ物の指定なし） |
| `exp_metallurgy` 2 | 炉と分析 | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_metallurgy` 3 | 結果を読む | 読む | ▶／OK | 合う |
| `exp_ceramics` 1 | 配合する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `WeighBatch|WeighBody` を押す | 合う（選ぶ物の指定なし） |
| `exp_ceramics` 2 | 焼く | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_ceramics` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `ObserveGlass` を押す | 合う（選ぶ物の指定なし） |
| `exp_soap` 1 | 原料を量る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `WeighInto` を押す | 合う（選ぶ物の指定なし） |
| `exp_soap` 2 | 作る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_soap` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `Titrate|DoseSoap` を押す | 合う（選ぶ物の指定なし） |
| `exp_fertilizer` 1 | 選ぶ | 読む | ▶／OK | 合う |
| `exp_fertilizer` 2 | 作る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_fertilizer` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `TitrateAcid` を押す | 合う（選ぶ物の指定なし） |
| `exp_water` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `WaterReceive` を押す | 合う（選ぶ物の指定なし） |
| `exp_water` 2 | 分析する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `WaterAnalyze` を押す | 合う（選ぶ物の指定なし） |
| `exp_water` 3 | 結果を読む | 読む | ▶／OK | 合う |
| `exp_electro` 1 | 選ぶ | 読む | ▶／OK | 合う |
| `exp_electro` 2 | 組み立てる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_electro` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `ObserveBattery|WeighBattery` を押す | 合う（選ぶ物の指定なし） |
| `exp_organic` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `OrganicPour` を押す | 合う（選ぶ物の指定なし） |
| `exp_organic` 2 | 分留する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `OrganicDistillTar|*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_organic` 3 | 確かめる | 読む | ▶／OK | 合う |
| `exp_high_pressure` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `HpWeigh` を押す | 合う（選ぶ物の指定なし） |
| `exp_high_pressure` 2 | 気体を扱う | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_high_pressure` 3 | 分析する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `TabHpAnalysis` を押す | 合う（選ぶ物の指定なし） |
| `exp_polymer` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `RubberWeigh` を押す | 合う（選ぶ物の指定なし） |
| `exp_polymer` 2 | 作る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_polymer` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `RubberAssay|RubberStretch` を押す | 合う（選ぶ物の指定なし） |
| `exp_petroleum` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `PetroleumWeigh` を押す | 合う（選ぶ物の指定なし） |
| `exp_petroleum` 2 | 蒸留する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `PetroleumDistill|*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_petroleum` 3 | 確かめる | 読む（名指しのボタンは押してもよい） | ▶／OK、または `TabPetroleum_tests` を押す | 合う（選ぶ物の指定なし） |
| `exp_fermentation` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `FermWeigh` を押す | 合う（選ぶ物の指定なし） |
| `exp_fermentation` 2 | 進める | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_fermentation` 3 | 測る | 読む（名指しのボタンは押してもよい） | ▶／OK、または `FermTestPolarimeter|FermTestBalling` を押す | 合う（選ぶ物の指定なし） |
| `exp_pharma` 1 | 選ぶ | 読む | ▶／OK | 合う |
| `exp_pharma` 2 | 実行する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `PharmaRun_*` を押す | 合う（選ぶ物の指定なし） |
| `exp_pharma` 3 | 試験する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `PharmaRunTest` を押す | 合う（選ぶ物の指定なし） |
| `exp_food` 1 | 選ぶ | 読む | ▶／OK | 合う |
| `exp_food` 2 | 実行する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `FoodRun_*` を押す | 合う（選ぶ物の指定なし） |
| `exp_food` 3 | 試験する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `FoodRunTest` を押す | 合う（選ぶ物の指定なし） |
| `exp_advanced` 1 | 選ぶ | 読む（名指しのボタンは押してもよい） | ▶／OK、または `AdvTransfer` を押す | 合う（選ぶ物の指定なし） |
| `exp_advanced` 2 | 操作する | 読む（名指しのボタンは押してもよい） | ▶／OK、または `*DraftRequest|*RequestDraft` を押す | 合う（選ぶ物の指定なし） |
| `exp_advanced` 3 | 結果を読む | 読む（名指しのボタンは押してもよい） | ▶／OK、または `Adv_ph_density` を押す | 合う（選ぶ物の指定なし） |
| `great_work_intro` 1 | 大事業 | 読む | ▶／OK | 合う |
| `great_works` 1 | フェーズ | 読む | ▶／OK | 合う |
| `great_works` 2 | 次のフェーズ | 読む | ▶／OK | 合う |
| `great_works` 3 | 大事業を選ぶ | 納める品を見て大事業を 1 つ選ぶ | 大事業を 1 つ受けたとき（`great_work_chosen`）。受けたら製法の画面が開く | **直した**（前：`GreatWorkPick` を押せば進む（▶でも進めた）） |
| `great_works` 4 | 作り方を見る | 読む | ▶／OK | 合う |
| `great_works` 5 | 材料の手に入れ方 | 状態の変化 | `check:routes_material_page` | 合う |
| `great_works` 6 | 製法を選ぶ | 状態の変化 | `check:routes_route_chosen` | 合う |
