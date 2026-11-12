# P4c — 立地の比較の下の行／鉛室法の工場の詳細と地図の線

2026-11-12。コーディネーターの決定 1〜3 と確定文言に従う。`TODO(仮)` の文言はない。化学モデル・経済・産業・惑星は変えていない。ブリッジ（godot クレート）は、鉛室法の比較の DTO に経路の点を足しただけ。新しい外部アセット・画像生成はない。

## 1. 立地の比較の下の行

- 確定文言：「比較用の計算 ／ 実現可能 %d 件・候補 %d 件 ／ %s t/日を製品 1 t あたりに換算」（`location_study.refresh.status_text`）。開発者向けの計算時間と、BAL6 の後は正しくない「費用は仮の銀であり、実際の市場価格ではありません」をやめた。
- `%s` の値：ソーダ灰の比較は `"0.1"`、鉛室法は `"%.1f" % 硫酸の量（t/日）`（以前の `%.1f` と同じ書式）。
- 計算時間は開発者のログだけに出す（`print("location_study: comparison computed in N ms")`、鉛室法は `lead chamber comparison computed in N ms`）。
- **「仮の銀」の文が残っている画面**：なし。`game/`・`crates/`・`tools/`・`docs/` を全文検索して、この 1 キーだけだった（`docs/text/catalog-review.md` は再生成で消える）。似た文言（`facility.render_metrics.*` の「表示確認用の仮の値」、`facility_data.mock_results.state`、`lab_bench.notice_text.flame_probe_approximation` の「ゲーム上の仮の値」）は価格の文ではなく、今回は変えていない（直すかはコーディネーターが決める）。

## 2. 鉛室法の工場の詳細（CH1c-2 の残課題 6）

地域の画面の工場の詳細（`regional_inventory.gd`）、工場の行が「鉛室法」のとき、硫酸の調達の行の下に 2 行。

| 行 | 文言（確定） | 値 |
|---|---|---|
| 運転条件 | 鉛室の運転条件：室の容積 %s m³ ／ 室の温度 %s ℃ ／ 硝石 硫黄 100 に対して %s | 工場の設計の室の容積（建設の規模に比例した値。`acid_state_in` の `chamber_volume_m3`、「%.1f」）、室の温度（「%.1f」）、硝石（「%.2f」。推定の文と同じ） |
| 実績 | 実績の硫酸になった割合 %s%%（第 %d 日〜第 %d 日） | その工場の読みの履歴（`acid_state_in` の `history`）の平均（「%.1f」）と、読みの最初・最後の日 |
| 記録なし | 実績の硫酸になった割合：まだ運転の記録がありません | 読みが 1 件もないとき |

- 新しい API はない。既存の `EconomySession.acid_state_in` を使う（工場が鉛室法のときだけ呼ぶ）。行は `RegionalInventory.lead_chamber_lines(acid_state, factory_id)`（静的関数）。
- 1 日ごとの行を並べず、平均にしたのは、運転が長くなっても詳細が伸びないため（アンモニア法の「実績の回収率」は 1 日ごとの行）。

## 3. 鉛室法の比較の地図の線（CH1c-2 の残課題 2）

- `compare_lead_chamber_sites_in` の各候補の `transport` に、`points`（見積りの経路の点。ソーダ灰の比較と同じ `route_points`）、`direction`（`incoming`／`outgoing`）、`material_code` を足した。経路は、費用を計算した網（地域の物流の網）と同じ網で引く。`industry_session.rs` の `route_points`・`material_name` を `pub(crate)` にしただけ。
- `location_study.gd` の `lead_stage` が、これを `flows` に載せる。地図（`location_map.gd`）はソーダ灰と同じ描き方で、選んだ候補の線と、調達の元の札（硫黄・黄鉄鉱・硝石・硫酸）を出す。地図に短い名前がない物質（硝石・黄鉄鉱）の札は、カタログの既存の物質名。
- 経路のフィルター（ソーダ灰の比較で選んだもの）は、鉛室法では隠れるので、鉛室法に切り替えたとき「すべて」に戻す（以前は、選んだままの絞り込みで線が出ないことがあり得た）。

## 4. テスト

- `game/tests/p4c_smoke_test.gd`（`tools/test-godot.sh` に登録、撮影は `tools/capture-p4c.sh`）70 件：ソーダ灰・鉛室法の下の行が確定文で、「ms」「仮の銀」「市場価格」を含まない／絞り込みを「すべて」に戻す／選んだ候補の経路の点（調達の線に点があり、線が工場の地点で終わる）／工場の詳細の 2 行（運転条件の文、記録なし→4 日運転後に平均と日の範囲）／表示中の文字に内部名・差し込み記号がない。
- 比較の DTO の点は、このスモークテストで確かめた（ブリッジの Rust 単体テストは、世界のセッションが要るため足していない）。

## 5. スクリーンショット（1280×720、`tools/capture-p4c.sh [--skip-build]`、目で確認）

| 内容 | ファイル |
|---|---|
| 鉛室法の比較：最安の候補の硫黄の線と札。下の行は「…／ 2.4 t/日を製品 1 t あたりに換算」 | [p4c-lead-routes.png](screenshots/p4c-lead-routes.png) |
| 建てた直後（運転前）の工場の詳細：「実績…：まだ運転の記録がありません」 | [p4c-works-before-running.png](screenshots/p4c-works-before-running.png) |
| 運転後の工場の詳細：「実績の硫酸になった割合 77.6%（第 5 日〜第 6 日）」 | [p4c-works-detail.png](screenshots/p4c-works-detail.png) |

## 6. 残課題

- 鉛室法の線は 1 本だけ見える例だった（硝石は都市の商人から買うので経路が短く、地図では地点の近くに重なる）。
- 撮り直していない既存の画像：`ch1c2-location-*.png` などの下の行は古い文言のまま。

## 7. 最終記録（2026-11-12）

- `tools/test-rust.sh`：単体・統合 756 件成功・失敗 0（無視 1 件は既存）、文書 5 件成功、例の型確認成功。`cargo clippy --workspace --all-targets -- -D warnings` 警告なし、`cargo fmt --all -- --check` 差分なし。
- `python3 tools/check-ui-text.py`：UI TEXT PASS（1902 キー、未登録の日本語 0）。
- `tools/test-godot.sh` 全スイート終了 0（通しで 1 回）：**P4C 59**（撮影時は 70）、CH1C2 2002、CH1C2_1 46、P4A 204、P4B 257、M12UI 793 ほか全て成功。SCRIPT ERROR・FAIL は 0。
