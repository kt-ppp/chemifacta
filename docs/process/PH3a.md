# PH3a 製法の道筋：調べと案

> 2026-12-14、Worker。方針は [docs/design/ph3-routes.md](../design/ph3-routes.md) と AGENTS.md 3.1。**コードは変えていない。この文書の内容はすべて [提案] で、決定ではない。**
> 区分：**[コード]** 今のコードとデータを読んで確かめたこと、**[提案]** 案、**[未確認]**。
> 製法の名前は仮（利用者に見える文はコーディネーターが書く）。

## 0. 先に知らせること

設計の前提と、今のゲームが合わない所。6 章の問いに対応する。

1. **実験の画面がない段がある。** 硫酸塩法の「黒灰を焼いて浸出する」段、アンモニア法の「炭酸化と焼き上げ」の段、アリザリンの合成の段には、実験台の操作がない（工場の施設だけ）[コード]。
2. **パイロットがあるのは 3 つだけ。** 製塩（`facility.tscn`）、アンモニアの回収と予熱部、鉛室の硫酸。ほかの段は「実験した」の次が「工場で動いている」になる [コード]。
3. **研究ノートは世界の状態の外にある。** 記録は Godot 側の `NotebookSession` が持ち、工場は `World` が持つ。段の状態と「次にやること」は両方を読む必要がある [コード]。
4. **「収率」は多くの段で理論収率を出せない。** 原料の中身はプレイヤーに分からないので、出せるのは「原料 1 kg あたりの製品」（プレイヤーの秤の読みから）まで。
5. **工場の条件と結果は「今の値」だけ。** 施設は最後の稼働日の記録（`Works.last`）しか持たず、過去の最良は残らない [コード]。

## 1. 製法の一覧

### 1.1 読み方

- **段**は「原料 → 工程 → 製品」の 1 つ。複数の製法が同じ段を使うので、段の表と製法の表に分けた（データの形もこの 2 つ）。
- 画面の名前は今のゲームの表示。「中央」は研究の実験台（移す・量る／加熱・恒温／測定）。操作は Rust の `Operation` の名前。
- 施設の「立地」は地図の画面の「立地調査」から建てる工場（製塩所・ソーダ工場・鉛室の硫酸）。ほかは地域の画面の建設の欄。
- 燃料の「窯の燃料」は石炭・木炭・薪から選ぶ。
- 地域：1 セラン盆地、2 オルデ湾、3 グラム丘陵、4 イスカ火山帯、5 メネス平野、6 タル高原。「注文」は商人への定期の注文、「港」は地域 2 の港の輸入。森はどの地域にもある（乾いた盆地は川沿いだけ）。

### 1.2 段の表：大事業の品に使うもの

