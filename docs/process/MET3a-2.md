# MET3a-2 — 方鉛鉱・鉛の反射炉と溶鉱炉の工場・鉛の市場・立地の比較

作った日：2026-12-04。基準：`docs/design/met3-lead-silver.md`（MET3a-2 の方針と途中の答え）、MET3a-1（`docs/process/MET3a-1.md`）。base：main の 4ad423e。
引き継ぎ：Haiku の途中のコミット 9c80180 を Sonnet が見直して続けた。画面の文言は作っていない（TODO。コーディネーターが書く）。上流のクレートには日本語の文字列を置かず、鍵だけを返す（`tools/check-ui-text.py` が通る）。

## 1. 見直し（9c80180）：直したものと、問題なしとしたもの

### 直したもの
| 項目 | 内容 |
|---|---|
| 溶鉱炉の `smelt()` | 融剤とコークスを **純粋な相** として照合していた（倉庫の品の脈石を受け付けず、答えの案 b に反する）。倉庫の品の実際の成分（`Component::{Phase, Chemical, Matrix, Unresolved}`）を元素で数える形に書き直した。脈石（SiO₂ など）と石灰石・鉄鉱石の成分はスラグに入る。許す元素の一覧にない元素は断る |
| スラグの組成 | 32/40/28 の比で **合わせて** いた。やめて、結果として出し、史料の範囲（SiO₂ 30–33 %、FeO 27–50 %、CaO 12–28 %）と比べた結果を記録するだけにした（データは `slag_*_range`、比較のみ） |
| 反射炉の空気の勘定 | 焙焼で入る酸素が工場の勘定に入っていなかった。出る元素 − 入る元素を計算し、O の不足は `works_account.inputs` に空気として入れ、O 以外の元素が閉じなければ誤りとして止める（許容 1e-9 倍） |
| `LEAD_BULLION` | 倉庫の品目表（`ITEMS`）になく、`store_add_at` が通らない欠陥があった。足した（75 品目、運べる品目にも足した：`SHIPPABLE_WORKS_ITEMS` 43） |
| 銅の比較の注記 | `RUST_PLANET_COPPER_SITE_NOTE` を取り下げ、main の `location_study.wet_copper.note` に合わせた（マージで main 側を採用） |
| **旧セーブの読み込み** | 石炭・鉄の丘のスロットに `lead_ore` を足したため、**旧セーブが「slot resources differ from the generation rule」で読めなくなる** ことを、旧セーブの検証で見つけた。スロットの検証が、石炭・鉄の丘で `LeadOre` を除いたリストも認めるようにした（`planet/src/config.rs`）。地域 3 を後で開く旧セーブの世界は、新しい世界と同じに方鉛鉱を持つ |
| 並びの宣言 | `fmt`・clippy の指摘（`!(pb > 0.0)`、不要な借用）を直した |

### 問題なしとしたもの（確認した）
- 世界の生成（`generation.rs`）：方鉛鉱は専用の乱数の流れ（`seed ^ 定数`）で鉱床の最後に足すだけ。既存の 4 鉱床・都市・ほかの地域は変わらない（下の 4 章で実測）。微量の Ag₂S は乱数を引かず principal の ppm から求め、質量が閉じる（principal＋微量＋脈石＝総質量）。
- `Mineral::Galena`・`Substance::Galena`/`SilverSulfide`・`ResourceKind::LeadOre`：既存の鉱物の順序・直列化を変えない（末尾に足す）。
- 採掘（`mine.rs`）：方鉛鉱はロット（銀は `Ag₂S` の化学種）で、鉱石として運ばない（運べる品目は粗鉛）。
- `material.lead_blast_slag`（台帳）：成分の宣言を、実際に出るスラグの成分に合わせて広げた。説明を更新。
- 反射炉の核（MET3a-1 のバッチ）：変更なし。反射炉の工場は鉱石をロットのまま入れる形で、元素の収支が閉じる（試験で確認）。
- 決定性：`BTreeMap` の順序、乱数なし。同じ日を 2 回走らせて保存がバイトまで同じ。
- 値の出どころの区分：下の 3 章。

## 2. 作ったもの

