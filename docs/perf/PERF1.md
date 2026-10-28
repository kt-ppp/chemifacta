# PERF1 — 日次更新と保存データの最適化

2026-10-29。公開 API、化学モデル、計算順、日次の全保存則監査を維持する。
新しい外部クレート・アセット・データ係数変更・git commit はない。

## 実装とボトルネック

M14 の「工場生産・原料調達」には、原料 port ごとの全 RegionalIndustry / Region 複製、
同一工程の二重 solve、日ごとのモデル・価格 TOML 解析が含まれていた。

- 工程の定常結果から必要な入力量・境界入力量・加熱量だけをキャッシュする。
  製法と全11設定の `f64::to_bits()` を直接比較し、ハッシュ衝突を避ける。
  キャッシュは保存しない。保存復元・設定・製法変更後は再計算する。
  入庫の有無、所持金、原料品位・残量、実輸送は毎日評価する。
  現行の solve 入力は製法・運転条件と不変の同梱モデルであり、実在庫は定常解の入力ではない。
- 調達は必要な試料・費用・実輸送を小さな候補値で先に計算し、成立後に確定する。
  原料ごとの全地域産業複製を除いた。鉱石採取だけは world の公開 API を保つため
  候補 Region を複製する。水は元の整数完全混合と同じ量をプレビューしてから採取する。
  期待される拒否は確定前に処理し、それ以降の異常は外側の日次トランザクションを取り消す。
- 同梱 ProcessModel / Costs は成功した構築結果だけを OnceLock で共有する。
  同梱データは不変のコンパイル入力で、外部から価格を変更する API を制限しない。
- 環境の不変の地理・表面・排水順序は Arc で共有し、物理在庫は copy-on-write で独立させる。
  在庫内部はソート済みの小さな配列とし、公開 `entries()` の BTreeMap は要求時だけ作る。
  化学種の同定は検証済みの不変な組成式と相を共有し、定型種の比較で再パースを避ける。
- 日次流入は排水順に対応する連続配列へ置き、同じ年量の当日分配は一度だけ計算する。
  河道の完全混合は、その日の **変更前の全在庫＋実際の全流入** が完全一致する場合だけ再利用する。
  内容fingerprintの衝突時も全要素を照合する。その日限りのキャッシュであり、
  不変・定常と仮定して翌日や別条件の結果を流用しない。湖と取水は元の処理を維持する。
  全ノードの実流量・自然流入・収支・診断を更新し、保存則を維持する。

日次全体の原子性を担保する複製は残す。保存則監査は省略せず、各日の全化学在庫・
世界・物流・統合の収支を検証する。非表示地域も同じ更新処理を使う。

## 保存形式と移行

- Environment version 2: 化学種・在庫・水域種別の辞書、座標/IDの tuple 行、格子の連続区間。
  µg は10進文字列、浮動小数点は IEEE-754 の16桁hexとし、負のゼロも保持する。
  旧 version 1 を検証して読み込み、次回保存で version 2 へ移行する。
- RegionalIndustry version 2: Environment / Logistics を JSON の子オブジェクトとして保存し、
  多重エスケープを除く。旧 version 1 の文字列・初期の byte 配列も読み込める。
  u64 は Rust の整数、環境 u128 は文字列で扱い、Godot の double に渡さない。
- Workspace schema 3: schema 2 本文の UTF-8 を Godot 組込み Zstd で圧縮し、
  codec・Base64・展開長・SHA-256を持つ JSON 包装へ保存する。
  Rust の個別 JSON は文字列として扱い、圧縮時に数値の再パースをしない。
  旧 schema 1 / 2 と旧ノートのみの移行規約を維持する。
- ディスクと展開後本文の上限は従来の128 MiB、Environmentは64 MiB。
  宣言した展開長を上限検証してから固定長展開し、実長・hash・UTF-8・内部schemaを検証する。
  一時ファイルからのrename、全候補セッションの検証後commitを維持する。

## 一致検証

