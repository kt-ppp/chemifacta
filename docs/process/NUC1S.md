# NUC1S・ELEC4S 核とアルミニウムの画面

対象：NUC1a〜1f（放射能の実験台、ウラン・モナズ石・ラジウムの工場、処分）と ELEC4-1〜4（アルミニウムの実験台、電解所、アルミナの工場）の画面。文は docs/design/nuc1-nuclear.md「核の画面の文言」、docs/design/elec1-electrochemistry.md「ELEC4 の画面の文言」、docs/design/econ3-price-eras.md「市場の画面の値段の年代の注」と、コーディネーターの回答のとおり。

## 1. 作ったもの

### 実験台

| 画面 | タブ |
|---|---|
| 化学の実験 | 放射能（`game/scripts/nuclear_view.gd`。ADV1S の統合でタブに入れた） |
| 電気の実験 | アルミニウム（`game/scripts/aluminium_view.gd`） |

- 接続層は `NuclearSession` と `AluminiumSession`。操作は既存の研究作業の流れ（依頼 → 日数が過ぎると結果）。
- 真の計数率・核種の量・組成は返さない（AGENTS 3.3）。
- 被ばくは「分ける」「量る」ごとに自動で記録する（作業者「実験の担当者」、場所「実験台」）。距離 0.5 m は [暫定] で、記録の条件に持つ（画面には出していない）。
- 「電気を流す」の間は、流し始めの温度での壁の熱損失の分を炉が出し続ける（回答 Q2）。

### 工場・立地・市場

- ウランの工場・モナズ石の工場・ラジウムの分離室：建設、日々の記録、換気・遮蔽・距離・交代の人数・受け皿・囲い、床の汚れと掃除、被ばくの記録、放射性の廃棄物の保管と処分。年の線量限度はゲーム上の設定である注を常に出す。
- アルミニウムの電解所とアルミナの工場：建設、日々の読み、アルミナの工場の溶解の温度と洗浄の段数。
- 施設の一覧、地図の記号と凡例、倉庫の市場、値段の年代の注、事故の記録の工場の種類。
- 立地比較：ウラン・モナズ石・ラジウム（原料 1 t あたり）と、アルミニウム（金属 1 t あたり、動力は蒸気か水車）。アルミニウムからは建設の欄へ移れる。

地図の記号：▶ ウランの工場、◀ モナズ石の工場、◌ ラジウムの分離室、☗ アルミニウムの電解所、◥ アルミナの工場。

### 化学・世界の層で変えたもの

| 変更 | 理由 |
|---|---|
| `lab/src/nuclear.rs`：測定の読みの分解能を正の値にし（1/秒数、または不確かさの 1/10 [暫定]）、時刻を数え終わりにした | 分解能 0 の読みは研究ノートに入らず、時刻が数え始めだった |
| `planet/src/aluminium_site.rs`：食塩を探さない呼び出しにした | 電解槽は食塩を使わないのに、食塩の出どころがないと費用が出なかった（コーディネーターの指示） |
| `planet/src/world.rs`：`set_nuc_ventilation` を足した | 画面から換気を変えるため |
| `research`：実験台の鍵 `aluminium`・`radiation`、放射能の記録の手法の名前、核の計算の操作（正味・当てはめ）は作業時間なし | 画面の研究作業 |

## 2. ADV1S との統合で直したもの

- 地図の記号：ADV1S の ⊕（蓄電池工場）・▣（ケイ素の電気炉）は石油の凡例の油井・採掘場と重なり、main の時点で TXT2 が落ちる状態だった。∥ と ⬚ に変えた（ADV1S.md と設計の文書にも書いた）。TXT2 の記号の数は 51 にした。
- 放射能の画面の上付きのマイナス（⁻）は同梱フォントにないため、負の指数は「×10^−7」の形にした。
- 半減期が「日」なのに不確かさが「秒」だったので、同じ単位にそろえた。

