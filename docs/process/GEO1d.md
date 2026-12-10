# GEO1d — 長石・雲母と磁器の素地・釉：調べたこと、案（推奨つき）、段階

調査日：2026-12-10。基準：このブランチ（GEO1・GEO1m と main の 7d19814f を取り込み済み）。方針：`docs/design/geo1-granite.md` 末尾「GEO1d」。前提：[GEO1](GEO1.md)（5 章：長石・雲母は別の段階）、窯業の先例 [CER1a](CER1a.md)・[CER1b-1](CER1b-1.md)・[CER1b-2](CER1b-2.md)・[CER1d](CER1d.md)（ロット・実験台・窯の形）、`data/ceramics/kilns.toml`（ガラス窯と石灰窯）、`game/scripts/ceramics_panel.gd`（陶磁器の実験台）。画面の文は作らない（鍵の一覧は末尾、文は「（仮）」）。

区分：**[史料]**（頁で読んだ）／**[史料・OCR]**（OCR の文字だけ）／**[評価データ]**（USGS B2131 の評価値）／**[推算]**／**[暫定]**／**[簡略化]**／**[未確認]**。

## 0. 結論（先に）

1. **「陶磁器」の模型には、素地（粘土を焼いて固める）の模型がまだ無い。** 今の窯業は、ガラス（CER1b-1）と石灰の結合材（CER1b-2）と、その窯（CER1d）だけ。`ceramics_panel.gd` も、ガラスと石灰の台である。したがって GEO1d は、長石を足すだけでなく、**素地の焼成の中核（粘土・石英・長石 → 焼いて磁器）を新しく作る段階**になる。
2. **物質は USGS B2131 の評価値で足せる**（長石・白雲母・ムライト）。長石の融ける温度は B2131 に無い（印刷のとおり融点の欄が空）ので、**液相の量は [暫定] の模型**にする。出典のある比較点は NIST（旧 NBS）の Technologic Paper の磁器・半磁器の吸水（見かけ気孔率）だけで、**合わせ込まず、照らし合わせにだけ使う**。
3. **段階を 4 つに分ける**（5 章）。今回は GEO1d-1（物質と花崗岩の背景組成）・GEO1d-2（素地・釉の中核）・GEO1d-3a（実験台の操作）まで進めた（画面の GEO1d-3b は次）。資源・値段（GEO1d-4）は、鉱山の資源の種類を足す別の仕事なので、案だけ示して次に回す。
4. **古いセーブ・種 8141・決定論**：台帳に行を足すので台帳の内容のハッシュは変わる（置き換えてよい）。`Species` の末尾に足すだけで、保存の符号は変えない。地質・鉱床は触らない。

## 1. 今のコードの調査

| 項目 | 今 | GEO1d で触る所 |
|---|---|---|
| 熱化学 | `core/metallurgy/thermo.rs` の `Species`（21 種）。台帳 `usgs-b2131.toml` の `usgs.<名前>.{formation_enthalpy, heat_capacity, entropy, enthalpy_increment}` を読む。カオリナイトは 298〜800 K、石英は α・β | 末尾に `Mullite`・`Microcline`・`Albite`・`Muscovite`。台帳に同じ形で 4 物質 |
| 台帳の記録 | `data/ledger/*.toml`（`substance.kaolinite` は met1d2b.toml）。窯業の素材は cer1b1/cer1b2.toml | 新 `geo1d.toml`（記録：長石・白雲母・ムライト・素地・焼いた磁器・釉・長石の鉱石）。`check-ledger.py` を通す |
| ガラスのロット | `core/glass/lots.rs`（砂・ソーダ灰・石灰石・カレット）、`Lot::glass`（溶融の履歴） | 素地用のロット（粘土・長石・石英）を同じ流儀で |
| 窯業の台 | `lab/src/lime.rs`・`glass` の台、`godot/src/{glass,lime,ceramics}_session.rs`、`game/scripts/ceramics_panel.gd`（1137 行）| 素地の台：`Lab::new_porcelain`（予定）、`PorcelainSession`、画面は仮の文で既存の陶磁器の画面に足す |
| 花崗岩の背景組成 | `planet/sampling.rs::background_composition`：SiO₂ 70 %＋カオリナイト 30 %（GEO1a の簿記の代理 [暫定]） | 長石・白雲母・石英の実際の組成に置き換える（5 章 GEO1d-1） |
| 窯 | `data/ceramics/kilns.toml`：ガラス窯・石灰窯のみ。融剤の項目なし | 今回は触らない（磁器の窯は GEO1d-4 以降、案のみ） |