| 項目 | 内容 |
|---|---|
| 溶鉱炉の核 | `crates/chemifacta-core/src/metallurgy/lead_smelt.rs`（`smelt`、`SmeltValues`、`coke_kg`）、`data/metallurgy/lead-smelting.toml`。平衡は持たない操業の値。鉛の回収 0.91、銀 0.97、硫黄→SO₂、粉じんとマット、コークス（装入の 12 %）。熱は評価しない（`heat_evaluated: false`）。core の鉛の試験 23 件が通る |
| 溶鉱炉の工場 | `economy/src/regional/works/lead_blast.rs`。鉱石・鉄鉱石・石灰石・コークスを倉庫から取り、運賃と資金を確かめて `smelt`。粗鉛は `LEAD_BULLION`、スラグは土地（`lead-blast-furnace-slag`）、粉じんは大気、燃焼ガスは `emit_flue`。融剤の比は工場の設定（鉄鉱石 0.40・石灰石 0.25 kg/kg 鉱石 [暫定]）。理由の列挙子 `NoIronFlux`、拒否 `NoLeadBullion` |
| 反射炉の工場 | `works/lead_reverberatory.rs`。粗鉛の銀は代金に入れず、粗鉛のロットに持ち続ける。残さは土地、粉じん（大気）、SO₂（`emit_flue`） |
| 鉛の市場 | `data/economy/lead-market.toml`、`Ware::Lead`。銑鉄と同じ形（ECON1b の模型 A）。P₀＝15.7 銀/kg、D₀＝0.7 kg/人・年、弾性 0.5、二つの帯（地元の製錬 1.5・輸入 0.5）。最初の鉛の工場を建てるとき、一度だけ市場を保存に採用する（`ensure_ware_market`）。売却は `sell_ware`（惑星）。粗鉛の銀は買い取らない（MET3b） |
| 立地の比較 | `planet/src/lead_site.rs`：`compare_lead_sites(region, LeadWorks::{Reverberatory, BlastFurnace})`。鉱石・融剤・コークスの採掘費と道の運賃、工場の賃金・維持・資本・動力を粗鉛 1 t あたりで足し、SO₂ と粉じんの量を添える（値段をつけない）。注記の鍵 `location_study.lead_reverberatory.note` / `location_study.lead_blast_furnace.note`（文は TODO）。溶鉱炉はコークスを作った石炭がなければ「見積もれない」 |

## 3. 値の出どころ

| 値 | 出どころ | 区分 |
|---|---|---|
| 溶鉱炉の人数（5 t 鉱石/人・日）、スラグの範囲、コークス比、回収率 | Britannica 11 版（E）、H p.92（OCR）、Tooke p.404、McCulloch p.749 の操業の記述 | [史料]（人数は E の装入量と人数から導出） |
| P₀ 15.7 銀/kg | Tooke, History of Prices II p.404（1782–99 の中央値 £19.5/fodder、800 銀/£） | [推算]（範囲 12.9–18.2） |
| D₀ 0.7 kg/人・年 | McCulloch p.749（ページ画像で確認：産額と輸出入）から国内向け約 11.7 kt/年 ÷ 約 1 630 万人（1831 年の国勢調査、ページでは読んでいない）＝ 0.72 → 0.7 | [推算]（感度 0.35–1.4） |
| 融剤の比 0.40・0.25、弾性、帯の比、プラント費 | 史料はスラグを示し装入の比を示さない | [暫定] |
| 反射炉の設定（焙焼 850 K ほか） | MET3a-1 の範囲の内側 | [暫定] |
| 方鉛鉱の Ag₂S 1 150 ppm（銀約 0.1 %） | 史料の範囲 0.01–0.3 % の中ほど。出典（oz/ton）から決め直す史料は見つからなかった | [暫定]（理由：範囲の幾何平均付近で、MET3b で灰吹きの試験に使う程度の量） |
| 溶鉱炉の熱・コークスの全炭素→CO、粉じんとマットを大気へ | モデルの簡略化 | [簡略化] |

## 4. 確認の結果

