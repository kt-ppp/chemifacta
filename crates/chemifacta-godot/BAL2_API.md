# BAL2 の画面・保存・接続

2026-10-29。価格・能力の出典と採算は親ワーカーの BAL2 報告を参照する。

## 保存の識別

- ディスク包装と圧縮前の本文をともに **schema 4** とし、本文に
  `economic_revision: "BAL2"` を保存する。
- 包装は従来どおり Zstd / Base64 / 展開長 / SHA-256。Rust の各 JSON は文字列のまま扱い、
  Godot の浮動小数点 JSON へ再解釈しない。128 MiB 上限・一時ファイル rename・全候補検証後の確定を維持する。
- 旧価格の全体保存（schema 1/2/3）や異なる経済識別子は、セッション復元前に
  **「この保存データは、このバージョンでは開けません。」**で拒否する。
  拒否時は実験・ノート・施設・経済・地域・保留時間を変更しない。
- 経済と地域の保存を持たない旧 schema 1 の研究ノートのみ、科学データの移行を維持する。
  この場合は現在の設定で新しい経済を明示的に開始する。
- `EconomySession` adapter の構造版 1/2 は変更しない。保存に内包する経済・地域ドメインの
  版検証は各 Rust ドメインが行う。adapter の構造版 1 を検証する fixture も現行経済を使い、旧価格の許容を意味しない。

## 公開接続

- `quote_factory_scaled(world, candidate, method, recovery, capacity_factor)` と
  `build_factory_scaled(...)` を追加。既存の `quote_factory` / `build_factory` は倍率 1 の互換 wrapper。
  `SandboxWorkspace` の両メソッドは省略可能な第4引数に倍率を取る。
- 倍率は `0.1 / 0.25 / 0.5 / 1`。建設確認の選択欄から Rust の見積を更新し、
  同じ倍率を建設へ渡す。見積 DTO は `size / equipment_count / capacity_factor`、
  工場 DTO は `size / capacity_factor` を持つ。能力・価格・物質・費用は地域ドメインから取得する。
- `quote_equipment_change(before_json, after_json)` は読取専用で `amount` を返す。
  実課金と同じ寸法費合計の差を `Economy::construction_cost` で較正・整数化する。
- 状態 DTO の `labor_per_equipment_day` は実際の `Economy::labor_quote(1)`。
  立地比較の初期 NH3 単価は `Costs::bundled()` を使い、画面も返却された `options` から初期化する。
- 金額は既存 `sandbox_bar.gd` の共通表示を拡張して3桁区切りにする。
  小数の費用は符号・小数桁を保ち、売却確認・売却結果・建設確認・グラフ・説明・不足資金表示も統一する。

## 検証の観点

Godot 受入は設定値/APIを使って発注1・借入・規模選択・工場生産・発注2・実市場輸送を確認する。
整数銀で小ロットの販売見積がゼロになる場合は、実際の日次生産を積んで正の見積になるまで待つ。
保存の byte 一致 replay、単一湖所有、環境の無工場対照、輸送中復元、延滞表示、旧保存拒否の原子性を維持する。

## 検証結果・画面

- `cargo test -p chemifacta-godot --locked --lib`: 35件成功。
- `tools/test-godot.sh`: 全スイートの PASS を確認、`SCRIPT ERROR / ERROR / FAIL` は0件。
  ノート530件・立地530件・サンドボックス211件・M14統合118件を含む。
- `capture_m14.gd`: 520チェック成功。借入→0.25倍工場→実生産→発注2の経路を撮影。
  1280×720の表示領域と、工場・倉庫・水/空気/処分場・納品・延滞も検証した。
- 0.25倍工場の全体保存は **3,557,526 bytes**、5 MBの目標内。
- `git diff --check` 成功。workspace全体・Clippy・性能計測は親ワーカーの担当。

変更画面の確認用画像（プロジェクトの実画面。画像生成・外部素材追加なし）:

- [建設確認と規模選択](screenshots/bal2/m14-construction-confirmation.png)
- [長期借入の確認](screenshots/bal2/m14-loan-confirmation.png)
- [延滞と帳簿の金額](screenshots/bal2/m14-loan-arrears.png)
- [発注2の納品結果](screenshots/bal2/m14-delivery-result.png)

全9枚と詳細ログは作業環境の `/tmp/chemifacta-bal2-ui-captures/`、
`/tmp/bal2-godot-all.log`、`/tmp/bal2-capture.log` にも残す。
旧科学データ移行fixtureと小ロット価格丸めの受入修正後に、上記の最終全スイートを実行した。
価格・物性・化学モデルの目標合わせ、git commitは行っていない。
