# TEST1a — Godot 試験の計測と画面別整理案

- 対象コミット: `e962a55`（計測用に [tools/test-godot.sh](../../tools/test-godot.sh) へ `TIME` 計測とサマリ出力のみ追加）
- 測定環境: 本リポジトリの Linux ワークスペースにて `bash tools/test-godot.sh` を **1 回のみ実行**（Rust `dev` ビルド・`opt-level` 変更なし・並列化なし・撮影引数なしの通常 CI 経路）
- 対象規模: 実行試験 **36 ファイル・9,974 行**（`game/tests/*_test.gd` 29 本・9,031 行 ＋ `game/scripts/*_test.gd` 7 本・943 行）を **Godot 40 回起動**（`process_shutdown_test.gd` 5 回含む、`import` 含め 41 起動）で実行し、確認項目は計 **12,849 件＋カタログ/基本検査**。このほか試験補助（`*_fixture.gd` / `text_check.gd`）6 本・526 行、撮影専用スクリプト（`capture*.gd`）14 本・1,650 行が存在する（`game/tests/`＋対象 `game/scripts/*_test.gd`/`*capture*.gd` 合計 56 本・12,150 行）。
- 結果概要: 前処理込み合計 **3242.08 秒（54.03 分）**、試験本体合計 **3214.70 秒（53.58 分）**。本案の実施により **約 11.2〜14.5 分（前処理込みでも目標 15 分＝900 秒以内）** への短縮を見込む。

---

## 1. 現状の計測表

### 1.1 前処理・静的検査

| ステップ | 実行コマンド | Real(s) | User(s) | Sys(s) | RSS(MB) | 内容 |
|---|---|---:|---:|---:|---:|---|
| `check-ui-text` | [check-ui-text.py](../../tools/check-ui-text.py) | 3.34 | 3.68 | 0.01 | 17.1 | UI 文言 2,085 キー・日本語リテラル未登録 0 件・例外 197 件確認 |
| `build-godot` | [build-godot.sh](../../tools/build-godot.sh) | 21.20 | 116.43 | 12.66 | 886.3 | 初回 gdext dev ビルド（増分時は数秒） |
| `import` | [import-godot.sh](../../tools/import-godot.sh) | 2.34 | 2.09 | 0.47 | 700.0 | Godot インポート・翻訳リソース確認 |

### 1.2 Godot 試験一覧（実行順）

> チェック欄は各スイートの `PASS` 出力文字列に基づく数値（`text` と `test` は数値サマリ未出力のため内容を注記）。

