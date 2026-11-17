# SALT1b-1 — 製塩工程モデル・地域 6 固液分配 実装記録

- **作業段階**: `SALT1b-1`（`core`・`process` クレートのモデル実装と単体/統合試験。`Environment`・経済・`Godot` への接続は `SALT1b-2` / `SALT1c` で扱う）。**`SALT1b-2`（経済への接続）は 7 章以降**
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

---

# SALT1b-2 — 採塩を経済につなぐ

- **作業段階**: `SALT1b-2`（2026-11-17〜18。Gemini 4 Hydrogen の Worker から Claude が引き継いだ）。製塩所を工場の種類として経済に入れ、塩の調達の順を「倉庫の塩 → 都市の商人の在来の塩」に、地域 6 の湖を境界で「飽和の母液＋固相の蒸発岩」にした。ソーダの両製法の中身（塩の不純物の反応、固体の塩を溶かす経路）は `SALT1b-3`、画面は `SALT1c`。
- **決定**: Orca の質問 `msg_ad12678430f6` → 回答 `msg_17cc7dc8592f`（すべて推奨案で採用。4d の断りの文言は確定「この水源と運転条件では、塩ができません。」）。以下の「決定 n」はこの質問の番号。
- 記法は SALT1a と同じ（**[A]** 史料、**[推算]** 推算、**[暫定]** ゲームの設定、**[簡略化]**）。数字はどこにも合わせていない。

## 7. 設計との対応

