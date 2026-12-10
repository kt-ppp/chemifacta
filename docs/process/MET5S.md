# MET5S：スズと水銀の画面

MET5（スズ・水銀の中核、台、鉱床、工場、市場）の画面を作った。形は MET4S（亜鉛）に合わせた。

## 作ったもの
- **実験台（冶金の画面）**：「スズ」「水銀」の 2 つのタブ。操作（スズ：焙焼・還元・からみの製錬・精錬・青銅の鋳込み・ブリキ・分析、水銀：焙焼・分析・すり合わせ・昇華）、試料、生成物（重さだけ）、測定、危険の警告。青銅の区分は**プレイヤー自身のスズの分析値**からだけ出す（分析前は出さない）。
- **工場 4 種**：スズの製錬所・青銅の鋳造所・ブリキの工場・水銀の製錬所を工場の一覧、建設、地図の印に追加。水銀の製錬所に「朱にする水銀の割合」の設定。
- **市場 5 つ**：スズ・青銅・ブリキ・水銀・朱。止まった理由と断りの文を追加。
- **研究ノート**：`ArsenicFumeHazard`・`MercuryVapourHazard` の対応、操作名、器具名。
- 新しい実験台の在庫は画面用の台（`wash_water == true`）にだけ足した。古い実験の記録（最初の台）は変わらない。

## 地図の印（凡例と重ならないもの）
♠ スズの製錬所　⌘ 青銅の鋳造所　♁ ブリキの工場　♂ 水銀の製錬所（⊕・⊙ は石油の凡例と重なるので使わない。フォントの収録は確認済み）

## 仮の文（TODO。決めてほしいもの）
`metallurgy_panel.tin.reading.sno2`、`metallurgy_panel.hg.reading.hg`、`metallurgy_panel.tin.refusal.bronze_tin_much`、`metallurgy_panel.hg.sulfur`、`metallurgy_panel.tin.predict`、`metallurgy_panel.hg.predict`、`works.bronze.rate`、`works.tinplate.rate`、`works.tin.concentrate`、`works.tin.tailings`、`works.tin.mercury_vapour`、`works.tin.mercury_land`。
設計書にない「〜 kg/日」の日の読みの行（石炭・ヒ素の煙・くず鉄・石灰・銅・すくい取ったかす など）は、設計書の品名を組み合わせた文なので、確認してほしい。

## 限り
- 燃料（装入量の 20 %）、からみの炉のくず鉄・石灰・燃料、ブリキの黒い鉄板と酸洗いの液（在庫の全量）は、倉庫の在庫から自動で取る。プレイヤーは選べない。
- Godot の試験の工場の流れは、石炭の道がなく「燃料なし」で止まるところまで（建設・見積り・止まった理由・画面）。製造の日の読みの表示は実機の運転では確かめていない。

## ECON4c の確認
年の商人の上限の止まった理由（`works.al.reason.merchant_cap`）が、スズ系の 4 工場の止まった理由で画面に出ることを試験で確かめた。電解（アルミ）の工場の画面の文字そのものの再確認は w3 の既存の項目に頼っている。

## 確かめたこと
| 確かめ | 結果 |
|---|---|
| Godot met5s（200 件）、met4s（133）、txt2（375）、w3（647） | 通った |
| `cargo check`・`cargo clippy -p chemifacta-lab -p chemifacta-godot --all-targets -D warnings`、`cargo fmt --all -- --check`、lab の metallurgy 5 件 | 通った |
| `tools/check-ui-text.py` | 通った |
| 古いセーブ・古い実験の記録のバイト比較 | **実施していない**。セーブの形式は変えておらず（`works_view` の表示欄の追加のみ）、最初の台の在庫も変えていない。コーディネーターの確認を求める |

画面：`docs/godot/met5s-*.png`（8 枚）。
