# TUT2 手順の吹き出しの進め方と、最初のおすすめ — 実装の記録

仕様：[docs/design/tut2-steps.md](../design/tut2-steps.md)。仕組みの前提は [TUT1.md](TUT1.md)。

## 1. できたもの

| 項目 | 中身 |
|---|---|
| 最後の手順の「OK」 | 吹き出しの最後の手順（手順が 1 つのものも）で「▶」の代わりにアクセントの「OK」。押すとそのチュートリアルを終え、終えたと記録する。「わかった」の型と選ぶ型、タスクカードは今までどおり |
| 操作で進む | 手順に `press`（押すと進むボタンの名前）を足した。`advance = "next"` のまま、▶ でもボタンでも進む。名前の書き方は `target` と同じで、`A\|B` は両方、`*` は同じ名前のもの全部 |
| ◀ で戻った手順 | 同じ操作でもう一度進む。画面が開くのを待つ手順は、開いている画面のボタンをもう一度押しても進む。森の地点を待つ手順は、別の地点を選び直すと進む |
| 1 回の操作で 1 手順 | 進む予約は、その手順にいる間だけ効く |
| 大事業の「おすすめ」 | フェーズ 1 の「塩の大倉」のカードに札と 1 行。大事業を一度も選んでいない間（`selected` が無い間）だけ |
| 大事業の画面の手順 2 | 本文を差し替え、枠を塩の大倉のボタンにした |

### 決めごと（仕様に書かれていなかった点）

- **はじめの手順で、操作を求める最後の手順**（`first_lab`、`first_build` の「建てる」）の「OK」は、初回は押せない（今の「▶」と同じ。「操作を求める手順は飛ばせない」を保つ）。開き直し（アドバイザー）と終えた後は押せる。
- 「下書きに入れて進めます」の手順は、下書きの **実行する／依頼する** を押すと進む（下書きが空のうちは何も起きない）。
- 1 つの本文が 2 つの読み取りを並べる手順（硫酸の「確かめる」など）は、どちらを押しても進む。

## 2. 全部の手順と、進む合図

分類：**押す**（ボタン・地図などを押す）／**状態の変化**（ゲームや画面の状態が変わる）／**見るだけ**（▶ か OK だけ）。全 121 手順（押す 75、状態の変化 14、見るだけ 32）。「押す」には、もとからの `advance = "press"` の手順と、今回 `press` を足した手順がある。

