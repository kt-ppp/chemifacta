# RT2 実験台の手の操作は待たない — 作業の記録

方針：[rt2-bench-time.md](../design/rt2-bench-time.md)、AGENTS.md 3.1。

## 1. 今の扱い（RT1、直す前）

実験台も各分析台の画面も、「実行」「依頼する」はすべて研究所の作業の列（`chemifacta-research/src/work/`）に入る。所要時間は「準備 30 分＋操作（モデルの時間）＋分析（読み 1 回 10 分、定性の確かめ 5 分）＋片付け 20 分」で、結果が届くのは早くて翌日（`max(1, ceil(合計秒 / 86400))` 日後）。実験台の空き、研究員、当日の日給の支払いがそろわないと始まらない。

## 2. 直した後の判定（推奨、実装する形）

依頼（下書き 1 本、または画面の釦 1 回）ごとに判定する。

| 条件 | 扱い |
|---|---|
| 合計の時間が **8 時間以内** で、パイロットの始動がない | **その場で終わる**。作業の列に入れず、同じ日に結果と記録が出る。実験台の空き・研究員・日給は要らない |
| それ以外（8 時間を超える、またはパイロット） | 今までどおり作業の列で進み、日数も今までどおり（翌日以降） |

- 8 時間は、水の分析台（RES3b）で使っている「研究所の 1 日 ＝ 8 時間 [暫定]」（`chemifacta_core::water_analysis::LAB_DAY_SECONDS`）。RT1 は日送りに 86,400 秒を使うだけで、作業時間の値を持たないため、この値を使う。設定は `data/research/work.toml` の `same_day_seconds` に置く。
- 列で進む作業は今までどおり 1 日に 86,400 秒進む（夜も放置できる）。
- 費用（試薬・燃料）は今までどおり使った分を開始時に払う。払えないときは依頼を断り、何も変えない。
- 使う試料が、作業中の作業や先に待っている作業で使われている、別の場所にある、運搬中、のときは今までどおり列で待つ。順番が来たときに 8 時間以内ならその日に終わる。
- 研究済みかどうかは判定に使わない。
- 上の区分の「手の操作」と「その日に終わる待ち」は、ゲーム上の扱いは同じ（すぐ結果が出る）。

## 3. 一覧（操作 379 種）

- **モデルの時間**は、操作 1 回が実験台の時計を進める長さ。`chemifacta-lab` と `chemifacta-research` の試験を流して記録した実測の範囲で、入力（時間・量）で変わるものは範囲の外もある。試験で通らなかった 15 種はコードから書いた。
- **今（RT1）**と**直した後**は、その操作だけを依頼したときの日数（準備・片付け・取扱いの約 51 分を足す）。読みの数が多いと合計はさらに長くなる。まとめて依頼するときは合計で判定するので、短い操作でも合計が 8 時間を超えれば列に入る。
- 「すぐ」は日を進めずに結果が出ること。

### 基本の実験台（移す・量る・混ぜる・加熱・ろ過・測定）

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `ConfigureEquilibrium` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `Transfer` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `WeighAdd` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `Mix` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `SetBath` | 熱量 ÷ 500 W（量で変わる） | 待ち（量で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `SetHeater` | 切り替えるだけ（加熱は Advance で進める） | 手の操作 | 翌日 | すぐ |
| `Advance` | 指定の時間 | 待ち（指定で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `Evaporate` | 熱量 ÷ 500 W（量で変わる） | 待ち（量で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `EvaporateFor` | 指定の時間 | 待ち（指定で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `Dry` | 熱量 ÷ 500 W ＋恒量の確認 1.5 時間 | 待ち（量で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `Filter` | 液量 ÷ 1 g/s（量で変わる） | 待ち（量で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `FilterWet` | 液量 ÷ 1 g/s（量で変わる） | 待ち（量で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `WashCrystals` | 洗う水 ÷ 1 g/s | 手の操作 | 翌日 | すぐ |
| `Measure` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `Calibrate` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `Indicate` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `Observe` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `FlameTest` | 0 秒 | 手の操作 | 翌日 | すぐ |

### 空試験・塩水の精製

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `Blank` | 10 分〜4 日 | 長さで変わる | 翌日〜5 日後 | すぐ〜5 日後 |
| `PurifyBrine` | 6 時間 | その日に終わる待ち | 翌日 | すぐ |

### 硫酸（鐘・沈殿・鉛室のパイロット）

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `BurnInBellJar` | 30 分 | 手の操作 | 翌日 | すぐ |
| `TestSulfatePrecipitate` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `CalculateSulfateFraction` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `RunLeadChamberPilot` | 24 時間 | パイロット | 翌日以降（始動＋運転＋分析） | 今のまま（列で日数） |
| `TestNitrousAbsorber` | 10 分 | 手の操作 | 翌日 | すぐ |