## 2. 出典と値

### 2.1 USGS Bulletin 2131（Robie & Hemingway 1995、公有、台帳の `usgs-b2131`）
原本は台帳と同じ（SHA-256 `ca89fc07…`）を取得して確かめた。印刷頁＝PDF 頁−6。

| 物質 | 式 | 298.15 K の ΔfH° | S° | 表の温度範囲 | 頁（印刷） |
|---|---|---|---|---|---|
| 微斜長石（カリ長石） | KAlSi₃O₈ | −3974.6 kJ/mol | 214.2 J/(mol K) | 298.15〜1400 K（三斜晶系） | 36（一覧）・366 |
| 曹長石（ソーダ長石） | NaAlSi₃O₈ | −3935.0 | 207.4 | 298.15〜1400 K | 37・373 |
| 白雲母（Al/Si 不規則） | KAl₂(AlSi₃O₁₀)(OH)₂ | −5974.8 | 306.4 | 298.15〜1000 K | 39・386 |
| ムライト | Al₆Si₂O₁₃ | −6819.2 | 275.0 | 298.15〜1800 K | 307 |

白雲母は不規則と規則（−5990.0）の 2 行があり、自然の花崗岩の白雲母として **不規則を使う** [簡略化]。サニディン（高温のカリ長石）の行もあるが使わない。**融点・融解熱の欄は長石・白雲母で空**（印刷にない）なので、長石の溶融は B2131 から評価できない。

### 2.2 NIST（旧 NBS）Technologic Paper（米国政府の公開資料）
- **T310**（Pressler & Shearer, *Properties of potters' flints and their effects in white-ware bodies*、1926 年 2 月。取得物の SHA-256 先頭 `97f92d4e…`、台帳 `nbs-t310-1926`）：表 8（OCR）に、同じ白物の素地の**見かけ気孔率（水に浸した吸水法）**。焼成のコーン（Orton）で、**石器質に近い「vitreous china」素地**：コーン 9 で平均 11.8 %（シリーズ 1）、コーン 11 で 0.35 %（シリーズ 2）・5.0 %（シリーズ 3、別の混ぜ方）、コーン 12 で 0.73 %（シリーズ 4：過焼成の兆し）。**半磁器（earthenware）**：コーン 9 で平均 17.9 %。素地の配合（表 7：フリント 36・長石・ボールクレー・チャイナクレー…）は OCR で行の名が落ちており、**量は読めるが行の名が確かでない [史料・OCR]**。
- **T80**（Klein 1916, *Constitution and Microstructure of Porcelain*）：長石・石英・粘土の素地の顕微鏡の観察（長石のガラス、ムライトの針、残る石英、閉じた孔）。**数の表ではなく定性的な根拠**として使う（焼いた磁器の中身＝ガラス＋ムライト＋残る石英＋閉じた孔）。
- **T17**（Brown & Murray 1913）：粘土のガラス化は、温度が同じなら時間とともに気孔率が下がり、**最初の速度が最大で次第に遅くなる**。磁器の素地ではなく構造用の粘土の表なので、**定性的な形だけ**（保持時間の飽和）に使う。
- コーンと温度の対応はこれらの取得物にない [未確認]。**温度は K で入力し、コーンの対応を内部の根拠にしない**（照らし合わせの点は、コーンの温度範囲を [暫定] で添える）。

### 2.3 入れていないもの
Schairer & Bowen（K₂O–Al₂O₃–SiO₂ の相図）などの液相線は、公有かどうか・内容を確かめていないので**使わない** [未確認]。長石–石英の共晶は、既存の知識として「約 990 ℃ 前後」と書けるが、頁を読んでいないので**データにせず [暫定] の設定値にする**（4.3）。

## 3. 案と決めること（推奨 A）

### 3.1 物質（長石・白雲母・ムライト）
- **A（推奨）**：USGS の行を台帳に足し、`Species` に 4 つ足す。花崗岩の背景組成（踏査）は、微斜長石・曹長石・石英・白雲母の質量割合に置き換える。花崗岩の長石のカリとナトリウムの比は [暫定]。
- B：台帳の記録だけ足し（熱化学なし）、素地の模型は元素の収支だけで作る。熱の検算ができない。

