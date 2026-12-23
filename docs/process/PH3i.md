# PH3i 記録：原料の入手方法と、独立した「製法」の画面

設計：docs/design/ph3i-materials-and-tut3.md（1・2・4 章と 3.3）。TUT3（3.1・3.2・3.3 の手順）は docs/process/TUT3.md。

## 作ったもの

- **製法の画面**（`game/scenes/routes.tscn`、`routes_screen.gd`）：見出し「CHEMIFACTA／製法」、上の帯に「製法」ボタン（研究ノートと大事業の間）。本体は従来の `routes_panel.gd` で、重ねる板（Overlay）をやめて画面に入れた。ほかの画面から品を指定して開くと、見出しの右に「戻る」が出る（大事業の画面・方針のカード）。研究ノートの「製法」ボタンは外した。
- **左の一覧**は 3 つの組：「大事業の品」「ほかの品」「原料と燃料」。上に「品の名前で探す」。開いた品が一覧の見える所に来る。
- **図の行を押せる**（`mass_flow.gd`）：材料・副産物・目的の行は、ホバーで下線と手の形、キーボードでも押せる。押すとその品のページを開き、左の一覧でも選ぶ。「燃料」は「燃料」のページ（石炭・木炭・木材）を開く。図の上の「← 品名」で前のページへ戻る（最初のページでは出ない）。
- **品のページ**：製法のある品は製法の下に「ほかの手に入れ方」、製法のない品は名前（18 px）と行だけ。行は 左：種類（掘る・採る・作る・副産物・買う・引く）／中：文／右：ボタン（地図で探す・地図で建てる・製法を見る）。
- **入手方法のデータ**：`data/process/material-sources.toml`（掘る・採る・買う・引くの種類とキーだけ）。「作る」「副産物」は `routes.toml` から計算する（`crates/chemifacta-core/src/material_sources.rs`）。`routes_view`（`great_works.rs`）が品ごとの `sources`、原料の品、燃料のページ、商人の硫酸の今の値段を返す。上流の crate に日本語は入れていない。
- 大事業を受けたあと、チュートリアル中は、その大事業の最初の品の「製法」の画面が開く（TUT3 の 3.3）。
- 4 章の文言：`routes.screen.note` と `routes.records.empty` を削除、`routes.recipe.note` と `routes.screen.no_facility` を設計の文に。

## 検証

- Rust：`cargo test -p chemifacta-economy --test all ph3i_material_sources::`（3 件）。書いた入手方法が本当の `WorksKind`・鉱床・商人の品を指しているか、「作る」の施設が実在するか、入手方法のない品の一覧が下の一覧と一致するか。
- Godot：`ph3`（製法の画面、生石灰→石灰石→戻る、燃料→石炭、上の帯の幅）、`tut1s`（上の帯の幅 1280 px 以内、`great_works` の 6 手順を通して）、`tut2`。
- 上の帯の幅：「製法」ボタンを足すと、帯の最悪の場合が 1296 px になったので、ナビの間隔を 4 px から 2 px にした（最悪 1270 px）。

## 入手方法が見つからない品（設計 2.4：作り話で埋めていない）

テスト `the_materials_without_a_way_are_the_listed_ones` が一覧を固定している。今のゲームに「入手の手段」がない品は次の 32 品で、画面にはページだけがあり「ほかの手に入れ方」の行は出ない。

- 農家・港から毎日の注文で買う品（設計の「買う」の文＝商人とは別の仕組み）：芋（tuber）、甘根（sweet_root）、肉（meat）、獣皮のくず（hide_pieces）、骨（bone）、獣脂（tallow）、やし油（coconut_oil）、生ゴム（crude_rubber）。
- まだ鉱床・井戸がない品：粘結しない石炭（cannel_coal）、油頁岩（oil_shale）、原油（crude_oil）、リン鉱石（phosphate_rock）、蛍石（fluorspar）。
- 野生の植物・湖の塩水：塩生植物（halophyte）、海藻（seaweed）、茜の根（madder_root）、かん水（brine）。
- 工程が「あるものとして」入れていて、ゲームのどの施設も作らない化学品：苛性ソーダ、塩素、塩酸、塩化水素、消石灰、硝石、アンモニアガス、発煙硫酸、骨灰、フッ化アルミニウム、金属ナトリウム、塩素酸カリウム、重クロム酸カリウム、触媒、銅触媒。

## 気づいたこと（直していない）

- 木炭のページの「副産物」に「熱硬化性樹脂の製品を作ると一緒に出ます」が出る。`routes.toml` のその製法の出力の並び（主産物と副産物の入れ替え、`routes.rs` の `std::mem::swap`）から計算した結果なので、データの側の確認が要る。
- 「材料の手に入れ方」の手順（チュートリアル）では、吹き出しが材料の下の行（燃料）に少しかぶる。致命的でないのでデザイン調整の一覧へ。
- 「買う」の値段は商人の硫酸だけ（`MerchantChemical` は硫酸とアンモニアだが、アンモニアは対応する品がない）。
- 「（%s にあります）」（見つけた鉱床・動いている施設の地域名）は、この段階では入れていない（見つけた鉱床の一覧を画面に出す口が今はない）。後の段で足す。

## スクリーンショット（1280×720）

`.private/shots/ph3i/` に保存：ph3i-routes.png（製法の画面）、ph3i-limestone.png（石灰石のページ）、ph3i-fuel.png（燃料のページ）、ph3i-byproduct.png と ph3i-byproduct-below.png（製法があり副産物でもある品：木炭）、ph3i-tut-choose.png・ph3i-tut-flow.png・ph3i-tut-material.png・ph3i-tut-route.png・ph3i-tut-route-on-material-page.png（チュートリアルの新しい 3 手順）。
