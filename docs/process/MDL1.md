# MDL1a 地域の基本モデル

2026-12-28。基準は `3e73aee4`。造形の最初のコミットは `e1fb3e41`。組み込み後の実画面を見て、町家の敷石と庇、工場の手すり・囲い、取水口の線を調整した。

## 自作モデル 15 点

|対象|GLB の名前|地図で見分ける形|
|---|---|---|
|町|house、townhouse、kilnhouse|赤瓦の二階家、庇のある商家、二段屋根の八角家|
|中央研究院・研究支所|academy、field_station|緑青の採光塔と黄土色の縁。中央には回廊と両翼、支所には小さな測定棟|
|製塩所|saltworks|焚き口の上に浅い平釜が二つ、奥に塩蔵|
|ソーダ工場|soda_ammonia、soda_sulfate|アンモニア法は炭酸化塔の列と石灰窯、硫酸塩法は炉棟・煙突と浸出槽|
|鉛室法の硫酸工場|lead_chamber|木組みの二連の鉛室と導管|
|採掘所・伐採所|mine、logging_camp|巻上げ車のある櫓、木口が見える丸太積み|
|森|fan_tree、spire_tree|扇のように広がる樹冠と尖った樹冠|
|町の取水口|intake|杭の上の小屋と水側の格子|
|塩湖の試験施設|pilot|天窓が二列の試験棟。施設画面で配置が変わるため、外観だけを表す|

化学工程を見分けるための模式的な外観。装置の本数・寸法・液面・色、町の戸数、樹形・本数は演出上の簡略化で、生産能力、現在の在庫、人口や植生の実測値を表さない。木の姿は架空。研究や工場の計算、保存形式、画面の文には変更なし。

## 作り直しと配置

- `tools/build-models.sh` が `art/models/common.inc` と各 `.sculta` を順に Sculta に渡す。合成は `--scene --strict --smooth 0`。長さは m、GLB は Y 上向きで敷地中央が原点。地中に入る石積み・杭・幹も造形に含めた。外部素材なし。
- `game/scripts/model_library.gd` は Godot がインポートした GLB の部品の変換と色をまとめ、種類ごとに 1 サーフェスを共有する。画面を開くたびに光を受ける材質を作り、情報表示には個々の描画ノードの `material_override` で単色を指定できる。
- `game/scripts/region_world.gd` は公開座標と地表の三角形に合わせて配置する。家は中央の広場の周りに並べ、川・工場と重なる区画を除く。森は公開の森林割合と地図のシード、セル座標から生成。遠景は既存の森林マスク、近景は通常最大 5 × 5 セル、軽量は 3 × 3 セルの MultiMesh。遠景の町家は同じ GLB の壁と屋根を残し、窓や柱を省く。木は距離に応じて本数を減らし、遠くの木の影を省く。軽量時は街区の外周と木を間引く。
- 取水口の点と川側のクリック位置を維持し、小屋も選択対象にした。青い線は近くでは細くする。夕方・装置の情報表示を持つ施設画面は別のシーンで、今回の変更対象外。

## ゲーム画面と検証

地域シード 8141。資源を調査してアンモニア法の工場を建設した第 3 日の保存データを使い、地域画面の大事業カードを畳んで撮影した。

[全景](../design/models/overview.png) ／ [町と中央研究院](../design/models/town.png) ／ [ソーダ工場](../design/models/factory.png) ／ [森](../design/models/forest.png) ／ [取水口](../design/models/intake.png)