| 指示・決定 | 実装 |
|---|---|
| 製塩所を工場の種類に（CH1b の鉛室法と同じ形） | `FactoryMethod::Saltworks`、`FactoryProduct::Salt`（成分 `NaCl`、貨物 `salt`、口 `product-salt`）、`FactoryDesign::Saltworks(SaltworksConditions)`。設計は `Factory.saltworks: SaltworksDesign`（運転条件、格付け＝1 日の鹹水の水、建てた地点の気候 E・P・T、日々のレシピを解く鹹水の組成〈水 1,000 kg あたり〉、買った据え付け `SaltworksInstallation`）。工程は `chemifacta_industry::saltworks::SaltworksPlan`（SALT1b-1 の `evaluate_saltworks` を解いて工場の口に写す、ハライト 1 t あたり） |
| 見積もりと建設 | `RegionalIndustry::quote_build_design`・`build_design_in`（惑星：`World::quote_factory_design`・`build_factory_design`）。湖の鹹水の端点（調査済みの湖）、燃料（調べた炭層）、洗い水（取水口、OPS1）が要る。ハライトができなければ `RegionalError::NoSalt`（画面の文 `RUST_REGIONAL_ERROR_NO_SALT`「この水源と運転条件では、塩ができません。」） |
| 毎日の運転（SALT1b-1 のモデル、気候、真の鹹水の組成） | 既存の工場と同じ「1 日分の口と出口の型」を工程から作る。工程を毎日解くとデバッグで 0.3〜1 秒かかるため、持っている鹹水の組成（水 1 t あたり）がレシピから **1 % [暫定・数値の規則]** を超えて離れたとき、または 1 日分の水があるのに 1 日分のロットがないときだけ、持っている鹹水で解き直す（`refresh_saltworks_batches`。PROC5 の原水と同じ考え）。差は口の在庫に残る（所有のまま）。据え付け（釜・塩田・人員・建設費）は買ったときのまま |
| 塩田の面積 A_pond の記録 | `SaltworksInstallation.pond_area_m2`（モデルの値）。釜・乾燥の面積、容器の数、建設費、人員も記録 |
| 面積あたりの建設費・床の維持費・揚水の人員 | `data/industry/saltworks.toml`（9 章の表）。維持費の率は `data/economy/operation.toml` の `saltworks = 20` |
| 燃料・人員・維持費・停止の理由（OPS1） | 燃料はソーダの製法と同じ純炭素の代用（PROC1 F1、`FuelCarbon`、炭素の値段）。人員・維持費・休止・再開・止まった理由は既存の規則がそのまま効く |
| 製品（組成つきの固体の塩）→ 倉庫 | 工場の倉庫へ。他の地域へは既存の地域間輸送（`ShipmentSource::Warehouse`、貨物 `salt`）→ 受け取った地域の倉庫（depot `salt`） |
| 保存と読み込み | 新しい欄（`Factory.saltworks`、`Feed.merchant_lot`）はすべて空なら書かない。互換の版は足していない |
| 塩の調達の順（決定 2） | 塩の口（`Material::Salt`）は **自分の地域の製塩所の倉庫（工場の番号順）→ 他の地域から運んだ塩（倉庫 depot）→ 都市の商人** の順（`procure_own_salt`、`FeedSupply::{Warehouse, Depot, Merchant}`）。自分の塩はハライトで量り、同じ割合で不純物と水も運ぶ（CH1b の自分の酸と同じ） |
| 都市の商人の在来の塩（決定 2・4c） | 商人の端点は都市（`Origin::Public`、公開の地図。湖岸の「純 NaCl」の端点はなくした）。塩の組成は建てた日（旧保存は読み込んだ日）の湖の天然の塩（水と 5 つの塩）に在来の条件（`SaltworksConditions::traditional()`：釜だけ、にがりは毎回捨てる、α=0.10、洗いなし、乾燥なし）を当てた製品、湖が境界の外（地域 6）ならかき集めた殻＋殻の質量の 10 % の母液。`Feed.merchant_lot`（1 日分のハライトを含むロット）に固定。**地域の外からの外部の投入**（湖からは引かない）。値段は湿った全質量に 0.25 銀/kg [暫定] |
| 採れない地域（決定 3） | 湖が淡水（OPS1 の淡水の上限 1,000 mg/kg 以下：取水口になる水で、鹹水ではない）か、在来の条件でハライトができないとき：輸入の在来の海塩（`data/world/seawater.toml` に在来の条件）を 0.25 ＋ 商人の経路の運賃（`MerchantPrices::imported_salt_per_kg`、硝石と同じ道、上乗せなし）。商人の値段を受け取らない見積もり（ソーダの製法）では `MissingSource(Salt)` |
| 地域 6（決定 4a・4b・4d） | 湖のノードの全溶質を平衡なしで溶かした I（½Σmz²）が I_cut を超える湖だけ、境界で `partition_supersaturated_brine`（湖の平均気温）で分ける。鹹水の取り口は母液だけを **正確な小包** として引き（`Environment::extract_parcel`、新設）、殻はノードに残る（湖の保存の形と M13 は変えない）。アンモニア法は地域 6 の例外をやめ、他の地域と同じ PROC5 の精製で母液を使う（`source_brine_design_with(region, …)`）。製塩所は母液から塩ができなければ断る |
| 0.0394 銀/kg（決定 6） | 「湖から純 NaCl だけを取り出す」使い方（地域 6 のアンモニア法の `salt-intake:feed`、`procure` の `ionic_salt`）を削除。PROC5 の原水（全成分の鹹水）と製塩所の鹹水の値段（溶けた塩 0.0394、水 0.001）としては残る |
| 旧保存（決定 7） | 12.1 節 |
| ソーダの最小の受け口（決定 5） | 硫酸塩法の塩の口の 1 日分は従来どおり NaCl（固体）。不純な塩はハライトで量って調達し、生産の日に口のハライト以外（付着した母液の水・イオン、石膏などの固体）を、水は蒸発（外部の熱、CH1b の酸の水と同じ規則、口 `salt-water`）、残りは固体の廃棄物（0.015 銀/kg、口 `salt-residue`）として出す（`feed_surplus`、酸と塩で共通）**[簡略化：SALT1b-3 まで]** |

## 8. 式

```text
格付け              W = 10,000 kg/日 × (PILOT 1, INDUSTRY 100) × 倍率(0.1/0.25/0.5/1)
燃料（純炭素）       n_C = (Q_釜 + Q_乾燥) / η_釜 / 393,509 J/mol     (η_釜 = 0.70, SALT1b-1)
                    口：C(s) n_C（輸送）、O2(g) n_C（空気、外部の投入）→ CO2(g) n_C（空気）
釜の面積            A_釜 = 釜で蒸発させる水 [m3/日] / 0.20 m3/(m2·日)     乾燥も同じ
建設費              C = C_M7(A_釜) + C_M7(A_乾燥) + n_容器 × C_M7(規模の標準円筒) + 10 × A_pond
                    C_M7(A)：底面積 A、規模の高さと充填率の円筒を既存の M7 の 0.6 乗則で（PROC5b.1 A1 と同じ値付け）
                    n_容器 = 2（石膏の沈殿・分離）+ 1（洗いがあるとき）
維持費（銀/日）      ⌊(C × 20 + ⌊A_pond × 1⌋ × 1000) / (1000 × 365)⌋
人員                max(1, ⌈0.085 × (A_釜 + A_乾燥) + V_塩田 / 50⌉)、1 交代
                    V_塩田：塩田へ送る鹹水 [m3/日]（天日の蒸発があるときの供給の全量）
境界の判定           I_full = ½ Σ m_i z_i²（湖の全溶質を溶かし、平衡なし） > 11.5 mol/kg → 分ける
母液（湖の種で）      KCl = K、MgCl2 = Mg、CaCl2 = Ca、Na2SO4 = S、NaCl = Na − 2S（母液の元素の mol、ノードの量を上限）
商人のロット          lot_i = ⌈template_i × 必要なハライト / template_ハライト⌉
```

