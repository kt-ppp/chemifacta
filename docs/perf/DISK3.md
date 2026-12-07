# DISK3 — 開発中のディスクの読み書きをさらに減らす

2026-11-30。決定・執筆：コーディネーター（Claude）。前：DISK1（2026-11-10）、DISK2。

## 測定
- 起動から 3.1 日で SSD への書き込みが約 554 GB（`/proc/diskstats` の sdd、1 日あたり約 180 GB）。DISK1 の後の目安（1 日 80 GB）の 2 倍を超える。
- 主な書き手の見込み：
  1. **Worker の新しい子のワークスペース**：作るたびに全部を空からビルドする（1 つ 12〜15 GB）。段階ごとに新しい子を作っていた。
  2. **全体の確認の二重**：Worker が最後に `tools/test-rust.sh`（全部）と workspace の clippy を流し、マージの後にコーディネーターがもう一度全部を流す。
  3. **コーディネーターの全体の確認の回数**：マージのたびに Rust の全テスト＋clippy＋Godot の全スイート。

## 対策
1. **Worker の作業場所を 2 つに固定して使い回す**（「枠」）。新しい段階は、空いた枠のワークスペースで `git switch -C <新しいブランチ> main` をしてから Worker を `--worktree branch:<新しいブランチ>` で始める。ビルドの結果（`target/`）を使い回すので、空からのビルドがなくなる。枠は消さない（`target/` を残す）。枠でない子のワークスペースは作らない（調査だけの Worker もできるだけ枠で）。
2. **Worker の最後の確かめは、触ったクレートとスイートだけ**：`cargo test -p <触ったクレート> --test all`、`cargo clippy -p <触ったクレート> --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`python3 tools/check-ui-text.py`、`python3 tools/check-ledger.py`、触った画面の Godot のスイート。`tools/test-rust.sh` の全部と workspace の clippy は、マージの後にコーディネーターが一度だけ流す。
3. **コーディネーターの全体の確認をまとめる**：近い時刻に終わった段階は、続けてマージしてから一度だけ確かめる。GDScript とブリッジ（`crates/chemifacta-godot`）を変えないマージは `--rust-only`（Godot の全スイートを流さない）。全体の確認は `.private/orca/verify.sh` で、1 回に書いた GB を最後に出す。
4. **キャッシュは消さない**（**2026-12-07 に変更**：DISK5 の測定の後、利用者の決定で incremental を切った。`cargo clean` はしない）：`target/debug/incremental` を消したり、インクリメンタルを切ったりすると、次のビルドで書く量が増える（2026-11-30 に一度入れて、すぐ戻した）。`cargo clean` もしない（DISK1）。

## 確かめ方
- `.private/orca/disk-baseline-2026-11-30.txt` の書き込みの数（sdd のセクタ）と日時から、1 日あたりの書き込みを出して比べる。目標は DISK1 の後の 1 日 80 GB 以下。

## DISK4（2026-11-30）：瞬間的な読み書きの張り付きを抑える
- 利用者：「ディスクの R/W が 100% に張り付くときがある。瞬間的な圧迫を抑えてほしい」。
- 原因の見込み：cargo は既定で CPU の数（32）だけ並べてコンパイルとリンクをするので、テストの実行ファイルのリンクなどの書き込みが一度に重なる。Worker 2 つとコーディネーターの確認が重なると、さらに重なる。
- 対策：リポジトリの `.cargo/config.toml` で `[build] jobs = 8`（Worker の作業場所も main を取り込めば同じ）。I/O の優先度（ionice）は、ディスクのスケジューラが `none` なので効かない（変えるには root が要るので変えていない）。
- コーディネーターの全体の確認は、Worker が重いビルドをしている間はなるべく始めない（終わってからにする）。
