# GEO1d-5 — 磁器の窯：素地を焼く工業の窯、磁器の値段と需要

実施日：2026-12-11。基準：このブランチ（GEO1d を取り込み済み、main を `126877ab` で取り込み）。前提：[GEO1d](GEO1d.md)、[CER1d](CER1d.md)

## 1. 作ったもの

| 項目 | 内容 |
|---|---|
| 窯の種類 | `WorksKind::PorcelainKiln`（`porcelain_kiln`）。ガラス窯・石灰窯（CER1d）と同じ「工業の窯の型」。素地の焼成の模型（`core::porcelain::fire`）をそのまま使う |
| 入力（プレイヤーが決める） | 素地 1 t あたりのカオリン・川砂・ペグマタイトの鉱石の量（t）、窯の温度 1000–1500 ℃（既定 1300）、保持の時間 1–24 時間（既定 8）、燃料（石炭・木炭・薪） |
| 原料 | 川砂とペグマタイトの鉱石は倉庫から（砂は他の地域から船で運べる。ペグマタイトの鉱石も運べるよう貨物に足した）。**カオリンは粘土の鉱山が無いので商人から買う**（錫の製錬所と同じ型：商人の代金＋運賃、道が無ければ `no_kaolin` で止まる） |
| 燃料 | CER1d の熱の収支：`燃料 ×（燃焼熱 − 煙道ガスの顕熱）= 工程の熱 + 窯の壁からの損失 × 1 日`。工程の熱はカオリナイトの脱水（水酸基）・方解石の分解・遊離水の蒸発・昇温（`core::kiln::porcelain_day`）。熱が足りない日は壁の損失を先に払う（既存の `KilnHeat::charge_share`） |
| 製品 | 磁器（倉庫の品目 `porcelain`）。**吸水率の等級**で品位が決まる（5 章）。生焼け（Raw）・崩れた（Slumped）素地の日は何も取らずに止まる（`not_firing`） |
| 市場 | 磁器の市場（`Ware::Porcelain`、`data/economy/porcelain-market.toml`）。最初の磁器窯を建てた日に在来の窯元と共に始まる。売り方・需要はガラス・石灰と同じ型（重さで売り、数量で価格が下がる。運賃を計上） |
| 画面 | 施設を建てる欄に「磁器窯」、設定（素地・温度・保持・燃料の変更は翌日から）、日の記録（磁器の量・燃料・吸水率と等級・カオリン代）、地図の印、倉庫の売る操作、市場の欄 |

## 2. 設計の決め

- **窯の温度・保持はプレイヤーが決める。** 研究済みフラグでは変えない。素地・温度が同じなら結果は同じ（決定論）。
- **窯の壁の損失**：石灰窯の較正（NBS T16 の一点）を、素地の t/日の 2/3 乗と窯の温度で換算する [暫定]。窯道具（匣鉢・棚板）を温める熱は数えていない。**燃料は下限**。
- **融ける熱は数えていない**（液相の融解熱）。白雲母の水酸基の熱も数えていない [簡略化]。
- **品位の係数**（吸水率の等級、`[暫定]`）：非透水 1.0、ガラス質 0.75、半ガラス質 0.45、非ガラス質 0.25、焼き過ぎで膨れた 0.15。境界は `core::porcelain` の `class_limits_percent`。
- **在来の窯元**：基準値 P0 = 8.0 銀/kg、D0 = 0.5 kg/人/年、価格の弾力 ε = 0.5、在来の帯の容量 2 D0、費用 0.65–1.35 P0（ガラス・石灰と同じ形）。
- 原料の値段：カオリン 1.2 銀/kg。**どちらも出典の頁を読めていない推算** [暫定]（磁器 P0 は原料費の約 6 倍の丸め）。

## 3. データと台帳（ECON）

- `data/ceramics/kilns.toml` に `[porcelain]`（温度・保持の範囲、煙道ガス温度 400 ℃、壁の指数 2/3）。
- `data/economy/works.toml` に `[porcelain_kiln]`（1 人 1 日 0.2 t、設備費 60000 銀/（t/日）[暫定]）と `[porcelain]`（部品の上限 2000 kg/t）。
- `data/economy/ceramic-raw-markets.toml` に `[kaolin]`、`data/economy/porcelain-market.toml`（新）。
- `data/economy/price-eras.toml`：行 `kaolin`・`porcelain` を足した（区分 provisional、`method = 'pending'`、`applied = false`、理由と保留を記入）。`price-origin.toml` に磁器（`provisional`）。`python3 tools/check-ledger.py` は通る。

