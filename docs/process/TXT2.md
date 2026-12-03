# TXT2・TEST1 — 地図記号・字体・比較の帯・sandbox スイートの分割

2026-12-03。設計：[txt2-small-fixes.md](../design/txt2-small-fixes.md)（TXT2 と TEST1。同文書の BUG2 は別担当のため未変更）。

引き継ぎメモ：前任作業の途中コミット（`24cf5b9`）を引き継ぎ、`main`（`bc4610c`）を取り込んだうえで、残っていた `tools/check-ui-text.py`・`tools/check-ledger.py`・`chemifacta-core` `ledger` 試験との整合、TEST1 の `sandbox` 3 分割、`tools/test-godot.sh` 一覧更新、`chlor_alkali_works`（`❖`）の地図描画調整、再撮影・全関連スイートの実行を完了した。

---

## 1. TXT2：同梱の字体にない記号の洗い出しと置き換え

### 1.1 字体の設定（`game/themes/instrument.tres`）

同梱の字体は `game/assets/fonts/NotoSansJP.ttf` と `game/assets/fonts/JetBrainsMono.ttf` の 2 つ。従来は `Mono`（`FormulaLabel` / `NumberLabel` / `MonoLabel`）のみが `Body` をフォールバックに持ち、本文 `Body`（`NotoSansJP.ttf`）に `JetBrainsMono.ttf` のフォールバックがなかったため、上付き・下付き数字（`⁰ ⁵⁻⁹ ₀₋₉`）、`⁺`、`▸`、`▾`、`◩`、`ć`、`č` などの文字が本文フォント単体では欠落していた。

- [instrument.tres](../../game/themes/instrument.tres) の `Body` に `fallbacks = Array[Font]([ExtResource("2")])`（`JetBrainsMono.ttf`）を追加し、本文・数式双方で両方の同梱字体を補い合うようにした。

### 1.2 置き換えた記号の対応表

両フォントの `cmap` と Godot `Font.has_char()` を照合し、どちらにも含まれない表示用文字を重なりのない同梱字体の記号へ置き換えた。

| 変更前（Unicode） | 変更後（Unicode） | 用途・意味 | 変更箇所 |
|---|---|---|---|
| `◈`（U+25C8） | `❖`（U+2756） | 食塩電解工場（`chlor_alkali_works`）の凡例・地図記号 | [ja.csv](../../game/text/ja.csv)（`works.legend`）、[region_map.gd](../../game/scripts/region_map.gd)（4 つの小菱形を分離して描画）、関連スモーク試験 |
| `⬡`（U+2B21） | `◩`（U+25E9） | アンモニア合成工場（`ammonia_works`）の凡例・地図記号 | [ja.csv](../../game/text/ja.csv)（`works.legend`）、[region_map.gd](../../game/scripts/region_map.gd)（左上半分塗りの正方形）、関連スモーク試験 |
| `⬢`（U+2B22） | `■`（U+25A0） | 硝酸工場（`nitric_works`）の凡例・地図記号（`◩` を全面塗りにした対） | [ja.csv](../../game/text/ja.csv)（`works.legend`）、[region_map.gd](../../game/scripts/region_map.gd)（塗りつぶし正方形）、関連スモーク試験 |
| `⏸`（U+23F8） | `‖`（U+2016） | 共通ステータスバーの一時停止ボタン | [sandbox_bar.gd](../../game/scripts/sandbox_bar.gd)（`SPEED_LABELS`） |
| `⁻`（U+207B） | `−`（U+2212） | 負イオンの電荷表記（`Cl−`・`SO₄²−` 等） | [formula_display.gd](../../game/scripts/formula_display.gd)、[ja.csv](../../game/text/ja.csv)（`regional_inventory.species.*` 6 件）、[smoke_test.gd](../../game/tests/smoke_test.gd)、[ui2_smoke_test.gd](../../game/tests/ui2_smoke_test.gd) |
| `ᵣ`（U+1D63） | `_r` | 標準原子量記号（`Aᵣ` → `A_r`） | [ja.csv](../../game/text/ja.csv)（`formula_lab.build_elements.legend`） |

#### 判断：`data/ledger/names-c39.toml` の扱い

