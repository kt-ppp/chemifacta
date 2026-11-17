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
