# NUC1b.1 — 実験台の接続（lab の Operation・研究ノート・Godot の鍵）と β・γ の放出

2026-12-07 / Worker（Claude Code）。ブランチ `pet1a-petroleum`、NUC1b（c816455）の次。方針：[nuc1-nuclear.md](../design/nuc1-nuclear.md)、中核：[NUC1a.md](NUC1a.md)、測定：[NUC1b.md](NUC1b.md)。**線引き（兵器に関わるものは扱わない）は守る**：扱う核種は NUC1a の 50 核種のまま。画面の文言は作っていない。

## コーディネーターの答え
- **天然のトリウムは Th-232 だけ**にした（`data/nuclear/nuclides.toml` の Th-232 の存在度 100 %、Th-230 の存在度なし。`tools/gen-nuclides.py` にも同じ上書きを入れた）。**Th-230 はウランの量から崩壊で出る**：`natural("U")` を 5×10⁷ 年進めた試料で Th-230 / U-238 の放射能の比が 1.000±10⁻³（試験）。NUC1a の試験（`natural_uranium_composition`）を新しい値に更新した。

## 作ったもの

| 項目 | 場所 |
|---|---|
| β・γ のデータ（33 核種）と生成スクリプト | `data/nuclear/radiation.toml`、`tools/gen-radiation.py`、`nuclear/radiation.rs` |
| 空気の光子の係数 | `data/nuclear/air-photon.toml`（Hubbell 1969、下の「出典」） |
| 計数管・電離箱・検電器が β・γ を見る応答 | `nuclear/measure.rs`（`expected_response`） |
| 崩壊＋定数の当てはめ | `measure::fit_half_life_with_floor` |
| 実験台の lab 接続：8 つの Operation、Unit 3 つ、`Lab::new_nuclear`、再生の選択 | `chemifacta-lab/src/nuclear.rs`、`model.rs`、`lib.rs` |
| 研究ノート（`PlayerOperation` の往復、検出器の器具表、記録の単位） | `chemifacta-research/src/operation.rs`、`record.rs`、`verification/*` |
| Godot の鍵の境界（文言なし） | `chemifacta-godot/src/nuclear_session.rs`（`NuclearSession`） |
| 試験 | core `nuc1b_measure.rs`（20 本）、lab `nuc1b1_nuclear.rs`（3 本）、research `nuc1b1_nuclear.rs`（2 本）、godot `nuclear_session` の単体 1 本 |

## β・γ の模型（出典・推算・暫定・簡略化）

| 項目 | 内容 | 区分 |
|---|---|---|
| データ | 1 回の崩壊あたりの絶対強度（%）。β⁻ の枝：端点・平均エネルギー・強度（1 % 以上）。γ・X 線：エネルギー・強度（0.5 % 以上）。落とした分は平均エネルギーの合計（`omitted_*_mean_kev`）。読み込みで「放出エネルギー ≤ Q」を検査（全核種で通る）。β の強度の合計は崩壊の枝と 90〜102 % で一致（Ac-228 は ENSDF が 95 %、残りは強度なし） | ENSDF（IAEA NDS 経由） |
| 除外 | **Pa-234（基底状態）は ENSDF の行が二重で β の合計 133 %**。推測で規格化せず、除外した（放射能は `unmodelled_bq` に出る。天然ウランでは Th-234 の崩壊の 0.16 %）。転換電子・オージェ電子は入れていない | 簡略化 |
| β の透過 | μ ＝ 17·E_max^−1.14 cm²/g（軽い吸収体の経験式）、ただし Katz–Penfold の飛程 R ＝ 412·E^(1.265−0.0954 ln E)（>2.5 MeV は 530E−106）mg/cm² を超えたら 0。空気の隙間も面密度（1.2 mg/cm²/cm）で数える。試料の β の自己吸収は無視 | 経験式・記憶から、**頁で未確認** [暫定] |
| β の計数 | 2π の半分 ×（窓と吸収体を抜けた分）× 効率 1 | 設定値 |
| β の電離 | 気体に入った β 1 個あたり min(平均エネルギー、2.0 MeV cm²/g × 空気の密度 × 深さ) を落とす | 暫定 |
| γ の計数 | 点線源の逆二乗（距離＝隙間＋深さ/2、最小 1 cm）× 管の面積 5 cm² × 吸収体の透過 × 効率 1 % | 暫定 |
| γ の電離 | 荷電粒子平衡：フルエンス × E × μ_a/ρ（空気）× 空気の密度 × 容積。μ_a/ρ は Hubbell 1969 の Table 1.-7（10 keV〜10 MeV、対数補間） | Hubbell 1969 |
| γ の吸収体の透過 | exp(−μ/ρ · 面密度)。μ/ρ は Table 1.-4 の窒素 0.765 ＋ 酸素 0.235（アルゴンは省略）。**Z が大きい吸収体（A_eff>40）は γ があるとき断る**（`measure.out_of_range`：`gamma_high_z_absorber`）。鉛の遮へいは NUC1f | 簡略化 |