### アンモニアの回収・予熱部・石灰比

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `RunAmmoniaTestTower` | 30 分〜40 分 | 手の操作 | 翌日 | すぐ |
| `RecoverAmmoniaPilot` | 30 分〜16 時間 | パイロット | 翌日以降（始動＋運転＋分析） | 今のまま（列で日数） |
| `DistillAmmonia` | 30 分 | 手の操作 | 翌日 | すぐ |
| `DistillWithoutLime` | 30 分 | 手の操作 | 翌日 | すぐ |
| `DistillWithLime` | 30 分 | 手の操作 | 翌日 | すぐ |
| `CalculateAmmoniaAmount` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `RunPreheaterPilot` | 50 分〜19 時間 | パイロット | 翌日以降（始動＋運転＋分析） | 今のまま（列で日数） |
| `CalculateAmmoniaRecovery` | 0 秒 | 手の操作 | 翌日 | すぐ |

### Lot の受け渡し

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `SampleLot` | 5 分 | 手の操作 | 翌日 | すぐ |
| `ReceiveLot` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `HandOverLot` | 1 分 | 手の操作 | 翌日 | すぐ |

### 冶金

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `FireCrucible` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FireLeadFurnace` | 5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FireCopperRoast` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FireCopperMatteFurnace` | 4.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `BlowCopperConverter` | 2.8 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayLead` | 3.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CalculateLeadFraction` | 計算だけ（時間なし） | 手の操作 | 翌日 | すぐ |
| `CalculateSilverFraction` | 計算だけ（時間なし） | 手の操作 | 翌日 | すぐ |
| `Cupel` | 3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `ReduceLitharge` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `PattinsonStep` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CalcineTinOre` | 6 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SmeltTin` | 9 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `SmeltTinSlag` | 9 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `RefineTin` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CastBronze` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DipTinplate` | 3.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayTin` | 5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CalculateTinFraction` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `RoastCinnabar` | 7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayMercury` | 3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CalculateMercuryFraction` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `GrindEthiops` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SublimeVermilion` | 8 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `PatioHeap` | 33 日〜40 日 | 日をまたぐ待ち | 34 日後〜41 日後 | 34 日後〜41 日後 |
| `DistilAmalgam` | 21 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `RoastZincOre` | 7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DistilZinc` | 10 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `AssayZinc` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CalculateZincFraction` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `ParkesDesilver` | 8 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `DistilZincCrust` | 7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DezincLead` | 7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `WeighLot` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `WashGlassware` | 容器の数に比例（短い） | 手の操作 | 翌日 | すぐ |

### ガラス

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `AddToBatch` | 5 分 | 手の操作 | 翌日 | すぐ |
| `MeltBatch` | 1.5 時間〜2 日 | 長さで変わる | 翌日〜3 日後 | すぐ〜3 日後 |
| `FormGlass` | 10 分 | 手の操作 | 翌日 | すぐ |
| `AnnealGlass` | 30 分〜3.9 時間 | その日に終わる待ち | 翌日 | すぐ |
| `ObserveGlass` | 5 分 | 手の操作 | 翌日 | すぐ |

### 磁器

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `AddToBody` | 5 分 | 手の操作 | 翌日 | すぐ |
| `AddToGlaze` | 5 分 | 手の操作 | 翌日 | すぐ |
| `FireBody` | 16 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `GlazePiece` | 19 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `ObservePorcelain` | 10 分 | 手の操作 | 翌日 | すぐ |
| `TestAbsorption` | 8 時間 | 日をまたぐ待ち | 翌日 | 翌日 |

### 石灰・窯業

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CalcineLot` | 3 時間〜4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SlakeLime` | 1.1 時間〜24.1 時間 | 長さで変わる | 翌日〜2 日後 | すぐ〜2 日後 |
| `AddToMortar` | 5 分 | 手の操作 | 翌日 | すぐ |
| `MouldSpecimens` | 10 分 | 手の操作 | 翌日 | すぐ |
| `CureSpecimens` | 0 秒〜63 日 | 長さで変わる | 翌日〜64 日後 | すぐ〜64 日後 |
| `ObserveLime` | 5 分 | 手の操作 | 翌日 | すぐ |
| `TestStrength` | 10 分 | 手の操作 | 翌日 | すぐ |

### 石けん・油脂

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `AddToSoapPot` | 5 分 | 手の操作 | 翌日 | すぐ |
| `CausticizeLye` | 1.5 時間〜2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SaponifyKettle` | 1.5 時間〜2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SaltOutSoap` | 12.5 時間〜24.5 時間 | 日をまたぐ待ち | 翌日〜2 日後 | 翌日〜2 日後 |
| `TakeOutSoap` | 30 分 | 手の操作 | 翌日 | すぐ |
| `DoseSoapSolution` | 6 分 | 手の操作 | 翌日 | すぐ |
| `TitrateLot` | 15 分〜45 分 | 手の操作 | 翌日 | すぐ |
| `ObserveSoap` | 5 分 | 手の操作 | 翌日 | すぐ |

### 肥料・リン・鉄の分析

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CarbonizeInRetort` | 1.5 時間〜3.3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DigestInAcid` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `IgnitePrecipitate` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CalculateIronFraction` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `GenerateHclGas` | 1.3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AbsorbHclGas` | 10 分 | 手の操作 | 翌日 | すぐ |
| `MixSuperphosphate` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CureSuperphosphate` | 14 日 | 日をまたぐ待ち | 15 日後 | 15 日後 |
| `CombineAmmoniaFeeds` | 5 分 | 手の操作 | 翌日 | すぐ |
| `CrystallizeAmmoniumSulfate` | 40 分 | 手の操作 | 翌日 | すぐ |
| `ExtractPhosphorus` | 30 分 | 手の操作 | 翌日 | すぐ |
| `PrecipitatePhosphorus` | 30 分 | 手の操作 | 翌日 | すぐ |
| `IgnitePyrophosphate` | 45 分 | 手の操作 | 翌日 | すぐ |
| `CalculatePhosphorusFraction` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `TitrateFertilizerAcid` | 10 分 | 手の操作 | 翌日 | すぐ |
| `AssayAmmonia` | データの分析時間 | 手の操作 | 翌日 | すぐ |
| `ObserveFertilizer` | 1 分 | 手の操作 | 翌日 | すぐ |

