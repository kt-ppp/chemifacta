# FERM2-4 医薬と食品の画面（FERM2S）

2026-12-06。文言は docs/design/ferm2-screens-texts.md のとおり。足りない文は仮（TODO）として下に挙げる。

## 作ったもの
- 実験の画面「医薬の実験」「食品の実験」（実験の画面の一覧に 2 項目）：`ferm2_panel.gd` / `ferm2_food_panel.gd`（枠）と `ferm2_view.gd`（3 列：入れ物、操作と試験と結果、研究ノート）。Rust は `PharmaFoodLabSession`（`pharma_food_session.rs`、1 つのクラスを 2 つの台で使う）。
- 操作は 1 つずつ実行する（下書きの列や見積もりの画面はない）。組成・純度は試験の前に出さない（入れ物は「何でつくったか」で呼ぶ）。薬の効き目は書かない。
- 予測（MET3S.1 の形）：医薬は融点（℃）と比重、食品は Brix と糖度（°Z）。
- 保存：`pharma_json` / `food_json` を、使ったときだけ保存する（古い保存は変わらない）。
- 工場の画面：製薬所・溶剤所・精糖所の建設・設定（つくるもの）・読み・止まった理由・短い日の理由、溶剤所の防油堤と避雷針。
- 市場・出荷：6 つの品の買い手と注記、出荷の断り、規格外の精糖の価格比。事故：「溶剤所」の名前。
- 立地の比較：サリチル酸・精製糖。帯の最後は「サリチル酸 1 t あたり」「精製糖 1 t あたり」。指示は「サリチル酸 1 kg あたり」だったが、惑星側の費用は 1 t あたりで、txt3 が帯と単位の一致を検べるため 1 t にした（コーディネーターの判断を求める）。
- 地図の印：製薬所 ◢、溶剤所 ◣、精糖所 ◤（同梱フォントにある文字。◰◱◳ は無かったため使わない）。凡例の末尾に追加し、txt2 の個数を 42 にし、met3s2・met2s2 の「凡例の最後」を「含む」に直した。

## 仮の文言（TODO、コーディネーターが決める）
- `ferm2_panel.operations.*`：1 件（ferm2_panel.operations）
- `ferm2_panel.lot_line.*`：1 件（ferm2_panel.lot_line）
- `ferm2_panel.run.*`：1 件（ferm2_panel.run）
- `ferm2_panel.pour.*`：3 件（title, from, kg）
- `ferm2_panel.tests.*`：3 件（lot, which, run）
- `ferm2_panel.set.*`：3 件（kg, pressure, hours）
- `ferm2_panel.reading.*`：2 件（balance, heat）
- `ferm2_panel.short.*`：19 件（carboxylate, acidify, recrystallise, dry, acetanilide, aspirin ほか）
- `ferm2_panel.product.*`：1 件（mixed）
- `ferm2_panel.field.*`：63 件（phenol, phenol_kg, naoh_kg, route, temperature_c, pressure_atm ほか）
- `ferm2_panel.range.*`：15 件（charge, water, temperature, bed_temperature, hours, pressure ほか）
- `ferm2_panel.target.*`：4 件（melting, gravity, brix, polarisation）
- `saved_text.ferm2.*`：1 件（test）
- `works.ferm2.*`：10 件（rate.pharma_works, rate.solvent_works, rate.sugar_refinery, make, make.salicylic_kolbe, make.salicylic_schmitt ほか）
- `location_study.build_details.*`：2 件（ferm_button_salicylic, ferm_button_sugar）
- `location_study.build_ui.*`：2 件（notice_ferm_salicylic, notice_ferm_sugar）

加えて保存する文 `saved_text.ferm2.test`（試験の読み）。入力欄の見出し（`ferm2_panel.field.*`）、入れ物の名前（`short.*`）、範囲の外の欄の名前（`range.*`）、工場の欄「1 日に扱う…」「つくるもの」と立地の注記・ボタンの文が仮。

## 検証
| 検証 | 結果 |
|---|---|
| ferm2s（新） | PASS 274 checks（実験の画面 2 つ、断り、保存・古い保存、工場の文・断り・事故名、地図の記号、立地比較 2 つ、建設の欄） |
| w3 / location / txt2 / txt3 / ferm13 / ferm13w / met3s2 / met2s2 / pet1c2 / sandbox-1〜3 | PASS（w3・txt2・met3s2・met2s2 の凡例・工場名の期待を 3 つ分に直した） |
| check-ui-text、`python3 tools/check-ui-text.py` | PASS |
| `cargo clippy -p chemifacta-godot --all-targets -- -D warnings`、`cargo fmt --all -- --check` | PASS |
| Rust 単体（`pharma_food_session`） | 2 件 PASS |
| 古い保存・実験の同一性 | 上流の化学クレートは変更なし。保存は `pharma_json` / `food_json` を、使った台だけに足す（使わなければ従来と同じ内容）。古い保存を読む検査は ferm2s に入れた。一時 worktree での全バイト比較は行っていない（未確認） |
| 画面の写真 | docs/godot/ferm2s-*.png（医薬の結果 2、食品の結果、工場の建設の欄、立地比較 2） |

## 限界
- 製薬所・溶剤所・精糖所を実際に建てて動かす流れ（フェノールの供給元から先）は、画面の建設フォームと立地比較の「見積もれない」理由までを確かめた。上流の工場を作っての通し運転は未確認。
- 画面の見た目の調整は最後のデザイン調整に回す。