## 4. 古いセーブ

新しい欄（`Works.porcelain`、`WareMarkets` の `porcelain`、`porcelain_grades`、`KilnRecord` の新しい欄）はすべて「無ければ書き出さない」。磁器窯が無い世界のセーブはバイト列が変わらない。

## 5. 確かめたこと

| 項目 | 結果 |
|---|---|
| 熱の収支 | `core/tests/all/geo1d5_kiln.rs`：燃料×正味の熱＝工程の熱＋壁の損失、壁の損失の換算（大きい窯は総量が大きく t あたりは小さい、高温ほど大きい）、工程の熱はカオリナイト 1 mol あたり 130–260 kJ、範囲外の窯の温度・保持は拒む |
| 窯の 1 日（planet） | `planet/tests/all/geo1d5_porcelain_kiln.rs`：素地 500 kg → 磁器 468 kg（1300 ℃・8 時間、吸水率 0.00 %、非透水）、石炭 0.71 t/磁器 t、商人のカオリン代 270 銀。倉庫の磁器＝等級の合計（差 1e-9 以内）。売ると倉庫が空になる。**要素の保存・倉庫の収支（`works_audit`）は毎日つり合う**。保存→読み込み→翌日が一致（決定論）。1200 ℃・2 時間は吸水率 0.60 %、1350 ℃・12 時間は 0.00 %（高温・長時間ほど下がる）。範囲外の入力・窯の形の欠けは見積りで拒む。砂が無ければ `no_sand` |
| 経済 | `economy` の lib・統合試験すべて（49＋343）。ECON の台帳の試験を含む |
| 古いセーブ | 基準 `126877ab`（main を取り込んだ時点、磁器窯が無い版）の一時の作業ツリーを `/dev/shm` に作り、種 8141・地域 2・3 を調査し開設し、地域 2 に石灰窯を建てて採掘、2 日目と 27 日目を保存。今の版で 2 日目のセーブを読み、**往復でバイト一致**、25 日進めて**基準の 27 日目のセーブと完全に一致（2,754,595 バイト）**。一時の作業ツリー・target は消した |
| 画面・文 | `python3 tools/check-ui-text.py`（PASS）、Godot `w3`（PASS、651 の確認。磁器窯の理由の文・形の既定を足した）・`w2`（PASS）、godot クレートの views の試験（`geo1d5_porcelain_kiln_views_are_numbers_and_codes`） |

**今の試験で落ちるもの（この作業の前から落ちる。基準 `126877ab` でも同じに落ちるのを確かめた）**：`planet` の `adv1f_deposits::a_planet_whose_slots_predate_the_new_ores_still_validates`（「slot resources differ from the generation rule」）、`godot` の `economy_session::tests::pre_w2_document_is_unchanged_and_migrates_to_a_one_region_planet`。どちらも GEO1d の長石の資源の追加に由来すると思われる。この作業では直していない。他は planet の統合試験 248 件・godot の lib 208 件・economy すべて・core の窯と磁器の試験が通る。clippy（`-D warnings`）・fmt は通る。

## 6. 画面の文（すべて「（仮）」、最後にまとめて確定する）

`works.name.porcelain_kiln`、`works.porcelain.*`（rate・kaolin・sand・feldspar_ore・kiln_c・hold・ware・fuel_line・grade_line・kaolin_cost・grade_name.*・note_firing・grade）、`works.reason.{no_feldspar_ore,no_kaolin,not_firing}`、`works.item.porcelain`、`regional_inventory.porcelain_market.incumbents_title`、`RUST_PLANET_CARGO_{PEGMATITE_ORE,PORCELAIN}`、`works.legend` の末尾「⬡ 磁器窯（仮）」。

## 7. 残り

- **立地の比較**（`planet/src/kiln_site.rs` の磁器版）は作っていない。ガラス窯・石灰窯の比較に並べる形で後の段階に回す。
- **カオリンと磁器の値段の出典**：頁で読んだ史料が無い（検索の要約のみ）。台帳は `pending`。出典を読めたら `price-eras.toml` の行を埋め、`applied = true` にする。
- **窯道具の熱・融ける熱**を数えていない（燃料は下限）。
- 粘土の鉱山（カオリンを自前で掘る）は無い。商人から買うのみ。
- **デザインの調整に回すもの**：磁器窯の地図の印（⬡）がフォントに無い場合の代替、設定欄の幅。
