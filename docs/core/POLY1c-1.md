# POLY1c-1 — 熱硬化性樹脂（ベークライト）とカゼインの樹脂（ガラリス）：台帳・中核・実験台・研究ノート

> **日付**：2026-12-03 / **ブランチ**：`pet1a-petroleum`
> **設計**：[pet1-petroleum-polymers.md](../design/pet1-petroleum-polymers.md)（POLY1c の方針・決定 5・8・9・2026-12-03 コーディネーター回答）
> **調査**：[POLY1c.md](../process/POLY1c.md) / **前提**：[POLY1a.md](POLY1a.md)、[POLY1b.md](POLY1b.md)

この段階は **POLY1c-1（台帳・中核・実験台・研究ノートとの接続）** です。工場・市場・立地・古いセーブ互換は `POLY1c-2`、Godot 画面と確定日本語文言（`ja.csv`・`saved_text.gd`）は `POLY1c-3` で実装します。

---

## 1. 実装したファイル

| ファイル | 内容 |
|---|---|
| `data/ledger/poly1a.toml` / `crates/chemifacta-core/src/ledger/polymer.rs` | `SiteKind::Amine`、`link.peptide_methylene_bridge`、`polymer.casein.links` の拡張（Q7 案 A） |
| `data/ledger/poly1c.toml` / `crates/chemifacta-core/src/ledger/packs.rs` | 公開済みパブリックドメイン出典 14 件、物質 7 件、材料・原料 13 件、性質 11 件、`poly1c` 束縛 17 件 |
| `data/organic/resin-reactions.toml` | 検証済み反応記録 9 件（メタノール酸化、ヘキサ合成、タールフェノール抽出・炭酸化・酸分解、合成フェノール 4 段階） |
| `data/resin/resin-tables.toml` | 出典から写した数値（木材乾留、ホルマリン、ベークライト硬化条件・機械・電気性質、カゼイン収率・硬化浴） |
| `data/resin/resin.toml` | `[暫定]` の配合・乾燥/湿潤組成、段階境、実験台在庫、計測誤差と所要時間 |
| `crates/chemifacta-core/src/resin/{mod.rs, data.rs, view.rs}` | 木材乾留・ホルマリン・ヘキサ・フェノール回収／合成・レゾール／ノボラック硬化・カゼイン凝固／ガラリス硬化・物性測定 |
| `crates/chemifacta-lab/src/resin.rs`, `model.rs`, `lib.rs` | 実験台 `Lab::new_resin`（`ResinEvaluation` を `player_view` で秘匿、外部工程試薬も元素保存） |
| `crates/chemifacta-research/src/{operation.rs, work/panel.rs, verification/*}` | 研究パネル `"resin"`、全操作の系統（`record_lineage`）、計測量・観察の照合 |
| 各クレートのテスト | `chemifacta-core`（`poly1a_polymers`, `ledger`, `poly1c_resin`）、`chemifacta-lab`（`poly1c_resin`）、`chemifacta-research`（`note2c`, `poly1c_resin`） |

---

## 2. 出典（`data/ledger/poly1c.toml`、すべて `permission = "cleared"`）

