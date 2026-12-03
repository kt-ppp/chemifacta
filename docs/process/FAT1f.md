# FAT1f と BUG2 の残り — ヤシ油の追加塩析・硫安と食塩電解の生石灰換算

2026-12-03 / Worker。ブランチ `hp1a-highpressure`（`main` の `bc4610c` を取り込み）。設計：[docs/design/fat1-soap.md](../design/fat1-soap.md) 末尾「FAT1f」、[docs/design/txt2-small-fixes.md](../design/txt2-small-fixes.md)「BUG2 の残り」。

分類：**[設計]** 設計文書・質問回答で確定した仕様、**[中核準拠]** 既存の物理化学モデルからの算出、**[簡略化]** モデル・運用上の省略。

## 1. FAT1f の判断と実装

### 1.1 質問と決定（2026-12-03）

1. **塩の出どころ**：今の石けん工場と同じ（自分の地域の製塩所の倉庫と地域の塩の貯蔵所 `salt_stocks()`）。商人から買う道は足さない。立地の比較（`soap_site.rs`）も同じ出どころで数える **[設計]**。
2. **塩が足りない日の振る舞い**：
   - 基本の配合（油脂 1 kg あたり 0.250 kg）に足りなければ、これまでどおり停止（`WorksReason::NoSalt`）。
   - 基本の配合はあるが塩析のしきい値に足りない日は、基本の配合だけを入れて塩析しない仕込み（廃液は川へ、グリセリン回収は行わない）として動かし、`salt_short = true` を記録する **[設計]**。
   - 塩析まで足りる日は、しきい値に届く量まで追加の塩を引いて仕込む。
3. **文言と表示場所**：
   - 鍵 `works.soap.reason.salt_short`：`「塩が足りないため、石けんが塩析しません（グリセリンを取れません）。」`
   - 施設一覧の理由の行（`reason_lines`）と施設の詳細（`add_details` の `WorksSoapSaltShort_%d`）の両方に `WarningLabel` で出す **[設計]**。
4. **w3 試験**：FAT1e の回収確認（獣脂 20 %）は維持し、ヤシ油 100 % の釜が追加の塩で塩析してグリセリンを回収できること、塩が足りない日に上記の注意文が一覧と詳細の両方に `WarningLabel` で出ることの確認を足す。

### 1.2 中核・工場・立地の変更点

- **中核（`crates/chemifacta-core/src/soap/works.rs`）**：
  - 煮込みとアルカリ投入を共通のヘルパ `prepare_boil`・`validate_and_salt` に整理し、`SoapBatchOutput` に `grained: bool` を追加。
  - `extra_salt_to_grain(input, extra_salt_sample, elements)` を追加 **[中核準拠]**。基本の塩で `!grained` のとき、中核の塩析しきい値（Pitzer の Na⁺ しきい値）に達するまでに要る追加の塩量（純塩の要る Na⁺ モルを `extra_salt_sample` の有効 Na⁺ で割って kg に換算）を返す。湿塩や不純物を含む塩は追加分に含まれる水分でしきい値がわずかに動くため、呼び出し側で反復調整できるようにしている。
- **工場（`crates/chemifacta-economy/src/regional/works.rs`, `works/soap.rs`）**：
  - `SoapKettleBatch` と `SoapRecord` に `#[serde(default, skip_serializing_if = "std::ops::Not::not")] pub salt_short: bool` を追加。
  - `plan_soap_salt` でまず基本配合（`0.250 kg/kg` 油脂）を引き（足りなければ `NoSalt`）、`!base_out.grained` なら倉庫・貯蔵所の有効塩で最大 4 回まで `extra_salt_to_grain` を反復して追加量を決定する **[中核準拠]**。必要量を確保できない日は基本配合の仕込みへ戻し（消費した塩も引き直さず計画段階の在庫見込みで判定し、基本配合だけを引いて実処理）、`salt_short = true` を立てる。
  - 回収で戻した食塩がある場合は、これまでの仕様どおり塩析で先に使う。
- **立地比較（`crates/chemifacta-planet/src/soap_site.rs`）**：
  - `compare_soap_sites` でも `!out.grained` のときに `extra_salt_to_grain` で追加塩量を求め、`raw:salt` と `salt` 輸送の分量・運賃に全量 `batch_salt_kg` を含める。
- **Godot 接続・UI（`crates/chemifacta-godot/src/economy_session/works.rs`, `game/text/ja.csv`, `game/scripts/works_panel.gd`）**：
  - `soap_record` と `soapworks.in_batch` に `"salt_short"` を公開し、`works_panel.gd` の一覧の理由と詳細の両方に `WarningLabel` で `works.soap.reason.salt_short` を表示。

## 2. BUG2 の残りの判断と実装

対象：[docs/design/txt2-small-fixes.md](../design/txt2-small-fixes.md)「BUG2 の残り」。

- **食塩電解・アンモニアの立地比較（`crates/chemifacta-planet/src/elec_site.rs`, `ammonia_site.rs`）**：
  - `Flows::lime_kg` を `lime_cao_kg`（純粋な CaO 換算量）として明確化し、`SiteInputs` に `lime_free_share: f64` を追加。
  - 都市と地域の石灰窯それぞれについて `self.estimate_quicklime(...)?.free_share` を参照し、純 CaO 1 kg あたりの着地費用 `(lime_price + freight) / free_share` が最も安い調達先を選び、必要生石灰量を `f.lime_cao_kg / at.lime_free_share` で算出する **[中核準拠]**。