| # | スイート | スクリプト (行数) | Real(s) | User(s) | Sys(s) | RSS(MB) | 割合 | 項目数 | 主な対象画面・機能 |
|---|---|---|---:|---:|---:|---:|---:|---:|---|
| 1 | `text` | [text_catalog_test.gd](../../game/tests/text_catalog_test.gd) (152) | 0.24 | 0.17 | 0.04 | 128.7 | 0.0% | 2,085文言 | 翻訳CSV取込・フォールバック・ロケール切替・`saved_text` |
| 2 | `test` | [smoke_test.gd](../../game/tests/smoke_test.gd) (106) | 0.53 | 0.49 | 0.05 | 170.7 | 0.0% | 数値なし | `formula_lab`（ChemCore・118元素・文字位置・フォント） |
| 3 | `lab` | [lab_smoke_test.gd](../../game/tests/lab_smoke_test.gd) (263) | 6.53 | 2.98 | 0.04 | 185.8 | 0.2% | 746 | `lab_bench`（基礎実験操作・公開キー・レイアウト） |
| 4 | `notebook` | [notebook_smoke_test.gd](../../game/tests/notebook_smoke_test.gd) (711) | 6.85 | 7.17 | 0.04 | 172.2 | 0.2% | 537 | `research_notebook`・`lab_bench`（記録・仮説・テンプレート・保存） |
| 5 | `challenge` | [challenge_smoke_test.gd](../../game/tests/challenge_smoke_test.gd) (338) | 9.18 | 9.57 | 0.06 | 192.1 | 0.3% | 738 | `challenge`・`lab_bench`・`research_notebook`・`title`・`region` |
| 6 | `facility-data` | [facility_test.gd](../../game/scripts/facility_test.gd) (274) | 0.25 | 0.21 | 0.01 | 115.7 | 0.0% | 263 | `facility_data` 単体（区画・接続・モック・JSON 保存） |
| 7 | `facility-view` | [facility_view_test.gd](../../game/scripts/facility_view_test.gd) (124) | 1.26 | 2.79 | 0.11 | 244.4 | 0.0% | 76 | `facility`（3D 表示・配置・保存復元） |
| 8 | `process` | [process_test.gd](../../game/scripts/process_test.gd) (124) | 18.89 | 16.90 | 0.04 | 213.6 | 0.6% | 53 | 工程計算決定性・ノート連動・保存互換（旧形式含む） |
| 9 | `process-view` | [process_view_test.gd](../../game/scripts/process_view_test.gd) (76) | 8.52 | 10.00 | 0.16 | 226.7 | 0.3% | 23 | `facility`（非同期工程計算 UI） |
| 10 | `process-shutdown-ref-release` | [process_shutdown_test.gd](../../game/scripts/process_shutdown_test.gd) (70) | 3.22 | 3.47 | 0.03 | 124.3 | 0.1% | 3 | M9.1 安全終了（別プロセス `ref-release`） |
| 11 | `process-shutdown-runner-close` | 同上 (`--case=runner-close`) | 3.41 | 3.66 | 0.03 | 124.7 | 0.1% | 3 | M9.1 安全終了（別プロセス `runner-close`） |
| 12 | `process-shutdown-node-free` | 同上 (`--case=node-free`) | 3.68 | 4.86 | 0.18 | 227.0 | 0.1% | 4 | M9.1 安全終了（別プロセス `node-free`） |
| 13 | `process-shutdown-scene-switch` | 同上 (`--case=scene-switch`) | 3.78 | 4.93 | 0.09 | 227.4 | 0.1% | 5 | M9.1 安全終了（`facility`→`title` 切替中終了） |
| 14 | `process-shutdown-app-quit` | 同上 (`--case=app-quit`) | 3.69 | 4.87 | 0.11 | 226.8 | 0.1% | 3 | M9.1 安全終了（実行中そのまま終了） |
| 15 | `region` | [region_test.gd](../../game/scripts/region_test.gd) (119) | 6.99 | 4.45 | 0.13 | 269.8 | 0.2% | 92 | `region`・`region_map`（3D/地図・負日数拒否） |
| 16 | `location` | [location_test.gd](../../game/scripts/location_test.gd) (156) | 9.47 | 10.08 | 0.29 | 655.6 | 0.3% | 793 | `location_study`（立地比較 UI・地図・候補） |
| 17 | `sandbox` | [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd) (284) | 349.24 | 345.94 | 2.12 | 1331.6 | 10.9% | 243 | `title`・`orders`・`ledger`・`sandbox_bar`・`region`（60日帳簿・保存/破損/移行） |
| 18 | `m14` | [m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd) (266) | 185.20 | 184.37 | 1.25 | 1083.1 | 5.8% | 125 | `region`・`region_map`・`location_study`・`orders`・`ledger`（対照比較・延滞・再現） |
| 19 | `sx1` | [sx1_smoke_test.gd](../../game/tests/sx1_smoke_test.gd) (163) | 118.54 | 118.75 | 0.13 | 384.6 | 3.7% | 74 | `region_map`・`region`（環境調査2日公開・秘密値非露出・1000kg・R1輸出拒否） |
| 20 | `ops1` | [ops1_smoke_test.gd](../../game/tests/ops1_smoke_test.gd) (296) | 112.31 | 111.53 | 0.31 | 781.3 | 3.5% | 95 | `location_study`・`region`・`ledger`（取水選択・休止/再開・資金枯渇停止） |
| 21 | `t1b` | [t1b_smoke_test.gd](../../game/tests/t1b_smoke_test.gd) (432) | 89.92 | 85.96 | 0.34 | 710.1 | 2.8% | 101 | `region_map`・`location_study`・`ledger`（交通モード・パイプライン・撤去拒否） |
| 22 | `r1` | [r1_smoke_test.gd](../../game/tests/r1_smoke_test.gd) (179) | 50.31 | 51.07 | 0.39 | 792.4 | 1.6% | 259 | `lab_bench`（回収パネル）・`research_notebook`・`location_study`・`region` |
| 23 | `r2` | [r2_smoke_test.gd](../../game/tests/r2_smoke_test.gd) (186) | 69.33 | 68.47 | 0.30 | 715.6 | 2.2% | 70 | `facility`（回収パネル）・`location_study`・`region`・`research_notebook` |
| 24 | `ch1c1` | [ch1c1_smoke_test.gd](../../game/tests/ch1c1_smoke_test.gd) (227) | 48.63 | 49.42 | 0.28 | 554.0 | 1.5% | 339 | `lab_bench`・`facility`（硫酸パネル）・`research_notebook` |
| 25 | `ch1c2` | [ch1c2_smoke_test.gd](../../game/tests/ch1c2_smoke_test.gd) (440) | 92.70 | 89.95 | 0.17 | 491.8 | 2.9% | 2,002 | `location_study`・`region_map`・`region`・`research_notebook`・`facility`（鉛室・SO2/NO2） |
| 26 | `ch1c2_1` | [ch1c2_1_smoke_test.gd](../../game/tests/ch1c2_1_smoke_test.gd) (159) | 27.45 | 26.02 | 0.14 | 439.4 | 0.9% | 46 | `location_study`（ソーダ灰比較への輸送網反映・価格2注記・鉛室限界注記） |
| 27 | `r3b` | [r3b_smoke_test.gd](../../game/tests/r3b_smoke_test.gd) (451) | 85.96 | 86.71 | 0.31 | 723.9 | 2.7% | 418 | `lab_bench`・`facility`（回収パネル）・`research_notebook`・`location_study`・`region` |
| 28 | `r3c` | [r3c_smoke_test.gd](../../game/tests/r3c_smoke_test.gd) (262) | 70.91 | 70.07 | 0.23 | 512.2 | 2.2% | 149 | `facility`（回収パネル）・`location_study`・`research_notebook`・`region`（予熱部比較） |
| 29 | `p4a` | [p4a_smoke_test.gd](../../game/tests/p4a_smoke_test.gd) (316) | 270.67 | 268.65 | 0.27 | 462.8 | 8.4% | 204 | `facility`・`location_study`・`lab_bench`・`research_notebook`・`region`・`orders`・`planet` |
| 30 | `p4b` | [p4b_smoke_test.gd](../../game/tests/p4b_smoke_test.gd) (370) | 57.75 | 58.98 | 0.21 | 495.2 | 1.8% | 257 | `lab_bench`・`facility`・`location_study`・`region`（パネル中見出し無効・未測定コスト） |
| 31 | `p4c` | [p4c_smoke_test.gd](../../game/tests/p4c_smoke_test.gd) (198) | 32.56 | 31.61 | 0.12 | 452.3 | 1.0% | 59 | `location_study`・`region`（比較注記簡潔化・鉛室路線・鉛室詳細） |
| 32 | `mine1b` | [mine1b_smoke_test.gd](../../game/tests/mine1b_smoke_test.gd) (304) | 87.40 | 83.84 | 0.11 | 396.2 | 2.7% | 153 | `region_map`・`region`（採掘所建設・増産・休止/再開・資金切れ停止・撤去） |
| 33 | `w2` | [w2_smoke_test.gd](../../game/tests/w2_smoke_test.gd) (229) | 242.31 | 244.61 | 0.67 | 844.6 | 7.5% | 88 | `planet`・`region`・`ledger`（調査隊・第2拠点・街道輸送・単一地域移行・惑星保存） |
| 34 | `w3` | [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) (643) | 717.03 | 715.74 | 0.83 | 826.3 | 22.3% | 201 | `planet`・`research_notebook`・`sandbox_bar`・`region_map`・`location_study`・`region`・`orders`・`ledger` |
| 35 | `name1` | [name1_smoke_test.gd](../../game/tests/name1_smoke_test.gd) (149) | 42.22 | 41.60 | 0.48 | 702.8 | 1.3% | 1,389 | `title`・`ledger`（機関名/研究者名変更・保存後維持・1600×900枠確認） |
| 36 | `ui1` | [ui1_smoke_test.gd](../../game/tests/ui1_smoke_test.gd) (398) | 73.69 | 73.09 | 0.39 | 532.6 | 2.3% | 420 | `lab_bench`・`facility`・`research_notebook`・`location_study`・`region`（小修正7点） |
| 37 | `proc4c` | [proc4c_smoke_test.gd](../../game/tests/proc4c_smoke_test.gd) (266) | 63.28 | 61.97 | 0.27 | 547.7 | 2.0% | 540 | `lab_bench`・`facility`（回収パネル）・`research_notebook`（石灰乳3条件・適用範囲） |
| 38 | `proc5c` | [proc5c_smoke_test.gd](../../game/tests/proc5c_smoke_test.gd) (423) | 142.56 | 141.58 | 0.45 | 723.8 | 4.4% | 226 | `location_study`・`region`・`ledger`（かん水精製確認・試薬/スラッジ・B3注記） |
| 39 | `guide1` | [guide1_smoke_test.gd](../../game/tests/guide1_smoke_test.gd) (387) | 30.33 | 29.14 | 0.30 | 502.5 | 0.9% | 487 | `title`・`sandbox_bar`（遊び方手引きパネル・全画面文言/レイアウト検証） |
| 40 | `ui2` | [ui2_smoke_test.gd](../../game/tests/ui2_smoke_test.gd) (433) | 67.91 | 66.93 | 0.39 | 651.6 | 2.1% | 1,565 | `region`（工場詳細ストリーム・イオン区分・質量降順・`<0.005`集約） |
| — | **テスト計** | **36 スクリプト・9,974 行** | **3214.70** | — | — | **max 1331.6** | **100%** | **12,849+** | **Godot 40 起動（前処理込 3242.08s = 54.03 分）** |

