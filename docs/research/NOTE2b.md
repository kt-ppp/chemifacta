# NOTE2b — 研究ノートの不具合の直し

> **日付**：2026-11-30 / **ブランチ**：`pet1a-petroleum`（ec274c1 から）
> **設計**：[note2-verification.md](../design/note2-verification.md)（段階 N2b） / **調査**：[NOTE2a.md](NOTE2a.md)

**研究の決まり（`assess_claim`）は変えていない。** 保存の形も変えていない。NOTE2a の 6 章の (2)（主張の文を仮説にする）は、設計の決定 7 のとおり N2c で行う。

## 直したこと

### (1) 実験画面の「再現」の基準（A1）

10 画面（冶金・窯業・肥料・油脂・電気・有機・食塩・高圧・ゴム・染色）が同じ部品 [study_column.gd](../../game/scripts/study_column.gd)（新）の `reproduction_baseline` を使う。基準は次の順で選ぶ。

1. **検証に数えられた、いちばん新しい検証の証拠。**
2. なければ、いちばん新しい検証の証拠（理由に「基準が検証されていない」が出る）。
3. 検証の証拠もなければ、今までどおり最初の証拠（染色の画面は検証の欄がないので、ここになる。理由が画面に出る）。

### (3) 限界の理由を画面に出す（A4）

研究の列の段階の下に、**いちばん新しい証拠の限界の理由**を「△ 理由」で出す（薄い字の行。名前は `HpLimits` のように画面ごと）。同じ理由は 1 回だけ出し、限界がなければ行を隠す。**文は中央の研究ノートの既存の文のまま**で、新しい文は作っていない。

### (4) 画面の操作だけで届く試験

`sandbox_smoke_test.gd` の `note2()`（部分の名前 `note2`）。

- 流れ：高圧の画面で「合成と滴定」を基準にし、滴定だけの作業で検証し、もう一度滴定して画面の「再現実験」を結ぶ → **再現性確認済み**。
- **仮説は中央の研究ノート画面の欄とボタンを操作して入れる**（API は使わない）。実験画面で仮説を自動で入れる直し (2) は N2c なので、N2b の時点で画面の操作だけで届くのは、この形になる。
- 仮説の前は、高圧の画面に「仮説がまだ登録されていません。」が出ることも確かめる。
- **高圧の画面だけ基準を元（最初の証拠）に戻すと、この試験は落ちる**ことを確かめた。落ち方は `BaselineNotValidated`・`ConditionsDiffer`・`ObservableMismatch`（確かめたあと戻した）。

この流れは、同じ出口のガスを量り直す形で、版 1 の決まりの穴（B1）を通っている。N2c の版 2 では通らないので、N2c で試験を作り直す。

### (5) 名指しの試験がなかった限界

`tests/all/research.rs` に 6 件を足し、次の 8 つをそれぞれ名指しで確かめた：`NotSupporting`、`BaselineNotSupporting`、`PredictionMismatch`、`InvalidControl`、`NoHypothesis`、`UnitMismatch`、`PilotRecordRequired`、`ReproducibilityRequired`。

## N2b では直らないこと（N2c で扱う）

- **A2**：再現は手順の完全一致（容器の番号まで）を求めるので、画面から届くのは、容器を新しく作らない操作（滴定のやり直しなど）だけ。
- **A3**：実験画面には仮説の欄がないまま。
- B1〜B6 の決まりの穴。

## 検証

DISK の決まりに従い、触ったクレート（research の試験）と、画面の変更が及ぶ Godot のスイートを流した。

| 確認 | 結果 |
|---|---|
| `cargo test -p chemifacta-research --lib --test all` | 2＋87 合格、1 除外 |
| `cargo clippy -p chemifacta-research --all-targets -- -D warnings`、`cargo fmt --all -- --check` | 合格 |
| `python3 -B tools/check-ui-text.py` | 合格（3,794 鍵。文言は足していない） |
| `tools/test-godot.sh --only check-ui-text,text,notebook,sandbox` | すべて成功（text 3,794、notebook 559、sandbox 2,672（700 秒。上限 900 秒）） |

画面の撮影はしていない（画面の形と文言の決定は N2d）。