| 段 | 原料 → 製品 | 実験の画面：操作 | パイロット | 工場の施設 | 燃料・動力 | 原料の地域 |
|---|---|---|---|---|---|---|
| `salt_evaporate` | 鹹水・海水 → 食塩 | 中央：`EvaporateFor`・`Filter`・`WashCrystals`・`Measure` | 製塩（facility） | 立地：製塩所（天日の池と平釜） | 釜の燃料 | 鹹水 1・3・6、海水 2 |
| `brine_purify` | 鹹水 → 清めた鹹水 | 中央：`PurifyBrine` | なし | 立地：工場の鹹水の清め（選ぶ） | — | 同上 |
| `preserve` | 肉・丸芋・甘根＋塩か酢 → 保存食 | 化学の実験「膠と保存食」：`Provision::Cure` | なし | 保存食の工場（塩漬け・酢漬け） | — | 注文（肉・作物） |
| `limestone_burn` | 石灰石 → 生石灰 | 窯業「石灰と結合材」：`CalcineLot` | なし | 石灰窯 | 窯の燃料 | 石灰石 1・2・3 |
| `lime_slake` | 生石灰＋水 → 消石灰 | 同上：`SlakeLime` | なし | 工場の中の工程（電解・石けんほか） | — | — |
| `wood_carbonize` | 薪 → 木炭 | 冶金「乾留」：`CarbonizeInRetort` | なし | 伐採所 → 炭焼き窯 | 薪（自分の熱） | 森 |
| `wood_distill` | 薪 → 木炭・メタノール・酢酸・木タール | 高分子「樹脂」：`DistillWoodResin` | なし | 木材乾留所 | 木のガス＋石炭 | 森 |
| `starch` | 丸芋 → 乾いたデンプン | 化学の実験「膠と保存食」：`Rasp`・`Settle`・`DryStarch` | なし | 前処理所（デンプン取り） | 石炭 | 注文（丸芋） |
| `glue_boil` | 獣皮のくず・骨 → 膠 | 同上：`Wash`・`Lime`・`Delime`・`Demineralise`・`Boil`・`Clarify`・`Evaporate` | なし | 膠とゼラチンの工場 | 石炭 | 注文（皮・骨） |
| `glass_melt` | 川砂＋ソーダ灰＋石灰石 → ガラス | 窯業「ガラス」：`AddToBatch`・`MeltBatch`・`FormGlass`・`AnnealGlass` | なし | ガラス工房（蓄熱式に改造できる） | 窯の燃料 | 川砂 5、石灰石 1・2・3 |
| `hcl_saltcake` | 食塩＋硫酸 → 芒硝（塩ケーキ）＋塩化水素 | 酸と肥料「塩酸」：`GenerateHclGas`・`AbsorbHclGas` | なし | 立地：ソーダ工場（硫酸塩法）の中。塩酸の吸収塔を付けられる | 石炭 | 塩、硫酸 |
| `black_ash` | 芒硝＋石灰石＋石炭 → ソーダ灰 | **なし** | なし | 立地：ソーダ工場（硫酸塩法） | 石炭 | 石灰石・石炭 |
| `ammonia_soda` | 鹹水＋アンモニア＋CO₂ → 重曹 → ソーダ灰 | **なし**（炭酸化と焼き上げの操作がない） | なし | 立地：ソーダ工場（アンモニア法） | 石炭 | 鹹水、石灰石 |
| `ammonia_recover` | 母液＋消石灰 → アンモニア | アンモニアの回収：`DistillAmmonia`・`DistillWithoutLime`・`DistillWithLime`・`CalculateAmmoniaRecovery` | `RecoverAmmoniaPilot`・`RunPreheaterPilot` | 同上（工場の中） | 蒸気の石炭 | 石灰石 |
| `lead_chamber` | 硫黄＋硝石＋水 → 鉛室の硫酸 | 硫酸の製造「実験台」：`BurnInBellJar`・`TestSulfatePrecipitate` | `RunLeadChamberPilot`（回収塔は `TestNitrousAbsorber`） | 立地：鉛室の硫酸工場 | 燃焼の熱 | 硫黄 1・4、硝石は商人 |
| `coke` | 石炭 → コークス（副産：タール・アンモニア水・ガス） | 冶金「乾留」：`CarbonizeInRetort` | なし | コークス炉 | 炉のガス（自分の熱） | 石炭 1・2・3 |
| `iron_smelt` | 赤鉄鉱＋コークスか木炭＋石灰石 → 銑鉄 | 冶金「るつぼ炉」：`FireCrucible`、分析 `DigestInAcid`・`IgnitePrecipitate`・`CalculateIronFraction` | なし | 高炉（熱風炉を付けられる） | コークスか木炭 | 赤鉄鉱 3、石灰石 |
| `causticize` | ソーダ灰＋消石灰 → 苛性液 | 油脂の実験：`CausticizeLye` | なし | 工場の中の工程 | 窯の燃料 | — |
| `saponify` | 油脂＋苛性液（塩で塩析）→ 石けん | 油脂の実験：`SaponifyKettle`・`SaltOutSoap`・`TakeOutSoap`・`TitrateLot` | なし | 石けん工場 | 窯の燃料 | 獣脂は注文、ヤシ油は港 |
| `superphosphate` | リン鉱石か骨灰＋硫酸 → 過リン酸石灰 | 酸と肥料「過リン酸石灰」：`MixSuperphosphate`・`CureSuperphosphate`、分析 `ExtractPhosphorus` ほか | なし | 過リン酸石灰工場 | — | リン鉱石は港、骨灰は注文、硫酸 |
| `ammonium_sulfate` | アンモニア水か液体アンモニア＋硫酸 → 硫安 | 酸と肥料「硫安」：`CrystallizeAmmoniumSulfate`・`AssayAmmonia` | なし | 硫安工場（原料を選ぶ） | 蒸気の燃料 | コークス炉のアンモニア水、硫酸 |
| `salt_electrolysis` | 食塩水＋直流 → 苛性ソーダ・塩素・水素 | 電気の実験「食塩の電気分解」：`PrepareSaltBrine`・`AssembleDiaphragmCell`・`RunDiaphragmCell`・`TitrateCatholyte` | なし | 食塩電解工場＋同じ場所の動力所 | 直流（蒸気機関か水車） | 塩 |
| `bleach` | 塩素＋消石灰 → さらし粉 | 同上：`AbsorbChlorine`・`AssayAvailableChlorine` | なし | 食塩電解工場（さらし粉の室） | — | 生石灰 |
| `tar_distill` | コールタール → 油・ピッチ・粗アントラセン | 有機の実験「タールの分留」：`DistillCoalTar` | なし | タール蒸留所 | 重油・ピッチ・石炭 | コークス炉のタール |
| `alizarin_synth` | 粗アントラセン → アリザリンのペースト | **なし**（染色の画面は出来たペーストを使うだけ） | なし | アリザリン工場（硫酸・苛性ソーダ・商人の酸化剤） | 残り物・石炭 | 同上 |
| `copper_roast_smelt` | 黄銅鉱 → マット → 粗銅 | 冶金：`FireCopperRoast`・`FireCopperMatteFurnace`・`BlowCopperConverter` | なし | 銅の製錬所（乾式） | 石炭 | 銅鉱 6 |
| `copper_wet` | 酸化銅の鉱石＋硫酸＋鉄 → セメント銅 | 電気の実験「銅」浸出と置換の槽：`ChargeWetCopperTank`・`RunWetCopperTank` | なし | 湿式銅工場 | — | 銅鉱 6、銑鉄、硫酸 |
| `copper_fire` | 粗銅・セメント銅 → 陽極銅 | 電気の実験「銅」火の精製の炉床：`ChargeCopperHearth`・`BlowCopperHearth`・`PoleCopperHearth`・`CastCopperAnode` | なし | 火の精錬所 | 石炭 | — |
| `copper_refine` | 陽極銅・買った粗銅 → 精製銅（泥・胆礬） | 電気の実験「銅」電解精錬：`PrepareRefiningBath`・`AssembleRefiningCell`・`RunRefiningCell`・`AssayRefiningSolid` | なし | 電解精錬所＋動力所 | 直流 | 粗銅は商人からも |
| `lead_reverb` | 方鉛鉱 → 粗鉛 | 冶金「鉛の反射炉」：`FireLeadFurnace`・`AssayLead` | なし | 鉛の反射炉 | 石炭 | 方鉛鉱 3 |
| `lead_blast` | 方鉛鉱＋鉄の融剤＋石灰石＋コークス → 粗鉛 | 冶金「るつぼ炉」（融剤あり）：`FireCrucible` | なし | 鉛の溶鉱炉 | コークス | 方鉛鉱・赤鉄鉱 3 |
| `hydrogen_electro` | 食塩電解の水素 → 原料ガス | 高圧「原料のガス」：`HpWashGas`・`HpDeoxidizeGas`・`HpBurnHydrogen`・`HpMixGases`・`HpDryGas` | なし | 食塩電解工場（同じ場所） | 直流 | 塩 |
| `syngas_coal` | コークス＋水蒸気 → 水素と窒素のガス | 高圧「石炭のガス」：`CoalRunGenerator`・`CoalShiftGas`・`CoalScrubGas`・`CoalCopperWash` | なし | アンモニア合成工場（水素の出どころ＝石炭） | コークス・石炭 | コークス |
| `ammonia_synth` | 水素＋窒素 → 液体アンモニア | 高圧「圧縮と合成」：`HpCompressGas`・`HpRunSynthesisTube`・`HpTitrateAmmonia` | なし | アンモニア合成工場 | 蒸気か電動機 | — |
| `nitric_retort` | ソーダ硝石＋硫酸 → 硝酸 | 酸と肥料の硝酸の欄：`NitricRetort`・`NitricTitrate` | なし | 硝酸工場（硝石のレトルト） | 石炭 | 硝石は商人 |
| `ammonia_oxidize` | アンモニア＋空気 → 硝酸 | 同上：`NitricOxidizeAmmonia`・`NitricAbsorbGas` | なし | 硝酸工場（アンモニアの酸化） | 石炭（冷却・濃縮） | — |
| `bayer` | ボーキサイト＋苛性ソーダ → アルミナ | 電気の実験（アルミナ）：`DigestBauxite`・`WashRedMud`・`PrecipitateHydrate`・`CalcineHydrate` | なし | アルミナの工場 | 石炭 | ボーキサイト 3 |
| `anode` | 石油コークスかコークス＋ピッチ → 炭素の陽極 | 電気の実験（槽の材料）：`CalcineCoke`・`MixAnodePaste`・`BakeAnode` | なし | 陽極工場 | 石炭 | — |
| `fluoride` | 蛍石＋硫酸 → 氷晶石・フッ化アルミニウム | 同上：`MakeHydrofluoricAcid`・`PrecipitateCryolite`・`FluorinateAlumina` | なし | フッ化物工場 | — | 蛍石は商人 |
| `al_electrolysis` | アルミナ＋氷晶石＋直流 → アルミニウム | 電気の実験（アルミ）：`PrepareSmelterBath`・`AssembleSmelter`・`HeatSmelter`・`RunSmelter`・`TapSmelterMetal` | なし | アルミニウムの電解所＋動力所 | 直流（大量） | 材料は自前か商人 |
| `petroleum_refine` | 原油・乾留の粗油 → 灯油・蝋・ナフサ・重油 | 石油「蒸留」「洗浄と蝋」：`DistillPetroleum`・`WashOilAcid`・`WashOilSoda`・`PressParaffin`・`FireTestOil` | なし | 製油所 | 自分の残油・石炭 | 油田（調べて分かる） |
| `shale_retort` | 油母頁岩・燭炭 → 粗油・アンモニア水 | 石油「乾留」：`RetortShale` | なし | 頁岩の乾留工場 | 乾留ガス・石炭 | 頁岩の層（調べて分かる） |
| `rubber_cure` | 生ゴム＋硫黄 → ゴム製品・エボナイト | 高分子「ゴム」：`CoagulateLatex`・`MillSulphur`・`CureRubber`・`AssayCombinedSulphur` | なし | ゴム工場 | 石炭 | 生ゴムは港、硫黄は商人 |
| `formalin` | メタノール＋空気 → ホルマリン | 高分子「樹脂」：`OxidizeMethanolResin` | なし | ホルマリン工場 | — | メタノール |
| `tar_phenol` | タールの中油 → フェノール | 同上：`ExtractTarPhenolResin`・`AcidifyPhenoxideResin` | なし | タール酸の抽出所 | — | タール |
| `synth_phenol` | ベンゼン → フェノール | 同上：`SynthesizePhenolResin` | なし | 合成フェノール工場 | 石炭 | タールの軽油 |
| `phenolic_cure` | フェノール＋ホルマリン → 熱硬化性樹脂 | 同上：`CondensePhenolicResin`・`CompoundPhenolicResin`・`CurePhenolicResin` | なし | フェノール樹脂工場 | 石炭 | — |

