# HP1c 高圧の実験の画面とアンモニアの値段

> 決定者・執筆者：コーディネーター（Claude）。2026-11-30。中核：docs/process/HP1b.md（HighPressureSession、3 章の範囲と拒否、7 章、8 章の TODO）。決定：docs/design/hp1-high-pressure.md（決定 1〜8、HP1b の確認への答え）。形：他の実験の画面（elec2c・org1e・org1d2）。文言はこの文書のとおり。足りない文は作らず TODO として報告する。

HP1c を 2 つに分ける。**HP1c-1**：画面、器具（積算の電力計・蒸気の流量計）、NH₃–H₂・NH₃–N₂ の相互作用係数（HP1b の確認への答え 1）。**HP1c-2**：アンモニアの市場の置き換え（決定 5：在来の供給の調査、ECON1b の残余需要、BAL7b の順位の変化の報告）と水の電解。

## 置き場所と形（HP1c-1）
- 実験台の「実験の画面 ▾」のメニューに「高圧の実験」を足す。3 列。上の切り替え：「原料のガス」「圧縮と合成」「分析」。作業の名前「高圧の実験：%s」。
- 常に出す注意（MutedLabel）：「水素は燃えやすく、空気と混ざると爆発します。」

## 操作の名前（作業の名前にも使う）
hp_wash「水で洗う」、hp_deoxidize「酸素を除く」、hp_burn「空気と燃やして窒素をつくる」、hp_mix「混ぜる」、hp_dry「乾かす」、hp_compress「圧縮する」、hp_synthesis「合成管に通す」、hp_titrate「アンモニアを滴定する」、hp_water「水分を量る」、hp_analyse「ガスを分析する（Hempel）」、hp_weigh「量る」、hp_observe「観察する」。

## 入力
- 圧縮：「段の数 %d」「出口の圧力 %s atm」「冷却水 %d ℃」。
- 合成：「温度 %d ℃」「圧力 %s atm」「空間速度 %s /時」「時間 %s 分」、選択「触媒」。
- 乾かす：選択「乾燥剤」：「生石灰」「固形の苛性ソーダ」。
- 量の入力は「量 %s mol」（省くと全部）。

## 在庫・入れ物・材料の名前
- 在庫：electrolytic_hydrogen「電解の水素」、air「空気」、water「水」、quicklime「生石灰」、caustic_soda「固形の苛性ソーダ」、fused_catalyst「溶融した鉄の触媒」、reduced_catalyst「助触媒のない鉄の触媒」（中身が名前と違えば TODO で報告）。
- 入れ物：washed「洗ったガス」、washwater「洗った後の水」、deoxidized「酸素を除いたガス」、deoxwater「酸素を除いてできた水」、burnt「燃やした後のガス」、burnwater「燃やしてできた水」、mixed「混ぜたガス」、dried「乾いたガス」、spent「使った乾燥剤」、pressed「圧縮したガス」、drain「冷却器にたまった水」、liquid「液体のアンモニア」、offgas「残りのガス」（同じ名前は番号、作った順）。
- 材料：material.fused_iron_catalyst「溶融した鉄の触媒」、material.reduced_iron_catalyst「還元した鉄の触媒」、material.dry_air「乾いた空気」、substance.sodium_hydroxide「水酸化ナトリウム」、substance.dinitrogen_tetroxide「四酸化二窒素」。

## 結果
- 見えたもの：gas_ammonia_smell「アンモニアのにおいがする」、gas_no_smell「においはない」、liquid_boils_off「液が沸いて減っていく」、solid「固体」、drain_water「水がたまっている」。
- 読みの場所（行の頭）：hp-acid-charge「受けた酸」、hp-alkali-burette「アルカリのビュレット」、hp-residue-gas「残りのガス」、hp-off-gas「出口のガス」、hp-receiver「受け器」、hp-synthesis-tube「合成管」、hp-drying-tube-before「乾燥管（前）」、hp-drying-tube-after「乾燥管（後）」、hp-sample-gas「試料のガス」、hp-hempel-sample「Hempel の試料」、hp-hempel-after-alkali「アルカリに吸わせた後」、hp-hempel-after-pyrogallol「ピロガロールに吸わせた後」、hp-hempel-after-combustion「燃やした後」、hp-cooler-drain「冷却器の水」、hp-compressor「圧縮機」。
- 読みから出す値：「アンモニア %s %%」「水 %s %%」「二酸化炭素 %s %%」「酸素 %s %%」「水素 %s %%」「残り（窒素など） %s %%」。
- 器具（HP1b の確認への答え 5）：「積算の電力計」「蒸気の流量計」。読み「圧縮の電力 %s kWh」「圧縮の蒸気 %s kg」。
- 貯槽とボンベの行：「%s　%s atm・%s ℃・%s L（標準状態）」。

