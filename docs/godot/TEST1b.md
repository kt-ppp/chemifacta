# TEST1b — dev ビルド最適化と重複待機削減の実装・計測記録

- 関連設計: [TEST1a.md](TEST1a.md)（全体計測と分析）
- 方針: 全面統合（`suite_runner`・共有ワールド）は見送り、**段階 0（`Cargo.toml` 開発プロファイル最適化）**・**段階 1（既存 6 スイートの安全かつ効果の大きい待機削減）**・**段階 2（[TESTING.md](TESTING.md) 策定と `--only` 対応）** を段階ごとに実装・コミット・計測する。

---

## 段階 0：開発用ビルドの最適化（`Cargo.toml`）

### 変更内容

[Cargo.toml](../../Cargo.toml) の `[profile.dev]`（`debug = "line-tables-only"` および外部依存の `debug = false`）を維持したまま、`[profile.dev.package.*]` に未指定だった以下の 7 パッケージについて、まず `opt-level = 1` と `opt-level = 2` を比較計測したうえで、コーディネーター決定により **`opt-level = 2` を採用** した。

- `chemifacta-world`
- `chemifacta-logistics`
- `chemifacta-industry`
- `chemifacta-lab`
- `chemifacta-research`
- `chemifacta-godot`
- `serde_json`

### 計測結果（変更前 / `opt-level = 1` / `opt-level = 2`）

- 計測条件:
  - `(a)` 日送り速度: `sandbox` スイート（[sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd)）の `ledger_open_for_sixty_days()`（単一地域 60 日連続日送り）およびスイート全体の実時間（`XDG_DATA_HOME` を `/dev/shm` 配下に分離、変更前は [TEST1a.md](TEST1a.md) 計測値）。
  - `(b)` コールドビルドと `target` 容量: 隔離した `CARGO_TARGET_DIR=/dev/shm/test1b-target` 上で `cargo build --locked -p chemifacta-godot` を実行し計測後削除。
  - `(c)` `core` 変更後リビルド: 上記直後に `touch crates/chemifacta-core/src/lib.rs` を行い同コマンドを再実行。

| 項目 | 変更前（7 対象 = `opt 0`） | `opt-level = 1`（比較計測） | **`opt-level = 2`（採用）** |
|---|---:|---:|---:|
| **(a) 60 日日送り計（ms）** | 182,523 ms | 53,891 ms（`-70.5%`） | **32,165 ms**（`-82.4%`） |
| **(a) 1 日あたり（秒/日）** | 3.04 秒/日 | 0.90 秒/日（3.39 倍） | **0.54 秒/日**（5.67 倍） |
| **(a) `sandbox` スイート全体** | 349.24s | 132.52s（`-62.1%`） | **91.92s**（`-73.7%`） |
| **(b) コールドビルド時間** | 20.06s（user 112.84s） | 28.18s（user 182.47s） | **34.64s**（user 257.36s） |
| **(b) コールド時 `target` 容量** | 1.5 GB | 1.6 GB（1,538 MB） | **1.7 GB**（1,720 MB） |
| **(c) `core` 更新リビルド時間** | 2.82s（user 3.30s） | 2.80s（user 3.39s） | **2.82s**（user 3.47s） |
| **(c) リビルド後 `target` 容量** | 1.8 GB | 1.9 GB（1,927 MB） | **2.2 GB**（2,157 MB） |

> 注: `opt-level = 1` および採用後の `opt-level = 2` 双方で [tools/test-rust.sh](../../tools/test-rust.sh) を全実行し、どちらも unit + integration **845 passed**（0 failed, 1 ignored）、doc tests **5 passed**、計 **850 passed**（`examples` 型確認含む）となり、最適化によるフィクスチャ一致・浮動小数・決定論への影響がないことを確認した。また `sandbox_smoke_test.gd`（243 checks）も双方で結果変化なく全項目 PASS した（本体 `target/` 容量は `opt=1` 単体時 4.2 GB = 4,285 MB、`opt=2` 追記蓄積後 7.6 GB = 7,700 MB）。

### 採用判断と理由（`opt-level = 2` 採用）

- 1 日あたり日送り処理が **3.04 秒/日 → 0.54 秒/日（5.67 倍高速）** まで縮み、`opt-level = 1`（0.90 秒/日）と比べても日送り時間をさらに約 40% 短縮できる。
- 代償となるコールドビルド時間の増加（+14.6 秒）とリビルド後キャッシュの増加（+0.4 GB）は、日次テスト群の時間短縮効果に対して十分に許容範囲内であり、`core` 更新時の再ビルド時間（2.82s）も劣化しない。
- [tools/test-rust.sh](../../tools/test-rust.sh) 全 850 件が `opt-level = 2` でも同一結果で PASS したため、`opt-level = 2` を採用して段階 1・2 へ進む。