- **硫安の立地比較（`crates/chemifacta-planet/src/fertilizer_site.rs`）**：
  - `SteadySaturator::quicklime_kg_per_day` を `quicklime_cao_kg_per_day` に改め、`compare_ammonium_sulfate_sites` で `self.estimate_quicklime(number)?.free_share` で割って実際の生石灰 kg を求め、`raw:quicklime` と `quicklime` 輸送に計上する **[中核準拠]**。

## 3. 古いセーブの互換性

基準コミット `bc4610c`（変更前の `main`）の一時作業ツリーで初期セーブ 2 本と基準後のセーブを作り、今回の版で読み込んで同じ入力で日を進めた結果を比較した。

1. **獣脂 60 % の石けん工場を含むセーブ（`save1`、仕込み途中から 6 日進行）**：
   - 読み込み→即保存（`2,680,384` bytes）：基準版と 100 % バイト一致。
   - 6 日進行後（`2,688,526` bytes vs `2,688,526` bytes）：基準版と **100 % バイト一致**（差分 0 件）。`World::conservation_audit`・`RegionalIndustry::works_audit` ともに保存成立。
2. **ヤシ油 100 % の石けん工場を含むセーブ（`save2`、天日塩・乾燥なしの製塩所、仕込み途中から 8 日進行）**：
   - 読み込み→即保存（`2,676,558` bytes）：基準版と 100 % バイト一致。
   - 仕込み 1 回目（基準版で仕込み済みの途中分、day 109 完了）は基準版と同一の値（`soap_kg = 1593.701 kg`, `active_fraction = 0.2739`, `glycerin = None`）で完了。
   - 今回の版で新しく始まった仕込み 2・3 回目（day 110 開始・day 114 開始）から追加の塩を引いて塩析する（`soapworks_salt_kg` が 1 仕込み `151.479 kg` → `217.352 kg`、石けんは廃液分離により `1612.184 kg / 活性分 27.54 %` → `778.077 kg / 56.49 %` に変わり、粗グリセリン `56.641 kg`（純グリセロール `45.307 kg`）・回収塩 `89.536 kg`・回収石炭 `110.034 kg` 等を取得）。
   - JSON 全体の差分は第 1 地域（`regions[0]`）と第 3 地域（`regions[2]`）で 0 件、第 2 地域（`regions[1]`）のヤシ油石けん釜・塩倉庫・回収グリセリン・石炭消費と資金・川への排出の下流にのみ限られた。`conservation_audit`・`works_audit` ともに保存成立。

## 4. 確かめたこと（最終確認）

以下の試験・検査はすべて最後のコード変更後に実行して通過を確認した（`tools/` と触ったクレートの範囲のみ、disk ルール遵守）。

- `cargo fmt --all -- --check`：通過。
- `cargo clippy --workspace --all-targets -- -D warnings`：通過（警告 0 件）。
- `cargo test -p chemifacta-core --lib --test all`：
  - 単体：10 passed, 0 failed, 0 ignored
  - 統合：397 passed, 0 failed, 13 ignored（既存の `#[ignore]` レポート系・溶鉱炉系）
  - FAT1f 追加試験 `fat1d_works::coconut_only_batch_with_impure_quicklime_grains_when_extra_salt_is_added` 通過。
- `cargo test -p chemifacta-economy --lib --test all`：
  - 単体：43 passed, 0 failed, 0 ignored
  - 統合：190 passed, 0 failed, 0 ignored
  - FAT1f 追加試験 `fat1e_recovery::coconut_only_grains_with_extra_salt_and_flags_when_short` 通過。
- `cargo test -p chemifacta-planet --lib --test all`：
  - 単体：1 passed, 0 failed, 0 ignored
  - 統合：142 passed, 0 failed, 0 ignored
  - 追加試験 `fat1d_soapworks::fat1f_coconut_only_works_and_location_comparison_grain_and_recover_glycerin`・`elec2d_works::location_study_weighs_quicklime_by_free_cao_matching_works_day`・`acid2d2_ammsulfate::ammonium_sulfate_comparison_weighs_quicklime_by_free_cao_matching_works_day` 通過。
- `cargo test -p chemifacta-godot --lib`：155 passed, 0 failed, 4 ignored（`works.rs` の `"salt_short"` 検証を含む）。
- `python3 tools/check-ui-text.py`：`UI TEXT PASS: 4446 keys; 0 uncatalogued Japanese literals; 302 documented non-UI exceptions`。
- `python3 tools/check-ledger.py`：`LEDGER PASS: 1778 names, 2305 records, 285 bindings, 957 properties, 81 sources`。
- `./tools/test-godot.sh --only check-ui-text,text,w3,location,elec2d,acid2d2,hp1d`：
  - `check-ui-text`：通過
  - `text`：`T1 TEXT PASS: 4446 messages, import fidelity, fallback and locale changes`
  - `location`：`M12UI PASS 805 checks`
  - `w3`：`W3 PASS / 646 checks`（`fat1f_coconut_salting()` を含む）
  - `acid2d2`：`CHECKER ACID2D2 checks=189 failures=0` / `ACID2D2 PASS`
  - `elec2d`：`CHECKER ELEC2D checks=266 failures=0` / `ELEC2D PASS`
  - `hp1d`：`CHECKER HP1D checks=292 failures=0` / `HP1D PASS`
