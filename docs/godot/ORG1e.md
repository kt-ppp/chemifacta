# ORG1e 有機の実験の画面（分留）

設計：[docs/design/org1e-screens.md](../design/org1e-screens.md)
中核：[docs/core/ORG1c.md](../core/ORG1c.md)

## 実装

1. **実験台とワークスペースの接続**
   - [lab_bench.gd](../../game/scripts/lab_bench.gd) の「実験の画面 ▾」に「有機の実験」を足した（`OpenOrganic`。「電気の実験」の次、全 9 項目）。
   - [notebook_workspace.gd](../../game/scripts/notebook_workspace.gd)：`organic` のセッション、初期化、保存と読み直し（`organic_json`）。
   - [sandbox_workspace.gd](../../game/scripts/sandbox_workspace.gd)：`PANELS` と `panel_session` に `organic`。
   - 研究の列（`crates/chemifacta-research`）：パネル `organic`、記録の手法「タールの分留（%s）」「アルコールの分留」「塔の段数の測定」「比重の測定」、有機の 7 操作、加熱の燃料の購入。段数の計算は台の時間を使わない。

2. **画面（[organic_panel.gd](../../game/scripts/organic_panel.gd)）**
   - 上に「タールの分留」「アルコールの分留」「塔の段数を測る」の切り替え。本文は「試料と配合」「操作」「研究ノート」の 3 列。下書き、研究の作業、作業スレッドの見込みは ELEC1c と同じ形。
   - 左：容器の選択、量る、観察する、持っている容器と残り（名前と質量を 2 列に分けた）。
   - 中：タブごとの操作、下書き、作業ごとの結果（「%s（第 %d 日）」、新しい順に 3 つまで）、タブごとの注記。
   - 右：主張、事前予測（「予測する理論段 %s 段」と誤差の上限）、証拠の種類、直近の記録。証拠は新しい記録の段数の計算を選び、なければ比重から濃さを出した読みを選ぶ。
   - 結果の行は**実行した順**に並べる。1 つの作業に分留と全還流があるときなど、作業の名前だけではどの運転かわからない行の前には、操作の名前（「分留する」「全還流して少し取る」）を小さく出す。
   - 天秤は**注いだ量**を量るので、行は注いだ元の名前で出す（「エタノール　天秤 50.01 ± 0.006 g」）。

3. **文言・保存する原文・研究ノート**
   - [ja.csv](../../game/text/ja.csv)：設計の文をそのまま入れた。ほかに、研究ノートの単位「段数 / 段」と「段」、保存する原文の表示（`saved_text.organic.*`）。
   - [saved_text.gd](../../game/scripts/saved_text.gd) と [inline-exceptions.json](../text/inline-exceptions.json)：手法・根拠・予測の原文との対応。
   - [research_notebook.gd](../../game/scripts/research_notebook.gd)・[notebook_graph.gd](../../game/scripts/notebook_graph.gd)：単位（理論段、比重）、操作・観察・容器・計器の名前。

## ORG1c の中核に加えた変更

画面を作るうちに、中核を次のように変えた。

1. **比重の表を足した（出典の追加）**
   - 設計は「比重 %s（%s ℃）」の行と、「比重の読みが表の端にあり、濃さを決められません。」の断りを求める。ORG1c は質量の濃さを直接読んでいたので、比重の表が必要になった。
   - 出典：Smithsonian Physical Tables 1904、改訂 3 版（Thomas Gray）、Table 106(b)、p.96（Internet Archive `smithsonianphysi00smituoft`、画像 n137）。Mendeleev の値による KNAK の表で、15/15 ℃、質量 0〜100 % の 101 点。ページの画像で確かめた。
   - 1921 年版の Table 109 は使わなかった。表の注に米国標準局（NBS。NIST の前身）の仕事に基づくとあり、「NIST 系は入れない」に当たると判断した。1921 年版の 15 ℃ の列（0.99913 で割った値）とは 0.00011 以内で合う（照合にだけ使った）。
   - データは [ethanol-density.toml](../../data/organic/ethanol-density.toml)、台帳は [org1e.toml](../../data/ledger/org1e.toml)（`smithsonian-1904`、cleared）。`tests/all/ledger.rs` の出典の名簿に `smithsonian-1904` を足した。
