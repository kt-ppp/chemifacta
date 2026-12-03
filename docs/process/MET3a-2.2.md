# MET3a-2.2 — 焼鉱の出どころ（立地の比較「鉛（溶鉱炉）」）

作った日：2026-12-04。基準：`docs/design/met3-lead-silver.md` 末尾「MET3a-2.2 と MET3b-1」。上流のクレートには日本語の文字列を置かず、鍵だけを返す。画面の文言は作っていない（TODO。下の 3 章）。

## 1. したこと
| 項目 | 内容 |
|---|---|
| 焼鉱の出どころ | 経済 `RegionalIndustry::cinder_sources()`：焼鉱を残す設定（`keep_cinder`）の黄鉄鉱の鉛室（自分の硫酸の工場）ごとに、その場所・焼鉱 1 kg の成分（鉛室の最後の日の残渣から。まだ出ていなければ倉庫の焼鉱の成分）・その日に出した量を返す。鉛室がない、焼鉱を残さない、まだ焼鉱が出ていない（成分を知らない）ときは出どころがなく、**焼鉱の案は出さない** |
| 立地の比較 | `compare_lead_sites(.., BlastFurnace)`：鉄の融剤の選択肢に、鉄鉱石の各鉱床に加えて、各鉛室の焼鉱を入れた。焼鉱は**鉛室の場所から**道の運賃をかけて運ぶ。融剤の比は鉄鉱石と同じ `flux_plan`（焼鉱の成分で）から出す。範囲に入れられない組み合わせは今までどおり見積もれない |
| 焼鉱の値段 | 調査した鉄鉱石のうち最も安いものの採掘費（焼鉱の日量を鉄の量で鉄鉱石に換算した量での 1 kg あたり）に、焼鉱と鉄鉱石の鉄の比（焼鉱の鉄／鉄鉱石の鉄）をかけたもの **[暫定：焼鉱は副産物で市場がない]**。費用の鍵は `raw:cinder`・`transport:cinder`（鉄鉱石のときの `raw:iron_ore`・`transport:iron_ore` は出ない） |
| 結果の形 | `LeadEstimate` に `iron_flux`（`IronOre`／`Cinder{factory, position}`）、`cinder_kg_per_t`、`cinder_supply_kg_per_day`、`notes` を足した |
| 注記の鍵 | `location_study.lead_blast_furnace.cinder_price_note`（焼鉱の値段は鉄鉱石の値段を鉄の量で換算した暫定値）、`…cinder_supply_short`（鉛室の焼鉱の日量が比較の工場の必要量に足りない） |

## 2. 簡略化・残り
- 出どころは表示中の地域の鉛室だけ（ほかの比較と同じ）。焼鉱の値段の基準にする鉄鉱石の調査が要る（なければ焼鉱の案も出さない）。
- **工場そのもの（`lead_blast_furnace` の日の処理）は、焼鉱を倉庫の置き場所なしの在庫から運賃なしで取る**ままである。比較は運賃を足すが、運転は足さない。運転にも運賃を足すには、焼鉱に置き場（どの鉛室の在庫か）を持たせる段階が要る [未着手、保存の形が変わるので古いセーブの確かめと一緒に]。
- 焼鉱の日量は鉛室の最後の日の残渣から。比較の工場（日 10 t の鉱石）が焼鉱 14 t/日を要するのに対し、小さな鉛室の日量は少ないので、`cinder_supply_short` の注記が出る。供給の不足を理由に案を落とさない（情報として出す）。
- 値段の換算は鉄だけ（焼鉱の未焼の FeS₂ の硫黄は値段に入れない）。

## 3. 画面の文言（TODO）
- `location_study.lead_blast_furnace.cinder_price_note`、`location_study.lead_blast_furnace.cinder_supply_short`、費用の見出し「焼鉱（raw:cinder）」「焼鉱の運賃（transport:cinder）」。画面が参照する段階で ja.csv に足す（今は参照がないので足していない）。

## 4. 試験
`planet/tests/all/met3a2_lead.rs::the_comparison_offers_the_cinder_of_the_players_own_lead_chamber`：鉛室なしでは見積もれず、鉛室が焼鉱を残すと地域 3 の全域で焼鉱の案が出る。費用の合計が一致、`raw:cinder` が正、鉛室から離れた地点は運賃を払う、決定論的。
