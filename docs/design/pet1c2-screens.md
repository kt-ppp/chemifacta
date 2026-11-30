# PET1c-2 石油の実験の画面（蒸留・洗浄・蝋・乾留・試験）

> 決定者・執筆者：コーディネーター（Claude）。2026-11-30。中核：docs/process/PET1c.md（10 章の TODO、9 章の答え）。決定：docs/design/pet1-petroleum-polymers.md。形は他の実験の画面（org1e・poly1b2・hp1c）と、N2d の研究の列の部品。文言はこの文書のとおり。足りない文は作らず TODO として報告する。

## 決定
1. **在庫の原油は系の名で呼ばない**（分析の前に組成を教えない。AGENTS.md 3.3）。標準の実験台の 3 つは「原油 A」「原油 B」「原油 C」。油井から送った原油は「原油（%s）」（%s は地図の油井の名前）。岩は見て分かるので「油母頁岩」「燭炭」。
2. **燃焼点は ℃ で出す**（史料の °F から換算。読みの刻みは 0.5 ℃ に丸める）。注記で史料が °F であることを書く。
3. **実験台へ送る**：油井・採掘場・鉛室の工場の詳細に、MET1d-3 と同じ形の「実験台へ送る」を足す（既存の送る画面の文を使う）。
4. **研究との接続**：実験の日数は `operation_seconds`、燃料の勘定は `burner_j`（研究の材料の集計に油の加熱を数える）、研究の列は N2d の部品。
5. 古い実験台の記録と保存はバイト一致のまま。

## 置き場所と形
- 実験台の「実験の画面 ▾」に「石油の実験」を足す。上の切り替え：「蒸留」「洗浄と蝋」「乾留」「試験」。3 列（試料と配合／操作／研究ノート）。作業の名前「石油の実験：%s」。

## 操作の名前（手順の種類）
receive「受け取る」、pour「注ぐ」、weigh「量る」、retort「乾留する」、distill「蒸留する」、wash_acid「硫酸で洗う」、wash_soda「苛性ソーダで洗う」、press「冷やして蝋を搾る」、fire_test「燃焼点を測る」、gravity「比重を測る」、observe「観察する」。
作業の名前の鍵：petroleum_retort「乾留」、petroleum_distill「蒸留」、petroleum_press「蝋の圧搾」、petroleum_wash「洗浄」、petroleum_fire_test「燃焼点の試験」、petroleum_gravity「比重の測定」、petroleum_pour「注ぐ」、petroleum_weigh「量る」、petroleum_observe「観察」、petroleum_receive「受け取り」。

## 入力
- 蒸留：「仕込み %s g」、区切りの行「区切り %d：%s」（選択：naphtha「ナフサ」、kerosene「灯油」、middle「中間油」、heavy「重油」）、釦「区切りを足す」「区切りを消す」。MutedLabel「隣の区切りを 1 つの受け器にまとめると、混ざった留分になります。途中で止めた分は釜に残り、あとで続けられます。」
- 乾留：「岩 %s g」、行「水蒸気に使う水 %s g」（岩 1 kg に 447 g）。
- 硫酸で洗う：選択「硫酸」（持ち込んだ酸も）、入力「油 1 L あたりの H₂SO₄ %s g」。
- 苛性ソーダで洗う：入力「油 1 L あたりの NaOH %s g」。
- 冷やして蝋を搾る：行「−3.3 ℃（26 °F）で 7 日冷やして搾ります。」
- 燃焼点を測る：行「試料 20 g（試験で燃えてなくなります）」。

## 材料と容器の名前
- 台帳の材料：
  - material.petroleum_naphtha「ナフサ」
  - material.petroleum_burning_oil「灯油」
  - material.petroleum_middle_oil「中間油」
  - material.petroleum_heavy_distillate「蝋を含む重油」
  - material.petroleum_fuel_residue「燃料の残油」
  - material.petroleum_still_coke「釜のコークス」
  - material.petroleum_still_residue「釜の残り」
  - material.petroleum_mixed_distillate「まとめて受けた留分」
  - material.petroleum_still_loss「蒸留のガスと損失」
  - material.petroleum_acid_sludge「酸の泥」
  - material.petroleum_spent_soda「使ったソーダ液」
  - material.petroleum_wash_soda「洗浄用の苛性ソーダ液」
  - material.paraffin_scale「粗いパラフィン蝋」
  - material.pressed_heavy_oil「蝋を搾った重油」
  - material.crude_retort_oil「乾留の粗油」
  - material.shale_retort_gas「乾留のガス」
  - material.spent_shale「乾留の残りの岩」
- 容器：crude_paraffinic「原油 A」、crude_naphthenic「原油 B」、crude_sour「原油 C」、rock_shale「油母頁岩」、rock_cannel「燭炭」、acid「硫酸」、soda「苛性ソーダ液」、water「水」、flask「フラスコ %d」、field「受け取った品 %d」、cut「受け器 %d」、residue「釜の残り %d」、oil「油 %d」、liquor「アンモニア水 %d」、spent「使った液 %d」、sludge「酸の泥 %d」、waste「乾留の残り %d」、scale「蝋 %d」、pressed「搾った油 %d」。番号は作った順（運転をまたいで通し番号）。

