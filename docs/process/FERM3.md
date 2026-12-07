# FERM3 ゼラチン・デンプン・食品の保存：出典、値の案、決めること

方針文書：[docs/design/ferm2-pharma-food.md](../design/ferm2-pharma-food.md) の末尾「FERM3」。前段：[FERM1.md](FERM1.md)、[FERM2.md](FERM2.md)、[ADV1f.md](ADV1f.md) §8〜9（乾板）。

> 表記：**[史料]**＝出典の記載値、**[推算]**＝記載値からの換算・計算、**[暫定]**＝出典に欠けるゲームの仮値、**[簡略化]**＝計算の粒度の整理、**[要照合]**＝OCR の数字をページ画像で確かめていないもの。

---

## 0. 結論の要約

1. **ゼラチンと膠**：Bogue（1922）に、原料ごとの水分と収量、石灰漬けの量と日数、分取の煮出しの温度、清澄、乾燥、熱で弱る速さ、元素分析、等級と値段がそろう。皮と骨の両方を作れる。
2. **デンプン**：FERM1 の前処理工場は、丸芋からデンプンをすでに作っている（回収率 0.85 [暫定]）。FERM3 で足すのは、実験台の湿式分離（収率と灰分の選択）と、規格を満たす品の市場。甘根はショ糖の作物でデンプンがないので、原料は丸芋。
3. **食品の保存**：塩は「水を奪って腐敗を止める」（米国漁業局 1922）。塩水 10 %（長く置くなら 15 %）、酢酸 3 %（米国農務省 1925）がしきい値になる。水分活性は、中核にある食塩水の模型で計算する。
4. 重曹は FERM2 にあるので飛ばす。
5. 推奨：Q1〜Q7 はすべて案 A。段階は 3 つ（§4）。答えを待たずに推奨で進める。

---

## 1. 出典

すべて archive.org の全文テキスト。汎用の User-Agent で取得した。米国政府の刊行物か、1931 年より前の米国の刊行物だけ。

| ID（仮） | 書誌 | SHA-256（全文テキスト） | 用途 |
|---|---|---|---|
| **BO22** | R. H. Bogue, *The Chemistry and Technology of Gelatin and Glue*, McGraw-Hill, 1922（IA `chemistrytechnol00bogurich`）。第 6 章は R. C. Shuey | `77bc19602751346edda7bee1f84a28ee6a851160b2fe2f6234168cc6821ec8c0` | 製法、収量、元素分析、熱による弱化、等級、値段 |
| **USP9** | *The Pharmacopoeia of the United States*, 9th rev., 1916（FERM2 と同じファイル） | `46dabd5ae765a958e61cce66681008abdaaf13200244c9b55c8e415ade115da8` | ゼラチンとデンプンの規格 |
| **W00** | H. W. Wiley, *The Manufacture of Starch from Potatoes and Cassava*, USDA Div. of Chemistry Bull. 58, 1900（IA `manufactureofsta58wile`） | `d138c13887c6458cc58e60a53ef63d1c59403a67109c22caf2ffaaa4fdc27756` | 湿式のデンプン分離、収量、値段 |
| **T22** | H. F. Taylor, *Principles Involved in the Preservation of Fish by Salt*, U.S. Bureau of Fisheries, 1922（IA `principlesinvolv00tayl`） | `745faef5239335b7fa605cea4924f783726608f6cb2b523f62ce13f420e4ecdf` | 塩の働き、塩の不純物と浸透、乾塩と塩水、温度と腐敗 |
| **FB1438** | *Making Fermented Pickles*, USDA Farmers' Bulletin 1438, 1925 版（IA `CAT31298110`） | `26c06ad03dd1b6f46d89abc006aeb7a30022c2f961c072e40999dcf5754b04d4` | 塩水と酢の濃さのしきい値 |

---

## 2. 確かめた値

### 2.1 ゼラチンと膠（BO22）

**原料と収量 [史料：表 42・43]**（原料の質量に対する %）