2. **比重を読む形にした**
   - 比重計は 15 ℃ の比重を読む（分解能 0.0001、ばらつき ±0.0002 [暫定]。ORG1c の「濃さ ±0.002」を置き換えた）。
   - 濃さは読みから表で出し、不確かさは表の傾きで移す。段数の不確かさも、比重の読みから移す。
   - 単位 `SpecificGravity` を足した。派生した読み（濃さ・段数）には、正の分解能を付ける（研究の記録は 0 の分解能を受け付けない）。
   - 研究データの指紋に比重の表が入るので、ORG1c の有機の記録は再生できない。画面がなかったので、利用者の保存データにはない。
3. そのほか
   - タールの分留の設定に `still`（レトルト／分留塔）を足した。**記録するだけで、結果は変わらない**（測定のある集約なので）[簡略化]。
   - 段数を計算できないときの理由を分けた（濃くなっていない、共沸に近すぎる、アルコールがない、96 % より上）。
   - Godot の境界（`organic_session.rs`）は、画面の下書き（`pour`・`distill_tar`・`distill_spirit`・`reflux_sample`・`strength`・`stages`・`observe`）を受ける形に書き直した。注ぎ先は新しい方のフラスコ（なければ新しいフラスコ）。段数の計算は、直近の全還流の前のフラスコの読み（その後に注いでいないもの）と、後の試料の読みを使う。結果には、作業の中の順番（`at`）と、注いだ元を入れる。

## ORG1e.1：TODO への答えと反映

答えは設計の [ORG1e.1](../design/org1e-screens.md) にある。次の 3 点を直した。

- **比重を測る液の選択**に、見出し「測る液」を出す（アルコールの分留と、塔の段数を測るの 2 つのタブ）。
- **段数の計算に要る読みがない**ときは、「段数を計算するには、缶の液と塔頂の試料の比重を先に測ってください。」で断る（境界の拒否コード `stage_readings` を足した。コードは 19 になった）。全還流をまだしていないときも同じ。
- **フラスコと試料に番号**を付けた（「フラスコ %d」「試料 %d」、作った順）。使い切った容器の番号は使い直さない。画面と研究ノートで同じ番号になるように、番号を容器の ID に入れた（`organic-<種類>-<手順>-<番号>`、受け器と同じ形）。
  - 比重を測る液の選択の先頭にある「フラスコ」「試料」は、下書きを実行する時点でいちばん新しいものを指す（下書きの中で作るものも含むので、番号は付けない）。

ほかの点は、いまの形のままでよいと決まった（仕込み量の見出し「量る量 %s g」、新しいフラスコのボタンはなし、空の受け器は「—」、ノートの容器の名前は「受け器 %d」）。

**残り**：分留を 2 回以上行うと、アルコールの「受け器 %d」と「蒸留の残り」は、別の運転のものが同じ名前になる（ORG1e.1 の番号はフラスコと試料についての決定なので、変えていない）。
→ [TXT1](../design/txt1-small-fixes.md) で直した。受け器と残りは、分留をまたいで作った順の番号になる（「受け器 %d」「蒸留の残り %d」）。研究ノートはタールの受け器も同じ名前で呼ぶので、タールの分も数える（タールの 4 区切りのあと、アルコールの最初の受け器は「受け器 5」）。番号は容器の ID に入れた。直す前の保存の残りは番号なしのまま。タールの製品の名前（「軽油」「ピッチ」など）は、番号を付けていない。受け器が出る 5 枚（stages-controls、spirit、stages、notebook、refusal）を撮り直した。

- 区切りの初期値は、タールが 170・230・270・360、アルコールが 82・95。全還流の初期値は 30 分・10 g（いずれも [暫定]）。
- 「蒸留器」の名前を、段数の計算の読みの容器名にも使う。

## 画面

1280×720（Mesa llvmpipe / OpenGL3）で `sandbox_smoke_test.gd` の `organic()` から撮影し、目で確かめた。

撮影して見つけ、直した崩れ：

- 左の一覧が「名前（質量）」の 1 行で、長い名前では「g）」だけが折り返された。名前と質量を 2 列に分け、残りは 0.1 g まで表示し、左の列を 346 px にした。
- 同じフラスコに 2 回注ぐと、天秤の行が最後の 1 件だけになり、「フラスコ 天秤 950 g」がフラスコ全体の質量のように読めた。注いだ元の名前で全件を出すようにした。
- 結果が種類ごとに並び、同じ作業の分留と全還流の境目がわからなかった。実行した順に並べ、操作の名前を入れた。