最適化前の revision `1454cb80a9aaaa67385053b45c25de16a599156a` のソースを
`/tmp/chemifacta-perf1-before` に固定し、標準161×161地域で
1工場・10工場の13日後の **world / runtime / economy 全JSON** を保存した。
その原本は `crates/chemifacta-economy/tests/fixtures/perf1/*.pf1` に情報を失わない
テスト専用LZ形式で保持する。`manifest.json` は展開後のbyte数とSHA-256を記録する。
10工場のfixtureは1工場の原本を辞書として使う。製品量や収支だけの比較ではない。

`crates/chemifacta-economy/tests/perf1.rs` は同じ初期状態・入力・日数を新実装で実行し、
旧原本を検証付きロードで移行した全保存byte列と比較する。日次監査も毎日行う。
1工場ケースは6日目に保存復元し、キャッシュが空の状態から再開する。
別の単体検証で設定変更・製法変更・不正入力時のキャッシュ無効化を確認する。
取水プレビューの `u128` 乗算overflowも、実際のEnvironment採取と同じ型のエラーに
なることを直接照合し、旧来の「その調達portを拒否する」扱いを保つ。
環境単独は旧実装の15日分の状態・診断と全地域の状態・診断を照合する。
Godotでも工場と旧パイロットを保存復元し、同じ日次入力後の world/economy JSON
全文字列を比較する。極大整数、隣接f64、subnormal、負のゼロ、Unicodeの圧縮往復も検証する。

## 計測条件と再実行

Linux x86_64 / AMD Ryzen 9 9950X3D / rustc 1.99.1、release、単一スレッド。
seed `0x4348454d`、標準40km・161×161、調査済み比較用fixture、交易都市の
アンモニア法PILOT・10kg/日・既定NH3回収率0.98。3日warmup後10日平均を
別プロセスで3回実行し、その中央値を用いる。10工場はベンチマーク専用の100万銀を
明示的に追加する。通常プレイの融資・採算を証明するfixtureとはしない。
測定区間は工場が実稼働した延べ日数も出力し、停止による高速化と区別する。

```sh
python3 docs/perf/profile_perf1.py --repo /tmp/chemifacta-perf1-before --label before \
  --snapshot-dir /tmp/perf1-before-states --output docs/perf/measurements_before.json
python3 docs/perf/profile_perf1.py --label after --output docs/perf/measurements_after.json
# fixtureを再収録するときだけ実行（新実装の出力で上書きしない）
python3 docs/perf/pack_fixture.py /tmp/perf1-before-states \
  crates/chemifacta-economy/tests/fixtures/perf1
```

計時だけを追加した一時ソースをビルドする。生産には調達・原料精製を、環境には
内部監査と診断を含む。外側の監査を別計測し、残りは複製・確定・解放・計時費用。
生成・建設・warmup・保存・Godot描画/DTO・host別市場輸送は計時対象外。
合計と各段階はそれぞれ中央値を取るため、段階の合計と合計中央値に小差があり得る。
M14文書の366〜382msは当時の実測で、今回の凍結した同ソースの前測定とは実行差がある。
比率は当時の値を流用せず、今回の対照3回の中央値で計算する。

## 日次の最終前後比較（release、各3回中央値）

| 段階 / ms・日 | 1工場・前 | 1工場・後 | 10工場・前 | 10工場・後 |
| --- | ---: | ---: | ---: | ---: |
| 世界 | 0.000478 | 0.000330 | 0.000528 | 0.000452 |
| 生産・原料調達 | 142.279 | 1.293 | 1351.603 | 4.784 |
| 物流 | 0.051 | 0.012 | 0.156 | 0.060 |
| 環境（内部監査・診断を含む） | 137.111 | 16.880 | 136.347 | 18.622 |
| 経済 | 0.380 | 0.462 | 19.898 | 26.087 |
| 全収支監査（外側） | 8.552 | 2.326 | 8.676 | 3.671 |
| 複製・確定・解放・計時 | 20.398 | 2.349 | 19.497 | 3.401 |
| **合計** | 308.951 | 23.298 | 1535.629 | 56.865 |