> 補助・撮影専用（`test-godot.sh` からは直接呼ばれない）: [challenge_fixture.gd](../../game/tests/challenge_fixture.gd) (47), [m14_fixture.gd](../../game/tests/m14_fixture.gd) (99), [notebook_fixture.gd](../../game/tests/notebook_fixture.gd) (182), [text_check.gd](../../game/tests/text_check.gd) (48), [w2_fixture.gd](../../game/tests/w2_fixture.gd) (59), [w3_fixture.gd](../../game/tests/w3_fixture.gd) (91), および `capture*.gd` 14 本・1,650 行。

---

## 2. ボトルネック分析（上位スイートと時間消費の正体）

上位 5 本（`w3`, `sandbox`, `p4a`, `w2`, `m14`）だけで **1764.45 秒（54.9%）**、上位 10 本で **2320.48 秒（72.2%）** を占める。内訳から以下が判明した。

1. **Godot の起動もスクリーンショット撮影もボトルネックではない**
   - Godot の純起動・終了は `text` (`0.24s`)、`facility-data` (`0.25s`)、`test` (`0.53s`)、`facility-view` (`1.26s`) の通り 0.25〜1.3 秒程度。40 回起動しても純粋なプロセス起動コストは合計十数秒にすぎない。
   - `save_png` による撮影も、`tools/test-godot.sh` では出力先引数を渡さず全スクリプトが `if output.is_empty(): return` 等でスキップするため **0 秒**。
2. **真の主因 1：`advance_days(1)` の過剰反復（1日あたり単一地域約 3.04 秒、多地域時はさらに増加）**
   - 実測ログ（`sandbox` の `ledger_open_for_sixty_days`）で **単一地域 60 日 = 182,523 ms（3.04 秒/日）**。`dev` ビルドでは [Cargo.toml](../../Cargo.toml) の `[profile.dev.package.*]` で `chemifacta-{world,logistics,industry,lab,research,challenge,godot}` および `serde_json` が `opt-level = 0` のため、1 日ごとに `WorldState`・約 18.2 MB の `logistics_json`・`RegionalIndustry` を複製して `Environment`（25,921 セル）日次更新・監査・DTO 再生成を回す。
   - **`w3` (717.03s = 22.3%)**: Day 1 に R2/R3 へ調査隊派遣（Day 34 到着）→ 第 2 地域で工場建設・市場売却（Day 〜55）→ 特需出現（Day 57 `demand-43-Na2CO3-r2`）→ 商人輸送完了（Day 〜66）の **後になって** `far_regions()` が R4/R5/R6 へ調査隊を送り（R5 所要 60 日）、**約 Day 66→126 の約 60 日間を 3〜6 地域確立状態で回す**（計約 125 日）。
   - **`sandbox` (349.24s = 10.9%)**: `ledger_open_for_sixty_days()` だけで **60 日（182.52s）** を使い、さらに保存比較 2+2 日、市場ロット蓄積・輸送、加えて 2 回目の `sandbox.start_new()` + `advance_days(14)`（約 42 秒）を実行する（計約 105 日前後）。
   - **`p4a` (270.67s = 8.4%)**: UI 小修正テストでありながら `W3.survey_parties()`（34 日）と `port_order()`（R2 特需が出る Day 57 まで待機）を呼び、**`w3` とまったく同じ 57 日待機を再演**している。
   - **`w2` (242.31s = 7.5%)**: 2 拠点調査隊 34 日 + 第 1 工場稼働 + 第 2 地域街道輸送 ~15 日 + セーブ前後確認で計約 52 日。
   - **`m14` (185.20s = 5.8%)**: `sandbox` 世界と対照 `control` 世界の **2 ワールド並列** で日次シミュレーションを十数日〜二十数日回したうえ、3 回のワークスペース保存・読込と `arrears_session()` を実行（保存ダンプログ実測：`workspace=3,210,434B`, `economy_runtime=19,123,927B`, `world=260,845B`）。
   - **中堅群（`proc5c` 142.6s, `sx1` 118.5s, `ops1` 112.3s, `ch1c2` 92.7s, `t1b` 89.9s, `mine1b` 87.4s, `ui2` 67.9s）**: 各自が独立ワールドを立ち上げて 5〜30 日ずつ個別日送り。特に `sx1`（1,000 kg 貯蔵まで最大 30 日ループ）と `mine1b`（第 2 炭鉱の資金枯渇まで最大 30 日ループ）が遅い。
3. **真の主因 2：`SandboxWorkspace.start_new()`（26 回）と `location_study`（60 段階二分法）の乱立**
   - `start_new()` は 22 スイートで計 26 回呼ばれる。1 回日送りするだけの `name1` が `42.22s`、`start_new()` + `Fixture.comparison` + `survey_sources()`（2 日）のみの `ch1c2_1` が `27.45s` を要していることからも、**「新規サンドボックス＋初期調査＋比較生成」だけで約 20〜27 秒**の固定費が発生している。
   - `location_study` は [LOC1.md](LOC1.md) の通り比較評価のたびに 60 ステップの二分法と経路探索を実行し、15 本以上が各自呼び出している。