---

## 段階 1：重複した長い待ちの削減（既存ファイル構造を維持）

試験ファイルの統合・削除は行わず、対象 6 本（および移設先 [ch1c1_smoke_test.gd](../../game/tests/ch1c1_smoke_test.gd)）から重複した長い待ちと再演だけを取り除いた。動作の確認そのものを削った箇所はなく、同等確認を別試験または同一タイムライン上の既存時点へ移設している。

### 削った確認・待ちと移した先の一覧

| 対象 | 削った待ち・重複確認 | 移した先 / 維持した保証 |
|---|---|---|
| `w3` ([w3_fixture.gd](../../game/tests/w3_fixture.gd), [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd)) | 終盤（Day 66 付近）に R4〜R6 調査隊を送り **約 60 日追加で待つ**区間 | 第 1 日に R2・R3 と同時に R4〜R6 へ派遣（R4〜R6 の到着確認 `finish_expeditions`、R2 稼働後の **拠点設立・地域画面・現地調査依頼** は `far_regions()` にそのまま維持） |
| `p4a` ([p4a_smoke_test.gd](../../game/tests/p4a_smoke_test.gd)) | ① `W3.survey_parties()` 34 日＋R2 特需待ち `port_order()`（57 日）<br>② 塩湖施設ボタン確認 `region_button()`<br>③ パネル配置 7 回開閉<br>④ 硫酸パネル独自 400 回上限滴定ループ `titration()` | ①② **R2 特需の空倉庫時拒否・R1 実験台容器の選択肢比較・塩湖施設ボタン表示/非表示** を [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) の `top_bar()` / `port_order()` に移設（`port_order` では微量の部分在庫を市場売却してから空倉庫 `delivery_sources.is_empty()`・`SubmissionVessel.item_count == 0` を確認）<br>③ パネル配置は代表 **2 画面 × 2 解像度（`1280x720`・`1600x900`）= 計 4 回** に整理<br>④ 「滴定前非表示・最新 1 件更新・手入力なし計算」を [ch1c1_smoke_test.gd](../../game/tests/ch1c1_smoke_test.gd) の `titrate_and_calculate(true)` に移設（撮影上限も `shots.size() == 4` へ整合） |
| `sandbox` ([sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd)) | ① 帳簿開放 **実 60 日送り**<br>② `demand-*` 受注待機のためだけの **2 回目 `start_new() + advance_days(14)`**<br>③ 市場売却ロット待ち最大 30 日 `while` ループ | ① **実 31 日（月跨ぎ＋[W3_1.md](W3_1.md) の約 20 日超閾値）** に短縮し、60〜100 行規模（+65 行＝100 行超）および `Σ` 集約行は `ledger.render_entries()` への合成行注入で検証<br>② 連続 31 日中の **第 15 日到達時点** での自動発注生成と `orders` UI 確認・保存再現へ移設<br>③ 32 日稼働で蓄積済みの倉庫在庫からそのまま市場積出 |
| `mine1b` ([mine1b_smoke_test.gd](../../game/tests/mine1b_smoke_test.gd)) | 第 2 炭鉱の資金切れまで **最大 30 日** 進めるループ | [ops1_smoke_test.gd](../../game/tests/ops1_smoke_test.gd) と同じ `spend_down_to(100)`（実設備購入による残高低下）を導入し **1〜3 日で資金切れ停止・撤去** を確認 |
| `sx1` ([sx1_smoke_test.gd](../../game/tests/sx1_smoke_test.gd)) | `1,000 kg` 到達まで **最大 30 日** 待つループ | `> 0.0 kg`（初生産バッチ到達まで、最大 10 日枠内）に変更し、**調査 2 日公開・秘密値非露出・第 1 地域商人輸出拒否** の全確認を維持 |
| `m14` ([m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd)) | ① `soda_ash` 納品待機（`required_mass` まで十数日 × 2 ワールド並列）<br>② 後半の `soda_ash` 受注納品と `market_quote_component` / `sell_market_component` 売買 | ① 対照ワールドとの比較を **最小 5 日（建設＋塩化物上昇確認）** へ短縮（圧縮保存・1 日リプレイ再現・`arrears_ui`・`compatibility` は維持）<br>② 売買・配送フローは [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd)（注文納品＋市場積出）および [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd)（`Na2CO3` 市場・輸出・輸送）に残して重複を削除 |

### 段階 1 単体実行での効果確認（`opt-level = 2` 環境）