### 電気

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareElectroSolution` | 3 分 | 手の操作 | 翌日 | すぐ |
| `AssembleDaniellCell` | 5 分 | 手の操作 | 翌日 | すぐ |
| `AssembleElectrolysisCell` | 5 分 | 手の操作 | 翌日 | すぐ |
| `MeasureOpenCircuitVoltage` | 15 秒 | 手の操作 | 翌日 | すぐ |
| `DischargeDaniellBattery` | 45 秒〜5 分 | 手の操作 | 翌日 | すぐ |
| `ElectrolyzeWithBattery` | 10 分〜15 分 | 手の操作 | 翌日 | すぐ |
| `ElectrolyzeWithPowerSupply` | 45 秒〜10 分 | 手の操作 | 翌日 | すぐ |
| `WeighElectroElectrode` | 1 分 | 手の操作 | 翌日 | すぐ |
| `MeasureElectroGasVolume` | 45 秒 | 手の操作 | 翌日 | すぐ |
| `DisassembleElectroCell` | 4 分 | 手の操作 | 翌日 | すぐ |
| `ObserveElectro` | 30 秒 | 手の操作 | 翌日 | すぐ |

### 有機（タール・酒精）

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourOrganic` | 5 分 | 手の操作 | 翌日 | すぐ |
| `DistillCoalTar` | 52 分〜1.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DistillSpirit` | 57 分〜1.1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SampleAtTotalReflux` | 1.3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `MeasureSpiritStrength` | 10 分 | 手の操作 | 翌日 | すぐ |
| `CalculateStillStages` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `ObserveOrganic` | 5 分 | 手の操作 | 翌日 | すぐ |

### 石油

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `ReceivePetroleum` | 5 分 | 手の操作 | 翌日 | すぐ |
| `PourPetroleum` | 5 分 | 手の操作 | 翌日 | すぐ |
| `WeighPetroleum` | 5 分 | 手の操作 | 翌日 | すぐ |
| `RetortShale` | 24.5 時間 | 日をまたぐ待ち | 2 日後 | 2 日後 |
| `DistillPetroleum` | 1.7 時間〜2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `WashOilAcid` | 7.2 時間〜7.3 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `WashOilSoda` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `PressParaffin` | 7 日 | 日をまたぐ待ち | 8 日後 | 8 日後 |
| `FireTestOil` | 15 分 | 手の操作 | 翌日 | すぐ |
| `MeasureOilGravity` | 10 分 | 手の操作 | 翌日 | すぐ |
| `ObservePetroleum` | 5 分 | 手の操作 | 翌日 | すぐ |