**1工場23.298ms/日 ≤30、10工場56.865ms/日 ≤150で、両目標を達成。**
前後の全12回とも計測10日間の実生産は延べ10/100工場日、全収支一致。
1工場の3実行は 23.298, 25.423, 22.245ms/日、
10工場は 56.865, 56.392, 57.967ms/日。
生データと内訳は [更新前](measurements_before.json) / [更新後](measurements_after.json)。
取水overflow境界修正を含む最終コードのworkspace/Godot検証が全完了してから、更新後の3実行を行った。

## ベンチマーク地域の保存内訳（非圧縮Rust archive）

| 要素 / bytes | 1工場・前 | 1工場・後 | 10工場・前 | 10工場・後 |
| --- | ---: | ---: | ---: | ---: |
| Environment単独 | 25,675,510 | 2,707,390 | 25,682,509 | 2,709,403 |
| runtime内Environment field | 30,493,100 | 2,707,390 | 30,501,189 | 2,709,403 |
| runtime内物流field | 176,918 | 156,278 | 176,927 | 156,287 |
| runtimeの残り | 10,471 | 10,471 | 92,687 | 92,687 |
| **地域runtime全体** | 30,680,489 | 2,874,139 | 30,770,803 | 2,958,377 |
| world単独 | 1,069,809 | 1,069,809 | 1,071,133 | 1,071,133 |
| economyドメイン単独 | 68,865 | 68,865 | 568,890 | 568,890 |

同じ地域runtimeの環境はエスケープ済み約30.5MBから約2.7MB、地域runtime全体は約30.7MBから約2.9MBへ縮小。
この表は内部archiveで、既存のGodot adapter用市場/パイロット物流を含む全workspaceとは区別する。
全体の5MB判定は次の実ゲームのディスク保存で行う。

## 保存サイズ（実ゲーム、同じ操作列）

Godot 4.7.2 / headless。新規開始 → 発注1を実納品 → 中口借入 → 実調査 →
湖岸アンモニア法（回収率0.995） → 200kgの共通fixture。
研究ノートは空、labの実験履歴と経済/輸送/借入/環境を含む。
新規時と工場状態はそれぞれ同じ入力操作列で比較する。

| 実保存の要素 | 変更前 bytes | 変更後 bytes |
| --- | ---: | ---: |
| 新規開始直後の全体ディスク保存 | 83,312,402 | **3,518,978** |
| 200kg生産後・day24の全体ディスク保存 | 83,513,727 | **3,560,018** |
| 同状態の圧縮前workspace本文 | 83,513,727 | 26,922,808 |
| 同状態のeconomy API JSON本文 | 58,620,321 | 21,247,690 |
| 同状態のworld API JSON本文 | 1,066,985 | 1,066,985 |
| Zstd本体 | — | 2,669,900 |
| Base64本文 | — | 3,559,868 |
| schema3包装 metadata等 | — | 150 |

200kg状態の新形式の非圧縮内訳は、economy adapter旧物流JSON field token 18,209,356B、
地域adapter JSON field token 2,916,856B、経済ドメイン121,061B、product273B、
その他144B。地域archive本文2,860,192Bのうち環境2,696,799B、地域物流150,693B。
これらは包含関係があるため単純合計しない。圧縮は全workspaceへ一括適用するので、
圧縮後の各ドメインへの一意なサイズ配分はない。

200kgの旧83,513,727B保存を実際に移行したschema3と、新実装で新規開始から
同じ入力列を実行したschema3が **ファイル全byte一致** した。
SHA-256: `c975de440b27ac929ee6160d2c0a4e84af61c9a24a4e859dc8c624a683b33b7c`。
移行後の再ロードと翌日更新も成功した。M14全受入経路には小口借入/即時返済の追加履歴が
あり3,560,062Bとなるが、こちらも5,000,000B以下。

保存計測の再実行例（既存ツールでGodotを取得・build/importしてから実行）:

```sh
tools/build-godot.sh
tools/import-godot.sh
perf1_godot_binary="$(tools/get-godot.sh)"
XDG_DATA_HOME=/tmp/chemifacta-perf1-save "$perf1_godot_binary" --headless --path game \
  --script "$PWD/docs/perf/workspace_save_measure.gd"
python3 docs/perf/save_breakdown.py
```