### 3.2 素地の模型
- **A（推奨）**：新しい `core/porcelain/`。素地＝カオリナイト・石英・長石（微斜長石・曹長石）・（白雲母）。焼成（温度 K と保持時間）で、(1) カオリナイトの脱水（約 823 K、CER1b-2 と同じ設定）→ (2) メタカオリンからムライトと余りの SiO₂（3 Al₂Si₂O₅(OH)₄ → Al₆Si₂O₁₃ ＋ 4 SiO₂ ＋ 6 H₂O、**反応熱は B2131 から約 +444 kJ（3 mol のカオリナイト）＝148 kJ/mol**）→ (3) 長石が溶けて**液相（長石のガラス）**を作る（4.3）→ (4) 冷却して、ガラス＋ムライト＋残る石英＋孔の焼いた磁器。元素・質量を保存し、水（脱水）を別に出す。
- B：焼成温度から吸水率を引く表だけ。化学の中身がなく、方針（クラフトの表にしない）に反するので推奨しない。

### 3.3 液相と吸水（暫定の模型）
- **A（推奨）**：液相の量は、長石の量に対する**溶融の割合 f(T)**（共晶の温度 `T_e` から `T_full` まで直線で 0→1、保持時間で飽和する形：T17 の定性的な形）に、溶けた長石に溶け込む石英の割合を足したもの [暫定]。**見かけ気孔率（吸水率）**は、乾いた成形体の気孔（成形の密度から）が、液相の体積に比例して詰まる [簡略化]。液相が多過ぎる（過焼成）と泡で気孔が戻る、または軟化して変形する印を出す（T310 の 12 コーンの兆しの定性）。**数は T310 の点に合わせ込まない**。照らし合わせ（試験）：磁器質の素地を高い温度で焼くと吸水率が 1 % 以下になること、低い温度では 10 % 以上であること、半磁器（長石が少ない）は同じ温度で吸水が大きいこと。
- B：液相を熱力学の溶液模型で計算する。K₂O–Al₂O₃–SiO₂ の液体の評価データがなく、[未確認] の範囲を超えるので推奨しない。

### 3.4 釉
- **A（推奨）**：釉は「長石＋石英（＋石灰）の粉を水に溶いて素地にかけて焼く」。**釉の層も同じ液相の模型で**扱い、液相が十分になる温度で素地の表面を封じ、**吸水が下がる**。外見は「ガラスの膜ができた・ざらざら・流れた」の観察だけで、真の組成は出さない。[簡略化：膨張率の差による貫入（ひび）は評価しない、ガラス実験台の徐冷の割れと同様に未評価]。
- B：釉を別の模型で作る。釉は 1 回の焼成で素地と一緒に焼く（本焼）ので、同じ模型のほうが保存則を保ちやすい。

### 3.5 操作と実験台
- **A（推奨）**：既存の流儀（`SampleLot`・`WeighLot`・`ReceiveLot`）に、素地の台の操作：`MixBody`（配合を練る）、`FireBody`（焼く：温度 K・保持時間）、`GlazeBody`（釉をかける）、`ObservePorcelain`（観察：色・音・割れ・透け）、`TestAbsorption`（吸水を測る：沸騰して浸す。結果は測定の誤差つき）。操作の時間は入力から決める（RT1）。画面は既存の陶磁器の画面に、台の切り替えとして足す。
- B：この段階では画面を作らず境界（Godot の session）までにする。**状況により B にとどめる**（時間が足りないときは境界までで止め、画面の文の鍵だけ先に一覧にする）。

### 3.6 資源と値段（GEO1d-4、案のみ）
- 長石・白雲母は花崗岩・ペグマタイトの資源。`ResourceKind` に長石を足し、地域 2 の花崗岩の中に「長石の鉱床」（`Mineral::Pegmatite`）を足し、鉱山・倉庫・ECON の値段を足す必要がある。範囲が大きい（planet・economy・godot・画面）ので、**素地の模型が通った後の別の段階**にする。値段は ECON の台帳（`data/economy/*.toml`）の流儀で、出典のある値だけを入れる（出典が無ければ [暫定]）。

## 4. モデルの詳細（GEO1d-2）

### 4.1 ロット
カオリナイト（粘土）、微斜長石・曹長石（長石の粉）、石英（フリント）、白雲母を、質量割合で量り、**素地のロット**（`material.porcelain_body`）に混ぜる。水を加えて成形する（含水量は気孔の初期値に使う）。

### 4.2 焼成の段階（実装する順）
1. 乾燥・脱水（〜約 823 K）：カオリナイトの OH を失い、水が出る（CER1b-2 の設定 `clay_dehydroxylation_k`）。
2. ムライト化と余りの SiO₂：上の化学量論。ムライトの量は元素の収支で決まる（Al₂O₃ はすべてムライトか長石のガラスに入る）。
3. 長石の溶融：`f(T)`（4.3）。液相に入る SiO₂・Al₂O₃・K₂O・Na₂O を元素の収支から求める。
4. 保持時間による飽和：1−exp(−t/τ)（T17 の定性的な形）。
5. 冷却：液相はガラスのまま（結晶化は評価しない [簡略化]）。

