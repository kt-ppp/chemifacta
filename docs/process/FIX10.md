# FIX10 全体の確認で落ちた試験（RES3b の硬水・水の分析台）

基準は main の `610899ef`（RES3b の結果）。全体の確認で落ちた Rust 4 組と Godot 1 件を、原因ごとに「試験が古い」か「実装の誤り」かを見分けた。

## 1. 結論

| 落ちた試験 | 原因 | 判定 | 直した所 |
|---|---|---|---|
| `world::region_content_does_not_depend_on_establishment_order` | 試験の最後の比べ（単独で生成した地域の運転）が、硬水なしの `RegionalIndustry::new` で作っていた。新しいゲームは `hard_water` ありで作る。 | **試験が古い**。決定論の問題ではない | 試験 |
| `migration::a_new_planet_matches_the_legacy_single_region_start` | 同じ理由（比べる側が硬水なし）。runtime が 712602 対 597924 バイトで違ったのは、環境に炭酸水素塩の化学種・在庫が入った分。 | **試験が古い** | 試験 |
| `cer1d_glassworks::a_kilns_so2_in_a_soda_factorys_water_returns_upstream`・`a_soda_factory_is_built_where_a_kilns_so2_is_already_in_the_water` | ソーダ工場の取水は、工程にデータの無い化学種を上流へ返す（`bypassed`）。新しいゲームの川には Ca(HCO₃)₂（Hill 式 `C2H2CaO6`）・Mg(HCO₃)₂（`C2H2MgO6`）が入るので、これも返る。 | **試験が古い**（新しい挙動は正しい） | 試験 |
| `w4::six_regions_preserve_determinism_and_match_proc5_archive_parts` | 新しい惑星の設定に `[hard_water]` が入り、各地域の環境が変わった。 | **基準が古い** | 基準 `proc5/w4-6-regions.json` |
| Godot sandbox UI4「献立が 16 画面」 | RES3a で水の分析台が実験の画面の献立に入った（`lab_bench.gd` の `EXPERIMENT_SCREENS`、肥料の次）。 | **試験が古い** | 試験 |

### 1.1 決定論（最優先で確かめたこと）
`region_content_does_not_depend_on_establishment_order` の本体（拠点を `[2,3]` の順と `[3,2]` の順に作り、各地域の world と runtime をバイトで比べる）は**落ちていない**。落ちたのは、その後ろの「単独生成と同じか」の比べ（`world.rs` 434 行）だけで、比べる側が硬水を入れていなかった。実装側は、硬水を入れる時点が `RegionalIndustry::new_with`（地域の設立時、乱数を使わず、地域の地質と設定だけから決める）で、拠点を作る順に依存しない。実装の変更は要らない。

## 2. 試験の直し方（意味を保つ）

- **SO2 の試験**：「窯から戻るのは SO2 だけ」という主張は保ち、川の硬水の分（`C2H2CaO6`・`C2H2MgO6`）は**別に勘定**して、それ以外の化学種が戻ったら落ちるようにした。コークス炉の試験も、SO2 の量だけを数えるようにした（さもないと炭酸水素塩が戻っただけで通る）。
- **世界の順番・移行の試験**：比べる側を `RegionalIndustry::new_with(&mut region, config.hard_water.as_ref())` にした。「新しいゲームの地域＝同じ設定で単独に作った地域」という意味は同じ。
- **UI4**：期待する献立に `water_panel.title`（肥料の次）を足した。17 画面。

## 3. 基準（`proc5/w4-6-regions.json`）の作り直し

`PROC5_W4_SNAPSHOT` で書き出した。変わった部品は 85（親を含む）：

- 設定：新しい部品 `planet.config.hard_water`（`base_mg_per_liter`・`carbonate_mg_per_liter`・`magnesium_per_mille`）。
- 地域 1〜6 の runtime の環境：`chemicals`（化学種の表に Ca(HCO₃)₂・Mg(HCO₃)₂ が増える）、`stocks`・`nodes`・`land`・`last_plumes`・`ledger`・`initial`（川・湖・陸の在庫に炭酸水素塩が入る）、`initial_mass`、`internal_water`。

**変わっていないもの**：経済（命令・状態・スロット表）、各地域の world（地形・鉱床・都市・調査）、工場。変更は RES3b の新しいゲームの川の化学種だけで、ほかには波及していない。古い基準との差は上の部品に限ることを、新旧の基準を部品ごとに突き合わせて確かめた。

## 4. 実装の直し（1 か所）

`World::migrate_single_region_json`（Godot の古いセーブの移行が使う）：引数の設定は今の同梱の設定で、`[hard_water]` を持つ。RES3b の約束は「古いセーブは後から設立した地域にも炭酸水素塩を入れない」なので、移行した設定の `hard_water` を `None` にした。試験 `a_migrated_pre_w1_archive_keeps_rivers_without_bicarbonates` を足した。地域 1 の保存・毎日の動きは変わらない（`perf1` の 1 工場・10 工場の移行比べは通る）。

## 5. 確かめたこと

- `cargo test -p chemifacta-planet --lib --test all`：全体の実行で 237 通過・失敗 2（SO2 の 2 本。化学式の綴りの違いで、直して単独で通過）。
- `cargo clippy -p chemifacta-planet --all-targets -- -D warnings`、`cargo fmt --all -- --check`：通過。
- `python3 tools/check-ui-text.py`：通過。
- Godot：`tools/test-godot.sh --only sandbox`：「6. 結果」。

## 6. 結果

- `cargo test -p chemifacta-planet --lib --test all`：最初の全体の実行は 237 通過・2 失敗（SO2 の 2 本、化学式の綴り `Ca(HCO3)2` と Hill 式 `C2H2CaO6` の違い）。直した後、`cer1d_glassworks::` 9 本・`migration::` 5 本（新しい 1 本を含む）は通過。world・w4 は最初の全体の実行で通過（直した後の版）。移行の 1 行を足した後は触った `migration::` のみ流し直した。
- Godot：`tools/test-godot.sh --only sandbox-3`（UI4 を含む）**PASS／1014 checks**、`--only res3s` **PASS／82 checks**。（`--only sandbox` という名前の組は無く、`sandbox-1/2/3` に分かれている。UI4 は sandbox-3。）

## 7. 確かめられなかったこと

- 古いセーブの**一時の作業ツリー（`/dev/shm`）でのバイト比べは、今回は行っていない**。理由：今回の実装の変更は上の移行の 1 行だけで、古い（RES3b より前の）セーブは `hard_water` を持たないので、読み込み・毎日の動きの経路は RES3b から変わらない（RES3b のバイト比較は `RES3.md` 14 章・9 章）。基準の `legacy`（pre-W4）の保存と移行の試験（`w4`・`perf1`）は通っている。
