# POLY1b-2 高分子の実験の画面（ゴム）

> 決定者・執筆者：コーディネーター（Claude）。2026-11-30。中核：docs/core/POLY1b.md（8 章の TODO、10 章の判断）。決定：docs/design/pet1-petroleum-polymers.md（POLY1b の方針と質問への答え）。形は他の実験の画面（org1e・org1d2・hp1c）。文言はこの文書のとおり。足りない文は作らず TODO として報告する。

## POLY1b 10 章の判断への答え
1〜5 はすべて了承（伸び・膨れ・定量は固形のゴムだけ、注ぎ足せるのは乳液・乳漿・酢酸・硫黄の粉だけ、加硫は中身の全部、定量の試料は壊れる、時間は暫定）。

## 置き場所と形
- 実験台の「実験の画面 ▾」に「高分子の実験」を足す。上の切り替え：「ゴム」（のちに「樹脂」「再生セルロース」を足す）。3 列。作業の名前「高分子の実験：%s」。

## 操作の名前（作業の名前にも使う）
pour「注ぐ」、weigh「量る」、coagulate「酢酸で凝固させる」、mill「硫黄を練り込む」、cure「加硫する」（入力「温度 %d ℃」「時間 %d 分」）、assay「結合硫黄を定量する」、swell「溶媒に浸す」、stretch「手で伸ばす」、observe「観察する」。
作業の名前の鍵：rubber_cure「加硫」、rubber_assay「結合硫黄の定量」、rubber_mill「硫黄の練り込み」、rubber_coagulate「凝固」、rubber_trial「膨れと伸びの試験」、rubber_pour「注ぐ」、rubber_weigh「量る」、rubber_observe「観察」。

## 材料と容器の名前
- 材料：rubber_latex「乳液の木の乳液」、latex_serum「乳漿」、raw_rubber「生ゴム」、rubber_sulfur_mix「硫黄を練り込んだゴム」、soft_vulcanized_rubber「加硫ゴム」、ebonite「エボナイト」、rubber_acetone_extract「アセトンの抽出液」。地球の植物名は出さない。
- 容器：latex_stock「乳液の在庫」、acid_stock「酢酸の在庫」、sulphur_stock「硫黄の在庫」、raw「生ゴム %d」、serum「乳漿 %d」、mix「練った生地 %d」、piece「試料 %d」、extract「抽出液 %d」、received「受け取った品 %d」。

## 結果
- 見た目：latex「白い乳液」、serum「澄んだ乳漿」、raw_rubber「黄褐色のかたまり」、sulphur_mix「黄色い粉の混じった生地」、soft_rubber「弾力のある灰褐色のゴム」、ebonite「黒く硬い板」、acetone_extract「黄色みのある液」、acetic_acid「酢のにおいのする無色の液」、sulphur「黄色い粉」、unknown「見分けられない」。
- 膨れ（行「溶媒に浸すと：%s」）：swells_and_dissolves「膨れて溶ける」、swells_undissolved「膨れるが溶けない」、hardly_swells「ほとんど膨れない」。
- 伸び（行「手で伸ばすと：%s」）：plastic_tacky「伸びたまま戻らず、べたつく」、weak_stretchy「よく伸びるが弱い」、elastic「よく伸びて元に戻る」、stiffer「硬めで、伸びにくい」、hard「硬く、ほとんど伸びない」。
- 読み：「天秤 %s g」「結合硫黄 %s %%」「温度 %s ℃」。

## 断るときの文（通知）
input「入力を確かめてください。」、short「材料が足りません。」、charge_range「量が扱える範囲の外です。」、not_latex「乳液を選んでください。」、not_acid「酢酸を選んでください。」、acid_dose「酢酸の量が範囲の外です。」、not_raw_rubber「生ゴムを選んでください。」、not_sulphur「硫黄を選んでください。」、not_mix「硫黄を練り込んだゴムを選んでください。」、already_cured「このゴムはもう加硫しています。」、recipe_unmeasured「この硫黄の割合は、史料に測定がありません。」、temperature_unmeasured「この温度は、史料に測定がありません。」、time_unmeasured「この時間は、史料に測定がありません。」、source_conflict「この条件は、史料の表と図の値が食い違うため扱えません。」、not_rubber「ゴムの試料を選んでください。」、sample_range「試料の量が範囲の外です。」、same_container「同じ容器は選べません。」、container_busy「この容器は使用中です。」、mix_rubber「ゴムのかたまりは注ぎ足せません。先に切り分けてください。」

## 注意の文（MutedLabel）
- 「加硫は、史料（Weber 1902）に測定のある条件だけを選べます。」
- 「膨れと伸びは観察の段階で、数値ではありません。」
- 「結合硫黄の読みは、抽出に残るたんぱく質のぶん少なめに出ます。」

## 研究ノート
- 記録の手法の欄：「加硫（%d ℃・%d 分）」「結合硫黄の定量」「膨れと伸びの試験」。
- 事前予測：「予測する結合硫黄 %s %%」と既存の「予測の誤差上限」。証拠の根拠の原文：「結合硫黄の定量」。