### 1.3 製法の表：大事業の品

出典の印は 1.6。反応式は代表の式（副反応は省く）。

| 品（大事業） | 製法（仮の名前・時代の目安） | 段 | 主な反応式 | 出典 |
|---|---|---|---|---|
| 食塩（1・2） | 平釜の煮詰め（古代から） | `salt_evaporate` | Na⁺ + Cl⁻ → NaCl(s) | [丙] Fuerer 1900（`data/industry/saltworks.toml`）。起源の年代は [未] |
| | 天日の池と平釜（古代から） | `salt_evaporate` | 同上 | [丙] 同上 |
| | 清めてから煮詰める（19 世紀の製塩） | `brine_purify` → `salt_evaporate` | Ca²⁺ + CO₃²⁻ → CaCO₃、Mg²⁺ + 2OH⁻ → Mg(OH)₂ | [丙] `data/brine-purification.toml`。年代は [未] |
| 保存食（1） | 塩漬け（古代から） | `preserve` | 反応なし（塩の浸透） | [丙] Taylor 1922（`data/ferm3/provisions.toml`） |
| | 酢漬け（古代から） | `preserve` | 同上（酸） | 同上 |
| 生石灰（1） | 石灰窯（古代から） | `limestone_burn` | CaCO₃ → CaO + CO₂ | [丙] USGS B2131（熱データ）。歴史の文は [未] |
| 木炭（1） | 炭焼き（古代から） | `wood_carbonize` | 木 → C + 揮発分 | [丙] USGS SIR 2004-5292（収量）。年代は [未] |
| | 木材の乾留（19 世紀） | `wood_distill` | 同上（液を回収） | [丙] `data/resin/`、年代は [未] |
| 乾いたデンプン（1） | 丸芋のすりおろしと沈殿（18〜19 世紀の工場） | `starch` | 反応なし（分離） | [丙] Rogers 1921（`data/ferm1/works.toml`） |
| 膠（1） | 石灰漬けと煮出し（古代から、工場は 19 世紀） | `glue_boil` | コラーゲン + H₂O → ゼラチン | [丙] Bogue 1922（`data/ferm3/provisions.toml`） |
| ガラス（2） | ソーダ石灰ガラス・るつぼ窯（古代から） | `glass_melt` | Na₂CO₃ + SiO₂ → Na₂SiO₃ + CO₂、CaCO₃ + SiO₂ → CaSiO₃ + CO₂ | [丙] `data/glass/`。年代は [未] |
| | 蓄熱式の窯（1856 年ごろから） | `glass_melt` | 同上 | [未] Siemens の年は `docs/process/CER1d.md` に記載だけ |
| ソーダ灰（2） | 硫酸塩法（ルブラン法、1791 年から） | `hcl_saltcake` → `black_ash` | 2NaCl + H₂SO₄ → Na₂SO₄ + 2HCl、Na₂SO₄ + 2C → Na₂S + 2CO₂、Na₂S + CaCO₃ → Na₂CO₃ + CaS | [甲] Leblanc process。[丙] Lunge 1880 |
| | アンモニア法（ソルベー法、1861 年から） | `ammonia_soda` ＋ `ammonia_recover`（＋`limestone_burn`） | NaCl + NH₃ + CO₂ + H₂O → NaHCO₃ + NH₄Cl、2NaHCO₃ → Na₂CO₃ + H₂O + CO₂、2NH₄Cl + Ca(OH)₂ → 2NH₃ + CaCl₂ + 2H₂O | [甲] Solvay process。[丙] Lunge 1880 |
| 銑鉄（2） | 木炭高炉（中世から） | `wood_carbonize` → `iron_smelt` | Fe₂O₃ + 3CO → 2Fe + 3CO₂ | [丙] Bell 1872（`data/metallurgy/blast-furnace.toml`） |
| | コークス高炉（1709 年から） | `coke` → `iron_smelt` | 同上、C + CO₂ → 2CO | [乙] Darby 1709。[丙] Bell 1872 |
| | 熱風の高炉（1828 年から） | 同上（熱風炉） | 同上 | [乙] Neilson 1828 |
| コークス（2） | 副産物を回収するコークス炉（19 世紀後半） | `coke` | 石炭 → C + ガス・タール・液 | [丙] USBM 510・RI 7561。年代は [未] |
| 石けん（2） | 苛性化と塩析の煮込み（古代から、化学の説明は 19 世紀初め） | `causticize` → `saponify` | Na₂CO₃ + Ca(OH)₂ → 2NaOH + CaCO₃、油脂 + 3NaOH → 石けん + グリセリン | [丙] Lamborn 1918（`docs/process/FAT1e.md`）。Chevreul の年は [未] |
| 過リン酸石灰（3） | 硫酸で分解（1842 年の特許から） | `lead_chamber` → `superphosphate` | Ca₃(PO₄)₂ + 2H₂SO₄ → Ca(H₂PO₄)₂ + 2CaSO₄ | [乙] Lawes 1842。[丙] Richardson & Watts 1863 |
| 硫安（3） | ガス液の蒸留と硫酸（19 世紀半ば） | `coke` → `ammonium_sulfate` | 2NH₃ + H₂SO₄ → (NH₄)₂SO₄ | [乙] 1860 年代から肥料。[丙] Lunge 1909 |
| | 合成アンモニアから（1913 年以後） | `ammonia_synth` → `ammonium_sulfate` | 同上 | [甲] Haber process |
| さらし粉（3） | 食塩の電解の塩素を消石灰に吸わせる（1890 年ごろから） | `salt_electrolysis` → `bleach` | 2NaCl + 2H₂O → 2NaOH + Cl₂ + H₂、Ca(OH)₂ + Cl₂ → CaCl(OCl) + H₂O | [甲] さらし粉の特許 1799（Tennant）。[丙] `data/elec/chlor-alkali.toml`。電解槽の年は [未] |
| アリザリン（3） | アントラセンから合成（1869 年から） | `coke` → `tar_distill` → `alizarin_synth` | C₁₄H₁₀ →(酸化) C₁₄H₈O₂ →(スルホン化・アルカリ融解) C₁₄H₈O₄ | [乙] Graebe・Liebermann 1869。[丙] Lunge 1909・Thorpe 1912 |
| 精製銅（3・4） | 乾式製錬と電解精錬（電解は 1869 年から） | `copper_roast_smelt` → `copper_fire` → `copper_refine` | Cu₂S + O₂ → 2Cu + SO₂、Cu(陽極) → Cu²⁺ → Cu(陰極) | [乙] Pembrey 1869。[丙] Ulke 1903・Hofman 1914 |
| | 浸出・置換と電解精錬 | `copper_wet` → `copper_fire` → `copper_refine` | Cu²⁺ + Fe → Cu + Fe²⁺ | [丙] `data/metallurgy/copper-wet.toml`。年代は [未] |
| | 買った粗銅を電解精錬 | `copper_refine` | 同上 | 同上 |
| 粗鉛（3） | 反射炉の焙焼反応法（中世から近世） | `lead_reverb` | 2PbS + 3O₂ → 2PbO + 2SO₂、PbS + 2PbO → 3Pb + SO₂ | [丙] Percy 1870・Schenck と Rassbach。年代は [未] |
| | 溶鉱炉（古代から、近代の形は 19 世紀） | `coke` → `lead_blast` | PbO + CO → Pb + CO₂ | [丙] Hofman 1918（`data/ledger/met3a.toml`） |
| 液体アンモニア（4） | 合成法・電解の水素 | `salt_electrolysis` → `hydrogen_electro` → `ammonia_synth` | N₂ + 3H₂ ⇌ 2NH₃ | [甲] Haber process（1913 年 Oppau）。[丙] U.S. Ordnance 1922 |
| | 合成法・石炭のガス | `coke` → `syngas_coal` → `ammonia_synth` | C + H₂O → CO + H₂、CO + H₂O → CO₂ + H₂ | [甲] 同上 |
| 硝酸（4） | 硝石と硫酸のレトルト（17 世紀から） | `nitric_retort` | NaNO₃ + H₂SO₄ → NaHSO₄ + HNO₃ | [甲] Nitric acid（Glauber）。[丙] `data/hp/nitric-plant.toml` |
| | アンモニアの酸化（オストワルト法、1902 年の特許） | `ammonia_synth` → `ammonia_oxidize` | 4NH₃ + 5O₂ → 4NO + 6H₂O、4NO₂ + O₂ + 2H₂O → 4HNO₃ | [甲] Ostwald process |
| アルミニウム（4） | バイヤー法と氷晶石の電解（1886〜1888 年から） | `bayer` ＋ `anode` ＋ `fluoride` → `al_electrolysis` | Al(OH)₃ + NaOH → NaAlO₂ + 2H₂O、2Al₂O₃ + 3C → 4Al + 3CO₂ | [甲] Hall–Héroult process・Bayer process。[丙] Richards 1896 |
| 灯油（4） | 原油の分留と洗浄（1850 年代から） | `petroleum_refine` | 分留（反応なし） | [乙] Young・Łukasiewicz。[丙] Redwood 1913 |
| | 頁岩・燭炭の乾留（1850 年ごろから） | `shale_retort` → `petroleum_refine` | 熱分解 | [乙] Young の特許 1850。[丙] 同上 |
| ゴム製品（4） | 硫黄で加硫（1844 年の特許） | `rubber_cure` | ポリイソプレン鎖の硫黄架橋 | [乙] Goodyear 1844。[丙] `data/rubber/` |
| フェノール樹脂（4） | タールのフェノールと木のホルマリン（1907 年の出願） | `wood_distill` → `formalin`、`coke` → `tar_distill` → `tar_phenol` → `phenolic_cure` | CH₃OH + ½O₂ → HCHO + H₂O、C₆H₅OH + HCHO →(縮合) 樹脂 | [乙] Baekeland 1907。[丙] Thorpe 1912/13 |
| | 合成フェノールを使う | `tar_distill` → `synth_phenol` → `phenolic_cure` | C₆H₆ →(スルホン化・アルカリ融解) C₆H₅OH | [丙] Thorpe 1912/13 |