### 4.3 [暫定] の設定（`data/porcelain/porcelain.toml` に置く、測定値ではない）
`T_e`（長石の溶融の始まり）、`T_full`（長石が全部溶ける）、`τ`（保持時間の目安）、液相に溶ける石英の最大割合、成形体の気孔率の初期値、過焼成の液相の限界、吸水測定の誤差。**どれも出典のある実測ではない**と注記し、数は 4 章の試験の照らし合わせで「合わせ込まない」。

### 4.4 適用範囲
炉の温度は 298.15 K より上、1800 K まで（ムライトの表の上端）。長石の B2131 の表（1400 K まで）より上は熱を評価しない [簡略化：液相の熱は評価せず、保存するのは元素と質量]。素地に有機物・炭・金属が混じる場合は断る。

## 5. 段階

| 段階 | 内容 | 確かめること |
|---|---|---|
| **GEO1d-1** | 物質：長石・白雲母・ムライトの台帳の記録・USGS の値・`Species`、花崗岩の背景組成を実際の鉱物に | 台帳の検査、標準生成エンタルピーの反応熱（カオリナイト→ムライト＋SiO₂＋H₂O の +444 kJ/3 mol）、花崗岩の踏査、決定論、種 8141 の鉱床が動かない |
| **GEO1d-2** | 素地の焼成の中核（`core/porcelain/`、`data/porcelain/porcelain.toml`）：配合・焼成・液相・気孔・過焼成、元素の保存 | 保存、決定論、適用範囲外の拒否、低温で多孔・高温で緻密・長石が少ないと多孔 |
| **GEO1d-3a**（済） | 釉、実験台（`Lab`）の操作、`Lot` の状態 | 台の再生の一致、保存と読み直し、n2d・w2 |
| **GEO1d-3b**（済） | Godot の境界（`ceramics_session`）、画面（仮の文）、研究の作業の列・研究ノート | 台の再生、Godot の陶磁器の試験 |
| **GEO1d-4**（済：資源・値段） | 資源（花崗岩のペグマタイトの長石の鉱床）、鉱山・倉庫、ECON の値段 | 地質と鉱床の整合、種 8141 の鉱床、古いセーブ、価格の出典 |
| **GEO1d-5**（実施済み：[GEO1d5](GEO1d5.md)。立地の比較は未） | 磁器の窯（工業の窯の型）、立地の比較。大きいので分けた | 素地の焼成の模型を使う窯の収支、保存則 |

## 6. 質問（Orca で送る）

推奨はすべて A。**答えを待たずに GEO1d-1 から進める。**

1. 素地の模型を新しい `core/porcelain/` として作る（3.2 A）か。
2. 液相・気孔の数は [暫定] の設定とし、NIST T310 の点は照らし合わせだけに使う（3.3 A）か。
3. 釉は同じ液相の模型で扱う（3.4 A）か。
4. 資源・値段・窯は GEO1d-4 として別にする（3.6）か。
5. 実験台の画面は、時間が足りなければ境界（Godot の session）までにする（3.5 B）か。

## 7. 回答と実装の記録

### 7.1 回答
コーディネーターの答え：1〜5 すべて A。T310 は NBS の公開の技術報告として照らし合わせだけに使う（NIST の新しいデータベースの値は使わない）。暫定の数は台帳・記録に暫定と明記する。→ 台帳 `nbs-t310-1926` の scope に「比較だけで値は使わない」と書き、`data/porcelain/porcelain.toml` の先頭と各項に [provisional] と書いた。

### 7.2 実装した内容

