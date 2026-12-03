# MET3a-2.3 — 鉛の反射炉の燃料（史料の比の石炭）

作った日：2026-12-04。基準：`docs/design/met3-lead-silver.md` 末尾「MET3a-2.3」、MET3a-2.md 5 章（反射炉は燃料を使っていない）。上流のクレートには日本語の文字列を置かず、鍵だけを返す。画面の文言は作っていない（TODO）。

## 1. 史料（頁の画像で確かめた）
Hofman, *Metallurgy of Lead*（1918、archive.org `metallurgylead01hofmgoog`）**p. 92（leaf 112 の頁画像を読んだ）**：「The consumption of fuel was 4,600 lb., or 46 per cent. of the ore charged, and of lime 100 lb., or 1 per cent.」。シレジアの小さな反射炉の 1865 年の 1 年の例（鉱石 10,000 lb → 粗鉛 6,384 lb、Pb 87.49 %・Ag 99.9156 %）。OCR の数字（46 %、1 %、4,600 lb）は画像と一致した。粉じん 275 lb（2.75 %）も画像と一致。史料の語は "fuel"（石炭とは書かれていない）。ゲームでは石炭として扱う [簡略化]。石灰の 1 % は今回も入れていない（MET3a-1 から変更なし）。

## 2. したこと
| 項目 | 内容 |
|---|---|
| 設定 | `data/economy/works.toml` の `[lead_reverberatory]` に `coal_kg_per_kg_ore = 0.46` [史料]。検証：0〜2 の有限値 |
| 運転 | `lead_reverberatory_day`：その日の鉱石の質量 × 0.46 の石炭を倉庫の石炭（鉱山の石炭ロット・届いたロット。ほかの窯と同じ `fuel_take`）から、鉱石と同じく最も運賃の安い順に計画する。**全量がなければ製錬せず**（石炭も鉱石も倉庫に残る）、理由は `no_fuel`（既存の鍵）。運賃は鉱石と石炭の合計で資金を確かめる。製錬する日は石炭を `burn_fuel`（ほかの窯と同じ）で燃やす：CO₂・水蒸気・石炭の硫黄の SO₂ を煙突へ、灰を土地へ、燃焼に使った空気を工場の元素の勘定の入力へ |
| 始動の確認 | `lead_reverberatory_ready`：倉庫に石炭が一つもなければ `NoFuel` |
| 記録 | `LeadReverberatoryRecord` に `coal_kg`・`fuel_co2_kg`（石炭の炭素 × CO₂ のモル質量）・`fuel_ash_kg` を足した（`#[serde(default)]`） |
| 立地の比較「鉛（反射炉）」 | 調査して分析した石炭の鉱床（表示中の地域）から、地点ごとに配達価格が最も安いものを選び、鉱石 1 kg あたり 0.46 kg の石炭の採掘費（`raw:coal`）と運賃（`transport:coal`）を費用に入れた。1 t の粗鉛あたりの石炭の量・CO₂・灰（値段はつけない）を `LeadEstimate` の `coal_kg_per_t`・`fuel_co2_kg_per_t`・`fuel_ash_kg_per_t`・`coal_source` で返す。調査した石炭がない地域は「見積もれない」（`unestimated`） |

## 3. 簡略化・残り
- 史料の比（46 %）をそのまま使い、熱の収支から出していない（熱のモデルは持たない）。石炭の種類による比の違いも見ない [簡略化]。
- 灰は石炭の灰分から（`ash_of`）、CO₂ は石炭の炭素から。燃焼は完全燃焼（ほかの窯と同じ。CO・すす・NOx なし）。
- 粗鉛あたりの CO₂ は、焙焼で出る SO₂ と同じく比較の注記に添えるだけ（値段は付けない）。
- **画面の文言（TODO）**：既存の `no_fuel` の文が反射炉にも出る（「倉庫に燃料がないため、止まっています。」。石炭と書くかはコーディネーターが決める）。立地の比較の費用の見出し「石炭（raw:coal）」「石炭の運賃（transport:coal）」。

## 4. 試験
- economy：`a_reverberatory_day_makes_bullion_with_its_silver_and_balances`（石炭 = 鉱石の 46 %、CO₂ と灰が正、元素と質量の監査が閉じる）、`a_reverberatory_day_without_coal_smelts_nothing_and_says_why`（石炭が足りない日は `NoFuel` で何も出ない・倉庫の質量が変わらない・監査が閉じる。石炭を足すと製錬する）。
- planet：`the_reverberatory_works_burns_the_mined_coal_and_every_audit_balances`（惑星の世界で鉱山の石炭を使い、監査が閉じる）、`the_reverberatory_comparison_prices_each_surveyed_galena_source`（石炭の費用・CO₂・灰）。
