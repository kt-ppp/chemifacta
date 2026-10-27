# Phase 0 / M3c — 濃厚塩水・非等温平衡と実験台

実装・出典確認・検証日: **2026-10-27**。M3a の `brine` を LAB の操作・計測・完全記録へ接続した。既存の M3b モードは維持する。Godot の画面や研究課題そのものは本タスクの変更対象外。

## API と後方互換

| 追加 API | 用途 |
| --- | --- |
| `Lab::new_brine(Bench, seed)` | 実験全体を M3a の質量モル濃度基準の平衡へ接続。熱データ不足時の明示したゲーム近似にも opt-in する |
| `Operation::ConfigureEquilibrium { vessel, settings }` | 容器ごとの活量モデル、固相候補、CO₂境界を設定。操作として記録・再実行される |
| `EquilibriumSettings` | `activity_model`、`enabled_solids`、`atmosphere`。既定は Auto、halite/sylvite/gypsum/anhydrite、気体交換なし |
| `LabActivityModel::{Auto, Ideal, Davies, Pitzer}` | M3a のモデル選択。旧 core の `aqueous::ActivityModel` は変更しない |
| `AtmosphereBoundary::{NoExchange, OpenCo2 { partial_pressure_pa, source }}` | CO₂分圧を Pa で指定。惑星大気の設定から渡せる。正の有限値・101325 Pa 以下・出典文字列が必要 |
| `Warning::EquilibriumEvaluation(EquilibriumEvaluation)` | 選択設定、使用モデル、評価温度、適用範囲、入力/出力 I、水活量、成功/未評価、core の警告、CO₂交換、熱の評価可否を保持 |
| `Lab::atmosphere_co2_exchange_mol()` | 累積した正味の CO₂流入 mol。大気側はこの符号を反転する |
| `samples::standard_seawater_unknown(VesselSpec, solvent_water_kg)` | 出典付きの主要イオン海水相当試料。`UnknownSample` が内部 Vessel とメタデータを保持する |
| `UnknownSample::{vessel, into_vessel, metadata, charge_adjustment, player_view}` | 内部状態とラベルのみの表示データを分ける。出典の題名も試料を同定し得るため内部に保持 |

`Lab::new`、`state`、`execute`、`record`、`replay`、既存の構造体のフィールドと署名は維持した。`Lab::new` は従来の25 ℃・M2 Ideal と厳密な熱データ必須の動作を保つ。M3c の全記録にも既存の `ExperimentRecord` を使い、manifest から replay がモードを復元する。初期化は勝手に平衡を実行しない。設定操作も組成を変えず pH を無効化し、次の Mix / SetBath / Advance 等で新設定を使う。M3b の実験に ConfigureEquilibrium を指定した場合は明示エラー。

**列挙型の追加には下流の網羅 match の更新が必要。** 追加は `Operation::ConfigureEquilibrium`、`Warning::{EquilibriumEvaluation, UncalibratedBrineCaloricProxy, ReactionHeatUnevaluated}`、`PlayerNotice::ReactionHeatUnevaluated`。この Notice は画面で **「溶解・結晶化・反応熱は未評価」** と表示すること。構造体リテラルへ新フィールドを要求する変更はない。M3b で扱える酢酸・AgCl 等が M3a の対象になるわけではないため、既存の滴定・銀分析画面は引き続き `Lab::new` を使える。

## 活量モデルと適用範囲

入力の溶存イオンから `I = 0.5 Σ n_i z_i² / kg_water` を計算する。Auto は次の順序で選ぶ。

1. 固相がある、25 ℃以外、または I > 0.5 mol/kg なら Pitzer。
2. それ以外で I ≤ 1e−4 mol/kg なら Ideal。
3. それ以外なら Davies。

Ideal の 1e−4 は **LAB が置いた保守的な選択境界**で、文献による普遍的な精度保証ではない。Davies は25 ℃・I≤0.5。Pitzer は M3a の0〜100 ℃・I≤12・総溶存 molality≤24 という数値ガードを継承し、共通の実測保証範囲とは扱わない。平衡で解離・固相・大気から I が変わった場合は、Auto の範囲を超えた解を採用せず Ideal→Davies→Pitzer と最大2回昇格して再計算する。明示選択が範囲外なら警告付き未評価にする。失敗時に別モデルへ黙って切り替えない。

温度範囲は選択モデルと **指定した全固相候補のデータ範囲の共通部分**。Nahcolite / Natron を候補に含めると25 ℃限定になる。入力にその成分がなくても候補の範囲は尊重する。追加7固相は `enabled_solids` で選択でき、初期固相も候補として有効にする。固相名は開発用設定であり、生成物をプレイヤーに自動同定する表示には使わない。