### ゴム

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourRubber` | 5 分 | 手の操作 | 翌日 | すぐ |
| `WeighRubber` | 1 分 | 手の操作 | 翌日 | すぐ |
| `CoagulateLatex` | 24 時間 | 日をまたぐ待ち | 2 日後 | 2 日後 |
| `MillSulphur` | 30 分 | 手の操作 | 翌日 | すぐ |
| `CureRubber` | 1.8 時間〜12.2 時間 | 長さで変わる | 翌日 | すぐ〜翌日 |
| `AssayCombinedSulphur` | 4 日 | 日をまたぐ待ち | 5 日後 | 5 日後 |
| `SwellRubber` | 24 時間 | 日をまたぐ待ち | 2 日後 | 2 日後 |
| `StretchRubber` | 2 分 | 手の操作 | 翌日 | すぐ |
| `ObserveRubber` | 1 分 | 手の操作 | 翌日 | すぐ |

### 樹脂

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourResin` | 1 分 | 手の操作 | 翌日 | すぐ |
| `WeighResin` | 秤量（短い） | 手の操作 | 翌日 | すぐ |
| `DistillWoodResin` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `OxidizeMethanolResin` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `MakeHexaResin` | 40 分 | 手の操作 | 翌日 | すぐ |
| `ExtractTarPhenolResin` | 30 分 | 手の操作 | 翌日 | すぐ |
| `AcidifyPhenoxideResin` | 30 分 | 手の操作 | 翌日 | すぐ |
| `SynthesizePhenolResin` | 5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CondensePhenolicResin` | 1.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CompoundPhenolicResin` | 20 分 | 手の操作 | 翌日 | すぐ |
| `CurePhenolicResin` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoagulateMilkResin` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HardenCaseinResin` | 10 日 | 日をまたぐ待ち | 11 日後 | 11 日後 |
| `TestResinSolvent` | 30 分 | 手の操作 | 翌日 | すぐ |
| `TestResinHeat` | 15 分 | 手の操作 | 翌日 | すぐ |
| `MeasureResinPiece` | 24.7 時間 | 日をまたぐ待ち | 2 日後 | 2 日後 |
| `ObserveResin` | 1 分 | 手の操作 | 翌日 | すぐ |

### 発酵

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourFerm` | 1 分 | 手の操作 | 翌日 | すぐ |
| `WeighFerm` | 秤量（短い） | 手の操作 | 翌日 | すぐ |
| `PressJuiceFerm` | 40 分 | 手の操作 | 翌日 | すぐ |
| `MashMaltFerm` | 2.7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CookAcidFerm` | 1.7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FermentAlcoholFerm` | 5 日 | 日をまたぐ待ち | 6 日後 | 6 日後 |
| `FermentAceticFerm` | 24.2 時間〜2 日 | 日をまたぐ待ち | 2 日後〜3 日後 | 2 日後〜3 日後 |
| `StripBeerFerm` | 2.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `TestFerm` | 2 分〜40 分 | 手の操作 | 翌日 | すぐ |
| `ObserveFerm` | 30 秒 | 手の操作 | 翌日 | すぐ |

### 医薬

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourPharma` | 注ぐ（短い） | 手の操作 | 翌日 | すぐ |
| `WeighPharma` | 1 分 | 手の操作 | 翌日 | すぐ |
| `CarboxylatePharma` | 6.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AcidifyPharma` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RecrystallisePharma` | 40 分 | 手の操作 | 翌日 | すぐ |
| `DryPharma` | 12.2 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `AcetylateAnilinePharma` | 12.2 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `AcetylateSalicylicPharma` | 8.2 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `DrownPharma` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `EsterifyPharma` | 準備＋指定の時間 | 待ち（指定で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `EtherPharma` | 5.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `ChloroformPharma` | 8.2 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `RectifyPharma` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `TestPharma` | 2 分〜15 分 | 手の操作 | 翌日 | すぐ |
| `ObservePharma` | 30 秒 | 手の操作 | 翌日 | すぐ |

### 食品

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourFood` | 注ぐ（短い） | 手の操作 | 翌日 | すぐ |
| `WeighFood` | 1 分 | 手の操作 | 翌日 | すぐ |
| `MeltFood` | 45 分 | 手の操作 | 翌日 | すぐ |
| `DefecateFood` | 33 分 | 手の操作 | 翌日 | すぐ |
| `CarbonateFood` | 33 分 | 手の操作 | 翌日 | すぐ |
| `EvaporateFood` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FilterCharFood` | 4.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SweetenOffFood` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RevivifyFood` | 3.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CrystalliseFood` | 6.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DryFood` | 2.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `TestFood` | 2 分〜30 分 | 手の操作 | 翌日 | すぐ |
| `ObserveFood` | 30 秒 | 手の操作 | 翌日 | すぐ |

