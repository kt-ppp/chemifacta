# FIX11 移行した 1 地域の惑星と硬水

基準は main の `8878c497` 以降（FIX10 の結果を含む）。全体の確認で `economy_session::tests::pre_w2_document_is_unchanged_and_migrates_to_a_one_region_planet` だけが落ちた（`restore_planet` で作った惑星と `single_region_planet` で作った惑星の `save_json` が違う）。

## 1. 使われ方（調べたこと）

`crates/chemifacta-godot/src/economy_session.rs`

| 関数 | いつ使われるか | 硬水 |
|---|---|---|
| `restore_planet` | 保存した経済の文書を地域 1 の世界に結び付けるとき（`bind_regional_world`）。W2 の惑星の文書があればそのまま読む。無ければ（W2 より前の文書）`World::migrate_single_region_json` で「地域 1 だけの惑星」に移す。 | 古い文書は**硬水なし**（FIX10 で移行が `config.hard_water = None` にする） |
| `single_region_planet` | 手元の（地域・runtime・経済）を `planet_config()`（同梱の設定、`[hard_water]` あり）で包む。新しいゲームの開始（`configure_transport`）、工場の建設の仮の惑星、保存後の組み立て（`assemble_planet`）など。 | 設定は**硬水あり**。ただし runtime は呼ぶ側が渡したもの |

試験が落ちた理由は、期待値を `single_region_planet`（設定に `hard_water` あり）で作っていたため。古い文書から移した惑星は設定の `hard_water` が `None` で、保存した設定の部品が違う。これは FIX10 の移行の変更（古いセーブは硬水なし）に試験が追い付いていなかっただけで、**試験の期待値が古い**。

## 2. 新しいゲームは硬水ありで始まっているか → **始まっていなかった（実装の誤り）**

`configure_transport`（新しいゲームの開始）は、地域 1 の runtime を `RegionalIndustry::new(&mut region)`（硬水なし）で作っていた。`single_region_planet` は設定に `[hard_water]` を持たせるので、

- 地域 1 の川：**炭酸水素塩なし**（誤り）
- 後から設立する地域 2 以降：`config.hard_water` で作るので炭酸水素塩あり

という食い違いがあった。RES3b の約束（新しいゲームの川に硬水）が、Godot の新しいゲームの地域 1 だけ守られていなかった。Rust 側の `World::new`（試験で使う新しい惑星）は `RegionalIndustry::new_with(.., config.hard_water)` を使っていたので、Rust の試験では見つからなかった。

### 確かめた方法
- 新しい試験 `a_new_game_starts_with_hard_water_in_region_one`：新しいゲームの runtime の保存に Ca(HCO₃)₂・Mg(HCO₃)₂ の Hill 式（`C2H2CaO6`・`C2H2MgO6`）が入ること、`RegionalIndustry::new` の runtime には入らないことを確かめる。
- 直す前の `configure_transport` の runtime は、後者（硬水なし）と同じ作り方だった（コードの読みで確認）。

## 3. 直したこと

- **実装**：`new_game_runtime`（`planet_config()` の `hard_water` で `RegionalIndustry::new_with`）を追加し、`configure_transport` が使う。新しいゲームの地域 1 に硬水が入る。
- **古いセーブの経路は触らない**：`restore_planet`（古い文書は runtime を文書から読む＝硬水なし、設定も `None`）、`bind_regional_world` の runtime が無いときの `RegionalIndustry::new`（version 1 の古い文書の補い）は変えない。
- **試験の期待値**（意味を保つ）：`pre_w2_document_is_unchanged_and_migrates_to_a_one_region_planet` は、期待する惑星を「硬水なしの設定（`hard_water = None`）＋硬水なしの runtime」の `World::from_single_region` で作る。移行した惑星の設定に硬水が無いこと、保存に炭酸水素塩の化学種が無いことも確かめる。

## 4. 古いセーブのバイト一致

- 変更は `configure_transport`（新しいゲームの開始）だけで、古いセーブを読む・保存する経路（`restore_planet`・`migrate_single_region_json`・`bind_regional_world`）は変えていない。
- 上の試験が、W2 より前の文書から移した惑星の保存が「硬水なしの設定の惑星」とバイトで一致することを確かめる。
- **`/dev/shm` に基準のコミットの作業ツリーを作ってのバイト比べは行っていない**（未確認）。理由：古いセーブの読み込み・保存の経路を変えておらず、ビルドのディスク負荷が大きいため。FIX10 と同じ扱い。

## 5. 確かめたこと
- `cargo test -p chemifacta-godot --lib`：207 通過・失敗 0（4 無視は元から）。
- `cargo test -p chemifacta-planet --test all`：244 通過・失敗 0。
- `cargo clippy -p chemifacta-godot --all-targets -- -D warnings`：通過。`cargo fmt --all -- --check`：通過。
- `python3 tools/check-ui-text.py`：通過。
- Godot `w2`・`w3`・`res3s`：結果は下の 6 章。

## 6. Godot の結果
`tools/test-godot.sh --only w2,w3,res3s`：W2 PASS／88 checks、W3 PASS／647 checks、RES3S PASS／82 checks。
