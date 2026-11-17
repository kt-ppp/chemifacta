# CHEMIFACTA Godot 試験運用ルール（TESTING）

Godot / GDScript および `gdext` ブリッジに関わる変更・追加時は、試験時間の肥大化を防ぎつつ品質を守るため以下に従う。背景の計測と議論は [TEST1a.md](TEST1a.md) および [TEST1b.md](TEST1b.md) を参照。

## 1. 小さな画面修正で新しい試験ファイルを作らない

- UI 文言、表示桁数、ツールチップ、ボタン活性制御、小規模レイアウト調整のたびに `xxx_smoke_test.gd` を新設しない。
- **修正対象画面を扱う既存スイートに数チェックだけ追記**する（下表「画面別の既存スイート対応表」参照）。
- 新規の独立スイートを追加してよいのは、独立した新画面・独立した長大ワークフローを導入する場合に限る。

## 2. Worker とコーディネーターの実行単位

- **Worker は作業中に触った画面のスイートだけを流す**：
  - 単体指定: `tools/test-godot.sh --only <名前>`（例: `tools/test-godot.sh --only location`、複数指定は `--only w3 --only p4a` または `--only w3,p4a`）。
  - 一覧表示: `tools/test-godot.sh --list`
  - UI 文言（`ja.csv`・画面文言）やテスト文字列に触った場合はあわせて `python3 tools/check-ui-text.py` を確認する。
- **全スイート（引数なし `tools/test-godot.sh`）はマージ時にコーディネーターが 1 回だけ流す**。各 Worker が作業のたびに全スイートを連発しない。
- [tools/test-godot.sh](../../tools/test-godot.sh) のスイート別計測表（`== Godot test timing summary ==`）は削除せず維持し、遅いスイートの兆候を常に把握できるようにする。

## 3. 長い日送りを新しく足さない

- `advance_days(1)` を 30 日〜60 日待つループを新たに書かない。必要な状態確認は **既存スイートが既に進めている日送り時点に相乗りして追記** する。
- 資金不足による停止を試したい場合は数十日空回しせず、`ops1` / `mine1b` の `spend_down_to()` のように正規の設備購入で残高を 1 日経費未満に落として 1〜2 日で到達させる（計算や残高を偽装しない）。
- UI の大量行表示や過去日集約を確認する場合は、必要な実日数（例: 月跨ぎ・閾値超えの 31 日）に加えて `ledger.render_entries()` への合成行注入を併用し、同じ検証を何十日もの実シミュレーションで水増ししない。
- 他地域へ調査隊を送る惑星試験では、終盤から遠方地域を順番待ちせず序盤に派遣を重ねる。

## 4. 必ず守る 5 要件

いかなる高速化・整理でも以下は絶対に省略・緩和しない。

1. **画面ごとの主要動作の確認**
2. **真の値・内部キーを画面に出さないことの確認**（例: `PRIVATE_ASSAY_TEXT`、`FORBIDDEN_TEXT`、`FORBIDDEN_FORMULAS`、未測定時の `？`、`text_check.gd`）
3. **保存と読み込み**（通常保存復元・決定論リプレイ・破損/巨大ファイル拒否・旧スキーマ互換マイグレーション）
4. **文言カタログの検査**（[check-ui-text.py](../../tools/check-ui-text.py) および `text` / [text_catalog_test.gd](../../game/tests/text_catalog_test.gd)）
5. **Godot 終了時の検査（M9.1 SHUTDOWN）**（`process-shutdown` の 5 ケースは GDExtension アンロード異常検出のため、引き続き別々の 5 OS プロセスとして終了コードまで検証する）

## 5. 文言例外とスクリーンショット撮影

- 試験内で非 UI の日本語リテラル（設計語彙・期待文字列等）を増やす場合、必ず `tr(...)` / [text_check.gd](../../game/tests/text_check.gd) を使うか [inline-exceptions.json](../text/inline-exceptions.json) を同期し、[check-ui-text.py](../../tools/check-ui-text.py) の PASS を保つ。
- 撮影用コード（`save_png`）を追加する場合は `if output.is_empty(): return` のように出力先引数なし（ヘッドレス CI）では 0 秒でスキップするよう保つ。

