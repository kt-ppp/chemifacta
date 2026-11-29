# PET1b 油の欄の文言と地図の印

> 決定者・執筆者：コーディネーター（Claude）。2026-11-30。中核と画面：docs/process/PET1b.md（6 章の判断、7 章の 56 キー）。文言はこのとおり ja.csv の TODO(pet.*) を置き換える（%s・%d の順と数は保つ）。

## PET1b 6 章の判断への答え
1. 保証の在来型の系に必ず地表の兆し（湧き出し）を置く：了承（見つける手がかりのないまま終わらないように）。
2. 保証の地域の背斜の頂を 480 m までにする：了承。
3. 試掘は貯留層の頂で止まり、止まった深さはすぐ分かる。水・ガス・油の別は分析の日数の後：了承。
4. 原油と岩の運搬は PET1c か PET1d で、MET1d-3 の運搬と同じ形にする：了承。
5. **地図の印**：背斜「∩」（茶色、推定の範囲は破線の円）、露頭「≡」（茶色）、試掘の穴「⊙」、油井「⊕」、採掘場（頁岩・燭炭）「▣」。凡例に「∩ 背斜（推定）　≡ 露頭　⊙ 試掘の穴　⊕ 油井　▣ 採掘場（頁岩・燭炭）」を足す。
6. 地域 1 の外では、試掘・油井・採掘場に工場用地を要る形：了承。

## 文言（キー：文）
- pet.panel.heading：油
- pet.panel.signs：この地域には油の兆しがあります。
- pet.report.signs：油の兆しが見られる。
- pet.observe.button：地表を観察する（%d 日）
- pet.map.button：地質を調べる（%s 銀、%d 日）
- pet.result.observing：地表の観察を命じました（%d 日後に届きます）。
- pet.result.mapping：地質の調査を命じました（%d 日後に届きます）。
- pet.note.header：東 %s km・南 %s km の観察（第 %d 日）
- pet.note.pending：結果は第 %d 日に届きます。
- pet.note.nothing：油の兆しは見つかりませんでした。
- pet.note.outcrop：%s の露頭：乾留の油 %s ± %s L/t、硫安 %s ± %s kg/t、残りかす %s ± %s %%
- pet.note.oil_seep：油の湧き出し：比重 %s ± %s、硫黄 %s ± %s %%
- pet.note.bitumen：油のしみた岩：油分 %s ± %s %%
- pet.note.gas_seep：燃えるガスが湧き出している。
- pet.map.header：東 %s km・南 %s km のまわりの地質図（第 %d 日）
- pet.map.pending：地質図は第 %d 日に届きます。
- pet.map.no_anticline：背斜は見つかりませんでした。
- pet.map.anticline：背斜：東 %s km・南 %s km、半径 約 %d m、頂の深さ %d〜%d m（推定）
- pet.map.outcrop：%s の露頭：東 %s km・南 %s km
- pet.bed.oil_shale：油母頁岩
- pet.bed.cannel_coal：燭炭
- pet.drill.heading：試掘
- pet.drill.depth：掘る深さ（m）
- pet.drill.start：試掘を始める
- pet.drill.cancel：試掘をやめる
- pet.drill.quote：据え付け %s 銀、掘り賃 合計 %s 銀、約 %d 日、%d 人（1 日 %s 銀）
- pet.hole.line：穴 %d：東 %s km・南 %s km、%d / %d m
- pet.hole.drilling：掘っています
- pet.hole.analysing：中身を分析しています
- pet.hole.abandoned：やめた穴
- pet.result.dry：何も出ませんでした。
- pet.result.water：水が出ました。
- pet.result.gas：ガスが出ました。
- pet.result.oil：油が出ました。
- pet.hole.flow_test：流量の試験：%s ± %s kg/日
- pet.hole.crude：原油：比重 %s ± %s、硫黄 %s ± %s %%
- pet.hole.wax：冷やすと蝋が出る。
- pet.well.quote：油井の建設 %s 銀、%d 人（1 日 %s 銀）
- pet.well.build：油井を建てる
- pet.well.output：前の日：油 %s kg、水 %s kg（この井戸の累計 %s t）
- pet.well.tank：タンクの油 %s t
- pet.tank.left：撤去した井戸のタンク：東 %s km・南 %s km、%s t
- pet.pit.heading：見つけた鉱床
- pet.pit.build：採掘場を建てる
- pet.pit.bed：%s：東 %s km・南 %s km
- pet.pit.quote：採掘場の建設 %s 銀、%d 人（1 日 %s 銀）
- pet.pit.output：掘った累計 %s t、置き場 %s t
- pet.status.exhausted：掘り尽くしました
- pet.error.not_on_land：ここは陸ではありません。
- pet.error.invalid_depth：掘る深さが範囲の外です。
- pet.error.not_discovered：この鉱床はまだ見つかっていません。
- pet.error.results_pending：結果が届くまでお待ちください。
- pet.error.no_oil：この穴からは油が出ていません。
- pet.error.already_working：ここにはもう建っています。
- pet.error.factory_site：この地域では、工場用地がないと建てられません。
- pet.confirm.remove：撤去します。タンクの油と置き場の岩は残り、建設費は戻りません。よろしいですか？
- 欄の注記（MutedLabel、欄の下）：「地下の様子は、調査と試掘で分かったことだけを出しています。背斜の深さは推定です。」