| 画像 | 内容 |
|---|---|
| [org1e-menu.png](org1e-menu.png) | 「実験の画面 ▾」のメニュー（「有機の実験」を含む 9 項目） |
| [org1e-tar-controls.png](org1e-tar-controls.png) | タールの分留の操作：蒸留器、量、区切り 4 つ |
| [org1e-tar.png](org1e-tar.png) | タールの分留の結果：4 つの留分と製品、ピッチ、加えた熱、注記。観察の作業 |
| [org1e-spirit-controls.png](org1e-spirit-controls.png) | アルコールの分留の操作：区切りの数値入力、比重、下書き |
| [org1e-spirit.png](org1e-spirit.png) | アルコールの分留の結果：量る、比重、全還流、段数、分留を実行した順 |
| [org1e-stages-controls.png](org1e-stages-controls.png) | 塔の段数を測る操作：比重、還流の時間、取る量 |
| [org1e-stages.png](org1e-stages.png) | 段数の結果と「◎ 検証済み」の主張 |
| [org1e-notebook.png](org1e-notebook.png) | 右の列の記録：操作の名前、読み、単位 |
| [org1e-refusal.png](org1e-refusal.png) | 断り（区切りの順）。実験台は変わらない |

ORG1e.1 で、見出しや番号が変わる 6 枚（spirit-controls、spirit、stages-controls、stages、notebook、refusal）を撮り直した。メニューとタールの 2 枚は変わらない。

## 試験

- research `work::organic_panel_work_names_records_charges_fuel_and_verifies_stages`：手法の原文、燃料の購入、段数の事前予測が検証済みになること、同じ手法で対照がないと止まること、比重の読みを段数の証拠にすると `ObservableMismatch` になること。
- core `org1c_still::`：台帳と比重の表の一致、比重と濃さの往復、共沸に近すぎる試料の断り。lab `org1c_organic::`：5 % の仕込みの比重の読み。godot `organic_session`：作業、断り、保存と読み直し。
- Godot：`sandbox_smoke_test.gd` の `organic()`（メニュー、3 列、タール、観察、分留、比重、事前予測と検証、実行順と注いだ元の表示、最大 3 作業、断り、区切りの増減、作業スレッドの見込み、保存と読み直し）。`ui4()` のメニューは 9 項目にした。`lab`・`text`・`notebook`・`m14` に各数件。

**研究の決まりについて**：検証の証拠は、基準の証拠と手法が同じだと、対照がない限り認められない（ほかの画面と同じ決まり。変えていない）。この画面には対照を選ぶ欄がないので、段数の測定だけを 2 回行っても検証済みにならない。試験では、分留と同じ作業で行った較正（手法は「アルコールの分留」）を基準にし、較正だけの作業で検証した。

## 検証

コードを最後に直した後の結果：

- `tools/test-rust.sh`：通過（1,184 件成功、失敗 0、無視 18）
- `cargo clippy --workspace --all-targets -- -D warnings`：警告 0
- `cargo fmt --all -- --check`：差分なし
- `python3 tools/check-ui-text.py`：通過（3,161 文言）
- `python3 tools/check-ledger.py`：通過（2,182 記録、821 の物性値、48 の出典）
- `tools/test-godot.sh --only check-ui-text,text,lab,notebook,sandbox,m14,p4b,ui1`：すべて通過（text 3,161 文言、lab 740、notebook 549、sandbox 1,511、m14 113、p4b 270、ui1 476）。8 スイートは、ゲームと試験のコードをすべて直した後に流した。そのあとに直したのは文書だけ。画像は、同じコードで `organic` の部分（423 件通過）を流し直して撮った

上は ORG1e の時点の結果。ORG1e.1 は main（ELEC2b を含む）をマージした後に直した。競合は core の台帳の試験の出典の名簿だけで、両方の追加を残した。ORG1e.1 の後の結果：

- `tools/test-godot.sh --only check-ui-text,text,notebook,sandbox`：すべて通過（3,165 文言、notebook 549、sandbox 1,516）
- godot `organic_session` の試験：通過（番号と `stage_readings` の確認を足した）
- core の `ledger::` の試験（5 件）、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`tools/check-ledger.py`：通過
- `tools/test-rust.sh` の全体は、マージの後は流していない