1. `usda-bull-129` / `usda-bull-508`：Hawley & Palmer (1914) / Palmer (1917)、広葉樹の乾留収率とレトルト温度（327〜415 ℃、完全乾留下限 320 ℃）。
2. `thorpe-1913-v5`：Thorpe (1913, Vol. V pp. 786–787)、Cu 金網約 400 ℃ でのメタノール酸化（理論 93.75 lb 中実用最大 80 lb ≈ 85 %）、市販ホルマリン（CH₂O 35–40 %・CH₃OH 12–15 % 安定剤・残余水）、木タールのクレオソート上限 1 % 未満。
3. `thorpe-1912-v1-carbolic`：Thorpe (1912, Vol. I pp. 656–658)、石炭タール中油からの苛性ソーダ抽出と CO₂・硫酸によるフェノール遊離。
4. `rogers-1921` / `us-tariff-1926`：Rogers (1921) / US Tariff Commission (1926)、ベンゼンスルホン酸塩のアルカリ溶融による合成フェノール経路とヘキサ／フェノール樹脂工業統計。**合成フェノールの利用に研究解除や時期制限は設けない**（AGENTS.md 3.2）。爆薬用途の記述は置かない。
5. `baekeland-1909-942699` / `942700` / `942809` / `ellis-1923`：3 段階（A・B・C）の区別、加圧硬化（110–140 ℃、Bakelizer ~140 psi）、純フェノール・ヘキサ（~5:1）引張強さ 4,000–5,200 psi（p. 111）。
6. `nbs-tp-216`：NBS TP 216 (1922, Tables 47–48)、充填成形フェノール樹脂の密度（1.3–1.4 g/cm³）・24 時間吸水率（0.05–0.20 %）・表面抵抗率（10¹¹ Ω）・絶縁破壊強さ・連続耐熱上限（149 ℃）。**未充填純 Bakelite C の密度は cleared 史料に未掲載のため `None` とし、数値を作らない**。
7. `usda-bai-bull-156` / `usda-bull-661` / `spitteler-1900-us646844`：惑星の架空乳畜の乳（カゼイン ~2.65 %）の酸凝固（乳清過剰酸 >0.34 % 相当で拒否）、乾燥カゼイン収率 ~3.0–3.25 %、~20 % ホルマリン浸漬硬化。

---

## 3. モデルと保存則

- **樹種（Q1）**：世界の森林（`BroadleafForest` / `ConiferBasin`）に対応する架空樹種の木材（`material.broadleaf_wood` / `material.conifer_wood`）を設け、針葉樹側はメタノール・酢酸収率を広葉樹側の 1/3 以下とし、木タール収率を大きくした。地球の樹種名・動物名はゲームデータに出さない。
- **木タールと元素保存（Q2）**：乾留生成物（木炭・メタノール・酢酸・アセトン・ガス CO₂/CO/CH₄/H₂・分解水・微量フェノール `0.4–0.5%`）を原料木材の C/H/O 物質量から差し引いた残りを `material.wood_tar` に割り当て、元素収支を厳密に閉じる。
- **フェノール樹脂の 2 経路（Q5）**：
  - **1 段法レゾール（塩基触媒、CH₂O/フェノール ≥ 0.95）**：`Stage A`（メチロール基主体、アルコール・アセトンに可溶）→ 加熱不足・短時間で `Stage B`（膨潤・軟化）→ 100 ℃ 超・常圧では脱離水蒸気により発泡多孔質（`StageCFoamedPorous`）、110–140 ℃・加圧（≥ 300 kPa）で緻密不融な `Stage C` 網目高分子へ移行する。木粉充填品のみ測定密度を持つ。
  - **2 段法ノボラック（酸触媒、CH₂O/フェノール ≤ 0.88）**：単独加熱では可融性（`FusibleNovolak`）のまま硬化せず、ヘキサメチレンテトラミン（`C₆H₁₂N₄ + 12 H_aryl → 6 (-CH₂-) + 4 NH₃`）と加熱するとアンモニアを放出して硬化する。過剰のヘキサ（フェノール:ヘキサ比が ~4.8 未満）は未反応結晶が残り脆くなる。
- **カゼインとガラリス（Q6・Q7）**：酸凝固（または自然乳酸凝固）した乾燥カゼイン粉末（`polymer.casein`）は水に膨潤・軟化するが、約 20 % ホルマリン浴で所定日数浸漬すると側鎖アミノ・アミド基を `link.peptide_methylene_bridge` で架橋（水 1 mol を脱離）し、水に不溶な角質樹脂（`material.casein_plastic`）になる。

---

## 4. `POLY1c-2` / `POLY1c-3` に残したもの

- **POLY1c-2**：惑星規模の林業・酪農・フェノール・樹脂・ガラリス工場、経済・市場設定、古いセーブの互換テスト。
- **POLY1c-3**：`polymer_panel` への `"resin"` タブ・UI、`game/text/ja.csv` と `saved_text.gd` の確定文言、Godot スモーク・画面確認。