| 手順 | 題 | 分類 | 進む合図（▶・OK のほか）／見るだけの理由 |
|---|---|---|---|
| `first_camera` 1 | CHEMIFACTA へようこそ | 見るだけ | 確認の型（「わかった」） |
| `first_camera` 2 | カメラを動かす | 状態の変化 | タスク：カメラが動く、向きが変わる、拡大・縮小する |
| `first_lab` 1 | 実験台を開く | 状態の変化 | 実験台が開く |
| `first_experiment` 1 | 試料を選ぶ | 押す | `Reagent_unknown-a` を押す |
| `first_experiment` 2 | 観察する | 押す | `ObserveButton` を押す |
| `first_experiment` 3 | 実行する | 状態の変化 | 研究の作業か記録が増える |
| `first_experiment` 4 | 結果を見る | 状態の変化 | タスク：研究の作業が無くなる、研究ノートが開く |
| `first_records` 1 | 記録を選ぶ | 押す | `Record_*` を押す |
| `first_records` 2 | 詳しく読む | 見るだけ | 読むだけ |
| `first_split` 1 | 移す元を選ぶ | 押す | `SourceVessel` で選ぶ |
| `first_split` 2 | 移す先を選ぶ | 押す | `DestinationVessel` で選ぶ |
| `first_split` 3 | 移す | 押す | `TransferButton` を押す |
| `first_split` 4 | 実行する | 状態の変化 | 研究の作業か記録が増える |
| `first_split` 5 | 試料を分ける | 状態の変化 | タスク：対象が 1.5 秒見えている |
| `first_survey` 1 | 地図を開く | 状態の変化 | 地図が開く |
| `first_survey` 2 | 地点を選ぶ | 押す | `RegionMap` を押す（地図は地点を押す） |
| `first_survey` 3 | 試料を採る | 状態の変化 | タスク：試料の採取を頼む、報告が届く |
| `first_build` 1 | 地点を選ぶ | 状態の変化 | 選んだ地点に森がある |
| `first_build` 2 | 施設を選ぶ | 押す | `WorksKind` を押す |
| `first_build` 3 | 建てる | 状態の変化 | 伐採所が増える |
| `first_warehouse` 1 | 木材を売る | 状態の変化 | タスク：日が進む、木材が売れる |
| `first_ledger` 1 | 帳簿を開く | 状態の変化 | 帳簿が開く |
| `first_ledger` 2 | 帳簿を読む | 見るだけ | 読むだけ |
| `first_orders` 1 | 発注を開く | 状態の変化 | 発注が開く |
| `first_orders` 2 | 特別発注とは | 見るだけ | 確認の型（「わかった」） |
| `first_planet` 1 | 惑星の地図を開く | 状態の変化 | 惑星の地図が開く |
| `first_planet` 2 | ほかの地域 | 見るだけ | 読むだけ |
| `first_planet` 3 | はじめの手順はここまで | 見るだけ | 確認の型（「わかった」） |
| `first_planet` 4 | 大事業 | 見るだけ | 選ぶ型（今のまま） |
| `region` 1 | 地点を調べる | 押す | `RequestRegionSurvey` を押す |
| `region` 2 | 施設へ移動する | 押す | `FocusSaltFacility` を押す |
| `region` 3 | 施設を開く | 押す | `OpenSaltFacility` を押す |
| `region_map` 1 | 表示を切り替える | 押す | `MapMode_*` を押す |
| `region_map` 2 | 地点を選ぶ | 押す | `RegionMap` を押す（地図は地点を押す） |
| `region_map` 3 | 凡例 | 見るだけ | 読むだけ |
| `lab_bench` 1 | 試薬棚 | 押す | `Reagent_*` を押す |
| `lab_bench` 2 | 容器 | 見るだけ | 読むだけ |
| `lab_bench` 3 | 操作 | 押す | `OperationTabs/*` を押す |
| `lab_bench` 4 | 下書きの手順 | 押す | `ResearchRequest` を押す |
| `lab_bench` 5 | この実験の記録 | 見るだけ | 読むだけ |
| `lab_bench` 6 | 実験の画面 | 押す | `ExperimentScreens` を押す |
| `notebook` 1 | 記録の詳細 | 見るだけ | 読むだけ |
| `notebook` 2 | 比べる | 見るだけ | 読むだけ |
| `notebook` 3 | わかったことを記録する | 見るだけ | 主張を書いて根拠を結ぶ複数の操作で、どれを完了とするか判定が難しい |
| `notebook` 4 | 事故の記録 | 押す | `OpenIncidentLog` を押す |
| `research_jobs` 1 | 研究所の作業 | 見るだけ | 読むだけ |
| `research_jobs` 2 | 作業の一覧 | 見るだけ | 読むだけ |
| `location` 1 | 研究の前と後を比べる | 押す | `LocationStage_*` を押す |
| `location` 2 | 候補地 | 見るだけ | 読むだけ（比べるのは画面の値を見る） |
| `location` 3 | 合計 | 見るだけ | 読むだけ |
| `location` 4 | 建てる | 押す | `BuildRegionalFactory` を押す |
| `factories` 1 | 工場の一覧 | 押す | `RegionalFactory_*`・`RegionalWorks_*` を押す |
| `factories` 2 | 工場の詳細 | 見るだけ | 読むだけ |
| `transport` 1 | 交通の種類 | 押す | `TransportKind` を押す |
| `transport` 2 | 起点 | 押す | `TransportPickStart` を押す |
| `transport` 3 | 終点 | 押す | `TransportPickEnd` を押す |
| `transport` 4 | 建設 | 押す | `TransportBuild` を押す |
| `facility` 1 | 装置を置く | 押す | `PlaceUnit` を押す |
| `facility` 2 | 計算する | 押す | `CalculateProcess` を押す |
| `facility` 3 | 売り先 | 押す | `SellMarket` を押す |
| `orders` 1 | 発注の一覧 | 見るだけ | 読むだけ |
| `orders` 2 | 受注する | 押す | `AcceptOrder` を押す |
| `orders` 3 | 納める | 押す | `SubmitChallenge` を押す |
| `ledger` 1 | 帳簿 | 見るだけ | 読むだけ |
| `ledger` 2 | 借入れ | 見るだけ | 読むだけ |
| `planet` 1 | 地域を選ぶ | 押す | `PlanetMap` を押す（地図は地点を押す） |
| `planet` 2 | 調査隊を送る | 押す | `SendExpedition` を押す |
| `planet` 3 | 拠点を置く | 押す | `EstablishBase` を押す |
| `planet` 4 | 物を送る | 押す | `OpenSendDialog` を押す |
| `exp_ammonia` 1 | 条件を決める | 押す | `ApplyRecoveryConditions` を押す |
| `exp_ammonia` 2 | 蒸留する | 押す | `DistillAmmonia` を押す |
| `exp_ammonia` 3 | 回収率を読む | 押す | `CalculateAmmoniaRecovery` を押す |
| `exp_sulfuric` 1 | 原料を選ぶ | 見るだけ | 硫酸の画面の試薬の欄は表示だけで、選ぶ操作がない |
| `exp_sulfuric` 2 | 燃やす | 押す | `BurnInBellJar` を押す |
| `exp_sulfuric` 3 | 確かめる | 押す | `TestSulfatePrecipitate`・`TitrateSulfuric` を押す |
| `exp_metallurgy` 1 | 試料を量る | 押す | `WeighSample` を押す |
| `exp_metallurgy` 2 | 炉と分析 | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_metallurgy` 3 | 結果を読む | 見るだけ | 読むだけ |
| `exp_ceramics` 1 | 配合する | 押す | `WeighBatch`・`WeighBody` を押す |
| `exp_ceramics` 2 | 焼く | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_ceramics` 3 | 確かめる | 押す | `ObserveGlass` を押す |
| `exp_soap` 1 | 原料を量る | 押す | `WeighInto` を押す |
| `exp_soap` 2 | 作る | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_soap` 3 | 確かめる | 押す | `Titrate`・`DoseSoap` を押す |
| `exp_fertilizer` 1 | 選ぶ | 見るだけ | タブと原料の 2 つを選び、どちらで完了か判定できない |
| `exp_fertilizer` 2 | 作る | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_fertilizer` 3 | 確かめる | 押す | `TitrateAcid` を押す |
| `exp_water` 1 | 選ぶ | 押す | `WaterReceive` を押す |
| `exp_water` 2 | 分析する | 押す | `WaterAnalyze` を押す |
| `exp_water` 3 | 結果を読む | 見るだけ | 読むだけ（採る量の加減は助言） |
| `exp_electro` 1 | 選ぶ | 見るだけ | タブ・電極・液の 3 つを選び、どれで完了か判定できない |
| `exp_electro` 2 | 組み立てる | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_electro` 3 | 確かめる | 押す | `ObserveBattery`・`WeighBattery` を押す |
| `exp_organic` 1 | 選ぶ | 押す | `OrganicPour` を押す |
| `exp_organic` 2 | 分留する | 押す | `OrganicDistillTar`・`*DraftRequest`・`*RequestDraft` を押す |
| `exp_organic` 3 | 確かめる | 見るだけ | 読むだけ |
| `exp_high_pressure` 1 | 選ぶ | 押す | `HpWeigh` を押す |
| `exp_high_pressure` 2 | 気体を扱う | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_high_pressure` 3 | 分析する | 押す | `TabHpAnalysis` を押す |
| `exp_polymer` 1 | 選ぶ | 押す | `RubberWeigh` を押す |
| `exp_polymer` 2 | 作る | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_polymer` 3 | 確かめる | 押す | `RubberAssay`・`RubberStretch` を押す |
| `exp_petroleum` 1 | 選ぶ | 押す | `PetroleumWeigh` を押す |
| `exp_petroleum` 2 | 蒸留する | 押す | `PetroleumDistill`・`*DraftRequest`・`*RequestDraft` を押す |
| `exp_petroleum` 3 | 確かめる | 押す | `TabPetroleum_tests` を押す |
| `exp_fermentation` 1 | 選ぶ | 押す | `FermWeigh` を押す |
| `exp_fermentation` 2 | 進める | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_fermentation` 3 | 測る | 押す | `FermTestPolarimeter`・`FermTestBalling` を押す |
| `exp_pharma` 1 | 選ぶ | 見るだけ | 試料と操作を選ぶだけで、決まった完了の操作がない |
| `exp_pharma` 2 | 実行する | 押す | `PharmaRun_*` を押す |
| `exp_pharma` 3 | 試験する | 押す | `PharmaRunTest` を押す |
| `exp_food` 1 | 選ぶ | 見るだけ | 試料と操作を選ぶだけで、決まった完了の操作がない |
| `exp_food` 2 | 実行する | 押す | `FoodRun_*` を押す |
| `exp_food` 3 | 試験する | 押す | `FoodRunTest` を押す |
| `exp_advanced` 1 | 選ぶ | 押す | `AdvTransfer` を押す |
| `exp_advanced` 2 | 操作する | 押す | `*DraftRequest`・`*RequestDraft` を押す |
| `exp_advanced` 3 | 結果を読む | 押す | `Adv_ph_density` を押す |
| `great_work_intro` 1 | 大事業 | 見るだけ | 確認の型（「わかった」） |
| `great_works` 1 | フェーズ | 見るだけ | 読むだけ |
| `great_works` 2 | 大事業を選ぶ | 押す | `GreatWorkPick` を押す |
| `great_works` 3 | 次のフェーズ | 見るだけ | 読むだけ |