### 繊維素

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PourCellulose` | 30 秒 | 手の操作 | 翌日 | すぐ |
| `WeighCellulose` | 秤量（短い） | 手の操作 | 翌日 | すぐ |
| `MakeCs2Cellulose` | 30 分 | 手の操作 | 翌日 | すぐ |
| `CookPulpCellulose` | 40 分 | 手の操作 | 翌日 | すぐ |
| `PurifyPulpCellulose` | 30 分 | 手の操作 | 翌日 | すぐ |
| `SteepAgeCellulose` | 15 分 | 手の操作 | 翌日 | すぐ |
| `XanthateCellulose` | 20 分 | 手の操作 | 翌日 | すぐ |
| `DissolveRipenCellulose` | 15 分 | 手の操作 | 翌日 | すぐ |
| `SpinViscoseRayonCellulose` | 20 分 | 手の操作 | 翌日 | すぐ |
| `CastCellophaneCellulose` | 20 分 | 手の操作 | 翌日 | すぐ |
| `PrepareCuprammoniumCellulose` | 20 分 | 手の操作 | 翌日 | すぐ |
| `SpinCuprammoniumCellulose` | 20 分 | 手の操作 | 翌日 | すぐ |
| `MeasureCellulose` | 5 分〜15 分 | 手の操作 | 翌日 | すぐ |
| `TestCelluloseIdentification` | 5 分 | 手の操作 | 翌日 | すぐ |
| `ObserveCellulose` | 2 分 | 手の操作 | 翌日 | すぐ |

### 染色

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CutCloth` | 5 分 | 手の操作 | 翌日 | すぐ |
| `OilCloth` | 14 日 | 日をまたぐ待ち | 15 日後 | 15 日後 |
| `MordantCloth` | 2.2 時間〜24.8 時間 | 長さで変わる | 翌日〜2 日後 | すぐ〜2 日後 |
| `DyeCloth` | 2.5 時間〜2.8 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SoapCloth` | 6.8 時間 | その日に終わる待ち | 翌日 | すぐ |
| `TestLightFastness` | 7 日〜28 日 | 日をまたぐ待ち | 8 日後〜29 日後 | 8 日後〜29 日後 |
| `TestWashingFastness` | 25 分 | 手の操作 | 翌日 | すぐ |
| `TestRubbingFastness` | 10 分 | 手の操作 | 翌日 | すぐ |
| `ObserveDye` | 5 分 | 手の操作 | 翌日 | すぐ |
| `ReceiveDyePaste` | 15 分 | 手の操作 | 翌日 | すぐ |

### 食塩の電解

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareSaltBrine` | 10 分 | 手の操作 | 翌日 | すぐ |
| `AssembleDiaphragmCell` | 15 分 | 手の操作 | 翌日 | すぐ |
| `RunDiaphragmCell` | 1.5 時間〜8 日 | 長さで変わる | 翌日〜9 日後 | すぐ〜9 日後 |
| `AnalyseCellGas` | 30 分 | 手の操作 | 翌日 | すぐ |
| `TitrateCatholyte` | 30 分 | 手の操作 | 翌日 | すぐ |
| `AbsorbChlorine` | 6.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayAvailableChlorine` | 20 分 | 手の操作 | 翌日 | すぐ |

### 銅の電解精錬

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareRefiningBath` | 15 分 | 手の操作 | 翌日 | すぐ |
| `AssembleRefiningCell` | 15 分 | 手の操作 | 翌日 | すぐ |
| `RunRefiningCell` | 24.5 時間〜6 日 | 日をまたぐ待ち | 2 日後〜7 日後 | 2 日後〜7 日後 |
| `AssayRefiningBath` | 30 分 | 手の操作 | 翌日 | すぐ |
| `AssayRefiningSolid` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### 鉛蓄電池

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareAccumulatorAcid` | 5 分 | 手の操作 | 翌日 | すぐ |
| `PastePlate` | 30 分 | 手の操作 | 翌日 | すぐ |
| `AssembleAccumulator` | 10 分 | 手の操作 | 翌日 | すぐ |
| `RunAccumulator` | 6.9 時間〜28 時間 | 長さで変わる | 翌日〜2 日後 | すぐ〜2 日後 |
| `ReadAccumulatorHydrometer` | 30 秒 | 手の操作 | 翌日 | すぐ |
| `AssayAccumulatorAcid` | 15 分 | 手の操作 | 翌日 | すぐ |

### 乾電池

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareDryCellElectrolyte` | 15 分 | 手の操作 | 翌日 | すぐ |
| `AssembleDryCell` | 30 分 | 手の操作 | 翌日 | すぐ |
| `RunDryCell` | 1 分〜90 日 | 長さで変わる | 翌日〜91 日後 | すぐ〜91 日後 |
| `AssayManganeseOre` | 1.5 時間 | その日に終わる待ち | 翌日 | すぐ |

### ニッケル

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `RoastNickelOre` | 5.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SmeltNickelMatte` | 5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RefineNickelMatte` | 16 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `DeadRoastNickelMatte` | 9.5 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `ReduceNickelOxide` | 6 時間 | その日に終わる待ち | 翌日 | すぐ |
| `DissolveNickelOxide` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `PrecipitateNickelHydroxide` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssembleNickelIronCell` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RunNickelIronCell` | 4.7 時間〜7 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayNickelSample` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### アルミニウムの電解

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareSmelterBath` | 10 分 | 手の操作 | 翌日 | すぐ |
| `AssembleSmelter` | 15 分 | 手の操作 | 翌日 | すぐ |
| `HeatSmelter` | 1.8 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RunSmelter` | 8 分〜1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FeedSmelter` | 投入（短い） | 手の操作 | 翌日 | すぐ |
| `TapSmelterMetal` | 5 分 | 手の操作 | 翌日 | すぐ |
| `SampleSmelterBath` | 5 分 | 手の操作 | 翌日 | すぐ |
| `AssaySmelterBath` | 30 分 | 手の操作 | 翌日 | すぐ |

