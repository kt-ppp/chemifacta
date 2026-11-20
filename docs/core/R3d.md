# R3d — 蒸留器を単一の向流気液段塔として解く（B2 モデル・互換 C2）

2026-11-20。設計方針は [r3-preheater.md](../design/r3-preheater.md)（R3d 節）、調査と案出しは [R3d-a](R3d-a.md)、先行仕様は [R3a](R3a.md)・[R3c](R3c.md)・[PROC4b](../process/PROC4b.md)・[M3a](M3a.md)・[R1](../r1/R1.md)・[R2](../r2/R2.md)、文献記載方針は [BAL6-sources](../economy/BAL6-sources.md) に従う。

記号：**[採用]**＝コーディネーター決定による採用仕様、**[確認済み]**＝一次コード・実測・一次計算で確認した事実、**[データ]**＝公開文献・物性データベースに基づく値、**[簡略化]**＝R3d で意図的に残したモデルの簡略化、**[推算]**＝範囲外への外挿計算。Bradburn の塔の値に合わせる調整・パラメータ合わせは一切行っていない。

---

## 1. コーディネーター決定の要約 `[採用]`

[R3d-a](R3d-a.md) の比較に基づき、次の 5 点の決定のもとで R3d-b を実装した：

1. **モデル B2（単一の向流気液段塔 ＋ 正味蒸気比）**：予熱部（`N_p` 段）と石灰の段（`N_s` 段）を一本の向流段塔として解く（7 変数 Block-Tridiagonal Newton、交代掃き出しで初期値）。入力 `steam_ratio_kg_per_kg_water` は **塔頂から出る正味の蒸気 `G_top`** と定義し、入る冷供給液を温めるために凝縮する分を自動補給して塔底生蒸気 `G_bot = G_top + G_cond` をボイラ消費・燃料に数える。凝縮した水は液へ入り希釈し、段温度分布 `T_j` を解く。従来の二重熱計上（液顕熱＋全蒸気の蒸発熱）は撤去する。未校正の塔内熱交換予熱（B1）は入れない。
2. **石灰の段の分離**：PROC4b の **3 槽の固液溶解**（[lime.rs](../../crates/chemifacta-core/src/ammonia_recovery/lime.rs)）と、その下の **向流気液段**（[R2](../r2/R2.md) の段数・充填高さ相当 `N_s` をそのまま維持）に分ける。気液脱気段数を溶解槽数 `tanks = 3` に落とさない。
3. **既定条件と吸収塔・画面文言**：`RecoveryConditions::default()`（`80 °C`・`steam_ratio = 0.08`・`2 段`）を B2 の正味蒸気定義でそのまま生かす。吸収塔には凝縮後の正味塔頂蒸気 `G_top`（および脱離 NH3）が入る。画面の「蒸気比」まわりで意味が変わる箇所は文言を変えずに一覧として報告する（§5）。
4. **CO2 脱水速度**：今回は局所平衡のまま **`[簡略化]`** を維持し、確認できた文献範囲（`0〜42.8 °C`・希薄〜`0.65 m NaCl`）と外挿感度を本書の残る課題（§6）に記す。
5. **互換（C2、スキーマの版を上げない）**：セーブのスキーマ版（`version: 3`）は維持し、読み込み時にアンモニア法の工場の `capacity`・日量・将来 `feeds`/`outputs` テンプレート等を新モデルで作り直す（倉庫在庫・輸送中貨物・台帳・履歴は不変、PROC5b と同じ流儀）。保存された運転条件自体の改竄検査は残し、派生値の一致検査だけを作り直しへ置き換える。研究ノートの記録は R3d 以前（`"R3d:"` 警告なし）を PROC4b と同じ保存台帳検証とし、R3d 以後は厳密再生する。

---

## 2. 物理・化学モデルと数値解法（`chemifacta-core`） `[採用]` `[確認済み]`

主要実装：[column.rs](../../crates/chemifacta-core/src/ammonia_recovery/column.rs)、[ammonia_recovery.rs](../../crates/chemifacta-core/src/ammonia_recovery.rs)、[lime.rs](../../crates/chemifacta-core/src/ammonia_recovery/lime.rs)、[preheater.rs](../../crates/chemifacta-core/src/ammonia_recovery/preheater.rs)、[brine_data.rs](../../crates/chemifacta-core/src/brine_data.rs)、[high_temperature.rs](../../crates/chemifacta-core/src/high_temperature.rs)。

### 2.1 塔の構造と各段の保存則・気液平衡

