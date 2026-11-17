# TEST1b — dev ビルド最適化と重複待機削減の実装・計測記録

- 関連設計: [TEST1a.md](TEST1a.md)（全体計測と分析）
- 方針: 全面統合（`suite_runner`・共有ワールド）は見送り、**段階 0（`Cargo.toml` 開発プロファイル最適化）**・**段階 1（既存 6 スイートの安全かつ効果の大きい待機削減）**・**段階 2（`docs/godot/TESTING.md` 策定と `--only` 対応）** を段階ごとに実装・コミット・計測する。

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