4. **真の主因 3：実験パネルの滴定ループ・チャレンジ 63 操作の再実行**
   - 滴定 `while` ループ（最大 120〜400 回の `titrate` + `process_frame`）やラボ 6〜7 本立ての記録作成が `r1`, `r3b`, `ch1c1`, `p4a`, `ui1`, `proc4c` で別個に走る。

---

## 3. 重複の調査（画面・機能の重なり一覧）

| 画面・パネル / 機能 | 現状の検証ファイル群（延べ数） | 重複している主な動作 |
|---|---|---|
| `location_study`（立地検討） | `location_test`, `m14`, `p4a`, `p4b`, `p4c`, `ch1c2`, `ch1c2_1`, `r1`, `r2`, `r3b`, `r3c`, `proc4c`, `proc5c`, `ops1`, `t1b`, `ui1`, `w3`（17 本） | 毎回 `start_new()`＋`Fixture.comparison()`＋`survey_sources()`（2 日）を回し、比較候補表示・未測定/既測切替・コスト小数なし・重複文チェックを個別実行 |
| `region` / `region_map`（地域・地図） | `region_test`, `m14`, `sx1`, `ops1`, `t1b`, `mine1b`, `ch1c2`, `p4a`, `p4c`, `proc5c`, `r1`, `r2`, `r3b`, `r3c`, `ui1`, `ui2`, `w3`（17 本） | 毎回独立に工場・採掘所を建てて 3〜30 日進める；`FORBIDDEN_TEXT` 禁則文字列走査も 10 本以上がコピペ実装 |
| `recovery_panel`（アンモニア回収） | `r1`, `r2`, `r3b`, `r3c`, `proc4c`, `p4b`, `p4a`, `ui1`（8 本） | 標準/母液ベンチ蒸留・滴定・ブランク比較・パイロット計算・記録・パネル配置/閉じるボタンを重複実行 |
| `sulfuric_panel`（硫酸製造） | `ch1c1`, `ch1c2`, `p4a`, `p4b`, `p4c`, `ui1`（6 本） | 燃焼・沈殿確認・滴定エンドポイント・吸収塔試験・パネル開閉を重複実行 |
| `research_notebook`（研究ノート） | `notebook_smoke_test`, `challenge_smoke_test`, `process_test`, `r1`, `r2`, `r3b`, `r3c`, `proc4c`, `ui1`, `ch1c1`, `ch1c2`, `w3`（12 本） | 記録一覧、工場日次軸（`factory-N-day-D` 非露出・和名表示）、グラフ生成・保存を重複確認 |
| `facility`（工場3D・パイロット） | `facility_test`, `facility_view_test`, `process_test`, `process_view_test`, `process_shutdown_test`, `p4a`, `p4b`, `r2`, `r3b`, `ch1c1`, `ch1c2`, `proc4c`, `ui1`（13 本） | パネル開閉・`ControlsHint` 表示切替・保存復元を重複 |
| `title` / `orders` / `ledger` / `sandbox_bar` | `sandbox`, `challenge`, `name1`, `guide1`, `m14`, `p4a`, `ops1`, `t1b`, `proc5c`, `w2`, `w3`（11 本） | 新規開始・特別発注納品/拒否・帳簿行表示・`challenge` 互換を重複実行 |
| `planet`（惑星画面） | `w2`, `w3`, `p4a`（3 本） | 第 2 地域調査隊 34 日＋第 2 地域工場・特需出現 Day 57 を `w3` と `p4a`・`w2` が重複待機 |
| **全体共通**：塩チャレンジ 63 操作・禁止語走査 | `challenge`, `sandbox`, `m14`, `sx1`, `ops1`（5 本）／`text_check.gd` 以外の独自走査（10 本以上） | `Salt.sandbox_operations()` を毎回実行・`clean_text()` ヘルパーをファイルごとに重複定義 |

---

## 4. まとめ方の案

### 4.1 画面別スイートへの再編（12 画面スイート ＋ 安全終了 5 独立プロセス）

現行の「仕様チケット単位（M14 / R1〜R3c / P4a〜c / UI1〜2 / PROC4c〜5c 等）」を解体し、以下の **画面・責務単位の 12 スイート** へ統合する。