**GEO1d-1（物質）**
- 台帳：`usgs-b2131.toml` に微斜長石（印刷 p.366）・曹長石（p.373）・白雲母（Al/Si 不規則、p.386）・ムライト（p.307）の ΔfH°・Cp・S・(H−H298)/T×T の表（原本 PDF を取得し、台帳の SHA-256 `ca89fc07…` と一致を確かめた。各行で S = (H−H298)/T ＋ −(G−H298)/T を機械で確かめた）。記録 `data/ledger/geo1d.toml`（4 物質＋素地・焼いた磁器・釉・原料の 4 材料、出典 `nbs-t310-1926`）。`Species` に末尾追加（`Microcline`・`Albite`・`Muscovite`・`Mullite`）。
- 花崗岩の踏査の背景組成：GEO1 の石英＋カオリナイトの代理を、石英 30 %・微斜長石 35 %・曹長石 30 %・白雲母 5 %（質量）に置き換えた [暫定：花崗岩の教科書的な構成。斜長石は曹長石で代表し、カルシウムは持たない、雲母の鉄・マグネシウムも持たない＝簡略化]。`Substance` に末尾追加（`Microcline`・`Albite`・`Muscovite`）。地質・鉱床の生成は触っていない。
- 反応熱（298.15 K、B2131 の ΔfH°から）：カオリナイト → コランダム＋2 石英＋2 水蒸気 ＝ **+138.3 kJ/mol**、3 カオリナイト → ムライト＋4 石英＋6 水蒸気 ＝ **+444.2 kJ**（148.1 kJ/mol カオリナイト）。文献の脱水の吸熱（約 150 kJ/mol 付近）と同じ桁 [比較。合わせ込みなし]。

**GEO1d-2（素地と釉の中核）** `core/src/porcelain/`、設定 `data/porcelain/porcelain.toml`
- `fire(body, settings)`：カオリナイトの脱水（823 K〜）、ムライト化（`1 − exp(−保持/τ)` と温度の傾斜）、長石・白雲母（1123 K〜）の溶融（開始 1273 K〜全部 1623 K [暫定]、保持時間で飽和）、融けた長石が余りの SiO₂（粘土のものから先に、次に石英）を溶かし込む、石灰（白亜）は 1161 K 以上で石灰になり融剤として融ける。結晶は残す（ムライト・クリストバライト・残るコランダム・石英・溶け残りの長石・雲母）。ガラスは K₂O・Na₂O・CaO・Al₂O₃・SiO₂（酸化物基準、`GLASS_PHASE`）。**毎回、元素の保存を検査**し、返すのは水と CO₂ だけ。
- 気孔：開いた気孔 ＝ 乾いた素地の気孔 30 % × exp(−液相の体積割合／0.05)、閉じた気孔 2 %（液相が 45 % を超えると膨れ、60 % を超えるとだれる）。密度は B2131 のモル体積から（石英 2648 など）、ガラスは 2400 kg/m³ [暫定]。吸水率（質量 %）・吸水の区分・見た目（音が澄む・透ける・艶）は backend の真値から作る。
- 釉：`glaze(piece, glaze_lot, settings)` は焼いた素地にかける。釉の層は同じ溶融の模型（薄い膜は保持時間の目安 1800 s [暫定]）で、石灰が溶ける範囲を下げる（CaO の質量割合 × 600 K [暫定]）。溶けた割合が 0.5〜0.9 のあいだで膜が表面を閉じ、素地の開いた気孔が釉の分だけ塞がる。素地の質量の 1 %（未満は膜にならない）〜 12 %（超えると流れ落ちるので断る）。[簡略化：膨張率の差による貫入・本体のそれ以上のガラス化は評価しない]
- `Lot::porcelain: Option<Box<FiredState>>`（空なら保存に出ない。ほかのロットのバイトは変わらない）。
- **実験台**（`lab/src/porcelain.rs`）：`Lab::new_porcelain`、操作 `AddToBody`・`AddToGlaze`（量る）・`FireBody`（焼く）・`GlazePiece`（釉をかけて焼く）・`ObservePorcelain`（観察：状態・音・透け・艶）・`TestAbsorption`（乾いた質量と煮て浸した質量の 2 回の天秤の読み）。真値は `Warning::Porcelain` に入り `player_view` で伏せる。操作の時間は入力から（焼成は昇温・降温の速度と保持、吸水試験は 8 時間 [暫定]）。再生は `MODEL_TAG` で台を選び、`data_fingerprint()` は porcelain.toml の FNV。

### 7.3 照らし合わせ（合わせ込まない）
NIST T310（OCR）の見かけ気孔率：vitreous china の素地はコーン 9 で平均 11.8 %、コーン 11 で 0.35 %（別の混ぜ方の系列 5.0 %）、コーン 12 で 0.73 %（過焼成の兆し）、半磁器はコーン 9 で 17.9 %。コーンの温度は取得物に無く、素地の配合の行の名も OCR で確かでない。模型の確かめ（`core/tests/all/geo1d_porcelain.rs`）は**順序と桁**だけ：温度が上がるほど吸水が単調に下がり（1273 K で 10 % 超、1623 K・3 h で 0.5 % 未満）、保持が長いほど下がり、長石の少ない素地は同じ焼成で開いたまま、液相が多過ぎると膨れてだれる、釉は溶けた分だけ表面を閉じる。

