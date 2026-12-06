# M2-G: フォント・外部依存の出典

確認日: 2026-10-27。有料物の購入・契約なし。フォント本体は変更・サブセット化せず、配置時にファイル名だけ短縮した。

## 同梱するフォント

公式 [Google Fonts リポジトリ](https://github.com/google/fonts) のコミット `e7db6ca603fd4862010383ff17ffd6cc4ffac1c0` から取得した。

| 素材・用途 | 配置 | 公式配布元 | ライセンス全文 |
| --- | --- | --- | --- |
| Noto Sans JP 可変フォント / 日本語・本文・見出し | `game/assets/fonts/NotoSansJP.ttf` | [NotoSansJP[wght].ttf](https://github.com/google/fonts/blob/e7db6ca603fd4862010383ff17ffd6cc4ffac1c0/ofl/notosansjp/NotoSansJP%5Bwght%5D.ttf) | [NotoSansJP-OFL.txt](licenses/NotoSansJP-OFL.txt) |
| JetBrains Mono 可変フォント / 数値・化学式・入力 | `game/assets/fonts/JetBrainsMono.ttf` | [JetBrainsMono[wght].ttf](https://github.com/google/fonts/blob/e7db6ca603fd4862010383ff17ffd6cc4ffac1c0/ofl/jetbrainsmono/JetBrainsMono%5Bwght%5D.ttf) | [JetBrainsMono-OFL.txt](licenses/JetBrainsMono-OFL.txt) |

どちらも SIL Open Font License 1.1。商用ゲームへの同梱・埋込み・再配布を許可し、フォント単体の販売は禁止する。再配布時は著作権表示と OFL 全文を添付し、フォントのライセンスを維持する。改変時は Reserved Font Name 等の条件にも従う。アプリ本体への OFL 適用は要求しない。

- Noto の配布元著作権表示: Copyright 2014–2021 Adobe、Reserved Font Name `Source`。Google Fonts に添付された表記をそのまま保持した。
- JetBrains Mono: Copyright 2020 The JetBrains Mono Project Authors。
- リリースの `.pck` / `.exe` を作る際にも、このファイルと `assets/licenses/*` を読める形で配布物に含めること。現時点では公開配布物・export preset を作成していない。

SHA-256:

```text
c2f3b4d463500a2ddcd3849cded1fceeb9fd6d1c32e6cbecd568453ba50fc68f  game/assets/fonts/NotoSansJP.ttf
48715a42ec242c21e9f02692891e147d022299a52e48d5e413e1a942193ffeda  game/assets/fonts/JetBrainsMono.ttf
1c05c68c34f9708415aada51f17e1b0092d2cea709bf4a94cd38114f9e73d7d9  assets/licenses/NotoSansJP-OFL.txt
b2fe5e8987594e9ffd1d2ca52a2f5d73eb8335243893c5d6254b5ad69269591d  assets/licenses/JetBrainsMono-OFL.txt
```

## ツール・ライブラリ

- [Godot Engine 4.7.2](https://github.com/godotengine/godot/releases/tag/4.7.2-stable): MIT。取得スクリプトでユーザー領域へ置き、エンジン本体はリポジトリに含めない。[エンジンの著作権・第三者ライセンス一覧](https://github.com/godotengine/godot/blob/4.7.2-stable/COPYRIGHT.txt) は製品配布時にも確認する。
- [`godot` / gdext 0.5.5](https://github.com/godot-rust/gdext/tree/v0.5.5): MPL-2.0。未改変の依存クレートとして利用。配布時は対象ソースとライセンスへの案内を含め、MPL 対象ファイルを変更した場合は当該ファイルのソース提供条件に従う。今回の独自コード全体を MPL に変更したものではない。
- 依存解決はルート `Cargo.lock` に記録。化学データ・既存中核依存の出典と条件は [M1](../docs/core/M1.md) を参照。CIAAW データの商用利用条件確認は引き続き未完了であり、フォントの OFL 許諾とは別である。

追加の画像・3Dモデル・効果音・有料素材は使用していない。M2-G の実行に必要な未取得アセットはない。

## M8: 3D施設

塩湖・湖岸の塩・地形/丘・道路・岩・8種設備・配管は `game/scripts/facility_world.gd` の手続き生成とGodotの基本形状だけで制作した。外部3Dモデル・画像・テクスチャ・効果音・CC0素材を取得しておらず、追加ライセンス・クレジット・有料物はない。UIと3Dラベルは上記の既存OFLフォントを再利用する。スクリーンショット `docs/godot/screenshots/m8-*.png` はこのシーンの実描画。

## M8.1: 塩湖岸の材質・照明

`game/assets/shaders/salt_ground.gdshader` と `salt_water.gdshader` は本プロジェクト用に記述した手続き生成シェーダー。地表の色むら・塩のひび割れ・微細法線、水深に応じた湖色・小さな波を、Godot の `FastNoiseLite` / 512×512 `NoiseTexture2D` と数式で生成する。外部画像・CC0テクスチャ・3Dモデル・画像生成サービスは使用せず、追加の第三者素材ライセンス・出典URL・購入はない。法線と塩帯は美術上の簡略化であり、地質・蒸発・水理の数値モデルではない。

タンクの継ぎ目・梯子、レンガ目地、木造建屋の桟・窓、コンクリート基礎、低木・岩も `facility_world.gd` の基本形状による独自制作。3Dラベルは既存の Noto Sans JP（上記 SIL OFL 1.1）を複製して実行時に MSDF 描画するもので、フォント本体ファイルは変更していない。スクリーンショット `docs/godot/screenshots/m81-*.png` は Godot による実描画である。

## M10-G: 地域の地形・地図

`region_world.gd`、`region_map.gd` と `region_ground.gdshader` / `region_water.gdshader` は独自の手続き描画。地形は `chemifacta-world` が生成した架空地域の250 m格子を読み、補間と表示専用ノイズで詳細化する。都市・塩湖施設の概略模型は Godot の基本形状と MultiMesh、地図の陰影・地質色・記号もコードで作成した。外部地形・モデル・テクスチャ・CC0素材・画像生成サービスの取得、有料物の購入はない。既存OFLフォントを継続使用し、追加ライセンスはない。`docs/godot/screenshots/m10g-*.png` は実際のGodot画面の撮影。

## NUC1a: 核種のデータ（NUBASE2020・AME2020）

`data/nuclear/nuclides.toml` の半減期・崩壊の様式・存在度・原子質量過剰は、次の評価データから選んだ 50 核種の値で、`tools/gen-nuclides.py` が取得したファイル `nubase_4.mas20.txt`（IAEA AMDC、2026-12-06 取得）から生成した。

- F. G. Kondev, M. Wang, W. J. Huang, S. Naimi, G. Audi, "The NUBASE2020 evaluation of nuclear physics properties", *Chinese Physics C* **45**, 030001 (2021), doi:10.1088/1674-1137/abddae。
- M. Wang, W. J. Huang, F. G. Kondev, G. Audi, S. Naimi, "The AME 2020 atomic mass evaluation (II)", *Chinese Physics C* **45**, 030003 (2021)。質量過剰は NUBASE2020 のファイルに含まれる値を使った。
- ライセンス：Creative Commons Attribution 3.0（https://creativecommons.org/licenses/by/3.0/）。作者・論文の題・雑誌・DOI の表示を保つ。変更点：核種の選択、半減期の単位を秒に換算（1 年＝365.25 日）、崩壊の枝のうち娘核が表にないもの・自発核分裂・クラスター放出・二重ベータ崩壊を `omitted_percent` に集計して除外、残った枝の分岐比を 1 に規格化。
- 配布物のクレジットの画面にもこの出典を書く（クレジットの画面は、リリース前の利用者の判断と一緒に作る）。
- 有料物の購入・契約はない。

## NUC1b.1: β・γ の放出のデータ（ENSDF）と光子の係数（Hubbell 1969）

- `data/nuclear/radiation.toml`：β⁻ の枝（端点・平均エネルギー・強度）と γ 線（エネルギー・強度）。評価済み核構造データ ENSDF（National Nuclear Data Center, Brookhaven National Laboratory）を、IAEA Nuclear Data Services の LiveChart API（https://nds.iaea.org/relnsd/v1/data、`fields=decay_rads`、2026-12-06 取得）から `tools/gen-radiation.py` で取得した。評価者と刊行日はファイルの `evaluations` に記録。評価データは出典を示せば自由に使える。変更点：核種の選択、β 枝 1 % 以上・γ 線 0.5 % 以上だけを残し、残りは平均エネルギーの合計で記録、ENSDF の β の強度の合計が崩壊の枝と合わない Pa-234 は除外。要求には汎用の User-Agent だけを使った。
- `data/nuclear/air-photon.toml`：J. H. Hubbell, "Photon Cross Sections, Attenuation Coefficients, and Energy Absorption Coefficients from 10 keV to 100 GeV", NSRDS-NBS 29, National Bureau of Standards (1969) の Table 1.-4（p. 10、窒素・酸素の質量減衰係数）と Table 1.-7（p. 20、空気の質量吸収係数）。米国政府の刊行物（公有）。頁の画像で値を確かめて写した。NIST の参照データベース（SRD）は使っていない（MET1a の決定 5）。
- 有料物の購入・契約はない。

