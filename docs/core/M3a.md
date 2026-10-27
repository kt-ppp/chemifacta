# Phase 0 / M3a — 濃厚塩水・気液平衡・温度連成

作成・取得・検証日: **2026-10-27**。M2を変更せず、溶媒水の質量を基準にした平衡APIを追加した。UI・装置の時間発展・核生成速度は対象外。固定した検証系を扱うもので、全化学の再現やPHREEQC完全互換を主張しない。

## 実施内容とAPI互換性

| モジュール | 追加APIと用途 |
| --- | --- |
| `pitzer` | `PitzerDatabase::builtin/from_phreeqc`、`evaluate/evaluate_strict`。質量モル濃度から個別イオンγ、浸透係数、水活量を計算。係数・出典行の照会、Aφ(T)も公開 |
| `brine_data` | `BrineDatabase::builtin/from_toml/log10_k/evaluate`。温度依存定数、固相定義、原反応・出典・欠損理由、各定数の範囲と警告 |
| `brine` | `BrineInput::water(Mass, &ElementTable)`、`BrineOptions`、`ActivityModel::{Ideal,Davies,Pitzer}`、`equilibrate`。固液・酸塩基・気液平衡を溶媒kg基準で同時に解く |
| `brine` | `GasBoundary::{None, Open{co2,nh3}, Closed{volume}}`。圧力はPa、有限気相の体積はm³。初期気相は在庫のCO₂(g)/NH₃(g) |
| `brine` | `evaporate_water`。指定した溶媒水だけを分離し、残液入力と分離水在庫を返す等温の物質操作。蒸発速度・潜熱を計算したとは扱わない |
| `brine_thermal` | `adiabatic_equilibrate`。温度ごとに平衡を再計算し、標準部分モル量の加算近似でH収支の根を求める |

既存の`aqueous::{equilibrate,AqueousInput,SolverOptions,ActivityModel}`、`EquilibriumDatabase`、`ThermoDatabase`、M1の公開型・署名・定数・意味を維持した。旧`aqueous::ActivityModel`へ列挙値を追加すると下流の網羅matchを壊すため、Pitzerを含む選択は**新しい`brine::ActivityModel`**で行う。M2のIdeal/Daviesは従来通り25 ℃・希薄体積基準で、新APIには明示的な移行が必要。

M2入力の`volume`をkgへ読み替えない。`BrineInput`に全在庫と温度を渡し、明示H₂O(l)在庫から溶媒質量を算出する。`BrineResult`は`molalities`、`activities`、`log10_gammas`、`water_activity`、`solvent_mass`、pH、I、SI、全在庫、気相分圧、開放系の符号付き交換量、警告を返す。密度の検証済み経験式を追加していないため、**`solution_volume=None`**としmol/Lを推測しない。

```rust
use chemifacta_core::{
    brine::{BrineInput, BrineOptions, equilibrate},
    brine_data::BrineDatabase, element::ElementTable,
    pitzer::PitzerDatabase, species::{Phase, Species},
    units::{AmountOfSubstance, Mass},
};

fn saturated_salt() -> Result<(), Box<dyn std::error::Error>> {
    let elements = ElementTable::builtin()?;
    let data = BrineDatabase::builtin()?;
    let activity = PitzerDatabase::builtin()?;
    let mut input = BrineInput::water(Mass(1.0), &elements)?;
    input.inventory.set_amount(
        Species::parse("NaCl", Phase::Solid, &elements)?,
        AmountOfSubstance(8.0),
    )?;
    let result = equilibrate(&input, &data, &activity, &elements,
                             &BrineOptions::default())?;
    assert!((result.molalities["Na+"] - 6.1).abs() < 0.15);
    assert!(result.solution_volume.is_none());
    // 成功時だけ呼出側の装置在庫を result.inventory へ更新する。
    Ok(())
}
```

## 出典・分類・取得物

一次配布物を取得し、記憶から定数を補わなかった。詳細な式、全値、行番号、ハッシュ、ライセンスと独立計算手順は [`data/M3a-pitzer-sources.md`](../../data/M3a-pitzer-sources.md)、[`data/M3a-thermodynamic-sources.md`](../../data/M3a-thermodynamic-sources.md) に残した。

