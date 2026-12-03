# TXT3 — 小さな表示の直し（3 件）

2026-12-03。設計：[txt2-small-fixes.md](../design/txt2-small-fixes.md) 末尾「TXT3」。文言は設計のとおり（新しい文は 1 つ：下の 1）。`main` を取り込んだうえで実装した。

## やったこと

### 1. 採掘場の「火薬がない日」の行
- 火薬を選んでいるが、その日に火薬がなく火薬なしで掘った日は、行を「1 人 1 日に掘る量 %s t（火薬を使えば %s 倍）」にした（`mine.explosive.efficiency_missing`、[ja.csv](../../game/text/ja.csv)）。火薬を使った日は従来の「（火薬なしの %s 倍）」のまま。
- 切り替えは [mine_panel.gd](../../game/scripts/mine_panel.gd)。表示する量は実際に掘った量に合わせた：その日の採掘は火薬なしの率（`settings.t_per_person_day`）で掘る（`mine.rs` の `grams_cap`）ので、[mines.rs](../../crates/chemifacta-godot/src/economy_session/mines.rs) の `t_per_person_day` を、`missing_explosive` の日は火薬なしの率にした。倍率 `explosive_multiplier` は選んだ火薬の値のまま（「使えば何倍か」）。表示用の数だけの変更で、シミュレーションと保存の内容は変えていない。

### 2. 事故の記録の「再発を防ぐ工夫」
- 記録の助言は、事故の日に決めて保存してある（`IncidentRecord.advice`。**保存の内容は変えない**）。表示のときに、その施設の今の状態と照らして、まだ付けていない工夫だけを出す：[explosives.rs](../../crates/chemifacta-economy/src/regional/works/explosives.rs) の `RegionalIndustry::outstanding_advice`、呼び出しは [economy_session/explosives.rs](../../crates/chemifacta-godot/src/economy_session/explosives.rs) の `incidents_view`。
  - 火薬庫：避雷針・土堤・種類ごとの保管・石造は、今付いていなければ出す。
  - 製油所：防油堤・避雷針は、今付いていなければ出す。
  - 「在庫を減らす」は設備ではないので、今の在庫が事故の日と同じ基準（火薬庫は小の容量、製油所は基準在庫）をまだ超えているときだけ出す。
  - 施設がもうない記録は、出さない。全部付いていれば（空になれば）画面は従来どおり「—」。

### 3. 立地の比較の「？ 銀/t」を製法の単位に
- 見積もれない地点の「？」の合計が、染料でも「？ 銀/t」になっていた。`iron_stage` が見積もれない地点にも `unit_kg` を付け、合計の文は新しい `selected_total_key(unit_kg)` で選ぶ（染料は「？ 銀/kg」、ほかは「？ 銀/t」。[location_study.gd](../../game/scripts/location_study.gd)）。見積もれる地点の合計も同じ関数を通す。
- 単位が kg なのは染料（アリザリン 1 kg あたり）だけで、ほかの全製法は t。

## 試験
- Rust：`cargo test -p chemifacta-economy --test all acid2e_explosives::`（3 件通過。`outstanding_advice` の追加の確認を足した：何も付けていないときは 4 つとも、避雷針と土堤を付けた後はその 2 つが消え、保管と石造は残り、記録そのものは変わらない）／`cargo test -p chemifacta-godot --lib mine`／`cargo clippy -p chemifacta-economy -p chemifacta-godot --all-targets -- -D warnings`／`cargo fmt --all -- --check`、すべて通過。
- Godot（`tools/test-godot.sh --only ...`）：
  - `acid2e` 通過（144 件）：火薬を使う日は「火薬なしの」、火薬がない日は「火薬を使えば」の行（量は火薬なしの率）、避雷針と土堤を付けた後の事故の記録は保管の助言だけ。
  - `txt3`（新）通過（73 件）：全 22 の製法で、帯の単位（1 kg／1 t）と「？」の合計の単位が合う（kg は染料だけ）。ゴム製品は「？ 銀/t」、染料は「？ 銀/kg」を画面で確認。
  - `txt2` 通過（227 件）、`location` 通過（805 件）、`check-ui-text` 通過（4,536 キー、未登録の日本語リテラル 0）。
- `tools/test-godot.sh` の一覧に `txt3` を足した（`.private/orca/verify.sh` はこの一覧を使う）。

## 撮影（`docs/godot/`）
- `txt3-mine-no-powder.png`：火薬がない日の採掘場（「（火薬を使えば 1.60 倍）」）。
- `txt3-incidents-advice.png`：避雷針と土堤を付けた後の事故の記録（助言は保管の 1 行）。
- `txt3-dye-no-tar.png`：コークス炉がないときの染料の立地の比較（「？ 銀/kg」）。
- `acid2e-mine.png`・`txt2-dye-no-tar.png` も撮り直した。撮影は `tools/capture-acid2e.sh`（前 2 枚）と `tools/capture-txt3.sh`（後 1 枚）。

## 古いセーブ
- 保存の構造・シミュレーションの経路は変えていない（変更は表示用の関数と画面の文だけ。`IncidentRecord` と採掘場の保存の内容は同じ）ので、基準コミットとのバイト列の比較は**行っていない**（`/dev/shm` の一時の作業ツリーも作っていない）。