- 塔は上から **予熱部 `j = 0 .. N_p - 1`**（`preheater_stages`、石灰なし）＋ **石灰溶解ボックス**（3 槽 `solve_tanks`、予熱部出口液と石灰乳が流入）＋ **石灰脱気部 `j = N_p .. M - 1`**（`M = N_p + N_s`、R2 充填塔は既存相関で等価段数 `N_s` と有効段効率に変換、棚段は `stages` と `contactor` 効率）で構成される。
- 各段 `j` は状態ベクトル `u_j = [vn_j, vc_j, g_j, ln_j, lc_j, ox_j, t_j]`（上向き蒸気の `NH3`, `CO2`, `H2O` モル速度、下向き液の総 `N`, 総 `C`, 酸素-水素基準量 `O_liq`, 段温度 `T_j` [K]）を持つ。
- 各段 `j` の残差 `r_j = 0`（7 式）は以下の通り `[確認済み]`：
  - 物質収支（N, C, O）：隣段 `u_{j+1}`（下方蒸気）および `u_{j-1}`（上方液、または境界 `j = N_p` の溶解ボックス出口液）との出入り保存。強電解質イオン（Na⁺, Cl⁻, K⁺ 等）および Ca²⁺ は非揮発成分として液流れに沿い保存される（溶解・炭酸カルシウム沈殿の収支は `diss` 側で厳密に閉じる）。
  - 気液移動（NH3, CO2）：`preheater.rs` の PHREEQC 7 種平衡計算（`speciate_liquor_hint`：Kw, Ka1, Ka2, Ka(NH4+), Henry NH3/CO2）から段液温度 `T_j` における平衡分圧 `P^*_{NH3}, P^*_{CO2}` を求め、R1/R3a の段効率 `η`（石灰なし予熱段と石灰あり脱気段でそれぞれの `η` を適用、または `Murphree` 的部分接近 `y_out = y_in + η (y^* - y_in)`）により `vn_j, vc_j` を決定する。
  - 水蒸気飽和と全圧 `[簡略化]`：純水 Antoine 式（`water_vapor_pressure_atm`、Raoult 塩分沸点上昇は無視）と理想気体 1 atm（ただし `P_col = max(1 atm, P_sat(T_still))`）で水の分圧平衡を取り、`T_j <= T_still`・余剰潜熱がある場合のみ放熱 `q_cool >= 0` を計上する（冷却フラグ `cool_active` を Jacobian 評価中は固定して区分滑らか性を保つ）。
  - 段エンタルピー収支：`FastEnthalpy` / `CompiledConstant` により全溶存化学種・沈殿・未反応石灰・水・蒸気の Shomate 積分エンタルピーを基準温度 298.15 K からの連続関数として評価し、入る液＋蒸気と出る液＋蒸気の熱収支を閉じる。

### 2.2 正味蒸気 `G_top`・ボイラ生蒸気 `G_bot`・二重熱計上の撤去

- **入力定義**：`g_target = steam_ratio_kg_per_kg_water * (water_liq_kg + milk_water_kg) / M_H2O`。
- **外側 secant ＋ 内側 Block-Tridiagonal Newton**：
  - 与えられた `G_bot` に対し、交代掃き出し法で全段の初期状態 `u` を生成し、Block-Tridiagonal 7×7 Thomas 法付き Newton 法（許容誤差 `NEWTON_TOL = 1e-11`、連続冷却フラグ `forced_cool`、減衰バックトラッキング＋局所残差改善時更新）で全段連立方程式を一挙に解く。解析的隣接ブロック `A_j`（上段液の N, C, O, `h_l` 微分）と `C_j`（下段蒸気の N, C, O, `h_v` 微分）を再利用して Jacobian 有限差分回数を削減している。
  - 外側ループは bracketed secant（相対許容誤差 `1e-10 * (scale + g_target)`）により `u[0].g == g_target` となる `G_bot >= g_target` を決定する。凝縮量 `G_cond = G_bot - g_target` は自動的に液側（`ox` 増加）へ残り、廃液希釈に反映される。
- **熱収支の二重計上修正**：
  - 従来の「入る液の顕熱 `water_sensible_j` ＋ 全蒸気量の蒸発熱」の二重計上を廃止し、`heat_required_j = steam_boiler_j = G_bot * (H_vapor(H2O, T_still) - H_liquid(H2O, 298.15 K))`（生蒸気ボイラ供給熱）とした `[確認済み]`。
  - 吸収塔（`absorber.rs` 呼び出し側）には凝縮で減った後の塔頂正味蒸気量 `steam_top_mol = g_top_mol` が渡される。
- **高速化・ゼロアロケーション LUT (`brine_data.rs`, `high_temperature.rs`, `soda.rs`, `recorded.rs`)**：
  - `CompiledConstant` と `FastEnthalpy` を導入し、段ループ内の `BTreeMap` 文字列検索・毎回 `origin_h` 計算を排除（既存 `BrineDatabase::log10_k`・`HighTemperatureDatabase::state` とビット同一であることをコア・Godot 試験で確認）。
  - `ammonia_recovery.rs` の `preheat_with_lime_ratio` にスレッドローカル決定論メモ化（`PREHEAT_CACHE`、完全一致キーのみ）を追加。
  - `soda.rs` では `SodaSettings::solve_with` キャッシュキーの正規化（`ammonia_recovery_conditions.is_some()` 時に未使用の `ammonia_recovery: f64` スカラーを `0.0` に揃える）と、物理回収条件あり（`ammonia_recovery_conditions.is_some()`）の `Solvay` 経路での `brine_purification` ティア初期推定＋`damping = 1.0` 先行求解（`anchor` 粗推測時の `stages.min(8)` 併用、`OrElse` で既存 `damping = 0.65` の `SolveOptions::default()` にフォールバック；非物理スカラー回収 `None` は PROC5 バイト一致テスト `perf1` 維持のため既存 `SolveOptions::default()` を保持）を実装し、記録逆算 `recorded.rs` もブラケット縮小・`probe` 8 段化で高速化した。