**現象の確認**：Th X の液を計数管で毎日数える（β・γ も数える）と、Ac-228 の β と γ が一定の部分として残り、単純な指数では半減期が合わない（5.4 日）。**定数つきの当てはめ**（3 日目以降、24 日）で Ra-224 の 3.63 日に **5 % 以内**で一致する（core・lab の試験）。検電器・電離箱は α が桁違いに大きく、β・γ は小さい。

## 出典の変更（コーディネーターの指示）
**空気の光子の係数は NIST の XCOM（SRD 126）から取っていたが、MET1a の決定 5 に従い、コミットの前に撤去した（履歴にも残していない）。** 公有の政府刊行物 **Hubbell 1969（NSRDS-NBS 29）** の頁の画像（Table 1.-4 は p. 10、Table 1.-7 は p. 20）で値を確かめて写した（NIST の古い NBS の報告書の公開の複製、デジタル化は Internet Archive）。窒素・酸素の列は頁の画像で 25 のエネルギーを読んだ。Table 1.-7 の空気の「μ_a/ρ」列（質量吸収係数）を μ_en の代わりに使う（1 MeV で 0.0280、XCOM の μ_en は 0.0279 で 1 % 以内）。`docs/process/NUC1.md` に「NIST SRD 126 を使う」旨の記述が残るが、**使わない**ことに決めた。ENSDF の β・γ はそのまま（IAEA NDS の LiveChart API、汎用の User-Agent、プロジェクト名や利用者の情報は送っていない）。

## lab の Operation（鍵と単位）
`InstallNuclearDetector`（器具を設置。研究のフラグではない）、`ReceiveNuclearSample`（天然のウラン／トリウムの mol と年齢）、`SeparateNuclearSample`（元素ごとの割合、3600 秒かかり、その間も崩壊する）、`WaitNuclear`、`MeasureNuclearBackground`、`MeasureNuclearSample`、`CalculateNuclearNet`（プレイヤーの数値だけから）、`FitNuclearHalfLife`（同、定数つきも）。器具の ID：`nuc-electroscope`・`nuc-ionization-chamber`・`nuc-geiger-counter`。単位（`Unit`）：`PerSecond`（計数率）、`VoltPerSecond`（検電器）、`Ampere`（電離箱、既存）、`Second`（半減期）。測定には読み・統計の不確かさ・3σ の最大誤差だけを入れ、**真の計数率は返さない**。断るとき bench は変わらず、`LabError::Invalid` の文の先頭が鍵（`measure.not_equipped: …`）。

## 画面の鍵の一覧（文言はコーディネーターが書く。ここには作っていない）
NUC1b.md の鍵に加えて、Godot の境界が返す鍵：`measure.unknown_instrument`（知らない器具の ID）、`measure.unknown_sample`、`measure.invalid_parameter`（JSON が読めない）。Godot の `NuclearSession`：`open_bench`・`operation_seconds`・`run`（読みか断りの鍵）・`export_record`・`restore_record`。戻りは `{ok, seconds, readings:[{instrument, sample, time_s, value, unit, uncertainty}]}` または `{ok:false, error:{kind:"nuclear", key}}`。

## 古いセーブと実験の記録
基準のコミット `f4bd224`（作業を始める前）の一時の作業ツリーを `/dev/shm` に作り、そこで鉛の炉の台（`SampleLot`＋`AssayLead`）とアルミニウムの台（`PrepareSmelterBath`）の実験の記録を書いた（計 14 KB）。今の版で：
- **同じ操作で作った記録がバイト単位で一致**（`Bench` に足した `nuclear` と `Unit` の新しい値は、使わなければ保存の形に現れない）。
- **古い記録を読み込み、再生し、保存し直したバイト列も一致**。
- 一時の作業ツリーは消した。台帳の内容のハッシュは変わっていない（台帳に触れていない）。世界のセーブは `Bench` を介さない型で、触っていない。

## 試験の範囲（ディスクの決まり）
core `--test all nuc1`、lab `--lib --test all`（198）、research `--test all`（133）、godot `--lib nuclear_session`、clippy（core・lab・research・godot、`--all-targets -D warnings`）、`cargo fmt --check`、`python3 tools/check-ui-text.py` が通った。全体の確認（`tools/test-rust.sh`、Godot の w 系）はコーディネーターが行う。

## 未確認・[未決定]・次
- β の吸収・飛程の式、空気の阻止能 2.0 MeV cm²/g、γ の効率 1 %、窓・不感時間などの設定値は**暫定**（出典の頁で未確認）。教科書か原論文で確かめる。
- 検出器の γ 応答は単純化（壁の効果・エネルギー依存の効率なし）。鉛などの遮へいと被ばくの線量は NUC1f（線量は呼び出し側が与える設計のまま）。
- Godot の画面（NUC1c）、`work/panel.rs` の「記録の方法」の名前（`record_method`）は未着手（記録の方法の文言が決まってから）。
- ENSDF の Pa-234（基底状態）の β の強度が合わない原因は未調査。
