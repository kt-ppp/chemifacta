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

## 3. 量（質量）の表示の規則（コーディネーター決定 2026-11-12）

**10 kg 以上は整数・3 桁区切り（「1,234 kg」）、10 kg 未満は小数 2 桁（「3.25 kg」）。kg/日なども同じ。** 実装は `sandbox_bar.gd` の `mass_number()`・`mass_text()`（GDScript）と `translation.rs` の `mass_number()`（Rust。単体テストあり）。研究室の秤量・試薬（g・mL の精密な読み）は対象外（測定の分解能に従う既存の書式のまま）。距離（km）は変えない。

### 直した所

| 場所 | 以前 | 内容 |
|---|---|---|
| 工場の詳細の製品・原料・排出（`regional_inventory.gd`） | `%.3f kg`/日 | kg/日（「593 kg/日」「0.42 kg/日」） |
| 倉庫の品目の行・売却の確認と結果（同） | `%.3f kg` | 在庫の質量。採掘所の品目の行も同じ書式 |
| 施設の画面の売却の確認と結果（`facility.gd`） | `%.3f kg` | 売る質量 |
| 惑星の画面の輸送・倉庫・到着の質量（`planet_map.gd` `kg_text`） | `%.1f` | 輸送中の荷・倉庫・通知・地図の注記 |
| 地図の処分場の堆積（`region_map.gd`、カタログ `region_map.environment_text.text_9`） | `%.3f kg` | 質量 |
| 立地の比較の規模の選択肢（`location_study.gd`）：「設計能力 {値} kg/日」「硫黄 {値} kg/日」 | `%.1f` | kg/日（距離ではない） |
| 発注の最低質量（`orders.gd` `quantity`、1 kg 以上） | 末尾の 0 を削る 3 桁 | 1 kg 未満は従来どおり g 表示 |
| アンモニアの回収のパイロットの損失（Rust `RUST_RECOVERY_PILOT_SUMMARY`） | `{:.5} kg/日` | 「アンモニアの損失」「排ガスへの損失」。カタログの差し込みを `{ammonia_loss}`・`{vent_loss}` に |
| 輸出商の月の上限（Rust `RUST_ECONOMY_ERROR_EXPORT_CAPACITY`） | `{monthly_cap_kg:.3}` | 質量 |

### 変えていない所（理由）

| 場所 | 理由 |
|---|---|
| 研究室・研究ノートの秤量と加える量（`lab_bench.gd`・`research_notebook.gd` の g・kg の読み、`legacy_challenge.gd` の g）、モル質量（`formula_lab.gd`） | 測定の分解能に従う既存の書式（決定により対象外） |
| `RUST_RECOVERY_LAB_MEASURED` の mol、`RUST_RECOVERY_TOWER_*` の mol/kg-water、回収に使う熱 kW | 質量ではない |
| 施設の画面の工程の読み（`facility.gd` の kg/h・kW・純度、`facility.render_metrics`・`render_operating` の `%.4f kg/h`） | 計器の読み（kg/日ではなく kg/h）。直すなら別の決定が要る |
| 立地の比較の「{値} kg/t」（`location_study.gd` 600 行、`RUST_INDUSTRY_FLOW_SUMMARY` の `{:.3} kg/t`） | 製品 1 t あたりの量（質量そのものではない） |
| 距離（km） | 決定により変えない |

## 4. テストと画面

- `game/tests/mine1b_smoke_test.gd`（`tools/test-godot.sh` に登録、撮影は `tools/capture-mine1b.sh [--skip-build]`）。確かめること：
  - 設計書の確定文言（`game/tests/fixtures/mine1b_text.json` に置いて、文と照合）、見積りの数値が native の値と同じ、入力のたびの更新。
  - 資金不足の拒否（必要額）、建設、量の変更、休止・再開・集め直しの文、掘った量、撤去の確認。
  - 資金が尽きて「資金不足で停止中」と理由の行（実際に資金を使い切らせて止める）。
  - 工場の調達の行：採掘所の前は「石灰石：鉱床から直接運びます」「炭：鉱床から直接運びます」、石灰石の採掘所の後は「石灰石：倉庫の石灰石を使います」、商人から買うアンモニアは単価つき。
  - 質量の書式（593 kg・1,235 kg・3.25 kg・0.40 kg・0.00 kg）。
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

## 5. 確定した仮の文（2026-11-12 コーディネーター決定）

以前 TODO(仮) にしていた 2 語は、そのまま確定：状態の行「停止中」（掘り尽くし・容量不足・道が閉じたときの状態）、量を変えるボタン「変更する」。コードの印も外した。いま `TODO(仮)` の文言はない。

休止・再開は OPS1 の確認ダイアログを出さず、その場で実行する（理由の行に OPS1 の文が出る）。確認の文を足すなら「採掘所（{地域名}）」の呼び名が要る（未決定）。

## 6. 変えたファイル

- `game/scripts/mine_panel.gd`（新規）、`region.gd`（欄の配置・地図に採掘所の点を渡す）、`region_map.gd`（◇の描画）、`regional_inventory.gd`（調達の行・量の書式・倉庫の品目の行）
- `game/text/ja.csv`（`mine.*` 30 キー、`region_map.legend_text.text_4` に 1 行）、`ja.ja.translation`
- `crates/chemifacta-godot/src/economy_session/mines.rs`（`mines_in` に `reassembly_days`、`factory_supplies_in` の merchant に `silver_per_kg`）
- `game/tests/mine1b_smoke_test.gd`・`fixtures/mine1b_text.json`（新規）、`tools/capture-mine1b.sh`（新規）、`tools/test-godot.sh`（登録）

## 7. 残課題

- 資金を使い切った状況以外の止まった理由（掘り尽くし・容量不足・道が閉じた）の実画面は未確認（上記）。
- 採掘所の欄は右の欄の下の方にあり、1280×720 ではスクロールが要る（選んだ地点の長い報告の下）。
- 採掘所の量を変えたあと、新しい量に切り替わるまでの間は、入力に変更後の量が出る（掘っている量ではない）。
