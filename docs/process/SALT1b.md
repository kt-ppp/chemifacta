# SALT1b-1 — 製塩工程モデル・地域 6 固液分配 実装記録

- **作業段階**: `SALT1b-1`（`core`・`process` クレートのモデル実装と単体/統合試験。`Environment`・経済・`Godot` への接続は `SALT1b-2` / `SALT1c` で扱う）
- **参照設計・決定**:
  - [SALT1a 調査・決定記録](SALT1a.md)（特に 4.1 節 コーディネーター決定）
  - [製塩全体設計 docs/design/salt1-salt-works.md](../design/salt1-salt-works.md)
  - [M6 塩湖課題設計 docs/design/m6-salt-lake.md](../design/m6-salt-lake.md)
  - [M7 プロセス基礎](M7.md)・[PROC5a](PROC5a.md)・[PROC5b](PROC5b.md)
  - [BAL6 出典記録](../economy/BAL6-sources.md)・[試験方針](../godot/TESTING.md)

---

## 1. 実装の概要と既存互換

| 項目 | 内容 | 対象ファイル |
|---|---|---|
| 地域 6・過飽和鹹水の固液分配 | `partition_supersaturated_brine`、`dissolve_evaporite_solids`、`pack_evaporite_bookkeeping_solids`、共有境界定数 `BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG = 11.5`、`EVAPORATION_SOLIDS`（9 固相） | [brine_partition.rs](../../crates/chemifacta-core/src/brine_partition.rs), [brine.rs](../../crates/chemifacta-core/src/brine.rs) |
| 任意の M3a 平衡オプション窓口 | `ProcessModel::equilibrate_with_options`（`water_activity`, `ionic_strength_mol_per_kg`, `saturation_indices` を返す） | [model.rs](../../crates/chemifacta-process/src/model.rs) |
| 湿塩を含む純度・水分検査 | `salt_assay_with_moisture` / `MoistureSaltAssay`（既存 `salt_assay` は無変更のまま、自由水 `H2O(l)` 分離後の M6 乾物基準と湿基準双方を算出） | [assay.rs](../../crates/chemifacta-process/src/assay.rs) |
| 統一製塩プロセス（Lab/Pilot/Industry 共通） | `SaltworksSettings`, `SaltworksClimate`, `SaltworksResult`, `evaluate_saltworks`, `preconcentration_before_halite`, `trace_evaporation_sequence` | [saltworks.rs](../../crates/chemifacta-process/src/saltworks.rs), [salt.rs](../../crates/chemifacta-process/src/salt.rs) |
| 既存 M7 互換維持 | 既存の `SaltSettings::flowsheet`、`ProcessModel::equilibrate`、`salt_assay`、および既存 fixture は一切変更せずバイト一致を維持 | [salt.rs](../../crates/chemifacta-process/src/salt.rs), [process.rs](../../crates/chemifacta-process/tests/all/process.rs) |

---

## 2. 物理・化学モデルと式

### 2.1 製塩フロー（全スケール共通）

`evaluate_saltworks`（[saltworks.rs](../../crates/chemifacta-process/src/saltworks.rs)）は `Scale::Lab`・`Scale::Pilot`・`Scale::Industry` で**同一の平衡・物質収支・エネルギー式**を用い、研究フラグによる効率や純度の上乗せを持たない。