## 9. 既定値の表と出典

| 項目 | 値 | 分類 | 出典・根拠 |
|---|---|---|---|
| 格付け（PILOT・倍率 1） | 鹹水の水 10 t/日、INDUSTRY 100 倍 | [推算・暫定] | 地域 1 の在来の条件で塩 約 0.56〜0.74 t/日＝PILOT のソーダ工場 1 基の塩に見合う量。INDUSTRY の倍率はソーダ・鉛室法と同じ |
| 釜の蒸発の速さ | 0.20 m3/(m2·日) | [A] | F1900 p.704–705：0.181〜0.280（Schönebeck、Staßfurt、Dürrenberg、Hallein、Hallstatt）の中ほど |
| 釜の人員 | 100 m2 あたり 8.5 人 | [A(OCR)] | F1900 p.705：100 m2 の細粒塩の釜で 10 t/日に 8〜9 人 |
| 揚水の人員 | 50 m3/(人·日) | [推算] | 人力 75 W × 8 時間、揚程 2 m、効率 0.5 で約 55 m3 |
| 塩田の建設費 | 10 銀/m2 | [推算] | 均し・堤・粘土の床で 0.1 人日/m2 × BAL6 の賃金 100 銀/日 |
| 塩田の床の維持費 | 1 銀/(m2·年) | [推算] | 床の打ち直し 0.01 人日/(m2·年) |
| 維持費の率 | 年 20‰ | [暫定] | OPS1 の既定 2 %（製塩所の史料の率は見つけていない） |
| 釜の値付け | 既存の M7 の 0.6 乗則 | [簡略化] | 鉄の釜の見積もりではない（PROC5b.1 A1 と同じ） |
| 在来の条件 | 釜だけ、前濃縮はハライトの直前、晶析 0.85、にがり 1、α 0.10、洗い 0、乾燥 0 | [暫定] | SALT1b-1 `traditional_for`（決定済み） |
| 商人の塩の値段 | 0.25 銀/kg（湿った全質量） | [暫定] | BAL6 P2（決定 SALT1a 4.1 の 1）。釜の燃料の費用と合わないことは残す（10 章） |
| 輸入の海塩 | 0.25 ＋ 商人の経路の運賃 | [暫定] | 決定 3（硝石の輸入と同じ道、上乗せなし） |
| かき集めた殻の母液 | 殻の質量の 10 % | [暫定] | 決定 4c（在来の α） |
| 淡水の湖は塩を出さない | 1,000 mg/kg 以下 | [A] | OPS1 の淡水の上限（USGS）。決定 3 の「地域 4・5 は輸入」をモデルの判定に置いたもの（下の注） |
| レシピの解き直しの幅 | 1 % | [暫定・数値の規則] | 毎日の解き直し（0.3〜1 秒）を避ける |

注：モデルは、ほとんど淡水の湖でも在来の条件で微量のハライトを出すことがある（試験の沖積平野の湖）。「ハライトができるか」だけでは地域 5 の商人が自分の塩を売ることになるので、OPS1 の淡水の判定（淡水は取水口であって鹹水ではない）を足した。惑星（種 0x4348454d）では地域 4（790 mg/kg 程度）・5 が輸入になり、決定 3 と一致する。

## 10. 地域ごとの数字（`cargo run -p chemifacta-planet --example salt1b2_economics`、種 0x4348454d）

各地域を単独で生成し、すべての鉱床と水を調査済み。設計の分析（真のモデル）。銀/kg＝（1 日の運転費＋維持費＋建設費 ÷ 3,650 日）÷ ハライト。