途中コミット `24cf5b9` は `data/ledger/names-c39.toml` の `candidate.c39_043`（「`MXene（Ti₃C₂Tₓなど）`」の `ₓ` U+2093）も `Tx` へ変更していたが、`docs/core/LEDGER1a-classes.md`（[sources.toml](../../data/ledger/sources.toml) で SHA-256 を固定）と一致しなくなり、[check-ledger.py](../../tools/check-ledger.py) および `chemifacta-core` の `ledger::candidates_match_the_reviewed_table_and_alias_cycles_fail` が失敗する。候補台帳の名前は画面に直接表示せず保存ハッシュにも関わるため、`names-c39.toml` は元の表記へ戻し、[txt2_smoke_test.gd](../../game/tests/txt2_smoke_test.gd) のフォント走査対象から `data/ledger/` を除外した。

#### 既存の地図記号・凡例との重複確認

- `works.legend`（18 種）と `pet.map.legend`（5 種）を合わせて 23 種がすべて互いに異なる 1 文字であることを [txt2_smoke_test.gd](../../game/tests/txt2_smoke_test.gd)（`legend_flow`）で確認している。
- 都市・調査モードの凡例（`region_map.legend_text.text_4`・`text_5`：灰 / `●` / `◇` / `○` / `□`）、惑星画面の凡例（`planet.legend.*`）、速度ボタン（`SPEED_LABELS`）の文字もすべて同梱字体に含まれることを同試験で確認している。
- [region_map.gd](../../game/scripts/region_map.gd) の `chlor_alkali_works` 描画は、小菱形 4 個が中心付近で潰れないよう中心からの距離 `4.5 px`・内側半径 `3.0 px`・外枠 `4.5 px` に整えた。

---

## 2. TXT2：立地の比較の上の帯

[location_study.gd](../../game/scripts/location_study.gd) に登録される全 22 製法について `_sync_route()` を点検し、帯（`「△ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ <単位>」`）が抜けていた製法へ設計どおりの文言を追加した。

### 帯を追加した製法の一覧

| 製法コード | 画面の製法名 | カタログキー | 追加した帯の文言 |
|---|---|---|---|
| `nitric_retort` | 硝酸（硝石のレトルト） | `location_study.build_ui.notice_nitric` | `△ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ 硝酸 1 t あたり（純分）` |
| `nitric_oxidation` | 硝酸（アンモニアの酸化） | `location_study.build_ui.notice_nitric` | 同上 |
| `dyestuff` | 染料（合成アリザリン） | `location_study.build_ui.notice_dyestuff` | `△ 価格と費用は、19 世紀の史料から換算した推定です ／ 比較のための計算で、地域の状態は変えません ／ アリザリン 1 kg あたり（色素）` |

その他の 19 製法（`both`・`leblanc`・`solvay`・`lead_chamber`・`saltworks`・`iron_charcoal`・`iron_coke`・`glass`・`lime`・`soap`・`caustic_soda`・`superphosphate`・`ammonium_sulfate`・`ammonia_synthesis`・`ammonia_coal`・`petroleum_lamp_oil`・`petroleum_lamp_oil_cracking`・`petroleum_shale_oil`・`rubber_goods`）は既に帯を持っていた。[txt2_smoke_test.gd](../../game/tests/txt2_smoke_test.gd)（`band_flow`）で全 22 製法を順に選択し、先頭 2 区分と単位の注記（「`あたり`」を含み内部コード・`TODO` が混ざらないこと）を毎回検査する。

### 画面の確認と撮影（`docs/godot/txt2-*.png`）

[tools/capture-txt2.sh](../../tools/capture-txt2.sh) で 1280×720 描画実行し、以下 2 枚を取得・目視確認した。

- [txt2-rubber-no-coal.png](../godot/txt2-rubber-no-coal.png)：石炭を調べていない状態での「ゴム製品（ゴム工場）」立地比較。上の帯（`… ／ ゴム製品 1 t あたり`）と理由文（`ゴム製品の費用は、燃料の石炭を調べるまで見積もれません。`）が表示されている。
- [txt2-dye-no-tar.png](../godot/txt2-dye-no-tar.png)：コークス炉がない状態での「染料（合成アリザリン）」立地比較。上の帯（`… ／ アリザリン 1 kg あたり（色素）`）と理由文（`アリザリンの費用は、タールの出どころ（コークス炉）がないため見積もれません。`）が表示されている。

---

## 3. TEST1：`sandbox` スイートの分割

分割前の `sandbox` スイート（[sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd)）を単独実行したところ、**774.39 秒 / 2,674 checks**（共通開始 `249 checks / 85.7 s` ＋ 後続 14 パート `2,425 checks / 683.7 s`）を要した。

確かめる中身を一切減らさず各スイート単独で 600 秒以内に収めるため、基底の `sandbox_smoke_test.gd` に `PART_ORDER`・`suite_parts()`・`counts_common_start()`・`pass_marker()` を持たせ、3 本の派生スイートへ分割した。各スイートは共通開始を実行して前提状態を作ったうえで担当パートだけを実行し、共通開始の `checks` は `sandbox-1` のみで数える（共通開始の失敗は 3 本すべてで失敗にする）。