| スイート | 変更前（[TEST1a.md](TEST1a.md)） | 段階 0＋1 後（単体実測） | 項目数 |
|---|---:|---:|---|
| `p4a` | 270.67s | **8.42s** | P4A PASS / 82 checks |
| `ch1c1` | 48.63s | **44.31s** | CH1C1 PASS 344 checks |
| `sandbox` | 349.24s | **73.60s** | S SANDBOX PASS / 248 checks |
| `mine1b` | 87.40s | **19.77s** | MINE1B PASS 155 checks |
| `sx1` | 118.54s | **28.65s** | SX1 PASS / 72 checks |
| `m14` | 185.20s | **55.58s** | M14 PASS / 110 checks |
| `w3` | 717.03s | **103.36s** | W3 PASS / 204 checks |

> あわせて [check-ui-text.py](../../tools/check-ui-text.py)（2,085 キー・未登録日本語リテラル 0 件・例外 197 件）の PASS を確認済み。

---

## 段階 2：運用ルール確定（`TESTING.md`）と `--only` 対応

- [TESTING.md](TESTING.md) を確定版として作成した（小さな画面修正で新ファイルを作らない／Worker は `--only <名前>` で触った画面だけ流す／全スイートはマージ時に 1 回／長い日送りを足さず既存時点に相乗り／必須 5 要件と撮影・文言例外規約を維持）。
- [tools/test-godot.sh](../../tools/test-godot.sh) に `--only <名前>`（カンマ区切り・複数指定・`process-shutdown` 一括指定、`--list`）を追加し、スイート別時間表・RSS・合計時間の計測出力をそのまま残した。

---

## 最終計測・変更前後の全スイート時間比較

すべての実装完了後に `bash tools/test-godot.sh` を **1 回実行** し、[TEST1a.md](TEST1a.md) の変更前計測と比較した。

- **変更前（[TEST1a.md](TEST1a.md)）**: テスト本体 **3214.70 秒（53.58 分）**、前処理込み全体 **3242.08 秒（54.03 分）**
- **変更後（段階 0＋1＋2 完了時）**: テスト本体 **952.77 秒（15.88 分）**、前処理込み全体 **958.65 秒（15.98 分）**（**-70.4% / 約 3.38 倍高速**、目標 20 分以内を達成。計 **12,725 checks** ＋ `text` / `test` 全 PASS）

