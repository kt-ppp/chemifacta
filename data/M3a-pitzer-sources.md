# M3a Pitzer：一次資料・計算法・検証

作成・取得・検証日：2026-10-27。`src/pitzer.rs` と `tests/pitzer.rs`、本書、`data/pitzer*` が担当範囲。平衡種分布・相選択・ガス・熱収支は別担当。本APIは与えられた **mol/kg 溶媒水** から活量係数と水活量を評価する。mol/L 溶液ではない。

## 固定原本と利用条件

- USGS PHREEQC一次ソース配布：[phreeqc-dev/phreeqc3](https://github.com/phreeqc-dev/phreeqc3)。旧USGS URLから現在のプロジェクトへリダイレクトされる。
- データ更新コミット：[`875716e9163a34d00bfcfdfbe80b44145e67fa3f`](https://github.com/phreeqc-dev/phreeqc3/commit/875716e9163a34d00bfcfdfbe80b44145e67fa3f)、コミッター日時 **2026-01-05T23:40:05Z**。APIのファイル履歴で固定した。
- [原ファイル固定URL](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/database/pitzer.dat) → **`data/pitzer.dat` は37225 bytesの未変更原本**。
- SHA-256：`3640e62aee63a118f800b115b46a2760576e63e05e1792022315a28f75dbe9bb`。
- M2の固定配布物 [`usgs-coupled-subtrees/phreeqc3-database@a7414b402658942ec706e8f751ac0878229add67/pitzer.dat`](https://raw.githubusercontent.com/usgs-coupled-subtrees/phreeqc3-database/a7414b402658942ec706e8f751ac0878229add67/pitzer.dat) も取得し、**全バイトが同じSHA-256**であることを確認。データ改版によるM2との相違はない。

原本コメントの一部はUTF-8以外のdegree sign等を含む。`include_bytes!` で埋め込み、解析用の一時文字列だけ `String::from_utf8_lossy` にする。数値はASCII、コメントは解析対象外。原本をUTF-8へ変換保存していない。

既存の [`PHREEQC-UserRightsNotice.txt`](PHREEQC-UserRightsNotice.txt)（[USGS原文](https://water.usgs.gov/water-resources/software/PHREEQC/Phreeqc_UserRightsNotice.txt)）に従い、無償利用・複製・改変・配布、通知の引継ぎ、原配布物へのアクセス、改変の明示、謝辞、無保証等の条件を保持する。PHREEQCの著者 D. L. Parkhurst、C. A. J. Appelo、およびUSGSに謝意を表する。USGSの本ゲームへの推奨・保証を意味しない。

**CHEMIFACTAによる変更（2026-10-27）**：原データを変更せず、対象種の行を読み取る新しいRust実装を作成。PHREEQCの計算法・Harvie Chebyshev数表・水の相関式を、ローカル状態・固定評価順序・検証付きAPIに適合させた。後述のAvogadro定数と水密度近似は原計算との差異。PHREEQC全体の移植・完全互換を主張しない。

## 式と一次実装

[PHREEQC PITZER入力説明](https://water.usgs.gov/water-resources/software/PHREEQC/documentation/phreeqc3-html/phreeqc3-37.htm)、[Parkhurst & Appelo (2013), USGS TM 6-A43](https://pubs.usgs.gov/tm/06/a43/)と、その説明が参照するPlummer et al. (1988), USGS WRI 88-4153の係数規約に従う。各原著の実測値を独自に再評価したという意味ではなく、**USGS配布ファイル・式・実装との照合**を行った。

数値計算法の一次実装：[固定 `src/pitzer.cpp`](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/src/pitzer.cpp)の `calc_pitz_param`, `pitzer`, `G`, `GP`, `ETHETAS`, `ETHETA_PARAMS`、[固定 `src/utilities.cpp`](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/src/utilities.cpp)の `calc_dielectrics`, `calc_rho_0`。内部は自然対数、最終段でln(10)で割る。

```text
I = 1/2 Σmi zi²;  Z = Σmi |zi|;  b = 1.2;  Tr = 298.15 K
P(T) = a0 + a1(1/T-1/Tr) + a2 ln(T/Tr) + a3(T-Tr)
       + a4(T²-Tr²) + a5(1/T²-1/Tr²)
g(x) = 2[1-(1+x)exp(-x)]/x², x = α sqrt(I)
I dg/dI = -2[1-(1+x+x²/2)exp(-x)]/x²
Bca = β0 + β1 g(α1 sqrt(I)) + β2 g(α2 sqrt(I))
Cca = Cφ / (2 sqrt(|zc za|))
Φij = θij + Eθij(I)
F = -Aφ[sqrt(I)/(1+b sqrt(I)) + (2/b)ln(1+b sqrt(I))]
    + ΣcΣa mc ma B'ca + Σlike-pairs mi mj Eθ'ij
```

共通の `zi²F` に、二成分 `2mj B`、C項 `mj Z C` と共通 `|zi|Σmc ma C`、同符号対 `2mj Φij`、三成分ψ、neutral-ion λ、neutral-cation-anion ζを加える。β1の既定αは一価を含む対で2、2–2対で1.4。β2は対象の1/2価の対で12。CaCl₂・NaHCO₃のβ2も原実装通り計算する。`-alphas` の明示上書きも読める。

EθとそのI微分は、θ行の有無にかかわらず全同符号・異価数の対へ計算する。同価数なら厳密に0。`xij=6 Aφ zi zj sqrt(I)`、`Eθ=zi zj[J(xij)-J(xii)/2-J(xjj)/2]/(4I)`、JとxJ'は固定原実装の42係数・2領域Chebyshev近似。gと微分の小さいxは6次Taylor展開で桁落ちを避ける。

浸透圧項の和Sは、Debye–Hückel項、`mc ma(β0+β1exp(-α1√I)+β2exp(-α2√I)+ZC)`、`mi mj(θ+Eθ+I Eθ')`、ψ・λ・ζの積を含む。`φ=1+2S/Σmi`、`aw=exp(-Σmi φ/55.50837)`。CO₂–CO₂自己λは原配布物の規約でlogγに2mλ、Sにm²λ/2を加える。水分子数55.50837 mol/kgはPHREEQC規約を維持。

AφはBradley & Pitzer (1979)の比誘電率相関、Wagner & Pruss (2002)の飽和水密度式、PHREEQCの1 atm密度補正から計算し、25 ℃では **0.3914461671**。SIの正確なN_A=6.02214076e23を用い、PHREEQCの旧値6.02252e23とはわずかに異なる。密度への蒸気圧補正は純水aw=1で計算し、水活量との密度反復を省略した。溶液密度・体積・圧力依存活量を提供するものではない。

## APIと範囲

```rust
PitzerDatabase::builtin() -> Result<PitzerDatabase, PitzerError>
PitzerDatabase::from_phreeqc(&str) -> Result<PitzerDatabase, PitzerError>
db.evaluate(&BTreeMap<String, f64>, Temperature) -> Result<PitzerResult, PitzerError>
db.evaluate_strict(&BTreeMap<String, f64>, Temperature) -> Result<PitzerResult, PitzerError>
db.parameter(InteractionKind, &[&str]) -> Option<TemperatureCoefficients>
db.parameter_source_line(InteractionKind, &[&str]) -> Option<usize>
```

対応キー：`Na+ K+ Mg^2+ Ca^2+ H+ Cl- SO4^2- OH- HCO3- CO3^2- NH4+ CO2 NH3 HSO4- MgOH+ MgCO3`。`Ca+2` 等の表記は入力APIでは拒否し、原データ読取り時だけ正規化する。水は溶媒のためマップへ入れない。

結果：`log10_gammas`（渡されたキー全て、0 mol/kgプローブを含む）、`water_activity`、`ionic_strength`、`osmotic_coefficient`、`missing_interactions`。

- **実装ガード**：T=273.15〜373.15 K、1 atm固定、I=0または1e-12〜12 mol/kg、全溶質量≤24 mol/kg。CHEMIFACTAの数値的な計算範囲であり、全対の全域で実験精度を保証する範囲ではない。各原著の完全な適用範囲・不確かさは未評価。
- I>0かつ1e-12未満の拒否は、Eθの経験近似をI²で割る際の桁落ちを避けるため。I=0の純水・中性溶質は評価可能。
- molalityは有限・非負。範囲外、未対応種、NaN/∞、非物理的φ≤0またはaw≤0/>1は型付きエラー。値をクリップせず、理想モデルへの自動切替もしない。
- 電気的中性の検証・修正はしない。Newton等の非中性試行組成を評価でき、物理的最終解の電荷・元素収支は呼出側の責務。入力マップを変更しない。
- 単独イオンγは **MacInnes変換なしのPitzer規約**。規約依存の単独イオン活量と平均塩活量を区別する。
- 固定配列順序とBTreeMap/BTreeSetのみ使用。グローバル可変状態・乱数・unsafe・実行時ネットワークなし。実装に`unwrap()`、`expect()`、`panic!()`なし。異なるCPU／libm／Rust版のビット同一性は未保証。

## 欠落パラメータ

原本には **NH₄⁺／NH₃のPitzer行がない**。MgCO₃等の中性錯体も相互作用が欠ける。`evaluate` は不足する経験項を0とする**明示的近似**を使い、影響する二成分、θ、ψ、λ、ζの族と種名を `missing_interactions` に返す。`evaluate_strict` は一つでもあれば `MissingInteractions`。電荷を持つ種のDebye–Hückel項・Eθは欠落行にかかわらず計算する。NH₄⁺を濃厚塩水で検証済みと呼ばない。

β行を少なくとも一つ持つ二成分対は、未指定βn/Cφを配布物の打切り規約として0にする。β行が全くない対は `binary beta/Cphi` と診断する。**明示された0の行**はデータありとし、未知と混同しない。中性種のμ/η等の高次項は未実装で、本固定データの対象種には該当行がない。カスタムDBの未対応PITZERブロックはエラーにする。

診断は正濃度種に加え、要求された0濃度プローブへ影響する欠落も含む。全量0で影響のない項は診断しない。中性種のμ/ηの完全網羅や不確かさ伝播は未対応。

## 公式PHREEQCとの独立照合

[公式release tarball](https://github.com/phreeqc-dev/phreeqc3/releases/download/v3.9.0/phreeqc-3.9.0-17591.tar.gz)を `/tmp` で `./configure`・`make -j4`。tarball SHA-256は `fda26290d96f6785e440c05217bf4b9fa9cd1efbf2fee155591e05b30165c6cd`。配布アセット名3.9.0-17591に対し、**コンパイル後の実際のバナーはPHREEQC_3.8.9 / October 13, 2025**であり、両者を区別する。外部実行ファイルは検証用一時環境だけで使い、プロジェクトの依存は追加していない。

- 入力 `pitzer-oracle.pqi`：MacInnes無効、NaCl 1m／6m、混合Na/K/Mg/Ca/Cl/SO₄/炭酸系25 ℃／75 ℃。
- 出力 `pitzer-oracle.tsv`：公式CLIのhigh precision USER_PUNCH出力を保存。種別molality・logγ、I、aw、DH_A、誘電率、水密度を保持。
- **公式CLIの平衡後molalityを本APIへ入力**して比較し、種分布ソルバーの相違と活量モデルの相違を分ける。
- 原CLIの「存在しない元素の種」へのmolality1e-99／logγ0はプローブではないため比較から除外し、存在する14種以内を照合。
- 最大差：Iは4.91e-13 mol/kg以下、|Δlog10γ|は7.1761e-5以下、|Δaw|は1.2646e-6以下。テスト許容差は1e-10、8e-5 dex、2e-6。
- 差の主因はAφの旧／SI Avogadro定数とaw依存の密度補正。CO₂のlogγは2.8e-14以内で一致。差をゼロにする経験的な補正は追加していない。
- 未変更原本冒頭の `.#` について原CLIが `Unknown input, no keyword has been specified` 警告を1件出したが4ケースとも完了。原本を警告抑制目的で修正しない。

再実行時のcwdは `/tmp` 等とし、`phreeqc.log` をリポジトリへ生成しない：

```sh
phreeqc /absolute/path/data/pitzer-oracle.pqi /tmp/pitzer-oracle.out /absolute/path/data/pitzer.dat
# cwdにpitzer-oracle-output.tsvを生成。
```

## 検証結果

`cargo test -p chemifacta-core --locked --test pitzer` **12件成功**、`cargo clippy -p chemifacta-core --locked --all-targets -- -D warnings` 成功。対象2ファイルへのrustfmt成功。workspace同時変更中の初回`--locked`はlock更新待ちで拒否されたため、同一ソースを一時crateで検証後、親が整合した実workspaceでも再実行した。

検証：NaCl平均γ（1m=0.657234／6m=0.990918）、水活量、6項温度式と独立二成分式、0濃度H⁺/OH⁻、極限希釈、欠落NH₄⁺/NH₃、明示0と未指定の区別、全16種の決定論・入力不変、不正DB・範囲外・非有限値、混合塩Gibbs–Duhem関係（0／25／75 ℃）、外部CLI4ケース。

本APIは組成を一切変えず、反応や物質移動を起こさない。平衡・元素・エネルギー収支は呼出側の責務。UI／画像／Godot／Wasm／性能ベンチマークは対象外・未実行。相・logKは別担当との所有権調整により実装していない。コミット・購入・外部投稿なし。
