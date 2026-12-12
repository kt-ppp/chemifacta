# TUT1a チュートリアルの仕組み — 実装の記録と中身の案

仕様：[docs/design/tut1-tutorial.md](../design/tut1-tutorial.md)。この文書の 4・5 章の「案」と「（仮）」の文は、コーディネーターが確定するまで仮です。

## 1. できたもの

| 仕様の項目 | 状態 |
|---|---|
| 光る枠＋吹き出し、タスクカード、中央カード | 実装 |
| はじめの手順の一覧（左） | 実装 |
| 場面ごとのチュートリアルの自動開始、緑の点 | 実装（試し用に研究ノートと特別発注の 2 本） |
| アドバイザー（「？」） | 実装 |
| 新しいゲームと設定の切り替え | 実装。**設定画面が無かったので、タイトルに「設定（仮）」と切り替えだけの小窓を足した** |
| 進み具合の保存 | `user://tutorial.cfg`（セーブとは別） |
| Esc | 閉じられるときだけ閉じる |
| はじめの手順の通し | 最初の 3 個（地図の見方、実験台を開く、最初の実験） |

今の手引き（guide_panel.gd）はそのまま残した。新しいゲームで手引きが開いている間、チュートリアルは隠れ、閉じると出る。

### ファイル

| ファイル | 内容 |
|---|---|
| `data/tutorial/screens.toml` | 画面の定義（どのシーンか、見分ける部品、開くボタン） |
| `data/tutorial/first.toml` | はじめの手順 |
| `data/tutorial/screen_tutorials.toml` | 場面ごとのチュートリアル |
| `crates/chemifacta-godot/src/tutorial_data.rs` | TOML を埋め込み、参照を検査して JSON で渡す（Godot は TOML を読めないため） |
| `game/scripts/tutorial_manager.gd` | 自動読み込み `Tutorial`。状態、進む条件、画面と対象の判定、保存。ゲームの状態は変えない |
| `game/scripts/tutorial_overlay.gd` | 表示 |
| `game/tests/tut1s_smoke_test.gd`、`tools/capture-tut1s.sh` | 試験と画面の写し |
| `tools/ui_text.py`、`tools/check-ui-text.py` | `data/tutorial/*.toml` の鍵も検査の対象にした |

### 手順の書き方

```toml
[[tutorial]]
id = "first_lab"
list = "first"            # first（一覧）／ screen（画面を開くと始まる）
group = "lab"             # アドバイザーの分類：lab notebook works map market screen
title = "tutorial.first_lab.title"   # 文は鍵（game/text/ja.csv）
screen = "region"         # 省略すると、どの画面でも
dot = "SandboxNav_…"      # 緑の点を付けるボタン（screen だけ）
available = "check:…"     # 成り立つまで出さない（一度成り立てば出し続ける）

[[tutorial.step]]
kind = "bubble"           # bubble ／ task ／ center
title = "…"
body = "…"                # [b]要点[/b]
target = "SandboxNav_lab_bench"
advance = "screen:lab_bench"
```

- **対象**：部品の名前。`親/子` で入れ子、`*` で任意の文字（最初に見えるもの）。
- **進む条件**（`advance`、タスクの `done`）：`next`（▶ か「わかった」）、`press`（対象を押す）、`screen:<画面>`、`check:<判定>`、`camera_pan`・`camera_rotate`・`camera_zoom`。
- **今ある判定**：`research_requested`、`research_finished`、`notebook_record`（手順の開始後に記録が増えた）、`has_record`。

### 動きの決めごと（仕様に無かったので実装で決めたもの。確認してください）

1. 一覧やタスクカードが光る枠に重なるときは、自動で畳む（押せなくなるため）。矢印で開き直せる。
2. 一覧の次の手順は、前が済むと自動で始まる（「▶ 始める」はやり直し用にも働く）。
3. 場面ごとのチュートリアルを途中で離れると、仕様どおり開くボタンに枠が残る。別の未読の画面を開くと、そちらが先に始まる。
4. 初回は × が出ない（仕様どおり）。アドバイザーから開いたものは、未読でも閉じられる。
5. 中央カードの「わかった」は、続く中央カードが無い所で出る。
6. 寸法などで仕様に無いもの：一覧の幅 240 px、上の帯の下の余白 12 px、カードの背景と影は吹き出しと同じ（枠は、カードが緑、一覧とアドバイザーが灰色）。
7. 全画面を覆う小窓（手引き、研究所の作業）が開いている間は、チュートリアルを隠す。

## 2. 画面の写し（1280×720、llvmpipe）

`tools/capture-tut1s.sh` で作り直せる。

### 光る枠と吹き出し

![吹き出し](../godot/screenshots/tut1a-bubble.png)

![実験台。一覧が対象に重なるので畳んでいる](../godot/screenshots/tut1a-bench.png)

### タスクカード