## 断るときの文（通知）
input「入力を確かめてください。」、pressure_range「圧力が扱える範囲の外です（600 atm まで）。」、temperature_range「温度が扱える範囲の外です。」、space_velocity_range「空間速度が扱える範囲の外です（100〜200,000 /時）。」、composition_range「このガスの組成は扱える範囲の外です。」、explosive_mixture「水素と酸素が混ざったガスは爆発するおそれがあるため、扱えません。」、deoxidizer_overheats「酸素が多すぎて、脱酸素の管が焼けてしまいます。」、oxygen_left「酸素が残っています。先に取り除いてください。」、wash_water_short「洗う水が足りません。」、desiccant_short「乾燥剤が足りません。」、discharge_too_hot「圧縮した後のガスが熱くなりすぎます（200 ℃ まで）。段を増やしてください。」、stages_range「段の数は 1〜8 にしてください。」、ammonia_condenses「この条件ではアンモニアが液になるため、扱えません。」、carbon_dioxide「二酸化炭素が多すぎます（合成管の入口で 10 ppm まで）。」、no_gas「ガスがありません。」、inerts_accumulate「アルゴンなどがたまりすぎて、循環を続けられません。」、unsolved「計算が収まりませんでした。条件を変えてください。」、occupied「この器具は使用中です。」、short「材料が足りません。」、wrong_stock「この材料は、この操作に使えません。」、holder_full「入れ物がいっぱいです。」、rig_pressure「実験台の装置は 300 atm までです。」、not_catalyst「触媒を選んでください。」、catalyst_amount「触媒の量が扱える範囲の外です。」、sample_measure「試料の量が分析の範囲の外です。」、acid_measure「酸の量が範囲の外です。」、acid_short「受ける酸が足りません。」、ammonia_in_sample「試料にアンモニアが入っているため、この分析はできません。」

## 注意の文（MutedLabel、結果の下）
- 「平衡は、理想気体に実在気体の補正（Peng–Robinson）をかけて計算しています。」
- 「反応の速さは、2 点で較正した暫定の式です。300 atm では実測より高めに出ます。」
- 相互作用係数を入れられなかったときだけ：「冷やした後のガスに残るアンモニアは、実測より少なめに出ます。」
- 「20〜300 atm の外の速さは外挿です。」（外挿の印があるとき）

## 研究ノート
- 記録の手法の欄：「アンモニアの合成（%s atm・%s ℃）」「アンモニアの滴定」「水分の測定」「ガスの分析」。
- 事前予測：「予測するアンモニア %s %%（出口のガス）」と既存の「予測の誤差上限」。証拠の根拠の原文：「アンモニアの滴定」「ガスの分析」。

## HP1c-1 の追加の決定（Worker の質問への答え、2026-11-30）
1. 注記の向きを直す：「冷やした後のガスに残るアンモニアは、実測より多めに出ます。」（モデルは実測の 1.4〜1.7 倍。使える相互作用の測定が見つからなければ係数は 0 のまま）。
2. 文言：圧縮の動力の選択「蒸気で回す」「電動機で回す」、冷やす温度「冷やす温度 %d ℃」、試料の量「試料 %s mL」、酸の量「受ける酸 %s mL」、ガスの量の器具の名前「ガスメーター」。
3. 合成の圧力はボンベの圧力に従うので入力にせず、表示だけ：「圧力 %s atm（ボンベの圧力）」。