大事業の品 23 種のすべてに、今のゲームで作れる製法がある。**推奨**：この表をそのまま `routes.toml` にする（1 品 1〜3 本）。

### 1.4 そのほかの主な品

市場で売れる品と、大事業の段に出る中間品。段の実験の画面と施設は、1.2 にないものはここに書く。**推奨**：PH3c の最初の版では「大事業の品」と下の表の品を、製法 1〜2 本ずつ載せる。

| 群 | 品 ← 製法（段） | 実験の画面 → 施設 | 原料・燃料・地域 |
|---|---|---|---|
| 酸・アルカリ | 硫酸 ← 鉛室法（`lead_chamber`） | 硫酸の製造 → 立地：鉛室の硫酸 | 硫黄 1・4、硝石 |
| | 塩酸 ← ルブランの塩化水素を水に吸わせる（`hcl_saltcake`） | 酸と肥料「塩酸」→ ソーダ工場の吸収塔 | — |
| | 苛性ソーダ ← 電解（`salt_electrolysis`）／苛性化（`causticize`） | 電気の実験・油脂の実験 → 食塩電解工場・石けん工場の中 | 塩／ソーダ灰・生石灰 |
| 窯業 | 磁器 ← カオリン・長石・石英の焼成 | 窯業「磁器」`FireBody`・`GlazePiece` → 磁器窯 | 長石 2、カオリンは商人、窯の燃料 |
| 金属 | 亜鉛 ← 焙焼とレトルト蒸留 | 冶金「亜鉛」`RoastZincOre`・`DistilZinc` → 亜鉛の製錬所 | 閃亜鉛鉱 3、石炭 |
| | スズ ← 焙焼・炭で還元・精製 | 冶金「スズ」`CalcineTinOre`・`SmeltTin`・`RefineTin` → スズの製錬所 | 錫石 2 |
| | 青銅 ← 銅＋スズ／ブリキ ← 鉄板＋スズ | 冶金「スズ」`CastBronze`・`DipTinplate` → 青銅の鋳造所・ブリキの工場 | — |
| | 水銀・朱 ← 辰砂の焙焼、すりと昇華 | 冶金「水銀」`RoastCinnabar`・`GrindEthiops`・`SublimeVermilion` → 水銀の製錬所 | 辰砂 4 |
| | 銀 ← アマルガム（パティオ）法 | 冶金「水銀」`PatioHeap`・`DistilAmalgam` → 銀のアマルガム工場 | 銀鉱石 4、塩・胆礬・水銀 |
| | 銀・リサージ ← パティンソン／パークスと灰吹き | 冶金 `PattinsonStep`・`ParkesDesilver`・`Cupel` → 銀の精錬所 | 粗鉛、陽極の泥 |
| 電気の材料 | 鉛蓄電池 | 化学の実験「鉛蓄電池」→ 蓄電池工場 | 鉛・リサージ・硫酸 |
| | 金属ケイ素・炭化ケイ素 | 化学の実験「ケイ素」`RunElectricFurnace` → 電気炉 | 砂 5、直流（今の炉は炭素を受け付けない：PH2a 2.2） |
| | 塩化ケイ素 | 同上 `ChlorinateSilicon`・`RectifyChlorosilane` → 塩化ケイ素の工場 | ケイ素・塩素 |
| 写真 | 感光紙 ← 硝酸銀と食塩 | 化学の実験「写真」→ 感光紙工場 | 銀・硝酸 |
| 発酵・食品 | エタノール・圧搾酵母 ← 麦芽か酸で糖化して発酵・蒸留 | 発酵と糖の実験・有機「アルコールの分留」→ 前処理所・蒸留所 | 注文（穀・芋・甘根） |
| | 酢 ← 酢づくり菌（樽・塔） | 発酵と糖の実験 `FermentAceticFerm` → 酢の工場 | エタノール |
| | 食用ゼラチン | 膠と同じ段（目標を変える） | — |
| | 精製糖 ← 清浄・骨炭ろ過・結晶 | 食品の実験 → 精糖所 | 甘根の糖液 |
| 医薬・溶剤 | サリチル酸・アスピリン・アセトアニリド | 医薬の実験 → 製薬所 | フェノールほか |
| | エーテル・クロロホルム | 医薬の実験 → 溶剤所 | エタノール・さらし粉 |
| 高分子 | カゼイン樹脂 | 高分子「樹脂」→ カゼイン樹脂工場 | 乳の注文・ホルマリン |
| | レーヨン・セロハン（ビスコース法）／銅アンモニアの糸 | 高分子「再生セルロース」→ パルプ・二硫化炭素・ビスコース・銅アンモニアの工場 | 森、硫黄、銅 |
| 石油の副産物 | パラフィン蝋・ナフサ・重油・石油コークス | 石油の実験 → 製油所 | 灯油と同じ |
| 火薬 | 黒色火薬・ダイナマイトほか | 製造の施設はない（火薬庫は買って保管するだけ） | — |
| 核 | ウランの黄色い塩・硝酸トリウム・希土類・塩化ラジウム | 化学の実験「放射能」`RunOreStep` → ウラン・トリウムの工場、ラジウムの分離室 | ウラン 3、モナズ石 2 |