---

## 3. 検証結果：保存則・決定論・収束・Bradburn・工場・採算・計算時間

### 3.1 保存則・決定論・収束範囲 `[確認済み]`

`chemifacta-core/tests/all/preheater.rs`（`r3d_countercurrent_convergence_stages_and_edges`）および `chemifacta-core/tests/all/ammonia_recovery.rs` にて以下を確認した：

- **段数掃引（`0, 1, 32, 128` 段 × `preheater = 0, 4`）**：全 8 組合せで N・C・Ca・Cl・強イオン・電荷が機械精度で保存、エネルギー収支残差 `< 1e-8 J`。`stages = 0` では `recovered_nh3_mol = 0.0`、1〜128 段では `(0, 1)` に単調収束。同条件の再実行はビット完全一致（決定論）。
- **温度・蒸気比の境界端（`preheater = 4, stages = 8`）**：`(298.15 K, 0.0)`・`(298.15 K, 0.30)`・`(353.15 K, 0.08)`（既定条件）・`(373.15 K, 0.005)`・`(373.15 K, 2.0)` の全端で要素・電荷・エネルギー収支（`< 1e-8 J`）が閉じる。
- 上記 `r3d_countercurrent_convergence_stages_and_edges` 単独実行（21 回の全塔計算を含む）：debug（コア `opt-level = 1`）**`6.17 s`**、`--release` **`6.02 s`**。

### 3.2 Bradburn の塔（Schreib 1906, p.404）との段ごと比較 `[確認済み]`

`cargo run -p chemifacta-process --release --example r3a_preheater` の実測出力（`steam = 0.3 kg/kg`、`1800 s`、`373.15 K`、棚段効率 `0.6484`、一切の史料合わせなし）。なお、`r3a_preheater` の `bradburn` 副コマンドは石灰段を持たない `model.preheat` 単体（塔底境界から純水蒸気のみが入る）を呼ぶため、実塔（石灰段で発生した NH3 を含む上昇蒸気が予熱段へ入る）と異なり、上段での自由 NH3 上昇ピークは生じない：

| 段 | 史料 CO2<br>(g/L) | モデル CO2<br>(g/L) | 史料比 | モデル比 | 史料 遊離 NH3<br>(g/L) | モデル 遊離 NH3<br>(g/L) |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 26.20 | 13.8843 | 0.667 | 0.353 | 39.0 | 13.429 |
| 2 | 9.00 | 4.8957 | 0.344 | 0.353 | 30.7 | 10.824 |
| 3 | 3.80 | 1.7260 | 0.422 | 0.353 | 23.1 | 9.534 |
| 4 | 2.00 | 0.6085 | 0.526 | 0.353 | 20.4 | 8.910 |
| 5 | 1.20 | 0.2145 | 0.600 | 0.353 | 18.5 | 8.611 |
| 6 | 0.71 | 0.0756 | 0.592 | 0.353 | 16.2 | 8.467 |
| 7 | 0.38 | 0.0267 | 0.535 | 0.352 | 13.8 | 8.399 |
| 8 | 0.20 | 0.0094 | 0.526 | 0.352 | 12.1 | 8.366 |
| 9 | 0.00 | 0.0033 | — | 0.352 | 12.1 | 8.350 |

出口母液（水 1 kg 基準）：NH3 `3.5553 mol`、全炭酸 `7.518e-5 mol`。CO2 減衰比が史料（0.34〜0.67）より速く 0.352〜0.353 で一定となる残差は、未モデル化の CO2 脱水速度遅れ・カルバメート・高塩水活量（§6）および `model.preheat` 単独境界に起因する。

### 3.3 工場（R2 最良・予熱部 0〜8 段）の変化 `[確認済み]`

`cargo run -p chemifacta-process --release --example r3a_preheater -- works <ratio>` の実測出力（Packed 4 m / 4 m、`373.15 K`、`steam_ratio = 0.3`、`1800 s`）：

**倍率 1.0**（R3d B2 実測）：

