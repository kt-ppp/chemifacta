# Phase 0 / M6-UI — 塩湖の鹹水

タイトルから依頼を受け、未知の鹹水を調べ、製品を提出し、依頼主の測定を研究ノートへ残す一連の画面を実装した。化学・判定は既存LAB / challenge / researchを利用し、それらのcrateとルートCargo.tomlは変更していない。git commitなし。

## 起動・操作

- 起動はタイトル。「はじめから」で課題用実験台と新しい研究ノートを準備し、3画面の書簡から課題画面へ進む。「つづきから」は最後の全体保存を復元する。「自由実験」は従来の自由実験台、「化学式ラボ」は元素・式の画面を開く。
- 課題／実験台／研究ノート／化学式ラボをヘッダーから切り替える。画面切替で実験・課題・研究ノートを保持する。「タイトル」も同じセッションを保持し、保存の実行と「はじめから」「自由実験」は明示操作となる。
- 課題画面の左は依頼・合格条件、中は提出する容器と任意の研究主張、右は依頼主の検査履歴。乾燥物基準、依頼主の品質検査、測定中心値による判定、暫定のゲーム設定を説明する。試料の組成・真の純度・精製の答えは表示しない。
- M6.1の提出では依頼主の推定NaCl純度（乾燥物基準）・提出量と標準不確かさu、合否、不合格理由、商人の定性的所見が返る。成分別の数値・原因成分名は表示・公開しない。最大誤差と分解能は値のツールチップ。検査は非消費で、湿った提出物は拒否する。ノートの主張は自由文の真偽を採点せず、既存の証拠段階を評価へ添える。
- 提出結果は公開検査レコードとして自動でノートに残す。合格した工程は別の実験記録と製法テンプレートへ保存する。同じ評価での再提出は報酬を重複しない。パイロット画面はフェーズ1の対象。
- 閉じられるヒントは「少量を分取→必要なら水で希釈→試薬を加えて観察」という一般的な操作の説明だけ。答えを指示しない。

実験台の既存3タブを拡張した。試薬棚には塩化バリウム・炭酸ナトリウム・水酸化ナトリウム・硝酸銀・飽和食塩水・水が並ぶ。未知試料の正体を棚・外観から同定しない。

| タブ | 追加操作 |
| --- | --- |
| 移す・量る → ろ過 | ろ液先・ろ紙・理想／湿式ろ過、洗浄液・排液先・溶媒基準mLを指定した結晶洗浄 |
| 加熱・恒温 | 時間指定の蒸発（s・W）、溶媒量指定の蒸発（水基準mL）、乾燥 |
| 測定 | 炎色反応。観察は黄色・紫色・橙赤色などの言葉で示し、遮蔽から未知の元素の存在を推定表示しない |

湿式ろ過の付着母液5%、洗浄の置換98%は暫定装置設定。内部の係数を研究ノートの公開操作へ混入させず、近似をwarning色で明記する。炎色の検出限界・強度・遮蔽比はゲーム上の仮定で、実在の定量分析と呼ばない。

時間指定蒸発はLAB仕様どおり全容器の周囲熱交換と他の明示的な加熱器を進める。M6.1では飽和食塩水を25℃の実験台と同じ活量モデルで平衡調製し、放置による過飽和の結晶析出を解消した。非加熱容器からは蒸発しない。溶媒量指定の既存EvaporateもUIから使え、指定量で止める実験を行える。

## gdext と情報境界

| API | 成功結果 |
| --- | --- |
| `LabSession.load_scenario("salt-lake-v1", seed)` | 既存のプレイヤー向け実験台DTO。有限試薬・不透明な試料ラベル |
| `ChallengeSession.start(seed)` | `{ok,state}` |
| `get_player_state()` | `{ok,...ChallengeView}`。依頼・条件・公開履歴・資金・合格フラグ |
| `submit(lab,vessel)` | `{ok,report,failure_messages,state}` |
| `submit_with_notebook(lab,vessel,notebook,{claim_id})` | 公開主張の段階を評価へ添付 |
| `NotebookSession.insert_challenge_record(challenge,attempt,metadata)` | 公開検査だけをNotebookRecordへ登録 |
| `ChallengeSession.export_json()` / `restore_json(json)` | 在庫を含まない検証付き再生アーカイブの保存・復元 |

