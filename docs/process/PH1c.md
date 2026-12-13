# PH1c：大事業のフェーズによる社会の広がりの制限（2026-12-13）

方針は `docs/design/ph1-phases.md`、調べと案は `docs/process/PH1.md` の 6 章、仕組みは `docs/process/PH1b.md`。化学の反応・工程・施設・測定法には触っていない。利用者に見える文は足していない（PH1d で書く）。

## 制限を有効にする状態

- **新しいゲーム（タイトル画面の「はじめる」）だけ**で有効にする。`title.gd` → `SandboxWorkspace.start_new(…, phase_limits = true)` → `EconomySession.start_society_limits` → `World::start_society_limits`。
- 状態は経済の保存の中の市場の項目 `society = {phase, order_multiplier}`（命令 `set_society_scale` で記録し、再生で同じになる）。経済に置いたので、地域 1 だけの保存の形でも惑星の保存の形でも残る。
- 古いセーブと、`start_society_limits` を呼ばないゲーム（今の試験の `World::new`、Godot の `sandbox.start_new()`）は、項目が現れず、何も変わらない。
- フェーズの番号は `great_works.phase`。上がった日の終わりに経済の写しも上げる（注文の大きさは翌日の分から）。`data/phase/great-works.toml` の倍率を直すと、次の日に進行中のゲームにも反映する（地域と研究員の上限は、毎回データを読む）。

## 制限の中身

| 項目 | 中身 | 断り |
|---|---|---|
| 調査隊と拠点 | `quote_expedition`・`send_expedition`・`quote_base`・`establish` が、フェーズの `survey_regions` の外を断る | `great_work.refusal.region_locked` |
| 研究員 | 雇うときに、全研究所の合計が `researcher_limit` 未満かを確かめる（`WorkState::hire_within`）。研究支所に付く 1 人は数えるが、拠点の設置は断らない。実験台は制限しない | `great_work.refusal.researcher_limit` |
| 特別発注 | 量を `order_multiplier` 倍（期限と報酬は式で付いてくる）。フェーズ 2 から依頼主が増える | — |

依頼主の鍵（地域 1 以外は `鍵@地域番号`）：

| フェーズ | 鍵 |
|---|---|
| 2〜 | `great_work.client.harbour_shipowners`（港の船主） |
| 3〜 | `great_work.client.capital_offices`（都の役所） |
| 4 | `great_work.client.state_granary`（国の倉） |

依頼主は、塩の発注では塩商と新しい依頼主から、ソーダ灰ではガラス工房・石けん職人と新しい依頼主から引く。フェーズ 1 の引き方は前と同じ。

## PH1d で決めること・つなぐこと

1. 断りの文：`great_work.refusal.region_locked`・`great_work.refusal.researcher_limit`。研究員の方は、今は `research_jobs.gd` で今の文「これ以上、研究員を雇えません。」に当てている（仮。TODO の注釈あり）。
2. 惑星の画面：閉じている地域には調査のボタンが出ない。画面の状態の `regions[].expedition_refusal`（鍵）はまだ描いていない。
3. 研究の画面：有効なゲームでは `institute_researchers`・`institute_researcher_limit` が返る（まだ描いていない）。
4. 依頼主の名前：`saved_text.gd` の `ORDER_CLIENTS`／`REGIONAL_ORDER_CLIENTS` に上の鍵を足す。足すまで、フェーズ 2 以降の発注は鍵がそのまま出る。
5. はじめの手順 11 の本文 `tutorial.first_planet.regions.body`（「調査隊を送り、研究支所や工場の用地を置けます。」）に、フェーズ 1 ではほかの地域へ行けないことを足す。手順は調査隊の操作を求めないので、詰まらない。画面の使い方 `tutorial.planet.expedition.*` も同じ。

## 確かめ

- `economy` の `ph1c_society`（3 件）：制限なしとフェーズ 1 で同じ発注になる、後のフェーズで量が倍率どおりに増え依頼主の鍵が加わる、他の都市の鍵に地域番号が付く、保存の再生、フェーズは戻らない。今の `city_markets`・`economy`・`w4_economy` も通る。
- `planet` の `ph1c_society`（5 件）：有効にしないゲームは制限なし、フェーズ 1 で調査隊と拠点を断る（費用は引かれない）、大事業の完了で地域と研究員の上限と発注の倍率が開く、保存の往復と決定論、データを直すと進行中のゲームに反映。`ph1b_great_work` も通る。
- `research` の `work`：全研究所の合計の上限、研究支所の 1 人は数えるが設置は断らない。
- 古いセーブ：基準 `62610003` で作った保存（大事業の毎日送りを含む）を今の版で読み、調査隊と拠点の設置を含めて 75 日進めた結果がバイト列で一致した。
- Godot：`tut1s`（タイトル画面の新しいゲームで制限が有効になり、はじめの手順が最後まで進むことを追加で確かめる）、`w2`、`w3`、`name1`、`challenge`。
- `clippy`（economy・planet・research・godot）、`cargo fmt --check`、`check-ledger.py`、`check-ui-text.py`。
