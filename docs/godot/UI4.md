# UI4 — 実験台の見出しを 1 つのメニューに

設計：[docs/design/ui4-bench-header.md](../design/ui4-bench-header.md)

## 実装

- [lab_bench.gd](../../game/scripts/lab_bench.gd)
  - 見出し（`BenchHeader`）の実験の画面の釦 7 つ（アンモニアの回収・硫酸の製造・冶金の実験・窯業の実験・油脂の実験・酸と肥料の実験・化学式ラボ）をやめ、`MenuButton`「実験の画面 ▾」（`ExperimentScreens`）1 つにまとめた。項目は今までの順・今までの釦の文のまま（`EXPERIMENT_SCREENS`。項目のメタデータに旧釦のノード名 `OpenSoap` などを持たせた）。選ぶと今までの釦と同じ動き（パネルを開く、化学式ラボへ移る）。
  - 「保存」「読込」「初期化」は釦のまま。
  - メニューは枠のある釦（`flat = false`）で、キーボードのフォーカスを受ける（`FOCUS_ALL`）。マウスはクリック→項目、キーボードは Enter→上下→Enter で選べる。
  - 計器が使えないとき（`LabSession` がない）は、パネルの項目だけを使えなくし、化学式ラボは今までどおり選べる。
  - 見出しの釦の余白・文字を詰める処理（`_narrow`、FAT1c・ACID2c で入れた 2 px・12 px）は要らなくなったので外し、テーマどおりの大きさに戻した。行の間隔もテーマどおり（8 px）。「CHEMIFACTA／実験台」と「研究所」の間に 8 px の間を足した（合わせて 16 px）。
  - パネルが開いている間は、見出しの他の釦と同じく、メニューも使えなくなる（`overlay_panel.gd` の既存の処理がそのまま効く）。
- [ja.csv](../../game/text/ja.csv)：`lab_bench.build_header.experiment_screens`「実験の画面 ▾」を足した。ついでに `location_map.draw.legend` を「比較に使える、調べた供給源がありません」に直した（[catalog-review.md](../text/catalog-review.md) の同じ行も）。

## 画面

1280×720（Mesa llvmpipe / OpenGL3）で `sandbox_smoke_test.gd` の `ui4()` から撮影し、目で確かめた。

| 画像 | 確かめたこと |
|---|---|
| [ui4-header.png](ui4-header.png) | 「CHEMIFACTA／実験台」、間をあけて「研究所」「実験台」の選択、右に「実験の画面 ▾」「保存」「読込」「初期化」。重なり・切れなし、共通バーとも重ならない。 |
| [ui4-menu.png](ui4-menu.png) | メニューを開いたところ。7 項目が今までの順で、画面の中に収まる。 |

## 試験

- 共通の助け：[game/tests/bench_menu.gd](../../game/tests/bench_menu.gd)（スイートではない）。試験は釦を押す代わりに、メニューを開いて項目を選ぶ（`BenchMenu.choose(bench, "OpenSoap")`）。
- 直した試験（釦を押していたところをメニューから開く形に）：
  - `sandbox`：MET1c・CER1c・ACID2c・FAT1c の画面を開くところ。新しく `ui4()`：見出しの各要素が左から重ならず、最小幅のまま 1280 px に収まり、共通バーの下にあること／「研究所」が題名から 12 px 以上離れること／メニューの 7 項目の順と文／旧釦が残っていないこと／保存・読込・初期化が釦のまま／開いたメニューが画面の中／Enter で開き、↓で「硫酸の製造」に移り、Enter で開く／開いている間はメニューが使えず、閉じると戻る。
  - `lab`：メニューがあり、油脂の実験を含み、旧釦がなく、フォーカスを受け、画面の中にあること。
  - `p4b`：見出しの釦がパネルを開いている間すべて使えないことの試験で、実験台はメニューから開く。
  - `ch1c1`：実験台に硫酸の製造の入口があること（メニューの項目）。
- `sandbox_smoke_test.gd` は 2 つ目の引数（例 `ui4`）で、共通の始まりのあとその部分だけを流せるようにした（撮影用。スイートでは全部流れる）。
- 流したもの：`python3 tools/check-ui-text.py`、`tools/test-godot.sh --only text,lab,p4b,ch1c1,sandbox`（すべて PASS）。

## 残り

- [fat1c-header.png](fat1c-header.png) は UI4 の前の見出しの写真のまま（FAT1c の記録として残した）。
- 研究ノート・施設の画面の見出しの釦（アンモニアの回収・硫酸の製造）は今回の範囲外で、釦のまま。