### 10.1 都市の商人の塩（ハライト 1 kg あたり）

| 地域 | 塩 | 銀/kg | 湿った kg | ハライト % | 水 % | 主な不純物 |
|---|---|---:|---:|---:|---:|---|
| 1 | 在来（煮詰め） | 0.25 | 1.179 | 84.8 | 10.5 | 母液の Cl⁻・Mg²⁺・Na⁺・SO4²⁻、石膏（無水）0.006 |
| 2 | 在来（煮詰め、海水） | 0.25 | 1.143 | 87.5 | 8.4 | 同上、K⁺ |
| 3 | 在来（煮詰め） | 0.25 | 1.071 | 93.4 | 4.4 | 同上（少ない） |
| 4 | 輸入の海塩 | 20.45 | 1.143 | 87.5 | 8.4 | 地域 2 と同じ組成（運賃 20.2 銀/kg） |
| 5 | 輸入の海塩 | 1.45 | 1.143 | 87.5 | 8.4 | 同上（運賃 1.2 銀/kg） |
| 6 | かき集めた殻 | 0.25 | 1.327 | 75.3 | 6.3 | MgSO4 0.118、硬石膏・石膏 0.053、芒硝 0.022、エプソム塩 0.009（帳簿の固相を含む） |

### 10.2 PILOT の製塩所（湖岸の立地／都市）

| 地域 | 立地 | 条件 | ハライト kg/日 | 乾物 NaCl % | 塩田 m2 | 釜 m2 | 建設費 | 人員 | 運転費/日（うち運賃） | 銀/kg |
|---|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 湖岸 | 在来 | 558 | 94.7 | 0 | 46.5 | 626,511 | 4 | 1,636（875） | 3.30 |
| 1 | 湖岸 | 天日 0.85・洗い・乾燥 | 563 | 97.4 | 3,943 | 3.2 | 318,380 | 1 | 660（470） | 1.38 |
| 1 | 湖岸 | 天日 1.0・乾燥なし | 565 | 96.5 | 4,311 | 0 | 181,516 | 1 | 563（409） | 1.12 |
| 1 | 都市 | 天日 1.0・乾燥なし | 565 | 96.5 | 4,311 | 0 | 181,516 | 1 | 5,429（5,275） | 9.73 |
| 2 | 湖岸 | 天日 0.85・洗い・乾燥 | 242 | 98.6 | 12,024 | 6.9 | 447,271 | 1 | 507（331） | 2.84 |
| 2 | 湖岸 | 天日 1.0・乾燥なし | 230 | 97.0 | 41,965 | 0 | 558,058 | 1 | 374（246） | 2.92 |
| 3 | 湖岸 | 天日 1.0・乾燥なし | 72 | 98.6 | 6,682 | 0 | 205,229 | 1 | 612（496） | 9.75 |
| 4 | 湖岸 | 天日 1.0・乾燥なし | 1.9 | 88.5 | 9,621 | 0 | 234,623 | 1 | 272（159） | 196 |
| 5 | — | 天日 1.0 | 断る（塩ができない） | | | | | | | |
| 6 | 湖岸 | 在来 | 断る（塩ができない：母液は I_cut の手前） | | | | | | | |
| 6 | 湖岸 | 天日 1.0・乾燥なし | 677 | 39.5 | 633 | 0 | 144,741 | 1 | 1,002（697） | 1.55 |

（燃料の要る条件は、炭層のない地域 4・5・6 では `MissingSource(FuelCarbon)` で断る。）

読み取れること（数字は合わせていない）：
- **立地が効く**：鹹水 10 t/日を運ぶので、都市に建てると運賃が運転費の 9 割を超え、湖岸の 3〜10 倍の銀/kg になる。
- **天日は燃料と釜を省き、塩田の面積で払う**：地域 1 の在来（釜 46.5 m2、石炭相当の炭素 約 1 t/日）に対し、天日 0.85 は建設費が半分、運転費が 4 割。地域 2（海水、E−P が小さい）は塩田が地域 1 の 3〜10 倍要り、天日 1.0 では面積と維持費が釜の節約を食う。
- **地域 6 の母液**：釜（348 K）では I_cut ですぐ止まるが、天日（284 K）では芒硝・エプソム塩とともに塩が出る。乾物の NaCl は 39.5 % と低く、洗いと再結晶の研究の題材になる（SALT1a 3 章の見込みと同じ向き）。
- **商人の在来の塩 0.25 銀/kg は、製塩所の費用（湖岸で 1.1〜10 銀/kg）よりずっと安い**。SALT1b-1 6 章の「在来の塩の値段と釜の燃料の費用の不一致」は決定どおり合わせず残した。
- **硫酸塩法の塩の費用**（PILOT 0.25、ハライト 124.2 kg/日）：商人の不純な塩の全質量に払うので、純 NaCl のときの 31.1 銀/日から地域 1 で 36.6（+18 %、湿った塩 146.5 kg）、地域 2 で 35.5、地域 3 で 33.3 銀/日。都市の工場は商人のそばなので、塩の運賃は 0 になった（以前は湖岸から運んだ）。

