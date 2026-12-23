# TXT6 無駄な文をなくす（記録）

設計：`docs/design/txt6-cleanup.md`、`docs/design/txt6-edits.tsv`。

## やったこと
- `game/text/ja.csv`：TSV のとおり、`DELETE` の 178 行を消し、166 行を置き換えた（並べ替えなし）。使わなくなった鍵（`lab_bench.render_log.warning_band_text`、`research_notebook.notice_text.text` の 2 つ）も消した。`python3 tools/check-ui-text.py` は通る（使われない鍵なし）。
- 画面の部品：消した文を出していた欄・一覧・見出し・ラベルを、使う側（`game/scripts/*.gd`）から消した。注意の一覧が空になった画面（高圧の 4 つの画面、塩の電解槽、染色、ゴム、樹脂、石油、石けん、窯のガラス、など）は、欄ごと作らない。
  - 作業場の下の注意（`works_panel.gd`）は、残した種類だけを並べる。注意が 1 つもない作業場は注意の欄を作らない。
  - 商人の買い手・在来の品の説明を消した市場（ゴム製品・エボナイト・樹脂・エタノール・酢酸・酵母・レーヨン・セロハン・リサージ・医薬・砂糖）は、見出しと「在来の生産者」の行が残り、見出しだけの欄にはならない。
  - 立地の比較の「注」は、鉛・銅・銀（Rust の `note` の項目を返す側から消した。`crates/chemifacta-planet` の 5 つの比較、`chemifacta-godot` の JSON）、窯業・石けん・鉄・肥料・染料・ゴム・石油の注を消した。肥料は「1 日 %s t の大きさで見積もっています。」だけが残る。
- 実験台の注意：記録の中の注意の種類（セーブの内容）は変えず、消した種類を表示しないだけにした（`lab_bench.gd` の `_notice_text` が空を返す種類は、帯・詳細・件数から外れる。`research_notebook.gd` の `notice_text` も同じ）。実験台の下の帯は、残した種類の注意が 1 つもなければ出さない。出すときは残した種類の文だけを「 ／ 」でつなぐ。「分注の誤差…」のような固定の帯の文は消えた。
- 「計算の前提」のページ（`game/scripts/premises_panel.gd`、`game/text/premises.toml`、鍵 `premises.*`）：タイトルの画面のボタンと、「？」の一覧の一番下のボタンから、重ねて開く。右上に「閉じる」。文は設計の 3 章のとおり（電気の 2 は訂正後の文）。
  - 並びのファイルは、Godot から読めるよう `game/text/premises.toml` に置いた（設計の `data/text/premises.toml` は Godot のプロジェクトの外で読めない）。鍵を文字列で持つので、`tools/ui_text.py` の読む先に `game/text/*.toml` を足した。
- 試験：消した文を確かめていた検査は、新しい文か「出ないこと」の検査に直した。文字そのものを書いてあった検査は新しい文に直し、`docs/text/inline-exceptions.json` の古い例外を消した。

## 変えていないもの
- セーブの内容、Rust の化学・経済の計算、`routes_panel.gd`・`mass_flow.gd`・`tutorial_manager.gd`・`data/tutorial`。
- 「？」の一覧は `tutorial_overlay.gd` に 1 つのボタンを足しただけ。

## 一覧にない文で、基準に当たりそうなもの（消さずに報告）
- `facility.show_balances.text_9`「近似と制限:」（見出し）。
- `formula_lab.build_results.caution`「△ 標準原子量に基づく近似 …」。
- `nitric_panel.note.gauze`「網の温度は熱の収支から決まります。」（計算の方法の断り）。
- `facility.render_metrics.source_note_text`（見本の状態の注意。見本のときだけ出る）。

## 設計との違い
- 順序ファイルは `data/text/premises.toml` ではなく `game/text/premises.toml`。Godot は `data/` を読めないため。`tools/ui_text.py` の参照検査に `game/text/*.toml` を加えた。
- 順序ファイルには `#` のコメント行を書かない（Godot の ConfigFile が読めなくなるため）。

