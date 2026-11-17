# PROC5c — 鹹水の精製の画面

2026-11-17。設計と確定文言は [proc5-brine-purification.md](../design/proc5-brine-purification.md)（「PROC5c 画面」の節）、知識状態の原則は `AGENTS.md` 3.3、文体は [text-style.md](../design/text-style.md) に従う。新しい外部アセット・有料サービス・クレートは追加していない。

## 1. 設計との対応

| 設計・指示書 | 実装 |
|---|---|
| 建設の確認（アンモニア法）：小見出し「鹹水の精製」、選択「精製の方法」（既定「石灰とソーダ灰で精製する」／「精製しない」）、入力 3 項目（精製時のみ）、説明文（`MutedLabel`） | [location_study.gd](../../game/scripts/location_study.gd) の `request_construction()`。`not lead and method == "solvay"` のときだけ `FactoryPurificationSection` を追加し、非対象製法（硫酸塩法・鉛室法）には出さない。3 入力は「石灰の量：化学量論量の {倍率} 倍」（`1.00〜1.50`, step `0.01`, 既定 `1.05`）、「ソーダ灰の量：化学量論量の {倍率} 倍」（`1.00〜1.50`, step `0.01`, 既定 `1.05`）、「沈降の時間 {時間} 時間」（`1〜24`, step `1`, 既定 `6`）。切替・値変更のたびに規模・取水口・建設費の見積りを更新する |
| 選んだ条件を工場の設定（`PurificationSettings`）へ格納（他の欄は既定値） | [sandbox_workspace.gd](../../game/scripts/sandbox_workspace.gd) → [regions.rs](../../crates/chemifacta-godot/src/economy_session/regions.rs) (`quote_factory_purification_in` / `build_factory_purification_in`) → [purification.rs](../../crates/chemifacta-godot/src/economy_session/purification.rs) (`parse_settings`, `PurificationSettings::bundled()` を基底に選択欄のみ反映) → [world.rs](../../crates/chemifacta-planet/src/world.rs) (`quote_factory_purification` / `build_factory_purification`) → [regional.rs](../../crates/chemifacta-economy/src/regional.rs) (`quote_build_with_purification` / `build_with_purification_in`)・[brine.rs](../../crates/chemifacta-economy/src/regional/brine.rs) (`source_brine_design_with`) |
| 工場の詳細（アンモニア法）：精製時は台帳の実際量のみ 3 行、非精製時は「鹹水を精製していません。」 | [economy_session.rs](../../crates/chemifacta-godot/src/economy_session.rs) と [purification.rs](../../crates/chemifacta-godot/src/economy_session/purification.rs) の `factory_purification_actual` に、生産が発生した日（`produced_days > 0`）のみ `measure_factory_day` から台帳値を記録し、`regional_view.gd` 系（[regional_view.rs](../../crates/chemifacta-godot/src/regional_view.rs) ＋ `purification::add_actual`）経由で [regional_inventory.gd](../../game/scripts/regional_inventory.gd) (`purification_lines`) へ渡す。量の書式は `MINE1b` の `Bar.mass_text(kg)`（`10 kg` 以上は桁区切り整数、`10 kg` 未満は小数 2 桁）。生産開始前の精製工場は `actual_purification == null` で見積り値を出さない。非精製（`Bypass`・地域 6 `AridPlateau` など `purification_active == false`）は「鹹水を精製していません。」を表示 |
| 真の鹹水組成・事前見積もりの非開示 | 見積り（`known_factory_quote`）と工場 DTO（`industry_view`＋`sanitize_factory_state`＋`purification::add_actual`）は `purification_active`・`purification_settings`（プレイヤー設定値）・生産後の `actual_purification` だけを返し、`impurities_kg_per_kg_nacl`・`extra_components_kg_per_kg_nacl`・`charge_uncertainty_c_per_mol_nacl`・`lime_kg_per_t`・`wet_sludge_kg_per_t` を出さない |
| 立地の比較（B3 の明記） | [location_study.gd](../../game/scripts/location_study.gd) の `_build_details()` で `scroll` 直下に `LocationBrineComparisonNote`（`MutedLabel`, autowrap）を配置し、`_sync_route()` で「両方比較」（`View.value(route) == "both"`）のときだけ表示、他製法（`leblanc`・`solvay`・`lead_chamber`）では非表示にする |
| 確定文言の登録 | [ja.csv](../../game/text/ja.csv) に `location_study.purification.*`、`location_study.brine_comparison_note`（SALT1b-3 で外した：[SALT1b.md](../process/SALT1b.md) 16 章）、`regional_inventory.purification.*` の 13 キーを追加（すべて確定文言のまま、仮文言や `TODO` なし）。差し込み識別子 `{倍率}`・`{時間}`・`{量}` は [inline-exceptions.json](../../docs/text/inline-exceptions.json) へ登録 |

