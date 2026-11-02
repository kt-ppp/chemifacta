# R2 — 実験・研究担当の接続仕様

2026-11-02。担当は `crates/chemifacta-lab` と `crates/chemifacta-research` のみ。
追加依存、画像素材、外部サービス、購入、git commit はない。

## API

`chemifacta_lab::ammonia_recovery` は core の `RecoveryConditions`、
`AbsorberConditions`、`ContactorDesign` を再公開する。

```rust
// 既存の有限NH4Cl試料、石灰、ボイラー水、酸トラップを使う。
// conditions.contactor は Some が必要。初期化だけでは測定しない。
// run_test_tower(&mut lab, &conditions) -> Result<StepResult, LabError>
```

`Operation::RunAmmoniaTestTower { vessel, lime_stock, steam_stock, absorber, conditions }`
を完全記録・replayする。段数または充填高さは条件に保存する。物質操作は core の
同じ stripping kernel を使い、研究ノートの状態を渡さない。

公開の測定器ID定数：

|定数|測定・導出する量|単位|
|---|---|---|
|`TOWER_INLET_CONCENTRATION`|入口の全アンモニア当量濃度|`MolPerKilogramWater`|
|`TOWER_OUTLET_CONCENTRATION`|残液の全アンモニア当量濃度|`MolPerKilogramWater`|
|`TOWER_EFFICIENCY`|測定濃度から逆算した棚段効率|`Fraction`|
|`TOWER_HETP`|測定濃度から逆算した実効等価段高さ|`Metre`|
|`TOWER_STRIPPING_RECOVERY`|入口・出口測定からの追い出し率|`Fraction`|
|`PILOT_TOTAL_RECOVERY`|パイロットの入口・実捕集液の濃度測定からの総回収率|`Fraction`|

効率・HETPは候補値を変えた core の逆算用kernelを24回二分探索して求める。
形式の相関式から得た真の効率・HETPを測定値へコピーしない。測定誤差の両端では
入口仕込量も変えて逆算し、数値探索の分解能も誤差上限へ加える。
分析計算の残液水量は既知の仕込みと測定入口から化学量論で求め、真の残液量を読まない。
酸トラップによる研究室記録は追い出し側であり、総回収率の記録にはならない。

`Notebook` の新API（型は crate root と `ammonia_recovery` の両方から公開）：

```rust
// RecoveryPredictionScope::{Stripping, Total}
// RecoveryPredictionQuery {
//     conditions: RecoveryConditions,
//     scope: RecoveryPredictionScope,
//     feed_water_kg: f64,
//     feed_ammonia_mol_per_kg_water: f64,
// }
// predict_recovery(&RecoveryPredictionQuery) -> RecoveryPrediction
// recovery_prediction_queries(RecoveryPredictionScope) -> Vec<RecoveryPredictionQuery>
// insert_recovery_factory(
//     conditions: RecoveryConditions,
//     feed_water_kg: f64,
//     feed_ammonia_mol_per_kg_water: f64,
//     recovery: chemifacta_lab::Measurement,
//     metadata: RecordMetadata,
// ) -> Result<RecordId, ResearchError>
```

結果は `Unmeasured`、`Unsupported`、
`Estimate { fraction, standard_uncertainty, maximum_error, records }`。
総回収率に研究室の追い出し率を流用せず、未実行のモデル結果で欠損を埋めない。
形式、段数・充填高さ、原料濃度、有限バッチ／実績期間の水量を照合する。
濃度の測定誤差内では同じ仕込みとして扱えるため、同じ既知の0.1 mol/kg仕込みを
別seedで測っても、測定の丸めによって別条件へ分断しない。

補間は他の座標が同じである測定点間の1軸線形補間だけ。
未測定の多次元の隅、形式・段数・高さ・規模・原料が異なる条件、外挿は拒否する。
補間には曲率未解決分の局所的な不確かさの代理を加える。較正済みの予測モデルや
統計的な信頼区間ではない。`standard_uncertainty` は独立測定の増加で減り、
`maximum_error` は系統・量子化の保守的比較上限を維持する。
指定の画面の「±不確かさ」には標準不確かさを使うことを親へ連絡した。

工場の `Measurement` は `instrument == FACTORY_RECOVERY`、`unit == Fraction`、
校正済み、正の誤差上限が必要。実操業済みであること、日付と期間、供給液の測定・
既知量の出所はホストの責任。研究crateは見積と実操業を認証する権限を持たず、
このimportだけでは主張を工業的に確立済みへ昇格しない。

## 研究の手順