反応式・年代・出典は、この表の品については**まだ調べていない** [未]。**推奨**：PH3b で文を書くときに、群ごとに確かめる。

### 1.5 原料の地域と「向いた地域」

施設の場所の条件は段ごとに `needs`（資源・水・直流）として持つ。今の地域の資源は次のとおり（`data/planet/planet.toml`）[コード]。

| 地域 | 資源 |
|---|---|
| 1 セラン盆地 | 塩湖の鹹水・石灰石・石炭・自然硫黄 |
| 2 オルデ湾 | 海水・石灰石・石炭・錫石・モナズ石・長石（港もここ） |
| 3 グラム丘陵 | 鹹水・石灰石・石炭・赤鉄鉱・黄鉄鉱・方鉛鉱・閃亜鉛鉱・ボーキサイト・軟マンガン鉱・閃ウラン鉱 |
| 4 イスカ火山帯 | 温泉水・硫黄・軽石・辰砂・銀鉱石 |
| 5 メネス平野 | 粘土・川砂 |
| 6 タル高原 | 鹹水・ソーダ硝石・ホウ砂・銅鉱・ニッケル鉱 |

### 1.6 出典の確かめの区別

- **[甲] 今回、本文の該当する文を読んだ**（二次資料、Wikipedia 英語版、2026-12-14）：[Leblanc process](https://en.wikipedia.org/wiki/Leblanc_process)（1791）、[Solvay process](https://en.wikipedia.org/wiki/Solvay_process)（1861、1864 の工場）、[Lead chamber process](https://en.wikipedia.org/wiki/Lead_chamber_process)（1746 Roebuck）、[Calcium hypochlorite](https://en.wikipedia.org/wiki/Calcium_hypochlorite)（1799）、[Haber process](https://en.wikipedia.org/wiki/Haber_process)（1913 Oppau）、[Ostwald process](https://en.wikipedia.org/wiki/Ostwald_process)（1902）、[Nitric acid](https://en.wikipedia.org/wiki/Nitric_acid)（Glauber、17 世紀）、[Hall–Héroult process](https://en.wikipedia.org/wiki/Hall%E2%80%93H%C3%A9roult_process)（1886）、[Bayer process](https://en.wikipedia.org/wiki/Bayer_process)（1888）。
- **[乙] 検索の抜粋で確かめた（本文は読んでいない）**：コークス高炉 1709・熱風 1828（[Hot blast](https://en.wikipedia.org/wiki/Hot_blast)）、[Lawes の特許 1842](https://gracesguide.co.uk/John_Bennet_Lawes)、ガス液の硫安（[History of fertilizer](https://en.wikipedia.org/wiki/History_of_fertilizer)）、[アリザリンの米国特許 1869](https://patents.google.com/patent/US95465)、[Goodyear の特許 1844](https://lemelson.mit.edu/resources/charles-goodyear)、[Bakelite 1907](https://www.acs.org/education/whatischemistry/landmarks/bakelite.html)、灯油（[Łukasiewicz](https://en.wikipedia.org/wiki/Ignacy_%C5%81ukasiewicz)）、[Pembrey の電解精錬 1869](https://onemine.org/documents/preface-the-pembrey-electrorefinery-technological-innovation-and-realization-in-the-victorian-era)。
- **[丙] プロジェクトの前の段階で読んで記録した史料**（今回は読み直していない）：表に書いた本とデータのファイル。
- **[未]** 確かめていない。特に「古代から」「中世から」の年代は全部 [未]。

画面に出す出典は、[甲][丙] を使い、[乙] は PH3b で本文を確かめてから載せることを推奨する。

## 2. まだ施設がない歴史上の製法

「載せる」は、カードに出して「このゲームでは、まだこの製法の施設がありません。」と書く。基準の案：**その品の歴史で大きな役割があり、今ある製法と比べる意味があるものだけ載せる。**

| 品 | 製法 | 推奨 | 理由 |
|---|---|---|---|
| ソーダ灰 | 海藻・塩生植物の灰（バリラ、ケルプ） | 載せる | 硫酸塩法の前の主な源 |
| さらし粉の塩素 | 二酸化マンガンと塩酸（シェーレ、ウェルドン法）、ディーコン法 | 載せる | 電解の前の製法。ルブランの塩酸の使い道 |
| 硫酸 | 接触法 | 載せる | 濃い酸の近代の製法。発煙硫酸は今は商人から |
| 硫酸 | 緑礬の乾留 | 載せない | 鉛室法より前の少量の製法 |
| アンモニア・硝酸 | 石灰窒素法、電弧法（窒素の酸化） | 載せる | 合成法と同じ時代の競争相手。電力の立地と比べられる |
| 硝石 | 硝石丘・古土法 | 載せない | 硝石は今は品として作らない |
| アルミニウム | ナトリウムで還元（Deville 法） | 載せる | 電解の前の製法 |
| アリザリン | 茜の根から（天然の染料） | 載せる | 合成との比べ。染色の実験には茜がある |
| 灯りの油 | 鯨油・種の油 | 載せない | 化学の製法ではない |
| 銑鉄 | 塊鉄炉（直接還元） | 載せない | 銑鉄ではなく錬鉄を作る |
| 鋼 | 転炉・平炉 | 載せない | 鋼の品がまだない |
| ガラス | 草木灰のカリガラス | 載せない | 配合の違いで、同じ段で試せる余地がある |
| ゴム製品 | 塩化硫黄の冷加硫 | 載せない | 小さい製法 |
| 樹脂 | セルロイド | 載せない | 大事業の品（熱硬化性樹脂）と別の物 |

年代と出典は [未]。載せるものは PH3b で確かめる。

## 3. 段の状態と「条件と結果」の引き方

### 3.1 記録の出どころ [コード]

| 出どころ | 何が残るか |
|---|---|
| 研究ノート（`NotebookRecord`） | 操作（`PlayerOperation`。温度・量・時間などの設定を含む）、プレイヤーに見える読み（`PlayerReport`）、`method`、日。真の組成や実験台の中身は入らない |
| 実験の画面の作業 | 研究所の作業が終わると、画面ごとの操作が研究ノートの記録になる |
| 製塩のパイロット | 「ノートに記録」で `method`＝工程の定型の文字列の記録。操作の段はなく、条件はメモの中の JSON |
| アンモニア・予熱部・鉛室のパイロット | `RecoverAmmoniaPilot`・`RunPreheaterPilot`・`RunLeadChamberPilot` を含む記録 |
| 工場の実績の取り込み | `Record*Factory` の記録（実験には数えない） |
| 世界の状態 | 工場（製品・製法・前日の産出）、施設（種類・設定・累計の処理量・最後の稼働日の入力と産出） |

### 3.2 状態の判定 [提案]

段ごとに、データに「見分け方」を持つ。

| 状態 | 条件 |
|---|---|
| 実験した | 研究ノートに、段の操作（`op`）を含む記録が 1 件以上。同じ操作を複数の段が使うもの（`FireCrucible`、`CarbonizeInRetort` など）は、入れた物の名前の頭（`met-coal`／`met-wood` など）か読みの計器の名前でも絞る |
| パイロットで確かめた | 段にパイロットがあり、その記録がある（製塩はパイロット規模の工程の記録） |
| 工場で動いている | 段の施設（と設定：高炉の燃料、アンモニアの水素の出どころ、硝酸の製法、ソーダの製法など）があり、止まっておらず、前日か当日にその品を出した（今の「次にやること」の `built` と同じ決まり） |
| 未試行 | 上のどれでもない |

- 上の状態ほど優先して 1 つだけ出す（工場 ＞ パイロット ＞ 実験）。工場が止まれば、下の状態に戻る。
- 原料と製品のチップは状態を持たない。段（工程）のチップだけに付ける。
- 実験台のない段（`black_ash`・`ammonia_soda`・`alizarin_synth`）は「未試行」か「工場で動いている」。チップを押すと施設を開く。
- 古いセーブは、今ある記録からそのまま状態が出る。

### 3.3 条件と結果の表 [提案]

| 欄 | 引き方 |
|---|---|
| 温度 | 記録の操作の設定（炉の温度、保持の温度など） |
| 量の比 | 記録の操作の量（例：鉱石に対する融剤、油脂に対する苛性）。設定に量のない段は「？」 |
| 収率 | プレイヤーが計算した値があればそれ（硫酸塩の割合、アンモニアの回収率など）。ほかは秤の読みから「原料 1 kg あたり %s kg」。秤の読みがなければ「？」 |
| 純度 | 分析の計器の読み（鉄・鉛・銀・亜鉛・スズ・水銀の割合、有効塩素、窒素の割合など）。なければ「？」 |

- **最良の値**：段に合う記録のうち、純度が最大の記録。純度がなければ収率が最大、どちらもなければ一番新しい記録。**4 つの欄は 1 つの記録から引く**（別の実験のよい所を寄せ集めると、作れない条件に見えるため）。下に「記録 #%d」を出す。
- 工場で動いている段は、別の行に「工場の今の値」（設定の温度、前日の産出÷投入）を出す。施設の画面に今も出ている値だけを使う。見出しの文は PH3b で決める（仮の文：`TODO 工場の今の値`）。

### 3.4 隠す値が漏れない仕組み [提案]

1. `routes.toml` には温度・比・収率・純度・規模の欄を **作らない**（`deny_unknown_fields`。数は年代だけ）。
2. 表の値は `NotebookRecord` と、施設の画面に出ている値だけから作る。`Lab`・実験台の中身・鉱床の品位を引数に取らない関数にする（型で守る）。
3. 油田と頁岩の場所は、調べるまで出さない。向いた地域はプレイヤーの知識（`PlanetKnowledge`）から作る。
4. 試験：記録のないノートでは全部「？」、秤のない記録では収率が「？」、画面の辞書に決めた鍵以外がないこと。

## 4. データ・保存・「次にやること」

### 4.1 データ `data/process/routes.toml` [提案]

文は持たず鍵だけ（`routes.route.<鍵>.name`・`.era`・`.pros`・`.cons`、`routes.step.<鍵>.name`・`.site`）。

```toml
schema = 1

[[steps]]
key = "iron_smelt"
inputs = ["hematite_ore", "coke", "limestone"]
outputs = ["pig_iron"]
screen = "metallurgy"                  # 実験の画面の鍵。実験台がない段は省く
bench = [{ op = "FireCrucible", charge = "met-ore" }]
# pilot = "salt" | "ammonia_recovery" | "preheater" | "lead_chamber"
facility = { works = "blast_furnace" }  # factory = "saltworks" なども
needs = ["hematite", "limestone"]       # 向いた地域の判定に使う
fuel = ["coke"]
temperature = "settings.temperature_c"  # 表の欄の引き方。欄がなければ省く
purity = "met-iron-analysis"

[[routes]]
key = "iron_blast_coke"
product = "pig_iron"
era_year = 1709                         # 「古代から」は省く
steps = ["coke", "iron_smelt"]          # 上流から
reactions = ["Fe2O3 + 3CO → 2Fe + 3CO2"]
available = true                        # false は「施設がありません」の製法
basis = "history"                       # history | simplified
sources = ["bell-1872"]
```

読み込みで、段の鍵・施設の種類・操作の名前が実在することを確かめる。

### 4.2 保存 [提案]

- `GreatWorks` に `routes: BTreeMap<String, String>`（鍵 `"大事業/品"`、値は製法の鍵）。`skip_serializing_if = "BTreeMap::is_empty"` で、選んでいないときは出さない（古いセーブのバイト列は変わらない）。
- 「この製法で進める」は、**大事業の品にだけ**出す（今のフェーズで見える大事業）。押すと、大事業を選ぶときと同じく `GreatWorks` の状態ができる。
- 製法が 1 本しかない品は、選んだものとして扱い、保存しない。
- 状態（未試行など）と最良の値は保存しない。毎回、記録と世界から作る。

### 4.3 判定の置き場所 [提案]

- `chemifacta-research` に `route_studies(&Notebook, &[Step])`（実験・パイロットの済みと最良の記録）。
- `chemifacta-planet` の `great_work_guidance` に、その結果（段の鍵の集まり）を引数で渡し、施設の状態と合わせる。planet は研究ノートを持たない。
- `chemifacta-godot` が 2 つをつなぎ、画面に鍵と値を返す。

### 4.4 「次にやること」[提案]

今の順（納める → 定期便）はそのまま。その後、まだ揃っていない品の製法の段を**上流から**見る。

1. 段の施設が動いている → その段は済み（実験を飛ばした人に、後から実験を求めない）。
2. 施設があって止まっている → 今の「止まっています」と不足の追跡。
3. 製法を選んでいない（2 本以上ある品） → 「%sの作り方を選びましょう。…」
4. 実験台があり、まだ実験していない → 「%sを実験台で試しましょう。…」
5. パイロットがあり、まだ確かめていない → 「%sをパイロットで確かめましょう。」
6. 鉱床が未発見 → 今の「探しましょう」、資金が足りない → 今の「資金が足りません」。
7. どれでもない → 「%sを建てましょう。%sが向いています。」
8. 全部の段が動いている → 今の「作っています」。

- フェーズ 1 の品も同じ順。今の `chain()`（品ごとの施設の固定の並び）は、製法の段に置き換える。フェーズ 2 以降の「作り方を研究しましょう」は出なくなる。
- 中間品が倉庫に十分ある段は飛ばさない（量の判定が要るため）。今の不足の追跡に任せる。

**向いた地域の判定**

- 文の 2 つ目の %s は、段ごとの条件の文（`routes.step.<鍵>.site`、例「石灰石と石炭が近い」）。
- [地図で示す] の行き先：段の `needs` を全部持つと**知られている**地域のうち、大事業の地域が当てはまればそこ、なければ定期便で一番近い地域。どこにもなければ大事業の地域。
- 川砂や赤鉄鉱のように、ある地域が 1 つだけの原料は、この判定で自然にその地域になる。新しいゲームでまだ行けない地域なら、今の「次のフェーズで開く」の扱いをそのまま使う。

## 5. 作る段階と試験

| 段階 | 内容 | 試験（触ったクレートとスイートだけ） |
|---|---|---|
| **PH3b** 文 | コーディネーター：製法と段の名前・時代・長所・短所・条件の文、出典の表示名 | `check-ui-text.py` |
| **PH3c-1** データと判定 | `routes.toml`、読み込みの検査、`route_studies`、施設の状態、最良の値、保存の欄 | `research`・`planet` の新しい試験：段ごとに**実際の操作を実行して記録を作り**、その段だけが「実験した」になる。工場の状態。秤や分析のない記録は「？」。保存の往復、決定論、古いセーブのバイト一致 |
| **PH3c-2** 画面 | 「製法」の画面、開く 3 つの入口、チップから実験の画面・施設を開く | Godot の新しいスイート `ph3`、画面の写し |
| **PH3c-3** 方針のカード | 4.4 の順、[地図で示す] | `planet` の `ph1d_guidance` の更新と追加（製法ごとの段をたどる、飛ばした実験を求めない）、Godot `ph1d`・`ph3` |

- 量の目安：段は大事業の品で約 50、そのほかの品を足して約 80。見分け方は段ごとに違うので、PH3c-1 が一番大きい。**推奨**：PH3c-1 は大事業の品の段だけで作り、そのほかの品は後の段階にする。

## 6. コーディネーターに決めてほしいこと（推奨つき）

1. **実験台のない 3 つの段**（黒灰、炭酸化と焼き上げ、アリザリンの合成）。推奨：「未試行／工場で動いている」だけにして載せる。実験の操作を足すのは別の段階。
2. **「収率」の意味**。推奨：計算した値がなければ「原料 1 kg あたり %s kg」を「収率」の欄に出す（文は確定をお願いします）。
3. **表の値は 1 つの記録から引く**（3.3）。推奨：そうする。
4. **そのほかの品の範囲**。推奨：PH3c は大事業の品だけ先に作り、1.4 の品は文と出典を確かめてから足す。
5. **「この製法で進める」は大事業の品だけ**、製法が 1 本の品は自動で選ぶ。推奨：そうする。
6. **施設がない製法**（2 章）。推奨：表の「載せる」の 6 件を載せる。
7. **[乙] の出典**。推奨：画面に出す前に PH3b で本文を確かめる。