1. **原料取込とイオン化**: `dissolve_evaporite_solids` により中性溶質・固相塩を M3a 水溶液イオン＋`H2O(l)` へ元素・電荷保存で展開。
2. **第 1 段 前濃縮＋石膏分離（`preconcentration_water_removal_fraction`）**: 設定値 `f_pre`（自動設定時は `preconcentration_before_halite` によるハライト析出直前率）を目標に、まず希薄側から天日池予算（`solar_fraction`）を割り当て、残りを釜で蒸発させる。平衡後の析出固相（`gypsum`/`anhydrite`/`calcite` 等）を `gypsum_sludge` として分離。
3. **第 2 段 晶析＋母液再循環（`crystallization_water_removal_fraction`, `bittern_purge_fraction`）**: 清澄液と再循環母液の混合液に対し `f_cryst` の水分除去を目標に天日残余予算→釜で濃縮する。分離された母液から固相に付着する母液割合 `retained_liquor_fraction` ($\alpha$) を差し引いた自由母液のうち、`bittern_purge_fraction` ($p$) を `bittern` として排出し、$(1 - p)$ を混合器へ戻す。
4. **M3a 境界での停止とパージ強制境界**:
   - 有効相は既存の 9 固相 `EVAPORATION_SOLIDS`（`halite`, `sylvite`, `gypsum`, `anhydrite`, `epsomite`, `carnallite`, `mirabilite`, `thenardite`, `calcite`）、許容温度 `273.15..=373.15 K`、Pitzer 上限手前の単一定数 **`I_cut = 11.5 mol/kg H2O`**（`BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG`、1 箇所のみ定義）。
   - 蒸発中に `I > I_cut`、総質量モル濃度限界、あるいは水和物による溶媒水不足に達した場合、手前で二分探索により蒸発を停止し、残液をにがりパージ境界として返して警告を付す（**水和物遷移等で `I` が不連続に跳ぶ組成では `I <= 11.5` 側の直前安定点 `I ~ 9.8..10.2` で停止する**）。
   - `bittern_purge_fraction = 0` かつ `retained_liquor_fraction = 0` で非晶出成分（Mg 等）が `I_cut` に達し定常閉塞できない場合も、収支を破綻させず残余母液を強制にがりパージ境界（`forced_bittern_purge_boundary = true`）として排出・警告する。
5. **第 4 段 洗浄（`wash_water_per_solid_mass`）**: 晶析固相質量あたり `wash_water_per_solid_mass` の洗浄水を混合し、ケーキ付着液質量を維持した割合 `m_ret / (m_ret + m_wash)` で固液再分配する（`wash = 0` で連続的に無操作と一致し、任意の `wash` で元素・電荷・エネルギーが保存する）。
6. **第 5 段 乾燥（`drying_fraction`）**: 残存自由水 `H2O(l)` の割合 `drying_fraction` を `pan_temperature_k` で蒸発（`dryer_vapor`・`dryer_fuel`）。`drying_fraction == 1.0` のときのみ、結晶付着液由来の微量加水分解種（`MgOH+`, `HSO4-`, `MgCO3(aq)`）を乾燥水蒸発方向へ戻した上で、既存 `Phase::Solid` 鉱物を保ったまま残余水性イオンを無水帳簿固相（`pack_evaporite_bookkeeping_solids`）へ変換する。

### 2.2 天日蒸発と所要塩田面積 `A_pond` `[簡略化・暫定]`

```text
e(a_w) = max(a_w * E - P, 0)          [mm / year]
e_m_s  = e(a_w) * 0.001 / (365 * 86400) [m / s]
dA     = (dW / rho_w) / e_m_s          [m^2]
```

- `a_w` は各温度・各濃度段階の M3a Pitzer 計算から得る水の活量、`E`・`P` は気候データ（`annual_evaporation_mm`, `annual_precipitation_mm`）、年秒数は `data/economy/config.toml` の `days_per_year = 365`（`31,536,000 s/yr`）、`rho_w = 1000 kg/m^3`（[parameters.toml](../../data/process/parameters.toml)）。
- 蒸発区間の進行に伴う `a_w` 低下と塩類析出を 12 点台形則で積分して `pond_area_m2` を算出する。区間のいずれかで `e <= 0`（例: 地域 5 あるいは高塩分で `a_w <= P/E`）に達した場合は、その時点で天日蒸発を停止（`solar_stalled = true` + 警告）する。

### 2.3 過飽和湖水の固液分配（地域 6 向け）

`partition_supersaturated_brine`（[brine_partition.rs](../../crates/chemifacta-core/src/brine_partition.rs)）は与えられた湖水在庫（`H2O(l)`＋溶質・固相）について：

