# FERM3S 膠と保存食の画面

中核は [docs/core/FERM3.md](../core/FERM3.md)、鍵の一覧は [FERM3.md](FERM3.md) 5 章。文言は `docs/design/ferm2-pharma-food.md` の末尾「FERM3 の画面の文言」のとおり。

## 1. 作ったもの

| 場所 | 内容 |
|---|---|
| 化学の実験の画面 | 「膠と保存食」のタブ。皮と骨の下ごしらえ、骨の脱灰、煮出し、仕上げ、デンプン、漬け込み、試験。研究ノートと保存（`provisions_bench_json`）に対応 |
| 工場 | 膠とゼラチンの工場、保存食の工場を建設フォーム・工場の一覧・地図に追加。肉は塩漬けだけを選べる |
| 地図の記号 | **♨ 膠とゼラチンの工場**、**⌂ 保存食の工場**（どちらも凡例で未使用。♨ は本文のフォント、⌂ は等幅のフォントにある） |
| 倉庫の欄 | 「獣の皮・骨・肉の注文」（`set_animal_order_in` を追加）、市場 4 つ（膠、食用ゼラチン、デンプン、保存食） |
| 保存される原文 | 研究の方法 7 つと帳簿の行 `LEDGER_ANIMAL_SUPPLIES` を設計の文に差し替え、`saved_text.gd` に登録 |

真値は先に出さない。ゼラチンの等級はゼリー強さと灰分の両方を調べた後、日持ちの判定は塩分・水分活性・酸度のどれかを調べた後にだけ出る。

## 2. 決まっていない文（TODO のまま）

| 鍵 | 仮の内容 |
|---|---|
| `adv_panel.input.pv_solids` | 固形分 %s % |
| `adv_panel.input.pv_fineness` | すりおろしの細かさ |
| `adv_panel.input.pv_thickness` | 切り身の厚さ %s mm（設計の「板の厚さ」は漬け込みの入力に合わないため） |
| `adv_panel.refusal.pv_below_plate_standard` | 写真用の基準に届かないときの断り |
| `adv_panel.refusal.pv_same_lot` | 同じ煮汁どうしを合わせたときの断り |
| `works.ferm3.error.off_specification` | 規格に合わない 4 品の販売の断り（既存の文は「医薬としては」で合わない） |

既存の文を流用した所：工場の量の欄は「1 日に扱う原料 %s kg」、市場の見出しは品の名前だけ（NUC1S と同じ形）、原料の注文の値段・上限・結果の行は作物の注文と同じ。

## 3. 見つけたこと（直していない）

1. **膠の工場の止まった理由が誤ることがある。** 倉庫に皮のくずが約 2.2 t あっても、石炭の届かない地域では「獣皮のくずが届いていません。」（`NoHidePieces`）になる。惑星の層の一時の試験で再現した。推定の原因は `ferm2_run` の二分探索で、最後に試した小さい量の失敗が理由になること（`regional/works/ferm2.rs`）。経済クレートの動きと保存される理由が変わるので、この作業では直していない。
2. 写真用として包んだゼラチンは膠と保存食の実験台に残る。写真の実験台は別のセッションなので、画面からは乳剤に使えない。
3. 見た目（後でまとめて直す一覧へ）：同じ地点の 2 つの工場は地図の記号が重なる。

## 4. 画面の写し

`tools/capture-ferm3s.sh`（1280×720）。

| 画面 | 写し |
|---|---|
| 膠と保存食のタブ | ![](../godot/ferm3s-bench.png) |
| ゼラチンの試験と等級 | ![](../godot/ferm3s-gelatin.png) |
| 塩漬けと日持ち | ![](../godot/ferm3s-curing.png) |
| 膠の工場の建設 | ![](../godot/ferm3s-form-glue.png) |
| 保存食の工場の建設 | ![](../godot/ferm3s-form-preserving.png) |
| 膠の工場の詳細 | ![](../godot/ferm3s-details-glue.png) |
| 保存食の工場の詳細 | ![](../godot/ferm3s-details-preserving.png) |
| 原料の注文 | ![](../godot/ferm3s-orders.png) |
| 市場 | ![](../godot/ferm3s-markets.png) |

## 5. 検証

- Rust：`chemifacta-godot` の単体試験 197 件、`chemifacta-economy` の単体試験 45 件、`chemifacta-research` と `chemifacta-planet` の `ferm3_` 各 4 件。`cargo clippy --workspace --all-targets -- -D warnings`、`cargo fmt --all -- --check`、`python3 tools/check-ui-text.py`。
- Godot：新しいスイート `ferm3s`（523 項目）、`w3`、`txt2`、`ferm2s`、`ferm13w`、`adv1s`。`w3` の施設の一覧と `txt2` の凡例の数（53 → 55）は、2 工場の分を足した。
- 全体の確認（`tools/test-rust.sh`、Godot の全スイート）はしていない。

### 古いセーブ（基準 `e9f6c78`）

| 対象 | 結果 |
|---|---|
| 獣の原料の注文がない惑星のセーブ（作物の注文と前処理所）。読み込み直後と 5 日後 | バイト一致 |
| 膠と保存食の実験台の記録（再現） | バイト一致 |
| 研究ノートの記録（方法が仮の原文 `TODO(FERM3-screens) …` のもの）の読み込み | バイト一致 |
| 獣の原料の注文がある惑星のセーブ | **そのままでは読み込めない**（`saved economy state differs from deterministic replay`）。帳簿の行を新しい原文に置き換えると読み込め、5 日後の違いはその原文だけ |

最後の行は帳簿の原文を差し替えたためで、基準の版のゲームには獣の原料を注文する呼び出しがなかったので、プレイヤーのセーブには入らない（Rust の試験からだけ作れる）。互換の処理は足していない。