## 11. 試験

| 確かめたこと | 試験 |
|---|---|
| 製塩所の見積もり（格付け 10 t、塩田・釜・乾燥の面積、建設費に塩田 10 銀/m2、人員、維持費＝20‰＋床、出口、鹹水の口の 1 日の水）、建設、4 日の運転（毎日の物質の監査）、倉庫の不純な塩、湖の水が環境から出たこと、保存の往復、同じ初めからの決定論（保存・会計のバイト一致） | economy `salt1b2::a_saltworks_makes_impure_salt_from_the_lake_into_its_warehouse` |
| 硫酸塩法の塩の口：商人（都市・外部の投入・0.25・不純なロット）→ 製塩所ができてからは自分の塩（`FeedSupply::Warehouse`）、倉庫の塩が減る、毎日の監査 | economy `salt1b2::a_salt_port_takes_own_salt_before_the_merchant` |
| 地域 6：製塩所（在来）は `NoSalt`、商人の塩はかき集めた殻（ハライト 50〜95 %、水 10 % 未満） | economy `salt1b2::region_six_refuses_a_saltworks_and_the_merchant_rakes_the_crust` |
| 淡水の湖：値段なしでは商人の塩なし、値段があれば輸入の海塩（0.25＋運賃） | economy `salt1b2::a_fresh_lake_imports_sea_salt_at_the_merchant_freight` |
| 旧保存（12.1） | economy `salt1b2::a_pre_salt1b2_save_buys_merchant_salt_and_keeps_its_stock` |
| 境界：地域 6 の湖は分かれ、母液は Mg/NaCl が湖全体の 2 倍超・溶かした I が 5〜12.5、1,000 L の小包はノードから正確に引かれ（残り＋小包＝元）、環境の監査が成り立つ、ノードより多い小包は拒否して何も変えない、決定論、境界の内側の湖はそのまま | economy（単体）`regional::salt::tests::a_lake_beyond_the_boundary_gives_its_liquor_and_keeps_its_crust` |
| 地域 6 のアンモニア法の精製は境界の母液から | economy（単体）`purification_quote_and_build_forward_settings_and_reject_leblanc`（期待を書き換え） |

既存の試験で変えたもの（検査は減らしていない。前提が変わったものを新しい規則に置き換えた）：
- `ch1b`（3 件）：失敗の原因は検証の誤り（硝石の値段の欄を塩の商人の判定と混同）で、実装を直した。試験は変えていない。
- `bal1`（`support/bal1.rs` の値段の再計算）：商人の塩はロットの全質量 × 商人の値段。
- `regional::sized_quotes_…`：INDUSTRY の硫酸塩法は塩を都市の商人から（道路に塩が乗らない）買うので、失敗の理由が「水を取る口がない」に変わる。どちらかの理由で断ることを確かめる。
- `t1b1::every_candidate…`：湖岸に純 NaCl の端点はもうない。湖岸の点が地図に残ること、湖岸に塩の端点がないこと、都市に商人の塩の端点があることを確かめる。
- `t1c::a_sulfate_factory_runs_every_day…`：塩の出どころは都市の商人（水際とともに動かない）。360 日のうちの運転日の検査はそのまま。
- `industry_session`（Godot の Rust 側）：地域 6 の立地の比較も 4 塩の分析を要る（`missing_estimates` に `brine`）。
- core `brine_partition` の 2 件：警告の文を英語にしたので、探す語を `bookkeeping solids` に（下の UI の文の検査のため）。

## 12. fixture の差

