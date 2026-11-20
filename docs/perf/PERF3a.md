# PERF3a — 1 日の運転の性能：計測と高速化案

- 対象ブランチ：`perf3-day-step`（分岐元 `main` = `19c629e`、R3d マージ直後）
- 関連文書：[PERF3-design.md](PERF3-design.md)、[PERF1.md](PERF1.md)、[PERF2.md](PERF2.md)、[W4.md](../planet/W4.md)、[DISK1.md](DISK1.md)
- 方針：PERF3a では**本体のコードは変更せず**、現状の 1 日ステップ（`advance_day`）の計測・プロファイル・PERF2 以降のコミット遡及計測・高速化案の整理までを行い、結果が変わる案の採否について決定を仰ぐ。

---

## 1. 計測の基準（HEAD `19c629e`）

計測環境は Linux (`x86_64`)、`--release`（`Cargo.toml` の `lto = "thin"` 有効）。各コマンドをウォームアップ後に 3 回計測し、中央値を採用した。

### 1.1 基準ベンチマーク結果と目標との比較

| ベンチマーク | コマンド / 条件 | PERF2 / W4 時点 (ms/日) | 現在 (HEAD `19c629e`) 3 回計測値 (ms/日) | 現在の中央値 (ms/日) | 目標 (ms/日) | 倍率 (現在 / 従来) |
|---|---|---:|---|---:|---:|---:|
| **1 地域・工場 1 基** | `cargo run -p chemifacta-economy --release --example regional_day 1` | 17.702 (PERF2)<br>9.723 (W4) | 148.818, 148.107, 147.294 | **148.107** | **≤ 20** (理想 10) | 8.37× (対 PERF2)<br>15.23× (対 W4) |
| **1 地域・工場 10 基** | `cargo run -p chemifacta-economy --release --example regional_day 10` | 42.567 (PERF2)<br>12.607 (W4) | 174.498, 173.524, 174.047 | **174.047** | **≤ 100** | 4.09× (対 PERF2)<br>13.81× (対 W4) |
| **6 地域の惑星 (並列・9 基)** | `cargo run -p chemifacta-planet --release --example measure_w1 3 6` (地域 1〜3 に各 3 基) | 55.303 (W4) | 664.076, 659.668, 684.335 | **664.076** | **≤ 150** | 12.01× (対 W4) |
| **6 地域の惑星 (逐次・9 基)** | `MEASURE_W1_SEQUENTIAL=1 cargo run -p chemifacta-planet --release --example measure_w1 3 6` | 126.154 (W4) | 768.310, 892.180, 958.702 | **892.180** | 参考 (Wasm 相当) | 7.07× (対 W4) |
| **6 地域の惑星 (並列・18 基)** | `cargo run -p chemifacta-planet --release --example measure_w1 3 6x` (地域 1〜3 に各 6 基) | 61.335 (W4) | 693.625, 696.972, 718.241 | **696.972** | 参考 (倍負荷) | 11.36× (対 W4) |

### 1.2 物理回収（R1〜R3d）および製塩所（SALT1）を含む 1 日ステップの基準値

`regional_day` と `measure_w1` はアンモニア回収が既定（`ammonia_recovery_conditions: None`＝スカラー回収）であるのに対し、`bal5_play` などの実プレイ検証では物理回収（PROC4 石灰溶解槽＋R3d 向流段塔・予熱器）や製塩所（SALT1）が稼働する。同じ HEAD (`19c629e`) でこれらを 1 基稼働させたときの 1 日あたり実測値は以下の通り。

| 負荷ケース | 条件 (地域 1、工場 1 基、定常 10 日平均) | 建設時の初期 solve (ms) | 1 日あたり `advance_day` (ms/日) | 主なボトルネック |
|---|---|---:|---:|---|
| **スカラー回収 (`regional_day 1`)** | `ammonia_recovery_conditions: None` (精製あり) | 254.0 | **148.11** | 毎日のフローシート再 solve (`brine::equilibrate` 36 回/日) |
| **物理回収 R1 (既定 2 段)** | `Some(AmmoniaRecoveryConditions::default())` | 1,262.9 | **641.27** | 毎日の再 solve 内の R3d 段塔 4 回/日 → PROC4 `lime::solve_tanks` 184 回/日 |
| **物理回収 R2 (充填塔 4m/4m)** | 回収部 4m・遊離部 4m (有効 15 段) | 7,185.6 | **3,642.79** | 毎日の再 solve 内の R3d 段塔 4 回/日 → PROC4 `lime::solve_tanks` 1,056 回/日 |
| **物理回収 R3d (充填塔 4m + 予熱器 5 段)** | 回収部 4m・遊離部 4m + `preheater_trays: 5` | 18,368.4 | **9,222.14** | 毎日の再 solve 内の R3d 段塔 20 回/日 (`LimestoneCharge` 16 回 + `AmmoniaRecovery` 4 回) → `lime::solve_tanks` 2,608 回/日 |
| **製塩所 (地域 1・天日 70% + 平釜)** | `SaltworksTemplate` 1 基 (`RECIPE_TOLERANCE = 1%`) | 151.1 | **17.09** | `RECIPE_TOLERANCE = 0.01` により定常日の再 solve は 0 回/日 (`bundled()` 再解析 4.2 ms + 環境 10.6 ms) |
| **製塩所 (地域 6・過飽和湖・天日 100%)** | 地域 6 (`I = 20.5 > 11.5 mol/kg`) 製塩所 1 基 | 4,664.5 | **90.10** | 毎日の鹹水取水時の `partition_supersaturated_brine` (66.4 ms/日) + 建設時 Stage 2 蒸発の二分探索 (5,686 回 `equilibrate`) |

> **要点**：
> 1. 既定ベンチマーク（`regional_day 1`）が 17.7 ms → **148.1 ms/日** に増えた主因と、物理回収（`bal5_play` 等）が 1 日 **0.64〜9.22 秒/日**（360 日で 1 時間〜9 時間超）に膨らんだ主因は共通して、**PROC5b で導入された `refresh_brine_batches` が毎日すべてのアンモニア法工場のフローシートを解き直していること**にある。
> 2. さらにその 1 回のフローシート solve の内部で、スカラー回収では **`PitzerDatabase::missing_interactions` が時間の 41〜48%** を占め、物理回収では **R3d の段塔反復が PROC4 の `lime::solve_tanks` を 1 日あたり 184〜2,608 回呼び出して時間の 87〜91%** を占めている。