### 7.4 確かめたこと
| 項目 | 結果 |
|---|---|
| 元素・質量の保存 | 試験 `a_firing_keeps_the_elements_and_the_mass…`（温度 373〜1700 K、保持 0〜20 h、白亜入りも）、釉の質量の収支、実験台の収支（試験と `Lab::execute` の元素の検査）が通る |
| 決定論 | 同じ入力の 2 回の焼成が完全に等しい。実験台の記録は JSON を介して再生し、状態が一致 |
| 古いセーブのバイト一致 | 基準 `7d19814f`（main）の一時の作業ツリーを `/dev/shm` に作り（別の target、増分なし）、種 8141 の世界（地域 3 の炭鉱・地域 2、3 を調査し開設）を 2 日目と 27 日目に保存。今の版で 2 日目のセーブを読み（台帳の内容のハッシュは置き換え）、**往復でバイト一致**、25 日進めて**基準の 27 日目のセーブと完全に一致（2,737,149 バイト）**。ハッシュが違うことを確かめて同じビルドでないことを担保。一時の作業ツリーと target は消した |
| 種 8141 の鉱床 | 地質・鉱床の生成コード（`world/src/generation.rs`、`planet/src`）は GEO1m `74a47a38` から**差分なし**（差は `material.rs`・`sampling.rs` だけ）。w4 の基準（全 6 地域の地質・鉱床・初期質量を含む）の試験が通る |
| 試験（触った所） | core lib 25、core `geo1d_porcelain` 12、`cer1b1_glass` 14、`cer1b2_lime` 10、`ledger` 5、world 52＋1、lab `geo1d_porcelain` 3＋`cer1b` 9、planet `geo1_granite` 5・`w4` 2・`regions_w1_2` 9・`met5` 4、godot lib `ceramics` 3 |
| clippy・fmt | `cargo clippy --workspace --all-targets -- -D warnings` と `cargo fmt --all -- --check` が通る（`Operation::ReceiveLot` が `Lot` の増加で lint の差 200 B を超えたので `Operation` に理由つきの `allow`） |
| 台帳・画面の文 | `python3 tools/check-ledger.py`：PASS（2709 記録・133 出典）。`python3 tools/check-ui-text.py`：PASS（7317 鍵・未登録の日本語 0） |
| Godot | `tools/test-godot.sh --only n2d,w2`：N2D PASS 635 checks（陶磁器の実験台を含む）、W2 PASS 88 checks |

### 7.5 GEO1d-3b・4 の実装（2026-12-11）

**GEO1d-3b（画面）**
- 境界 `ceramics_session.rs`：`Side::Porcelain`（鍵の接頭 `por`、JSON の種類 `porcelain`）。`CeramicsFile` に `porcelain`（台の記録）・`porcelain_claim`（主張）を足したが、どちらも空なら JSON に出ない（古い保存はバイトが変わらない）。操作の列は `body`・`glaze_mix`・`fire_body`・`fire_glaze`・`observe_porcelain`・`weigh_porcelain`・`absorption`。`public_state` に `porcelain`（ロット・素地・釉・今の焼いた素地・見た目・量った値・吸水の 2 回の読みと %）。**モデルの数（液相の割合・気孔など）は渡さない**（試験 `porcelain_round_shows_readings_and_looks_but_no_model_numbers`）。断りの文は `ceramics_porcelain.rs::refusal` の符号（short・kiln_range・bloats・too_much_glaze・not_glazable・unsupported・no_piece・no_body・no_glaze・occupied）。
- 研究の作業の列：`PlayerOperation` に `AddToBody`・`AddToGlaze`・`FireBody`・`GlazePiece`・`ObservePorcelain`・`TestAbsorption`（読むだけの 2 つは READ、量る 2 つは Moving、焼く 2 つは Making）。研究ノートの方法名は `saved.rs`（`PORCELAIN_FIRE`「素地の焼成（{temperature} ℃、{minutes} 分）」・`PORCELAIN_GLAZE`「釉の焼成…」・`PORCELAIN_ABSORPTION`「磁器の吸水の試験」）。保存の原文は固定の日本語で、画面では `saved_text.gd` が下の鍵（仮）に写す。`docs/text/inline-exceptions.json` に `saved_gd` 5 件。
- 画面 `ceramics_panel.gd`：3 つめの切り替え「磁器」。左：素地の配合（カオリン 500・珪石 250・カリ長石 250・ソーダ長石・雲母・白亜の各行、既定は g）と釉の配合、倉庫の材料（長石の行はペグマタイトの鉱石、珪石の行は川砂）から選べる。中央：素地を焼く（既定 1000 ℃・180 分）・釉を焼く（既定 1300 ℃・120 分）・観察・量る・吸水の試験。結果欄：見た目の文、量った値、吸水の 2 回の読みと吸水率。**見た目の整え（重なり・幅）はしていない**。
- 試験：Rust `ceramics` 5（磁器 2＋ガラス・石灰 3）、Godot `sandbox-1`（陶磁器の部分に磁器の往復を追加）。

