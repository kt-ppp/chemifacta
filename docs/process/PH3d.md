# PH3d 製法の画面の小さな残り

> 2026-12-14。方向は docs/design/ph3-routes.md 末尾「PH3c の結果と答え」。

## 1. 作ったもの
- 画面「製法」：反応式の上に見出し「主な反応」（反応式のない製法には出さない）。
- 次にやること：製法が複数ある品で、未選択かつ施設から製法が分からないときは、一覧の最初の「施設のある」製法の段を案内する。保存はしない（`GuidanceStep::default_route`）。
- カード：その案内のときだけ、次にやることの下に「%sで進めています。[b]製法を見る[/b] で変えられます。」（%s は製法の名前）。「いま納める」のような製法によらない案内には出さない。
- 使われなくなった「%sの作り方を選びましょう。…」の案内（`ChooseRoute`、`great_work.step.choose_route`）は削除した。

新しいゲームで食塩の大事業を選んだ最初の案内：

![カード](PH3d/ph3d-card.png)

## 2. 確かめたこと
| 内容 | 結果 |
|---|---|
| `chemifacta-planet` の lib と、`ph1b_` `ph1c_` `ph1d_` `ph1g_` `ph3_` `log1_` `migration::` | 通過 |
| `chemifacta-godot` の lib の `great_works` | 通過 |
| clippy（planet・godot、`--all-targets -D warnings`）、fmt、`tools/check-ui-text.py` | 通過 |
| Godot `ph3`、`ph1d`、`tut1s`、`txt2` | 通過 |
| 古いセーブ | 記録のみ：変えたのは案内（読むだけ）と画面で、保存の形と日の進みは変えていない。案内を読んでも保存が変わらないことは `ph3_routes` で確認 |
