# PERF2 — 環境の日次計算を結果一致で最適化

2026-11-02。対象は `chemifacta-environment`。物理モデル、係数、保存形式、公開 API、
日次の全保存則監査を維持する。外部クレート・アセット追加、git commit はない。

## 計測で選んだ方針

変更前は BAL2 の revision `4ed699ace7e5903a14a1f18098755058b3b7551b`。
開始時点のソースを `/tmp/chemifacta-perf2-before` へ固定した。
変更後の `/tmp/chemifacta-perf2-after` は、そのコピーへ環境 crate だけを差し替えたもの。
同時進行の SX1 の world/economy/Godot 変更を、この性能比較と BAL2 一致検証へ混入させない。

一時的な段階計測では、水域ループが約15〜19 ms/日、大気・排出が約0.5 ms/日だった。
河道約25,862個のうち、同日内の同一入力が約21,600〜22,000個を占める。
翌日の在庫・流入・自然流入の完全一致を使うキャッシュも試したが、µg の年量配分端数が
日々変わり、ほぼ再利用できず遅くなったため採用しなかった。
自然流入クラスごとの直近1件照合も約10%のヒットに留まり、追加費用のため取り下げた。
大気計算の有効距離を狭める変更や、未排出の上流の状態更新を省く変更は行っていない。

採用した最適化:

- 当日中の完全一致キャッシュを、混合用の一時在庫を作る前に照合する。
  キーは変更前の全在庫、実際の上流・排出・沈着流入、同日自然流入を決める不変の年量クラス。
  hash が衝突しても全成分を比較し、HashMap の反復順を計算順に使わない。
- 河道の2回の加算と完全混合の整数除算を同じ順の意味でまとめ、到着・混合用の中間 Arc を省く。
  到着総量、混合総量、各成分の積の overflow 検査を保持する。
  全量流出でも元の `質量 × 水量` の検査を省かない。
- 同じ自然流入クラスの台帳反復加算を、出現回数との checked 整数積で集約する。
  全項が非負なので、値・総量・overflow の受理範囲は反復加算と一致する。
  当日の全自然流入・湖の雨を含む総量が収まらない場合は元のノード順へ戻す。
  後方の極大量と前方の不正取水が重なった場合も、元と同じエラーを先に返す。
- ソート済み水域ノードへのインデックスを再構築時に求め、日次は互いに異なる可変参照を
  配列から一度ずつ取り出す。毎日のノードIDによる BTree 検索を省く。unsafe は使わない。
- 取水量ゼロの水域で、ゼロ取水・空輸出台帳加算を繰り返さない。
- 全在庫の監査集計は、化学種・相別の checked 整数和を直接作る。
  既存の検証済み化学種IDは直接添字、不定の化学種は従来どおり組成式・相で比較する。
  全水域・土地を毎回走査し、監査回数を減らさない。
- 頻出する検証済み化学種の正規化式文字列は静的に保持し、在庫複製時の文字列参照カウントを省く。
  任意の化学種は Arc で共有する。式・電荷・相の同定と全保存 byte は変わらない。
- 不変な在庫の水量を遅延キャッシュし、copy-on-write の全変更経路で無効化する。
  同じ Arc の在庫同士は内容が必ず同じなので、比較時に同一性を先に確認する。

## 結果一致と境界

BAL2 の既存 `chemifacta-economy/tests/perf1.rs` と `tests/fixtures/perf1/*.pf1` を使う。
fixture は再収録・上書きしていない。world/runtime/economy の全文 byte 列と runtime の
全状態を照合する。1工場は6日目に保存復元してキャッシュがない状態から継続し、
1/10工場とも全13日の保存則監査を行う。
環境の既存15日分の小規模/標準地域の全状態・診断、極大整数、負のゼロ、保存往復も維持する。

追加した回帰検証:

- 河道のまとめた計算を、元の加算→加算→混合取水と2,048条件で直接比較する。
  前半は通常量の整数端数、後半は微量・ゼロ・極大量・u128積の overflow を含む。