## 2. 「精製しない（Bypass）」の整数 µg 電荷残差と案 1（明示的 H 調整）

### 2.1 「石灰とソーダ灰で精製する」の経路が原水の電荷残差を通している仕組み

1. **原水側の残差の由来（[regional/brine.rs](../../crates/chemifacta-economy/src/regional/brine.rs#L102-L298)）**：`neutral_brine_stock` は `["Na+", "K+", "Mg^2+", "Ca^2+", "Cl-", "SO4^2-"]` 以外の荷電種（例：廃水還流等で入る `CO3^2-` 1 µg）や `correction > 16 µg` に当たると `other_charge` 分岐に入り、単体イオンのまま残す。`design_from_stock` はその整数 µg 量子化による残留電荷を `charge_uncertainty_c_per_mol_nacl` に記録する（`L288-L295`）。
2. **精製の入口と平衡ソルバ（[soda.rs](../../crates/chemifacta-process/src/soda.rs#L782-L798)・[chemical_unit.rs](../../crates/chemifacta-process/src/chemical_unit.rs#L773-L805)・[core/brine_purification.rs](../../crates/chemifacta-core/src/brine_purification.rs#L261-L341)）**：`C::BrinePurification` は `input_charge_tolerance_c: p.charge_uncertainty_c_per_mol_nacl * 6.0 * self.flow_scale` を受け、精製あり枝で `chained_charge_bound(&input.inventory)? + input_charge_tolerance_c` として `brine::equilibrate` へ渡す。
3. **残差の処理と下流通過（[core/brine.rs](../../crates/chemifacta-core/src/brine.rs#L18-L872)）**：`brine::equilibrate` は 8 成分 `COMPONENTS = ["Na", "K", "Mg", "Ca", "Cl", "S", "C", "N"]`（`L18`, `L538-L547`）と酸素 `O`（`water_offset = O - 2C - 4S`, `L157-L159`, `L526`, `L548-L552`）を固定したまま、未知数 `x[0] = log10(a_{H+})` により電荷平衡式 `r[0] = Σ z_s n_s / charge_scale = 0`（`L534`）を解く。これにより H 元素量を $\Delta E_{\mathrm{H}} = -Q_{\mathrm{in}} / F$ だけ動かして出力電荷を `2e-7 + model.charge_scale * options.tolerance * 200000.0`（`tolerance = 1e-13` で `chained_charge_bound` と一致、`L869-L872`）以下へ落とし、溶媒水由来の大きい H 量（約 `111 mol/kg`）の範囲で元素保存検査 `(got - expected).abs() <= 2e-9 + 2e-9 * expected.abs()`（`L859-L867`）と工程単体収支 `closes(1e-8, 1e-8)`（[unit.rs](../../crates/chemifacta-process/src/unit.rs#L140-L152)）を通る。その後 `component_inventory`／`boundary_components` を経て下流 `carbonation-tower`（`soda.rs:858`, `chemical_unit.rs:742-749`, `chained_charge_bound`）へ渡るため、下流検査を通過する。

### 2.2 採用した修正方針と理由（第二案）

1. **第一案（`Bypass` で `brine::equilibrate` 相当を直接呼ぶ形）の問題点**：`Bypass` 枝（固体を分離し `enabled_solids: vec![]` で `brine::equilibrate` を呼ぶ）を試したところ、無反応パススルーの中性塩表記（`NaCl`, `MgCl2`, `CaCl2`）が 298.15 K の水溶液平衡でイオン・錯体・`H+`/`OH-` へ組み替えられるため、既存の `crates/chemifacta-core/tests/all/brine_purification.rs:80`（`assert_eq!(r.clarified, raw)`）および `crates/chemifacta-lab/tests/all/brine_purification.rs:138-140`（`before[id].inventory == l.state().vessels[id].inventory` および不活性／エンタルピー契約）に抵触した。
2. **採用した第二案（[core/brine_purification.rs](../../crates/chemifacta-core/src/brine_purification.rs#L246-L289)）**：コーディネーターの許可方針に従い、`purify_with_input_charge_tolerance` の `Bypass` 枝内でのみ解決した。
   - 入口電荷 $Q$ が宣言済み許容 `chained_charge_bound(&clarified)? + input_charge_tolerance_c` を超える場合は従来どおり `BrineError::Invalid` で拒否する。
   - $Q \ne 0.0$ のとき、`FARADAY_CONSTANT_C_PER_MOL` を用いて $\Delta n_{\mathrm{H}} = -Q / F$ を算出し、精製ありと同一の相対 H 保存許容 `delta_h.abs() > 2e-9 + 2e-9 * h_before.abs()`（`brine.rs:865`）を超えた場合は `BrineError::Conservation("H")` で拒否する。
   - 許容内の場合に限り、`delta_h > 0` なら `H+(aq)` を加え、`delta_h < 0` なら等モルの `H2O(l)` を `OH-(aq)` へ移すことで **O を含む他元素・固体種を一切変えずに H だけを $-Q/F$ 調整**し、`clarified.total_charge() <= bound` を検証する。新しい定数・下流 `chained_charge_bound` の緩和は一切入れていない。

### 2.3 地域の物質収支監査（`conservation_audit`）と 1 日あたりの H 差の実測値

`crates/chemifacta-economy/tests/all/proc5.rs` の `bypass_runs_over_400_days_at_shore_without_stopping_closes_audit_and_is_deterministic`（海岸候補・設計倍率 `0.1`・420 日間連続運転）にて以下を確認：
- **Bypass 単独（420 日、生産 `418` 日）**：途中停止 0 件、1 日あたりの最大 H 調整差 **`75.3277 µg/日`**（在庫最大残留電荷 `6.051414e-2 C`）、地域の物質監査 `conservation_audit().balanced == true`（`process_rounding_ug = -2513` µg として既存の端数・収支差勘定に入り閉合）、2 回の独立実行で全状態が一致（決定論）。
- **精製あり（1.25 / 1.15 / 12 時間）＋ Bypass 並設（420 日、生産 `418` 日）**：途中停止 0 件、1 日あたりの最大 H 調整差 **`50.0056 µg/日`**（在庫最大残留電荷 `4.266545e-2 C`）、`conservation_audit().balanced == true`（`process_rounding_ug = -2627` µg）、決定論的再実行一致。

## 3. 試験

- **Rust 側新規・更新試験**：
  - `crates/chemifacta-core/tests/all/brine_purification.rs`: `bypass_cancels_declared_charge_residual_via_h_only_and_rejects_excess`（正負残差の H のみ `-Q/F` 相殺、固体保存、宣言許容超過・`2e-9` 相対 H 許容超過での拒否）。
  - `crates/chemifacta-economy/tests/all/proc5.rs`: `bypass_runs_over_400_days_at_shore_without_stopping_closes_audit_and_is_deterministic`（海岸 0.1 倍・420 日運転、監査閉合、決定論、H 差 µg/日測定）。既存 PROC5 移行・6 地域アーカイブ試験（`w4` 等）に不変性を確認。
  - `crates/chemifacta-economy/src/regional.rs`: `purification_quote_and_build_forward_settings_and_reject_leblanc`（カスタム `LimeSoda`／`Bypass` 引渡し、硫酸塩法拒否、`AridPlateau` での除外）。
  - `crates/chemifacta-planet/src/world.rs`: `purification_quote_and_build_round_trip_through_world_save`。
  - `crates/chemifacta-godot/src/economy_session/purification.rs` / `economy_session.rs`: `parse_settings_accepts_bounds_and_keeps_bundled_defaults`、`proc5c_purification_boundary_keeps_truth_hidden_and_tracks_ledger_actuals`（真の組成非開示、生産前 `null`、生産後台帳記録、休止時維持、旧形式・新形式セーブ読込）。
- **Godot 煙試験**：
  - [proc5c_smoke_test.gd](../../game/tests/proc5c_smoke_test.gd)（[test-godot.sh](../../tools/test-godot.sh) に登録、`PROC5C PASS / 231 checks`）。
  - 検証内容：B3 注記の表示／他製法での非表示と 1280×720 無スクロール位置、非アンモニア建設確認での非表示、アンモニア建設確認の選択肢・入力範囲クランプ（`1.00〜1.50`, `1〜24`）と既定値・文言・非精製時の入力非表示と見積り連動、工場 `PurificationSettings` への反映（他欄既定値維持）、工場詳細の生産前非表示・生産後 3 行（`MINE1b` 書式含む）および非精製工場の「鹹水を精製していません。」表示、保存と読込後の設定・実績一致、内部名・`TODO`・差し込み記号非出現と真の組成非開示。

## 4. 画像（1280×720、`tools/capture-proc5c.sh` で取得し目視確認済み）

- [proc5c-comparison-note.png](../../docs/godot/screenshots/proc5c-comparison-note.png) — 立地の比較「両方比較」での B3 注記（右下内訳欄の下、スクロール不要で収まる配置）
- [proc5c-construction-purify.png](../../docs/godot/screenshots/proc5c-construction-purify.png) — 建設の確認（アンモニア法、「石灰とソーダ灰で精製する」選択・倍率 `1.25`／`1.15`・時間 `12`）
- [proc5c-construction-bypass.png](../../docs/godot/screenshots/proc5c-construction-bypass.png) — 建設の確認（アンモニア法、「精製しない」選択・3 入力非表示・建設費と日量更新）
- [proc5c-factory-details.png](../../docs/godot/screenshots/proc5c-factory-details.png) — 工場の詳細（精製あり・生産後：`精製に使った石灰 19 kg/日`・`精製に回したソーダ灰 42 kg/日`・`精製の泥 51 kg/日`）
- [proc5c-factory-bypass.png](../../docs/godot/screenshots/proc5c-factory-bypass.png) — 工場の詳細（精製しない工場：`鹹水を精製していません。`）

## 5. 残り

- 設計書 [proc5-brine-purification.md](../design/proc5-brine-purification.md)「残る課題」にあるとおり、立地の比較・建設見積りの精製コスト算出自体は引き続きバックエンドで真の鹹水組成を使っている（プレイヤー分析値へ切り替えるか未分析時「？」にするかは別タスクの課題）。
- 精製ありの工場は初生産（`has_actual_operation == true`）まで実際消費行が非表示（`actual_purification == null`）。生産前の専用文言は確定仕様にないため追加していない。
- 「精製する」の他条件（液深・沈降速度・ろ過捕集率・随伴液割合・洗水比）の入力 UI は今回スコープ外（同梱既定値を使用）。