| 原料 | 水分 | 膠 | 脂 | 残りかす |
|---|---|---|---|---|
| 皮くず（塩蔵の生） | 30〜40 | 18 | 3 | 8 |
| 皮くず（石灰漬け済み） | 50〜70 | 14 | 2〜4 | 10 |
| 皮くず（乾燥） | 10 | 35 | 1 | 5〜10 |
| 生の骨（頭・足など） | 40〜60 | 10〜14 | 5〜12 | 28〜45 |
| 乾いた骨（集荷品） | 10〜15 | 15 | 2〜4 | 50〜60 |

角と蹄はゼラチンを含まない。

**工程 [史料]**
- **洗い**：塩と血を落とす。塩が残ると膨らみが妨げられる。
- **石灰漬け**：石灰は原料の約 10 %、液を何回か替える。日数は 30〜60 日（皮の厚さと種類による）。苛性ソーダならずっと短い。石灰漬けは混じりもののたんぱく質（アルブミン・ムチン）を溶かす。長すぎるとコラーゲンも溶ける。
- **脱灰**：水洗いの後、薄い塩酸か亜硫酸で中和して膨らませる。亜硫酸は漂白と防腐を兼ねるが、食用では後で除く。
- **煮出し**：最初は 140 °F（60 °C）で、液のゼラチンが約 5 % になるまで。液を抜き、次は 10〜15 °F 高くする。4 回以上くり返し、最後は 212 °F（100 °C）。初めの液は融点が低く、次の液が最も強く、その後は下がる。
- **清澄とろ過**：卵白や血のアルブミン、明ばんと石灰、リン酸、パルプのろ層。灰分を下げることが目的の一つ。
- **濃縮**：減圧缶。**冷やして固め、切って、風で乾かす**。乾燥の空気の湿球温度がゼリーの融点を超えると溶ける。市販品の水分は 8〜16 %（上等な品ほど多い）。
- **骨**：砕いて洗い、脱脂する。そのまま（常圧か加圧で）煮出すか、2〜5 % の塩酸で灰分を溶かして**オセイン**にする（骨 1 に 22° ボーメの塩酸約 1）。反応は Ca₃(PO₄)₂ ＋ 4 HCl → 2 CaCl₂ ＋ Ca(H₂PO₄)₂。オセインは皮と同じように石灰漬けする。乾いたオセインの膠の収量は 70〜80 %。リン酸カルシウムは副産物（肥料）。

**熱で弱る速さ [史料]**
- 80 °C の膠の液（膠 1：水 2.5）を 12 時間：接着の強さが 67 % 失われる（毎時 5 % 以上）。
- 65.5 °C で 20 時間：30〜45 % の低下（Linder & Frost）。
- 米国林野局：80 °C では 7 時間で約半分。
- 強さは、分解していないゼラチンの割合に比例する。
- **[推算]**：一次反応とすると k(80 °C)＝0.092 /h、k(65.5 °C)＝0.024 /h（38 % 低下とした）。活性化エネルギーは約 94 kJ/mol。

**元素分析 [史料：表 15]**（灰を除くゼラチン、C. R. Smith）：C 50.52、H 6.81、N 17.53、O（S を含む）25.15 %。コラーゲン（Hofmeister）は C 50.75、H 6.47、N 17.86、O 24.92 %。
→ **[簡略化]** コラーゲン・ゼラチン・分解物は同じ組成の塊とする。元素が保存される。アンモニアの発生（石灰漬けと煮出しで少量）は扱わない。

**規格と値段**
- 食用ゼラチン [史料：USP9]：灰分 2 % 以下、亜硫酸ガス 0.002 % 以下、熱い 2.5 % 液に腐敗臭がなく、6 °C でしっかりしたゼリーになる。5〜10 倍の水を吸って膨らむ。
- 膠の等級 [史料：BO22 表 58]：ゼリー強さで数字をつける（Alexander の試験器、10 °C）。
- 値段 [史料]：膠は最上 18 セント/lb、最下 5.5 セント/lb（Kahrs 1898）。輸入ゼラチン（1914）は約 36 セント/lb **[要照合：表の OCR が崩れている]**。

### 2.2 デンプン（W00、USP9）

