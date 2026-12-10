# ECON4e 値段の画面

方針の文言は `docs/design/econ3-price-eras.md` 末尾「ECON4e の画面の文言」。区分：[簡略化] ゲーム上の省略。

## 1. 作ったもの
- 中核：`Economy::new_method_view(region)`（`econ4e.rs`）。新しい方法の能力 M（H2SO4・Na2CO3・caustic_soda）、品ごとの値段の出どころ、毎日計算する品の一覧。新しい方法のないセーブでは None。鍵と数だけを返す。
- データ：`data/economy/price-origin.toml`（品 → 台帳の行 → 出どころ）。出どころは台帳（price-eras.toml）の区分から一つの規則で決める [簡略化]：暫定＝class が provisional か method が wage_parity・pending／見積もり＝class が estimate か method が cost_formula・feed_cost・cost_model・ratio_parent か tier 3 で史料でない／史料＝残り。試験 `econ4e::every_origin_is_what_the_ledger_rule_gives` が台帳から計算し直す。
- Godot の接続：地域の状態に `new_methods`（新しい始まりのみ）と `merchant_limits`（年の上限のある表のみ。`code`・`cap_kg`・`left_kg`）。
- 画面（`regional_inventory.gd`）：各市場の「在来の生産者」行の下に出どころ・毎日計算の行・値が下がった理由（M > 0）、市場の下の注の後ろに新しい注、商人の年の上限と残り（品名の行＋文）。
- 立地の比較（`location_study.gd`）：アルミニウムに `own_kg_per_year` の行（品名＋文）。空（古い表）なら出さない。
- 文は設計の文書のとおり（`game/text/ja.csv` の `regional_inventory.market.*`、`location_study.aluminium.own_kg_per_year`）。

## 2. 古いセーブ
- `new_methods` がなければ出どころ・注・下がった理由の行は作らない。`merchant_limits` は年の上限のない表（版 2 より前）では出ない。
- バイト一致：基準 93e01353 を /dev/shm に写して例 `econ4d_oldsave` で a・b・c の保存を作り、今の版で読み込んで 20 日進めた。3 通りとも読み込み直後・20 日後が一致（824,366／828,086／826,090 バイト）。この段階はセーブの形も動きも変えない（読み出しの追加のみ）。一時の写しは消した。

## 3. 確かめたこと
- `cargo test -p chemifacta-economy --test all econ4e::`（2 件）、clippy（economy・godot、`-D warnings`）、fmt、`python3 tools/check-ui-text.py`：通った。
- Godot：econ2b2（92 件。新しい始まりで行がある、空の読み出しで行がない、下がった行・売り切れ行を含む）、nuc1s（698）、w3（647）、txt2（375）：通った。
- 画面の写し：この環境は headless のため撮っていない。`econ2b2` の文言の確認（上記）で代える。**未確認：実際の描画の見た目**。

## 4. 画面の文（確定済みの文の置き場所と、組み合わせ）
| 場所 | 文 |
|---|---|
| 市場の下の注（era の注の後ろ） | 硫酸・炭酸ソーダ・苛性ソーダは、新しい方法でつくった品が都市に出回るほど安くなります。… |
| 生産者行の下 | 出どころ：史料／原料と手間からの見積もり／暫定。毎日計算する品（さらし粉・レーヨン）は「原料の薬品のその日の値段から計算しています。」 |
| 硫酸・炭酸ソーダ・苛性ソーダ（M > 0） | この都市には、新しい方法でつくった品が毎日およそ %s kg 出回っています。 |
| 商人の年の上限 | 品名の行の下に「商人から今年買える残り %s kg（1 年に %s kg まで）」／「今年の分は売り切れました。」 |
| 立地の比較（アルミニウム） | 「<品名> 商人の上限を超える分（自分で作る）%s kg/年」 |

## 5. コーディネーターへ（決めてほしいこと）
- 商人の年の上限の行には見出しがなく、品名の行（アルミナ・氷晶石…）の下に文が続く。見出しの文・置き場所は未決（TODO ではなく文を作っていない）。
- 立地の比較の行は「品名＋空白＋文」で組んだ（文に品名がないため）。
- 出どころを出す市場は、生産者行のある市場のうち価格台帳に載る品。肥料・石けん・染料などの一部の市場で行が出ない所は、台帳の対応づけを足せば出る（見た目の調整の対象外とした）。