1. 全溶解量 `k = 1.0` が `EVAPORATION_SOLIDS` 9 相の下で `I <= I_cut (11.5 mol/kg)` かつ M3a 収束するなら、そのまま `liquid` + `equilibrated_solids` へ分離（帳簿固相なし）。
2. `k = 1.0` が上限を超える場合は、溶質量率 `k in [0, 1]` について 54 段の決定的二分探索を行い、M3a が `I <= 11.5 mol/kg` で解ける最大比率 `k*` の `liquid`（飽和母液）および `equilibrated_solids`（M3a 9 固相）を求める。
3. 残余溶質 `(1 - k*)` は元素・電荷を厳密保存する無水塩ペア（`CaCO3 -> MgCO3 -> Na2CO3 -> K2CO3 -> CaSO4 -> MgSO4 -> Na2SO4 -> K2SO4 -> KCl -> MgCl2 -> CaCl2 -> NaCl` 等の決定論的配列）で `bookkeeping_solids` に詰める。
4. 出力には **`[簡略化] 帳簿上の固相（鉱物種の同定ではない、水和物相の追加は SALT1d）`** の警告を必ず付与する。再度水を加える際は `dissolve_evaporite_solids` により `k*` 固相・帳簿固相とも同一の水溶液イオン（＋水和結晶水）へ戻る。

---

## 3. パラメータ・既定値と出典一覧

史料・実測値の再現ではなく検証済みのモデル規則と整合するため、史料値（製塩収率等）に合わせた係数調整は一切行っていない。

| 項目・定数 | 値・式 | 状態 | 出典・根拠 |
|---|---|---|---|
| Pitzer 蒸発上限 `I_cut` (`BRINE_IONIC_STRENGTH_CUTOFF_MOL_PER_KG`) | `11.5 mol/kg H2O` | `[暫定・境界値]` | PHREEQC/Harvie–Møller–Weare (1984) `I <= 12.0` に対する安全余裕境界（[SALT1a.md](SALT1a.md) 4.1 節、1 箇所定数共有） |
| M3a 有効固相 `EVAPORATION_SOLIDS` | 9 固相 | `[確認済みデータ]` | [brine-equilibria.toml](../../data/brine-equilibria.toml) / M6 [m6-salt-lake.md](../design/m6-salt-lake.md)（`halite, sylvite, gypsum, anhydrite, epsomite, carnallite, mirabilite, thenardite, calcite`） |
| 釜の熱効率 `DEFAULT_PAN_THERMAL_EFFICIENCY` | `0.70` | `[暫定]` | 19 世紀開放製塩釜の熱効率代表幅 0.55–0.75（Lunge / Ullmann、[SALT1a.md](SALT1a.md) 2.2 節）に対するコーディネーター承認値 |
| 釜の操作温度 `DEFAULT_PAN_TEMPERATURE_K` | `348.15 K` (75 °C) | `[暫定]` | 大気圧開放釜の濃縮温度。M3a Pitzer 保証上限 `373.15 K` 内（コーディネーター承認値） |
| **在来の塩（既定供給）** | `solar_fraction = 0.0`（釜のみ）、`f_pre = preconcentration_before_halite`、`f_cryst = 0.85`、`purge = 1.0`、`retained = 0.10`、`wash = 0.0`、`dry = 0.0` | `[暫定]` | 世界観（「湖の鹹水を煮詰めた苦くて湿りやすい塩」）とコーディネーター回答に基づく全地域統一既定条件。`0.85` は低 Mg 鹹水回収と高 Mg `I_cut` 停止の両立を見る代表濃縮率 |
| 改良参照条件 (`improved_for`) | `purge = 0.25`, `retained = 0.03`, `wash = 0.25`, `dry = 1.0` | `[暫定]` | 遠心/微細水切り・置換洗浄・火入れ乾燥の比較用操作例 |
| 天日蒸発則 `e(a_w)` | `max(a_w * E - P, 0)` | `[簡略化・暫定]` | 相対湿度データ新設なしでの蒸気圧降下一次近似（[SALT1a.md](SALT1a.md) 4.1 節）。気候 `E, P` は [planet.toml](../../data/planet/planet.toml)・[region.toml](../../data/world/region.toml) |
| 暦年・物性・燃料 | `365 days/yr`, `Cp = 4180 J/(kg K)`, `L = 2.442 MJ/kg`, `rho_w = 1000 kg/m^3`, 石炭 LHV `25.8 MJ/kg` | `[既存モデル定数]` | [config.toml](../../data/economy/config.toml), [parameters.toml](../../data/process/parameters.toml)（M7 カロリック近似） |
| 地域 1〜3・6 原料塩組成（試験基準） | R2: `seawater.toml`; R1/R3/R6: `planet.toml`＋`generation.rs` 風化式 / seed 8141 | `[シナリオ設定]` | [seawater.toml](../../data/world/seawater.toml) (Millero et al. 2008), [generation.rs](../../crates/chemifacta-world/src/generation.rs) |