- 連続して 2 回再生成し、全 15 GLB の SHA-256 が一致。Sculta のプレビューと Godot の画面を目視確認。接合部の埋め込みや樹冠同士の重なりには Sculta の部分交差警告が出る。全ての地形・視点での視覚検査は未実施。
- 新設の `mdl1` は 15 点の読み込み、寸法と上下、頂点色、三角形と法線の向き、配置、取水口のクリック、通常・軽量の両方で再構築した家と木の変換行列の一致を確認。初回のテスト中に配列の最大値取得を修正した。
- 基準コミットの一時作業ツリーで作ったセーブを読み、3D 画面を開いて 1 日進めた。比較元で続けて 1 日進めた第 4 日の保存ファイルと `cmp` で一致。台帳ハッシュの置換なし。Rust は同一ソースからビルドした拡張を共有。一時作業ツリーは削除済み。
- 初回の `perf4` で画面間の材質共有を検出。形状と材質を分離した。施設の夕方と地域の単色上書きはヘッドレスで設定・復帰を確認。Rust のスイート全体、Web 書き出し、実機 GPU は未検証。

最終結果は `tools/test-godot.sh --only region,mdl1,ph1d,perf4`（region 93 項目、mdl1 合格、ph1d 91 項目、perf4 166 項目）、`--only facility-view`（80 項目）、`python3 tools/check-ui-text.py`（未登録 0 件）がすべて合格。Godot はビルドとインポートを先に済ませて実行した。

## 描画負荷

Xvfb 1280 × 720、OpenGL 互換、Mesa llvmpipe、通常表示。上のセーブを使い、各視点で 6 フレーム待ち、続く 11 フレームの描画終了間隔の中央値を記録。呼び出し数とプリミティブ数は地域の SubViewport の可視描画分。基準と初回が計 18 秒、調整中の再計測が 9 秒、最終計測が 10 秒。ソフトウェア描画での短い実測で、起動やカメラ移動中の時間は含まない。

|画面|カメラ距離 m|基準 → 最終 ms|描画呼び出し|プリミティブ|
|---|---:|---:|---:|---:|
|全景|47,200|30.72 → 37.19|88 → 84|33,440 → 34,556|
|町|304|31.74 → 67.34|45 → 83|26,966 → 46,418|
|工場|186|29.44 → 29.88|41 → 37|20,748 → 24,172|
|森|182|27.45 → 55.73|29 → 98|21,450 → 98,658|

初回実装で町 98.28 ms、森 86.91 ms。遠い家の細部や木と影を減らした後も、町と森は基準のおよそ 2 倍の時間がかかる。ブラウザでの実測を次の判断材料にしたい。

## 未配置と後続分

`region.gd` は 2D の資源調査を表示している時だけ `mines_in` と `works_in` を取得し、3D では `mines` と `works` が空になる。採掘所と伐採所はモデルのみ。3D にも地域ごとの施設 ID・種類・位置（x_m、z_m）と変更通知が必要。鉱床や森林から稼働場所を推測しない。

地域工場の 4 製法はすべて対応済み。未対応の製法は別製法の外観を割り当てない。以下は順番 2 に残した `WorksKind` 61 種（伐採所以外）。

- CharcoalKiln、CokeOvens、BlastFurnace、Glassworks、LimeKiln、PorcelainKiln、SoapWorks、SuperphosphateWorks、AmmoniumSulfateWorks、PowerHouse、ChlorAlkaliWorks
- AmmoniaWorks、NitricWorks、ShaleRetortWorks、Refinery、TarDistillery、AlizarinWorks、RubberWorks、PowderMagazine、WoodDistillery、FormalinWorks、TarPhenolWorks
- SyntheticPhenolWorks、PhenolicResinWorks、CaseinPlasticWorks、StarchSugarWorks、AlcoholDistillery、VinegarWorks、PharmaWorks、SolventWorks、SugarRefinery
- AccumulatorWorks、PhotoWorks、SiliconFurnaceWorks、ChlorosilaneWorks、WetCopperWorks、LeadReverberatoryWorks、UraniumWorks、MonaziteWorks、RadiumRoom、LeadBlastFurnaceWorks
- PulpMill、CarbonDisulfideWorks、ViscoseWorks、CuprammoniumWorks、FireRefinery、ElectrolyticRefinery、CopperSmelterWorks、SilverRefinery、AluminiumWorks、AluminaWorks
- AnodeWorks、FluorideWorks、GlueWorks、PreservingWorks、ZincSmelterWorks、TinSmelterWorks、BronzeFoundry、TinplateWorks、MercuryWorks、SilverPatioWorks