| ステップ / スイート | 変更前 Real(s) | 変更後 Real(s) | 変化率 | 最終出力マーカー |
|---|---:|---:|---:|---|
| `check-ui-text` | 3.34s | **3.20s** | -4.2% | UI TEXT PASS (2,085 keys; 0 uncatalogued; 197 exceptions) |
| `build-godot` | 21.20s | **0.11s** | -99.5% | 増分済みバイナリ確認 |
| `import` | 2.34s | **2.00s** | -14.5% | Godot インポート確認 |
| `text` | 0.24s | **0.24s** | +0.0% | T1 TEXT PASS: 2085 messages, import fidelity, fallback and locale changes |
| `test` | 0.53s | **0.51s** | -3.8% | M2-G PASS: extension, provenance, errors, typography, scene and layout |
| `lab` | 6.53s | **2.85s** | -56.4% | M5 PASS / 746 checks |
| `notebook` | 6.85s | **6.10s** | -10.9% | M5.2 PASS / 537 checks |
| `challenge` | 9.18s | **8.43s** | -8.2% | M6-UI PASS / 738 checks |
| `facility-data` | 0.25s | **0.24s** | -4.0% | M8 DATA PASS: 263 checks; layout, ports, persistence, snapshots, overlays and deterministic UI mock |
| `facility-view` | 1.26s | **1.26s** | +0.0% | M8 VIEW PASS 76 checks |
| `process` | 18.89s | **16.75s** | -11.3% | M9 PROCESS PASS 53 checks |
| `process-view` | 8.52s | **8.24s** | -3.3% | M9 VIEW PASS 23 checks |
| `process-shutdown-ref-release` | 3.22s | **3.22s** | +0.0% | M9.1 SHUTDOWN PASS ref-release 3 checks |
| `process-shutdown-runner-close` | 3.41s | **3.22s** | -5.6% | M9.1 SHUTDOWN PASS runner-close 3 checks |
| `process-shutdown-node-free` | 3.68s | **3.69s** | +0.3% | M9.1 SHUTDOWN PASS node-free 4 checks |
| `process-shutdown-scene-switch` | 3.78s | **3.87s** | +2.4% | M9.1 SHUTDOWN PASS scene-switch 5 checks |
| `process-shutdown-app-quit` | 3.69s | **7.27s** | +97.0% | M9.1 SHUTDOWN PASS app-quit 3 checks |
| `region` | 6.99s | **2.57s** | -63.2% | M10G PASS: 92 checks |
| `location` | 9.47s | **5.37s** | -43.3% | M12UI PASS 793 checks |
| `sandbox` | 349.24s | **73.43s** | -79.0% | S SANDBOX PASS / 248 checks |
| `m14` | 185.20s | **52.74s** | -71.5% | M14 PASS / 110 checks |
| `sx1` | 118.54s | **29.49s** | -75.1% | SX1 PASS / 72 checks |
| `ops1` | 112.31s | **40.46s** | -64.0% | OPS1 PASS / 95 checks |
| `t1b` | 89.92s | **28.47s** | -68.3% | T1B PASS / 101 checks |
| `r1` | 50.31s | **25.96s** | -48.4% | R1 PASS 259 checks |
| `r2` | 69.33s | **31.96s** | -53.9% | R2 PASS 70 checks |
| `ch1c1` | 48.63s | **48.62s** | -0.0% | CH1C1 PASS 344 checks |
| `ch1c2` | 92.70s | **25.63s** | -72.4% | CH1C2 PASS 2002 checks |
| `ch1c2_1` | 27.45s | **10.90s** | -60.3% | CH1C2_1 PASS 46 checks |
| `r3b` | 85.96s | **56.55s** | -34.2% | R3B PASS 418 checks |
| `r3c` | 70.91s | **34.51s** | -51.3% | R3C PASS 149 checks |
| `p4a` | 270.67s | **8.43s** | -96.9% | P4A PASS / 82 checks |
| `p4b` | 57.75s | **26.05s** | -54.9% | P4B PASS / 257 checks |
| `p4c` | 32.56s | **8.53s** | -73.8% | P4C PASS 59 checks |
| `mine1b` | 87.40s | **22.79s** | -73.9% | MINE1B PASS 155 checks |
| `w2` | 242.31s | **69.69s** | -71.2% | W2 PASS / 88 checks |
| `w3` | 717.03s | **104.32s** | -85.5% | W3 PASS / 204 checks |
| `name1` | 42.22s | **12.98s** | -69.3% | NAME1 PASS / 1389 checks |
| `ui1` | 73.69s | **43.39s** | -41.1% | UI1 PASS 420 checks |
| `proc4c` | 63.28s | **36.09s** | -43.0% | PROC4C PASS / 540 checks |
| `proc5c` | 142.56s | **55.14s** | -61.3% | PROC5C PASS / 226 checks |
| `guide1` | 30.33s | **12.48s** | -58.9% | GUIDE1 PASS (487 checks) |
| `ui2` | 67.91s | **20.33s** | -70.1% | UI2 PASS 1565 checks |
| **テスト計（前処理除く）** | **3214.70s (53.58 分)** | **952.77s (15.88 分)** | **-70.4%** | **全 40 実行 PASS** |
| **全体計（前処理含む）** | **3242.08s (54.03 分)** | **958.65s (15.98 分)** | **-70.4%** | **目標 20 分以内を達成** |

### 最終品質チェック結果（すべて変更後の最終状態で 1 回確認）

- `bash tools/test-godot.sh`: PASS（テスト 952.77s = 15.88 分、全体 958.65s = 15.98 分、0 errors、`check-ui-text.py` 含み全 PASS）
- `tools/test-rust.sh`: PASS（unit + integration **845 passed**, 0 failed, 1 ignored / doc **5 passed** / **total 850 passed** / `examples` チェック OK）
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS（警告 0 件）
- `cargo fmt --all -- --check`: PASS（差分 0 件）

### 残余上位スイート（今後さらに短縮したい場合の候補）

目標の 20 分以内（実績 15.98 分）は達成済みだが、今後のさらなる短縮（例えば 10 分以内）を狙う場合は以下が上位候補になる。

1. `w3` (104.32s) / `w2` (69.69s): 依然 R2 の 34 日＋57 日特需待ちおよび `w2` の重複 34 日＋15 日輸送を持つため、`w2` の街道輸送・`OLD_SAVE` 確認だけを `w3` へ移せば約 65〜70s 縮む。
2. `sandbox` (73.43s): 保存検証＋31 日帳簿＋市場輸送で構成。`schema 1`・`31 日` 以降の追加待ちはほぼ下限に近い。
3. `r3b` (56.55s) / `ui1` (43.39s) / `proc4c` (36.09s) / `r3c` (34.51s) / `r2` (31.96s) / `r1` (25.96s): 各ファイル個別の滴定・`advance_days(4)`・`survey_sources()` を共有または最小工場のみに集約すれば計 100s 前後縮められる。
4. `proc5c` (55.14s) / `m14` (52.74s) / `ops1` (40.46s) / `t1b` (28.47s): それぞれ独立の `start_new()`・工場稼働を持つ群。