---

## 2. どこに時間がかかっているか（プロファイル・計算内訳）

コンテナ環境に Linux `perf` が存在しないため、`/dev/shm` の一時作業ツリーで `advance_day` の各段階および化学計算関数に高精度タイマーとアトミック呼び出し回数カウンタを挿入し、定常運転 10 日間の 1 日あたり平均時間・呼び出し回数・割合を計測した（計測完了後に一時作業ツリーは削除済み）。

### 2.1 `advance_day` の段階別内訳（スカラー回収：`regional_day 1` / `10` / `6 地域惑星`）

| 段階 (`RegionalIndustryState::advance_day` / `World::advance_day`) | `regional_day 1`<br>(ms/日) | 割合 | `regional_day 10`<br>(ms/日) | 割合 | 6 地域惑星 (並列)<br>(ms/日) | 割合 | 備考 |
|---|---:|---:|---:|---:|---:|---:|---|
| **① 原塩・鹹水バッチ更新 (`refresh_brine_batches`)** | **124.397** | **83.1%** | **140.692** | **80.0%** | **516.640** | **82.3%** | 稼働中の全ソーダ工場で毎日 `chemical_change = true` となり再 solve |
| 　├ フローシート求解 (`SodaSettings::solve_with` 実計算) | 119.512 | 79.9% | 119.307 | 67.8% | 482.589 | 76.9% | 1 基目がキャッシュミス (約 120 ms)、地域内の残り同一工場はキャッシュヒット |
| 　├ `SodaSettings::solve_with` キャッシュキー文字列生成 | 0.992 | 0.7% | 11.641 | 6.6% | 10.692 | 1.7% | 工場ごとに 4 回 `format!("{key_settings:?}\|...\|{:?}", model...)` を生成 |
| 　└ `EconomyConfig::bundled()` TOML 解析 (1 回目/地域) | 3.893 | 2.6% | 4.300 | 2.4% | 23.359 | 3.7% | `refresh_existing_brine_templates` 冒頭で毎回 TOML を再パース |
| **② 硫酸法原塩更新 (`refresh_salt_feeds`)** | **4.432** | **3.0%** | **4.382** | **2.5%** | **27.185** | **4.3%** | 硫酸法工場が 0 基でも `refresh_existing_brine_templates(&[])` → `EconomyConfig::bundled()` を実行 |
| **③ 製塩所バッチ更新 (`refresh_saltworks_batches`)** | **4.370** | **2.9%** | **4.314** | **2.5%** | **27.229** | **4.3%** | 製塩所が 0 基でも冒頭で `EconomyConfig::bundled()` を実行 |
| **④ 工場生産・調達 (`produce` + `procure`)** | **2.867** | **1.9%** | **11.990** | **6.8%** | **15.601** | **2.5%** | ポート在庫消費・生成・湖からの鹹水取水 (`procure`) |
| **⑤ 地域内・惑星物流 (`logistics.advance_day`)** | **0.022** | **0.01%** | **0.081** | **0.05%** | **2.508** | **0.4%** | 輸送ロット移動・惑星広域物流 |
| **⑥ 環境シミュレーション (M13 `Environment::advance_day`)** | **10.179** | **6.8%** | **10.883** | **6.2%** | **11.760**<br>(6 地域合計 73.688) | **1.9%**<br>(並列壁時計) | 6 地域では `std::thread::scope` により並列実行され最重地域の約 12 ms に隠れる |
| **⑦ 完了処理・物質収支監査 (`finish_stage` + `audit`)** | **0.106** | **0.07%** | **0.108** | **0.06%** | **0.351** | **0.06%** | W4 の `AuditCache` により O(1) 増分監査 |
| **⑧ 経済帳簿記録 (`book_days`)** | **0.066** | **0.04%** | **0.095** | **0.05%** | **0.289** | **0.05%** | W4-E の `Arc::make_mut` により高速 |
| **⑨ トランザクション用 clone / drop** | **2.479** | **1.7%** | **2.650** | **1.5%** | **25.885** | **4.1%** | 失敗時ロールバック用の `RegionalIndustryState` / `Environment` クローン |
| **合計 (`advance_day`)** | **149.643** | **100.0%** | **175.865** | **100.0%** | **627.448** | **100.0%** | （プロファイル計測器挿入時の実測値） |

### 2.2 化学計算・上位関数の内訳（スカラー回収 `regional_day 1`：149.643 ms/日）

`regional_day 1` では、毎日 1 回のフローシート求解（tear 反復 18 回：精製ユニット 18 回＋炭酸化塔ユニット 18 回＝`brine::equilibrate` 計 36 回）が走っている。