- **工程 [史料]**：芋を洗う → おろし機ですりおろし（水をかける）→ 約 1/60 インチの網の上で水を噴いてデンプンを洗い落とす（かすは網に残る。家畜の餌になる）→ 沈降槽（数時間で固く沈む）→ 上水を捨て、水を加えてかき混ぜ、もう一度沈める → 上の汚れた層を分ける → 乾燥室。
- **収量 [史料]**：良い芋で、市販デンプン（水分 16〜20 %）が芋の 16 %。悪い芋は 1 ブッシェル（60 lb）から 5〜7 lb（8〜12 %）。丸芋のデンプンは 18 %（FERM1）なので、回収率は約 0.74（水分 18 % として [推算]）。
- **規格 [史料：USP9]**：灰分 0.5 % 以下、水に混ぜて中性、ヨウ素で濃い青、煮て冷やすと半透明の糊。
- **値段 [史料]**：芋のデンプン 3〜4 セント/lb（1899 年までの 5 年の平均）。

### 2.3 食品の保存（T22、FB1438）

- **塩の働き [史料：T22]**：塩は水を取り出して腐敗を止める。塩そのものに特別な防腐力はない。薄いと止まらない（海水の中でも腐る）。
- **塩の不純物 [史料：T22]**：カルシウムとマグネシウムの塩は浸透を遅らせる。CaCl₂ 1 % の塩で約 7 日かかる深さに、純塩は 5.5 日未満で届く。MgCl₂ 4.7 % の塩の 5 日分は、純塩の 3 日分。不純な塩の品は白く固くなる。
- **乾塩と塩水 [史料：T22 の表]**：温度 63〜93 °F の比較で、塩水漬けの分解生成物は乾塩より平均 51 % 多い。乾塩は 80 °F で良好、塩水漬けは 80 °F で腐った。87 °F 以上は両方腐った。純塩を使うと 90〜100 °F でも良品。
- **塩水のしきい値 [史料：FB1438]**：始めは食塩 9.5〜10 % 以上、長く置くなら約 15 %。野菜は水が多く（約 90 %）、塩水を薄める。
- **酢のしきい値 [史料：FB1438]**：漬け酢は酢酸 4〜6 %。**3 % を下回ると酵母が生え、腐る**。野菜の水で薄まるので、一度酢を替える。適切な酢に浸かっていれば、いつまでも保つ。
- **水分活性 [推算]**：中核の食塩水の模型（Pitzer）で、10 % の食塩水は約 0.93、15 % は約 0.89。しきい値はこの値で表す。

---

## 3. 決めること（案 A・B。推奨はすべて A）

### Q1 原料の供給
- **A（推奨）**：骨は ACID2 の都市の骨の池（乾いた骨 4 kg/人年。骨粉・骨灰と取り合う）から買う。皮くずは地域の新しい供給（人口に比例）。量と値段は [暫定]。品の名前は「獣の骨」「獣皮のくず」だけで、種名を使わない。
- B：骨だけ。皮は扱わない。供給は増えないが、膠の主な原料が抜ける。

### Q2 製法の範囲
- **A（推奨）**：皮の道（洗い→石灰漬け→脱灰→分取の煮出し→清澄→濃縮→乾燥）と、骨の道（脱脂の煮→塩酸でオセインと副産のリン酸カルシウム→皮と同じ／または骨のまま煮出して膠）。塩酸の使い道と肥料がつながる。
- B：皮の道だけ。小さいが、骨と酸の工業のつながりがない。

### Q3 ゼリー強さと等級
- **A（推奨）**：ゼリー強さ＝分解していないゼラチンの割合に比例（BO22）。読みは 1906 年の Alexander の試験器の目盛り（g）。等級は 3 つ：**写真用**（強く、灰分 1 % 以下 [暫定]）、**食用**（USP9）、**膠**（それ以外で、固まるもの）。固まらないものは売れない。
- B：Bloom の値（1925 年の測定器）。後の時代の器具と等級になる。

