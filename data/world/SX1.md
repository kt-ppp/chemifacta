# SX1 — 任意地点の地表試料（world ドメイン）

2026-11-02。対象は `chemifacta-world` と本ディレクトリのみ。
画面文言は [survey-export.md](../../docs/design/survey-export.md) に従い、ここでは追加しない。
外部の化学・地質データ、素材、サービス、ライブラリは追加していない。

## 挙動と知識の境界

地域内の任意の整数 m 座標で `Region::sample_surface(position, Grams(1000), WaterLiters(10))`
を呼べる。調査の日数・費用・結果の公開日はアダプターの既存責務で、world は変更しない。
地域外、無効な採取量、委譲済みの水を world から採取しようとした場合は状態を変えず拒否する。
指定量の上限は小試料として固体 1000 g、水 10 L。使わない側の量は評価しない。

地点の分類順は **湖 → 川 → 有効な鉱床の範囲 → 背景の岩石・土**。
湖岸は既存の地形セル標高と現在の湖面投影を使い、河道は既存の折線の左右 8 m とする。
いずれもカメラ、画面、LOD に依存しない。重なる河道は ID、鉱床は距離・ID の固定順で選ぶ。

- 鉱床内：有限の鉱床在庫を実際に減らし、鉱物の識別と試料の品位のみを報告する。
  範囲は `Deposit.surface_radius_m` の円で、既定 125 m、境界を含む。
  採取の座標を保持し、鉱床中心への置換や、近くの別鉱床への転送はしない。
  深さ・埋蔵量・範囲の実測結果は返さない。最後の微量まで採取可能で、枯渇後は背景試料になる。
- 鉱床外：`SurveyTarget::Surface(Cell)` の報告。`SurfaceObservation::Ground(Geology)` と
  量子化した質量分率・絶対不確かさを返す。鉱床 ID、鉱床の存在、量、深さを報告しない。
  背景の炭酸塩や炭素が検出されても工業用鉱床の発見・原料供給先にはならない。
- 湖・川：`SurfaceObservation::Water` と塩分・4 種の中性塩成分の濃度推定を返す。
  不検出成分の値は 0、不確かさは正であり、存在しないことの証明にはならない。

生の組成は private フィールドの `FieldSample` に保持する。
`FieldSample::analyse` → `SurveyReport` → `PlayerKnowledge::apply` が表示への型境界。
`SurfaceObservation::{Ground(Geology), Ore(Mineral), Water}` は報告にのみ公開する観測分類。
分析後に地質・鉱物名を得るために UI が `RegionTruth` を読む必要はない。
報告は採取点・半径 0 m の情報で、周辺一帯を調査済みにはしない。
分析には地域を渡さないため、後の在庫変化や日付進行で保持試料の結果は変わらない。
保存内には生の組成を残すが、UI DTO に保存用 serde 値を渡さない。

## 明示的なゲーム上の簡略化

以下はすべて検証用の創作設定であり、現実の岩相の成分表や平衡計算の結果ではない。

| 背景の地質区分 | 固体試料の代理組成（質量比） |
| --- | --- |
| 蒸発岩 | NaCl 55%、Na2SO4 15%、SiO2 30% |
| 沖積層 | SiO2 70%、CaCO3 30% |
| 炭酸塩岩の丘 | CaCO3 55%、SiO2 45% |
| 夾炭堆積層 | C 10%、SiO2 90% |
| 砂岩 | SiO2 90%、CaCO3 10% |
| 火山岩 | SiO2 98%、S 2% |

既存の 8 成分だけで地表試料を表すための代理値。SiO2 は未分解の岩石成分の代理も兼ね、
岩石や土の完全な組成、水分、有機分、微量元素、風化、鉱物構造を再現しない。
同じ地質区分の背景組成は地域内で均一とする。鉱床の円は地表の指標試料が得られる範囲であり、
深い鉱床を露天採掘できることやボーリングを実施したことを意味しない。
範囲内の微量指標試料を鉱床の平均組成の代理とする簡略化で、表土・深さを実際に掘り進める過程はない。

水は M10 の溶媒水 1 L = 1000 g と中性塩式量単位の帳簿を継承する。
新しい `DissolvedSaltMgPerWaterLiter` / `DissolvedComponentMgPerWaterLiter(Substance)` は、
保持試料の塩類を全量溶存と**仮定したスクリーニング値**。
相分離・溶解度・析出・イオン種・活量・溶液密度は計算しておらず、実際に全量が溶けるとは主張しない。
単位の L は溶媒水換算で、溶液全体の実体積ではない。
旧 `BulkSaltMgPerWaterLiter` も供給計画との互換用に保持するが、これは全保持塩類比のまま。
飲用判定や安全判定ではない。

水の各成分は integer g の採取境界丸めに対して `ceil(1000 / 採取水量L)` mg/L、
塩分合計にはその 4 倍を、測定分解能の半幅に加える。
地質分類・鉱物識別は正しく分類できるとするゲーム上の仮定で、誤同定モデルはない。
固体の不確かさは保持試料の測定量子化のみであり、地域の不均質性や採取偏りを含む信頼区間ではない。

## 保存則・所有

鉱石と湖水は既存の有限在庫・採取台帳を使う。
背景岩石・土は、M10 では有限の表土在庫を所有していないためモデル外の供給源とする。
微量採取のたびに `BoundaryLedger.surface_solids_in` と `surface_solids_extracted` に
同じ成分量を記録し、採取した物質を呼び出し側へ移す。鉱床の在庫から差し引かない。