| 化学計算 / 関数分類 | 関数名 | 呼び出し回数 / 日 | 時間 (ms/日) | 全体に対する割合 | 備考 |
|---|---|---:|---:|---:|---|
| **鹹水の平衡 (全体)** | `chemifacta_core::brine::equilibrate` | 36.0 回<br>(活動度反復 1,944 回) | **105.490** | **70.5%** | 精製 (18 回) と炭酸化塔 (18 回) の合計 |
| 　├ **Pitzer 活量係数評価** | `PitzerDatabase::evaluate` | 1,944.0 回 | **67.874** | **45.4%** | 活動度反復ごとに毎回呼び出し |
| 　│　├ **欠落相互作用の検査** | **`PitzerDatabase::missing_interactions`** | **1,944.0 回** | **61.998** | **41.4%** | **`Pitzer::evaluate` の 91.3%！** 毎回 `Vec<usize>`・`BTreeSet<String>`・`format!` を確保し、次の反復で上書き破棄している |
| 　│　├ 静電項 ($\theta, \theta'$) | `electrostatic_theta` | 21,384.0 回 | 3.584 | 2.4% | 同符号イオン対 11 組 × 1,944 回 |
| 　│　└ パラメータ走査・総和 | `PitzerDatabase::evaluate` (ループ本体) | 1,944.0 回 | 2.292 | 1.5% | `BTreeMap` 走査と多項式評価 |
| 　├ **相平衡 Newton 求解** | `Model::solve_phases` (Jacobian + `linear_solve`) | 1,944.0 回<br>(Newton 7,074 回) | **25.164** | **16.8%** | 6 固相候補のアクティブセット探索と線形方程式求解 |
| 　└ 初期状態構築・残差検証ほか | `build_state` / `check_conservation` 等 | 36.0 回 | 12.452 | 8.3% | 化学種テーブル構築・収束後の保存則検査 |
| **精製 (ユニット全体)** | `Unit::BrinePurification` (`purify_brine`) | 18.0 回 | **42.151** | **28.2%** | 内部で `brine::equilibrate` を 18 回呼び出す（上記 105.5 ms の一部） |
| **炭酸化塔 (ユニット全体)** | `Unit::AqueousEquilibrium` (`carbonation-tower`) | 18.0 回 | **65.138** | **43.5%** | 内部で `brine::equilibrate` を 18 回呼び出す（上記 105.5 ms の一部） |
| **気固反応・煆焼・石灰炉** | `Unit::GasSolid` (`calciner`, `lime-kiln`) | 36.0 回 | **0.298** | **0.2%** | 熱力学平衡計算（極めて高速） |
| **設定 TOML 再解析** | `EconomyConfig::bundled()` (`ElementTable::builtin()`) | 3.0 回 | **13.095** | **8.8%** | `brine` / `salt_feeds` / `saltworks` で毎地域・毎日 3 回 TOML を再パース |
| **環境 (M13)** | `Environment::advance_day` | 1.0 回 | **10.179** | **6.8%** | 64×64 グリッド水文・土壌・塩湖・大気更新 |
| **物流** | `LogisticsState::advance_day` | 1.0 回 | **0.022** | **0.01%** | 地域内輸送 |

### 2.3 物理回収（R1・R2・R3d）稼働時の化学計算内訳

アンモニア回収に物理モデル（`ammonia_recovery_conditions = Some(...)`）を設定した場合、`Flowsheet::solve_from` は `fast_options` (`damping = 1.0`) で **4 回の tear 反復**で収束するため、`brine::equilibrate` は 1 日 8 回（約 26 ms/日）に減る。その代わり、**蒸留器の段塔 (`still column`) とその内側で呼ばれる石灰の溶解 (`lime::solve_tanks`) が全体の 90〜99%** を占める。

| 項目 | R1：既定 2 段<br>(640.83 ms/日) | R2：充填塔 4m/4m (15 段)<br>(3,596.72 ms/日) | R3d：充填塔 4m + 予熱器 5 段<br>(9,143.20 ms/日) | 構造的な原因 |
|---|---:|---:|---:|---|
| **全体 (`advance_day`)** | **640.83 ms/日 (100%)** | **3,596.72 ms/日 (100%)** | **9,143.20 ms/日 (100%)** | `refresh_brine_batches` が毎日フローシートを再 solve |
| **蒸留器の段塔 (`still column` 全体)** | **577.15 ms/日 (90.1%)**<br>(4.0 回/日) | **3,530.38 ms/日 (98.2%)**<br>(4.0 回/日) | **9,073.50 ms/日 (99.2%)**<br>(20.0 回/日) | R3d では各 tear 反復で `LimestoneCharge::preheat_with_lime_ratio` が 4 回 + `AmmoniaRecovery` が 1 回の計 5 回 × 4 tear = 20 回/日 `solve_column` を呼ぶ |
| 　├ **石灰の溶解 (`lime::solve_tanks`)** | **569.09 ms/日 (88.8%)**<br>(184.0 回/日) | **3,271.91 ms/日 (91.0%)**<br>(1,056.0 回/日) | **7,952.34 ms/日 (87.0%)**<br>(2,608.2 回/日) | `solve_at_g_bot` の内側 Newton 反復ごとに毎回 `solve_dissolution` が `lime::solve_tanks` を 2 回 (`init_out` と `exact`) 呼び出す |
| 　└ **段塔の気液平衡・ヤコビアン・Thomas 法** | **8.07 ms/日 (1.3%)** | **258.47 ms/日 (7.2%)**<br>(外側 101 回・内側 512 回/日) | **1,121.16 ms/日 (12.3%)**<br>(外側 270 回・内側 1,197 回/日) | 20 段×4 変数のブロック三重対角ヤコビアン (数値微分 9 回/Newton) と `vapor_liquid_equilibrium` (46,660 回/日) |
| **鹹水の平衡 (`brine::equilibrate`)** | **25.73 ms/日 (4.0%)**<br>(8.0 回/日) | **26.07 ms/日 (0.7%)**<br>(8.0 回/日) | **26.27 ms/日 (0.3%)**<br>(8.0 回/日) | 精製 4 回 + 炭酸化塔 4 回（うち `missing_interactions` が約 14.4 ms） |
| **設定 TOML 再解析 (`bundled()`)** | **13.10 ms/日 (2.0%)** | **13.15 ms/日 (0.4%)** | **13.18 ms/日 (0.1%)** | 毎日 3 回 TOML 再解析 |
| **環境 (`Environment::advance_day`)** | **10.71 ms/日 (1.7%)** | **10.89 ms/日 (0.3%)** | **10.89 ms/日 (0.1%)** | M13 環境更新 |

### 2.4 製塩所（SALT1）および過飽和湖（地域 6）の計算内訳

| ケース / 処理 | 時間 | 内訳と原因 |
|---|---:|---|
| **地域 1 製塩所の建設・計画計算 (`evaluate_saltworks` 1 回)** | **151.12 ms/回** | 9 固相 `brine::equilibrate` を **204 回**呼び出し（148.55 ms、98.3%）。そのうち `Pitzer::missing_interactions` が **58.35 ms (38.6%)**、`solve_phases` が **73.32 ms (48.5%)**。 |
| **地域 1 製塩所の日次運転 (`advance_day`)** | **17.09 ms/日** | `refresh_saltworks_batches` は `RECIPE_TOLERANCE = 0.01`（1%）を採用しているため、湖の微小変動では再 solve しない（`evaluate_saltworks` 0 回/日）。時間の内訳は環境 10.6 ms + `EconomyConfig::bundled()` 4.3 ms。 |
| **地域 6（過飽和湖 `I = 20.5 > 11.5 mol/kg`）の日次取水 (`procure` → `lake_brine_view`)** | **66.36 ms/日**<br>(取水ポート 1 口あたり) | 地域 6 の製塩所やソーダ工場が毎日湖から鹹水を調達するたび、`procure` 内の `lake_brine_view(region)` がキャッシュなしで毎回 `partition_supersaturated_brine`（9 固相 `brine::equilibrate` の二分探索）を実行している。 |
| **地域 6 製塩所の建設・計画計算 (`evaluate_saltworks` 1 回)** | **4,664.54 ms/回** | 境界分配後の鹹水がすでに `I = 11.5 = I_cut` であるため、Stage 2 の `evaporate_stage` が全 200 リサイクル反復で毎回 24 段の二分探索に入り、9 固相 `brine::equilibrate` を **5,686 回**呼び出している（水除去量は毎回 0 に収束）。 |

---

## 3. どの変更で増えたか（PERF2 以降のコミット遡及計測）

`/dev/shm` に隔離した作業ツリーと `CARGO_TARGET_DIR` を用い、PERF2 (`db2f8ff`) から R3d (`19c629e`) までの主要 17 コミットで `regional_day`（引数 `1` と `10`、各 3 回の中央値）および物理回収ベンチマークを遡及計測した。

### 3.1 `regional_day`（1 基・10 基）のコミット別推移

| 順序 | タスク / マージ | コミット | 1 基 中央値 (ms/日) | 1 基 3 回計測値 (ms/日) | 10 基 中央値 (ms/日) | 10 基 3 回計測値 (ms/日) | 差分 (1 基 / 10 基) と原因 |
|---:|---|---|---:|---|---:|---|---|
| 1 | **PERF2** | `db2f8ff` | **14.057** | 14.06, 14.23, 12.22 | **41.951** | 43.60, 40.43, 41.95 | PERF2 完了時点の基準（この時点では工場は純 NaCl を消費し、日次のフローシート再 solve は 0 回） |
| 2 | **W4** | `8d02d1c` | **9.723** | 9.93, 9.48, 9.72 | **12.607** | 11.59, 12.74, 12.61 | **−4.3 ms / −29.3 ms**：`AuditCache` と帳簿 `Arc` CoW により 10 基でも 12.6 ms/日へ大幅短縮 |
| 3 | **Pre-PROC4** | `00f4812` | **10.546** | 10.55, 11.47, 10.37 | **13.100** | 13.10, 13.54, 12.62 | R1〜R3c・PROC1〜3・CH1・MINE1 マージ後。建設時のみ solve のため日次速度は維持 |
| 4 | **PROC4** | `b8736b0` | **12.439** | 10.36, 12.44, 13.06 | **14.656** | 14.66, 15.08, 13.88 | 石灰乳消和・溶解 2 槽モデル追加。建設時のみ solve のため日次への影響は軽微 |
| 5 | **PROC5a** | `174acbe` | **10.773** | 10.54, 10.77, 11.08 | **12.914** | 13.68, 12.77, 12.91 | 設計文書のみ |
| 6 | **PROC5b** | `839765b` | **135.858** | 135.12, 135.89, 135.86 | **161.295** | 161.74, 161.30, 156.07 | **+125.1 ms / +148.4 ms（最大の増加）**：`refresh_brine_batches` 追加。湖の微小な日次組成変化（`~1e-6`）が丸め閾値（`~1.3e-10`）を毎日超え、**毎日フローシートを再 solve** するようになった |
| 7 | **PROC5b.1 (流量)** | `8061b5f` | **140.036** | 134.57, 140.04, 153.89 | **160.766** | 165.61, 156.82, 160.77 | 精製設備流量設計 |
| 8 | **PROC5b.1 (merge)** | `aa154a2` | **136.398** | 136.40, 134.32, 136.40 | **159.464** | 159.83, 158.13, 159.46 | 直火濃縮・`lot_overshoots_residual` 電荷反転防止ガード追加 |
| 9 | **PROC5c** | `2070070` | **137.036** | 140.06, 137.04, 135.20 | **159.395** | 159.30, 159.39, 159.99 | UI 画面追加 |
| 10 | **LOC2** | `16af51e` | **137.085** | 137.08, 136.82, 137.12 | **158.683** | 160.10, 158.68, 158.44 | 分析値からの精製見積り（日次ループへの影響なし） |
| 11 | **SALT1b-1/2** | `5e8b516` | **142.152** | 145.53, 137.93, 142.15 | **161.908** | 159.86, 161.91, 163.94 | **+5.1 ms / +3.2 ms**：`refresh_saltworks_batches` が製塩所 0 基でも毎回 `EconomyConfig::bundled()` を呼ぶ |
| 12 | **SALT1b-3** | `bc6d121` | **145.434** | 145.43, 142.92, 145.57 | **165.519** | 168.08, 165.52, 165.18 | **+3.3 ms / +3.6 ms**：`refresh_salt_feeds` が硫酸法 0 基でも `refresh_existing_brine_templates(&[])` → `EconomyConfig::bundled()` を呼ぶ |
| 13 | **SALT1b-4** | `b8e0cda` | **144.064** | 144.06, 147.26, 143.06 | **166.884** | 165.87, 166.88, 171.50 | 在来塩価格 |
| 14 | **SALT1c.1** | `fc09b61` | **145.770** | 148.29, 143.32, 145.77 | **165.864** | 169.96, 165.86, 165.04 | 製塩所画面 |
| 15 | **BAL7b-1** | `4ea7ee6` | **144.951** | 144.33, 147.14, 144.95 | **167.253** | 167.24, 167.25, 167.74 | `reagent_prices` 追加（`EconomyConfig::bundled()` 内の `ElementTable::builtin()` 呼び出し回数が増加） |
| 16 | **BAL7** | `c7452cb` | **147.975** | 148.84, 147.98, 146.50 | **172.900** | 174.01, 172.90, 168.43 | **+2.2〜7.0 ms**：価格改定・フィクスチャ更新 |
| 17 | **R3d (HEAD)** | `19c629e` | **146.373** | 146.37, 144.53, 147.19 | **171.020** | 173.14, 171.02, 168.84 | `regional_day` はスカラー回収のため R3d 段塔は呼ばれない（物理回収での影響は 3.2 参照） |

### 3.2 物理回収（`ammonia_recovery_conditions = Some(...)`）におけるコミット別推移

`regional_day` では見えない **PROC4・PROC5b・R3d の複合効果**（`bal5_play` 等で顕在化した減速）を同じコミット列で計測した結果は以下の通り。

| コミット | R1 (既定 2 段)<br>日次 (建設時) | R2 (充填塔 4m/4m)<br>日次 (建設時) | R3d (充填塔 4m + 予熱器 5 段)<br>日次 (建設時) | 何が起きたか |
|---|---:|---:|---:|---|
| **Pre-PROC4 (`00f4812`)** | **11.16 ms/日**<br>(建設 60.5 ms) | **12.00 ms/日**<br>(建設 60.7 ms) | **13.70 ms/日**<br>(建設 72.4 ms) | 建設時のみ solve し、日次運転はキャッシュされた `SolvedSodaProcess` を使用 |
| **PROC4 (`b8736b0`)** | **9.40 ms/日**<br>(建設 71.1 ms) | **8.55 ms/日**<br>(建設 69.5 ms) | **8.84 ms/日**<br>(建設 80.0 ms) | `lime::solve_tanks` が追加されたが、R3c 段塔の外で 1 回呼ばれるだけで、かつ建設時のみ solve |
| **PROC5b (`839765b`)** | **251.18 ms/日**<br>(建設 631.2 ms) | **252.55 ms/日**<br>(建設 590.7 ms) | **308.48 ms/日**<br>(建設 733.6 ms) | **第 1 段のジャンプ (約 25〜35 倍)**：`refresh_brine_batches` により毎日フローシートが再 solve されるようになった |
| **BAL7 (`c7452cb`)** | **255.10 ms/日**<br>(建設 582.3 ms) | **254.61 ms/日**<br>(建設 577.1 ms) | **321.41 ms/日**<br>(建設 743.1 ms) | R3d マージ直前の `main` |
| **R3d / HEAD (`19c629e`)** | **641.27 ms/日**<br>(建設 1,262.9 ms) | **3,642.79 ms/日**<br>(建設 7,185.6 ms) | **9,222.14 ms/日**<br>(建設 18,368.4 ms) | **第 2 段のジャンプ (R2 で 14 倍、R3d で 29 倍)**：R3d の向流段塔（外側 secant × 内側 Newton）が各 Newton 反復で PROC4 の `lime::solve_tanks` を 2 回ずつ呼び出し、それが PROC5b の「毎日再 solve」と掛け算になった |

---

## 4. 高速化の案（結果が変わらない案 vs 結果が変わる案）

高速化の案を **「分類 1：結果が変わらない（ビットまで同じ・既存テスト/凍結 fixture 完全一致）」** と **「分類 2：結果が変わる（近似・再計算頻度の見直し）」** に厳密に分け、効果の見込みと危険（決定論・保存則）を整理する。

---

### 4.1 分類 1：結果が変わらない案（ビットまで同じ）

| ID | 案の名称と対象箇所 | 内容 | 効く大きさの見込み | 危険（決定論・保存則） |
|---|---|---|---|---|
| **1-A** | **`PitzerDatabase::missing_interactions` の活動度反復ループ外への移動と `PitzerDatabase::evaluate` の高速化**<br>(`chemifacta-core/src/brine.rs`, `pitzer.rs`) | ① `brine::equilibrate` の活動度反復ループ（1 solve あたり約 50〜60 回）で毎回 `PitzerDatabase::evaluate` が `missing_interactions(&m, &requested)` を呼んでいるが、戻り値の `missing` は毎回上書きされ**最後の 1 回しか `warnings` に使われない**。活動度ループ中は `missing_interactions` を呼ばず、収束後（または最終回）に 1 回だけ計算する。<br>② `PitzerDatabase::evaluate` のパラメータ走査で、ゼロ濃度ペア (`m[i] == 0.0 \|\| m[j] == 0.0`) のときに `parameter.coefficients.evaluate(temperature)` や `.exp()` を計算しないよう先に `m` の非ゼロ判定を行う（加算順序は一切変えない）。 | ・`brine::equilibrate` 1 回あたり **42〜48% 短縮**（ほぼ半減）<br>・`regional_day 1`：**約 −62〜65 ms/日**（148 ms → 約 85 ms/日）<br>・6 地域並列：**約 −240〜250 ms/日**（664 ms → 約 420 ms/日）<br>・製塩所 `evaluate_saltworks`：**約 −58 ms/回**（151 ms → 約 93 ms/回） | **危険なし**。浮動小数点の加算順序・収束判定・最終 `warnings` がすべてビット単位で完全一致する。 |
| **1-B** | **`EconomyConfig::bundled()` と `ElementTable::builtin()` の `OnceLock` 共有および空リスト時の早期リターン**<br>(`chemifacta-economy/src/config.rs`, `regional/{brine,salt}.rs`, `chemifacta-core/src/element.rs`) | ① `ProcessModel`・`Costs`・`CapacitySettings` と同様に、不変の同梱 TOML である `EconomyConfig::bundled()` と `ElementTable::builtin()` を `OnceLock` で共有し、毎回の TOML 再パースをなくす。<br>② `refresh_existing_brine_templates` と `refresh_saltworks_batches` で対象工場リストが空 (`ids.is_empty()`) のときは先頭で `Ok(())` を返す。 | ・1 地域あたり **約 −13.1 ms/日**<br>・6 地域惑星で **約 −78 ms/日**（SALT1b・BAL7 で増えたオーバーヘッドが完全に消滅） | **危険なし**。不変の同梱 TOML からの構造体生成をキャッシュするのみで、結果はビット完全一致。 |
| **1-C** | **`refresh_existing_brine_templates` の同一工場 4 回呼び出し排除と `SodaSettings::solve_with` キャッシュキーの軽量化**<br>(`chemifacta-economy/src/regional/{brine,capacity}.rs`, `chemifacta-process/src/soda.rs`) | ① `refresh_existing_brine_templates` で変更があった工場 1 基につき `old.solved()`・`evaluate_scaled`・`crew_scaled`（`factor != 1.0` 時）・キャッシュクリア後の `factory.process()` で `SodaSettings::solve_with` が最大 4 回呼ばれているのを、1 回の solve 結果の受け渡しに整理する。<br>② `SodaSettings::solve_with` のキャッシュ照合で毎回 `model` 全体（元素表・Pitzer 表・熱力学表）を `format!("{:?}")` で巨大文字列化している（10 基で **11.6 ms/日**）のを、同梱モデルのポインタ/識別子または構造体直接比較 (`PartialEq`) に置き換える。 | ・`regional_day 10` で **約 −12〜15 ms/日**<br>・6 地域惑星（9〜18 基）で **約 −10〜20 ms/日** | **危険なし**。同じ入力に対する重複呼び出しと `Debug` 文字列化を省くだけで、結果はビット完全一致。 |
| **1-D** | **R3d 段塔 `solve_column` 内の PROC4 `lime::solve_tanks` 完全一致メモ化と `LimestoneCharge` → `AmmoniaRecovery` 間の段塔解の共有**<br>(`chemifacta-core/src/ammonia_recovery/{column,lime}.rs`, `ammonia_recovery.rs`) | ① `column.rs` の `solve_dissolution` が呼ぶ `lime::solve_tanks` は `(n, c, ca, ox, strong, solid_lime, t_d)` の 7 個の `f64`（＋不変の設定）の純粋関数である。特に予熱器なし (`np == 0`) や `t_d == spec.temperature_k` に張り付いている間、`init_out` (`d_g = 0`) の引数は外側・内側反復を通じて**毎回ビット単位で完全同一**（R2 では 1 solve 中 528 回同じ引数で呼ばれる）であり、`exact` も反復後半で同一ビット列が繰り返される。直近の入力ビット列 (`[u64; 7]`) をキーとする小規模メモを `solve_column` 内に持たせる。<br>② `LimestoneCharge::preheat_with_lime_ratio` が最終反復で解いた `(liquor, lime_milk, conditions)` の `ColumnOutput` をスレッドローカルの完全一致メモ（全入力の `to_bits()` 照合）に保持し、同じ tear 反復の直後に `AmmoniaRecovery::recover_with_lime_milk` が全く同じ入力で呼ばれたときに再利用する。<br>③ `lime::solve_tanks` 内で、粒径ビン不変量（`r0_m`, `surface_factor`, `n_particles`）をループ外で事前計算する（加算順序不変）。 | ・物理回収 `R1 (2 段)`：641 ms/日 → **約 80〜110 ms/日（約 6 倍高速化）**<br>・物理回収 `R2 (充填塔 4m)`：3,643 ms/日 → **約 450〜600 ms/日（約 6〜8 倍高速化）**<br>・物理回収 `R3d (充填塔 4m + 予熱器 5 段)`：9,222 ms/日 → **約 1,400〜1,800 ms/日（約 5〜6 倍高速化）** | **危険なし**。入力 `f64::to_bits()` が完全一致するときだけ同じ出力を返すため、丸め誤差の 1 ULP に至るまでビット完全一致。決定論・保存則に影響しない。 |
| **1-E** | **過飽和湖（地域 6）の `lake_brine` 境界分配の完全一致メモ化と、過飽和供給（`I >= I_cut`）時の `evaluate_saltworks` 二分探索スキップ**<br>(`chemifacta-economy/src/regional/salt.rs`, `chemifacta-process/src/saltworks.rs`) | ① `lake_brine(stock, temperature_k)` で湖の `Stock` と `temperature_k.to_bits()` が直前の計算と完全一致するとき、`partition_supersaturated_brine` の結果 `LakeBrine` をメモから返す。<br>② `saltworks.rs` の `evaporate_stage` で、入口イオン強度がすでに `target_ionic_strength` に達しており `remove_water_at(..., 0.0)` の時点で `ionic_strength >= target_ionic_strength` となる場合、水除去量上限 `0.0` が確定しているため 24 段の二分探索をスキップして `remove_water_at(..., 0.0)` を返す。 | ・地域 6 製塩所・工場の同日複数取水や定常時の取水：**66.4 ms/口 → 0.01 ms 以下**<br>・地域 6 製塩所の建設・計画計算 `evaluate_saltworks`：**4,664.5 ms → 約 55 ms（約 85 倍高速化）** | **危険なし**。二分探索が `[0.0, 0.0]` 区間で行き着く `remove_water_at(..., 0.0)` とビット単位で同じ結果になる。 |
| **1-F** | **複数地域の工場バッチ更新（`refresh_brine_batches` のフローシート求解）の地域間並列化**<br>(`chemifacta-planet/src/world.rs`, `chemifacta-economy/src/regional/brine.rs`) | 現在 `World::advance_day` は環境 (`Environment::advance_day`) のみを地域並列化しており、最も重い `begin_stage`（`refresh_brine_batches`）は地域 1〜6 を逐次で回している。`refresh_brine_batches` は地域ごとに完全に独立しており、`SodaSettings::solve_with` キャッシュもスレッドローカルまたは `Mutex` で安全に扱えるため、非 `wasm32` 環境では `std::thread::scope` で地域ごとに並列実行し、結果を地域番号順に回収する。 | ・6 地域惑星 (`measure_w1 3 6`) で、再 solve が走る日の壁時計時間を **約 1/2.5〜1/3 に短縮**（1-A〜1-C と併用で 664 ms → **約 110〜130 ms/日**、目標 ≤ 150 ms/日を達成） | **危険なし**。各地域の `RegionalIndustryState` と乱数/ID 生成は地域内に閉じており、結果を地域番号順に統合するため逐次実行（および `wasm32`）とビット単位で完全一致する（W4 の環境並列化と同じ設計）。 |

> **分類 1（ビット完全一致）だけをすべて適用した場合の見込み**：
> - `regional_day 1`：148.1 ms/日 → **約 65〜72 ms/日**（約 2.1 倍高速化。ただし毎日 1 回のフローシート再 solve が残るため、単体では目標 ≤ 20 ms/日には届かない）
> - `regional_day 10`：174.0 ms/日 → **約 78〜85 ms/日**（**目標 ≤ 100 ms/日を達成**）
> - 6 地域の惑星（並列）：664.1 ms/日 → **約 110〜130 ms/日**（**目標 ≤ 150 ms/日を達成**）
> - 物理回収 `R1 / R2 / R3d`：641 / 3,643 / 9,222 ms/日 → **約 90 / 500 / 1,500 ms/日**（5〜7 倍速くなるが、毎日再 solve するとまだ重い）

---

### 4.2 分類 2：結果が変わる案（近似・再計算頻度の見直し）

`regional_day 1` を目標の **≤ 20 ms/日（理想 10 ms/日）** に戻し、かつ物理回収（`R2`/`R3d`）の日常運転を **数百〜数千 ms/日 → 12 ms/日** に落とすには、「湖の組成が 1 日に `0.0001%`（`1e-6`）動いただけで毎日プラント全体の定常フローシートを解き直す」挙動（案 2-A）や、段塔・フローシートの反復仕様（案 2-B・2-C）を見直す必要がある。

| ID | 案の名称と対象箇所 | 内容 | 効く大きさの見込み | 結果の変化・危険（決定論・保存則） |
|---|---|---|---|---|
| **2-A** | **`refresh_brine_batches`（および `refresh_salt_feeds`）の日次再 solve 判定に相対許容幅 `BRINE_RECIPE_TOLERANCE` を導入**<br>(`chemifacta-economy/src/regional/brine.rs`) | **【最も効果が大きい本命案】**<br>現在 `refresh_brine_batches`（`brine.rs` 603 行）は、整数丸め幅 `rounding`（1.5 t の在庫に対して相対 `1.3e-10`）を超える変化をすべて `chemical_change = true` として**毎日**フローシート全体を再 solve している。<br>一方、SALT1b で実装された製塩所（`refresh_saltworks_batches`、`salt.rs` 1319 行）はすでに `RECIPE_TOLERANCE = 0.01`（1%）を採用しており、原塩・鹹水の組成変化が許容幅以内の日は前日のバッチテンプレートを維持する。<br>同様に `refresh_brine_batches` でも、主成分（NaCl 等）および不純物（Mg, Ca, SO₄ 等）の相対変化が許容幅 `BRINE_RECIPE_TOLERANCE`（候補：**`1e-3` (0.1%)**、**`1e-4` (0.01%)**、または製塩所と同じ **`1e-2` (1%)**）以内の日は `chemical_change = false` とする。<br>※ただし **`trace_shortage`（在庫不足で工場が止まるのを防ぐ検査）と `lot_overshoots_residual`（PROC5b.1 C1 の精製試薬過投入・電荷反転防止ガード）は毎日そのまま実行**し、抵触した日は直ちに再 solve する。 | **劇的な短縮（全ケースで目標達成）**：<br>定常日のフローシート再 solve が **0 回/日**（数十〜数百日に 1 回のみ）になり、分類 1 と合わせると：<br>・`regional_day 1`：148.1 ms → **約 11〜13 ms/日**（目標 ≤ 20 ms・理想 10 ms 達成）<br>・`regional_day 10`：174.0 ms → **約 22〜25 ms/日**（目標 ≤ 100 ms 達成）<br>・6 地域惑星（並列）：664.1 ms → **約 28〜35 ms/日**（目標 ≤ 150 ms 達成）<br>・**物理回収 `R1 / R2 / R3d` の定常日**：641〜9,222 ms/日 → **約 12〜14 ms/日（最大 700 倍高速化、`bal5_play rank days=360` が 9 時間超 → 数分へ）** | ・**保存則**：**1 µg も破らない**。工場が消費する `daily_stock` と生成する `outputs` はその時点のテンプレート解で完全に元素・電荷保存しており、湖から搬入された原塩との微量な差はすべて工場の入力ポート `f.feeds[raw].stock` に実在庫として蓄積・消費される（製塩所と同じ仕組み）。<br>・**決定論**：同じ初期状態と入力から完全に決定論的（セーブ・ロード前後でも `f.brine_composition` は保存されるため一致）。<br>・**既存テスト / 凍結 fixture への影響**：PERF1・PERF2・W4 の凍結 fixture は純 NaCl 工場のため影響ゼロ。PROC5b 以降の複数日テストで、毎日の微量な湖組成ドリフトへの追従タイミングが変わるため、数日後の在庫・資金が `0.01%` オーダーで変わる箇所があれば期待値更新が必要。 |
| **2-B** | **R3d 段塔 `solve_at_g_bot` の内側 Newton 反復における `lime::solve_tanks` 更新頻度の見直し**<br>(`chemifacta-core/src/ammonia_recovery/column.rs`) | 建設時や許容幅を超えた日など、実際に物理回収（R3d）を solve するときの高速化。<br>現在 `solve_at_g_bot` は内側 Newton 反復（1 回の外側 secant あたり 4〜8 回）の**毎回**先頭で `solve_dissolution` → `lime::solve_tanks` を解き直している。しかし溶解槽温度 `t_d` はほぼ常に `spec.temperature_k` に張り付いており、内側 Newton 反復の後半では `d_g` や液組成の変化に対する `consumed_lime` の変化は極めて小さい。<br>各外側 secant 評価の初回（および液組成・`d_g` が相対 `1e-5` 以上動いた回）のみ `lime::solve_tanks` を解き直し、微小変化の Newton ステップでは直前の `consumed_lime` を固定して `eval_with_consumed` を解く。 | 建設時・再 solve 日の物理回収（R2 / R3d）が **約 15〜25 倍高速化**：<br>・`R2 (充填塔 4m)` の 1 solve：3,600 ms → **約 150〜220 ms**<br>・`R3d (充填塔 4m + 予熱器 5 段)` の 1 solve：9,200 ms → **約 400〜600 ms** | ・**保存則**：最終段で `eval_with_consumed` と境界調整を通るため、元素・質量・電荷・エネルギー保存則は厳密に維持される。<br>・**結果の変化**：収束解の `consumed_lime` と NH₃ 回収率が相対 `1e-7`〜`1e-6` 程度変化する。 |
| **2-C** | **R3d 段塔の 20 段×4 変数ブロック三重対角ヤコビアンの解析微分または疎差分（Curtis–Powell–Reid 彩色）化**<br>(`chemifacta-core/src/ammonia_recovery/column.rs`) | ` lime::solve_tanks` を高速化した後に残る段塔本体（R3d で 1,121 ms/日）の高速化。<br>現在 `solve_at_g_bot` は各段 $j$ の 4 変数摂動ごとに全 $N$ 段の残差ベクトル全体 `evaluate_column(x)` を再計算している（1 Newton 反復で $1 + 8N$ 回の `vapor_liquid_equilibrium`）。しかし段 $j$ の変数は段 $j-1, j, j+1$ の残差にしか影響しない（ブロック三重対角）。段 $j$ の摂動時は段 $j$ のフラッシュ（`flash_stage`）1 回だけを再計算して段 $j-1, j, j+1$ の残差差分を組み立てる。 | 段塔本体のヤコビアン計算（VLE 呼び出し回数）が **約 3〜4 倍高速化**（R3d の段塔本体 1,121 ms → **約 300 ms**）。 | ・**保存則・決定論**：完全に維持。<br>・**結果の変化**：基本的には同じ偏微分を計算するが、連成項の打ち切り方や浮動小数点演算順序で Newton 軌跡が `1e-12` レベルで変わり得るため分類 2 とした（ほぼビット一致に近い）。 |
| **2-D** | **スカラー回収でも `anchor` 初期値がある場合は `fast_options` (`damping = 1.0`) で先に求解を試みる**<br>(`chemifacta-process/src/soda.rs`) | `SodaSettings::solve_with`（`soda.rs` 1506 行）では現在、物理回収（`physical == true`）のときだけ `fast_options` (`damping = 1.0`、4 反復で収束) を使い、スカラー回収では常に `damping = 0.35`（18 反復）を使っている。スカラー回収でも `anchor` 初期値から `damping = 1.0` で収束すれば tear 反復が **18 回 → 4 回（4.5 倍高速化）** になる。<br>※ただし「前日の工場の解を翌日の初期値に引き継ぐ」方式は、途中でセーブ・ロードしたときに初期値が変わって決定論を損なう恐れがあるため採用せず、純粋関数である `anchor` からの `damping = 1.0` に限定する。 | スカラー回収の 1 回のフローシート solve が **約 4.5 倍高速化**（1-A と併用すると 1 solve が 120 ms → **約 15 ms**）。<br>再 solve が起きた日でも `regional_day 1` が **約 25〜28 ms/日** で完了する。 | ・**保存則・決定論**：`anchor` は設定のみの純粋関数なのでセーブ・ロードを含め完全に決定論的。保存則も収束条件 `1e-10` 内で完全維持。<br>・**結果の変化**：`soda.rs` 1506 行のコメントにある通り、`damping = 0.35` と `1.0` では収束点（許容差 `1e-10` 内）が `1e-11` 程度異なり、整数 µg 丸めの境界にある既存の凍結テスト（`tests/all/`）で **1 µg** 変わる箇所が出る可能性がある。 |

---

## 5. まとめと PERF3b に向けた推奨・決定事項

### 5.1 推奨する組み合わせと達成見込み

| 段階 | 実施する案 | `regional_day 1`<br>(目標 ≤ 20 ms) | `regional_day 10`<br>(目標 ≤ 100 ms) | 6 地域惑星・並列<br>(目標 ≤ 150 ms) | 物理回収 R2 / R3d 定常日<br>(現在 3,643 / 9,222 ms) | 物理回収 R2 / R3d 初回 solve<br>(現在 7,186 / 18,368 ms) |
|---|---|---:|---:|---:|---:|---:|
| **現在 (HEAD `19c629e`)** | — | 148.1 ms | 174.0 ms | 664.1 ms | 3,643 / 9,222 ms | 7,186 / 18,368 ms |
| **案 1 のみ (ビット完全一致)** | **1-A + 1-B + 1-C + 1-D + 1-E + 1-F** | 約 68 ms | **約 80 ms** | **約 120 ms** | 約 500 / 1,500 ms | 約 1,000 / 3,000 ms |
| **案 1 + 案 2-A (本命)** | 上記 + **2-A (`BRINE_RECIPE_TOLERANCE`)** | **約 11〜13 ms** | **約 23〜25 ms** | **約 28〜35 ms** | **約 12〜14 ms** | 約 1,000 / 3,000 ms |
| **案 1 + 案 2-A + 2-B + 2-C** | 上記 + **段塔 `lime` 更新見直し・局所ヤコビアン** | **約 11〜13 ms** | **約 23〜25 ms** | **約 28〜35 ms** | **約 12〜14 ms** | **約 250 / 600 ms** |

### 5.2 決定を仰ぎたい事項（PERF3b の実装範囲）

1. **分類 1（ビットまで結果が同じ案：1-A, 1-B, 1-C, 1-D, 1-E, 1-F）の実装**：
   - いずれも既存の保存則・決定論・凍結テスト出力を 1 ビットも変えずに大幅な高速化が得られるため、PERF3b で全て実施してよいか。
2. **案 2-A（`refresh_brine_batches` の日次再 solve 判定への相対許容幅 `BRINE_RECIPE_TOLERANCE` の導入）の採否と許容幅**：
   - 製塩所（`refresh_saltworks_batches` の `RECIPE_TOLERANCE = 0.01`）と同様に、原塩・鹹水組成の相対変化が許容幅以内の日は前日のテンプレートを維持する（ただし `trace_shortage` と PROC5b.1 C1 の `lot_overshoots_residual` 電荷反転ガードは毎日検査する）方針を採ってよいか。
   - 採る場合の許容幅は、製塩所と揃えた **`1e-2`（1%）**、より厳しい **`1e-3`（0.1%）**、あるいは **`1e-4`（0.01%）** のどれにするか（湖の日次変動は `~1e-6` なので、どれを選んでも定常日の不要な毎日再 solve は解消し、保存則は 1 µg も破らない）。
3. **案 2-B・2-C（物理回収 R3d 段塔の初回/再 solve 時の高速化）および案 2-D（スカラー回収の `damping = 1.0`）の採否**：
   - 物理回収の建設時・再 solve 時も高速化するため、段塔の局所ヤコビアン化（2-C）や `lime::solve_tanks` の内側 Newton 反復での更新頻度見直し（2-B）も PERF3b に含めるか。
   - 案 2-D（スカラー回収の `damping = 1.0`）は既存凍結テストで 1 µg の丸め差が出るリスクがあるため見送り、1-A + 2-A で目標（`regional_day 1` 約 12 ms/日 ≤ 20 ms/日）を達成する方針でよいか。