| 新スイート名 | 統合元 | 担当画面・主責務 |
|---|---|---|
| `text_catalog` | `text_catalog_test.gd`（現状維持） | 全文言カタログ（2,085+ キー）、フォールバック、ロケール切替、`saved_text` |
| `title` | `name1` + `guide1` + `sandbox`/`challenge` のタイトル起動・再開部分 | `title.tscn`、`sandbox_bar` ガイドパネル（全画面文言・枠内収まり）、機関名/研究者名設定、保存からの再開 |
| `formula_lab` | `smoke_test.gd`（現状維持） | `formula_lab.tscn`（ChemCore、118 元素、文字位置、Noto Sans JP、基本計算 UI） |
| `lab_bench` | `lab_smoke_test` + `challenge_smoke_test` の実験/塩分離/秘密分析非露出部分 | `lab_bench.tscn`、`challenge.tscn` 互換、湿式分離・炎色反応・公開/非公開情報境界 |
| `recovery_panel` | `r1`, `r2`, `r3b`, `r3c`, `proc4c`, `p4a`/`p4b`/`ui1` の回収パネル・滴定部 | `recovery_panel.gd`（標準/母液、2段蒸留、ガス洗浄、滴定、予熱部、石灰乳 3 入力、範囲外注記、状態語非露出、見出しボタン制御） |
| `sulfuric_panel` | `ch1c1`, `ch1c2`(吸収塔/パイロット部), `p4a`(滴定・配置), `p4b`/`ui1`(硫酸記録) | `sulfuric_panel.gd`（硝石燃焼・滴定「測定前非表示→最新1件」・パイロット・吸収塔・`工業的に確立済み`・パネル配置/寸法検査） |
| `notebook` | `notebook_smoke_test`, `process_test`(ノート連動部), `ui1`/`r3c`/`proc4c`/`ch1c2`(グラフ軸部) | `research_notebook.tscn`（記録、証拠リンク、仮説評価、テンプレート再生課金、和名/複数工場軸、石灰乳3軸） |
| `facility` | `facility_test`, `facility_view_test`, `process_test`, `process_view_test`, `p4a`(時給小数), `ui1`(ヒント退避) | `facility.tscn`（区画配置、配管、非同期工程計算決定性、時給 2 桁小数、`ControlsHint` 退避、旧保存互換） |
| `location_study` | `location_test`, `p4b`(研究前後・`？`判定), `r3c`(予熱比較), `ch1c2`/`ch1c2_1`/`p4c`(鉛室・輸送網・限界注記), `proc5c`(B3注記), `ops1`(取水口), `t1b`(輸送配線比較) | `location_study.tscn`（Stage A/B を参照し、未測定「？」と既測単価・B3精製・鉛室・輸送網コスト・稼働限界注記・重複文排除を一括検証） |
| `region_map` | `region_test`, `m14`(環境/対照差・保存再現), `sx1`(調査2日・秘密非露出・R1拒否), `ops1`(停止/休止/資金切), `t1b`(交通/撤去拒否), `mine1b`(採掘所), `proc5c`(精製実績), `ch1c2`(SO2/NO2・鉛室詳細), `ui2`(ストリーム・イオン・`<0.005`集約) | `region.tscn`・`region_map.tscn`（Stage B 統合第1地域＋資金切専用分岐＋対照世界で全地域/採掘/交通/工場 UI を検証） |
| `orders_ledger` | `sandbox_smoke_test`, `challenge_smoke_test`(受注保存), `name1`(帳簿保持), `m14`(借入延滞), `ui1`(質量丸め) | `orders.tscn`・`ledger.tscn`（特別発注、市場、63手塩納品、25日開放帳簿＋大量行/集約行 UI、`demand-*` 発生、保存/破損拒否/schema 1移行） |
| `planet` | `w2_smoke_test` + `w3_smoke_test` + `p4a`(R2塩湖ボタン非表示・R2特需拒否) | `planet.tscn`＋多地域切替（Day 1 全拠点派遣タイムラインで R1〜R6・R2 工場/市場/商人輸出/特需・街道輸送・`OLD_SAVE` 互換・全地域保存復元） |
| `process_shutdown`（別枠） | `process_shutdown_test.gd`（5 ケース現状維持） | **M9.1 安全終了**：プロセス終了時 GDExtension アンロード異常を検出するため、必ず **独立した 5 OS プロセス** として実行 |

### 4.2 1 回の Godot 起動で複数スイートを流す仕組み

- **共通ランナー `game/tests/suite_runner.gd` を新設**：
  - `tools/test-godot.sh` や Worker の CLI から `--suite=<name>`（1 画面のみ）または `--suite=all`（全実行）、および任意で `--capture-dir=<path>` を指定できるようにする。
  - スイート間の分離：`reset_workspaces(tree)` ヘルパーを用意し、`NotebookWorkspace` / `FacilityWorkspace` / `RegionWorkspace` / `SandboxWorkspace` のセッション初期化、`title.tscn` への遷移、ウィンドウサイズ `1280x720` 復元、一時ファイル削除、`await process_frame` を必ず挟む。
  - **起動構成**：
    - 方式 1（最小起動・推奨）: `import` (1) ＋ `text_catalog` (1) ＋ `suite_runner --suite=all` (1) ＋ `process_shutdown` (5) = **計 8 起動**（`suite_runner` 内で `title` → `formula_lab` → `lab_bench` → `facility` → `recovery_panel` → `sulfuric_panel` → `location_study`(Stage A) → `region_map`(Stage B) → `notebook` → `orders_ledger` → `planet` と流し、Stage A/B データをそのまま次スイートへ引き継げる）。
    - 方式 2（安全分離）: Stage 系（`recovery_panel`〜`notebook`）と重状態系（`orders_ledger`, `planet`）を 3 プロセス程度に分けても、追加起動コストは 2 秒未満であり、メモリ上界（RSS 1.3 GB 超の累積回避）を抑えやすい。実装時は方式 1 を基本とし、RSS が肥大化する場合は `planet` のみ別プロセスに分ける。

### 4.3 同じ世界の準備を使い回す設計（共有 Staged フィクスチャ）

従来の 26 回 `start_new()`・個別日送りを、**共有タイムライン＋必要な最小メモリ退避** に整理する。

```
[Stage A] 1回だけ start_new() (Day 1)
   ├─ 0. 未記録状態で「？」表示・パネル配置・titration前非表示 を先に行う (p4a/p4b/r3c)
   ├─ 1. recovery_panel / sulfuric_panel のベンチ・パイロット・吸収塔実験を実施・記録
   ├─ 2. 第1地域の源泉調査を依頼 → advance_days(2) → 【Stage A 確定 (Day 3)】
   │     └─ location_study 評価（未測定/既測・B3注記・鉛室候補・水取水比較）
   │
   ├─[分岐 snapshot_a をメモリ/RAM JSON に一時保存]
   │
[Stage B] Stage A 上に整合する産業設備一式を構築して稼働 (Day 3 → Day ~9)
   ├─ 塩チャレンジ納品（63操作1回）・銀行借入・パイプライン/馬車軌道未接続チェック→パイプライン建設
   ├─ アンモニア工場(精製あり)・かん水精製詳細・鉛室(硫酸)工場・採掘所を建設
   ├─ 【短対照世界 control も同期間 4〜5日だけ並行】→ 塩化物上昇・SO2/NO2・決定性確認
   ├─ 4〜5日稼働 → 【Stage B 確定 (Day ~8-9)】
   │     ├─ region_map: 環境マップ、鉱山増産/休止/再開、輸送実績/撤去拒否、精製試薬実績、UI2ストリーム詳細
   │     ├─ notebook: 工場実稼働レコードとグラフ軸確認
   │     ├─ location_study (Stage B): 既存輸送網を反映したコスト・稼働限界注記 (ch1c2_1)
   │     └─ 資金枯渇停止検証: `spend_down_to()` で残高を1日経費未満にして 1〜2日進め鉱山・工場停止→撤去確認
   │
[Orders/Ledger 用] （snapshot_a 復元 or 軽量初期化 → 25日開放帳簿）
   ├─ 14日時点で生成された `demand-*` 特別発注確認（追加 start_new()+14日 を廃止）
   ├─ Day 1〜25 の連続稼働＋帳簿開放状態での増分追加＋100行規模 synthetic `Σ` 置換テスト
   ├─ 保存/復元、破損ファイル/巨大ファイル/schema 1 移行、`arrears_session()`
   │
[Planet 統合タイムライン] 1回の専用 start_new() (Day 1)
   ├─ ★ Day 1 に 第2, 3, 4, 5, 6 地域すべてへ調査隊を一斉派遣（R5最長 60日 → Day 61 到着）
   ├─ Day 1〜34: 第1工場建設・第1→第2街道輸送準備（w2 部分）
   ├─ Day 34〜57: 第2・第3拠点設立、R2調査2日、R2工場稼働、R2市場売却、R2特需出現待機 (Day 57)
   ├─ Day 58〜66: 街道輸送40kg到着、R2商人輸出（in-transit保存再現）、R2特需納品/R1拒否 (w3+p4a)
   ├─ Day 66+: R4〜R6拠点設立（既に調査隊報告済みの R5=60日を **待機ゼロ** で即設立可能）、全6地域調査・監査・保存復元・`OLD_SAVE` 互換
```