![タスクカード](../godot/screenshots/tut1a-task.png)

### 画面を途中で離れたとき

![開くボタンに枠が戻る](../godot/screenshots/tut1a-return.png)

### アドバイザー

![アドバイザー](../godot/screenshots/tut1a-advisor.png)

## 3. 今の画面と操作の流れ（調べた結果）

- **上の帯**（どの画面にもある）：日付、`SandboxResearch`（研究所の作業）、資金、`SandboxSpeed0/1/2/4`、`SandboxRegion`、`SandboxNav_planet / region / region_map / location_study / facility / lab_bench / research_notebook / orders / ledger / guide / title`、`SandboxAdvisor`。
- **始まり**：タイトル → 名前を付ける → 地域の 3D 画面。地図は `NavMap`（または `SandboxNav_region_map`）。
- **カメラ**：左・中ドラッグと WASD で移動、右ドラッグと Q/E で回転、ホイールで拡大・縮小。3D の上にポインタがあるときだけ効く。
- **実験**：試料と試薬は左の試薬棚（`Reagent_<id>`）、容器は中央（`Vessel_<id>`）、操作は右の 3 つのタブ。操作は「下書きの手順」（`ResearchDraft`）に入り、`ResearchRequest` で依頼し、日が進むと研究ノートに記録される。
- **工場**：地図で地点を選ぶと、右の欄に採掘所（`MineStart`→`MineBuild`）と工場（`WorksKind`→`WorksBuild`）が出る。比較してから建てるのは「立地」（`BuildRegionalFactory`）。
- **売る**：地域の画面の右の欄の倉庫（`WarehouseRows`）の「売る」。
- **物流**：同じ欄の「交通」（`TransportKind`、`TransportPickStart`、`TransportPickEnd`、`TransportBuild`）。
- **惑星**：`PlanetMap` で地域を選び、`SendExpedition`、`EstablishBase`、`OpenSendDialog`。

> RT2（実験台の手の操作は待たない、AGENTS.md 3.1）が入ると、下の手順 3・5 の「依頼する」と「待つ」は変わる。RT2 の後に中身を確定するのがよい。

## 4. はじめの手順の案（11 個。文は仮）

1〜3 は実装済み。★は部品に名前が無く、足す必要があるもの。☆は判定（`check:`）を足す必要があるもの。

| # | 題（仮） | 種類 | 画面 | 対象 | 進む条件 |
|---|---|---|---|---|---|
| 1 | 地図の見方（仮） | 中央カード → タスク（移動・回転・拡大） | region | — | `next`、`camera_pan`・`camera_rotate`・`camera_zoom` |
| 2 | 実験台を開く（仮） | 吹き出し | どこでも | `SandboxNav_lab_bench` | `screen:lab_bench` |
| 3 | 最初の実験（仮） | 吹き出し 3 → タスク | lab_bench | `Reagent_unknown-a` → `ObserveButton` → `ResearchRequest`；`SandboxSpeed4`、`SandboxNav_research_notebook` | `press`、`press`、`check:research_requested`；`check:research_finished`、`screen:research_notebook` |
| 4 | 記録を読む（仮） | 吹き出し 2 | research_notebook | `Record_*` → `RecordDetailScroll` | `press`、`next` |
| 5 | 試料を分ける（仮） | 吹き出し 4 → タスク | lab_bench | `SourceVessel` → `DestinationVessel` → `TransferButton` → `ResearchRequest` | `press`（選ぶ）×2、`press`、`check:research_requested` |
| 6 | 地域を調べる（仮） | 吹き出し 2 → タスク | region_map | `SandboxNav_region_map` → `RegionMap` → `RequestRegionSurvey` | `screen:region_map`、`press`、`press`；報告が届く ☆`survey_done` |
| 7 | 建てる（仮） | 吹き出し 3 | region_map | `MapMode_resources` → `MineStart` → `MineBuild` | `press`、`press`、☆`works_built` |
| 8 | 作った物を売る（仮） | タスク | region | 倉庫の「売る」★`WarehouseSell_<品>` | `SandboxSpeed4` を押す、☆`sale_made` |
| 9 | 収支を見る（仮） | 吹き出し 1 | ledger | `SandboxNav_ledger` → `LedgerScroll` | `screen:ledger`、`next` |
| 10 | 特別発注（仮） | 吹き出し 1 → 中央カード | orders | `SandboxNav_orders` → `OrderListScroll` | `screen:orders`、`next`（受けなくてよい） |
| 11 | 惑星を見る（仮） | 吹き出し 2 → 中央カード | planet | `SandboxNav_planet` → `PlanetMap` → `RegionPanel` | `screen:planet`、`next` |

手順 7・8 は、建てるのに資金と原料が要る。どの工場を最初に建てさせるか（塩田・採掘所など、初期資金で確実に建ち、すぐ売れるもの）は、コーディネーターの判断が必要。