## 3. 画面の写し（1280×720、llvmpipe）

`tools/capture-tut2.sh` で作り直せる。

| 場面 | 写し |
|---|---|
| おすすめの札（手順 2「大事業を選ぶ」） | ![おすすめの札](../godot/screenshots/tut2-recommend.png) |
| 最後の手順の「OK」（選んだ後。札は消えている） | ![最後の手順の OK](../godot/screenshots/tut2-ok.png) |

## 4. 確かめたこと（2026-12-14）

- Godot：`tut2`（新規。47 件。写しを撮るときは 49 件）、`tut1s`（2,577 件）、`ph1d`（91 件）、`ph3`（49 件）が合格。`tut1s` は、最後の手順で「OK」を押すように直した。
  - `tut2` が見るもの：ボタンを押す手順、状態の変化の手順（画面を開く、森の地点を選ぶ）、1 回で 1 手順だけ進むこと、◀ で戻った後の操作、最後の手順の「OK」（初回の操作を求める手順では押せない）、おすすめの札が 1 度選ぶと消えて戻らないこと。
- `cargo test -p chemifacta-godot --lib tutorial`、`cargo clippy -p chemifacta-godot --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`python3 tools/check-ui-text.py`。
- 古いセーブ：基準のコミット（main b44905c1）の GDScript と data で、大事業を選ぶ前と「塩の大倉」を選んだ後のセーブを作り、今の版で読んだ。前者は `selected` が無く札が出る。後者は `selected` があり札が出ない。拡張ライブラリは今の版を使った（Rust の差はチュートリアルの読み込み口だけ）。セーブの形式は変えていない。

## 5. 残ること・報告

- 「硫酸の製造」の手順 1 の本文「棚から硫黄を選びます」は、画面の試薬の欄が表示だけで、選ぶ操作がない（硫黄の量は下の欄で入れる）。文は書き換えていない。
- 見た目（最後のデザイン調整に回す）：最後の手順の吹き出しが、右の列の方針のカードの文に重なる。