範囲外・未対応種・収束失敗では組成を更新せず、`evaluated=false` と理由を記録し `equilibrium_ph=None` にする。過去の pH を現在値として使わない。core の `warnings` と定数別 `data_warnings` は記録へ写す。未収録 Pitzer 相互作用のゼロ化、原資料の温度範囲欠損、気体の理想性等の警告を消さない。

## 蒸発、冷却、ろ過、気液

既存の蒸発操作と加熱器の蒸発用出力が水だけを減らし、残る有限在庫について M3a を解き直す。飽和に達すると halite 等が固相在庫へ移る。温度を下げる操作では、その温度の定数により sylvite（KCl）等が析出する。水和物が取り込む水も core の元素収支を通して溶媒から移る。

Filter は既存の100%固相捕集・付着液なしの操作で、固相をろ紙へ、液相をろ液容器へ移す。設定は容器に属し、物質の移動では複製しない。Dry は **自由な溶媒水だけ**を除き、結晶水の脱離や別相への転移を推測しない。溶媒を完全に失った残分の水溶液平衡は未評価とし、残存イオンをレシピで塩に変えない。秤は全残分の質量を測るため、混合結晶を無条件に純食塩と表示しない。

CO₂開放系は M3a の Henry 則と炭酸平衡へ接続する。指定分圧は全無機炭素濃度や pH の指定ではない。流入を正とした `co2_exchange_mol` を各評価へ残し、実験台の元素量変化からこれを差し引いて大気との全収支を検証する。`StepResult.before/after` と `totals()` は実際の実験台内の量であり、開放系では等しくなるとは限らない。`atmosphere_co2_exchange_mol()` が大気側の反対符号の収支を与える。電荷は中性 CO₂の出入りで変えない。