## 5. 場面ごとのチュートリアルの案（文は仮）

| 画面（`screen`） | 分類 | 手順（対象 → 進む条件） |
|---|---|---|
| region（3D） | map | `RequestRegionSurvey`（地点の欄）→ `next`；`FocusSaltFacility` → `press`；`OpenSaltFacility` → `next` |
| region_map | map | `MapMode_terrain`〜`MapMode_transport`（`MapMode_resources`）→ `press`；`RegionMap` → `press`；凡例 → `next` |
| lab_bench | lab | `ReagentShelfScroll` → `next`；`VesselCards` → `next`；`OperationTabs` → `press`；`ResearchDraft` → `next`；`ChronologicalLog` → `next`；`ExperimentScreens` → `press` |
| 実験の画面（パネルごと：`AmmoniaRecoveryPanel`、`SulfuricAcidPanel`、`MetallurgyPanel`、`CeramicsPanel`、`SoapPanel`、`FertilizerPanel`、`WaterPanel`、`ElecPanel`、`OrganicPanel`、`HighPressurePanel`、`PolymerPanel`、`PetroleumLabPanel`、`FermentationPanel`、`PharmaPanel`、`FoodPanel`、`ChemPanel`） | lab | 画面につき 2〜3 手順（何を選ぶか、実行、結果の読み方）。`screens.toml` に `visible = "<パネル名>"` で足す。内側の部品は名前を付ける必要があるものがある ★ |
| research_notebook | notebook | `RecordDetailScroll` → `next`；`ComparisonGraph` → `next`；`ClaimControlsScroll` → `next`；`OpenIncidentLog` → `next` |
| 研究所の作業（`ResearchJobsPanel`） | lab | `SandboxResearch` → `press`；一覧 `ResearchJobsScroll` → `next`。今は小窓の間は隠すので、ここだけ出すように直す必要がある |
| location_study | works | `LocationStage_*` → `press`；`LocationMap` → `next`；`LocationTotal` → `next`；`BuildRegionalFactory` → `next` |
| 工場の欄（地図の右） | works | `RegionalFactories` → `press`（`RegionalFactory_*`）；`RegionalFactoryDetails` → `next` |
| 交通の欄 | map | `TransportKind` → `press`；`TransportPickStart` → `press`；`TransportPickEnd` → `press`；`TransportBuild` → `next` |
| facility | works | `PlaceUnit` → `press`；計算のボタン ★ → `press`；`SellMarket` → `next` |
| orders | market | `OrderListScroll` → `next`；`AcceptOrder` → `next`；`SubmitChallenge` → `next` |
| ledger | market | `LedgerScroll` → `next`；`LoanRows` → `next` |
| planet | map | `PlanetMap` → `press`；`SendExpedition` → `next`；`EstablishBase` → `next`；`OpenSendDialog` → `next` |

## 6. 確かめたこと（2026-12-12）

- `cargo test -p chemifacta-godot --lib tutorial`、`cargo clippy -p chemifacta-godot --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`python3 tools/check-ui-text.py`。
- Godot：`tut1s`、`sandbox-1〜3`、`txt2`、`guide1`、`text`、`process-shutdown`。ほかの試験ではチュートリアルは動かない（スクリプトで起動した実行では切ってある）。
- 古いセーブ：05026397 の GDScript と data で作ったセーブを、両方の版で読んで 40 日進め、バイト列が一致した（拡張ライブラリは今の版を使った。今回の Rust の変更は読み込み口の追加だけ）。
- 気づいたこと（今回の範囲外）：`tools/test-godot.sh` は試験が失敗すると時間の集計で例外になり、`/dev/shm` の一時フォルダが残る。

## 7. 残ること

- **文の確定**：画面の文は `game/text/ja.csv` の `tutorial.*`。仕様に書かれた語（「チュートリアルを表示する」「わかった」「▶ 始める」と分類名）以外で決めが無いもの（「設定（仮）」と小窓の「閉じる」、手順の文）は確定が必要。「はじめの手順」「アドバイザー」は仕様の節の名前を使った。
- **上の帯の幅**：「？」は 32 px。通常は 1226 px で収まる。滞納の表示中は 1319 px、日の計算中は 1306 px、両方で 1420 px になりはみ出す（「？」なしでも 1287・1274・1388 px で、両方のときは今もはみ出している）。TUT1b で「手引き」ボタンを外すと滞納中・計算中は収まる見込み（未確認）。
- **開いた選び欄**：「実験の画面 ▾」や選び欄の一覧は吹き出しより前に出る（Godot の小窓のため）。一覧の中の項目は光らせられない。
- **TUT1b**：中身を入れ、手引き（guide_panel.gd と guide1 の試験）を外し、本文をアドバイザーへ移す（仕組みに「読み物の項目」を足す場合は `center` の手順で書ける）。
