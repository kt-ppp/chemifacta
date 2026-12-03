# POLY1d-1 再生セルロース（中核と実験台）

POLY1d（`docs/process/POLY1d.md` の採用案 Q1〜Q8 すべて案 A）のうち、中核モデル・実験台・研究ノートの第 1 段階（`POLY1d-1`）。**硝化綿（ニトロセルロース）の繊維は扱わない**（`docs/design/pet1-petroleum-polymers.md` 決定 4）。

## データと台帳の区分

- **物質台帳 (`data/ledger/poly1d.toml`, `data/ledger/poly1a.toml`)**：
  - 置換基 `substituent.xanthic_acid`（`CHS2`、Cellulose Xanthate のザンテート置換基として `polymer.cellulose.links` に追加）
  - 物質：`substance.calcium_bisulfite`・`substance.sodium_sulfide`・`substance.copper_hydroxide`・`substance.copper_sulfate`・`substance.zinc_sulfate`・`substance.glucose`
  - 材料：`material.sulfite_pulp`・`material.soda_pulp`・`material.dissolving_pulp`・`material.alkali_cellulose`・`material.cellulose_xanthate`・`material.viscose`・`material.cuprammonium_cellulose`・`material.viscose_rayon`・`material.cellophane`・`material.cuprammonium_rayon`
  - 出典はすべて利用条件確認済み（USDA Bull. 620 / Bull. 80 / Witham 1920 / Thorpe 1912–1913 / NIOSH 77-156 / USGS WSP 1330-D / US Patents 1,548,864・1,601,289・1,728,565・2,322,778・2,322,801・2,535,044 / NBS RP361・RP821 / Cross & Bevan 1906 / Posselt 1920）で SHA-256 記録済み。
- **史料に基づく実測値テーブル (`data/poly1d/cellulose-tables.toml`) [史料]**：
  - パルプ：トウヒ亜硫酸法（選別収率 43–47%、晒粉 11–22%）・ソーダ法（選別収率 42–48%、NaOH 仕込 20–25%、アルカリ回収 75–85%）。
  - 二硫化炭素：Gerard レトルト（S 530 lb + 木炭 242 lb → CS2 570 lb / 24h）と Taylor 電炉（400–600 kW、14,000–25,000 lb / 24h）、NIOSH 安全定数（沸点 319.35 K、引火点 243.15 K、自己発火点 363.15–373.15 K、爆発範囲 1.3–50.0 vol%）。
  - ビスコース：浸漬 18 wt% NaOH、CS2/圧搾クラム比 0.10、凝固浴組成、セロハン用グリセリン浴 4.5 wt%（比重 1.009–1.012）。
  - 銅アンモニア法（Hartmann 1929）：セルロース 100 kg に Cu(OH)2 59 kg（Cu 比率 1:2.6）。
  - 繊維の力学・密度・鑑別：NBS RP361（乾・湿強度・伸度・水分による湿潤低下）・NBS RP821（Ca(SCN)2 比重 1.20 / 1.35–1.36 試験）・Thorpe 1913 Vol. IV（濃硫酸呈色：銅アンモニア黄褐色、ビスコース赤褐色）・Posselt 1920（燃焼・紙焼け臭）。
- **仮値・簡略化 (`data/poly1d/cellulose.toml`) [暫定][簡略化]**：
  - 架空の広葉樹・針葉樹の乾物組成（セルロース・リグニン／ヘミセルロース・抽出分・灰分）、アルカリセルロース熟成（8 K ごとに速度 2 倍）およびビスコース熟成（7 K ごとに速度 2 倍、DS < 0.16 でゲル化）の一次速度則 [推算][簡略化]。
  - 銅アンモニア法の銅・アンモニア回収率（基本設備 72% / 65% → 追加回収槽 + 温水洗浄で 85% / 75% 前後）は **設備構成（`extra_recovery_vats`）と操作温度（`wash_temp_k`）のみ** で決まり、研究アンロック制限を持たない（`AGENTS.md 3.2`）。
  - 実験台在庫量・測定器分解能／乱数幅・各操作の所要時間（`[instruments]`, `[bench]`, `[time]`）[暫定]。

## 中核モジュール (`chemifacta-core::cellulose`)

- `data`：台帳との数値一致・出所（`Permission::Cleared`）検証。
- 工程：
  - `make_cs2`：レトルト（石炭／木炭加熱）・Taylor 電炉（電力量 kWh を計算）、元素保存（C, S）。
  - `cook_pulp`：亜硫酸法（S + CaCO3 + H2O + 空気 O2 → CO2 オフガス + Ca(HSO3)2 廃液）とソーダ法（NaOH）。
  - `purify_pulp`：漂白・熱アルカリ精製による溶解パルプ（α-セルロース > 90%）。
  - `steep_and_age` / `xanthate` / `dissolve_and_ripen`：`substituent.xanthic_acid` によりザンテート置換度 `DS` を高分子データに保持し、過熟成（`DS < 0.16`）で `Topology::Network`（ゲル化・紡糸拒否 `viscose_gelled`）へ遷移。
  - `spin_viscose_rayon` / `cast_cellophane`：酸性芒硝浴での再生・脱硫（`Na2S`）、セロハンのグリセリン可塑化（可撓性 vs 脆化）。
  - `prepare_cuprammonium` / `spin_cuprammonium`：銅アンモニア液の調製と延伸紡糸、設備構成による銅・アンモニア回収。
- `view`：成分を開示しない外観・品質コード、ドープ制御試験（ザンテート DS・塩析指数・落球粘度）、乾・湿テナシティ・伸度・比重（`NBS RP361`）、化学鑑別（濃硫酸・Ca(SCN)2・燃焼・セロハン屈曲試験）。

## 実験台と研究ノート (`chemifacta-lab::cellulose`, `chemifacta-research`)

- `chemifacta_lab::cellulose`：`standard_bench()`、`cellulose_lab(seed)`、15 の `Operation::*Cellulose*`、7 種の校正済み計測器、外部反応試薬を `Warning::Cellulose` に隔離し `StepResult::player_view()` で秘匿、元素保存・決定論的 `Lab::replay()` に対応。
- `chemifacta_research`：`PANELS` に `"cellulose"` を追加、操作系統追跡（`record_lineage`）、計測量マッピング（`cellulose-tensile-tester`・`elongation-tester`・`salt-tester`・`density-meter`・`electricity-meter`）、ノートへの記録と独立再検証（`KnowledgeStage::Verified`）に対応。

## 未実装（後続段階）

- **`POLY1d-2`**：工場設備・立地・市場価格（US 1929 Census / 1920 文献）・`ACID2e` 二硫化炭素危険物規則・旧セーブ互換・決定論的地域シミュレーション。
- **`POLY1d-3`**：`ja.csv` の利用者向け日本語文言および Godot 4 UI 接続。