## 地形への提案（未実装）

1. 地面は近景で規則的な縞が見える。大きな色むらと細かな凹凸を違う方向・波長で重ね、画素より小さいノイズを距離で抑える。
2. 川は線分の継ぎ目と直角の角が目立つ。公開流路を保って両岸を連続した帯にし、描画中の地面の三角形に沿わせる。幅は今と同じ地図上の表現とする。
3. 塩原は水際からの高さに応じた帯を残し、低い所に湿った鈍い反射、高い所に乾いた斑点を重ねる。分析前の組成や埋蔵量を色で明かさない。

## 追記（2026-12-28）：採掘所と伐採所を 3D に出す

`region.gd` の `_with_buildings` が、採掘所と工場の種類・位置を `standing` として 3D にだけ渡す（2D の `mines`・`works` は今までどおり資源の調査のときだけ）。模型のある種類は `model_library.gd` の `STANDING` に書く。無い種類は何も出さない。`mdl1` に、建てた伐採所が 3D 画面の正しい位置に 1 つ立つ確認を足した。実画面は伐採所を実際に建てて確かめ、採掘所は仮の位置に置いて見た目だけを確かめた。

## MDL1b 地域に建つ工場 61 種

2026-12-28。開始時の main は `f1033aad`。作業中に入った地形変更 `33b5eecc` もこのブランチに取り込み、`region_world.gd` の差分を工場の配置の 2 箇所に限った。上の「未配置と後続分」の 61 種はすべて登録済み。

[Godot で並べた全 76 点（01〜61 が今回の追加）](../design/models/works-all.png) ／ [実際の地域画面で同じ位置に建てた 3 施設](../design/models/works-game.png)

### 造形と配置

- `WorksKind` の各工程を `crates/chemifacta-economy/src/regional/works.rs`、同名の下位モジュール、下表の工程記録で照合した。外観は自作。既存の `common.inc` の色と屋根・塔・煙突などを共有し、窯の輪郭、槽や管の並び、棟の構成を変えた。識別用の模式図で、寸法・色・装置数・敷地位置は実測値や運転状態を表さない。
- 地域画面に渡るのは種類と座標。工場ごとの方式や増設は描き分けない。たとえば動力所は機械室と発電機の端子、硝酸工場は作業棟と受け槽を表す。任意の熱風炉やコークス炉の洗浄塔は省いた。
- `model_library.gd` の `STANDING` は採掘所、伐採所を含む 63 件。模型の水平な外接矩形で敷地を確認し、先にある研究所・地域工場等の予約範囲と既に置いた敷地を避ける。地図端では敷地が収まるよう調整する。衝突時は 72 × 52 m 間隔で元の位置から外へ順に空きを探す。木と家にも移動後の位置を予約する。表示だけの調整で、保存地点・物流・動力・2D 地図は従来どおり。
- 元データは `art/models/<名前>.sculta`、書き出しは `game/assets/models/<名前>.glb` と Godot の `.import`。名前は Rust の種類の鍵と同じ。下表の末列は `docs/process/` の記録。外部素材の追加なし。

