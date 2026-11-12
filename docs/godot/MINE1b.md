# MINE1b — 採掘所の画面・工場の調達の行・量の書式

2026-11-12。設計と文言は [mines.md](../design/mines.md)（「画面」）、API は [MINE1.md](../economy/MINE1.md) 5 章。化学・経済・産業・惑星のモデルは変えていない。新しい外部アセット・画像生成はない。

## 1. 採掘所の欄（地図「資源の調査」、右の欄）

- 新しい欄 `game/scripts/mine_panel.gd`（`MinePanel`）。`region.gd` の「地点と調査」の下（「交通」の上）に置き、地図の「資源の調査」のモードで、資金を使う遊び（サンドボックス）のときだけ出す。選んだ地点の鉱床を `mine_site_in` で読み、建っていれば `mines_in` の採掘所を出す。操作は `quote_mine_in`・`build_mine_in`・`set_mine_rate_in`・`pause_mine_in`・`resume_mine_in`・`remove_mine_in`（表示中の地域に対して）。規則と数値は Rust 側が持つ。
- 画面の状態（mines.md「画面」のとおり）：

| 状態 | 出るもの |
|---|---|
| 鉱床でない地点 | 見出し「採掘所」、「この地点には、まだ見つけた鉱床がありません。調査で鉱床を見つけてから建ててください。」 |
| 使い道のない鉱物 | 見出し、「この鉱物は、いまは使い道がないため掘れません。」（建てる操作は出さない） |
| 建てる前 | 説明（「調べて見つけた鉱床から鉱石を掘り、…」）、ボタン「採掘所を建てる」 |
| 「採掘所を建てる」を押した後 | 「1 日に掘る量 [ ] t」（入力のたびに見積りを更新）、建設費・人員・1 日の費用・倉庫に入る品目（調べた品位）、注記（MutedLabel）、「建設する」「やめる」 |
| 建てた後 | 状態の行（運転中・休止中・班を集め直し中・資金不足で停止中・停止中）と止まった理由の行、「1 日に掘る量」の入力と「変更する」、「これまでに掘った量 {量} t」、「休止」または「再開」、「撤去」（確認「採掘所を撤去します。建設費は戻りません。」） |

- 建てた直後は「採掘所を建てました（{品目}、1 日 {量} t）。」。量を変えると「班の人数を変えるため、{日数} 日後から新しい量で掘ります。」（日数は native が返す値）。
- 止まった理由の文（コードから）：`exhausted`「鉱床を掘り尽くしました。」／`freight_capacity`「{品目} を運ぶ道の容量が足りません。」／`no_route`「採掘所から倉庫まで運ぶ道がありません。」／`operating_funds`（OPS1 の既存の文）。休止・班の集め直しは OPS1 の既存の文（日数は `mines_in` の `reassembly_days`・`reassembly_until`）。
- 拒否（建てる前の見積りと建設の下に赤字）：`unsupported_mineral`・`already_mined`・`no_route`（建てる時）・`funds`（必要額つき）・`factory_site`。`invalid_rate`・`no_warehouse`・`unknown_mine` は既存の共通文「データに問題が見つかりました。直前の保存から再開してください。」（入力の範囲は 0.1〜500 t/日で抑えているので通常は出ない）。
- 地図の記号：採掘所は鉱床の地点に「◇（暗い塗り＋accent の枠）」を描く（`region_map.gd` の `_draw_reports`）。凡例（資源の調査）に「◇（緑の枠）：採掘所」。
- 「やめる」はフォームを閉じて、見積りを捨てるだけ（資金は動かない）。別の地点を選ぶと、フォームと結果の文は消える。
- 倉庫（地域の画面の「倉庫」）に、採掘所などで入った品目の行を足した（`WarehouseOre_{貨物}`：「石灰石  26,862 kg」）。品目名は既存のカタログ（石灰石・炭・硫黄・黄鉄鉱・硝石）。

## 2. 工場の詳細の調達の行（`regional_inventory.gd`）

- `factory_supplies_in` から、工場の原料ごとに次の行を出す（同じ品目・同じ文は 1 行にまとめる）：
  - 「{品目}：倉庫の{品目}を使います」（`warehouse`・`depot`）
  - 「{品目}：鉱床から直接運びます」（`deposit`）
  - 「{品目}：{都市名} の商人から買います（{単価} 銀/kg）」（`merchant`）
- 水と湖の鹹水（`natural`）は行なし。硫酸は CH1c-2 の既存の行（倉庫・他の地域から・商人）があるので、新しい行は足さない。
- 商人の単価は、新しい API を作らず `factory_supplies_in` の各行に `silver_per_kg`（その原料の調達価格：工場が建てたときに決めた単価、なければ同梱の価格表の値）を足した（`mines.rs`）。工場の調達の経済の規則は変えていない。

## 3. 量の書式（kg/日は整数・3 桁区切り）

- 工場の詳細の「製品 {式} {量}/日」「原料 …」「排出 …」の量（`regional_inventory.gd` の `quantity()` が `%.3f`）を、新しい `rate_quantity()` に変えた：整数で 3 桁区切り（「593 kg/日」「1,235 kg/日」）。0.01 kg/日以上 1 kg/日未満は小数 2 桁（「0.42 kg/日」。0 に見えないように）、0.01 kg/日未満は「0 kg/日」。
- 小数 3 桁で出している所の一覧：