---

## 4. 検証結果と出力表

### 4.1 地域 6（AridPlateau、`T = 284.15 K`）の固液分配試験

[brine_partition.rs](../../crates/chemifacta-core/tests/all/brine_partition.rs) により、2 シード（全在庫 1 kg `H2O` 基準）の決定論性、元素・電荷保存（`< 1e-10` 相対）、`I <= 11.5 mol/kg`、`dissolve_evaporite_solids` でのイオン完全復元、帳簿警告付与を確認した。

| シード | `k*` | 飽和母液 `I` `[mol/kg]` | `a_w` | 飽和母液質量 `[kg]` | M3a 固相質量 `[kg]` (内訳) | 帳簿固相 `[kg]` (`[簡略化]`) |
|---|---|---|---|---|---|---|
| `8141` (`NaCl 7864.1, MgCl2 1387.8, CaCl2 385.5, Na2SO4 2235.9 g`) | `0.129334` | `10.6743` | `0.7088` | `1.3253` | `1.2103` (`halite` 1.0203, `gypsum` 0.0768, `mirabilite` 0.0605, `epsomite` 0.0528) | `10.3377` (`NaCl` 8.4489, `MgSO4` 1.2856, `CaSO4` 0.4117, `MgCl2` 0.1914) |
| `1128809805` (`NaCl 4722.6, MgCl2 719.6, CaCl2 224.9, Na2SO4 1304.3 g`) | `0.240355` | `10.6743` | `0.7088` | `1.2771` | `1.3985` (`halite` 1.1445, `mirabilite` 0.1198, `gypsum` 0.0833, `epsomite` 0.0509) | `5.2958` (`NaCl` 4.4028, `MgSO4` 0.6543, `CaSO4` 0.2096, `MgCl2` 0.0291) |

### 4.2 地域 1〜3・6 組成での製塩シミュレーション結果（供給 `H2O = 1.0 kg/s` 基準、燃料: 石炭）

[saltworks.rs](../../crates/chemifacta-process/tests/all/saltworks.rs) による実行結果（全行 `Balance::closes(1e-8, 1e-8)` 成立）。

| 地域・原料条件 | 運転条件 | `f_pre` | 製品量 `[kg/s]` | 乾物 NaCl 純度 `[%]` | 自由水分 `[%]` | 分離石膏等 `[kg/s]` | にがり排出 `[kg/s]` | 総蒸発水 `[kg/s]` | 所要塩田面積 `A_pond` `[m^2]` | 燃料(石炭) `[kg/s]` | 終液 `I` `[mol/kg]` |
|---|---|---|---|---|---|---|---|---|---|---|---|
| R1 塩湖盆地 (`E=1250, P=280, T=292.15 K`) | Traditional | `0.7788` | `0.0642` | `95.61%` | `11.89%` | `0.01234` | `0.0952` | `0.9236` | `0.0` | `0.13909` | `10.18` |
| R1 塩湖盆地 | Hybrid `solar=0.85` | `0.7587` | `0.0555` | `96.50%` | `0.00%` | `0.01512` | `0.0941` | `0.9306` | `34391.9` | `0.01479` | `10.18` |
| R2 海岸港（標準海水 `E=1000, P=700, T=287.15 K`） | Traditional | `0.9128` | `0.0275` | `97.17%` | `8.41%` | `0.00137` | `0.0304` | `0.9769` | `0.0` | `0.14672` | `11.50` |
| R2 海岸港（標準海水） | Hybrid `solar=0.85` | `0.9057` | `0.0246` | `98.55%` | `0.00%` | `0.00135` | `0.0301` | `0.9802` | `103890.2` | `0.02209` | `11.50` |
| R3 石炭・鉄山地 (`E=1000, P=420, T=285.15 K`) | Traditional | `0.9005` | `0.0343` | `98.18%` | `4.35%` | `0.00597` | `0.0185` | `0.9851` | `0.0` | `0.14842` | `8.77` |
| R3 石炭・鉄山地 | Hybrid `solar=0.85` | `0.8919` | `0.0342` | `98.61%` | `0.00%` | `0.00591` | `0.0121` | `0.9916` | `49810.7` | `0.02413` | `10.13` |
| R6 分配済飽和母液 (`T=284.15 K`) | Traditional | `0.0718` | `0.0000` | `—` | `—` | `0.00000` | `1.2590` | `0.0663` | `0.0` | `0.02860` | `11.50` |
| R6 蒸発岩 5%溶解液 (`E=1800, P=120, T=284.15 K`) | Traditional | `0.0000` | `0.2655` | `90.92%` | `14.28%` | `0.21611` | `0.5037` | `0.6083` | `0.0` | `0.10266` | `11.50` |
| R6 蒸発岩 5%溶解液 | Solar `1.0` + 乾燥 | `0.0000` | `0.3096` | `79.80%` | `0.00%` | `0.21611` | `0.3404` | `0.7276` | `18594.0` | `0.01022` (乾燥のみ) | `10.64` |

