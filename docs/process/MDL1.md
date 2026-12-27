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
