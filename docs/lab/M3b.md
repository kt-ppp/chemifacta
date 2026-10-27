# Phase 0 / M3b — 実験装置・操作・測定

作成・検証日: 2026-10-27。`chemifacta-lab` は Godot に依存しない LAB 層で、既存の `chemifacta-core::aqueous::equilibrate` と M1 の在庫・元素収支、M2 の熱化学データを使用する。AGENTS.md、ROADMAP、M1/M2 の採用方針は変更していない。`core` と `data` は編集していない。同時開発されている M3a の濃厚塩水・気液平衡 API は今回接続しない。

## 公開境界と状態

| 型 / API | 用途 |
| --- | --- |
| `Bench` | 実験台全体。容器、試薬瓶、ろ紙、計測器、加熱器、環境温度、経過秒、排出水蒸気の在庫とエンタルピー |
| `Vessel` / `VesselSpec` | 在庫 `Vec<ChemicalAmount>`、相、K、恒温槽、混合状態、現在有効な真の pH、容量 m³、材質、耐熱 K、風袋 kg、器具の熱容量 J/K、環境への UA W/K |
| `VesselKind` | ビーカー、フラスコ、試験管、蒸発皿、ろ紙、メスシリンダー、試薬瓶。種類はシーン用の識別で、物理制約は個別 `VesselSpec` で設定 |
| `Instrument` | 秤、温度計、pH 計、体積計。分解能、ランダム誤差幅、系統誤差、校正状態 |
| `Heater` | 定格 W、接続先、設定 W、蒸発へ配分する出力割合 |
| `Lab::new(bench, seed)` | 組込みデータの読み込み、初期状態の検証と在庫の正規化。反応や乱数消費はしない |
| `Lab::execute(Operation)` | 原子的な操作と `StepResult`。エラー時は在庫・熱・時刻・乱数・履歴をすべて維持 |
| `Lab::state()` / `totals()` | バックエンド向けの真の状態と元素・電荷量。プレイヤーへ直接公開しない |
| `StepResult::player_view()` | M4/M5 に公開可能な `PlayerReport`。測定値、指示薬、物質名を含まない観察、情報を秘匿した注意のみ |
| `Lab::record()` / `replay()` | serde 対応の完全記録と再実行・検証。保存再開は記録の replay 後に操作を追加できる |

単位は mol、kg、K、m³、s、J、W、C。pH だけは無次元の専用 `Unit::Ph`。化学式は core の組成・電荷・相の同一性へ正規化し、並び順は `BTreeMap` で安定化する。異性体・結晶多形の ID ではない。溶媒は明示した H₂O(l) 在庫から計算し、体積と独立した「無限の水」は持たない。

**`ExperimentRecord`、`Bench`、`StepResult` の収支・内部警告はバックエンド資料。未知試料の UI へそのまま渡さない。** 内部の平衡エラーには化学式、収支には元素名が含まれ得る。`player_view()` はこれらと真の pH、全在庫、入力試薬の組成を除外する。指示薬の内部 `transition_fraction` も、逆算で真のpHを漏らすため除外し、`PlayerIndicatorReading` で定性的な色だけを返す。容器 ID もアプリ側で「未知試料 A」のような不透明 ID にする。速度論・気体・乾燥残分・ろ過・蒸発・指示薬のモデル制約は、物質名を含まない専用の PlayerNotice で伝える。

## 操作と保存則