大気の候補は [NOAA GML](https://gml.noaa.gov/ccgg/trends/weekly.html) の産業革命前代表 **280 ppm（乾燥空気）**。乾燥空気圧101325 Paというシナリオ仮定から **28.371 Pa** を得る。`samples::PREINDUSTRIAL_CO2_*` と出典定数を公開し、自動適用しない。1 barなら28.0 Pa、湿度がある場合は乾燥空気圧へ補正する。異星の大気設定が地球と同じだとは決定していない。有限気相やNH₃の気液は core にはあるが本アダプタでは未接続。水蒸気圧・沸騰・自然蒸発・凝縮も未計算。

## 熱データの拡充と不足時の近似

当初の所有範囲は LAB と本書のみだったが、コーディネーターの明示承認により `data/thermo.toml` の **既存値無変更の追記**と `core/tests/thermochemistry.rs` の要求30種/総数検査の調整まで拡張した。core の `src` は変更していない。

M2 と同じ [NIST 訂正済 NBS CSV](https://data.nist.gov/od/ds/mds2-2124/NBS_Tables_with_ErratumValues.csv) を再取得し、SHA-256 `cb8a8b8b94a287e6e8c82eed8bad2cf9b611d574d1cfd95c8528d318dfef4b44` を照合した。元ファイル36670 bytesを全て先頭に保持し **15種・41値を追記**した。各値に1始まりCSVレコード番号・出典・分類・有効点・欠損理由を保持し、Hf のみ kJ→J に換算、Decimal で全41値を原CSVへ再照合した。

| 追加種 | CSVレコード |
| --- | --- |
| HSO₄⁻(aq)、NH₃(g)、KCl(s) | 599、860、12202 |
| Anhydrite、Gypsum、Thenardite、Mirabilite | 9318、9333、11097、11134 |
| Epsomite、Carnallite、Natron | 9019、13335、11458 |
| MgCl₂ 無水 / 1 / 2 / 4 / 6水和物 | 8880、8906、8907、8908、8909 |

Ca²⁺/Mg²⁺の Cp は原CSVでも欠損。MgOH⁺のHf/S/Cp、MgCO₃(aq)対応行も不足したまま。Mirabilite/Epsomite の Cp と Carnallite の S/Cp も省略した。多形や原表の制約緩和注記を保持し、別相の数値で穴を埋めていない。[NIST利用条件](https://www.nist.gov/open/license) と Wagman et al. (1982, erratum 1989), DOI [10.18434/M32124](https://doi.org/10.18434/M32124) の謝辞を継承する。M1の原子量利用条件などの継承課題を解消したとは扱わない。

`new_brine` の熱処理は、存在する Cp / Hf を自動的に優先する。不足分だけに以下の **ゲーム上の簡略化**を用いる。

- Cp 欠損種は、その種の質量に水の比熱 `75.291 / 0.018015 J/(kg K)` を掛けた未較正の代理 Cp とする。実測したイオンや結晶の比熱とは呼ばない。既知 Cp は元値を使い、単一イオンの負値も切り捨てない。
- 実熱モデルの15〜35 ℃外では、既知 Cp の一定外挿も代理モデルとして警告する。200〜500 Kは計算・材質検査のための上限下限で、相安定性や熱精度の有効範囲ではない。水がその全範囲で液相として安定とは主張しない。平衡の0〜100 ℃制限とは独立している。既定 beaker の材質上限308.15 Kは変更せず、他温度のシナリオでは明示的に設定する。
- 熱台帳は298.15 Kをゼロ基準にした顕熱と蒸気の既知潜熱を保持する。反応前後の全種の Hf があり、前後の温度が15〜35 ℃内で、気体交換なしの場合は既知の生成H差を内部の化学エネルギーとして累積する。これはデータ追加後に自動的に実値経路へ進む構造である。
- Hf 欠損・温度範囲外・開放気体では `reaction_enthalpy_change_j=None` とし、未評価の項を `unevaluated_heat_terms` に文字列で列挙する。欠損反応熱を実測値0 Jとして登録しない。開放気体の流入出H・吸収熱も未評価。`Warning::ReactionHeatUnevaluated` を player_view にも残す。

この台帳の閉鎖は **採用した顕熱/潜熱/既知化学エネルギーの内部収支**を検証するもので、不足している現実の反応熱まで評価できた意味ではない。proxy の警告は測定操作等でも維持する。過剰・混合・希釈エンタルピー、濃厚塩水の実熱量精度、PHREEQC定数とNBSの厳密なGibbs整合性は未検証。

恒温槽では指定温度で平衡を解き、熱を bath に授受する。自由な容器では **元の在庫**から、求めた組成とモデル内のエネルギーから温度を再計算し、最大40回の固定点反復でその温度の平衡を解き直す。収束温度差は1e−10 K以下。気体の交換量も元在庫から評価し、反復中に物質を重複流入させない。計算範囲外・未収束等で現在温度との整合が得られなければ、平衡未評価としてpHを無効化し、警告を残す。任意の強い反応の断熱平衡を保証するAPIではない。

## 試料の出典と表示境界

標準海水の Reference Composition は Millero et al. (2008), DOI [10.1016/j.dsr.2007.10.001](https://doi.org/10.1016/j.dsr.2007.10.001) に基づき、共著者 Feistel (2008), [Table 15–16, pp.1665–1666](https://www.teos-10.org/pubs/Feistel_2008.pdf) の一次配布PDFで確認した。Na/K/Mg/Ca/Cl/SO₄/HCO₃/CO₃/CO₂の9種を用いる。塩分35.16504 g/kg-solutionと平均塩モル質量31.4038218 g/molから、**kg-water基準**へ換算する。

Sr/Br/B/F/初期OH等は対象外で、残すイオンを中性にするための Cl 調整を初期試料データに明示した。1 kg水で Cl は0.5657647132469583→0.5666329441402864 mol（+0.0008682308933281 mol）。実験中に勝手にイオンを補う処理ではない。標準海水の認証品、完全な海水組成、実測pH・密度・生物影響の再現とは呼ばない。

原論文は Elsevier all rights reserved で公開再配布ライセンスは確認できなかったため、最小限の数値事実と引用先のみをコードに保持し、論文・文章・画像は再配布しない。[TEOS-10 disclaimer](https://www.teos-10.org/disclaimer.htm) も記録した。NOAAは[利用方針](https://www.noaa.gov/office-education/outreach-communication/faq) に従い出典を表示し、第三者の権利・改変明示・推奨の示唆禁止を継承する。

`UnknownSample::player_view` の JSON は `{"label":"未知試料 A"}` だけ。`StepResult::player_view` も、在庫・化学式・I・solverメッセージ・出典・モデル診断を渡さず定性的な観察、測定値、一般化した Notice を返す。完全記録は引き続き backend 専用である。

## 利用例

```rust
use chemifacta_lab::*;

let sample = samples::standard_seawater_unknown(VesselSpec::beaker(0.002), 1.0)?;
let display_label = sample.player_view();
let mut vessel = sample.into_vessel();
vessel.bath_k = Some(298.15); // 等温の工程比較
let mut bench = Bench::default();
bench.vessels.insert("unknown-a".into(), vessel);
let mut lab = Lab::new_brine(bench, 12345)?;
// 必要なら容器ごとのモデル・固相・大気を設定する。
lab.execute(Operation::ConfigureEquilibrium {
    vessel: "unknown-a".into(),
    settings: EquilibriumSettings {
        activity_model: LabActivityModel::Auto,
        atmosphere: AtmosphereBoundary::OpenCo2 {
            partial_pressure_pa: samples::PREINDUSTRIAL_CO2_PARTIAL_PRESSURE_PA,
            source: samples::PREINDUSTRIAL_CO2_SOURCE.url.into(),
        },
        ..Default::default()
    },
})?;
let result = lab.execute(Operation::Mix { vessel: "unknown-a".into() })?;
let player_report = result.player_view();
let record = lab.record();
let resumed = Lab::replay(&record)?;
# Ok::<(), chemifacta_lab::LabError>(())
```

## 検証

最終確認コマンド:

```sh
cargo test -p chemifacta-lab
cargo clippy -p chemifacta-lab --all-targets -- -D warnings
cargo fmt -p chemifacta-lab --check
cargo test -p chemifacta-core
git diff --check
```

LAB は **35件成功**（既存20結合＋既存1 doctest＋試料5単体＋M3c 9結合）、core は **85件成功**。既存21件のテスト本体は無変更。追加の結合試験は以下を検証する。

| 試験 | 検証内容 |
| --- | --- |
| 海水相当試料 | 1kg水→0.25kgでGypsum、NaClなし。0.095kgでGypsumを分離し、ろ液を0.075kgへ濃縮するとHalite。ろ過・乾燥・秤量をNaの収支からの理論NaCl質量と照合。微量の追加Gypsumが残るため「純塩」認定はせず、0.1g分解能・±0.1g一様誤差の秤（最大偏差0.15g）内を要求 |
| 純NaCl | 8molと水1kgを平衡→水0.5kg。独立PHREEQCの25 ℃飽和6.129227565 mol/kgから析出質量を計算し、ろ過・乾燥・秤量が誤差内 |
| KCl冷却 | 4.99mol/kg水の30 ℃溶液から15 ℃へ冷却して0.4mol超を析出。110 ℃では組成保持・pH無効・平衡未評価 |
| モデル選択 | 微希薄Ideal、0.01m塩水Davies、濃厚/固相/非25 ℃Pitzer。明示Idealの濃度範囲外を拒否。設定もJSON記録・再実行 |
| 大気 | 出典付き28.371PaのCO₂を純水と平衡。炭素/酸素の大気交換を含め保存、pH<6、未評価の気体熱を表示 |
| 加熱蒸発 | 500W・蒸発配分100%・30秒でNaCl析出、排出蒸気・熱台帳を検証 |
| 適用外/原子性 | Natron候補の25 ℃限定、pH無効化、NaNを含む不正設定が在庫・履歴を変えない |
| 熱経路 | KClの実データを優先し、海水の欠損種だけproxyを使う。欠損/未評価をplayer_viewへ残す |
| 非等温再評価 | 自由なNaCl溶解の吸熱後、エネルギーに整合する温度で平衡を再計算、pHが有効 |

操作ごとに全容器・ろ紙・水蒸気・大気交換を含む元素/電荷を検査する。brine の元素許容差は core に合わせ `2e−9 mol + 2e−9 相対`、電荷は既存と同じ2e−7 C、熱台帳は2e−6 J＋2e−12相対。旧モードの厳しい元素許容差は維持。海水、加熱、気体、非等温、設定を含む記録を再実行し、海水とモデル設定では f64 float_roundtrip JSON の全バイト一致を検証した。同じデータ・ビルド・実行環境が対象であり、異CPU/libm/コンパイラ差を保証しない。初期試験の組成依存の飽和点・不純物量・型指定を修正し、最終コマンドを全て通した。

## 残る課題・アセット

必須の追加 core API はなし。既存公開APIだけで回避した。今後は欠損Cp/Hf、濃厚系の過剰H/Cp、気体を含む実エネルギー収支、より頑健な断熱連成、溶液密度と体積、湿ったろ過ケーキ、核生成・速度論、実塩湖の別組成プリセットを追加検証する余地がある。任意の初期状態の平衡収束や大規模な Advance の性能は保証していない。

Godot/UI/ブラウザ表示、性能測定、実験室の実測との新たな照合は未実行。画像・3D・フォント等の素材制作とデザイン変更はなし。**必要なアセット・有料物・購入・契約、新しい外部クレートはなし。** git commit はしていない。

変更ファイル:

- `crates/chemifacta-lab/src/lib.rs`
- `crates/chemifacta-lab/src/model.rs`
- `crates/chemifacta-lab/src/chemistry.rs`
- `crates/chemifacta-lab/src/brine_adapter.rs`（新規）
- `crates/chemifacta-lab/src/samples.rs`（新規）
- `crates/chemifacta-lab/tests/brine_laboratory.rs`（新規）
- `data/thermo.toml`（承認された追記のみ）
- `crates/chemifacta-core/tests/thermochemistry.rs`（承認された元30種の検査保持・総数調整のみ）
- `docs/lab/M3c.md`（本書）

他ワーカーが変更中の Godot、game、Cargo.toml 等は触れていない。
