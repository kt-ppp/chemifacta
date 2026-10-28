> Godot統合・公開境界・全体保存・最終検証は[全体報告](../godot/S.md)を参照。初期の有限試料数lab_sample_count=10も暫定設定へ収録した。

# S1 / S2 経済ドメイン実装

`chemifacta-economy` は Godot に依存しない資金・帳簿・日付・任意の特別発注の層。仕様は `docs/design/sandbox.md` に従い、化学法則・研究状態・既存の検査実装は変更しない。

## 設定と境界

- `data/economy/config.toml`：開始資金 8,000 銀、設備1基あたり日額5銀、調査100銀、市場価格、原料・試薬価格、30日単位の月、標準市場輸送1日。すべて暫定のゲーム設定であり、現実の価格や科学データではない。
- `data/economy/orders.toml`：初期発注の文言を設計書のまま収録。`salt` は NaCl 97%以上・50 g以上・受注から60日・1,200銀、`soda_ash` は Na2CO3 95%以上・200 kg以上・180日・14,000銀。
- 第1日から開始。開始資金は残高の初期値で、収入として帳簿に重複計上しない。
- 金額は整数の銀。費用は正の計算結果を切り上げ、販売額は切り捨てる。価格未設定、非有限・負数・ゼロの購入量、資金不足は状態を変更せずエラーにする。残高と生涯収入・支出を `i64::MAX` 以下に制限し、表示用の符号付き集計もオーバーフローさせない。
- 建設費は `Dimensions::equipment_cost(&ProcessModel)` を直接使用し、別の価格式や倍率を導入しない。初期無償設備の配置・研究室・区画の保有は呼出側が扱う。
- 運転原料は kg、試薬は mol 単位。試薬の式は構成式の同一性で比較する。未登録の試薬を無料にはせず `UnknownPrice` を返す。地域ごとの市場価格差の採用・供給在庫は呼出側の責務で、設定値または明示的な費用で渡す。

## 公開API

すべての変更メソッドは `Result<..., EconomyError>` を返す。

```rust
Economy::new(seed: u64) -> Result<Economy, EconomyError>
Economy::with_config(seed, EconomyConfig, Vec<OrderDefinition>) -> Result<Economy, EconomyError>
player_view(&self) -> EconomyView
accept_order(&mut self, id: &str) -> Result<OrderView, EconomyError>
decline_order(&mut self, id: &str) -> Result<OrderView, EconomyError>
submit_order(&mut self, id: &str, material: &Vessel) -> Result<OrderSubmissionReport, EconomyError>
advance_day(&mut self, equipment_count: u64) -> Result<DayReport, EconomyError>
expense(&mut self, category: LedgerCategory, amount: u64, description: &str) -> Result<LedgerEntry, EconomyError>
credit(&mut self, category: LedgerCategory, amount: u64, description: &str) -> Result<LedgerEntry, EconomyError>
construction_quote(&self, &Dimensions, &ProcessModel) -> Result<u64, EconomyError>
charge_construction(&mut self, &Dimensions, &ProcessModel, description: &str) -> Result<LedgerEntry, EconomyError>
charge_operating(&mut self, item: &str, kg: f64) -> Result<LedgerEntry, EconomyError>
charge_reagent(&mut self, formula: &str, mol: f64) -> Result<LedgerEntry, EconomyError>
charge_survey(&mut self) -> Result<LedgerEntry, EconomyError>
market_quote(&self, component: &str, material: &Vessel) -> Result<MarketQuote, EconomyError>
sell_to_market(&mut self, component: &str, material: &Vessel) -> Result<MarketSaleReport, EconomyError>
sell_to_market_with_transport_days(&mut self, component: &str, material: &Vessel, days: u64) -> Result<MarketSaleReport, EconomyError>
validate(&self) -> Result<(), EconomyError>
```

`LedgerCategory` は `Sale / OrderReward / Construction / FuelAndRawMaterial / Labor / Reagent / Survey`。表示名は `label()` から「販売」「発注報酬」「建設」「燃料・原料」「人件費」「試薬」「調査」を取得できる。収入2項目と支出5項目を逆向きに記帳する操作は拒否する。

`EconomyView` のフィールドは `day:u64, funds:u64, today_net:i64, month:LedgerTotals, ledger:Vec<LedgerEntry>, orders:Vec<OrderView>, provisional_note:String`。

`LedgerEntry` は `day:u64, category:LedgerCategory, description:String, amount:i64, balance:u64`。`LedgerTotals` は `income:u64, expenses:u64, net:i64`。月は第1〜30日、第31〜60日…で集計する。

`OrderView` は `id, title, client, request, component, quality_condition, quantity_condition:String`、`minimum_mass_fraction, minimum_mass_kg:f64`、`deadline_days, reward:u64`、`state:OrderState`、`accepted_day, deadline_day, remaining_days:Option<u64>`、`inspections:Vec<InspectionReport>`。

`OrderSubmissionReport` は `order_id:String, inspection:InspectionReport, consume_submission:bool, credited_funds:u64, total_funds:u64`。`MarketQuote` は `component:String, mass_kg:InspectionValue, purity:InspectionValue, quality_coefficient:f64, base_price_per_kg:f64, amount:u64, transport_days:u64`。`MarketSaleReport` は `quote:MarketQuote, consume_submission:bool, credited_funds:u64, total_funds:u64, settlement_day:u64`。

`DayReport` は `day:u64, labor_cost:u64, labor_paid:bool, total_funds:u64, expired_orders:Vec<String>`。

## 発注と現物消費

`Offered → Accepted → Delivered / Expired` と `Offered → Declined` を許可する。受注前は期限が進まず、辞退は募集中のみ可能。受注日の `day + deadline_days` を最終納品可能日とし、その次の日に期限切れにする。期限切れの違約金・評判・ゲームオーバーはない。