## 結果
- 見た目：crude_dark「黒っぽい粘い油」、wax_on_cooling「冷やすと蝋が出る」、retort_oil_green「緑がかった黒い油」、light_clear_liquid「軽く澄んだ液」、burning_oil_discoloured「黄色く濁った油」、burning_oil_sour「酸が残った油」、burning_oil_clear_pale「淡い色の澄んだ油」、heavy_oil「重く粘い油」、mixed_distillate「色の混じった留分」、black_residue「黒い残り」、still_coke「釜にこびりついたコークス」、wax_scale「白っぽい蝋の板」、pressed_oil「蝋を搾った油」、acid「無色で重い、油のような液」、soda「無色の液」、water「澄んだ液」、ammonia_liquor「アンモニアのにおいのする液」、spent_soda「濁った液」、acid_tar「黒いねばねばした泥」、oil_shale「黒褐色の層になった岩」、cannel_coal「黒く鈍く光る石炭」、spent_shale「灰色の焼けた岩」。
- 読み：「天秤 %s g」「比重 %s」「燃焼点 %s ℃」「温度 %s ℃」「加えた熱 %s kJ」。

## 断るときの文（通知）
input「入力を確かめてください。」、short「材料が足りません。」、composition「この油は、測ったことのある油と組成が違うため、計算できません。」、charge_range「仕込みの量が扱える範囲の外です。」、cut_order「区切りは軽い留分から順に並べてください。」、cut_absent「この油の測った記録には、その区切りがありません。」、receivers「受け器の数が扱える範囲の外です。」、not_oil「油を選んでください。」、not_liquid「液体を選んでください。」、not_rock「油母頁岩か燭炭を選んでください。」、rock_yield「この岩の組成では、乾留を計算できません。」、not_water「水を選んでください。」、water_short「水蒸気に使う水が足りません。」、not_distillate「留出した油を選んでください。」、already_acid_washed「この油はもう硫酸で洗っています。」、nothing_to_wash「この油には、硫酸で取る分がありません。」、not_acid「硫酸を選んでください。」、acid_weak「この硫酸は薄すぎます（74 % 以上が要ります）。」、acid_dose「硫酸の量が範囲の外です（油 1 L に H₂SO₄ 25.7〜53.4 g）。」、acid_first「先に硫酸で洗ってください。」、not_sour「この油には、中和する酸が残っていません。」、not_soda「苛性ソーダ液を選んでください。」、soda_dose「苛性ソーダの量が範囲の外です（油 1 L に NaOH 0.87〜1.74 g）。」、soda_short「苛性ソーダが足りません。」、press_temperature「蝋を搾る温度は、測ったことのある −3.3 ℃（26 °F）だけです。」、not_wax_stock「蝋を含む重油を選んでください。」、no_wax「この油には蝋がありません。」、fire_test_range「軽い油が多すぎて、燃焼点の記録の範囲の外です。」、not_lamp_oil「灯油を選んでください。」、fire_test_unmeasured「この油の燃焼点は、史料に測定がありません。」、mix_chemicals「薬品は、同じ薬品の上にだけ注げます。」、mix_unrefined「蒸留前の油は、同じ種類の蒸留前の油とだけ混ぜられます。」、same_container「同じ容器は選べません。」、container_busy「この容器は使用中です。」。送るとき：amount「量が範囲の外です。」、bench「この実験台には送れません。」

## 注意の文（MutedLabel）
- 「ナフサと乾留のガスは、とても燃えやすいです。」（常に）
- 「蒸留は、史料の留分の表からの集約です（成分ごとの平衡は計算していません）。区切りは表の節だけ選べます。」
- 「一部の油の酸の泥の割合と、燭炭の油の留分は、ほかの油の表からの類推（暫定）です。」
- 「硫酸の濃さの下限（74 %）は暫定の値です（史料の酸は約 93 % だけです）。」
- 「燃焼点は、測定のある灯油だけ測れます（史料は °F）。」
- 「乾留は、史料の 1 通りのやり方（油の段 約 480 ℃、下の段 約 700 ℃、24 時間）だけです。」

## 研究ノート
- 記録の手法の欄：「石油の蒸留」「乾留」「硫酸の洗浄」「蝋の圧搾」「燃焼点の試験」「比重の測定」。
- 事前予測：「予測する燃焼点 %s ℃」「予測する比重 %s」と既存の「予測の誤差上限」。証拠の根拠の原文：「燃焼点の試験」「比重の測定」。
- 測り方の確認は N2d の決まり（燃焼点と比重は器具の測定なので校正）。

## 確かめること
- 画面の操作だけで、蒸留 → 洗浄 → 燃焼点の試験まで進み、燃焼点の主張が検証済みに届く（独立に作り直した灯油で）。
- 拒否で状態が変わらない、決定論、古いセーブ、実験台へ送ったときだけ世界の在庫が減る。
- 撮影：蒸留の区切り、洗浄、蝋、乾留、燃焼点、送る画面、研究ノート（docs/godot/pet1c2-*.png）。

## PET1c-2 の確認への答え（2026-11-30）
- 温度の予測の幅の 10 % を ℃ の値にしたことは了承（[暫定]、0 ℃ の近くは器具の誤差の 5 倍が効く）。
- 受け取った原油の名前「原油（東 %s km・南 %s km）」、spent と waste の入れ替えも了承。
- 送れたときの通知：「%s %s g を実験台へ送りました。」
- 鉛室の工場の「実験台へ送る」も、画面の試験で押して確かめる。