challengeの生serdeには提出在庫が含まれるため、Godotへ返さない。保存はLAB再生文字列、提出容器、公開ノート・主張、公開レポートと指紋から再構築・照合する。初期モデル設定はシナリオに所有させ、プレイヤーのログ・ノート・保存操作列に出さない。湿式係数はテンプレートの実行用に別管理し、ノートでの公開条件と区別する。未知試料の真の組成・純度・在庫・乱数状態・solver診断を表示するAPIは追加しない。

塩湖の表示観察に使う一時LABも `new_brine` を使う。ライブ時刻・乱数・在庫を変えず、濃厚溶液モデルを通常LABへ取り違えない。自由実験は従来のモデルを維持する。

## 保存

`user://research-workspace.json` の単一枠に課題・実験台・ノート・関連付け・導入ページ・ヒント開閉を一括保存する。課題画面の「全体を保存」、課題中の実験台「保存」、研究ノート「全体を保存」から利用できる。課題中の実験台「読込」も全体を復元する。自由実験の実験専用保存は従来の独立枠を維持する。

すべてを候補セッションへ復元し、参照と形式を検証した後だけ交換する。破損した課題アーカイブがあればLABとノートも交換しない。一時ファイルをflushしてrenameする。外側IDは既存の十進文字列保存を維持し、上限32 MiB・既存schema 1へ任意の課題フィールドを追加した。従来の課題なし保存も読める。同一モデル・同一ビルド環境での再生を対象とし、モデル変更時の移行は未対応。

ビルド時の共有ライブラリ配置を一時ファイル＋renameに変更した。起動中のGodotが古いライブラリを参照していても、コピーによるファイル切り詰めで壊さない。

## 研究ノートのレビュー修正

右パネルの主張一覧・追加・仮説・予測・証拠・判定を、単一のScrollContainer内のVBoxへ配置し、重なりを解消した。主張は段階と本文の2行＋全文ツールチップ。M6の湿式操作・炎色観察を日本語で表示し、依頼主の計器名も表示用名称へ翻訳する。比較グラフは1・2・5×10ⁿの間隔へ変更し、軸範囲は外へ丸めて点と誤差棒を保持する。負値、小数、狭い温度範囲、長い主張が複数あるケースも回帰検証する。

## デザイン・素材

`docs/design/ui-direction.md` の「研究機関の計器盤」、既定パレット、Noto Sans JP / JetBrains Mono、4px基準、12pxパネル余白、8px要素間、16px列間、4px角丸を継承した。近似はwarning、エラーはdanger、合格はokにアイコン・文字を併記する。最低1280×720を対象に、長い課題・検査・操作欄は独立スクロールする。

既存のOFLフォントとGodot描画のみを使用。追加画像・3D・音声素材は不要、有料物の購入・契約なし。デザイン方針の変更なし。

## 検証とスクリーンショット

| 最終実行 | 結果 |
| --- | --- |
| `cargo clippy -p chemifacta-godot --all-targets -- -D warnings` | 成功・警告0 |
| `cargo fmt -p chemifacta-godot --check` | 成功 |
| `cargo test -p chemifacta-godot` | 補助担当で7件成功（gdext内の再生・境界・ノート回帰） |
| `tools/test-godot.sh` | 終了0、M2-G PASS / M5 PASS 562 checks / M5.2 PASS 418 checks / M6-UI PASS 273 checks |
| `tools/capture-challenge.sh` | 実描画PNG 11枚・終了0 |
| 所有差分 `git diff --check`、変更shellの `bash -n` | 成功 |

M6はGDScriptから実際の操作パネルの入力と実行ボタンを通し、分別結晶→湿式ろ過→洗浄→乾燥→提出→合格を検証する。全量乾固は不合格、付着母液を残した未洗浄ケーキも不合格となることを確認する。炎色・時間指定蒸発、検査の不正入力時の原子性、公開境界、検査と製法のノート登録、同一評価の再報酬防止、ノート添付提出、3セッションの保存復元と破損時の維持、新操作・炎色のノート表示、タイトル「つづきから」の実際の遷移、1280×720の各画面境界も検証する。化学モデル自体の保存則試験は既存LAB/core/challengeの責務を維持する。