|WorksKind（対象）|名前|地図で見分ける形|工程記録|
|---|---|---|---|
|CharcoalKiln（炭焼き窯）|charcoal_kiln|土を被せた双子の窯と薪積み|MET1d-1|
|CokeOvens（コークス炉）|coke_ovens|連続する炉扉と上部の集気管|MET1d-1|
|BlastFurnace（高炉）|blast_furnace|帯鉄を巻いた高い炉身と炉頂のガス管|MET1d-2|
|Glassworks（ガラス工房）|glassworks|円錐形の窯屋と緑青の作業棟|CER1d|
|LimeKiln（石灰窯）|lime_kiln|敷石と同色の竪窯、白い石灰の山|CER1d|
|PorcelainKiln（磁器窯）|porcelain_kiln|瓶型の窯と素地の工房|GEO1d5|
|SoapWorks（石けん工場）|soap_works|一つの大釜と淡い色の型枠|FAT1d|
|SuperphosphateWorks（過リン酸石灰工場）|superphosphate_works|混合槽と長い熟成棟|ACID2d-1|
|AmmoniumSulfateWorks（硫安工場）|ammonium_sulfate_works|蒸留塔から丸い飽和槽へ下る管|ACID2d-2|
|PowerHouse（動力所）|power_house|高い機械室と発電機側の並んだ端子|ELEC2d|
|ChlorAlkaliWorks（食塩電解工場）|chlor_alkali_works|隔膜槽の列と二本の集気管|ELEC2d|
|AmmoniaWorks（アンモニア合成工場）|ammonia_works|合成筒と分離器を巡る太い循環管|HP1d|
|NitricWorks（硝酸工場）|nitric_works|一対の急勾配屋根と酸の受け槽|HP1e-2|
|ShaleRetortWorks（頁岩の乾留工場）|shale_retort_works|角形の炉列から下る油の回収管|PET1d|
|Refinery（製油所）|refinery|横長の蒸留釜と留分の貯槽|PET1d|
|TarDistillery（タール蒸留所）|tar_distillery|二つの黒い丸釜と受け槽|ORG1f|
|AlizarinWorks（アリザリン工場）|alizarin_works|赤い棟の反応釜とろ過の作業場|ORG1f|
|RubberWorks（ゴム工場）|rubber_works|一対の練りロールと黒いシート|POLY1e|
|PowderMagazine（火薬庫）|powder_magazine|低い石造庫を囲む三方の土塁|ACID2e|
|WoodDistillery（木材乾留所）|wood_distillery|丸太積みと横置きの乾留筒|POLY1c|
|FormalinWorks（ホルマリン工場）|formalin_works|銅網反応器の棟から洗浄塔へ渡る管|POLY1c|
|TarPhenolWorks（タール酸の抽出工場）|tar_phenol_works|油を洗う広い槽と対の分液槽|POLY1c|
|SyntheticPhenolWorks（合成フェノール工場）|synthetic_phenol_works|スルホン化の棟とアルカリ融解釜|POLY1c|
|PhenolicResinWorks（フェノール樹脂工場）|phenolic_resin_works|樹脂釜と加圧硬化の架台|POLY1c|
|CaseinPlasticWorks（カゼイン樹脂工場）|casein_plastic_works|乳の凝固槽と長い硬化浴|POLY1c|
|StarchSugarWorks（前処理所）|starch_sugar_works|段違いの原料蔵と搬入庇|FERM1|
|AlcoholDistillery（蒸留所）|alcohol_distillery|首の長い単式蒸留釜と発酵桶|FERM1|
|VinegarWorks（酢の工場）|vinegar_works|八角の発酵棟と酢の貯蔵樽|FERM1|
|PharmaWorks（製薬所）|pharma_works|中庭に面した白い三棟と小さな採光屋根|FERM2|
|SolventWorks（溶剤所）|solvent_works|一対の密閉釜と凝縮器|FERM2|
|SugarRefinery（精糖所）|sugar_refinery|骨炭ろ過の筒と大きな結晶缶|FERM2|
|AccumulatorWorks（蓄電池工場）|accumulator_works|形成中の角形槽と極板の列|ADV1e|
|PhotoWorks（感光材料工場）|photo_works|遮光した暗色の塗布棟と折れ曲がる入口|ADV1e|
|SiliconFurnaceWorks（電気炉工場）|silicon_furnace_works|丸いケイ素炉の上に突き出す電極|ADV1e|
|ChlorosilaneWorks（クロロシラン精留所）|chlorosilane_works|白帯の高い精留塔と横長の受器|ADV1e|
|PulpMill（パルプ工場）|pulp_mill|膨らんだ蒸解缶と木材置き場|POLY1d|
|CarbonDisulfideWorks（二硫化炭素工場）|carbon_disulfide_works|石造の炉棟と側面の凝縮管|POLY1d|
|ViscoseWorks（ビスコース工場）|viscose_works|黄土色の熟成槽と横長の凝固浴|POLY1d|
|CuprammoniumWorks（銅アンモニア工場）|cuprammonium_works|緑青の溶解槽と糸巻きの列|POLY1d|
|WetCopperWorks（湿式銅工場）|wet_copper_works|丸い浸出槽と鉄を浸す置換槽|MET2|
|FireRefinery（火の精錬所）|fire_refinery|銅の反射炉と陽極の鋳型|ELEC3|
|ElectrolyticRefinery（電解精錬所）|electrolytic_refinery|二列の長い電解槽を横切る銅板|ELEC3|
|LeadReverberatoryWorks（鉛の反射炉）|lead_reverberatory_works|低い灰色の炉と長い煙道|MET3a-2|
|ZincSmelterWorks（亜鉛の製錬所）|zinc_smelter_works|ベルギー炉に並ぶ横向きのレトルト|MET4|
|TinSmelterWorks（スズの製錬所）|tin_smelter_works|鉱石の水選場と二つの反射炉|MET5|
|BronzeFoundry（青銅の鋳造所）|bronze_foundry|開放屋根の鋳場と三つのるつぼ炉|MET5|
|TinplateWorks（ブリキ工場）|tinplate_works|薄板の束と酸洗い・スズ浴|MET5|
|MercuryWorks（水銀の製錬所）|mercury_works|焙焼炉から煙突に続く凝縮器の列|MET5|
|SilverPatioWorks（銀のアマルガム工場）|silver_patio_works|中庭に広げた円い鉱泥の山|MET6|
|UraniumWorks（ウラン処理所）|uranium_works|黄土色の棟と浸出・沈殿槽|NUC1d|
|MonaziteWorks（モナズ石処理所）|monazite_works|段違いの分離棟と二手に分かれる製品庫|NUC1d|
|RadiumRoom（ラジウム室）|radium_room|小さな石造の研究棟と奥の排気筒|NUC1d|
|LeadBlastFurnaceWorks（鉛の溶鉱炉）|lead_blast_furnace_works|角形の炉身と四隅の支柱|MET3a-2|
|CopperSmelterWorks（銅の製錬所（乾式））|copper_smelter_works|焙焼と反射炉の奥に立つ煙突、手前の転炉|MET2b-3|
|SilverRefinery（銀の精錬所）|silver_refinery|精錬棟と段をなす分離釜|MET3b-2|
|AluminiumWorks（アルミニウムの電解所）|aluminium_works|太い陽極を吊るす電解槽の列|ELEC4-3|
|AluminaWorks（アルミナ工場）|alumina_works|蒸解缶と析出槽、赤泥の区画|ELEC4-4|
|AnodeWorks（炭素の陽極工場）|anode_works|低い焼成炉と黒い陽極ブロック|ELEC4-5|
|FluorideWorks（ふっ化物工場）|fluoride_works|発生炉と奥の反応棟をつなぐ屈曲管|ELEC4-5|
|GlueWorks（膠とゼラチンの工場）|glue_works|煮出し釜と通風式の乾燥棚|FERM3|
|PreservingWorks（保存食の工場）|preserving_works|三つの貯蔵棟と漬け桶|FERM3|

