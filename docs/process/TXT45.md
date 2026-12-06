# TXT4・TXT5（画面の小さな直し）

設計：docs/design/txt2-small-fixes.md「TXT4 の候補」「TXT5 の候補」「TXT4・TXT5 をまとめて直す」。

## 直したこと
- **温度の ℃（TXT4 の 1）**：`research_notebook.gd` の `quantity_text`（発酵・糖ほか共通の読み）で、単位が Kelvin の読みを ℃ で出す（値から 273.15 を引く。不確かさは同じ数）。
- **検出されず（TXT4 の 2・TXT5 の 3）**：値の大きさが標準不確かさの 2 倍に届かない読みは、数でなく「検出されず（%s 未満）」（%s は単位つきの不確かさの 2 倍、例「1291 J」「0.0034 %」）と出す。**表示だけ**で、研究ノートの記録の値は変えない。
  - 共通の判定と文：`uncertainty_text.gd` の `is_below`・`limit_number`（有効数字 2 桁、100 以上は整数）・`not_detected`。鍵 `uncertainty_text.not_detected`。
  - 使った画面：共通の読み（熱 J・割合・濃度など、`DETECTION_UNITS` の単位）、銅の分析の行（ニッケルなど、`elec_panel._assay_text`）、高圧化学の割合の読み、有機のエタノール分率。温度・pH・質量・体積・電圧などは対象にしない（0 が正しい読みがあるため）。
- **立地の比較の燃料の振り分け（TXT5 の 1）**：鉛（反射炉）の石炭 `raw:coal` と鉛（溶鉱炉）のコークス `raw:coke`、銅の製錬所の石炭 `raw:coal` を「燃料」に入れる（製鉄の `fuel:coke` と同じ扱い）。石炭の運賃は輸送のまま。鉛では電力（`power`）も燃料の欄に数え、欄の合計が総額に合うようにした（銅は元から同じ）。ほかの製法（アンモニア・硝酸・染料・ゴム・樹脂・石油・窯・石けん・肥料）は `fuel:*` の鍵で、もとから燃料に入る。
- **地点の出し方（TXT5 の 2）**：比較の見出し「研究前 … → 研究後 …」を、候補の番号でなく「東 %s km・南 %s km」で出す（`location_study._place_text`）。

## やっていないこと（コーディネーターの指示、最後のデザイン調整へ）
- TXT4 の 3（地図で工場の札が都市の札と重なる）、TXT5 の 4（工場の欄の端で部品が切れる）。
  - 参考：欄の切れは MET2S-2 の撮影（met2s2-electrolytic-readings.png）で、「陽極銅が足りないときは粗銅を買い入れる」のチェックが折り返されず欄を広げているのが原因（`works_panel.gd` の `CheckBox.new()` のうち `autowrap_mode` を付けていないもの）。札の重なりは `region_map.gd` の `_place_label` が札どうしの重なりだけを避け、印（都市の丸など）を避けていないのが原因と見ている。

## 試験
- Rust：`cargo test -p chemifacta-godot --lib coal_is_fuel` `coke_is_fuel`（鉛の反射炉・溶鉱炉と銅の製錬所の振り分け、合計が合うこと）。
- Godot：`tools/test-godot.sh --only txt45`（規則・℃・ニッケルの行・記録の値が変わらないこと・比較の見出し）。ほか ferm13・ferm13w・met2s・met2s2・met3s・txt2・txt3・elec2d・hp1f21・location がすべて通った。撮影：`tools/capture-txt45.sh`（docs/godot/txt45-readings.png）。
- `python3 tools/check-ui-text.py`、clippy（chemifacta-godot）、fmt。