`submit_order` は `chemifacta-challenge::ChallengeSession::submit` をそのまま使用する。NaCl は M6 の乾燥物基準の分析換算規約、Na2CO3 は同クレートの既存 `AssayModel::DirectSolid`。後者は既知の固体を対象にしたゲーム上の簡略化で、実際のソーダ灰分析法の完全再現とは扱わない。測定の不確かさ・商人の所見・不合格理由は既存の公開検査結果を返す。`nacl_mass_fraction` と不合格理由の既存名は M6 互換であり、`component` が Na2CO3 の場合も要求対象の推定純度を表す。

合格時は経済側が一度だけ報酬を入金し、`consume_submission=true` を返す。既存検査セッション自身の報酬設定は全段階ゼロとし、報酬を二重計上しない。実際の入金額・残高は外側の `OrderSubmissionReport.credited_funds / total_funds` を使う。不合格時は消費せず、期限内なら再検査できる。非乾燥物・空試料・不正量は既存検査と同様エラーで、乱数と履歴も進まない。

**呼出側は、合格時に提出ロット全量を倉庫・容器から消費し、経済状態と現物状態を一緒に保存する必要がある。** 最低数量だけを無断で切り出すAPIではない。余剰を保有したい場合は、呼出側があらかじめ独立した納品ロットを分取してから渡す。同じロットを別発注・販売にも再利用することは、呼出側が防ぐ。原子的な統合には経済と在庫を複製して操作し、両方が成功してから両状態を反映する。

## 日次と市場

`advance_day(equipment_count)` は第N日からN+1日へ進め、新しい日付で到着した市場販売代金を記帳した後、人件費を支払い、期限切れを更新する。資金不足では日付を止めず、人件費の全額を支払わず `labor_paid=false` と必要額を返す。借金や部分徴収を作らない。**呼出側はこの結果から設備運転を停止・保留し、未払いのまま無償で工場を動かさないこと。** 経済層自体は生産・物流・在庫を所有しないため、それらは既存の世界シミュレーションで同じ日次更新に接続する。

市場の品質係数は `clamp(依頼主の測定純度, 0, 1)`。販売額は `floor(基準価格 × 非負の測定乾燥量kg × 品質係数)`。未測定の真の組成は価格計算用DTOに含めない。同一シード・日付・入力で見積もりを再現し、見積もりだけでは状態や乱数を進めない。

`sell_to_market` はロット全量の消費を指示し、輸送日数後の売上をバックエンドに保存する。`advance_day` が到着日になった時点で一度だけ入金し、輸送0日の設定では即時入金。輸送中売上の入金余地を予約し、別の入金で将来の到着処理がオーバーフローすることも防ぐ。売却額0銀になるロットは消費せず拒否する。

外側が既存の実在する輸送経路・車両・倉庫を用いて配送する場合は、`sell_to_market_with_transport_days(component, material, days)` に実ルートの所要日数を渡す。所要日数は操作履歴に保存され、経済側の入金と実際の到着を同期できる。外側で入金まで管理する別実装では、`market_quote` で見積もり、その輸送到着時に `credit(LedgerCategory::Sale, quote.amount, description)` を一度だけ実行してもよい。この場合販売APIは併用しない。

## 保存・決定論・公開境界

`Economy` の serde は保存専用。設定、シード、日付、残高、帳簿、発注、検査の内部在庫、輸送中売上、実行したコマンドを含む。デシリアライズ時は設定の検証と、全成功コマンドの決定論的な再実行を行い、保存状態との完全一致を確認する。不正残高、改変された帳簿、期日、状態、検査、乱数、予約売上を拒否する。改ざん対策ではなく整合性検証である。

UIへ返すのは `player_view()` と各公開レポートのみ。内部セッション、提出在庫、Ca/Mg/K/SO4などの成分分析内訳、シード、乱数状態、操作履歴は含めない。JSONで保存する場合、既存検査クレートと同様に `serde_json` の `float_roundtrip` を有効にする。

新規発注生成はシードと最終更新日を保存する拡張の土台のみ。設計済みの2件以外の発注文言・条件・生成頻度を追加していない。

## 検証と作業結果

- 成功：`cargo test -p chemifacta-economy`。統合テスト23件成功、失敗0件。開始状態と初期発注文言、帳簿合計と月替わり、資金不足の原子性、日次人件費と期限、M7設備費、試薬と原料費、M6と一致するNaCl検査、Na2CO3 DirectSolid、報酬の一回性、納品消費契約、市場価格と輸送後払い、入金上限予約、決定論、保存復元と改変拒否、公開DTOの非漏洩、生成フレームワークを検証。
- 成功：`cargo clippy -p chemifacta-economy --all-targets -- -D warnings`。
- 成功：`cargo fmt -p chemifacta-economy -- --check`。
- 実行環境では `cargo` が標準PATHにないため、上記は `/home/ktppp/.cargo/bin/cargo` を使用した。
- Godot実行・UI・ネイティブ連携・現物消費・保存の統合検証も完了。詳細と最終数は[Godot全体報告](../godot/S.md)を参照。
- 変更ファイル：ルート `Cargo.toml / Cargo.lock`、`crates/chemifacta-economy/Cargo.toml`、`src/lib.rs / src/config.rs`、`tests/economy.rs`、`data/economy/config.toml / orders.toml`、本書。
- 画像・外部アセット：追加なし。新規外部依存なし。
- Godot側で納品・売却ロットの実消費、経済の原子的な保存、人件費不足日の運転保留、実輸送日数との同期を実装した。新規発注の実生成は今回の指定どおりシードを保存する土台のみ。