- USGS PHREEQC本体commit **`875716e9163a34d00bfcfdfbe80b44145e67fa3f`**、[pitzer.dat原本](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/database/pitzer.dat)を無改変で`data/pitzer.dat`に保存。37225 bytes、SHA-256 `3640e62aee63a118f800b115b46a2760576e63e05e1792022315a28f75dbe9bb`。M2データベースcommitのpitzer.datともバイト一致。
- 同commitの[phreeqc.dat原本](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/database/phreeqc.dat)を`data/brine-phreeqc.dat`に保存。54091 bytes、SHA-256 `df235e45a50080ee94beccaa7c6b927de23cb8cc192373e4348edf69645e95e2`。pitzer.datにないNH₄⁺解離とNH₃(g)を明示して補完した。
- `data/brine-equilibria.toml`に原20反応と正規化した20定数を格納。分析式がある場合は298.15 Kでも明示logKに優先するPHREEQC規約を守る。M2の定数値は置換しない。
- Pitzer係数は**経験モデルの評価パラメータ**、溶解・解離定数は**出典で評価された熱力学データ**。定数反転・反応加算は代数変換。ソフトウェア上限、未収録相互作用のゼロ化、理想気体、理想加算エンタルピーは**明示した近似**であり、新たな実測値ではない。
- 取得日はすべて2026-10-27。原本に不確かさ・混合物ごとの検証範囲がない場合は欠損のままとし、0や推測の精度保証を付けない。

既存`data/PHREEQC-UserRightsNotice.txt`を引き継ぐ。原配布へのアクセス・改変の明示・通知同梱・Parkhurst/Appelo/USGSへの謝辞を維持する。追加依存クレート、アセット購入、契約、外部問い合わせ、コミットはなし。

## 化学ネットワーク・固相・気相

溶存種はH⁺、OH⁻、Na⁺、K⁺、Mg²⁺、Ca²⁺、Cl⁻、SO₄²⁻、HSO₄⁻、CO₂、HCO₃⁻、CO₃²⁻、NH₃、NH₄⁺、MgOH⁺、MgCO₃(aq)。Na/K/Mg/Ca/Cl/S/C/Nを保存成分とし、H/Oと電荷も返却前に検証する。非対応の酸化還元・有機種・他イオンは拒否する。

利用可能な11固相: **halite、sylvite、gypsum、anhydrite、mirabilite、thenardite、epsomite、carnallite、nahcolite、natron、calcite**。水和数を元素収支とIAPのaw指数の両方へ入れる。既定候補は先頭4相。他相は`enabled_solids`へIDを追加する。初期固相を入れる場合もその相を有効にする。研究済みフラグ・種晶の有無で平衡を禁止しない。

CO₂(aq)はPHREEQCの見かけ炭酸第1解離に対応する種であり、真のH₂CO₃との個別水和を解かない。Henry則は`γ_i*m_i=H_i*f_i`、Hはmol/(kg-water atm)。25 ℃はH_CO₂=0.0342568232、H_NH₃=62.5495350。全無機炭素・全NHxをHenryの中性種濃度と混同しない。Pa→atmは101325で除算する。

開放系は指定した中性種の活量を固定し、結果の元素変化をCO₂/NH₃の符号付きmolとして返す。供給量を無限在庫として勝手に保存済みと扱わない。指定しない気体は閉じた成分として保持する。指定分圧は有限・正・1 atm以下。0分圧の完全ストリッピング極限は未対応でエラー。

有限気相は`n_g=pV/(RT)`を質量収支へ含め、液・固・気の合計を保存する。フガシティ≈分圧、理想気体、圧力補正なし、気相水蒸気なしを警告する。多成分全圧のEOS、蒸発凝縮フラッシュ、沸騰判定は対象外。

## 解法・保存則・有効範囲

主成分とH⁺の対数活量、溶媒kgの対数、活動固相の量を未知数とする。固定γ/awで元素成分・電荷・水に関する残差を解析Jacobianの減衰Newton法で解く。プロトン活量の二分法で初期値を作り、SI/非負固相量で活動集合を更新する。最も過飽和の相から追加し、同じ成分の水和物を矛盾して同時選択しにくくする。外側でPitzerまたはDaviesを再計算し、γ/awを0.4ずつ減衰更新、2e−11 dex以内まで反復する。活動集合の循環、特異Jacobian、線探索失敗、非有限値、反復上限はエラー。

水は独立の有限在庫。水の解離・炭酸生成・加水分解・水和物の出入りを含む`O−2C−4S`収支を水量方程式に使い、Hを含む全元素と電荷を最終在庫から再集計する。開放CO₂はO−2Cを変えず、開放NH₃はOを変えないため、気体の出入りとも両立する。