**GEO1d-4（資源・値段）**
- 地質・鉱床：`Mineral::Pegmatite`（母岩は花崗岩、主成分は微斜長石）。`COAST_DEPOSITS` の**末尾**（砂錫の後）に独自の乱数列で追加（`own_stream`・`apart`）したので、**既存の鉱床の乱数も位置も動かない**。長石 55〜75 %（カリ長石：曹長石 = 3：1）、残りは石英 75 %・白雲母 25 %、質量 0.2〜0.6 Mt、地表（深さ 0）。いずれも **[暫定・簡略化]**（実際のペグマタイトは小さく、組成は不規則）。新しい世界だけ：古いセーブは鉱床を保存しているので増えない。ペグマタイトの「隠し」の規則は他の鉱床と同じ（踏査・探査で初めて分かる）。
- `ResourceKind::FeldsparOre`（地域 2 の資源一覧に追加）。古いセーブの資源一覧の検証は `before_geo1d` の分岐で通す。
- 鉱山：`mine.rs` に `lot_supported`・`lots_only`・`mining_method`（露天）、鉱石のロット `material.pegmatite_ore`（台帳 `geo1d.toml`）、成分は微斜長石・曹長石・白雲母を磁器の台が受ける `Component::Phase` に、`ANALYSED_SUBSTANCES` に 3 物質。踏査の名前は `RUST_WORLD_MINERAL_PEGMATITE`（仮）、資源の名前は `planet.resource.feldspar_ore`（仮）。
- 値段：`data/economy/ceramic-raw-markets.toml`（新）と ECON の台帳 `price-eras.toml` に `crude_feldspar`（0.607 銀/kg）・`ground_feldspar`（1.087 銀/kg）。出典は Bastin 1910, USGS Bulletin 420 p.21（頁の画像で数字を確認。公有）：コネチカットの粗長石 No.2 3.50〜4.00 ドル/long ton、粉砕 No.2 5.50〜6.50 ドル/short ton、中央値を金平価 164.39 で換算。**[推算・暫定]**（`method = pending`、基準の時代の価格は未取得）。この値段を読む市場はまだ無い（磁器の窯が来てから）。

**GEO1d-3b・4 で確かめたこと**
| 項目 | 結果 |
|---|---|
| 古いセーブのバイト一致 | 基準 `8878c497`（main）の一時の作業ツリーを `/dev/shm` に作り（別の target、増分なし）、種 8141 の世界（地域 2・3 を調査し開設、地域 2 の錫石鉱山と地域 3 の炭鉱を建てて採掘）を 2 日目と 27 日目に保存。今の版で 2 日目のセーブを読み（台帳の内容のハッシュ `ff0357bf…` → `ed16158c…` は置き換え）、**往復でバイト一致**、25 日進めて**基準の 27 日目のセーブと完全に一致（2,742,909 バイト）**。古い世界にペグマタイトは無く、今の新しい世界にはある。一時の試験・作業ツリー・target は消した |
| 種 8141 の既存の鉱床 | `met5_deposits::the_older_deposits_of_the_default_seed_stay_where_they_were`（全地域の既存の鉱床の FNV を、新しい鉱床を除いて照合）が通る。新しい鉱床は砂錫の後の独自の乱数列 |
| 隠し鉱床の規則・地質 | `geo1d4_pegmatite`：300 の種と 3 つの特別な種で、ペグマタイトは 1 個、花崗岩の上、ほかの鉱床と重ならず、中心を踏査すると見つかる。ほかの地域には無い。w4 の基準（`w4-6-regions.json`）は地域 2 の鉱床・報告・初期質量の差だけを再生成（`PROC5_W4_SNAPSHOT`）し、他の部分は変わらない |
| 試験（触った所） | planet `geo1d4_pegmatite` 2・`geo1_granite` 5・`met5_deposits`・`met6_deposits`・`regions_w1_2`・`w4`・`w4_1`・`mine1`・`world`、world `region`、economy lib `mine` 28・`econ3_price_eras` 4、lab `geo1d_porcelain` 3（測定の時刻の検査を追加）、research lib＋`work::` 37、godot lib `ceramics` 5 |
| 見つけた誤り | 吸水試験の 2 つの天秤の読みの時刻が、記録の検証（「測定の時刻は工程の時刻と一致」）に合わず、研究の作業の完了で日が進まなくなった（Godot の `sandbox-1` で発見）。2 つとも工程の終わりの時刻にして直し、`geo1d_porcelain` に全操作の測定時刻の検査を足した |
| Godot | `tools/test-godot.sh`：`sandbox-1` PASS（1097 checks、磁器の往復を含む）、`w2` PASS 88（地域 2 の資源の期待値に `feldspar_ore` を足した）、`w3` PASS 647、`n2d` PASS 635 |
| 台帳・画面の文・書式 | `python3 tools/check-ledger.py` PASS（2710 記録・134 出典）、`python3 tools/check-ui-text.py` PASS（7380 鍵・未登録の日本語 0）、`cargo fmt --all -- --check` 通る |