### 重さと試験結果

- 新規 61 GLB は計 2,522,508 バイト（2.41 MiB、各 14,480〜75,108 バイト）。従来分込みで 3,093,576 バイト。新規分を各 1 個ずつ数えると Godot の結合後で計 59,320 三角形、最大は木材乾留所の 2,712。各種 1 サーフェスで、使われた種類のメッシュを共有する。
- 9・9・9・8・8・9・9 種の順で Sculta の斜め上からの描画を見て登録。Godot でも全種類を一覧に描いた。組み立て式のため、炉体と帯鉄などの接合部は互いに埋め込んだ。`tools/build-models.sh` の連続 2 回の再生成で既存分を含む 76 GLB の SHA-256 がすべて一致。`WorksKind` の鍵と登録名・ファイルの突合も合格。
- ビルド・インポート後に `tools/test-godot.sh --only region,mdl1,ter1,ph1d,perf4,facility-view` が合格（順に 93 項目、MDL1 PASS、TER1 PASS、91・166・80 項目）。`mdl1` は全 76 点の読み込み・寸法・頂点色・法線を検査。同じ座標や区画の境界を挟んで 2 m しか離れていない例を含めて、採掘所と全工場を同時に配置し、敷地の非交差と通常・軽量間の位置の一致を確認。実際の建設でも伐採所と炭焼き窯が隣り合って立つ。初回のテストコードの型推論エラーは修正済み。`python3 tools/check-ui-text.py` は未登録 0 件。
- 開始時の main の一時作業ツリーを `/dev/shm` に作り、同一ソースの Rust 拡張を共有。地域シード 8141、地域 1 の (20000, 29000) m に伐採所・炭焼き窯・コークス炉を建設し、第 1 日に保存。新旧双方で地域画面を開いて第 2 日まで進めたセーブは `cmp` 一致（3,231,114 バイト、ハッシュ置換なし）。地形の取り込み後も一致。一時作業ツリーは削除済み。