| 予熱部<br>段数 | 石灰石<br>kg/t | 窯燃料<br>GJ/t | 蒸留熱<br>GJ/t | ボイラ燃料<br>GJ/t | 蒸気<br>kg/t | 予熱CO2<br>kg/t | 石灰段炭酸<br>mol/s | 回収率 | NH3補充<br>kg/t | 燃料C<br>kg/t | 暫定費用<br>銀/t |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 1165.0 | 3.7290 | 7.0460 | 18.7312 | 2726.6 | 0.00 | 0.43487 | 0.81735 | 64.292 | 867.65 | 209.75 |
| 1 | 1093.5 | 3.5002 | 6.9521 | 18.3711 | 2690.3 | 30.33 | 0.26815 | 0.82508 | 61.570 | 849.67 | 204.96 |
| 2 | 1049.5 | 3.3591 | 6.8976 | 18.1491 | 2669.2 | 49.03 | 0.16535 | 0.82990 | 59.872 | 838.59 | 201.99 |
| 3 | 1022.3 | 3.2721 | 6.8641 | 18.0122 | 2656.2 | 60.56 | 0.10196 | 0.83289 | 58.820 | 831.76 | 200.16 |
| 4 | 1005.5 | 3.2185 | 6.8434 | 17.9278 | 2648.2 | 67.67 | 0.06288 | 0.83474 | 58.170 | 827.54 | 199.04 |
| 6 | 988.8 | 3.1650 | 6.8227 | 17.8436 | 2640.2 | 74.76 | 0.02391 | 0.83658 | 57.521 | 823.34 | 197.91 |
| 8 | 982.5 | 3.1447 | 6.8149 | 17.8116 | 2637.2 | 77.45 | 0.00910 | 0.83729 | 57.274 | 821.75 | 197.48 |

**倍率 1.1**（R3d B2 実測）：

| 予熱部<br>段数 | 石灰石<br>kg/t | 窯燃料<br>GJ/t | 蒸留熱<br>GJ/t | ボイラ燃料<br>GJ/t | 蒸気<br>kg/t | 予熱CO2<br>kg/t | 石灰段炭酸<br>mol/s | 回収率 | NH3補充<br>kg/t | 燃料C<br>kg/t | 暫定費用<br>銀/t |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 1281.5 | 4.1019 | 7.3931 | 19.3181 | 2860.9 | 0.00 | 0.43487 | 0.90280 | 34.212 | 896.94 | 200.37 |
| 1 | 1202.9 | 3.8502 | 7.2773 | 18.9220 | 2816.1 | 30.33 | 0.26815 | 0.90509 | 33.407 | 877.17 | 196.19 |
| 2 | 1154.4 | 3.6950 | 7.2096 | 18.6778 | 2789.9 | 49.03 | 0.16535 | 0.90657 | 32.887 | 864.98 | 193.60 |
| 3 | 1124.5 | 3.5994 | 7.1679 | 18.5272 | 2773.8 | 60.56 | 0.10196 | 0.90749 | 32.563 | 857.47 | 192.01 |
| 4 | 1106.1 | 3.5404 | 7.1422 | 18.4343 | 2763.8 | 67.67 | 0.06288 | 0.90806 | 32.362 | 852.83 | 191.02 |
| 6 | 1087.7 | 3.4815 | 7.1165 | 18.3418 | 2753.9 | 74.76 | 0.02391 | 0.90863 | 32.161 | 848.21 | 190.04 |
| 8 | 1080.7 | 3.4592 | 7.1068 | 18.3066 | 2750.1 | 77.45 | 0.00910 | 0.90885 | 32.085 | 846.45 | 189.66 |

R3d 以前（[R3d-a](R3d-a.md) §5.2 記録値：`works 1.0` 0/4/8 段で石灰石 `1165.0 / 1005.5 / 982.5 kg/t`、蒸留熱 `6.5659 / 6.3763 / 6.3489 GJ/t`、回収率 `0.81390 / 0.83176 / 0.83438`、暫定費用 `209.35 / 198.53 / 196.96 /t`）との比較：
- 石灰石使用量・窯燃料はほぼ不変（`±0.1 kg/t` 以下）だが、塔底生蒸気が冷供給液予熱・反応熱の凝縮分 `G_cond` を含むため **蒸留熱は約 +0.47 GJ/t 増**（二重計上は解消済みだが、正味蒸気基準と冷液予熱凝縮分が正直に乗る）。一方 `EngineHouse` 背圧駆動の余剰蒸気範囲内のため、**工場総ボイラ燃料（`18.7312 / 17.9278 / 17.8116 GJ/t`）はほとんど増えない**。
- 石灰段の向流化・`G_bot` 増加により **回収率は +0.14〜+0.35 pt（倍率 1.0 で 0/4/8 段とも約 +0.30〜+0.35 pt、倍率 1.1 で +0.06〜+0.14 pt）向上**。暫定費用は生蒸気用追加水の微増分を含めて約 `+0.3〜+0.5 銀/t` の微小変化に収まり、予熱部 4〜8 段の石灰石節減効果（`-160〜-183 kg CaCO3/t`・`-10.7〜-12.3 銀/t`）は完全に保たれている。

### 3.4 パイロットと工場の整合・湖岸立地の採算変化 `[確認済み]`

**`r3c_pilot_works`（`--release` 実測）**：