---

## 5. 削る確認と残す確認

### 5.1 削る確認の一覧と理由

| 対象ファイル / 箇所 | 削る内容 | 理由・代替先 |
|---|---|---|
| 全体（22 スイート） | `SandboxWorkspace.start_new()` の重複実行 **約 22 回** | Stage A/B、Orders/Ledger、Planet の **計 3 回前後** に集約して全機能網羅 |
| 10 ファイル以上 | 各ファイル内コピペの `clean_text()` / `FORBIDDEN_TEXT` 実装 | 共通 [text_check.gd](../../game/tests/text_check.gd) 呼び出しへ一本化（検査自体は維持） |
| [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) L541-546 | 終盤 Day 〜66 から R4〜R6 調査隊を送り **約 60 日追加日送り** する区間 | **Day 1 に全 5 地域の調査隊を派遣**し R2 工場・特需進行の裏で到着させ待機ゼロ化（約 450〜500s 削減） |
| [w2_smoke_test.gd](../../game/tests/w2_smoke_test.gd) 全体 | W2 単独の `start_new()`＋R2調査隊 34 日＋R1工場建設＋保存再現（242.31s） | `planet` スイートに統合し、R2街道輸送到着と `OLD_SAVE`（単一地域互換）のみ引き継ぐ（約 220s 削減） |
| [p4a_smoke_test.gd](../../game/tests/p4a_smoke_test.gd) L89-93, L282-316 | `W3.survey_parties()`（34 日）と R2 特需待ち `port_order()`（Day 57 まで待機） | [w3_smoke_test.gd](../../game/tests/w3_smoke_test.gd) と完全重複。`planet` の R2 特需検査に塩湖ボタン確認ともども統合（約 230s 削減） |
| [p4a_smoke_test.gd](../../game/tests/p4a_smoke_test.gd) L99-133, L160-166 | `panel_placement()` の 7 回重複開閉 | 代表 2 画面 × 2 解像度（`1280x720`, `1600x900`）の 2〜4 回に整理（`ToolPanel` 共通配置ロジックのため） |
| [p4a_smoke_test.gd](../../game/tests/p4a_smoke_test.gd) L222-265 | 硫酸パネルの 400 ステップ上限独自滴定ループ | `sulfuric_panel` の 1 回の滴定フローに「滴定前の結果非表示・最新 1 件更新」検証を追加して削減 |
| [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd) L236-260 | `ledger_open_for_sixty_days()` の **実 60 日連続日送り**（182.52s） | [W3_1.md](W3_1.md) の閾値（約 20 日超溢れ）を超える **実 25〜30 日** に短縮し、60〜100 行規模と `Σ` 集約は `synthetic` 行注入（`render_entries`）で検証（約 90〜106s 削減） |
| [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd) L217 | `demand-*` 発注待ちのためだけの 2 回目 `start_new() + advance_days(14)` | `orders_ledger` の連続 25 日内で Day 14 到達時に同じ特別発注検証を行い追加 14 日を削除（約 45s 削減） |
| [sandbox_smoke_test.gd](../../game/tests/sandbox_smoke_test.gd) L175-196 | 市場売却ロット待ち最大 30 日ループ | 既に生産済み在庫から即積出・輸送日数のみ進行へ整理 |
| [mine1b_smoke_test.gd](../../game/tests/mine1b_smoke_test.gd) L263-290 | 第 2 炭鉱が資金切れになるまで **最大 30 日日送り** するループ | `ops1` と同様の `spend_down_to()` 方式により **1〜2 日で資金切れ停止・撤去** を発生させ 28 日前後削減 |
| [sx1_smoke_test.gd](../../game/tests/sx1_smoke_test.gd) L125-128 | 1,000 kg 貯蔵までの最大 30 日蓄積ループ＋塩納品 63 操作 | Stage B の既稼働倉庫を使用し 30 日待ちを削除（調査 2 日公開・秘密値非露出・R1 輸出拒否は維持） |
| `r1`, `r2`, `r3b`, `r3c`, `proc4c`, `ui1` | 各々が独立実行する **6 回分の工場建設・稼働 4 日**、**5 回分の `survey_sources()`**、重複蒸留/滴定ループ | `recovery_panel` 1 本に標準/母液/予熱/石灰乳を集約、工場稼働 4 日と実石灰石日次実績は Stage B (`region_map` / `notebook`) で 1 回のみ実施 |
| `p4b`, `p4c`, `ch1c2_1` | 各々の独立 `start_new()`・`survey_sources()`・4 日稼働 | `location_study`（Stage A/B）と `region_map`（Stage B）に純粋なアサーションのみ移設 |
| `ops1`, `t1b`, `proc5c`, `ui2` | 各々の独立世界構築と 4〜10 日の個別日送り | 同一の Stage B ワールド上で「操業停止/休止・交通建設/撤去拒否・かん水精製/試薬実績・ストリーム詳細」を連続検証（不汚染前提項目は `snapshot_a` 分岐） |
| [m14_smoke_test.gd](../../game/tests/m14_smoke_test.gd) | 長い稼働日数＋`w3`/`sandbox` と重複する市場売買検証 | 対照比較・塩化物上昇検証は **4〜5 日並列** の最小日数に絞り、売買系重複は `orders_ledger` に統合 |

### 5.2 必ず残す確認（重要5条件の担保）