同じ第 1 日のセーブで、Xvfb 1280 × 720、OpenGL 互換、Mesa llvmpipe、通常表示。視点ごとに 6 フレーム待ち、次の 11 フレームの描画終了間隔の中央値と地域 SubViewport の可視描画量を記録した。表の順は開始時の main → 模型追加後 → 地形更新も取り込んだ版。地形の影響を分けて読むため中間値を残した。ソフトウェア描画での短い測定で、時間差には実行時の負荷も影響する。

|カメラ距離 m|フレーム間隔 ms|描画呼び出し|プリミティブ|
|---:|---:|---:|---:|
|47,200|34.18 → 35.34 → 33.47|82 → 84 → 84|34,248 → 37,992 → 27,880|
|300|41.48 → 42.15 → 38.55|59 → 67 → 43|51,434 → 52,472 → 42,346|
|186|40.08 → 37.88 → 34.32|48 → 54 → 29|33,984 → 35,022 → 25,286|

スクリーンショットは地形更新後、距離 212 m。地形ごとの全視点・全 61 種の建設操作・実機 GPU・Web 書き出し・Rust 全体の試験は未実施。過密な場所では模型が保存地点から離れる場合がある。

## MDL1c 大事業 12 種・MDL1d 施設の装置 8 種（2026-12-28）

6.3 Astra の作業。使用量の上限で最後の計測と記録の前に止まり、コーディネーターが取り込みと試験を引き継いだ。

- 大事業：`art/models/p1_*`〜`p4_*`。GLB の `foot*` が着工、`body*` が途中で加わり、完成で全部を使う。足場は `work_scaffold` を共有する。[種類と段階の画像](../design/models/great_works/)
- 装置：`art/models/unit_*`。基礎と配管の受けも共通の模型。つなぎ口の位置と向きは以前と同じ。遠心分離機から次の蒸発缶への管は、にがりの戻り管と重ならないよう高い所を通す（表示だけ）。情報表示では模型を灰色にし、温度と熱は敷地の帯と管の色で示す。[施設の画像](../design/models/facility/)
- 取り込みのときに、工場が大事業の建設地（半径 160 m）を避けるようにした。
- 試験：mdl1・ter1・region 93・ph1d 91・facility-view 89・perf4 166 が合格。基準 `33b5eecc` のセーブを読んで地域と施設を開き、1 日進めた結果は一致（Worker の報告）。描画の重さ・ブラウザ・実機 GPU は未計測。