### バイヤー法

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `PrepareBayerLiquor` | 15 分 | 手の操作 | 翌日 | すぐ |
| `DigestBauxite` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `WashRedMud` | 3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `PrecipitateHydrate` | 3 日 | 日をまたぐ待ち | 4 日後 | 4 日後 |
| `CalcineHydrate` | 1.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayBayerSolid` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayBayerLiquor` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### 炭素陽極

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CalcineCoke` | 5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `MixAnodePaste` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `BakeAnode` | 10 時間〜26 時間 | 日をまたぐ待ち | 翌日〜2 日後 | 翌日〜2 日後 |
| `AssayAnodeCarbon` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |

### フッ化物

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `MakeHydrofluoricAcid` | 5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `PrecipitateCryolite` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FluorinateAlumina` | 13 時間 | 日をまたぐ待ち | 翌日 | 翌日 |
| `AssayFluorideSolid` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayHydrofluoricAcid` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |

### 核・放射

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `InstallNuclearDetector` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `ReceiveNuclearSample` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `SeparateNuclearSample` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `WaitNuclear` | 1 時間〜30 日 | 長さで変わる | 翌日〜31 日後 | すぐ〜31 日後 |
| `MeasureNuclearBackground` | 指定の測定時間 | 待ち（指定で決まる） | 翌日（長ければその日数） | 8 時間以内ならすぐ。超えれば列で日数 |
| `MeasureNuclearSample` | 10 秒〜10 分 | 手の操作 | 翌日 | すぐ |
| `CalculateNuclearNet` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `FitNuclearHalfLife` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `ReceiveNuclearLot` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `RunOreStep` | 8 時間 | 日をまたぐ待ち | 翌日 | 翌日 |

### 写真

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `MixPhotoSolutions` | 5 分 | 手の操作 | 翌日 | すぐ |
| `DissolveSilverInAcid` | 30 分 | 手の操作 | 翌日 | すぐ |
| `CoatPhotoSheet` | 15 分 | 手の操作 | 翌日 | すぐ |
| `ExposePhotoSheet` | 1 分〜3 分 | 手の操作 | 翌日 | すぐ |
| `ImmersePhotoSheet` | 6 分〜16 分 | 手の操作 | 翌日 | すぐ |
| `ReadPhotoDensity` | 2 分 | 手の操作 | 翌日 | すぐ |
| `WeighPhotoSheet` | 2 分 | 手の操作 | 翌日 | すぐ |
| `MakeSilverMirror` | 10 分〜20 分 | 手の操作 | 翌日 | すぐ |
| `ReadMirror` | 2 分 | 手の操作 | 翌日 | すぐ |
| `RecoverSilverWithIron` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `StripBromine` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `MakePotassiumBromide` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssayBromideSalt` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `MakeEmulsion` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RipenEmulsion` | 55 分 | その日に終わる待ち | 翌日 | すぐ |
| `WashEmulsion` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoatDryPlate` | 12.2 時間 | 日をまたぐ待ち | 翌日 | 翌日 |

### 保存食・膠

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `Provision` | 30 分〜60 日 | 長さで変わる | 翌日〜61 日後 | すぐ〜61 日後 |

### 亜酸化銅

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `WeighCopperSample` | 2 分 | 手の操作 | 翌日 | すぐ |
| `OxidizeCopperPlate` | 25 分 | 手の操作 | 翌日 | すぐ |
| `PolishCopperPlate` | 15 分 | 手の操作 | 翌日 | すぐ |
| `ReduceCopperSolution` | 25 分〜2.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `FilterCopperPrecipitate` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `TestCopperPowder` | 15 分 | 手の操作 | 翌日 | すぐ |
| `ReduceCopperInHydrogen` | 1.5 時間 | その日に終わる待ち | 翌日 | すぐ |

### ケイ素

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `RunElectricFurnace` | 4 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AssaySilicon` | 1.2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `ChlorinateSilicon` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `RectifyChlorosilane` | 1.9 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AnalyseChlorosilane` | 10 分 | 手の操作 | 翌日 | すぐ |