**液相線の出典（確認）**：Day & Allen, *The Isomorphism and Thermal Properties of the Feldspars*, Carnegie Institution Publ. 31（1905、公有、台帳 `carnegie-pub31-1905`）。天然の微斜長石の粉は約 1000 ℃から焼結、1075 ℃で塊、1150 ℃で軟化、1300 ℃で粘い液（熱の出入りは見えない、p.28）、曹長石は 1100〜1125 ℃で最初のガラス・1200〜1250 ℃でも結晶片が残る（pp.49–51、74）。**溶融は約 150 K に広がりゆっくり**。模型の開始 1273 K→全部 1623 K（[暫定]）と順序・幅が合う（合わせ込まない）。NIST の新しいデータベースの値は使っていない。

### 7.6 残り・次の段階
- **GEO1d-5（磁器の窯・立地）**：磁器の窯・磁器の市場は [GEO1d5](GEO1d5.md) で実施。立地の比較は未。以下は実施前の案：工業の窯の型（`data/ceramics/kilns.toml`・`economy/src/regional/works/kilns.rs`）に素地を焼く窯を足し、燃料の熱収支（ガラス窯・石灰窯と同じ流儀）、市場、倉庫の材料から素地を混ぜる流れ、立地の比較（長石の鉱山と粘土・燃料の位置）が要る。planet・economy・godot・画面にまたがり大きいので、**この段階では作らず別の段階に分けた**。
- 長石・白雲母・ムライトの熱容量は 1400 K・1000 K までで、焼成の熱は評価していない（反応熱は 298.15 K だけ）。
- 粘土（カオリン）の鉱山は無い（`Mineral::Clay` はロットに未対応）。素地のカオリンは標準の原料から使う。

## 8. 画面の鍵の一覧（文は「（仮）」）

GEO1d-3b・4 で足した鍵（文はすべて「（仮）」、`game/text/ja.csv`）：

- 切り替え・名前：`ceramics_panel.tab.porcelain`、`ceramics_panel.name.{kaolin,flint,potash_feldspar,soda_feldspar,mica,whiting,body,glaze,porcelain_piece,pegmatite}`
- 配合・操作：`ceramics_panel.porcelain.{body,glaze,kaolin,flint,potash_feldspar,soda_feldspar,mica,whiting,weigh_body,weigh_glaze,body_guide,glaze_guide,fire_body,fire_glaze,absorption}`
- 見たもの：`ceramics_panel.porcelain.observation`、`…condition.{raw,underfired,mature,bloated,slumped}`、`…ring.{dull,clear}`、`…light.{through,blocked}`、`…gloss.{bare,rough,matt,glossy}`、`…absorption_result`、`…predict`
- 断り：`ceramics_panel.porcelain.refusal.{no_body,no_piece,no_glaze,kiln_range,bloats,too_much_glaze,not_glazable,unsupported,occupied}`
- 注意書き：`ceramics_panel.porcelain.note.{liquid,absorption,glaze,amount,heat}`
- 研究ノート（保存の原文を写す表示）：`saved_text.ceramics.{porcelain_fire,porcelain_glaze,porcelain_absorption,prediction_porcelain_mass,rationale_porcelain_mass}`
- 資源・踏査：`planet.resource.feldspar_ore`、`RUST_WORLD_MINERAL_PEGMATITE`