## 3. 確認してほしい点

- 水車の立地比較は、その日の川の流量で決まる。渇水の時期はどの地点も費用が出ず、「石炭（水車なら川）を調べるまで見積もれません」と出るが、本当の理由は流量不足である。食塩電解・ケイ素の比較も同じ作り。流量不足の文を足すか、年平均の流量を使うかを決める必要がある。
  - 2026-12-08（ADV1f-4S）：流量が足りないときの文を分けた（[ADV1f4S.md](ADV1f4S.md)）。
- 設計の断りの文「同じ場所に動力所がありません。」は出る場面がない。建設は断られず、動力がないと「動力所の直流がないため、止まっています。」で止まる。
- 核の工場の量の欄は「1 日に扱う原料 %s kg」を使い回した。核の立地比較に建設のボタンはない。処分の欄は各核の工場の下に出す。
- 「アルミナを分析する」「氷晶石比を分析する」は、どちらも同じ浴の分析を実行する。
- 放射能の分離は、選んだ元素がすべて沈殿に移る簡略化。吸収板の厚さはゲーム上の値。
- 天秤の不確かさが「± 0.000000 kg」と出る（見た目の調整の一覧に入れる）。
- 放射能の画面のなかった版のセーブに放射能の記録はないので、読みの分解能の変更で再現できなくなる記録はない。
- Bayer の実験台の画面は今回の範囲外で、保存する手法の名前は TODO のまま（`research/src/saved.rs` の `BAYER_*`）。

## 4. 決まっていない文（TODO）

| 場所 | 鍵 |
|---|---|
| 放射能の画面 | `nuc_panel.range.gamma_energy`・`range.points`・`sample.solid`・`sample.liquid`・`separate.elements`・`absorber.paper`・`absorber.card`・`absorber.aluminium_foil`・`fit.floor` |
| アルミナの工場 | `works.name.alumina_works`・`works.al.alumina.description`・`.rate`・`.digestion`・`.stages`・`works.al.row.soda`・`.red_mud`・`works.al.reason.no_bauxite`・`works.legend` のアルミナの工場 |
| 核の工場 | `works.nuc.dispose`（処分のボタン） |
| 立地比較 | `location_study.nuc.unestimated` |

## 5. 検証（2026-12-08）

| 項目 | 結果 |
|---|---|
| Godot の新しいスイート `nuc1s` | 通過（画面ありで撮影すると 494 件） |
| Godot `w3` | 647 件通過（施設の名前の一覧に 5 つ足した） |
| Godot `adv1s`・`txt2`・`elec2d`・`met2s2` | 通過 |
| `cargo test`：research・lab（単体と統合）、godot（単体）、planet（単体と nuc・elec・adv1 の統合） | 通過 |
| `cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check` | 通過 |
| `python3 tools/check-ui-text.py` | 通過 |
| 古いセーブ | 作業前の main（4638848）を `/dev/shm` でビルドし、製薬と食品の実験の記録・工場・未完了の研究作業を含むセーブを作成。今の版で読み込んで保存し直したもの、30 日進めたものは、どちらも作業前の版と**バイト一致**。一時の作業ツリーは削除した |

## 6. スクリーンショット（`tools/capture-nuc1s.sh`）

docs/godot/ の次の画像。

- 実験台：`nuc1s-radiation-notebook.png`・`nuc1s-radiation-fit.png`・`nuc1s-aluminium-result.png`
- 立地比較：`nuc1s-study-uranium.png`（ラジウムの分離室の結果）・`nuc1s-study-aluminium.png`・`nuc1s-study-aluminium-water.png`
- 工場：`nuc1s-works-map.png`・`nuc1s-works-uranium.png`・`nuc1s-works-uranium-safety.png`・`nuc1s-works-disposal.png`・`nuc1s-works-form-alumina.png`・`nuc1s-works-aluminium.png`
- 市場：`nuc1s-market-uranium.png`