| スイート | スクリプト | 担当パート | 実行時間 | 確認数 | マーカー |
|---|---|---|---|---|---|
| 分割前 `sandbox` | [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd) | 共通開始 ＋ 全 14 パート | 774.39 s | 2,674 | `S SANDBOX PASS` |
| `sandbox-1` | [sandbox_1_smoke_test.gd](../../game/tests/sandbox_1_smoke_test.gd) | 共通開始 ＋ `research_work`, `metallurgy`, `ceramics`, `fertilizer`, `fat1c` | **275.33 s** | **1,029** | `S SANDBOX 1 PASS` |
| `sandbox-2` | [sandbox_2_smoke_test.gd](../../game/tests/sandbox_2_smoke_test.gd) | （共通開始）＋ `elec`, `salt`, `organic`, `note2` | **267.90 s** | **648** | `S SANDBOX 2 PASS` |
| `sandbox-3` | [sandbox_3_smoke_test.gd](../../game/tests/sandbox_3_smoke_test.gd) | （共通開始）＋ `dyeing`, `hp`, `rubber`, `ui4`, `ui3` | **356.66 s** | **997** | `S SANDBOX 3 PASS` |
| 分割後の合計 | — | 全 14 パートを重複・漏れなく網羅 | 最長 **356.66 s**（≤ 600 s） | **2,674** | — |

- [tools/test-godot.sh](../../tools/test-godot.sh) の `VALID_SUITES` と実行定義から旧 `sandbox` を `sandbox-1`・`sandbox-2`・`sandbox-3`（各タイムアウト `600` 秒）へ差し替え、末尾に `txt2`（`600` 秒）を追加した。
- [txt2_smoke_test.gd](../../game/tests/txt2_smoke_test.gd) の `split_flow()` で、`sandbox_1`・`sandbox_2`・`sandbox_3` が `PART_ORDER` の全 14 パートを重複なく漏れなく覆うことと、`COUNTS_COMMON_START == true` が 1 本だけであることを自動検証する。
- `sandbox_smoke_test.gd` を継承する既存スイート（`n2d`・`hp1e3`・`hp1f2`・`pet1c2`）は `part()` または `run()` を上書きしているため、分割の影響を受けない。

---

## 4. 検証結果

作業用の一時領域 `/dev/shm/txt2` は確認後に削除した。すべてのコード・テキスト編集後に実行した結果は以下のとおり。

| 確認コマンド | 結果 | 所要時間 / 内訳 |
|---|---|---|
| `python3 -B tools/check-ledger.py` | 通過 | `LEDGER PASS: 1778 names, 2305 records, 285 bindings, 957 properties, 81 sources` |
| `cargo test -p chemifacta-core --test all ledger` | 通過 | 13 passed, 0 failed（396 filtered out） |
| `tools/test-godot.sh --only check-ui-text,txt2` | 通過 | `check-ui-text`: 4,447 keys（1.06 s）、`txt2`: `TXT2 PASS / 222 checks`（32.78 s、246 ファイル・5,943 文字・欠落 0、22 製法、分割完全性） |
| `tools/capture-txt2.sh --skip-build` | 通過 | `TXT2 PASS / 225 checks`、`txt2-rubber-no-coal.png`・`txt2-dye-no-tar.png` を保存・目視確認 |
| `tools/test-godot.sh --only sandbox-1,sandbox-2,sandbox-3` | 通過 | `sandbox-1`: 1,029 checks（275.33 s）、`sandbox-2`: 648 checks（267.90 s）、`sandbox-3`: 997 checks（356.66 s）、合計 2,674 checks |
| `tools/test-godot.sh --only text,test,ui2,acid2d1,acid2d2,elec2d,hp1d,hp1e2,w3` | 通過 | `text`（0.68 s）、`test`（0.75 s）、`ui2`（1,609 checks / 26.27 s）、`acid2d1`（212 checks / 98.18 s）、`acid2d2`（121.92 s）、`elec2d`（172.89 s）、`hp1d`（153.06 s）、`hp1e2`（110.09 s）、`w3`（629 checks / 319.03 s） |
| `tools/test-godot.sh --only region,location,org1f2,poly1e` | 通過 | `region`（92 checks / 3.52 s）、`location`（805 checks / 12.02 s）、`org1f2`（411 checks / 117.22 s）、`poly1e`（310 checks / 99.53 s） |