### 電気の計算

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CalculateElectrodeMassChange` | 0 秒 | 手の操作 | 翌日 | すぐ |
| `CalculateCurrentEfficiency` | 0 秒 | 手の操作 | 翌日 | すぐ |

### 湿式の銅

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `ChargeWetCopperTank` | 15 分 | 手の操作 | 翌日 | すぐ |
| `AddToWetCopperTank` | 投入（短い） | 手の操作 | 翌日 | すぐ |
| `RunWetCopperTank` | 6.5 時間〜8.5 時間 | 長さで変わる | 翌日 | すぐ〜翌日 |
| `SeparateWetCopperTank` | 45 分 | 手の操作 | 翌日 | すぐ |
| `AssayWetCopperLiquor` | 30 分 | 手の操作 | 翌日 | すぐ |
| `AssayWetCopperSolid` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### 火法の銅

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `ChargeCopperHearth` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AddToCopperHearth` | 投入（短い） | 手の操作 | 翌日 | すぐ |
| `BlowCopperHearth` | 1 時間〜2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `PoleCopperHearth` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `SkimCopperHearth` | 30 分 | 手の操作 | 翌日 | すぐ |
| `SampleCopperHearth` | 10 分 | 手の操作 | 翌日 | すぐ |
| `CastCopperAnode` | 30 分 | 手の操作 | 翌日 | すぐ |
| `AssayCopperSample` | 15 分 | 手の操作 | 翌日 | すぐ |

### 高圧・合成

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `HpWashGas` | 30 分 | 手の操作 | 翌日 | すぐ |
| `HpDeoxidizeGas` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HpBurnHydrogen` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HpMixGases` | 15 分 | 手の操作 | 翌日 | すぐ |
| `HpDryGas` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HpCompressGas` | 31 分〜53 分 | その日に終わる待ち | 翌日 | すぐ |
| `HpRunSynthesisTube` | 3 時間〜6 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HpTitrateAmmonia` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HpMeasureGasWater` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `HpAnalyseGas` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |

### 石炭ガス

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CoalRunGenerator` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoalShiftGas` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoalScrubGas` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoalCopperWash` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoalRegenerateLiquor` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoalAnalyseGas` | 1.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CoalMeasureCarbonMonoxide` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### 空気の分離

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `AirLiquefy` | 1.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AirBoilOff` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `AirRunPlant` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### コークス炉ガス

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `CokeWaterWash` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CokeAmmoniaWash` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `CokeSeparate` | 2 時間 | その日に終わる待ち | 翌日 | すぐ |

### 高圧の秤量と観察

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `HpWeighLot` | 15 分 | 手の操作 | 翌日 | すぐ |
| `HpObserve` | 2 分 | 手の操作 | 翌日 | すぐ |

### 硝酸

| 操作 | モデルの時間 | 区分 | 今（RT1） | 直した後 |
|---|---|---|---|---|
| `NitricRetort` | 2.5 時間 | その日に終わる待ち | 翌日 | すぐ |
| `NitricOxidizeAmmonia` | 1 時間〜1.1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `NitricAbsorbGas` | 1.2 時間〜3 時間 | その日に終わる待ち | 翌日 | すぐ |
| `NitricSodaBottle` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `NitricTitrate` | 1 時間 | その日に終わる待ち | 翌日 | すぐ |
| `NitricHydrometer` | 15 分 | 手の操作 | 翌日 | すぐ |
| `NitricVentGas` | 2 分 | 手の操作 | 翌日 | すぐ |
| `NitricWeighLot` | 秤量（短い） | 手の操作 | 翌日 | すぐ |
| `NitricObserve` | 2 分 | 手の操作 | 翌日 | すぐ |
| `NitricPour` | 2 分 | 手の操作 | 翌日 | すぐ |

## 4. 実験台の外で日数がかかるもの（変えない）

| もの | 扱い |
|---|---|
| パイロットの運転（`RunLeadChamberPilot`・`RecoverAmmoniaPilot`・`RunPreheaterPilot`、「運転の日数」） | 今のまま |
| 現地調査（2 日＋運搬） | 今のまま |
| 他の地域への試料の輸送（研究の試料、水の試料） | 今のまま |
| 工場の試運転・施設の運転 | 今のまま |

水の分析台（分析ごと）は作業の列を通るので、同じ判定になる：蒸発残留物・塩化物・硬度・密度はその日、硫酸塩（一晩置く、約 14.5 時間）は翌日。

## 5. 古いセーブの扱い（案）

作業の列に、直した後なら「その場で終わる」作業が残っている古いセーブについて。

| 案 | 内容 | 利点 | 欠点 |
|---|---|---|---|
| **A（推奨）** | 読み込んだときに、**作業中**のうち当てはまるものをその日のうちに終わらせる。**待ち**の作業は、次に始まるときに新しい判定で終わる | 方針（「読み込んだら終わったものとしてよい」）どおり。長い作業は変わらない | その作業を含むセーブは、読み込んだだけで結果のバイトが変わる（試料の状態・研究ノート・作業の状態が、翌日ではなく当日の分になる） |
| B | 何もしない。作業中の作業は今までどおり翌日に終わる | 読み込んで日を進めたバイトが直す前と同じ | 1 回だけ待たされる |