既存 `RecoveryStudy` を再利用する。`reading(record)` を公開し、研究室の旧滴定では
従来の回収率、試験塔では効率／HETP、対照では入口濃度を選ぶ。

1. `record_lab(..., false)` → `add_claim(...)`。
2. `predict(low, high)`。棚段はFraction、充填物はMetreで1 m超も受け付ける。
3. `run_test_tower(recovery_lab_blank(seed), conditions)` の実対照を
   `record_lab(..., true)`。ゼロと整合する校正済み入口濃度を使い、対照効率を捏造しない。
4. 独立な試験塔を記録して `validate(record)`、さらに同条件の独立実験を記録して
   `reproduce(record)`。
5. 再現後に新しい性能予測を登録し、同じ形式・運転・段数／高さの
   `run_pilot(conditions, 100.0, seed)` → `record_pilot(...)`。

`DatumRef::PilotTowerPerformance` は実パイロットで濃度から求めた効率／HETPを指す。
総回収率を段効率の主張へ誤って比較しない。別形式、異なる測定指標、事後予測、
未校正・不適切な対照・非独立データでは段階を上げない。
仮説なしの観測、候補、検証済み、再現性確認済み、工業的に確立済みを区別する。

## 互換性・制約

- 新しいfeed情報はserde default付きの任意フィールド。従来のノートを読める。
  新しい供給液情報がない旧記録から、規模・原料を勝手に再構成して予測しない。
- 旧R1パイロットは測定0件という既存契約を維持する。モデル要約は旧証拠の役割を
  維持するが、知識予測の測定の代用にはしない。R2形式付きpilotだけ新測定を加える。
- 研究室試験塔は既知のNH4Cl水溶液の仕込み用。未知の混合母液の分析モデルではない。
  反応後の残液など、同定できない別組成から効率を作ることを拒否する。
- 濃度プローブは非消費・全アンモニア応答のゲーム上の近似。分解能0.0001 mol/kg、
  一様雑音半幅0.0001 mol/kgはシナリオ推算であり、実機の認証精度ではない。
- 検出限界以下では濃度だけを残し、効率／HETPを出さない。HETPの逆算ソフトウェア
  探索区間は0.05〜20 m。平坦・同定不能な測定でも性能値を作らない。
- 吸収塔単独の効率は同定しない。pilotの総回収率には実吸収液を用いる。
  不確かさは計器と数値探索の範囲であり、coreの相関式・熱proxy等の未較正誤差は含まない。
  導出値の標準不確かさは導出比較幅を一様区間へ換算した代理で、厳密な誤差分布ではない。
- 独立性はM4の申告した日付／分取IDに基づく。物理的に独立な実験かを自由文からは判定しない。
- Godot、画面、スクリーンショット、Wasm、実機較正は本担当の検証対象外。

## 検証

全体実行は**92件成功、失敗0**（lab 56件、research 36件、各1件のdoc-testを含む）。
core担当の最終packed時間規約変更後に再実行して成功した。
その後の公開操作の供給量検証・吸収側だけR2形式のpilot境界追加に対し、
research全36件と関連lab 8件を再実行して成功。最終の予測文言の変更後も関連5件が成功した。
両crateの依存込みClippy全ターゲット・警告エラー化、fmt、担当差分の空白検査も成功。
対象のコマンド：

```sh
/home/ktppp/.cargo/bin/cargo test -p chemifacta-lab -p chemifacta-research --locked --target-dir /tmp/chemifacta-r2-lab-target
/home/ktppp/.cargo/bin/cargo clippy -p chemifacta-lab -p chemifacta-research --all-targets --locked --target-dir /tmp/chemifacta-r2-lab-target -- -D warnings
/home/ktppp/.cargo/bin/cargo fmt -p chemifacta-lab -p chemifacta-research --check
git diff --check -- crates/chemifacta-lab crates/chemifacta-research
```

新規テストはlab 4件、research 7件。有限量、元素・熱収支、真値の非コピー、
測定変更への応答、保存replay・改ざん拒否、無記録、境界、補間・外挿、誤差・独立性、
nominal仕込みに対する別seedのpilot 4件、研究の全段階、別形式・事後予測拒否を含む。
既存81件のassertionを変更していない。途中の新規テストで丸めの重複、溶媒換算、
化学式の正規表記に依存するチェックの不具合を検出し、修正してから再実行した。
予測の説明は既承認の「段効率 {値}（±{不確かさ}）」「等価段の高さ {値} m（±{不確かさ}）」
へ、事前入力区間の中心と半幅を入れる。未実施の測定を過去形で説明せず、
旧滴定の回収率用文言と分ける。新規文言の追加承認は不要。