M5.2の418チェックには、右パネルで長い主張8件を追加した場合の非重複・スクロール到達性、全文ツールチップ、1/2/5軸目盛りを含む。シェルの成功マーカーとエラー検出にはgrepを使い、rgに依存しない。テストは一時XDG_DATA_HOMEと専用ファイル名に隔離する。

途中の検証で、塩湖表示の一時Labが旧モデルを使う問題、撮影直前に画面を離れた場合の遅延スクロール、時間指定蒸発に旧ヒーター用説明が残る問題を検出・修正した。通常のGodotテストと撮影ビルドを並行した際、コピー中のsoを起動中のGodotが参照してbus errorとなったため、ビルド配置を原子的な置換に改め、最終テストと撮影は順次実行した。

WSLg / Mesa llvmpipeで実際の1280×720描画を撮影し、タイトル・依頼・課題の各段階・炎色・ろ過・洗浄・蒸発・ノートを目視確認した。VSync非対応と音声ライブラリ不足の環境警告があり、音声はDummyへフォールバックする。最終アプリのSCRIPT ERROR / ERROR / FAILはない。

| PNG | 確認内容 |
| --- | --- |
| [m6-title.png](screenshots/m6-title.png) | 4つの開始導線 |
| [m6-request.png](screenshots/m6-request.png) | 依頼の書簡 |
| [m6-request-hint.png](screenshots/m6-request-hint.png) | 一般的な実験操作の導入 |
| [m6-challenge-unsubmitted.png](screenshots/m6-challenge-unsubmitted.png) | 依頼・乾燥物基準・未提出 |
| [m6-challenge-failed.png](screenshots/m6-challenge-failed.png) | 全量乾固の不合格と測定値・理由 |
| [m6-challenge-passed.png](screenshots/m6-challenge-passed.png) | 分離工程後の合格・純度と不確かさ |
| [m6-flame-test.png](screenshots/m6-flame-test.png) | 色名・マスキング・モデルの注意 |
| [m6-wet-filter.png](screenshots/m6-wet-filter.png) | ろ紙・受け先・湿式方式 |
| [m6-wash-crystals.png](screenshots/m6-wash-crystals.png) | 洗浄液・排液・量と履歴 |
| [m6-timed-evaporation.png](screenshots/m6-timed-evaporation.png) | 秒・出力と近似の注意 |
| [m6-notebook.png](screenshots/m6-notebook.png) | 合格した工程・公開検査の記録 |
| [m6-notebook-review.png](screenshots/m6-notebook-review.png) | 別の滴定fixtureで右欄の非重複・きりのよい目盛りを確認 |

## 残る制約・改善提案

Web/Windows実機、実マウス・キーボードによる全操作、長時間・大量記録の性能は未検証。最低解像度未満は対象外。保存は1枠で、モデル更新時の移行・自動保存・提出物の消費・検査費用は未対応。依頼主の純度は既存M4の制約により数値付きノートへ保持し、分率の定量グラフ・予測としては扱わない。M6.1では成分分率をノートへ登録しない。パイロット画面や工業化の検証はフェーズ1の範囲。

改善提案：ろ過後に捕集物の容器カードまで自動スクロールできると、次に操作する試料を見失いにくい。分取容器へプレイヤーが任意のラベルを付けられると、比較実験と洗浄液の管理がしやすい。いずれも未知試料の正体・正解工程を自動表示せずに改善できる。

## 変更ファイル

- `crates/chemifacta-godot/{Cargo.toml,M6_API.md,src/lib.rs,src/scenario.rs,src/lab_session.rs,src/notebook_session.rs,src/challenge_session.rs}`、cargo自動更新の `Cargo.lock`
- `game/project.godot`、`game/scenes/{title,challenge}.tscn`
- `game/scripts/{title,challenge,lab_bench,formula_lab,notebook_workspace,research_notebook,notebook_graph}.gd` と新規スクリプトのGodot生成 `.uid`
- `game/tests/{challenge_fixture,challenge_smoke_test,capture_challenge,notebook_smoke_test}.gd` と新規スクリプトのGodot生成 `.uid`
- `tools/{build-godot,test-godot,capture-challenge}.sh`
- 本書と `docs/godot/screenshots/m6-*.png`（12枚）

必要な追加アセット・有料物はない。未解決の受入条件はない。


## M6.1 — 課題レビュー修正（2026-10-27）