物理的傾向の確認：
- R2 は高降水量（`P = 700 mm/yr`）のため R1（`P = 280 mm/yr`）に比べ約 3 倍の天日塩田面積 `A_pond` を要し、`a_w <= 0.70` 領域では天日だけでは進めず釜仕上げが必須になる。
- R6 飽和母液を `348.15 K` へ加熱しても即座に `I = 11.50` に達して製塩できず（希釈溶解・固相採取が必要）、5% 溶解液を低温 `284.15 K` の天日で乾かすと `mirabilite` が共析して乾物純度が 79.80% へ下がる。

### 4.3 極限条件の検証表

| 極限ケース | 製品 `[kg/s]` | 乾物純度 `[%]` | にがり `[kg/s]` | 蒸発水 `[kg/s]` | `A_pond` `[m^2]` | 燃料 `[kg/s]` | 終液 `I` | 境界フラグ・挙動 |
|---|---|---|---|---|---|---|---|---|
| 蒸発 0（R2） | `0.0000` | `—` | `1.0361` | `0.0000` | `0.0` | `0.00000` | `0.72` | 蒸発・面積・燃料すべて 0、全原料が液相出口へ |
| 洗い 0（R2 Traditional） | `0.0275` | `97.17%` | `0.0304` | `0.9769` | `0.0` | `0.14672` | `11.50` | 洗浄水 0、廃液 0 |
| 洗い 0.30（R2 Traditional+Wash） | `0.0275` | `98.89%` | `0.0304` | `0.9769` | `0.0` | `0.14672` | `11.50` | 付着苦汁イオンが置換排出され乾物純度が上昇 |
| パージ 0, `alpha=0.10`（R2） | `0.0579` | `81.16%` | `0.0000` | `0.9769` | `0.0` | `0.14672` | `11.50` | にがり排出 0 の定常解（Mg 等が製品付着母液へ濃縮） |
| パージ 0, `alpha=0.0`（純 NaCl） | `0.1000` | `100.00%` | `0.0000` | `1.0000` | `0.0` | `0.14947` | `6.49` | `I_cut` に触れず 99.9%+ 回収で定常収束 |
| パージ 0, `alpha=0.0`（R2 海水） | `0.0241` | `99.73%` | `0.0338` | `0.9769` | `0.0` | `0.14672` | `11.50` | `forced_bittern_purge_boundary = true` で強制パージ境界へ |
| 天日のみ（R1 `dry=0`） | `0.0682` | `94.43%` | `0.0901` | `0.9220` | `37312.7` | `0.00000` | `9.77` | 燃料・CO2=0、水和境界 (`9.77 < I_cut=11.5`) 手前で停止 |
| 天日のみ（R5 高湿 `E=1000, P=900` 高塩分） | `0.0000` | `—` | `1.3000` | `0.0000` | `0.0` | `0.00000` | `5.13` | `a_w=0.8016` で `e=0` となり即座に停止 (`solar_stalled`) |
| 釜のみ（R2） | `0.0275` | `97.17%` | `0.0304` | `0.9769` | `0.0` | `0.14672` | `11.50` | `A_pond = 0` |

### 4.4 Usiglio (1849) 析出順序との比較表