1. **画面ごとの主な動作の確認**: 全 14 シーン（`challenge.tscn` / `legacy_challenge.tscn` 互換含む）＋ `sandbox_bar` ＋ `recovery_panel`・`sulfuric_panel`・`guide_panel` の開画面・入力計算・UI 更新・エラーハンドリングを各スイートで維持。
2. **真の値を画面に出さないことの確認**:
   - `lab_bench`（旧 `challenge` / `lab`）: `PRIVATE_ASSAY_TEXT`・`safe_keys` 検査
   - `recovery_panel`: `lime_consumed_mol`, `lime_kinetic_scales`, `surface_flux`, `residual_ammonia_mol`, `unreacted_lime` 非露出と未測定時「？」表示
   - `region_map`: `sx1` 調査結果/鉱床真値の非公開確認、`ui2`/`proc5c` の `FORBIDDEN_TEXT`・`FORBIDDEN_FORMULAS`、全画面共通の内部キー・未翻訳文字列走査
3. **保存と読み込み**:
   - `NotebookWorkspace` / `WorkspaceArchive` による通常保存復元、リプレイ一致、配送中（`t1b`・`w3` 輸出）保存再現
   - 異常拒否（破損圧縮・サイズ超過 128 MiB・経済部破損・施設JSON破損時の原子的ロールバック）
   - 後方互換マイグレーション（`schema 1`・`pre-W2` 単一地域セーブ・施設なし旧バンドル・未分割 JSON）
4. **文言カタログの検査**:
   - [check-ui-text.py](../../tools/check-ui-text.py)（全キー参照・日本語ハードコード禁止・`inline-exceptions.json` 整合）
   - [text_catalog_test.gd](../../game/tests/text_catalog_test.gd)（全 2,085+ 件取込・欠損フォールバック・ロケール切替・`saved_text`）
5. **Godot の終了時の検査（M9.1 SHUTDOWN）**:
   - [process_shutdown_test.gd](../../game/scripts/process_shutdown_test.gd) の 5 ケース（`ref-release`, `runner-close`, `node-free`, `scene-switch`, `app-quit`）を **必ず別々の OS プロセスとして終了コードとログの両面で検証**。

---

## 6. 見込みの時間・危険・段階計画

### 6.1 見込み時間（12 スイート ＋ M9.1 別プロセス）

| ステップ / スイート | 現行関連時間（概算比較） | 統合後見込み(s) | 主な短縮要因 |
|---|---:|---:|---|
| `check-ui-text` + `build-godot`(増分) + `import` | 26.9s（初回ビルド時） | 8〜27 | 既存のまま |
| `text_catalog` | 0.24s | ~0.3 | 既存維持 |
| `process_shutdown` (5 OS プロセス) | 17.78s | ~18 | 安全終了検証のため別起動維持 |
| `title` (`name1`+`guide1`) | 72.55s | 20〜28 | `name1` の `start_new()` 廃止・1 プロセス化 |
| `formula_lab` (`smoke_test`) | 0.53s | ~0.6 | 既存維持 |
| `lab_bench` (`lab`+`challenge`) | 15.71s | 12〜15 | 1 起動化・タイトル再開共有 |
| `facility` (`facility*`+`process*`) | 28.92s | 25〜30 | 1 起動化＋時給小数・ヒント退避を統合 |
| `recovery_panel` | 471.23s (`r1, r2, r3b, r3c, proc4c, ui1, p4b`) | 40〜60 | Stage A 共用・新規世界/工場稼働の重複撤廃 |
| `sulfuric_panel` | 48.63s (`ch1c1` 等) | 25〜35 | Stage A 共用・滴定 1 ループ化 |
| `notebook` | 6.85s (`notebook` 等) | 12〜18 | 上記実験記録・工場軸を直接流用 |
| `location_study` | 69.48s (`location, ch1c2_1, p4c` 等) | 45〜65 | Stage A/B 上で比較条件を集中評価 |
| `region_map` | 903.53s (`region, m14, sx1, ops1, t1b, ch1c2, mine1b, proc5c, ui2`) | 95〜130 | Stage B 共有・30日待ち撤廃（`spend_down_to`）・対照最短化 |
| `orders_ledger` | 349.24s (`sandbox` 等) | 110〜140 | 60日→25日+synthetic、14日重複起動削減、市場待機圧縮 |
| `planet` | 1230.01s (`w2, w3, p4a`) | 270〜330 | Day 1 全地域派遣による 60日待ち解消＋`w2`/`p4a`統合 |
| **合計見込み（前処理除き）** | **3214.70s (53.58 分)** | **673〜870s (約 11.2〜14.5 分)** | **前処理込みでも目標 15 分 (900s) 以内** |

> 参考（本タスク対象外・将来余地）: [Cargo.toml](../../Cargo.toml) の `[profile.dev.package.*]` は現在 `core,process,environment,economy,planet` のみ `opt-level = 1` であり、`chemifacta-{world,logistics,industry}` と `serde_json` を別タスクで `opt-level = 1` にすれば 1 日あたり処理自体もさらに短縮できる余地がある。本案の 15 分達成は Rust 無変更を前提としている。

### 6.2 危険（見逃しやすくなる不具合）と対策

1. **同一 Godot プロセス内の Autoload 状態リーク**
   - *危険*: `SandboxWorkspace`・`RegionWorkspace`・`NotebookWorkspace`・`FacilityWorkspace` や `user://` 保存ファイル、画面サイズ変更（`1600x900`）が次スイートへ残り、個別実行と整合しなくなる。
   - *対策*: スイート入口で共通 `reset_workspaces()` と `user://` クリーンアップを必ず実行。`--suite=<name>` 個別実行で単独成立することもテスト対象に含める。
2. **`ledger_open_for_sixty_days` の実日数短縮（60 日 → 25 日）**
   - *危険*: 25 日では月跨ぎ後〜60 日目付近の定期処理と帳簿行追加の相互作用を取りこぼす可能性。
   - *対策*: [W3_1.md](W3_1.md) が指摘する「約 20 日超」かつ月跨ぎを確認できるよう 25〜31 日とし、100 行規模の大量追加・`Σ` 集約行置換は `synthetic` 入力で網羅する。また 60 日超の経済状態遷移自体は `planet` スイートがカバーする。
3. **Stage B（多設備共存地域）での数字混線**
   - *危険*: アンモニア工場・鉛室・採掘所・パイプラインが同一地域にある状態では、「初工場による塩化物上昇の純粋検出」「交通網なし時エラー」「1 工場単体の資金枯渇計算」が他設備の数値で歪む。
   - *対策*: 無汚染前提の検査（「パイプライン無し時の馬車軌道エラー」「初回塩化物対照」「資金枯渇前調整」）は Stage B 構築中の早い段階または一時スナップショット復元で切り分けて測定する。
