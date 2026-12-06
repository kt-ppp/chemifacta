# FERM2-4 医薬と食品の画面の文言

> 執筆者：コーディネーター（Claude）。2026-12-06。鍵は docs/process/FERM2.md の 8・9・11 章。鍵の名前は Worker が既存の形に合わせる。足りない文は TODO で報告する。見た目の調整は最後のデザイン調整まで不要（利用者の方針）。温度は ℃、体積は mL、圧力は気圧で出す。分析する前に組成・純度を画面が教えない。**薬の効き目を述べる文は出さない**（この世界の住民への効き目は分からない）。

## 実験の画面
- タブの名前：「医薬」「食品」（実験の画面の一覧には「医薬の実験」「食品の実験」）。
- 説明（医薬）：「すでにある薬品から、規格に合う医薬の化学品を合成し、精製して試験します。値打ちは純度で決まります。」
- 説明（食品）：「作物の糖液から精製した砂糖をつくり、重曹の規格を試験します。」

### 医薬の操作の名前
carboxylate＝フェノールの塩に二酸化炭素を圧入する、acidify＝酸を加えてサリチル酸を沈める、recrystallise＝再結晶する、dry＝乾かす、acetanilide＝アニリンを酢酸と煮てアセトアニリドをつくる、aspirin＝サリチル酸をアセチル化する、drown＝水に注いで沈める、ester＝メタノールとエステルにする、ether＝エタノールと硫酸でエーテルを蒸留する、chloroform＝エタノールとさらし粉でクロロホルムを蒸留する、rectify＝精留する。
産物の名前：`*_distillate`＝留出液、`*_liquor`＝母液、`*_residue`＝残り、`*_vapour`＝出た蒸気、`*_pot`＝釜の残り、`rectify_forerun`＝初留。
経路：kolbe＝Kolbe 法（ナトリウム塩）、schmitt＝Schmitt 法（加圧）。酸：塩酸・硫酸。溶媒：水・90 % エタノール。
商人の品：フェノール、アニリン、氷酢酸、無水酢酸、メタノール、90 % エタノール、アセトン、さらし粉。

### 医薬の試験と読み
melting_point＝融点（読み「融点 %s ℃」）、ferric_chloride＝塩化鉄(III)の試験、ash_residue＝強熱の残分（「残分 %s %%」）、acid_titration＝酸の滴定（「N/10 水酸化ナトリウム %s mL」）、gravity＝比重（「比重 %s（25 ℃）」）、litmus＝リトマス、chloride＝塩化物の試験、aldehyde＝アルデヒドの試験、look＝見る。
判定：ferric_violet＝紫になる、ferric_faint_violet＝かすかに紫になる、ferric_no_colour＝色が変わらない、litmus_acid＝酸性、litmus_alkaline＝アルカリ性、litmus_neutral＝中性、chloride_turbid＝白く濁る、chloride_clear＝濁らない、aldehyde_reduces＝還元する（アルデヒドがある）、aldehyde_no_reaction＝変化しない。
外観：white_powder＝白い粉、brown_cake＝茶色の塊、white_crystals＝白い結晶、tinted_crystals＝色のついた結晶、damp_crystals＝湿った結晶、paste＝どろどろした塊、clear_mobile_liquid＝さらさらした透明な液、clear_liquid＝透明な液、clear_heavy_liquid＝重い透明な液、cloudy_liquid＝濁った液、dark_liquid＝黒っぽい液、gas＝気体。
規格の判定：「規格に合う（米国薬局方 第 9 版）」「規格に合わない：%s」。

### 食品の操作の名前
melt＝粗糖を溶かす、defecate＝石灰で清浄する、carbonate＝二酸化炭素を吹き込む（炭酸化）、evaporate＝煮詰める、filter＝骨炭でろ過する、sweeten_off＝骨炭から糖を洗い出す、revivify＝骨炭を焼き直す、crystallise＝結晶させる、dry＝乾かす。
産物：`carbonate_scum`＝石灰のあく、`evaporate_scale`＝釜の湯あか、`filter_spent`＝使った骨炭、`sweeten_off_water`＝洗い出した水、`crystallise_syrup`＝糖蜜、`*_gas`＝出た気体、`*_vapour`＝出た蒸気。
ガス：二酸化炭素・二酸化硫黄。商人の品：甘根の浸出液（diffusion_juice）、粗糖、消石灰、骨炭、粗製の重曹、精製の重曹。製品：精製糖、重曹。