world 単独の河川も静的な貯水在庫ではなく既存の年平均の境界流入モデル。
`River.weathering_mg_per_liter` で微量の通過水を採取し、`river_samples_in` / `river_samples_extracted`
に同量を記録する。河口の日次流量を源頭全区間の在庫とみなしたり、湖の流入に二度加えたりしない。
日付 0 でも同じ年平均の近似を使う。河道途中の詳細な化学変化は world 単独では計算しない。

`conservation_audit()` は追加の入出力を含めて水・各塩・各固体成分を照合する。
追加台帳は累計であり現物在庫ではない。呼び出し側は保持試料を保存し、その所有量を別途監査する。
world は両境界の等量性も保存の読込時に検証する。

Environment に水を委譲した場合、湖・川とも `sample_surface` からの採取を拒否する。
アダプターは Environment の該当ノードから一度だけ実採取し、取得した `WaterParcel` を
`Region::surface_water_sample(position, parcel)` へ渡す。この wrapper は解析用試料を包むだけで
world の湖、河川台帳、Environment を変更しない。二重の河川在庫や湖在庫は作らない。

## API とアダプターの接続

| 用途 | API / 型 |
| --- | --- |
| バックエンド採取先の判定 | `Region::surface_target(Position) -> Result<SurveyTarget, WorldError>` |
| world 単独の微量採取 | `Region::sample_surface(Position, Grams, WaterLiters) -> Result<FieldSample, WorldError>` |
| 外部で実採取済みの水の保持 | `Region::surface_water_sample(&self, Position, WaterParcel) -> Result<FieldSample, WorldError>` |
| 鉱床のバックエンド範囲判定 | `Deposit::contains_surface(Position) -> bool` |
| 保持試料の構造検証 | `FieldSample::validate() -> Result<(), WorldError>` |
| 公開する観測分類 | `SurveyReport.surface: Option<SurfaceObservation>` |
| 追加の水域ターゲット | `SurveyTarget::River(u32)`（既存 River.id） |
| 新しい水の測定値 | `Property::DissolvedSaltMgPerWaterLiter` / `DissolvedComponentMgPerWaterLiter(Substance)` |

`surface_target` はバックエンドのルーティング専用。未調査の鉱床 ID や生の地質を UI へ直接出さない。
表示は報告の `surface` と `measurements` だけから構築する。
外部の exhaustive match は River と新 Property を扱い、`SurveyReport` の既存 literal には `surface: None` を足す。
水試料の分析は `MassFractionPpm(NaCl)` を新たに追加しないので、M14 の既存の成分同定分析を重複させない。

`FieldSample` の private serde wire は既存の `{target, position, day, ore, water}` に
`surface: Option<SurfaceObservation>` を追加する。未指定は None、None は出力しない。
背景の固体も既存の `ore` フィールドに物理成分を保持するが、ターゲット Surface で鉱石と区別する。
呼び出し側の厳格な wire mirror も同じ optional フィールドを追加する。
保持試料の物理監査は、鉱床由来を `ore_extracted`、背景由来を `surface_solids_extracted`、
world 単独河川由来を `river_samples_extracted` にそれぞれ照合する。
委譲した水の試料は Environment 側の所有監査に照合する。

保存形式は version 2 のまま。新しい optional metadata と台帳は serde default を持ち、
半径未指定の旧鉱床は従来の到達範囲 125 m として読める。
既定半径と空台帳は出力しないため、新しい地表採取を使わない従来の保存バイト列を維持する。
旧 `sample_ore` / `sample_brine` は surface=None と従来の報告内容を維持し、保存した旧保持試料の分析結果も変えない。
version 1 の拒否は M10.1 のまま。真の世界の再生成や在庫の移植は行わない。

`FieldSample` の serde 復元時に空の固体、乾いた水、物質/ターゲット矛盾、
未知フィールド、観測分類の矛盾を拒否する。
新しい地表報告は点試料・組成だけの分析であることを検証し、保存した地域では地点・参照 ID・日付も検証する。

## 検証

`tests/surface_sampling.rs` は任意の 64 地点、6 背景地質、125/126 m 境界、
最後の鉱石試料と枯渇、湖と川、委譲水の二重採取拒否、保持試料だけの分析、
旧 version 2 と新保存の往復・継続再現、不正試料・報告・台帳の拒否、失敗時の原子性を検証する。
旧 `tests/region.rs` と private field へのアクセスを拒否する compile_fail doctest も実行対象。
UI・Godot・Environment 実機・他 OS/Wasm はこのドメイン作業では未検証。

実行結果：

- `/home/ktppp/.cargo/bin/cargo test -p chemifacta-world`：成功。unit 1、既存結合 28、SX1 結合 10、compile_fail doctest 2、合計 41 件、失敗 0。
- `/home/ktppp/.cargo/bin/cargo fmt -p chemifacta-world -- --check`：成功。
- `/home/ktppp/.cargo/bin/cargo clippy -p chemifacta-world --all-targets -- -D warnings`：成功。
- `git diff --check -- crates/chemifacta-world data/world`：成功。

変更ファイル：`src/{generation,knowledge,lib,model,simulation}.rs`、新規 `src/sampling.rs`、
`tests/region.rs`、新規 `tests/surface_sampling.rs`（いずれも `crates/chemifacta-world/` 内）、
`data/world/README.md`、本ファイル。
Godot・economy・environment・industry の編集、画像生成、git commit は実施していない。
下流の enum match・報告 literal・wire mirror・Environment callback は親コーディネーターへ API とともに連絡済み。