4. **Day 1 全地域派遣による「中盤以降の派遣UI・遷移」検証漏れ**
   - *危険*: R2/R3 確立・生産後（Day 66 付近）に遠方へ調査隊を出す操作の検証が薄くなる。
   - *対策*: 調査隊の送信処理は全地域共通であり、拠点設立（`establish_base`）と現地調査は R2 稼働後の後半（Day 61 以降）にそのまま残す。
5. **`tools/capture-*.sh`（33 本）および `docs/text/inline-exceptions.json`（テスト側 62 件）の破綻**
   - *危険*: 旧 `game/tests/*_smoke_test.gd` を消すと、`tools/capture-p4a.sh` など 19 本（全 33 本中）の撮影スクリプトが失敗し、また [inline-exceptions.json](../text/inline-exceptions.json) に残骸が残ると [check-ui-text.py](../../tools/check-ui-text.py) がエラー終了する。
   - *対策*: スイート統合と **同じコミット単位で** `capture-*.sh` の起動先（`suite_runner.gd --suite=... --capture-dir=...` 等）と `inline-exceptions.json`・`ja.csv` 未使用キーを同時更新する。
6. **M9.1 SHUTDOWN の誤統合**
   - *危険*: `process_shutdown_test.gd` の 5 ケースを同一プロセスへまとめると、プロセス終了時の GDExtension 解放クラッシュを再現・検出し損ねる。
   - *対策*: 5 ケース別 OS プロセス起動を禁止項目として維持する。
7. **未測定状態（「？」表示）の順序依存**
   - *危険*: 実験パネルの記録を作成した後に `location_study` の未測定検査を流すと、既に記録済みになって「？」が出ず検証が素通りまたは失敗する。
   - *対策*: 未測定検査を Stage A の実験記録作成 **前**（または新規 `NotebookWorkspace` 初期化直後）に厳格固定する。

### 6.3 段階計画（TEST1b のコミット分割案：全 4〜5 回）

1. **段階 1（ランナー基盤＋軽量スイート＋ルール確定）**:
   - `docs/godot/TESTING.md`（下書きの確定版）、`game/tests/suite_runner.gd`（`reset_workspaces`・`--suite`・`--capture-dir` 対応）を追加。
   - `title`, `formula_lab`, `lab_bench`, `facility` を新ランナーへ移植し、`process_shutdown`・`text_catalog` とともに全 PASS を確認。
2. **段階 2（Stage A 基盤＋実験・ノート・立地比較）**:
   - Stage A フィクスチャを構築し、`recovery_panel`, `sulfuric_panel`, `notebook`, `location_study` を統合。対応する `tools/capture-*.sh` を新 `--suite` 指定へ切替。
3. **段階 3（Stage B 基盤＋地域・操業・帳簿・特別発注）**:
   - Stage B・対照世界・`orders_ledger`（25〜31 日開放帳簿＋`synthetic` 拡張）を統合し、`region_map` と `orders_ledger` で主要単体世界を置き換え。
4. **段階 4（惑星統合タイムライン）**:
   - `w2`・`w3`・`p4a` 後半を Day 1 全拠点派遣の `planet` スイートへ一本化。ここで [tools/test-godot.sh](../../tools/test-godot.sh) 全体 15 分以内を実測確認。
5. **段階 5（旧試験削除・撮影/文言例外整理）**:
   - 移行済みの旧 `*_smoke_test.gd` 群と重複フィクスチャを削除し、全 `capture-*.sh` の動作確認および [inline-exceptions.json](../text/inline-exceptions.json)・`ja.csv` と [check-ui-text.py](../../tools/check-ui-text.py) の完全整合、さらに全スイート最終 PASS を確定する。

---

## 7. 今後の運用ルール案（`docs/godot/TESTING.md` 下書き）

> TEST1b 段階 1 で `docs/godot/TESTING.md` として配置し、`AGENTS.md` から参照させる想定のドラフト。

1. **小さな画面修正で新しい試験ファイルを作らない**
   - バグ修正・文言修正・UI 微調整（例: 小数桁変更、ボタン無効化、ツールチップ追加）で `xxx_smoke_test.gd` のような独立ファイルを新設しない。
   - 原則として **修正対象画面のスイート（例：`location_study`, `recovery_panel`, `region_map` 等）に数チェックだけ追記** する。どうしても専用タイムラインが不可欠な新システムを追加する場合のみ設計レビューを経て追加する。
2. **Worker は触った画面のスイートだけを実行する**
   - 開発中の確認は `suite_runner.gd -- --suite=<触った画面名>`（＋文言を触った場合は [check-ui-text.py](../../tools/check-ui-text.py)）のみを流す。毎回 10 分超の全スイートを回さない。
   - **全スイート（[tools/test-godot.sh](../../tools/test-godot.sh)）はマージ前または一連の大きな作業完了時に 1 回だけ** 流す。
3. **新規の重い `start_new()` や長日送りループを増やさない**
   - 新設確認は既存の共有ステージ（Stage A: 調査済み初期世界 / Stage B: 稼働中第 1 地域）に載せる。
   - 資金枯渇・在庫蓄積・大量帳簿行を確かめたい場合も、30 日空回しではなく正当な API（`spend_down_to` 等の資金消化や UI 合成行注入）で最短到達する（ただし真値を改ざん・偽装してはならない）。
4. **必須 5 要件を絶対に壊さない**
   - ① 画面ごとの主要操作、② 真の値の非露出（`PRIVATE_ASSAY_TEXT`・内部キー・`？` 表現）、③ セーブ/ロード・互換・異常拒否、④ [check-ui-text.py](../../tools/check-ui-text.py)＋`text_catalog`、⑤ M9.1 `process_shutdown` 5 プロセス独立実行。
5. **文言例外と撮影導線の保守**
   - 試験内にやむを得ず非 UI 日本語文字列を書く場合は [text_check.gd](../../game/tests/text_check.gd) を使うか [inline-exceptions.json](../text/inline-exceptions.json) を同時更新し、不要になったエントリは必ず削除する。
   - レビュー用スクリーンショットが必要な場合は対象スイートの `--capture-dir` 分岐へ追加し、通常ヘッドレス実行（引数なし）の所要時間が増えないよう `if capture_dir.is_empty(): return` を守る。