### Q4 自家のゼラチンと乾板
- **A（推奨）**：写真用の規格に届く自家のゼラチンは、商人のゼラチンと**同じ**性質で乳剤に使える。届かないものは断る。商人の品も残す。ADV1f-3 の結果は変わらない。
- B：灰分やゼリー強さで感度とかぶりが連続して変わる。研究は深くなるが、数値の根拠がない（実物の増感は原料の微量の硫黄化合物によるとされ、定量の出典を持っていない）。

### Q5 デンプンの範囲
- **A（推奨）**：丸芋の湿式分離を実験台に足す（すりおろしの細かさ、洗い水、沈降の時間、洗い直しの回数 → 回収率と灰分）。工場は FERM1 の前処理工場のまま（結果を変えない）。倉庫の乾いたデンプンを、新しい市場に売れるようにする。
- B：穂実の湿式分離（浸漬とグルテンの分離）も足す。出典の追加調査が要る。

### Q6 保存する食品と模型
- **A（推奨）**：**獣の肉の塩漬け**（乾塩・塩水）と、**根菜（丸芋・甘根）の酢漬け・塩漬け**。肉は地域の新しい供給 [暫定]。模型 [簡略化]：塩と酸は時間とともに食品の水に均一に広がる。中心の水分活性が下がる（または酢酸が 3 % に届く）より先に、温度で進む分解が限度を超えると腐る。しきい値は FB1438、浸透の遅れと乾塩の速さは T22。速さの定数と温度依存は [暫定]。微生物は個別に模型にしない。健康や栄養の効果は扱わない。
- B：根菜だけ。新しい供給は要らないが、T22 の比較（乾塩・塩の不純物・温度）の主な対象が抜ける。

### Q7 工場と市場
- **A（推奨）**：新しい工場は 2 つ。**膠とゼラチンの工場**（原料と目標の等級を選ぶ）と**保存食の工場**（塩漬けか酢漬け）。デンプンは既存の工場。市場は 4 つ（膠、食用ゼラチン、デンプン、保存食）。需要は [暫定]、値段は §2 の史料の値（保存食の値は [暫定]）。出荷の検査で規格外を断る。事故と立地の比較は足さない。
- B：膠とゼラチンの工場だけ。保存は実験台まで。

---

## 4. 段階の分け方

| 段階 | 中身 |
|---|---|
| **FERM3-1** | ゼラチンと膠：台帳、中核（洗い・石灰漬け・脱灰・煮出し・清澄・濃縮・乾燥・試験）、実験台と研究ノート、乾板の乳剤への接続 |
| **FERM3-2** | デンプンと食品の保存：中核、実験台と研究ノート |
| **FERM3-3** | 工場、原料の供給（皮くず・骨・肉）、市場、セーブ |
| （後） | 画面と文言（鍵の一覧は本書に追記する） |

確かめること：元素・質量・エネルギーの保存、範囲の外を断る、決定論、古いセーブと実験の記録のバイト一致、触った試験、clippy、fmt、`check-ui-text.py`。

熱化学は USGS B2131 と公有の NBS の範囲だけ使う。たんぱく質の反応熱は値がないので扱わない [簡略化]。熱の収支は、加熱（顕熱）と蒸発（潜熱）で数える。

---

## 5. 画面で使う鍵の一覧（FERM3 は画面を作っていない）

利用者に見える文は、この段階では書いていない。画面の段階で、次の鍵に文を当てる。保存される文（研究ノートの方法名と帳簿の行）は `TODO(FERM3-screens)` の仮の文のままなので、**画面の段階で必ず置き換える**。

### 5.1 実験台