| 蒸留器 | 予熱部 | パイロット回収率読み | 工場回収率 | パイロット石灰石<br>(kg/t) | 工場石灰石<br>(kg/t) | 工場（乳水なし） | 工場（乾石灰・理論比） |
|---|---:|---:|---:|---:|---:|---:|---:|
| R1 default (80 ℃, 0.08) | 0 | 0.3161 | 0.3162 | 1165.9 ± 1.1 | 1165.0 | 0.3170 | 0.3168 |
| R1 improved, lime 1.0 | 0 | 0.8069 | 0.8069 | 1165.9 ± 1.1 | 1165.0 | 0.7889 | 0.7889 |
| R1 improved, lime 1.1 | 0 | 0.8911 | 0.8911 | 1282.4 ± 1.1 | 1281.5 | 0.8686 | 0.8686 |
| R2 best, lime 1.0 | 0 | 0.8173 | 0.8173 | 1165.9 ± 1.1 | 1165.0 | 0.8005 | 0.8005 |
| R2 best, lime 1.1 | 0 | 0.9028 | 0.9028 | 1282.4 ± 1.1 | 1281.5 | 0.8817 | 0.8817 |
| R1 default (80 ℃, 0.08) | 4 | 0.2848 | 0.2848 | 1002.6 ± 1.1 | 1001.6 | 0.2759 | 0.2759 |
| R1 improved, lime 1.0 | 4 | 0.8265 | 0.8265 | 982.4 ± 1.1 | 981.4 | 0.8098 | 0.8097 |
| R1 improved, lime 1.1 | 4 | 0.8969 | 0.8969 | 1080.5 ± 1.1 | 1079.6 | 0.8758 | 0.8757 |
| R2 best, lime 1.0 | 4 | 0.8347 | 0.8347 | 1006.5 ± 1.1 | 1005.5 | 0.8186 | 0.8186 |
| R2 best, lime 1.1 | 4 | 0.9080 | 0.9081 | 1107.0 ± 1.1 | 1106.1 | 0.8877 | 0.8877 |

- B2 定義により `R1 default (80 °C, 0.08)` も 0 段で `0.3161`・4 段で `0.2848` と破綻せず、全条件でパイロットの読みと工場モデルが 4 桁（誤差枠内）で一致する。

**湖岸立地の採算変化：`r3c_location`（`--release`、最良地点 `(20000, 20000)` 湖岸、銀/製品 t）**：

| 条件・計画 | 合計 | 原料 | 燃料 | 補給(NH3) | 輸送 | 回収率 | 石灰石 kg/t | 燃料 GJ/t |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 倍率 1.0・予熱部なし（モデル） | 46,632.18 | 159.86 | 242.42 | 44,515.90 | 1,694.98 | 0.8173 | 1,165.0 | 28.426 |
| 倍率 1.0・4 段（モデル） | 42,239.96 | 146.66 | 231.22 | 40,277.12 | 1,566.97 | 0.8347 | 1,005.5 | 27.112 |
| 倍率 1.0・4 段（記録 `0.8347`, `1006.5`） | 42,266.28 | 146.74 | 231.28 | 40,302.51 | 1,567.74 | 0.8346 | 1,006.5 | 27.120 |
| 倍率 1.1・予熱部なし（モデル） | 25,872.21 | 169.59 | 250.61 | 23,688.66 | 1,743.61 | 0.9028 | 1,281.5 | 29.386 |
| 倍率 1.1・4 段（モデル） | 24,428.45 | 155.05 | 238.28 | 22,407.36 | 1,609.14 | 0.9081 | 1,106.1 | 27.941 |
| 倍率 1.1・4 段（記録 `0.9080`, `1107.0`） | 24,444.00 | 155.13 | 238.35 | 22,422.05 | 1,609.85 | 0.9080 | 1,107.0 | 27.948 |

- [R3d-a](R3d-a.md) §5.2 で参照した PROC4b 時点の見積りと同水準で、有限溶解導入後は **10% 過剰石灰（倍率 1.1：`24,428〜25,872 銀/t`）** が **倍率 1.0（`42,240〜46,632 銀/t`）** よりはるかに低コスト（湖岸でも高価な補給アンモニアの節約が支配的）という産業上の逆転構造が引き続き成立し、予熱部 4 段は倍率 1.0 で **−4,392 銀/t**、倍率 1.1 で **−1,444 銀/t** 原価を下げる。なお、`bal5_play rank days=360` の網羅比較は性能改善（PERF3）の後に実施する（§6）。

### 3.5 計算時間（工場の日次運転・単塔求解） `[確認済み]`

- **`regional_day`（`--release`、日次工場運転、BAL2 ベンチ、`SodaSettings::default()` すなわち非物理回収）**：
  - コーディネーター実測比較：**R3d 版で約 `68 ms/日`**、**R3d 前の `main` で約 `162 ms/日`**（R3d 化で遅くなっていない；`fast_options` を全 Solvay 経路に適用していた段階で本機でも **`57.85 ms/日`** を計測）。
  - 最終反映後の実測：`perf1` の PROC5 バイト一致テスト維持のため `ammonia_recovery_conditions == None` の経路は `SolveOptions::default()` に戻しており、その後の `regional_day` 実測は **`164.82 ms/日`**（10 日平均・ウォームアップ 3 日、`conservation_balanced: true`、`produced_factory_days: 10`、`main` 基準と同等；物理回収 `ammonia_recovery_conditions.is_some()` 経路では引き続き `fast_options` とティア初期推定を使用）。
- **`solve_at_estimates_with_basis` / 立地比較 UI（デバッグ `opt-level = 1/2`）**：
  - 改良条件＋予熱部 4 段＋鹹水精製ありの `evaluate_known` 1 回が初期 **250 s 以上** → `soda.rs` ティア緩和・`recorded.rs` 狭括弧化・8 段探索化後、**約 63 s** まで短縮（`r3c_recorded` 5 試験合計も `451.95 s` → `207.76 s` へ短縮）。