- 監査の直接和と自然流入の回数付き加算を元の反復加算と比較する。
  任意の化学種、同じ組成の異相、加算順序、総量・成分量の overflow を含む。
- 水量の遅延キャッシュを評価した後に、加算・除去・混合取水・複製分離を検証する。
  静的な式文字列も既存のパーサーと照合する。
- 前方の不正取水と、後方の年量配分/自然流入台帳の overflow を同時に与え、
  元と同じ最初のエラーおよび全状態の取り消しを検証する。

## 性能条件と再実行

Linux x86_64 / AMD Ryzen 9 9950X3D / rustc 1.99.1、release、Thin LTO。
`CARGO_PROFILE_RELEASE_LTO=thin` を前後とも指定し、root Cargo.toml は編集しない。
BAL2 の既存 `regional_day` example を変更せず使う。
seed `0x4348454d`、40 km・161×161格子、3日 warmup 後10日分の完全な日次更新を計時する。
生成・調査・建設・保存・Godot描画は含めず、複製・生産・調達・物流・環境・経済・全監査を含む。

1工場は基準能力953.936 kg/日。10工場は BAL2 と同じ選択可能な0.1倍の各95.394 kg/日。
10基の基準能力工場では共用物流容量により9基が停止するため、そのケースを高速化の証拠にしない。
10工場には性能測定専用資金100,000,000銀を明示的に加える。
計測した全日で延べ10/100工場日が実稼働したことと、全収支の一致を検査する。

```sh
# 変更前は上記revisionから別ディレクトリへ展開。
# 変更後は同じディレクトリ構成のコピーに環境crateだけを差し替える。
CARGO_PROFILE_RELEASE_LTO=thin cargo build --release --locked \
  -p chemifacta-economy --example regional_day
# 前後それぞれ、引数1と10を各3プロセス実行し、mean_msの中央値を取る。
target/release/examples/regional_day 1
target/release/examples/regional_day 10
CARGO_PROFILE_RELEASE_LTO=thin cargo test --release --locked \
  -p chemifacta-economy --test perf1
cargo test -p chemifacta-environment --locked
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
```

## 最終の性能比較

他ワーカーとコーディネーターのビルド・テスト終了後の静止枠で実行した。
CPU affinity は指定していない。各工場数で「前→後、後→前、前→後」の順に独立プロセスを起動した。
段階計測用のソース複製ではなく、未変更の example と実際の環境 crate のバイナリを使う。
BAL2 文書の既往値ではなく、今回の Thin LTO の前後測定値同士で比較する。

|工場数|倍率/基|前3回 ms/日|後3回 ms/日|前中央値|後中央値|短縮|目標|
|---:|---:|---|---|---:|---:|---:|---|
|1|1.0|26.2253453, 32.7663556, 29.0768642|17.7020352, 19.6676492, 15.0492275|29.0768642|**17.7020352**|39.120%|20 ms以下：成功|
|10|0.1|64.4716103, 57.2294201, 55.4440484|43.1399885, 40.5687835, 42.5670902|57.2294201|**42.5670902**|25.620%|100 ms以下：成功|

全12実行で実稼働は10/100工場日、全収支一致。更新後は全3回とも各目標以下。
1回目の前後で保存した6組の world/runtime/economy はすべて全 byte 一致し、
既存 BAL2 fixture の manifest の byte 数・SHA-256ともすべて一致した。