課題の検査カードは乾燥物基準のNaCl推定純度・提出量（標準不確かさu、分解能・最大誤差のツールチップ）、合否と不合格理由、商人の所見を示す。`quality_findings` の `bitter` / `hygroscopic` / `cloudy_when_dissolved` を「苦みがある」「湿気を吸って固まりやすい」「水に溶かすと濁る」と表示し、該当なしは「特に気になる点はありません」と返す。原因の成分名・成分別数値を表示せず、研究ノート・提出履歴・Godot再生保存でも非漏洩を回帰検証する。閾値と化学上の簡略化は [challenge/M6.md](../challenge/M6.md) のM6.1節を参照。

実験台の測定タブでは指示薬の説明をスクロール欄の外、測定ボタンの前に置き、履歴を開閉しても全文を確保する。下部研究ノートは展開時に見出しをスクロール範囲へ戻し、上端の切れを防ぐ。タイトルで保存がない場合は、無効な「つづきから」の直下に「保存がありません」と表示する。既存の配色・フォント・画面構成は維持した。

飽和食塩水は実験台と共通の25℃ Auto/Pitzer平衡で調製する。時間経過で全容器の周囲熱交換は続くが、非加熱容器から水は蒸発しない。自然蒸発は未実装。所見は未較正のゲーム上の閾値であり、実測の官能・吸湿・濁りの予測とは区別する。旧モデル保存の移行は従来どおり対象外。

`tools/capture-challenge.sh --prefix m61` で新しいPNGを分離保存できる。撮影は一時XDG_DATA_HOMEで開始するため保存なしのタイトルを再現でき、ユーザーの保存と既存m6画像を維持する。

### M6.1 最終検証

| コマンド | 最終結果 |
| --- | --- |
| `cargo test --workspace` | 成功、192件・失敗0（core85 / lab48 / research26 / challenge26 / gdext7、doctest込み） |
| `cargo clippy --workspace --all-targets -- -D warnings` | 成功、警告0 |
| `cargo fmt --check` | 成功 |
| `tools/test-godot.sh` | 成功、M2-G PASS / M5 564 checks / M5.2 418 checks / M6-UI 538 checks |
| `tools/capture-challenge.sh --prefix m61` | 成功、実描画PNG 13枚 |
| `git diff --check` / `bash -n tools/capture-challenge.sh` | 成功 |

WSLg / Mesa llvmpipeの1280×720で撮影し、以下の要求5画面を目視確認した。指示薬説明の非重複・全文表示、下部ノート見出しの上端、保存なしの理由、検査報告の非漏洩を確認した。未検証はWeb/Windows実機、実マウスによる全操作、長時間・大量記録の性能で、既存の制約を継承する。

| PNG | 確認内容 |
| --- | --- |
| [m61-challenge-failed.png](screenshots/m61-challenge-failed.png) | 全量乾固77.80 ± 0.12質量%、不合格、3種の品質所見 |
| [m61-challenge-passed.png](screenshots/m61-challenge-passed.png) | 分別・洗浄後99.00 ± 0.12質量%、合格、定性的所見 |
| [m61-measurement-tab.png](screenshots/m61-measurement-tab.png) | 測定履歴を開いても指示薬説明が重ならない |
| [m61-bench-notebook-expanded.png](screenshots/m61-bench-notebook-expanded.png) | 下部ノートの展開見出しと本文 |
| [m61-title-no-save.png](screenshots/m61-title-no-save.png) | 無効な「つづきから」と「保存がありません」 |

上記の±は標準不確かさu。合否はNaCl純度と提出量の条件によるため、合格側にも独立した濁りの所見がある。残り8枚は `m61-{request,request-hint,challenge-unsubmitted,flame-test,wet-filter,wash-crystals,timed-evaporation,notebook}.png`。既存m6画像は変更していない。

変更範囲はchallengeの公開レポート・内部品質モデル/データと検証、LABの試薬調製と回帰、gdextの公開境界回帰とAPI文書、gameの課題/実験台/タイトル/ノート登録文言・テスト・撮影、toolsの撮影prefixと保存隔離、本書とchallenge/M6.md、m61画像13枚。core / researchは変更していない。追加素材・ライブラリ・購入・commitはなく、今回の受入条件に未解決事項はない。