- パネル：`provisions`。
- 試薬と原料：`pv-hide` `pv-bone` `pv-lime` `pv-acid` `pv-phosphoric` `pv-water` `pv-tuber` `pv-root` `pv-meat` `pv-common-salt` `pv-pure-salt` `pv-vinegar`。
- 器具：`pv-jelly-tester` `pv-ash` `pv-moisture` `pv-salt-assay` `pv-acid-assay` `pv-hygrometer`。
- 操作：`wash` `lime` `delime` `demineralise` `precipitate_phosphate` `boil` `blend` `clarify` `evaporate` `dry_gelatin` `pack_photographic` `rasp` `settle` `dry_starch` `cure` `examine`。
- 見た目：`salted_hide` `plump_hide` `washed_hide` `crushed_bone` `soft_ossein` `clear_liquid` `cloudy_liquor` `dark_liquor` `pale_liquor` `firm_jelly` `soft_jelly` `cloudy_sheets` `pale_sheets` `amber_sheets` `brown_sheets` `white_precipitate` `starch_milk` `wet_starch` `fibrous_pulp` `grey_starch` `white_starch` `tubers` `roots` `fresh_meat` `salted_meat` `pickled_roots` `spoiled_food` `white_salt` `white_powder` `fuming_liquid` `sharp_liquid` `curing_liquor` `vapour` `waste`。
- 試験：`look` `jelly_strength` `ash` `moisture` `iodine` `salt_content` `water_activity` `acidity`。判定：`sets` `does_not_set` `iodine_blue` `iodine_no_colour`。
- 等級：`photographic` `edible` `glue` `unsaleable`。保存の結果：`keeps_long` `keeps_short` `not_cured` `spoiled`。
- 断る理由（`provisions:<鍵>`）：`acid_out_of_range` `already_dry` `already_that_strong` `charge_out_of_range` `days_out_of_range` `empty_lot` `fineness_out_of_range` `hours_out_of_range` `jelly_melts` `meat_is_salted` `no_collagen` `no_gelatin` `no_phosphate` `no_preservative` `no_starch` `no_water` `not_enough_reagent` `not_enough_water` `not_water` `solids_out_of_range` `spoiled` `starch_pastes` `temperature_out_of_range` `thickness_out_of_range` `washings_out_of_range` `will_not_set` `wrong_material`。
- ノートに保存される方法名（`research/src/saved.rs`、仮の文）：`GLUE_STOCK_PREPARATION` `BONE_LEACHING` `GLUE_BOILING` `GLUE_FINISHING` `STARCH_WASHING` `FOOD_CURING` `PROVISION_TEST`。

### 5.2 工場・供給・市場

- 工場：`glue_works`（膠・ゼラチン）、`preserving_works`（食品の保存）。
  - `glue_works` の設定：`raw`＝`hide`／`bone`、`target`＝`gelatin`／`glue`。
  - `preserving_works` の設定：`food`＝`meat`／`tuber`／`sweet_root`、`method`＝`salt`／`vinegar`（肉は `salt` だけ）。
  - Godot の `state_arg` は上の鍵を受け、`state_view` は `kind`＝`glue`／`preserving` を返す。GDScript の工場の一覧には足していない。
- 倉庫の品：`hide_pieces` `animal_bone` `animal_meat` `animal_glue` `edible_gelatin` `preserved_food`（デンプンは既存の `dried_starch`）。
- 日ごとの注文（地域ごと）：`hide` `bone` `meat`（`World::set_animal_order`・`animal_supply_view`。Godot の呼び出しは未接続）。
- 市場の品：`animal_glue` `edible_gelatin` `starch` `preserved_food`。
- 工場が止まる理由：`no_hide_pieces` `no_animal_bone` `no_animal_meat`（ほかは既存の `no_tuber` `no_sugar_root` `no_acetic_acid_feed` など）。日の不足の鍵：`hide_pieces` `animal_bone` `animal_meat`。
- 販売を断る理由：`no_animal_glue` `no_edible_gelatin` `no_starch_stock` `no_preserved_food`、規格外は既存の `off_specification`。
- 排出の口：`glue-liquor` `glue-spent-stock` `glue-filter-cake` `glue-phosphate` `glue-spoiled` `glue-vapour` `curing-liquor`。
- 商人から買う薬品：`lime` `hydrochloric_acid` `salt`（既存の鍵）。
- 帳簿の行（`economy/src/saved.rs`、仮の文）：`LEDGER_ANIMAL_SUPPLIES`。
- 値段の比（見積もりの `quality_coefficient`）：膠はゼリー強度、保存食は肉の割合。