---

## 4. 互換の扱い・研究ノート・fixture 更新の内訳 `[採用]` `[確認済み]`

### 4.1 経済セーブ互換 C2（`chemifacta-economy`）

- スキーマ版 `version: 3` は増やさない（[regional.rs](../../crates/chemifacta-economy/src/regional.rs) `load_json_with_prices` → `adopt_r3d_still`）。
- **改竄検査と作り直しの切り分け**：工場に保存された操作条件自体の整合・改竄検査（`validate_recovery_hardware`, `stored(&settings) == f.settings`, `f.equipment_count`）はそのまま維持する。その上で、旧モデル（交差流・二重熱計上）時代に計算された派生フィールド（`f.product_kg_per_day`, `f.capacity`, `f.outputs`, `f.feeds[*].daily_stock`, `operating_silver_per_day`, 精製設備 `construction_silver`）の一致失敗をエラーにせず、PROC5b と同じ `refresh_existing_brine_templates` で新モデルの定格へ作り直す。**倉庫在庫・輸送中の荷・資金台帳・過去日履歴は一切書き換えない**。
- `crates/chemifacta-economy/tests/all/r1_recovery.rs` に C2 移行テスト（旧派生値を改変した v3 セーブのロード復元、保存監査・倉庫一致、次日シミュレーションの一致、および `ammonia_recovery_conditions`・`settings`・`equipment_count` 改竄の拒否維持）を追加し確認済み。

### 4.2 研究ノートの再生と実験台（`chemifacta-lab`・Godot 試験）

- `crates/chemifacta-lab/src/lib.rs`（`Lab::replay`）：ステップの `Warning::AmmoniaRecovery` 警告群に `"R3d:"` マーカーがない記録（R3d 以前・PROC4b 以前の実験台／パイロット記録）は、保存済み測定値を新モデル値へ上書きせず保存台帳の要素・熱収支を検証してそのまま通す（歴史的記録の保全）。`"R3d:"` マーカー付きの新規記録は厳密にステップ再実行し、1 箇所でも不一致があれば拒否する（`chemifacta-lab/tests/all/preheater.rs` で両方を試験）。
- 実験台（[preheater.rs](../../crates/chemifacta-lab/tests/all/preheater.rs)・[r3b_smoke_test.gd](../../game/tests/r3b_smoke_test.gd)）：B2 では冷却済み 298.15 K フラスコの反復蒸留ごとに凝縮水 `G_cond` がフラスコへ合流して液量が段階的に増え、1 回あたりの脱気量（`G_bot` 基準）も大きくなる。このため 1 kg の有限ボイラ水の範囲で完結するよう、ベンチの手順回数を新物理に揃えた（UI の初期蒸気比 1.0 自体は維持：`r3b_smoke_test.gd` は石灰なし 11 回＋石灰あり 6 回で遊離 NH3 `9.588 g/L`・結合 NH3 `98.882 g/L`・BaCO3 沈殿消失を確認）。

### 4.3 `loc1_m12ui_notebook.json` 等 fixture の更新

- `crates/chemifacta-economy/tests/fixtures/perf1`、`proc5`、`w4` 等（旧スカラー `ammonia_recovery` 系）は不変のまま維持。
- [loc1_m12ui_notebook.json](../../game/tests/fixtures/loc1_m12ui_notebook.json) のみ `LOC1_WRITE_FIXTURE=1` で再生成。**差分の内訳**：JSON 構造・手順・メタデータ・不確かさは一切変わらず、次の **2 箇所の工場キャンペーン回収率数値** だけが変化した（`preheater_stages = 0`）：
  1. `Record 1`（`80 °C`, `steam_ratio = 0.08`, `stages = 2`, `300 s`, `lime = 1.0`, `NH4Cl 0.1 mol/kg`）：`0.18314276478004157` → **`0.19845929250497268`**（`+0.01532` = **+1.53 pt**）。生蒸気補給 `G_bot = G_top + G_cond` が冷供給液を温めるため脱気段蒸気流が増えて回収率が上がる。
  2. `Record 2`（`100 °C`, `steam_ratio = 0.30`, `stages = 32`, `1800 s`, `lime = 1.1`, `NH4Cl 0.1 mol/kg`）：`0.8896322129053791` → **`0.8911265446242201`**（`+0.00149` = **+0.15 pt**）。向流段および希釈バランスの更新による微増。

---

## 5. 画面「蒸気比」まわりで意味が変わる箇所（文言は未変更） `[確認済み]`

指示により UI 文言そのものは変更せず、意味の変化がある箇所を一覧化する：