| 項目 | 範囲・意味 |
| --- | --- |
| Pitzer温度 | 273.15〜373.15 K。PHREEQCの係数温度式と水物性相関を評価。原本に全混合物共通の実験保証範囲がないため結果で警告 |
| Pitzer濃度 | I=0 または1e−12〜12 mol/kg、総溶存molality≤24 mol/kg。数値ガード・アプリ上限であり普遍的な精度保証ではない。範囲外エラー |
| 温度式のある平衡定数 | 273.15〜373.15 K。元の実測範囲未記載は`UnspecifiedSourceTemperatureRange`として公開 |
| Nahcolite/Natron | 原固相に温度式もΔHもないため**298.15 Kのみ**。範囲外エラー |
| Mg加水分解 | 出典ΔHを使う一定反応Hのvan’t Hoff近似、専用警告付き |
| Ideal/Davies | aw=1の希薄参照モデル。Daviesは298.15 K限定、I>0.5で外挿警告 |
| 体積・密度 | 未計算。水物性相関はAφ用で、塩水密度モデルの代用にしない |
| 保存則 | 返却前の元素チェック2e−9 mol＋2e−9相対、電荷はNewton残差と規模を考慮。テストでは質量も照合 |
| 決定論 | BTreeMap・固定順序。同じデータ・バイナリ・環境でf64ビット再現。CPU/libm/コンパイラ差のビット一致は未保証 |

`data_warnings`は実際に使った定数ごとの構造化警告。`warnings`にはPitzerの未収録相互作用とモデル近似を返す。Pitzer単体の`evaluate_strict`は未収録経験項があるとエラーにする。通常評価はPHREEQC同様その項を0とするが、警告を必ず返し、完全なパラメータがある場合と区別する。

## 断熱連成の近似と欠損

`brine_thermal::adiabatic_equilibrate(input, equilibrium_db, pitzer_db, thermo_db, elements, options, heat)`は、入力全在庫の`H_in(T_in)`と、各試行温度で**平衡を解き直した**`H_out(T, composition(T))`の差を二分法で解く。heat=0で断熱、正は入熱。全入口・各試行出口種にHf/Cpを要求し、欠損を0・水のCpで埋めない。残差許容差1e−6 J、温度分解能の終端では1e−5 Jを上限とする。

熱はM2/NBS標準部分モルHfと一定Cpの加算。既存データの保守的な**288.15〜308.15 K（15〜35 ℃）**を維持し、化学定数の0〜100 ℃範囲と区別する。過剰・希釈・混合エンタルピーを省略し、濃厚塩水の熱量精度を検証済みとは扱わない。NBS熱データとPHREEQCのKは別評価であり、厳密に整合した単一Gibbsデータセットではない旨も結果に付ける。

有限体積気相では内部エネルギーU、開放気相では流入出Hが必要なので、この断熱APIは`GasBoundary::None`のみ受理する。CO₂(aq)、NH₃(aq)、HCO₃⁻、CO₃²⁻、Ca²⁺、Mg²⁺等のCp欠損や追加水和物の熱データ不足はエラー。したがって温度指定の多成分塩水平衡は可能だが、それらを含む全範囲の断熱塩水計算は現時点では行えない。標準Cpが揃う水・強酸塩基・NaCl等の局所計算を提供する。

## 検証結果

実行コマンド:

```sh
cargo test -p chemifacta-core --locked
cargo clippy -p chemifacta-core --all-targets --locked -- -D warnings
cargo fmt --check
```

最終件数・コマンド結果は本書末尾に記録する。途中の型推論とClippy書式警告は修正済み。UI/Godot/Wasm/Steam、性能ベンチマーク、未収録化学系への網羅的実測比較は未実行。

| 検証 | 出典・許容差・結果 |
| --- | --- |
| NaCl平均γ± | 1m=0.657234、6m=0.990918。代表文献値0.66/1.0に各0.02/0.05以内。固定PHREEQCパラメータの独立二元式とも照合 |
| Halite飽和 | 25 ℃で6.129105 mol/kg、aw=0.752885。約6.1±0.15 mol/kg。独立PHREEQC 6.129227565との差0.000123、許容0.002 mol/kg |
| KCl温度依存 | 25 ℃4.791153、75 ℃6.624434 mol/kg。代表溶解度4.8/6.7に各0.5以内、増加比>1.25。温度式自体を独立60桁計算と照合 |
| 海水類似系の等温濃縮 | 初期1kg水、Na0.485/K0.0106/Mg0.055/Ca0.0108/SO4 0.0293/Cl0.5686 mol。残水0.3kgでgypsum初析出、0.09kgでhalite。元試料＝残系＋分離水を保存。炭酸・生物なしの検証組成 |
| CO₂開放系 | log10(P/atm)=−3.5、25 ℃。pH5.652904708、DIC1.305605069e−5 mol/kg。独立PHREEQCの5.652904635724/1.305602988363e−5にpH2e−6、DIC5e−11 mol/kg以内 |
| 有限CO₂/NH₃ | 気相各0.001mol、液水0.5kg、headspace0.001m³。Henry残差相対1e−10以内、元素・質量・電荷を保存 |
| 水和物 | Mirabilite0.01molの全溶解で水約0.1molを溶媒へ移す。水も含め全元素を保存 |
| 炭酸アンモニア塩水 | NaCl6mol、NH₃/CO₂各0.5mol、水1kgでNahcolite0.3359mol。**相互作用不足を警告するモデル例で、Solvay工程の定量実測保証ではない** |
| 断熱中和連成 | 水0.2kg、H⁺/OH⁻各0.01mol、Ideal。T=298.817396K、H残差約6e−7J。同温度で平衡を再計算して組成一致、欠損Cpはエラー |
| 再現性・保存 | 固相・CO₂開放/有限気相・アンモニア・Mg錯体の16入力を再実行し、全在庫/γ/活量/SI/分圧/交換量/pH/aw/I/水量のビット一致。断熱のT/Hも反復ビット一致 |
| 境界・不正値 | 0/100 ℃両端、I/温度範囲外、欠損、非中性入力、非有限値、無効気相/蒸発量、反復数0、不正データを確認 |