- **経済の PERF1・PROC5（地域 1 のアンモニア法だけ）**：変わらない（全バイト一致のまま）。湖は境界の内側で、公開の地図の網（ノード・リンク）も変わらない（端点の表だけが変わった）。
- **惑星 W4（`planet/tests/fixtures/proc5/w4-6-regions.json`）を作り直した**（`PROC5_W4_SNAPSHOT`、注記 `SALT1b-2 merchant salt; base 112495e`）。1,382 部分のうち 441 部分（最も深い差 329）が変わり、すべて地域 1〜3 と経済：
  - 硫酸塩法の工場（各地域 1 基）の塩の口（出どころが都市の商人、商人のロット、運賃）と運転費の見積もり。都市の工場なので塩の便がなくなり、輸送の便の番号（`in_flight`・`transit` の番号）と台帳（運賃・エネルギー）がずれた。
  - 環境：湖が硫酸塩法の工場に NaCl を取られず、上流への液の返しもなくなった。工場の塩の水・残渣の放出（`salt-water`・`salt-residue`）が増えた。外部の投入（商人の塩）。
  - アンモニア法の工場（地域 1〜3 の各 2 基）の原水の型（`brine_purification`・能力・出口）：湖の組成が変わったので、持っている原水で解き直した型が違う（PROC5 の規則のまま）。
  - 地域 2・3 の鉱床の採掘量（石灰石・炭）と経済（資金・費用・台帳・命令）：上の費用と便の違いの結果。
  - 地域 4〜6、惑星の設定、世界の地形・地図は変わらない。並列／逐次・表示地域の切り替え・旧形式の読み込みの一致と 15 MB の上限の検査はそのまま通る。
- **新しい fixture**：`economy/tests/fixtures/salt1b2-pre/`（12.1 の旧保存、PF1LZ1、manifest に元の長さと SHA-256）。

### 12.1 旧保存の移行（決定 7）

- **本物の旧保存**：コミット `112495e`（SALT1b-1、SALT1b-2 の前）の作業ツリーで書いた保存（地域 1、全調査、硫酸塩法 PILOT 0.25 を都市と湖岸の立地に 2 基、5 日）。生成の試験は旧コミットの側でだけ動かし、リポジトリには入れていない。地域 6 にはソーダの工場が建たない（石灰石・炭がない）ので、地域 6 の旧工場は実際には存在しない（あれば PROC5 の旧保存と同じ規則で移る：`adopt_brine_templates`、退役した口に旧ロットを残す）。
- **規則**（`adopt_merchant_salt`、`load_json` の中）：湖岸から純 NaCl を取っていた塩の口は、口の名前・1 日分（NaCl 固体）・手持ちの在庫・輸送中のロットを変えず、出どころを最寄りの都市の商人へ、運賃を出し直し、商人のロットを読み込んだ日の湖から作る。運転費の見積もりは塩の口の分だけ入れ替える。過去の台帳・資金は変えない。
- **試験**：読み込み直後に物質の監査が成り立つ、`transit`・`warehouse`・外部の投入・内部の水・丸め・環境が保存どおり、塩以外の口がバイト一致、会計の命令（台帳はその再生）が前に足されるだけ、その後 6 日（冷たい読み込みを挟んでも）バイト一致の決定論。

## 13. 残り（SALT1b-3・SALT1c 以降）

- **SALT1b-3**：硫酸塩法の塩の不純物の反応（MgCl2・CaCl2 と硫酸、付着水分の HCl 凝縮負荷、黒灰の CaSO4）、アンモニア法の固体の塩を溶かす経路。いまの受け口はハライト以外を捨てる [簡略化]（付着した母液の Na⁺・Cl⁻ も捨てる）。
- **立地の比較（LOC1）**：評価器の塩の費用はまだ純 NaCl × 0.25（商人の塩の純度と水を見ない）。製塩所の立地の比較はない。
- **画面（SALT1c）**：製塩所の建設・運転の欄、商人の塩の行、塩の倉庫の行、塩の市場と特別発注、断りの文の表示（文はカタログにある）。地域 6 の調査の試料の分析は湖の在庫全体の組成のまま（母液ではない）。
- 殻をかき集めて洗う製塩所（地域 6）。天日の母液からは塩が出るが、乾物 NaCl 39.5 %。
- 商人の塩の組成は建てた日に固定（湖が変わっても変えない）。在来の塩 0.25 銀/kg と釜の燃料の費用の不一致は合わせていない（決定）。
- 製塩所の据え付けは組成が変わっても買ったまま（釜・塩田の大きさが足りなくなる・余ることは扱わない）。
- 境界の分配は湖の平均気温で、取り口ごとにデバッグで約 0.2 秒（地域 6 だけ）。境界の外の湖では、天然の 5 つの塩と水だけを引き、工場の放出物（Mg(OH)2 の泥など）は湖に残る [簡略化]。製塩所の取り口も同じ。
- 境界の外の湖（乾燥した塩湖盆地を試験で作った場合）では、アンモニア法の PROC5 の精製が母液で収束しないことがある（見積もりのエラー）。惑星では地域 6 だけが境界の外で、そこには石灰石がなくソーダの工場が建たない。
- 輸入の海塩は、商人の値段を受け取らないソーダの見積もりにはまだつながっていない（地域 4・5 には今は塩を使う工場が建たない）。
- 製塩所の収穫の人手（天日の結晶池の掻き取り）は人員の規則にない（1 交代、釜と揚水だけ）。

