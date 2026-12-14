# TUT1 チュートリアル — 実装の記録（TUT1a 仕組み／TUT1b 中身／TUT1c 実験の画面）

仕様：[docs/design/tut1-tutorial.md](../design/tut1-tutorial.md)。文：[docs/design/tut1-texts.md](../design/tut1-texts.md)、[docs/design/tut1c-texts.md](../design/tut1c-texts.md)（確定）。

## 1. できたもの

| 項目 | 状態 |
|---|---|
| 光る枠＋吹き出し、タスクカード、中央カード、一覧、緑の点、アドバイザー、切り替え | TUT1a で実装 |
| はじめの手順 11 個 | TUT1b で全部入れた |
| 場面ごとのチュートリアル 12 本 | 地域（3D）・地図・実験台・研究ノート・研究所の作業・立地・工場の欄・交通の欄・施設・特別発注・帳簿・惑星 |
| 文 | `game/text/ja.csv` の `tutorial.*`。`**要点**` は `[b]…[/b]` にした。全部が文書の文と一字一句同じであることを機械で照合した |
| 今の手引き | 外した（`guide_panel.gd`、上の帯の「手引き」、新しいゲームで自動で開く処理、`guide1` の試験、`tools/capture-guide1.sh`）。手引きの本文はアドバイザーに移さず、確定した文に置き換えた |
| 「設定（仮）」 | 「設定」にした（確定した語） |
| 16 の実験の画面 | TUT1c で入れた。各 3 手順（選ぶ・行う・結果を読む）、アドバイザーの「研究所と実験台」に 16 本。緑の点は付けない（付け先が「実験の画面 ▾」の 1 つだけのため） |

### ファイル

| ファイル | 内容 |
|---|---|
| `data/tutorial/screens.toml` | 画面の定義 |
| `data/tutorial/first.toml` | はじめの手順 |
| `data/tutorial/screen_tutorials.toml` | 場面ごとのチュートリアル |
| `crates/chemifacta-godot/src/tutorial_data.rs` | TOML を埋め込み、参照を検査して JSON で渡す |
| `game/scripts/tutorial_manager.gd` | 自動読み込み `Tutorial`。状態、進む条件、画面と対象の判定、保存。ゲームの状態は変えない |
| `game/scripts/tutorial_overlay.gd` | 表示 |
| `game/tests/tut1s_smoke_test.gd`、`tools/capture-tut1s.sh` | 試験と画面の写し |

### 手順の書き方

```toml
[[tutorial]]
id = "first_lab"
list = "first"            # first（一覧）／ screen（画面を開くと始まる）
group = "lab"             # アドバイザーの分類：lab notebook works map market screen
title = "tutorial.first_lab.title"
screen = "region"         # 省略すると、どの画面でも
dot = "SandboxNav_…"      # 緑の点を付けるボタン（screen だけ）
shows = "TransportKind"   # これが画面に出ているときだけ始める（screen だけ）
available = "check:…"     # 成り立つまで出さない

[[tutorial.step]]
kind = "bubble"           # bubble ／ task ／ center
title = "…"
body = "…"                # task は省ける。[b]要点[/b]
target = "A|B"            # 部品の名前。親/子、*、|（出ている最初の 1 つ）
advance = "press"
needs = "WorksPanel"      # これが出ていない間は
via = "MapMode_resources" # こちらに枠だけを出す（吹き出しなし）
```

TUT2 から、吹き出しの手順は `press`（押すと進むボタンの名前）も持てる（[TUT2.md](TUT2.md)）。

進む条件（`advance`、タスクの `done`）：`next`、`press`、`screen:<画面>`、`camera_pan`・`camera_rotate`・`camera_zoom`、`seen`（タスクだけ。対象が 1.5 秒見えていた）、`check:<判定>`。

| 判定 | 成り立つとき（手順に入ってから） |
|---|---|
| `research_requested` | 研究の作業が増えた、または記録が増えた（RT2 で即時になっても進む） |
| `research_finished` | 研究の作業が無くなった |
| `notebook_record`／`has_record` | 記録が増えた／記録がある |
| `survey_requested`／`survey_received` | 試料の採取を頼んだ／報告が届いた |
| `forest_site` | 地図で選んでいる地点に森がある |
| `works_built` | 伐採所が増えた |
| `day_advanced` | 日が進んだ |

部品の名前を足したもの：`MapModes`、`RegionLegend`（region.gd）、`VesselScroll`（lab_bench.gd）。

### 動きの決めごと（TUT1a の 1〜7 は確定済み。TUT1b で足したもの）