|保存ファイル|bytes|前後共通のSHA-256（BAL2 manifestと一致）|
|---|---:|---|
|world-1.json|1,069,815|`998d99137b300ccdc3a55cd3bbf7aaf0bb0b6e62f84e49c647d4c3199d72fa68`|
|runtime-1.json|2,876,790|`29dfa84e7497f7e324cfc532647ea1daa42f07b358bf06872429bdb6fb5f135b`|
|economy-1.json|70,152|`ad911a1d473bb1f82aa2fa74faba619fa08414b43882729cdcf8946e882fed22`|
|world-10.json|1,071,136|`f0a17724576b85ac80caa9e74bbf6f360126d1fed63723a98cc595336efcc68c`|
|runtime-10.json|2,970,065|`0f3c1114962451bcd2bd14c8f59c49da005d2001a7c1df3eff5d8767b5d71914`|
|economy-10.json|576,293|`67710764455da5872382f75b3534c4cc698359cc8a7493f4a82f357ba16524ae`|

生データは `/tmp/chemifacta-perf2-final.json`、全12回の出力は
`/tmp/chemifacta-perf2-measure.log`、計測用scriptは `/tmp/chemifacta-perf2-measure.py`。
前後の保存原本は `/tmp/chemifacta-perf2-final-{before,after}-states/` に保持する。
これらの一時ファイルがなくても、上の revision と crate 差し替え・既存 fixture・次の手順で追試できる。

```python
import json, statistics, subprocess
bins = {
    "before": "/tmp/chemifacta-perf2-before-target/release/examples/regional_day",
    "after": "/tmp/chemifacta-perf2-target/release/examples/regional_day",
}
for count in (1, 10):
    samples = {version: [] for version in bins}
    for repetition in range(3):
        order = ("before", "after") if repetition % 2 == 0 else ("after", "before")
        for version in order:
            out = subprocess.check_output([bins[version], str(count)], text=True)
            row = json.loads(next(line.split("=", 1)[1] for line in out.splitlines()
                                 if line.startswith("BAL2_PERF_JSON=")))
            assert row["conservation_balanced"]
            assert row["produced_factory_days"] == count * row["measured_days"]
            samples[version].append(row["mean_ms"])
    print(count, samples, {v: statistics.median(s) for v, s in samples.items()})
```

## 最終検証

計測済みと同じ最終実装（極大量のエラー順序fallbackを含む）で再実行した。

- `cargo test -p chemifacta-environment --locked`: **36件成功、失敗0、ignore0**。
  単体6件、環境24件、既存状態/診断/保存fixture6件。
- `cargo test --workspace --locked`: **54スイート・491件成功、失敗0、ignore0**。
  同時進行のSX1を含む作業ディレクトリで実行し、BAL2全文fixture2件も成功。
- `CARGO_PROFILE_RELEASE_LTO=thin cargo test --release --locked -p chemifacta-economy --test perf1`:
  **2件成功**。性能比較用に固定したBAL2ソースへ最終環境crateだけを差し替えて実行した。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: 成功。
- `cargo fmt --all --check`、`git diff --check`: 成功。

workspaceテストには既存world/logisticsの `measure` example出力名衝突のCargo WARNINGがある。
テスト失敗やclippy警告ではなく、所有範囲外の名前変更は行っていない。
ログは `/tmp/chemifacta-perf2-{environment-test,workspace-test,bal2-test,clippy,fmt}.log`。
追加テストを検証する途中の実装は取り下げたものを除き修正・再実行済みで、残る失敗はない。

## 適用限界・変更ファイル

測定範囲は標準地域の BAL2 1/10工場の13日間。100工場・長期経済・複数地域・Webは未計測。
同一OS/CPU上でビット一致を確認しており、超越関数のOS/CPU間一致を保証するものではない。
UI・画像・アセットの変更や制作はない。Godotの画面検証は本タスクでは未実行。
出荷用 root Cargo.toml への Thin LTO 反映は所有範囲外のためコーディネーターへ依頼した。

- `crates/chemifacta-environment/src/lib.rs`: 台帳集約、入力照合、河道探索、取水、全監査集計、境界テスト。
- `crates/chemifacta-environment/src/material.rs`: 同値な混合計算、在庫集計、式・水量の保持、回帰テスト。
- `docs/perf/PERF2.md`: 方針、計測、生データ、全状態一致、再現手順、検証結果。