## 14. 検証（最後の通し）

| コマンド | 結果 |
|---|---|
| `tools/test-rust.sh` | 単体・統合 864 成功・失敗 0・既存の ignored 1、文書 5 成功、合計 869。例の型確認も成功 |
| `cargo clippy --workspace --all-targets -- -D warnings` | 成功、警告 0 |
| `cargo fmt --all -- --check` | 成功 |
| `python3 tools/check-ui-text.py` | PASS：2,093 キー、未登録の日本語 0、記録済みの非 UI 例外 198（SALT1b-1 の process・core の警告文 8 件は英語にした。保存の原文「製塩所」を例外に記録） |
| `tools/test-godot.sh --only location,ops1,ch1c2,mine1b,text` | すべて成功（location 799、ops1 95、ch1c2 2,002、mine1b 155 項目、text）。全スイートはマージ時にコーディネーターが流す |

`cargo test --workspace`・`cargo clean` は使っていない。採算の例（10 章）はデバッグ版で動かした。旧保存の生成は `/dev/shm` の別の target で旧コミットの作業ツリーから行い、作業ツリーと target は消した。

## 15. 変更ファイル（SALT1b-2）

- industry：`src/saltworks.rs`（新規：口、運転条件、`SaltworksPlan`、`SaltworksCapital`）、`src/lib.rs`、`src/evaluation.rs`（`Evaluator::transport_at`、商人の塩は公開）、`src/public.rs`（都市の商人の塩、湖岸の純 NaCl の端点をなくした）。
- economy：`src/regional.rs`（製法・製品・設計・`SaltworksDesign`・`Feed.merchant_lot`・見積もり・建設・調達・毎日の運転・検証・読み込み、地域 6 の例外の削除）、`src/regional/salt.rs`（新規：境界、商人の塩、自分の塩の調達、製塩所の見積もり・解き直し・旧保存の移行）、`src/regional/brine.rs`（境界の母液で精製の設計、地域 6）、`src/regional/operation.rs`（製塩所の維持費）、`src/saved.rs`（原文「製塩所」）、試験（`tests/all/salt1b2.rs` 新規、`regional.rs`・`t1b1.rs`・`t1c.rs`・`perf1.rs`・`support/bal1.rs`）、`tests/fixtures/salt1b2-pre/`（新規）。
- environment：`src/lib.rs`（`Environment::extract_parcel`）。
- process・core：SALT1b-1 の警告文を英語に（`saltworks.rs`、`brine_partition.rs` とその試験）。
- planet：`examples/salt1b2_economics.rs`（新規）、`tests/all/w4.rs`（注記）、`tests/fixtures/proc5/w4-6-regions.json`（作り直し）。
- godot（Rust 側）：`regional_view.rs`（製法の名前・コード、塩の製品）、`economy_session.rs`（`NoSalt` の文）、`economy_session/acid.rs`、`industry_session.rs`（地域 6 の例外の削除）。
- data：`industry/saltworks.toml`（新規）、`economy/operation.toml`。
- game：`text/ja.csv`（`RUST_INDUSTRY_ROUTE_SALTWORKS`「製塩所」、`RUST_REGIONAL_ERROR_NO_SALT`「この水源と運転条件では、塩ができません。」、`saved_text.ledger.method_saltworks`「製塩所」）、`text/ja.ja.translation`（取り込み）、`scripts/saved_text.gd`。docs：本書、`docs/text/inline-exceptions.json`。
