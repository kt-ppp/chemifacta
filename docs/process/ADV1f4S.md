# ADV1f-4S と小さな修正 3 つ（2026-12-08）

基準：`main` の 014967b。

## 1. 銅の酸化物の画面

[ADV1S.md](ADV1S.md) の「銅の酸化物の画面」に書いた（決めたこと、残っている仮の文 2 つ、直した研究ノートの不具合、画面の写し）。

## 2. 水車の立地比較の渇水

設計：[elec1-electrochemistry.md](../design/elec1-electrochemistry.md)「水車の立地比較の渇水」。食塩電解・ケイ素・アルミニウムの比較で、流量が足りないときは「この時期は川の水が少なく、水車を回せません。」（`location_study.wheel.low_water`）を、調査不足の文と分けて出す。流量はその日の値のまま。

判定（`power_site_estimates_with`）：

- 水車の地点に費用が出ないとき、**水が十分にあるとしてもう一度見積もり**、費用が出るなら理由は流量とする。調査していない原料があれば、水が十分でも費用は出ないので、従来の調査の文のままになる。
- どの地点にも費用がなく、理由が流量の地点が 1 つでもあれば（または落差のある川はあるが水がまったくなければ）、その比較のすべての地点で渇水の文を出す。

確認してほしい点：

- **今の模型の川の流量は一年を通して一定**（BAL3。`reach_min_daily_flow` の注記）。種 8141 の試験では地域 1・3・6 は 160 日間ずっと水車の費用が出なかった。「この時期は」の文は、季節に関係なく流量の小さい川でも出る。季節の流量を入れるか、文を変えるかを決めてほしい。
- 川でない地点（道の候補）は、他の地点に費用があるときは、従来どおり調査の文が出る。この文も理由としては正確でない。
- アンモニア（電解）の比較も同じ水車の探索を使うが、指定の 3 つに入っていないので変えていない。

## 3. 時間を測る試験

`std::time::Instant`（経過時間）を、このスレッドの CPU 時間を測る `CpuTimer`（`tests-common/cpu_time.rs`）に置き換えた。ディスクの制限でプロセスが止められても値が伸びない。64 ビットの Linux では `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` を直接宣言して呼ぶ（新しい crate は足していない。libc は直接の依存になかった）。ほかの環境では経過時間に戻る。上限の値は変えていない。

| ファイル（`crates/` の下） | 測るもの | 上限の判定 |
|---|---|---|
| `chemifacta-core/tests/all/hp1f_coal_gas.rs` | 石炭ガスの型を解く時間 | 表示だけ |
| `chemifacta-economy/tests/all/met2a2_wet_copper.rs` | 湿式銅の工場の 1 日 | 表示だけ |
| `chemifacta-planet/tests/all/cer1d_glassworks.rs` | ガラスの立地比較 | 表示だけ |
| `chemifacta-planet/tests/all/ferm1_works.rs` | 発酵の工場がある 1 日 | あり |
| `chemifacta-planet/tests/all/ferm2_works.rs` | 6 工場がある 1 日 | あり |
| `chemifacta-planet/tests/all/hp1d_ammonia.rs` | アンモニアの立地比較 | 表示だけ |
| `chemifacta-planet/tests/all/hp1e2_nitric.rs` | 硝酸の立地比較 | 表示だけ |
| `chemifacta-planet/tests/all/hp1f2_coke_oven_ammonia.rs` | コークス炉ガスの 1 日と立地比較 | あり（1 日） |
| `chemifacta-planet/tests/all/hp1f_coal_ammonia.rs` | 石炭アンモニアの立地比較 | 表示だけ |
| `chemifacta-planet/tests/all/met1d3_iron.rs` | 製鉄の立地比較 | 表示だけ |
| `chemifacta-planet/tests/all/poly1c2_resin.rs` | 樹脂の工場がある 1 日と、増える時間 | あり |
| `chemifacta-research/tests/all/work.rs` | 研究作業の開始・読み込み・完了 | 表示だけ（別スレッドで準備する分は、そのスレッドで測る） |

測る対象の中核は別のスレッドを作らないので、スレッドの CPU 時間で数え落としはない。

## 4. 確かめたこと

| 項目 | 結果 |
|---|---|
| Rust の試験（触ったクレートと関係するファイル） | `core`（hp1f_coal_gas）、`economy`（met2a2_wet_copper）、`lab`（cuprous 8 件）、`research`（単体と work・adv1f4_cuprous）、`godot` の単体 194 件、`planet`（時間を測る 9 ファイルと elec2d_works・elec4c_site・adv1e_site、57 件）。失敗なし |
| clippy（`-D warnings`、ワークスペース全体）・`cargo fmt --check`・`python3 tools/check-ui-text.py` | 通過 |
| Godot | `adv1s` 959 件（画面ありで 974 件）、`w3` 647 件、`elec2d` 266 件、`nuc1s` 482 件。すべて通過 |
| 古いセーブ | 基準 014967b で作った惑星のセーブ（食塩電解と動力所の運転中。読み込んで 30 日）と、実験の記録 3 つ（ニッケル・写真・乾板）が、今の版でバイト一致。一時の作業ツリーは削除した |

亜酸化銅の液の操作の記録は、読みの時刻を直したので基準の版と時刻が変わる（画面がなかったので、利用者のセーブにはない）。