独立PHREEQCは公式release assetを一時領域でビルドし、固定pitzer.datを渡して実行した。release/package名は3.9.0-17591、バナーはPHREEQC_3.8.9であるため混同せず、取得URL・tarball/実行ファイルハッシュと全入力・出力をdata内に保存した。初期純水は`pH 7 charge`で電荷中性に合わせた。ソルバーを外部実行へ依存させておらず、自動テストの実行にPHREEQCのインストールは不要。

## 残るデータ・次段階

- **Thermonatrite/NH₄Cl固相**は固定原本に不在。`missing_reason`を公開し欠損エラー。別データセットを整合性未検証のまま混ぜない。
- **濃厚NH₄⁺/NH₃のPitzer相互作用不足**。NH₄⁺はDebye–Hückelと電荷混合項、中性NH₃は未収録短距離項0の近似。M12の定量的収率・循環設計には一次データと独立比較を追加する。
- Nahcolite/Natronの温度式、追加固相および既存種のCp、濃厚溶液の過剰H/Cp、気相を含むエネルギーモデルが必要。これらを整備してから広い温度範囲の断熱工程・蒸発潜熱・フラッシュへ進む。
- 全11固相の定義/収支は検証したが、全多成分相図・全温度での準安定相・核生成速度を検証したわけではない。未知の速度や体積は確定しない。
- M3装置側は成功結果だけを在庫へ反映し、開放交換量と分離水を履歴へ残す。M6では元素収支・水量・観測情報を区別して使い、化学組成を分析前から無条件に表示しない。
- 外部アセット・有料物なし、デザイン仕様の変更なし。ルートCargoファイル・lab/Godot/game・他docsは編集していない。Cargo実行時の共有lock再解決と他ワーカーによるルート/lab変更は同時作業として区別する。

## 変更ファイル

```text
crates/chemifacta-core/src/lib.rs
crates/chemifacta-core/src/brine.rs
crates/chemifacta-core/src/brine_data.rs
crates/chemifacta-core/src/brine_thermal.rs
crates/chemifacta-core/src/pitzer.rs
crates/chemifacta-core/tests/brine_data.rs
crates/chemifacta-core/tests/brine_equilibrium.rs
crates/chemifacta-core/tests/pitzer.rs
data/pitzer.dat
data/brine-phreeqc.dat
data/brine-equilibria.toml
data/M3a-pitzer-sources.md
data/M3a-thermodynamic-sources.md
data/pitzer-oracle.pqi
data/pitzer-oracle.tsv
data/brine-reference.pqi
data/brine-reference.tsv
data/brine-reference.out
docs/core/M3a.md
```

## 最終検証記録（2026-10-27）

- `cargo test -p chemifacta-core --locked`: **85件成功、失敗0、無視0**。既存53件＋追加32件（Pitzer12、温度データ9、塩水/気液/熱連成11）。
- `cargo clippy -p chemifacta-core --all-targets --locked -- -D warnings`: 成功、警告0。
- `cargo fmt -p chemifacta-core --check`: 成功。コーディネーターより並行作業時の所有範囲の完了判定として指定されたコマンド。
- `cargo fmt --check`: 最終実行はworkspace全体で成功。途中は並行M3bの未整形で失敗し、所有外は編集せず担当者へ通知した。
- `git diff --check -- crates/chemifacta-core data docs/core/M3a.md`: 成功。

既存の公開API実装を変更した箇所はなく、lib.rsへの新モジュール公開のみ追加。2補助ワーカーの出典・コード・検証結果を親ワーカーが確認し、両者の完了後に上記全体検証を実行した。画像・素材・有料物・デザイン変更なし。