- **溶鉱炉の 1 日（2 t 鉱石、地域 3）**：鉄鉱石 0.8 t・石灰石 0.5 t・コークス 396 kg を使い、粗鉛 419.1 kg（鉛 418.6 kg、銀 0.516 kg）、スラグ 2 596 kg、粉じん 44.1 kg、SO₂ 131 kg。鉛の回収 0.91、銀 0.97。
- **発見（遊びへの影響）**：スラグは **SiO₂ 78 %、FeO 9.8 %、CaO 9.7 %** で、史料の範囲（SiO₂ 30–33 %、FeO 27–50 %、CaO 12–28 %）から大きく外れる。この地域の鉄鉱石は低品位（赤鉄鉱 15–20 % ＋珪石の脈石）、方鉛鉱の鉱床の脈石も SiO₂ のため。融剤の比は合わせず結果として記録している（`slag_checks.within = false`）。**この地域では史料どおりの組成のスラグが得られない**。史料の組成を得るには、より鉄に富む鉱石や石灰石を増やす（比を変える）、あるいは別の地域の鉱石が要る。次の段階で、比を設定として選べる形にするか、コーディネーターの判断を求める。
- **保存則**：核の元素・質量の閉じ（試験）、工場の `works_audit`、惑星の `conservation_audit`（鉛の売却・30 日の運転後を含む）が、すべて平衡。
- **30 日の監査**：反射炉と溶鉱炉を同時に 30 日動かし、10 日ごとに惑星・工場の監査が平衡。同じ条件を 2 回走らせて保存がバイトまで同じ。保存→読み込み→再保存も同じ。
- **w4（`planet/tests/fixtures/proc5/w4-6-regions.json`）の作り直し**（`PROC5_W4_SNAPSHOT`）。再固定の 2 条件を両方確かめた：
  1. 既存の鉱床が変わらない：基準 4ad423e の 6 地域の保存と新しい世界の地域 3 の鉱床を比べると、既存の 4 つ（番号 1–4：石灰岩・石炭・赤鉄鉱・黄鉄鉱、位置・成分）は同一で、方鉛鉱が番号 5 として足されるだけ。1 571 部分のうち 19 部分（深い部分は 5 つ：`planet.config.slots`、`planet.knowledge.regions.3.report.resources`、`planet.regions.3.runtime.runtime.initial_mass`、`planet.regions.3.world.region.knowledge.reports`、`planet.regions.3.world.region.truth.deposits`、と、その上位）だけが変わった。経済・工場・物流・環境・ほかの地域は同じ。
  2. 旧セーブがバイトまで同じ：基準 4ad423e を `/dev/shm` の一時の作業ツリーで作り、6 地域の保存（0 日）を今のコードで読み込んで 33 日進めた保存が、基準のコミットで 33 日進めた保存と、台帳の内容ハッシュ（`fnv1a64:…`）を置き換えるとバイトまで同じ（5 221 733 バイト）。この確認で旧セーブが **読み込めない** 欠陥（1 章）を見つけて直した。一時の作業ツリーと `/dev/shm` の作業ファイルは削除した。
  固定値の試験に理由の注記を書いた。
- **試験**：core（lib 10 ＋ all 508 件、13 無視）、world（52）、economy（44 ＋ 212）、planet（lib 1 ＋ all 179、うち新しい 5 件）がすべて通る。godot は、変更が文字列の鍵と品目の受け渡しだけなので、`tools/test-godot.sh` は実行していない（**未確認**）。`cargo clippy --workspace --all-targets -- -D warnings`・`cargo fmt --all -- --check`・`python3 tools/check-ui-text.py` が通る。

## 5. 簡略化と残り（TODO）

- 溶鉱炉のコークスの炭素は全部 CO にして喉元で燃やす。熱は評価しない。粉じんとマットは合わせて大気に出す（鉛の大気への量は多めに見積もる）。スラグは土地に出す（鉄のスラグの品目には入れない）。
- 反射炉は燃料を使わない（熱を評価しない MET3a-1 の規則）。史料の石炭（鉱石の 46 %）は費用に入っていない。
- 方鉛鉱の鉱石は運べる品目ではない（工場は鉱床と同じ地域で使う）。粗鉛の銀は代金に入れず、売却した粗鉛とともに出ていく（MET3b で灰吹きの原料にするには、売らずに倉庫に残す）。
- 立地の比較は、鉱石・融剤・石炭を表示中の地域の鉱床からだけ取る。方鉛鉱の銀の含量は調べる前の値として入れない。
- **画面の文言（TODO）**：`game/text/ja.csv` の `RUST_PLANET_CARGO_LEAD_BULLION`（仮の「粗鉛」）、方鉛鉱の物質名、`WorksReason::NoIronFlux`（`no_iron_flux`）と `WorksRefusal::NoLeadBullion`（`no_lead_bullion`）の文、立地の比較の名前「鉛（反射炉）」「鉛（溶鉱炉）」と注記の 2 つの鍵、鉛の市場の画面の文。画面が参照した時点で鍵を足す（参照のない鍵は足していない）。

## 6. 単位

`species_molar_mass_formula` は kg/mol を返す。元素の収支は mol で、質量は kg で記録する。