| 場所 | 内容 | 扱い |
|---|---|---|
| `regional_inventory.gd` `quantity()`（工場の詳細の製品・原料・排出の kg/日） | `%.3f kg` | **直した**（`rate_quantity()`） |
| `regional_inventory.gd` `quantity()`（倉庫の品目の行・「市場で売る」の確認文の量） | `%.3f kg`（在庫の質量。kg/日ではない） | 変えていない（コーディネーターが決める） |
| `facility.gd` 548・564 行（施設の画面の売却の量） | `%.3f kg`（kg/日ではない） | 変えていない |
| `facility.gd` 205 行（施設の画面の「kg/h」「kW」）・412 行（`%.3f%%` の純度） | kg/h・kW・% | 変えていない（kg/日ではない） |
| `formula_lab.gd` 239 行（モル質量 `%.3f`）・`orders.gd` 263 行（発注の数量）・`facility.gd` 648 行（指数表記） | kg/日ではない | 変えていない |
| Rust の `RUST_RECOVERY_PILOT_SUMMARY`（「アンモニアの損失 {:.5} kg/日」「排ガスへの損失 {:.5} kg/日」「回収に使う熱 {:.3} kW」） | パイロット日の計器の読み。値が非常に小さいので 5 桁を残している | 変えていない（直すかはコーディネーターが決める） |
| `location_study.gd` 790・791 行（「設計能力 {値} kg/日」「硫黄 {値} kg/日」の選択肢、`%.1f`） | kg/日だが小数 1 桁 | 変えていない（3 桁ではないため。整数にするなら 1 行の変更） |

## 4. テストと画面

- `game/tests/mine1b_smoke_test.gd`（`tools/test-godot.sh` に登録、撮影は `tools/capture-mine1b.sh [--skip-build]`）。確かめること：
  - 設計書の確定文言（`game/tests/fixtures/mine1b_text.json` に置いて、文と照合）、見積りの数値が native の値と同じ、入力のたびの更新。
  - 資金不足の拒否（必要額）、建設、量の変更、休止・再開・集め直しの文、掘った量、撤去の確認。
  - 資金が尽きて「資金不足で停止中」と理由の行（実際に資金を使い切らせて止める）。
  - 工場の調達の行：採掘所の前は「石灰石：鉱床から直接運びます」「炭：鉱床から直接運びます」、石灰石の採掘所の後は「石灰石：倉庫の石灰石を使います」、商人から買うアンモニアは単価つき。
  - kg/日の書式（593 kg・1,235 kg・0.42 kg・0 kg）。
  - 表示中の文字に内部名・差し込み記号がない。
- 理由 `exhausted`・`freight_capacity`・`no_route` は、画面では再現できなかった（鉱床の残りは見せず、掘り尽くすには長い日数が要る。道は閉じない）ので、**理由の文の関数を合成の入力で確かめた**だけ（実画面では確認していない）。

### スクリーンショット（1280×720、目で確認）

| 内容 | ファイル |
|---|---|
| 建てる前：説明と「採掘所を建てる」 | [mine1b-before-description.png](screenshots/mine1b-before-description.png) |
| 建てる前：量の入力・見積り・注記・ボタン | [mine1b-before-form.png](screenshots/mine1b-before-form.png) |
| 建てた後（運転中、地図に◇の記号、凡例） | [mine1b-built.png](screenshots/mine1b-built.png) |
| 資金が尽きて停止（止まった理由の行） | [mine1b-stopped.png](screenshots/mine1b-stopped.png) |
| 撤去の確認 | [mine1b-remove-confirmation.png](screenshots/mine1b-remove-confirmation.png) |
| 工場の詳細の調達の行（倉庫・鉱床から直接・商人） | [mine1b-supply-lines.png](screenshots/mine1b-supply-lines.png) |
| 倉庫に石灰石の行（採掘所から） | [mine1b-warehouse-ore.png](screenshots/mine1b-warehouse-ore.png) |

## 5. TODO(仮)（設計書・指示書にない文言。コーディネーターが決める）

| 場所 | いまの語 | 理由 |
|---|---|---|
| 状態の行（掘り尽くし・道が閉じた・容量不足で止まったとき） | 「停止中」 | OPS1 の状態の文に「資金不足で停止中」しかない。理由の行が続くので短くした |
| 量を変えるボタン | 「変更する」 | 設計書に入力はあるが、確定するボタンの語がない（入力のたびに班が変わるので押すまで反映しない） |

ほかの文はすべて、mines.md・指示書・既存のカタログの文。休止・再開は OPS1 の確認ダイアログを出さず、その場で実行する（理由の行に OPS1 の文が出る）。確認の文を足すなら「採掘所（{地域名}）」の呼び名が要る（未決定）。

## 6. 変えたファイル

- `game/scripts/mine_panel.gd`（新規）、`region.gd`（欄の配置・地図に採掘所の点を渡す）、`region_map.gd`（◇の描画）、`regional_inventory.gd`（調達の行・量の書式・倉庫の品目の行）
- `game/text/ja.csv`（`mine.*` 33 キー、`region_map.legend_text.text_4` に 1 行）、`ja.ja.translation`
- `crates/chemifacta-godot/src/economy_session/mines.rs`（`mines_in` に `reassembly_days`、`factory_supplies_in` の merchant に `silver_per_kg`）
- `game/tests/mine1b_smoke_test.gd`・`fixtures/mine1b_text.json`（新規）、`tools/capture-mine1b.sh`（新規）、`tools/test-godot.sh`（登録）

## 7. 残課題

- 資金を使い切った状況以外の止まった理由（掘り尽くし・容量不足・道が閉じた）の実画面は未確認（上記）。
- 採掘所の欄は右の欄の下の方にあり、1280×720 ではスクロールが要る（選んだ地点の長い報告の下）。
- 倉庫の行は、製品の量が 3 桁の小数・採掘所の品目が整数で、量の書式がそろっていない（直すなら `quantity()` を `rate_quantity()` にそろえる 1 行）。
- 採掘所の量を変えたあと、新しい量に切り替わるまでの間は、入力に変更後の量が出る（掘っている量ではない）。