1. 「研究所の作業」の小窓が開いている間は、その画面のチュートリアルだけを出す。
2. `needs` の部品が無い間は、`via` に枠だけを出す。
3. 「工場の欄」「交通の欄」は、その欄が出たときに始まる。
4. 上の帯：滞納の表示と「日を進めています…」が両方出る間は、「本日の収支」を隠す（帳簿で見られる）。

### 直した不具合（TUT1a）

- タスクカードが、組み直した直後の高さ（折り返しが確定する前で数倍になる）を覚えて「対象に重なる」と判断し、畳まれたままになることがあった。
- 選び欄で、今と同じ項目を選び直すと進まなかった。

## 2. 画面の写し（1280×720、llvmpipe）

`tools/capture-tut1s.sh` で作り直せる。

| 手順 | 写し |
|---|---|
| 光る枠と吹き出し | ![吹き出し](../godot/screenshots/tut1a-bubble.png) |
| 実験台 | ![実験台](../godot/screenshots/tut1a-bench.png) |
| 待つ間のタスクカード | ![タスクカード](../godot/screenshots/tut1a-task.png) |
| 画面を途中で離れたとき | ![戻り](../godot/screenshots/tut1a-return.png) |
| 4 記録を読む | ![記録](../godot/screenshots/tut1b-records.png) |
| 5 試料を分ける | ![分ける](../godot/screenshots/tut1b-split.png) |
| 6 地域を調べる | ![調べる](../godot/screenshots/tut1b-survey.png) |
| 7 建てる（伐採所） | ![建てる](../godot/screenshots/tut1b-build.png) |
| 8 倉庫を見る | ![倉庫](../godot/screenshots/tut1b-warehouse.png) |
| 11 終わりのカード | ![終わり](../godot/screenshots/tut1b-end.png) |
| 研究所の作業 | ![作業](../godot/screenshots/tut1b-research_jobs-0.png) |
| 交通の欄 | ![交通](../godot/screenshots/tut1b-transport-0.png) |
| アドバイザー | ![アドバイザー](../godot/screenshots/tut1a-advisor.png) |
| 石けん 1（選ぶ） | ![石けん](../godot/screenshots/tut1c-soap.png) |
| 水の分析 2（行う） | ![水](../godot/screenshots/tut1c-water.png) |
| 先端の実験 3（結果を読む） | ![先端](../godot/screenshots/tut1c-advanced.png) |

### 実験の画面の手順の決め方（TUT1c）

- 3 手順とも進む条件は **next**。初めての画面では対象のボタンが押せないことがあり、「押す」を条件にすると、閉じられない初回のチュートリアルがそこで止まるため。
- `target` は `|` で代わりを並べ、最後は画面のパネル全体（タブを切り替えた後でも吹き出しが消えないように）。
- 大きさが 0 の部品（まだ空の結果の欄）は対象にしない（`tutorial_manager.gd` の `resolve`）。結果が出る前は、読み取りのボタンや研究ノートに枠が出る。

## 3. 文が画面の働きと合わないところ（文は書き換えていない）

| 文 | 今の画面 |
|---|---|
| 手順 3「**実行する** を押すと、その場で結果が出ます」、手順 5「**実行する** を押すと、すぐに分け終わります」、実験台「その場で終わるものは **実行する**」 | RT2 で解消した（その場で終わる下書きのボタンは **実行する**） |
| 手順 7「森のある地点を地図の上で押します」 | 地図にも 3D にも森の表示が無い。地点を押して、右の欄に「この地点には森林がありません。」と出るかどうかで探すしかない（開始地域を 3 km おきに 169 点調べると、森は 32 点） |
| 地図「地図を押すと、右の欄にその地点の情報と、建てられる施設が出ます」 | 建てられる施設が出るのは「資源の調査」の表示のときだけ（手順 7 は、その表示のボタンに先に枠を出す） |
| 立地「原料・前処理・精製など、工程の段階を選びます」 | 選べるのは **研究前**・**研究後** の 2 つ |
| 研究所の作業「終わる日と費用が並びます」 | 作業の欄に出るのは実験台、開始の日、終わる見込みの日。作業ごとの費用は出ない |
| 交通の欄「道路・鉄道・水路・配管などから選びます」 | 選べるのは **パイプライン** と **馬車軌道** の 2 つ |

### TUT1c の文（文は書き換えていない）

| 文 | 今の画面 |
|---|---|
| 硫酸 1「棚から硫黄か黄鉄鉱を選びます」 | 棚にあるのは硫黄・硝石などで、黄鉄鉱は無い。黄鉄鉱を選べるのはパイロット運転の「硫黄源」だけ |
| 石油 2「区切りの温度を決めて **蒸留する**」 | 区切りは温度でなく留分の名前（ナフサ・灯油・中間油・重油）で選ぶ |
| 発酵 2「麦芽で糖化する」 | ボタンは「芽出し穂実で糖化する」 |
| 酸と肥料 1「タブ（…分析…）」 | タブの名前は「リンの分析」 |
| 水の分析 1「分析する水、…を選びます」 | 左の「台に載せる」を押すまで、「分析する水」には何も出ない。文は「台に載せる」に触れていない |
| 画面の名前「石けん」「先端の実験」 | 画面の見出しは「油脂の実験」「化学の実験」（ほかも「電気の実験」「発酵と糖の実験」など少し違う） |