標準海水（[seawater.toml](../../data/world/seawater.toml), 298.15 K）の無調整 M3a 逐次蒸発結果（400 分割）と Usiglio (1849) の実測順（[SALT1a.md](SALT1a.md) 2.1 節）を比較した（パラメータの合わせ込みは行っていない）。

| 段階 | Usiglio (1849) 実測（残水比率 / 比重目安） | M3a モデル結果（`seawater.toml`, 298.15 K） | 差分・理由（モデル境界） |
|---|---|---|---|
| 1. 鉄・炭酸塩 (`Fe2O3, CaCO3`) | ごく初期に微量析出（残水 ~53%） | 該当元素なし | `seawater.toml` は主要 5 塩配分で Fe・微量 HCO3- を除外しているため非表現（設計既定） |
| 2. 石膏 (`CaSO4·2H2O`) | 残水約 19%（蒸発率 ~81%）で開始 | `f_evap = 0.7025`（残水 `29.75%`, `a_w=0.9336, I=2.42`）で開始 | 同一順序（石膏がハライトに先行）。絶対点は M3a 固定熱力学定数と Ca/SO4 配分差による無調整差 |
| 3. 塩 (`NaCl`, `halite`) | 残水約 9.5%（蒸発率 ~90.5%）で開始 | `f_evap = 0.9075`（残水 `9.25%`, `a_w=0.7393, I=7.31`; 直前補助点 `0.9064`）で開始 | 開始蒸発率・石膏→塩の順序とも無調整でほぼ一致 |
| 4. にがり塩 (`MgSO4·7H2O` / `KMgCl3·6H2O` 等) | ハライト後半〜濃縮にがり相で析出（残水 < 2%） | 標準海水の `f_evap = 0.9725`（`I=10.17, a_w=0.6952`）直後に `I > 11.5` 境界へ到達し停止（`SO4/K` 富化海水では `gypsum (0.4875) -> halite (0.8950) -> thenardite (0.9350)` が順序通り析出） | M3a の Pitzer 許容範囲（`I <= 11.5`）およびビスホファイト・キーゼライト等高塩水和物相の未収録を境界として明示（相追加は `SALT1d`） |

---

## 5. 検証コマンド実行結果（最終編集後に再確認）

- `./tools/test-rust.sh`：`unit + integration: 858 passed, 0 failed, 1 ignored`、`doc tests: 5 passed, 0 failed, 0 ignored`、計 `863 passed`（`cargo check --workspace --examples` 通過）。
- `cargo clippy --workspace --all-targets -- -D warnings`：エラー・警告 0 件で通過。
- `cargo fmt --all -- --check`：差分 0 件で通過。
- Godot 試験：今回の作業範囲（`core`・`process` のみ）に従い未変更・未実行。

---

## 6. 残る課題

1. **`SALT1b-2` / `SALT1c` 接続（次回以降の指示対象）**:
   - `Environment`・地域湖生成（地域 6）への `partition_supersaturated_brine` 組み込み、都市商人の「在来の塩」への `SaltworksSettings::traditional_for` 接続（[SALT1a.md](SALT1a.md) 4.1 節）。
   - `FactoryDesign::Saltworks`、アンモニア法・ルブラン法での固体の塩再溶解経路（不活性固相 `CaSO4` 分離と未還元課題 `CaSO4 + 2C -> CaS` の明記）、建設 UI・研究ノート・市場/特需接続。
2. **経済価格と釜燃料コストの不整合（別課題）**:
   - R2 海水「在来の塩」では製品 `0.0275 kg/s` に対し石炭 `0.14672 kg/s`（塩 1 kg あたり約 `5.34 kg` 石炭）、R1 塩湖では `0.0642 kg/s` に対し約 `2.17 kg` 石炭/kg 塩となる。現行 `salt_per_kg = 0.25 銀/kg` `[暫定]` は開放釜燃料費と合わない可能性があり、価格見直しは経済バランス側の別タスクとして扱う。
3. **`SALT1d` 以降の相拡張**:
   - にがり高イオン強度領域のマグネシウム塩化物・硫酸塩水和物相（`MgCl2·6H2O`, `kieserite` 等）、高温 CaSO4 還元、季節気温変動、岩塩鉱山。