| 操作 | モデル・条件 |
| --- | --- |
| `WeighAdd` | 有限の試薬瓶から指定 kg の割合を移す理想分注。`IdealDispensing` を記録。実際の秤の読みは別の `Measure` で取得する |
| `Transfer` | 選択した相の全化学種を同一割合で移す。Liquid は水と溶存種、Solid は固相、Suspension は双方。懸濁液は先に Mix が必要。液体移送では沈殿を取り残す理想操作 |
| `Mix` | 撹拌済みとし、適用範囲内なら平衡を評価。混合速度・沈降時間は未モデル化 |
| `SetBath` | 指定温度へ瞬時に調整し、その後保持する理想外部恒温槽。必要な熱量は `bath_j`。None で解除。校正された現実の温調装置の動特性ではない |
| `SetHeater` / `Advance` | 定格内の出力を設定し、最大 1 s の刻みと最終端数で時間発展。1 操作の Advance は 0〜86400 s |
| `Evaporate` / `Dry` | 指定 kg / 全量の水だけを外部加熱で水蒸気へ移す。温度保持に必要な蒸発熱を外部入熱として記録。操作自体は理想化した瞬時工程で、所要時間は別の Advance で表す |
| `Filter` | 固相をろ紙へ、全液相・溶存種をろ液容器へ。捕集率 100%、付着液 0、粒径・流量・ろ紙抵抗なし。清澄液のろ過も可能。`IdealFilterNoEntrainedLiquid` を記録 |
| `Measure` / `Calibrate` | 真の状態から計測値を生成 / 校正後の残留バイアスを明示設定。体積はメニスカスなしの水量近似。秤は内容物＋器具の風袋−明示 tare |
| `Indicate` / `Observe` | pH の色プローブ / モデル内の可視現象。指示薬を消費する化学操作ではないことを警告する |

追加試薬は実験開始時に試薬瓶として実験台内へ用意する。実行中に外部から無記録で物質を生成する API はない。移送・ろ過は元と先の在庫を更新し、流出蒸気も `Bench::escaped` に H₂O(g) として残す。失敗時は全操作を取り消すため、容量超過で物質が消えない。あふれは未採用で、容量超過を明示エラーにする。

容量は溶媒体積＋固相の排除体積。溶媒は M2 と同じ 1 kg/L、M(H₂O)=0.018015 kg/mol。溶質の部分モル体積と熱膨張は省略。固相は **2500 kg/m³ の仮の排除体積**で、特定物質の実測密度を称さない。`AdditiveVolumeAndSolidDensityApproximation` を毎操作へ記録する。精密なメスフラスコ再現ではない。

操作の前後で全容器・ろ紙・試薬瓶・排出蒸気を合計する。元素は `1e-10 mol + 2e-10 × 元素量`、電荷は 2e-7 C の許容差で保存を検査し、超過時は操作を拒否する。**実際の式変換と原子量・電荷計算は core に委譲**し、LAB 側に独自の反応レシピは追加しない。

## 熱と時間発展のモデル

**熱計算の範囲は 288.15〜308.15 K・1 bar。平衡計算の範囲は厳密に 298.15 K・1 bar。** 材質の耐熱温度はこれと独立した上限であり、材質が高温に耐えても熱モデルを範囲外へ拡張しない。

内容物のエンタルピーは M2 の `mixture_enthalpy` と `mixture_heat_capacity` を基準点で評価し、

`H(T) = Σ n_i Hf_i(298.15 K) + Σ n_i Cp_i (T−298.15 K)`