## 4. 16 の実験の画面の主な操作（TUT1c の文の材料）

画面の見分けは `visible = "<パネル名>"`。表の部品名は、画面を開いて在ることを確かめた（`RunTestTower` は「小型の試験塔」を開いた後、下書きの「依頼する」は下書きがあるときに出る）。多くの画面は、左で試料を選ぶ → 中で操作を下書きに入れて依頼する → 右の研究ノート欄と中の結果の欄で読む、の形。

| 画面（パネル） | 1. 何を選ぶか | 2. 実行 | 3. 結果の読み方 |
|---|---|---|---|
| アンモニア回収（`AmmoniaRecoveryPanel`） | 試料 `RecoverySample`、予熱と石灰の条件を決めて `ApplyRecoveryConditions`「運転条件を適用」 | `DistillAmmonia`「蒸留して吸収瓶へ送る」→ `TitrateAmmonia`「滴定する」。小型の塔は `OpenTestTower` → `RunTestTower` | `CalculateAmmoniaRecovery`「回収率を計算する」、`RecordRecoveryExperiment` で研究ノートへ |
| 硫酸（`SulfuricAcidPanel`） | 棚 `SulfuricShelf`（硫黄・黄鉄鉱） | `BurnInBellJar`「ガラス鐘の中で燃やす」 | `TestSulfatePrecipitate`「希塩酸を加える」、`TitrateSulfuric`「滴定する」、`CalculateSulfateFraction`、`RecordSulfuricExperiment` |
| 冶金（`MetallurgyPanel`） | `MetallurgySources` で鉱石を選び `WeighSample`「試料を量り取る」 | 炉や分析の操作（`FireCrucible`、`AssayDigest` など）→ `DraftRequest`「依頼する」 | `MetallurgyResults` の質量と分析値、`MetallurgyNotebookScroll` |
| 窯業（`CeramicsPanel`） | タブ（`CeramicsTabGlass` など）、配合 `BatchSource_*` と `WeighBatch`「配合を量る」 | `Melt` → `FormGlass` → `Anneal` → `DraftRequest` | `ObserveGlass`「観察する」、`WeighGlass`、`CeramicsNotebookScroll` |
| 石けん（`SoapPanel`） | `SoapSources`、`SoapIntoContainer`、`WeighInto`「量る」 | `Causticize`「苛性化する」→ `Saponify`「けん化する」→ `SaltOut`「塩析する」→ `DraftRequest` | `Titrate`「滴定する」、`DoseSoap`「硬水で試す」、`SoapResults` |
| 酸と肥料（`FertilizerPanel`） | タブ `FertilizerTabs`（塩酸・過リン酸石灰・硫安・分析・硝酸）と原料の選び欄（`HclSaltSource` など） | `GenerateHcl`「塩化水素を出す」→ `AbsorbHcl`「水で吸収する」→ `RequestDraft` | `TitrateAcid`「酸を滴定する」、`HclResults` |
| 水（`WaterPanel`） | 試料 `WaterLotOption`、分析法 `WaterMethodOption`、量 `WaterAliquot` | `WaterAnalyze`「分析を始める」 | `WaterResults` |
| 電気化学（`ElecPanel`） | タブ（`TabBattery` など）、試料 `ElecSources`、液の選び欄 | `PrepareSolution` → `AssembleDaniell` → `MeasureVoltage` → `ElecDraftRequest` | `ElecResults`、`ObserveBattery`「観察する」、`WeighBattery`「電極を量る」 |
| 有機（`OrganicPanel`） | タブ（`TabTar` など）、`OrganicSources` と `OrganicPour`「量る」 | 区切りの温度 `OrganicTarCut_*`、`OrganicDistillTar`「分留する」→ `OrganicDraftRequest` | `OrganicResults`、`OrganicObserve` |
| 高圧（`HighPressurePanel`） | タブ（`TabHpSource` など）、`HpSources` と `HpWeigh`「量る」 | `HpWash`「水で洗う」などの気体の操作 → `HpDraftRequest` | `HpResults`、分析のタブ `TabHpAnalysis` |
| 高分子（`PolymerPanel`） | タブ（`TabPolymerRubber` など）、`RubberSources` と `RubberWeigh` | `RubberCoagulate`「酢酸で凝固させる」→ `RubberMill`「硫黄を練り込む」→ `RubberCure`「加硫する」→ `RubberDraftRequest` | `RubberAssay`「結合硫黄を定量する」、`RubberStretch`「手で伸ばす」、`RubberResults` |
| 石油（`PetroleumLabPanel`） | タブ（`TabPetroleum_distill` など）、`PetroleumSources` と `PetroleumWeigh` | `PetroleumDistillSource`、区切り `PetroleumCut_*`、`PetroleumDistill`「蒸留する」→ `PetroleumDraftRequest` | `PetroleumResults`、試験のタブ `TabPetroleum_tests` |
| 発酵（`FermentationPanel`） | `FermSources` と `FermWeigh`「量る」 | `FermQueueExtractJuice`「搾る」、`FermQueueSaccharifyMalt`、`FermQueueFermentAlcohol` → `FermRequestDraft` | `FermTestPolarimeter`「旋光を測る」、`FermTestBalling`「糖度計で測る」、`FermResults` |
| 医薬（`PharmaPanel`） | `PharmaSamplesScroll` の容器、操作ごとの選び欄（`PharmaOp_carboxylate` など） | `PharmaRun_<操作>`「実行する」 | `PharmaTestChoice` と `PharmaRunTest`「試験する」、`PharmaResults` |
| 食品（`FoodPanel`） | `FoodSamplesScroll` の容器、操作ごとの選び欄（`FoodOp_melt` など） | `FoodRun_<操作>`「実行する」 | `FoodTestChoice` と `FoodRunTest`「試験する」、`FoodResults` |
| 先端の実験（`ChemPanel`） | タブ（`TabPhoto` など）、`AdvSources` と `AdvTransfer` | `Adv_<操作>`（例 `Adv_ph_mix`「液をまぜる」）→ `AdvDraftRequest`。放射能のタブは `Nuc*` | `AdvResults`、`Adv_ph_density`「濃さを読む」 |