### 食品の試験と読み
brix＝Brix（「Brix %s 度」）、polarisation＝旋光度（「糖度 %s °Z」）、reducing＝還元糖（「%s %%」）、alkalinity＝アルカリ度（「%s %% CaO」）、colour＝色、ash＝灰分、moisture＝水分、char_activity＝骨炭の脱色の力、char_sulphide＝骨炭の硫化物、ignition_loss＝強熱減量、bicarbonate_titration＝重曹の滴定（「N 硫酸 %s mL」）、chloride＝塩化物の試験。割合の読みは「%s %%」。
判定：phenolphthalein_red＝赤くなる、phenolphthalein_colourless＝色が出ない、chloride_turbid＝白く濁る、chloride_clear＝濁らない。
外観：white_crystals＝白い結晶、tinted_crystals＝色のついた結晶、brown_crystals＝茶色の結晶、damp_crystals＝湿った結晶、white_powder＝白い粉、damp_powder＝湿った粉、paste＝どろどろした塊、clear_liquid＝透明な液、amber_liquid＝こはく色の液、dark_liquid＝黒っぽい液、cloudy_liquid＝濁った液、black_granules＝黒い粒、wet_black_granules＝湿った黒い粒、gas＝気体。
規格の項目：polarisation＝糖度、moisture＝水分、ash＝灰分、colour＝色、reducing＝還元糖、assay＝含量、ignition_loss＝強熱減量、carbonate＝炭酸塩、chloride＝塩化物。

### 断るとき（医薬 `pharma:` と食品 `food:`）
- 範囲の外（charge・water・temperature・bed_temperature・hours・pressure・gas・air・lime・brix・alkali_ratio・catalyst・cut・water_fraction・wash の `_out_of_range`）：「%s が計算できる範囲の外です。」（%s は欄の名前。欄の名前は上の入力の見出しを使う）
- insufficient_material＝材料が足りません。unknown_substance・wrong_material＝この操作に使えない物です。container・missing＝入れ物がありません。instrument＝その計測器がありません。empty_lot＝中身がありません。bad・bad_stock＝この品は使えません。
- no_phenol＝フェノールがありません。no_aniline＝アニリンがありません。no_acetic_acid＝酢酸がありません。no_salicylic_acid＝サリチル酸がありません。no_anhydride＝無水酢酸がありません。no_methanol＝メタノールがありません。no_ethanol＝エタノールがありません。no_substrate＝原料がありません。no_bleaching_powder＝さらし粉がありません。no_water＝水がありません。no_juice＝糖液がありません。no_lime＝石灰がありません。no_sugar＝砂糖がありません。
- pressure_too_low＝圧力が低すぎて反応が進みません。pressure_too_high＝この器具の耐えられる圧力を超えます。temperature_too_low＝温度が低すぎて反応が進みません。not_enough_water＝水が足りません。lime_shortage＝石灰が足りません。catalyst_too_much＝触媒が多すぎます。cooling_order＝冷やす先の温度は、今の温度より低くしてください。dry_too_hot＝この温度では品が溶けるか分解します。above_melting＝融点より高い温度です。not_a_crystalline_solid＝結晶の固体ではありません。not_a_liquid＝液ではありません。brix_not_higher＝煮詰めた後の Brix は、今より高くしてください。supersaturated＝過飽和で、計算できる範囲の外です。not_clear＝液が澄んでいないので、ろ過できません。

### 注記（実験の画面）
- 「規格は米国薬局方 第 9 版（1916）によります。」
- 「薬が体にどう効くかは扱いません。純度と規格だけを試験します。」
- 「エーテルとクロロホルムの蒸気は燃えやすいか体に害があります。」

## 工場・市場・立地
- 工場「製薬所」：「サリチル酸・アスピリン・アセトアニリドを合成し、再結晶して規格に合わせます。」「溶剤所」：「エタノールからエーテルとクロロホルムを蒸留します。」「精糖所」：「甘根の糖液を清浄し、骨炭でろ過して精製糖を結晶させます。」
- 倉庫の品：サリチル酸、アスピリン（アセチルサリチル酸）、アセトアニリド、エーテル、クロロホルム、精製糖、骨炭。
- 止まった理由：no_salicylic_acid＝倉庫にサリチル酸がないため、止まっています。no_acetic_acid_feed＝倉庫に酢酸がないため、止まっています。（no_phenol・no_spirit・no_sugar_syrup は既存の文）。足りない物の表示：「足りない物：%s」（フェノール・サリチル酸・酢酸）。
- 出荷の断り：no_*＝倉庫に %s がありません。off_specification（薬と溶剤）＝規格に合わないので、医薬としては売れません。精糖が規格に合わないとき：「規格に合わないので、粗糖の値段（%s 倍）で売りました。」
- 市場の買い手：drug_makers_and_dyers＝薬の製造所と染め物屋、druggists_tablet_makers＝薬種商と錠剤の製造所、druggists_and_dye_intermediates＝薬種商と染料の中間品の製造所、hospital_and_laboratory_suppliers＝病院と研究室の納入業者、importing_refiners_and_confectioners＝砂糖の精製所と菓子屋。
- 事故：既存の火災の文。工場の名前は「溶剤所」。
- 立地の比較：製法の名前「サリチル酸」「精製糖」。帯の最後「サリチル酸 1 kg あたり」「精製糖 1 t あたり」。見積もれない理由：no_phenol_source＝フェノールの工場がないため、見積もれません。no_syrup_source＝糖液をつくる前処理所がないため、見積もれません。
- 注記（市場）：「医薬は規格に合うものだけが売れます。値段は 1919〜1920 年の米国の値から換算した推定です。」
