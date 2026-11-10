# CH1c-1 — 硫酸の研究（実験台・研究ノート・パイロット）の画面：作業メモ（未完）

2026-11-10。前の作業者は使用量の上限で停止した。**コードの変更はまだない**（ce626ef のまま）。以下は既存コードを調べて決めた設計で、次の作業者はここから実装する。

## 確定した判断
- 試薬の費用は **案 A**（コーディネーター承認 msg_4e4fbfea7efa）：硫酸のセッションは有限の在庫と「この操作で使った試薬の mol」を返すまで。課金（economy_session.rs・config.toml の単価）は CH1b。下の「CH1b へ渡す事項」を完成させること。
- BAL2：粗硫黄 6.30 銀/kg（史料）→ 試薬の流儀（×kg/mol×5）で 1.0100 銀/mol。硝石 NaNO3 は BAL2 に史料値なし（推算になる）。

## lab の設計（`chemifacta-lab`）
- `Lab::new_sulfuric(bench, seed)`：brine モード＋`SulfuricAcidModel` を保持。manifest に `CH1a-sulfur-aqueous-ideal-298.15K` を足し、`Lab::replay` はこれで判定する（brine の判定より先）。SulfuricData は HashMap を持たないので Debug 出力の指紋は決定的。
- 硫酸モードの `equilibrium()`：水のある容器は core の `speciate(mix, 0.0)`（298.15 K のみ）で平衡にし `equilibrium_ph` を設定。これで R1 と同じ一般操作（Transfer・Indicate・Measure）で滴定できる。沈殿の見え方は core の `VISIBLE_PRECIPITATE_MOL`。
- 新しい `Operation`：`BurnInBellJar{sulfur_stock,nitre_stock,water_stock,jar,spoon,water,setup}`、`TestSulfatePrecipitate{from,tube,barium,acid,aliquot_fraction,barium_chloride_mol,hydrochloric_acid_mol}`（分取して BaCl2 液・希塩酸液を有限の在庫から加える）、`CalculateSulfateFraction{water,titrant,titrant_mol_per_m3,sulfur_basis_g,endpoint_tolerance_mol,endpoint_volume_m3}`（ビュレットの読みとフェノールフタレインの終点 pH 8.2〜10.0 だけから。分取した割合は記録された操作から）、`RunLeadChamberPilot{conditions}`（process の `LeadChamberSettings::solve`、硫黄 10 kg/日、1 日の運転、計器の分解能つき測定）、`TestNitrousAbsorber{conditions}`（既知の試験ガス・78% 酸で core `absorb_nitrous`、入口・出口の NOx を測り回収率を導出）。lab → process の依存を追加（循環なし）。
- 鐘の空気は部屋の大気との交換として扱う：`Warning::BellJar(evaluation)` に元素の交換量を持たせ、`execute` の保存則の期待値に足す（CO2 交換と同じ仕組み）。真値はこの Warning（player_view では伏せられる）。
- 新しい `ObservationKind`：BlueFlame・PungentGasFilled・ReddishBrownGas・LiquidDropsOnGlass・WhiteCrystalsOnGlass・PrecipitateDissolvedInAcid・PrecipitateRemainedInAcid・ChamberCrystals（水不足の注記はこの観察から出す）。`Unit::KilogramPerDay` を追加（research の QuantityUnit も）。
- 対照（空試験）は R1 と同じ：硫黄 0 g で燃やし、計算の基準は入力欄の硫黄量。

## research の設計
- `RecoveryStudy` の 7 欄（claim・prediction・baseline・validation・control・latest・readings）を汎用の研究状態に切り出し（serde は transparent で保存互換）、`SulfuricStudy` も使う。
- Notebook に `sulfuric_runs`（`skip_serializing_if` で旧保存はバイト一致）。
- `EvidenceRole::Pilot{prediction,baseline}` を新設し、R1 の `RecoveryPilot` と同じ `pilot_limits` の共通部分を通す（分野ごとの照合だけ分岐）。validation の「同じ計器」照合に硫酸の分析値・回収塔の回収率を加える。
- 予測：recovery_prediction.rs の集約と一軸の線形補間を共通の関数に切り出し、`Notebook::predict_lead_chamber(query)`（座標：空気比・硝石/100S・室の容積/硫黄 kg/日・室の温度・水蒸気比。硫黄源・塔の有無と形式は一致が必要）。記録なしは「この条件で硫酸になる割合は、まだ測っていません。」。CH1c-2 もこれを使う。
- 自動記入の原文（saved.rs と saved_text.gd）：設計書の 5 文。検証・再現は R1 の汎用文を再利用。

## Godot
- `crates/chemifacta-godot/src/sulfuric_session.rs`（RecoverySession にならう）、`game/scripts/sulfuric_panel.gd`（TabContainer「実験台」「パイロット」「回収塔の試験」、R1 パネルの左・中・右の配置）、入口は lab_bench.gd・research_notebook.gd・facility.gd、保存は notebook_workspace.gd に `sulfuric_json`。
- `game/tests/ch1c1_smoke_test.gd`、`tools/capture-ch1c1.sh`、`tools/test-godot.sh` に登録。

## CH1b へ渡す事項（未完）
- 必要な関数：硫酸のセッションが返す `reagents_used: [{formula, mol}]` を受けて `Economy::charge_reagent(formula, mol)` を呼ぶ関数（economy_session.rs）。
- 単位：硫黄 S・硝石 NaNO3・BaCl2・HCl・NaOH はすべて mol（入力欄は g／mL、セッションが mol に換算）。config.toml に S と NaNO3 の単価が要る。

## 残り
上記のすべての実装、テスト（Rust・Godot）、スクリーンショット、TODO(仮) 一覧。