## 6. 画面・領域別の既存スイート対応表

| 触った画面・領域 | 主に確認・追記する `--only` 名 | 主なスクリプト |
|---|---|---|
| 文言カタログ・翻訳全般 | `text`, `check-ui-text` | [text_catalog_test.gd](../../game/tests/text_catalog_test.gd) |
| 化学式ラボ（基本・元素・フォント） | `test` | [smoke_test.gd](../../game/tests/smoke_test.gd) |
| タイトル・機関名・ガイド手引き | `name1`, `guide1`, `sandbox` | [name1_smoke_test.gd](../../game/tests/name1_smoke_test.gd), [guide1_smoke_test.gd](../../game/tests/guide1_smoke_test.gd) |
| 実験台・湿式分離・チャレンジ互換 | `lab`, `challenge` | [lab_smoke_test.gd](../../game/tests/lab_smoke_test.gd), [challenge_smoke_test.gd](../../game/tests/challenge_smoke_test.gd) |
| 研究ノート・グラフ軸 | `notebook`, `ui1` | [notebook_smoke_test.gd](../../game/tests/notebook_smoke_test.gd), [ui1_smoke_test.gd](../../game/tests/ui1_smoke_test.gd) |
| パイロット施設 3D・工程計算・安全終了 | `facility-data`, `facility-view`, `process`, `process-view`, `process-shutdown` | [facility_test.gd](../../game/scripts/facility_test.gd), [process_test.gd](../../game/scripts/process_test.gd), [process_shutdown_test.gd](../../game/scripts/process_shutdown_test.gd) |
| アンモニア回収パネル・予熱・石灰乳 | `r1`, `r2`, `r3b`, `r3c`, `proc4c` | [r1_smoke_test.gd](../../game/tests/r1_smoke_test.gd), [r3b_smoke_test.gd](../../game/tests/r3b_smoke_test.gd), [r3c_smoke_test.gd](../../game/tests/r3c_smoke_test.gd), [proc4c_smoke_test.gd](../../game/tests/proc4c_smoke_test.gd) |
| 硫酸製造パネル・鉛室・吸収塔 | `ch1c1`, `ch1c2`, `p4a`, `p4b`, `p4c` | [ch1c1_smoke_test.gd](../../game/tests/ch1c1_smoke_test.gd), [ch1c2_smoke_test.gd](../../game/tests/ch1c2_smoke_test.gd), [p4a_smoke_test.gd](../../game/tests/p4a_smoke_test.gd) |
| 立地比較・コスト・輸送反映 | `location`, `ch1c2_1`, `p4b`, `p4c` | [location_test.gd](../../game/scripts/location_test.gd), [ch1c2_1_smoke_test.gd](../../game/tests/ch1c2_1_smoke_test.gd), [p4b_smoke_test.gd](../../game/tests/p4b_smoke_test.gd) |
| 地域 3D/地図・調査・採掘・交通・操業・精製・ストリーム | `region`, `sx1`, `ops1`, `t1b`, `mine1b`, `proc5c`, `ui2`, `m14` | [region_test.gd](../../game/scripts/region_test.gd), [ops1_smoke_test.gd](../../game/tests/ops1_smoke_test.gd), [t1b_smoke_test.gd](../../game/tests/t1b_smoke_test.gd), [mine1b_smoke_test.gd](../../game/tests/mine1b_smoke_test.gd), [proc5c_smoke_test.gd](../../game/tests/proc5c_smoke_test.gd), [ui2_smoke_test.gd](../../game/tests/ui2_smoke_test.gd) |
| 特別発注・市場・帳簿・保存/互換 | `sandbox`, `m14` | [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd), [m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd) |
| 惑星・複数拠点・地域間輸送・ポート市場 | `w2`, `w3` | [w2_smoke_test.gd](../../game/tests/w2_smoke_test.gd), [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) |