## 5. RT2 の後に直したところ（TUT1c で対応）

- `first_experiment` の 4 番目（`result`）：観察はその場で終わるので、「実験を実行する」は開いた時点で ✓。待ちが日をまたぐ下書きのときは、これまでどおり `SandboxSpeed4` に枠が出て、終わるまで ✓ にならない。定義は変えていない。
- `first_split` の 5 番目（`done`）：即時なのでカードが一瞬で消える。進む条件を `seen`（容器の一覧 `VesselScroll` が 1.5 秒見えていた）にした。
- ボタンの名前 `ResearchRequest` は「実行する」でも変わらない。`check:research_requested` は記録が増えることで成り立つ。

## 6. 確かめたこと（2026-12-12、TUT1b）

- `cargo test -p chemifacta-godot --lib tutorial`、`cargo clippy -p chemifacta-godot --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`python3 tools/check-ui-text.py`。
- Godot：`tut1s`、`text`、`sandbox-1〜3`、`txt2`、`process-shutdown`、`m14`、`t1b`、`p4b`、`w2`、`w3` がすべて合格。`tut1s` は、はじめの手順 11 個を最後まで進め、場面ごとの 12 本を全部たどる。
- 上の帯の幅（1280 に対して）：通常 1178、滞納 1271、日の計算中 1258、両方 1250 px。
- 古いセーブ：main（488ae2e8）の GDScript と data で作ったセーブ（伐採所あり）を、両方の版で読んで 40 日進め、書き直したセーブがバイト単位で一致した。拡張ライブラリは今の版を使った（Rust の差はチュートリアルの読み込み口だけ）。

## 6b. 確かめたこと（2026-12-12、TUT1c）

- `tut1s`（16 画面を「実験の画面 ▾」から開くと始まり、3 手順を進められる）、`sandbox-1〜3`、`txt2`、`text`、`cargo test -p chemifacta-godot --lib tutorial`、clippy、fmt、`check-ui-text.py`。
- RT2 を取り込んだ後に流し直したのは `tut1s`（2,488 件合格）、`cargo test -p chemifacta-godot --lib tutorial`、`check-ui-text.py`。`sandbox-1〜3`・`txt2`・`text`・clippy は取り込む前の結果。
- 古いセーブの比較は行っていない（シミュレーションと保存の形式は変えていない。進み具合はセーブの外の `user://tutorial.cfg`）。

## 7. 残ること

- 手順 7 の地点探し（森の表示）、鉱床の見つけにくさ、鉱石を売る道は別の段階。
- 開いた選び欄は吹き出しより前に出る（Godot の小窓のため）。一覧の中の項目は光らせられない。
- 見た目（最後のデザイン調整に回す）：左の一覧が地域・実験台の見出しに重なる。吹き出しが右の欄の説明文に重なることがある。