A を実装する。バイトが変わるのは「短い作業が作業中・待ちのまま保存されたセーブ」だけで、理由は上のとおり（完了の日が 1 日早くなる、または待ちの作業が 1 日早く終わる）。そうでないセーブは変わらないことを確かめる。

## 6. コーディネーターの決定（2026-12-12）

質問した 4 点と古いセーブの扱いへの答え。

1. 研究所の 1 日の作業時間は **8 時間**。
2. 実験台は下書きと送る形のまま。その場で終わる下書きでは釦を **「実行する（仮）」**、日をまたぐときだけ **「依頼する」＋日数（仮）** にする。各分析台の画面の釦（操作の名前）は変えない。
3. その場で終わる作業に実験台・研究員・日給は要らない（試薬・燃料の代金は今どおり）。
4. 依頼ごとに判定し、1 日の中の合計時間は数えない **[簡略化]**。同じ試料に数時間の操作を何度も依頼すると、試料の時計は世界の日付より先に進む。研究員の手の時間の上限もない。
5. 古いセーブは案 A。

## 7. 実装

- 判定は作業の列の開始の 1 か所（`WorkState::start_ready_with`）。依頼のとき（`new`）は、試料が手元にあれば実験台の空き・研究員・日給を見ない。8 時間を超えるものは今までどおりの条件で始まる。パイロットは始動の時間（`startup_seconds`）があるので、短くても列に入る。
- その場で終わった作業も「終わった作業」の一覧には残る（研究ノートの記録を開ける）。完了の通知は出さない（結果が目の前に出るため）。先に待っていた作業が順番で終わったときは通知する。
- すぐできるのに行えない手順、払えない手順は、列に残さず断る（`conditions`・`material_funds`。文は既存の「この試料では、この手順を行えません」「資金が足りないため、この作業を始められません。」）。
- 見込み：その場で終わるときは `days` が 0（結果の日 ＝ 今日）。
- 新しい文（仮）：`research_work.draft.execute`「実行する（仮）」、`research_work.draft.request_days`「依頼する（%d 日）（仮）」、`research_work.draft.request_days_minimum`「依頼する（%d 日以上）（仮）」（乾燥などの時間が見込みに入らないとき）。試料が手元にないときや、先の作業を待つときは、日数なしの「依頼する」。
- 設定：`work.toml` の `same_day_seconds = 28800`。8 時間は保存に出さないので、古いセーブの設定のバイトは変わらない。0 にすると全部を列に入れる（列の試験で使う）。

## 8. 確かめ（2026-12-12）

- Rust：`chemifacta-research`（単体 3、統合 170、無視 1）、`chemifacta-economy`（単体 49、統合 344、無視 2）、`chemifacta-godot`（210、無視 4）が通る。`cargo clippy --all-targets -- -D warnings`、`cargo fmt --check`、`tools/check-ui-text.py` が通る。
- 決定論・保存則・保存と復元：研究の作業の試験（`work::`・`res3b_water::`）で確かめる。その場の作業は作業の列の開始と同じ道を通り、試料・帳簿の書き方は同じ。列の仕組みの試験は `same_day_seconds = 0` で続ける（経済の `rt1::` も同じ）。足した試験：手の操作が実験台・研究員・日給なしで終わる、8 時間の境目、試料が使われているときは待つ、行えない・払えない手順は断る、パネルの作業はその場・パイロットは列、滴定はその日・硫酸塩は翌日、古いセーブ、経済の帳簿は材料費だけ。
- Godot：`sandbox-1〜3`・`adv1s`・`res3s`・`met5s` と、実験台・分析台を触る全部のスイート（`run` の一覧のうち化学・研究に関わるもの）が通る。
  - 短い作業は「結果が届くまで日を進める」から「当日に終わった」に期待を改めた（`game/tests/rt2_done.gd`）。
  - 待っている間の画面（鍵のかかった台、結果の日の表示、研究所の窓、台の間の運び）は今も日をまたぐ作業と古いセーブで使うので、試験は残した。試験用の口 `research_set_working_day(0)` で全部の依頼を列に入れて確かめる（画面からは呼べない）。
  - `n2d` の 3 回目の運転（再現性）は、「別の日に」のとおり 1 日進めてから行う。今までは作業の所要日数で自然に別の日になっていた。
  - 画面を閉じた直後に結果が届くと、結果の欄へ送る処理がエラーになった。各画面の `_scroll_to_results` に、木にないときは何もしない確かめを足した。
- 古いセーブ（基準 05026397 の一時の作業ツリーで作り、今の版で読んで比べた）：
  - 長い作業だけ：読み込んだ直後も 8 日後も**バイトが同じ**。
  - 短い作業が作業中：読み込んだ直後に、その作業は完了になる（試料の状態・操作の記録・実験台の空き・研究ノートに出す分が当日の分になる）。8 日後の違いは、その作業の完了の日・予定の日・記録の日付が **1 日早い**ことだけで、試料の状態は同じ。理由は §5 の案 A。