| キー／ファイル | 現行の画面文言 | B2 での意味の変化 |
|---|---|---|
| [ja.csv:826](../../game/text/ja.csv#L826)<br>`recovery_panel.ready.steam`<br>（[recovery_panel.gd:358,378](../../game/scripts/recovery_panel.gd#L358-L378)） | `水蒸気 {量} kg/h` | 従来は「ボイラから吹き込む全生蒸気 `G_bot`（または過熱なしの全供給蒸気）」に相当していたが、R3d B2 以降は **「塔頂から出る正味水蒸気 `G_top`」** を指定する値となる（実際にボイラが消費する生蒸気は凝縮補給分 `G_cond` を足した `G_bot = G_top + G_cond` であり、実験台のボイラ水量減りやボイラ熱量はこちらが使われる）。 |
| [ja.csv:1236](../../game/text/ja.csv#L1236)<br>`research_notebook.parameter_name.steam_ratio`<br>（[research_notebook.gd:794](../../game/scripts/research_notebook.gd#L794)） | `水蒸気の量（供給液に対する比）` | 研究ノートのパラメータ名。数値としては同じく「塔頂正味蒸気 / 供給液（乳水含む）水分」比を指すため、「吹き込み生蒸気比」ではなく「塔頂（正味）流出蒸気比」というニュアンスへ変わる。 |

※ 補足：`recovery_panel.ready.steam_enabled_text`（`水蒸気を通す`）、`recovery_panel.preheater.description`（`石灰を入れる前に、液を蒸気で温めて、炭酸アンモニウムを追い出す段。`）、`recovery_panel.preheater.error_boiler_short`（`ボイラーの水が足りません。…`）、`facility_data.port_name.steam`（`蒸気`）の語彙は B2 でも整合しており意味上の矛盾はない。

---

## 6. 残る課題（CO2 脱水速度 `[簡略化]` の文献範囲と外挿感度・PERF3 予定）

### 6.1 CO2 脱水速度（`HCO3- -> CO2(aq)`）の文献確認範囲と `[簡略化]` 維持 `[データ]` `[簡略化]`

- 今回は局所平衡 `[簡略化]` を維持し、`R3D_WARNING`・`PREHEATER_WARNING` に未モデル化を明記している。
- [BAL6-sources](../economy/BAL6-sources.md) 方針に従い、調査した文献と**直接本文・数値表を読めたか／有料壁で未閲読か**を分ける：
  - **B. R. W. Pinsent & F. J. W. Roughton (1951)** *Trans. Faraday Soc.* **47**, pp. 263–269（`CO2 + H2O`、**0–38 °C**・希薄水溶液；一次論文は有料未閲読、書誌・範囲のみ検索確認）
  - **B. R. W. Pinsent, L. Pearson & F. J. W. Roughton (1956a)** *Trans. Faraday Soc.* **52**, pp. 1512–1520（`CO2 + OH- <-> HCO3-`、**0–40 °C**・希薄水溶液；一次論文は RSC 有料壁で直接未閲読、公開博士論文 Darde 2011 p.67・Gaspar 2016 p.231 等の二次確認で $\log_{10} k_{OH}\,(\mathrm{L\,mol^{-1}\,s^{-1}}) = 13.635 - 2895/T$）
  - **B. R. W. Pinsent, L. Pearson & F. J. W. Roughton (1956b)** *Trans. Faraday Soc.* **52**, pp. 1594–1598（カルバメート経路 $\mathrm{CO}_2 + \mathrm{NH}_3$；有料未閲読）
  - **A. L. Soli & R. H. Byrne (2002)** *Mar. Chem.* **78(2–3)**, pp. 65–73（`CO2 / H2CO3`、**15–32.5 °C**・**`0.65 m NaCl`**；一次 PDF 有料未閲読、要約・参照で $\ln k_D = 30.15 - 8018/T$、$\ln k_H = 22.66 - 7799/T$）
  - **X. Wang, W. Conway, R. Burns, N. McCann & M. Maeder (2010)** *J. Phys. Chem. A* **114(4)**, pp. 1734–1740（**6.6–42.8 °C**・希薄水溶液、DOI `10.1021/jp909019u`；一次論文は ACS 有料壁で未閲読、要旨確認）

### 6.2 文献式を塔温度帯（60〜100 °C）へ外挿した数値感度 `[推算]`

上式 $\ln k_H = 22.66 - 7799/T$（Soli & Byrne 2002、$0.65\text{ m NaCl}$）および $\log_{10} k_{OH} = 13.635 - 2895/T$（Pinsent et al. 1956a、希薄）を [M3a](M3a.md) / [brine-equilibria.toml](../../data/brine-equilibria.toml) の PHREEQC $K_w(T), K_{a1}(T)$ と組み合わせて $k_{\mathrm{eff}}(T,\mathrm{pH}) = (k_H/K_{a1})[\mathrm{H}^+] + k_{OH}(K_w/K_{a1})$ を算出した表（実測データ上限 `42.8 °C` を大きく超える外挿）：

| 温度 (°C) | 根拠帯 | pKw | pKa1 | $k_H$ ($\mathrm{s}^{-1}$) | $k_{OH}$ ($\mathrm{L\,mol^{-1}\,s^{-1}}$) | $k_{\mathrm{eff}}$ (pH 7) | $k_{\mathrm{eff}}$ (pH 8) | $k_{\mathrm{eff}}$ (pH 9) | $\tau_L=10\text{ s}$ 時 $Da$ (pH 8)<br>（$Da/(1+Da)$） |
|---:|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 25.0 | **実測内** | 13.99 | 6.34 | 0.0303 | 8,416.3 | 0.0068 | 0.0009 | 0.0003 | 0.01 (0.008) |
| 40.0 | **実測端** | 13.53 | 6.29 | 0.1059 | 24,560.0 | 0.0219 | 0.0034 | 0.0016 | 0.03 (0.033) |
| 60.0 | 外挿 | 13.02 | 6.28 | 0.4724 | 88,149.7 | 0.1062 | 0.0252 | 0.0171 | 0.25 (0.201) |
| 75.0 | 外挿 | 12.69 | 6.31 | 1.2953 | 208,746.3 | 0.3532 | 0.1143 | 0.0905 | 1.14 (0.533) |
| 80.0 | 外挿 | 12.59 | 6.33 | 1.7787 | 273,747.6 | 0.5285 | 0.1880 | 0.1539 | 1.88 (0.653) |
| 90.0 | 外挿 | 12.40 | 6.37 | 3.2675 | 460,349.4 | 1.1845 | 0.4988 | 0.4302 | 4.99 (0.833) |
| 100.0 | 外挿 | 12.24 | 6.42 | 5.8099 | 752,880.2 | 2.6490 | 1.2855 | 1.1492 | 12.86 (0.928) |

未解消の科学的ギャップ（R3d では `[簡略化]` を残した理由）：(1) 一次測定は `0〜42.8 °C` 止まり、(2) Solvay 母液の `~5–6 mol/kg` 濃厚 NaCl・NH4+ 系へのイオン強度／塩効果補正がない、(3) すでに R3a で省いたカルバメート経路（$\mathrm{CO}_2 + 2\,\mathrm{NH}_3 \rightleftharpoons \mathrm{NH}_2\mathrm{COO}^- + \mathrm{NH}_4^+$）が並走するため重炭酸経路だけを遅くすると系統誤差が生じ得る、(4) 段あたり物理液滞留時間 $\tau_L$（トレー堰高・液面積・流量に依存）が現在の装置パラメータに含まれていない。

### 6.3 性能・経済分析で残した課題（PERF3 以降）

- **`bal5_play rank days=360` の全面出し直し**：現在の `1 日運転` コスト（および 360 日全組合せ実行の長時間化）のため、R3d-b の段階では `r3c_location` で採算変化を確認し、`rank` 全体表の出し直しは次作業の性能改善（**PERF3**）後に実施する。
  - **PERF3b で実施（2026-11-20）**：[PERF3b.md](../perf/PERF3b.md) 7 章（112 条件・360 日、全行は [perf3b-rank.csv](../perf/perf3b-rank.csv)）。研究前は都市の硫酸塩法、研究後は NH₃ で都市＋鹹水の管が最良。予熱部 4 段はどの段階でも費用を下げる。
- Windows・Web/Wasm・実 GPU 表示は未確認。

---

## 7. 変更ファイルと最終確認記録（2026-11-20） `[確認済み]`

主な変更・追加ファイル：
- `crates/chemifacta-core/src/ammonia_recovery/column.rs`（新規：B2 単一向流段塔ソルバ）
- `crates/chemifacta-core/src/ammonia_recovery.rs`、`preheater.rs`、`lime.rs`（塔接続、正味蒸気・二重計上撤去、メモ化、警告文）
- `crates/chemifacta-core/src/brine_data.rs`、`high_temperature.rs`（`CompiledConstant`・`FastEnthalpy`）
- `crates/chemifacta-process/src/soda.rs`、`chemical_unit.rs`（Solvay キャッシュキー正規化・ティア加速、`LimestoneCharge` 連成）
- `crates/chemifacta-lab/src/lib.rs`、`test_tower.rs`（事前 R3d 記録の保存台帳検証＋以後記録の厳密再生；試験塔逆算で凝縮水希釈後の残留液濃度と整合）
- `crates/chemifacta-industry/src/recorded.rs`（予熱部＋向流石灰段の結合逆算・狭括弧・8 段探索）
- `crates/chemifacta-economy/src/regional.rs`（C2 互換 `adopt_r3d_still`、版上げなし）
- 試験・fixture：`crates/chemifacta-core/tests/all/{ammonia_recovery,preheater}.rs`、`crates/chemifacta-lab/tests/all/preheater.rs`、`crates/chemifacta-industry/tests/all/loc1_recorded.rs`、`crates/chemifacta-economy/tests/all/r1_recovery.rs`、`game/tests/fixtures/loc1_m12ui_notebook.json`、`game/tests/r3b_smoke_test.gd`
- 文書：本書 `docs/core/R3d.md`

検証コマンド（R3d-b 完了前の最終確認）：
- `python3 tools/check-ui-text.py`
- `cargo fmt --all -- --check`
- `cargo clippy --workspace --all-targets -- -D warnings`
- `tools/test-rust.sh`
- `tools/test-godot.sh --only r1,r2,r3b,r3c,proc4c,location,m14`（[TESTING.md](../godot/TESTING.md) に従い触った画面・影響範囲のスイートのみ；統合検証スイートはマージ時に実施）