により定 Cp の局所補正を行う。器具には独立した `C_vessel (T−298.15)` を加える。負の規約的な単一イオン Cp を切り捨てず、全体の Cp>0 を要求する。必要な Hf・Cp が欠けた化学種はエラーであり、水の Cp やゼロで代用しない。出典は M2 の [NIST NBS Tables, DOI 10.18434/M32124](https://doi.org/10.18434/M32124) と、その行別メタデータ・利用条件を継承する。この ±10 K はゲーム側の局所近似の境界であり、実測精度の保証区間ではない。

容器間移送では移送物の顕熱と受け側の器具を含むエンタルピーから混合温度を決める。過剰混合熱・希釈熱・体積変化仕事は省略する。

各時間刻みでは蒸発処理の後に、残りの内容物と器具について

`C dT/dt = P_sensible + UA (T_ambient − T)`

を一定 Cp・一定入力のニュートン冷却 ODE として解析積分する。`UA=0` は断熱の直線解、`UA>0` は指数解。微小な刻みでは `exp_m1` を使う。放熱は残差から積分値を求め、恒温槽があるときは環境の熱流も恒温槽の補償熱も記録する。UA の参考となる熱収支形式は [MIT Unified Engineering, Heat Transfer: Convection](https://web.mit.edu/16.unified/www/FALL/thermodynamics/notes/node121.html)。**デフォルト UA=0.2 W/K、器具熱容量40 J/K、風袋50 g は未較正のシナリオ仮定**。現実のビーカーの実験データから同定した係数ではない。形状・表面積・気流を反映した調整は今後必要。

出力の一部を蒸発へ配分した場合、

`dn_water = min(n_water, P_evap dt / [H_gas(T)−H_liquid(T)])`

とする指定熱量モデル。蒸発潜熱は NBS の気相・液相 Hf と Cp の差から計算するため、25 ℃で約44 kJ/mol。液体から減った原子は水蒸気へ移し、発生時温度の蒸気エンタルピーを累積する。蒸発し切って余った出力は顕熱へ戻す。**沸騰判定、蒸気圧、湿度、気液平衡、自然蒸発、気体の移動や凝縮は計算しない。** 蒸発はゲーム上の明示した簡略化であり、温度だけから蒸発速度を予測したものではない。Dry/Evaporate の外部加熱は潜熱相当の入熱を供給し、意図しない温度低下を補う。

`HeatLedger` は before/after の全エンタルピーと、heater・ambient・bath・external_evaporation の熱交換、latent と reaction_release の参考内訳、residual を持つ。符号は実験台へ入る熱が正。latent と reaction_release はすでに相・生成エンタルピーへ含まれているため、外部熱へ二重に加えない。

`H_after − H_before = Q_heater + Q_ambient + Q_bath + Q_external_evaporation`

を `2e-6 J + 2e-12 × |H|` で検査する。排出蒸気のエンタルピーも H に含めるので、蒸発後の量だけを失って収支が見かけ上閉じる扱いではない。

## 平衡の適用範囲と化学的な限界

298.15 K の組成から M2 の理想活量モデルで平衡を求め、成功時のみ在庫を更新する。反応前後の標準エンタルピー差を反応熱として計上する。自由な容器ではその熱により温度が変わるが、**温度と平衡の自己無撞着な連成は行わない**。生成後の温度が25 ℃から外れた瞬間、pH を無効化し `EquilibriumOutsideRange` を返す。以降の非25 ℃の時間発展では組成を凍結し、25 ℃の定数を黙って適用しない。

恒温槽を25 ℃に設定すれば、反応熱を bath へ排出して pH と指示薬を評価できる。M5 の最初の滴定体験には、この明示された恒温条件を推奨する。加熱・冷却中に pH が得られないときは、その理由を表示する。過去の値を現在の値に見せない。

核生成・反応速度・混合制限・沈降・反応誘導期間は未対応で、`InstantEquilibriumNoKinetics` を結果に残す。core の対象外種、非中性入力、収束失敗等は組成を変更せず `EquilibriumUnavailable` とする。熱化学データ欠損や熱範囲超過は操作自体のエラー。平衡計算の警告は架空の成功表示へ変換しない。

NaCl(s) の溶解度・濃厚溶液・乾燥時の結晶化は M2 の固定ネットワーク外。塩水から水を除くことはできるが、無水の Na⁺/Cl⁻ 在庫を勝手に NaCl 結晶と同定せず `DryResidueSpeciationUnavailable` を残す。乾燥残分の元素・質量は保存し、測定可能。M3a へ接続するまで析出量や結晶形は確定しない。

炭酸等の気体発生・水以外の揮発性物質の気液移動は未対応で、全結果に `GasReactionsNotModeled` を残す。水蒸気は不可視なので「泡」や「白い気体」を観察として捏造せず `SolventLevelFell` を返す。現モデルで発泡イベントが出ないことは、現実の実験でも気体が出ない証明ではない。

## 測定、不確かさ、観察

計測は真の状態を変更しない。SplitMix64 の wrapping 整数計算で乱数を生成し、上位53 bitを [0,1) に写す。乱数を使うのは Measure だけ。生成法の参考: [Steele, Lea, Flood, Fast Splittable Pseudorandom Number Generators, OOPSLA 2014, 著者公開版](https://gee.cs.oswego.edu/dl/papers/oopsla14.pdf)（DOI 10.1145/2660193.2660195）。科学計算本体は乱数に依存しない。

`reading = round((truth + bias + U[−a,a)) / resolution) × resolution`

pH 計は未校正の場合 `uncalibrated_bias` を追加する。Calibrate は基準液の応答をフィットするモデルではなく、指定した校正後の残留バイアスへ設定する操作。系統誤差は物理的には固定のオフセット、ランダム誤差は独立の一様分布。標準不確かさは保守的な指標として `sqrt(a²/3 + resolution²/12 + bias²)`、比較用の最大偏差は `a + resolution/2 + |bias|`。bias² をここに含めることは、固定誤差が試行ごとに再抽選される意味ではない。これはゲームの測定モデルであり、認証機器の校正不確かさや厳密な GUM 評価を称さない。

測定結果には値、単位、分解能、不確かさ、誤差上限、測定器と容器の ID、校正状態、時刻を付ける。温度・pH・体積・秤の誤差は各測定器で設定する。測定レンジ・飽和、電極の応答時間、温度補償、器具汚れ、検出限界の校正は未対応。体積測定は溶媒体積の近似を測る。

指示薬の範囲・端の色はメーカーの一次資料 [Merck, COLORIZE YOUR LAB, pp.6–8](https://www.sigmaaldrich.com/deepweb/assets/sigmaaldrich/marketing/global/documents/106/158/11689en-colorize-your-lab-ms.pdf) を2026-10-27に確認した。

| 指示薬 | 採用した変色域 | 酸性側 / 塩基性側 |
| --- | --- | --- |
| フェノールフタレイン | 8.2–9.8 | 無色 / 赤紫 |
| メチルオレンジ水溶液 | 3.1–4.4 | 赤 / 黄橙 |
| BTB | 5.8–7.6 | 黄 / 青 |

製剤・資料により異なる範囲を混在させず、上記資料の値を採用する。域内の線形 `transition_fraction` と中間色（BTBの緑など）は定性的なゲーム近似であり、pKa、吸光度、実測 RGB の推定ではない。色モデルは pH0〜14。フェノールフタレインは高pHでの退色を未実装とし、保守的にpH11超を値なし警告にする。この11という境界自体はゲーム側の制限。

指示薬は微量・非摂動の情報プローブとして扱い、溶媒や酸塩基量を追加しない。`IndicatorIsNonPerturbingProbe` を必ず残す。微量指示薬の実物を物質収支へ導入するモデルは将来の課題。

沈殿の出現・消失は平衡計算前後の固相量差から作る。目視の便宜上1e-8 molを閾値にするが、これは粒径・光学濃度から求めた検出限界ではない。AgCl(s)のみ白色という根拠を使用する。一次確認資料: [FSANZ Application A1127 Supporting Document 1, §2.3](https://www.foodstandards.gov.au/sites/default/files/food-standards-code/applications/Documents/A1127%20PAs%20in%20wine%20SD1%20Risk%20and%20tech%20assess.pdf)。他の固相や混合固相は `Unspecified`。濁りは液中に固相が存在し撹拌済みのときの定性表示。溶液自体の色、結晶形、光によるAgClの変色は未対応。「白い沈殿」の観察から、UI が自動的に物質名を同定することはない。

## M4 / M5 からの利用例

```rust
use chemifacta_lab::*;

fn example() -> Result<(), LabError> {
    let mut bench = Bench::default();
    let mut sample = Vessel::empty(VesselSpec::beaker(0.00025)); // 250 mL
    sample.inventory = vec![
        ChemicalAmount { formula: "H2O".into(), phase: Phase::Liquid, mol: 0.1 / 0.018015 },
        ChemicalAmount { formula: "H+".into(), phase: Phase::Aqueous, mol: 0.001 },
        ChemicalAmount { formula: "Cl-".into(), phase: Phase::Aqueous, mol: 0.001 },
    ];
    bench.vessels.insert("unknown-a".into(), sample);
    bench.instruments.insert("meter-1".into(), Instrument {
        kind: InstrumentKind::PhMeter, resolution: 0.01,
        random_half_width: 0.01, systematic_bias: 0.005,
        calibration: Calibration::Calibrated, uncalibrated_bias: 0.3,
    });
    let mut lab = Lab::new(bench, 12345)?;
    lab.execute(Operation::SetBath {
        vessel: "unknown-a".into(), temperature_k: Some(298.15),
    })?;
    let result = lab.execute(Operation::Measure {
        vessel: "unknown-a".into(), instrument: "meter-1".into(), tare_kg: 0.0,
    })?;
    let _for_player = result.player_view();
    let record = lab.record();
    let mut resumed = Lab::replay(&record)?;
    resumed.execute(Operation::Advance { seconds: 1.0 })?;
    Ok(())
}
# example()?;
# Ok::<(), LabError>(())
```

M4への提案:

- 完全記録を内部に保存し、プレイヤーノートには PlayerReport とプレイヤー自身の仮説・同定だけを表示する。測定と真値、観察と推論を混同しない。
- 操作列・条件・器具仕様・校正状態・シードを実験バージョンとして保持し、同条件再実験・単一条件変更・pH/温度/質量の比較へ使う。
- `StepResult` の操作時刻・警告・測定不確かさを欠落させず保存する。無効操作は Result::Err としてアプリ側で表示し、成功記録には入れない。平衡評価の失敗・適用外は成功操作に付随する警告として記録される。

M5への提案:

- 前面に試料ラベルと外観・操作・測定値、必要なら「25 ℃平衡モデル外」を表示する。内部化学式や収支は開発用の表示に限る。
- 滴定を恒温槽付きで開始し、自由実験では解除できるようにする。熱の実験では反応熱と放熱曲線を表示する。参考温度で計算した古いpHを現在値として表示しない。
- 容器種類ごとの仕様プリセットはM5で作るか、検証した実物データに基づく別設定へ切り出す。現在の `VesselSpec::beaker()` は仮の共通プリセットのみ。
- 分注量の指定と秤の読みを別の操作として見せる。現実的な分注誤差・ろ紙への液付着は、保存則を保つモデルを追加してから導入する。

## 記録、再実行、再現性

`ExperimentRecord` は初期 Bench、seed、ModelManifest、全成功操作と結果、最終 Bench を保持する。Manifest は LAB モデル版、モデル一覧、coreの元素/平衡/熱化学データ・出典・有効範囲の FNV-1a64 フィンガープリント。これは改変検出の補助であり暗号学的認証ではない。replay はmanifest、各結果、最終状態の一致を検証する。モデルや結果の不一致は `Replay` エラー。

serde の形式は選べるが、f64 を完全に往復できるエンコーダを使う。JSONの試験では serde_json の `float_roundtrip` を使用。固定シード・操作順・同じ実行環境で、全結果の JSON バイト列（数値・測定値・最終状態を含む）一致を確認した。seed 変更は測定だけを変える。異なるCPU/libm/コンパイラや将来のcoreソルバーでのビット一致は保証しない。状態だけの読み込みから隠れたRNGを推測せず、記録を再実行して継続する。

## 依存と権利

| 依存 | 理由 | ライセンス |
| --- | --- | --- |
| chemifacta-core（ローカル） | 在庫、保存則、平衡、熱化学 | core/data の個別出典と条件を継承 |
| serde + derive（workspace） | 状態・操作・結果・完全記録のシリアライズ | MIT OR Apache-2.0 |
| thiserror（workspace） | パニックを使わない型付きエラー | MIT OR Apache-2.0 |
| serde_json 1.0.154（devのみ） | 完全記録のJSON往復・再実行・ビット再現テスト | MIT OR Apache-2.0 |

serde_json と追加解決された itoa（MIT OR Apache-2.0）/ zmij（MIT）のライセンスはローカル配布 Cargo.toml で照合した。実行時の新規外部依存は serde / thiserror のみ。rand、Godot、画像・フォント等は追加していない。出典資料の文章・図版・ブランド素材は取り込まず、必要最小限の数値と出典を記録する。原子量の商用利用条件など M1/M2 の継承課題は解消したと主張しない。

## 検証結果

以下を最終実行し、すべて成功した。

```sh
cargo test -p chemifacta-lab
cargo clippy -p chemifacta-lab --all-targets -- -D warnings
cargo fmt --check
```

統合テスト20件＋M4/M5向け利用例の実行doctest1件＝**21件成功・失敗0・無視0**。AgCl 定量分析、滴定当量点、反応熱と放熱、ニュートン冷却解析解、蒸発と全量乾燥・範囲外警告、全操作の元素/電荷/熱収支、記録JSONの往復・再実行、seed変更の測定限定影響、容量・器具・操作・温度・初期値のエラー、エラー後の乱数維持、ろ過・相選択、校正、指示薬、沈殿再溶解を含む。通常のClippyはテストを含め警告0、workspace全体のfmt確認も成功。

初回の通常Clippyは並行作業中のcore/brine.rsの警告2件で停止したため、担当者へ通知しLAB側は `--no-deps` でも検証した。coreをこちらから変更せず、依存先の修正後の通常コマンドも成功した。追加試験直後のfmt未整形はLABのみを整形して解消し、最終確認を通した。

Godot/UI/ブラウザ、性能ベンチマーク、実験室での実測との照合は対象外・未実行。画像や3D素材の制作はなし。デザイン仕様の変更なし。必要なアセット・有料物・購入・契約はなし。

## core へ追加してほしい API と今後の課題

今回を成立させるための必須追加APIはなし。既存公開APIだけで実装した。今後の候補:

1. M3a の水活量・NaCl析出・気液平衡を、LAB で選択できる保存則付きの平衡アダプタへ接続する。適用範囲・熱化学欠損・計算不確かさを一緒に扱う必要がある。
2. 温度依存の平衡定数とエンタルピーの整合性を確認した非等温平衡 API。現在の「25 ℃組成→反応熱」の非連成近似を置換する。
3. 溶媒量・溶液体積・密度・固相排除体積を分離する状態モデルと、欠損のある Cp の出典付き拡充。
4. serde による安定した化学種ID/在庫DTO。現在はLAB内で化学式・相・molのアダプタを維持する。異性体・多形を追加する前にID設計が必要。
5. 湿ったろ過ケーキ、洗浄、捕集率、分注誤差、装置動特性、指示薬自体の収支、発泡・核生成・速度論、物理的な濁度・検出限界は今後の独立したモデル課題。

## 変更ファイル

- `Cargo.toml`（workspaceへLAB追加）
- `Cargo.lock`（LABとJSONテスト依存の解決）
- `crates/chemifacta-lab/Cargo.toml`
- `crates/chemifacta-lab/src/lib.rs`
- `crates/chemifacta-lab/src/model.rs`
- `crates/chemifacta-lab/src/chemistry.rs`
- `crates/chemifacta-lab/src/instruments.rs`
- `crates/chemifacta-lab/tests/laboratory.rs`
- `docs/lab/M3b.md`