計測scriptはテスト専用の `user://perf1-workspace.json` と `/tmp/perf1-after-*-economy.json`
を出力する。token内訳は元JSONのUTF-8範囲を数え、数値を再出力しない。

## 検証結果

- `cargo test --workspace --locked`: **52スイート・458件成功、失敗0、ignore0**。
  1/10工場の旧実装全状態fixture比較、キャッシュ無効化、環境33件、既存の全テストを含む。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`: 成功。
- `cargo fmt --check`: 成功。
- `tools/test-godot.sh`: **全スイート成功、終了0、SCRIPT ERROR / ERROR / FAIL は0件**。
  M2-G / M5 697 / M5.2 511 / M6-UI 693 / M8 DATA 263 / M8 VIEW 71 /
  M9 PROCESS 53 / M9 VIEW 23 / M9.1 shutdown5ケース計18 / M10G 88 /
  M12UI 528 / sandbox201 / M14 138。
  借入・発注・生産・単一湖所有・市場到着時売上・輸送中保存・旧形式・破損拒否を含む。
  意図した不正保存/操作の拒否WARNINGは従来どおり出る。

環境内のStockは不変の内容だけをEq/Ord/Hashへ使う。遅延ビュー/指紋用OnceLockによる
`clippy::mutable_key_type` は、キー内容が変化しないことを説明した局所allowとした。
中間実装時の境界テストのコンパイル/fmt/clippy指摘は修正済み。
最終レビューで取水previewのoverflowを既存Environmentと同じ型へ揃える修正を加え、
その後にworkspace458件・clippy・fmt・`tools/test-godot.sh`を全て再実行して成功した。
通常状態の全byte一致と、実取水とのoverflow型・原子性一致を両方確認した。
既存world/logisticsの同名 `measure` exampleによるCargo出力名衝突WARNINGは従来どおり残る。
対象外の名前変更は行わず、テスト/clippyは全成功した。

UI外観・画像・アセットの変更なし。新規画像生成・画面撮影は行っていない。

## 変更ファイル・制作物

- `crates/chemifacta-economy/src/regional.rs`、`tests/perf1.rs`、`tests/fixtures/perf1/`:
  工程キャッシュ、調達の候補確定、保存v2、全状態の旧出力比較。
- `crates/chemifacta-environment/src/{material,lib,air,indicators,world,save,shared}.rs`、
  `tests/{environment,perf1}.rs`、`tests/fixtures/`: 不変データ共有・流入と局所計算・v2移行。
- `game/scripts/{workspace_archive,notebook_workspace,process_test}.gd` と対応する
  notebook/challenge/sandbox/M14のテスト: schema3保存、旧形式と不正入力、完全一致replay。
- `docs/perf/PERF1.md`、`measurements_{before,after}.json`、`profile_perf1.py`、
  `pack_fixture.py`、`workspace_save_measure.gd`、`save_breakdown.py`: 報告・生の3計測・再現手順。

画像・素材なし。デザイン仕様やUI外観の差異なし。既存 `data/economy/` と `data/industry/`
の全ファイルが凍結した変更前と一致することも確認した。BAL1の未追跡ファイルや別ドキュメントは
この成果物に含めず、編集していない。git commitはしていない。

## 適用限界

今回の性能値は序盤の1/10工場・標準格子が対象。100工場、長期の帳簿、複数地域、細格子は未計測。
10工場では次の主な負荷が既存の経済帳簿処理であり、今回その価格・返済・replayの設計は変えていない。
同一実装・同一OS/CPU上での一致を検証する。OS/CPU/Web間の超越関数のビット一致は保証しない。
工業能力・雇用費・経済バランスの変更は別作業とし、本最適化では変更しない。
圧縮保存は論理本文をメモリへ構築する方式で、streaming保存や非同期保存ではない。
全体の非圧縮保存で残る大きな要素は、既存パイロット/市場用adapterの `logistics_json`
（新規状態で約18.2MBの文字列field）であり、本変更では輸送クレートの形式や実経路を変えない。
保存サイズ5 MBは序盤の典型的な保存の目標であり、無制限の研究記録や地域数に対する上限ではない。