## 検証の結果
- `python3 tools/check-ui-text.py`: PASS（8216 キー、未登録の日本語リテラル 0、非 UI の例外 667）。
- Rust: `cargo check`（planet・godot）、`cargo test -p chemifacta-planet --test all`（elec3d_refinery_site met2a2_copper_site met2b3_smelter_site met3a2_lead met2b31_cinder_flux、22 件）、`cargo clippy -p chemifacta-planet -p chemifacta-godot --all-targets -- -D warnings`、`cargo fmt --all -- --check` はすべて通った。
- Godot（`tools/test-godot.sh --only ...`）で通ったもの: text, lab, challenge, sandbox-1/2/3, hp1d, hp1e2, hp1e3, hp1f1, hp1f2, hp1f21, hp1f22, adv1s, acid2d1, acid2d2, elec2d, econ2b2, mine1b, proc4c, txt2, txt3, txt45, w3, org1f2, pet1b, pet1c2, pet1d, poly1e, poly1c3, poly1c3w, poly1d3w, ferm13w, ferm2s, ferm3s, met2s, met2s2, met3s, met3s2, met4s, met5s, nuc1s, tut1s, name1, ui1, ui2, ch1c2, ch1c2_1, p4a, p4b, t1b, sx1, ops1, r1, r2, ch1c1, facility-view, region, location。
- 新しい試験 `txt6`（`game/tests/txt6_smoke_test.gd`、287 件）: 消す 178 キーに文がないこと、「計算の前提」を題名のボタンと「？」の一覧から開けること、10 節・33 文が順序どおりに出ること、幅 760 px 以下、閉じるボタンが右上にあること、二重に開かないこと、閉じられること。
- 画面の確認（1280×720、私が画像を見て確かめた）: 空の枠・見出しだけのまとまりは見つからなかった。
  - `/home/ktppp/orca/workspaces/chemifacta/ph3h-flow/.private/shots/txt6/txt6/txt6-premises.png`（計算の前提）
  - `/home/ktppp/orca/workspaces/chemifacta/ph3h-flow/.private/shots/txt6/txt6/txt6-advisor.png`（「？」の一覧の最後のボタン）
  - `/home/ktppp/orca/workspaces/chemifacta/ph3h-flow/.private/shots/txt6/elec2d/`（電気・地図の右列・倉庫の市場）
  - `/home/ktppp/orca/workspaces/chemifacta/ph3h-flow/.private/shots/txt6/hp1e2/`（高圧・硝酸、立地の比較）
  - `/home/ktppp/orca/workspaces/chemifacta/ph3h-flow/.private/shots/txt6/pet1d/`（石油、市場、製油所）
  - `/home/ktppp/orca/workspaces/chemifacta/ph3h-flow/.private/shots/txt6/met2s2/`（金属、立地の比較、市場）
- 試験を直した所: 費用の帯が「費用：… あたり」の 1 文になったこと、作る欄の説明が工場名を並べなくなったこと、メモの行の番号が詰まったことに合わせて、txt2・txt3・w3・met2s2・met3s・poly1d3w・ch1c2 などの試験を直した。

## 確かめていないこと
- **古いセーブの読み込みと日を進めたあとのバイト比較は行っていない。** 理由: Rust の変更は、立地比較の結果の構造体（Debug・Clone・PartialEq のみで保存しない）から表示用の `note` を消し、JSON の `"note"` を出さなくしただけで、世界の状態・台帳・実験の記録の保存形式と計算の経路は触っていない。セーブに文のキーを書く所は、確認した範囲では見つからなかった。ただし、これは差分の確認による判断で、実際のバイト比較ではない。
- ドキュメントの「建てる欄」「棚」の画面（ceramics・実験台の専用画面）の画像は、既存の試験の撮影に含まれる範囲しか見ていない。`lab` は撮影を出さない試験だった。
- 見た目の細かい調整（重なり・幅）は、方針どおり最後のデザイン調整にまわした。苛性ソーダの市場の説明（`regional_inventory.caustic_market.note_price`）が石油の地図の右列にも出る場面があるが、一覧にない既存の文のため変えていない。
