# M3a 鹹水平衡データ: 出典・反応方向・温度範囲

取得・抽出日: 2026-10-27。CodexによるUSGS PHREEQC配布データの選択、式表記の統一、反応方向の換算であり、PHREEQC全体や全化学系の再実装ではない。M2の25 ℃定数を変更せず、独立した温度依存データ層を追加した。

## 固定した一次配布物

親ワーカーのPitzer活量データと同じ [PHREEQCソースコミット `875716e9163a34d00bfcfdfbe80b44145e67fa3f`](https://github.com/phreeqc-dev/phreeqc3/tree/875716e9163a34d00bfcfdfbe80b44145e67fa3f) に固定する。下表のハッシュは無改変の取得バイト列全体に対するSHA-256。

| 原配布ファイル | 保存・使用 | bytes | SHA-256 |
| --- | --- | ---: | --- |
| [database/pitzer.dat](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/database/pitzer.dat) | `data/pitzer.dat` はPitzer担当ワーカーが保存。本担当は上書きせず、別途取得して同一ハッシュを確認 | 37225 | `3640e62aee63a118f800b115b46a2760576e63e05e1792022315a28f75dbe9bb` |
| [database/phreeqc.dat](https://raw.githubusercontent.com/phreeqc-dev/phreeqc3/875716e9163a34d00bfcfdfbe80b44145e67fa3f/database/phreeqc.dat) | 無改変の原本を `data/brine-phreeqc.dat` に保存。NH₄⁺解離とNH₃(g)のみ抽出使用 | 54091 | `df235e45a50080ee94beccaa7c6b927de23cb8cc192373e4348edf69645e95e2` |

当初M2と同じデータベース用サブツリーコミット `a7414b402658942ec706e8f751ac0878229add67` も取得した。pitzer.datは上表とバイト一致。サブツリー版phreeqc.dat（54151 bytes、SHA-256 `5b80d45c989cd1db7aab485e198321ba550d5902be8097c8be26d85ba03da278`）とはフッ化物関連等に差があるが、採用するNH₄⁺・NH₃(g)の式・係数は同じ。M3aではソースを同じ本体コミットに揃えた。

`data/brine-equilibria.toml` は本プロジェクトによる抽出・変換物で、原ファイルではない。元の反応・行番号・log_k・解析式・ΔH・注記、原本URL・コミット・取得日・長さ・ハッシュを保持する。実行時ネットワーク取得はなく、組込みTOMLを `include_str!` で読む。

PHREEQC [User Rights Notice](https://water.usgs.gov/water-resources/software/PHREEQC/Phreeqc_UserRightsNotice.txt) は既存 `data/PHREEQC-UserRightsNotice.txt` に保存されている。無償の使用・複製・改変・配布、改変の明示、通知の同梱、原配布物へのアクセスと著者・USGSへの謝辞等の条件に従う。謝辞: PHREEQC authors David L. Parkhurst and C.A.J. Appelo、およびU.S. Geological Survey。USGSによる製品推奨・性能保証を意味しない。購入・契約・外部への問い合わせは実施していない。

## 温度式と標準状態

[USGS SOLUTION_SPECIES](https://water.usgs.gov/water-resources/software/PHREEQC/documentation/phreeqc3-html/phreeqc3-50.htm)、[USGS PHASES](https://water.usgs.gov/water-resources/software/PHREEQC/documentation/phreeqc3-html/phreeqc3-36.htm)、[USGSデータ入力概要](https://water.usgs.gov/water-resources/software/PHREEQC/documentation/phreeqc3-html/phreeqc3-5.htm) に従う。

```text
log10 K(T) = A1 + A2*T + A3/T + A4*log10(T) + A5/T² + A6*T²
T: kelvin; 末尾の未記載係数は0。

解析式がないが明示ΔHがある場合:
log10 K(T) = log10 K(298.15)
             + ΔH/[R ln(10)] * [1/298.15 - 1/T]
R = 8.31446261815324 J/(mol K)
```

解析式がある場合、**298.15 Kでも明示log_kより優先**する。ΔH・明示log_kと解析式の差を補正するためのオフセットは加えない。これは明示25 ℃値を採用したM2との意図的な違いである。van't Hoff式は一定反応エンタルピーの近似であり、ΔCpを推測しない。ΔHのkcal→Jは×4184、kJ→Jは×1000。

活量は `a_i = γ_i m_i/(1 mol/kg-water)`。純固相活量=1。水の活量は水解離、炭酸第1段、加水分解、水和物溶解で省略しない。圧力補正、密度補正、Pitzer相互作用係数の算出はこのモジュールの対象外。出典の基準圧力1 atmを使用し、1 barへの移用や高圧への無補正適用を実測の再現と呼ばない。

全体のソフトウェア上限は **273.15〜373.15 K、両端を含む**。選択した原エントリには数値的な実験検証温度範囲がなく、この上限をUSGSが保証する適用範囲とは扱わない。解析式・van't Hoff式を使う各項には `UnspecifiedSourceTemperatureRange` 警告を返す。Mg加水分解にはさらに `ConstantEnthalpyApproximation` を返す。温度式もΔHもないNahcoliteとNatronは **298.15 Kだけ**を受理し、`ReferenceTemperatureOnly` を返す。温度式のない定数を任意温度に固定流用しない。

## 酸塩基・錯体・Henry定数

「原値を確認」はUSGS配布エントリと照合した意味であり、全原著を再評価したという意味ではない。不確かさの記載がない値へ不確かさ0や推測幅を付けていない。

| ID | 正規化した反応・意味 | 元ファイル行・換算 | log10 K at 298.15 K |
| --- | --- | --- | ---: |
| `kw` | H₂O → H⁺ + OH⁻、K=aH·aOH/aw | pitzer129–133、6係数式 | −13.9947515422 |
| `ka_carbonic_1` | CO₂(aq) + H₂O → H⁺ + HCO₃⁻ | pitzer134–139 の1プロトン会合 **−** 140–146 の2プロトン会合 | −6.3414641502 |
| `ka_carbonic_2` | HCO₃⁻ → H⁺ + CO₃²⁻ | pitzer134–139 の逆 | −10.3392543785 |
| `ka_ammonium` | NH₄⁺ → H⁺ + NH₃(aq) | phreeqc305–311、3係数式。pitzerには窒素系なし | −9.2442193948 |
| `ka_bisulfate` | HSO₄⁻ → H⁺ + SO₄²⁻ | pitzer147–152 の逆 | −1.9877752975 |
| `mg_hydrolysis` | Mg²⁺ + H₂O → MgOH⁺ + H⁺ | pitzer184–186、log_k=−11.809、ΔH=15.419 kcal/mol | −11.809 |
| `mg_carbonate` | Mg²⁺ + CO₃²⁻ → MgCO₃(aq) | pitzer187–192 の解析式 | 2.9280951479 |
| `henry_co2` | CO₂(g) → CO₂(aq) | pitzer477–483 の6係数式 | −1.4652529137 |
| `henry_nh3` | NH₃(g) → NH₃(aq) | phreeqc1248–1253 の5係数式 | 1.7962240856 |

炭酸第1段の原累積式は CO₃²⁻+2H⁺→CO₂+H₂O。反転して1段の会合を加えると、CO₂+H₂O→H⁺+HCO₃⁻。したがって `K1=a_H*a_HCO3/(a_CO2*a_water)`。CO₂はPHREEQCの溶存炭酸リザーバーで、真の分子H₂CO₃だけの定数ではない。真の水和平衡やCO₂/H₂CO₃を別々に解く追加定数は推測しない。

Henryの関係は `γ_i*m_i = H_i*f_i`。Hの単位は **mol/(kg-water atm)**、fはatm単位の気体フガシティ。元の熱力学K自体は標準状態に対して無次元で、数値をこの単位付きHとして表している。25 ℃のHはCO₂=`0.0342568231999`、NH₃=`62.5495350168`。CO₂のHにHCO₃⁻/CO₃²⁻を、NH₃のHにNH₄⁺を含めない。中性種活量係数は呼出側の責務。`f≈p_partial` とする場合は理想気体近似なので `IdealGasFugacityApproximation` を公開する。Paをatmに変換せず直接代入しない。1 atm=101325 Pa。

NH₃をphreeqc.datから補ったことは、濃厚塩水でのNH₃の中性種相互作用やNH₄⁺のPitzerパラメータが完全に揃ったことを意味しない。データ層は不足する活量係数を捏造せず、ソルバー側で対応範囲・近似を示す必要がある。

## 固相

全てpitzer.datを使用し、PHREEQCの別データセットの鉱物定数へ黙って置き換えない。全元素・電荷の収支をデータ読込み時に検証する。水和物の `water_coefficient` は生成する水のmol/mol-solidで、IAPはその指数でawを含む。

| ID | Formula | products（係数付き） | water | 温度 law | 原行 |
| --- | --- | --- | ---: | --- | --- |
| `halite` | NaCl | Na⁺ + Cl⁻ | 0 | 解析式 | 336–340 |
| `sylvite` | KCl | K⁺ + Cl⁻ | 0 | 解析式 | 433–437 |
| `gypsum` | CaSO₄·2H₂O | Ca²⁺ + SO₄²⁻ | 2 | 解析式 | 331–335 |
| `anhydrite` | CaSO₄ | Ca²⁺ + SO₄²⁻ | 0 | 解析式 | 207–211 |
| `mirabilite` | Na₂SO₄·10H₂O | 2Na⁺ + SO₄²⁻ | 10 | 解析式 | 382–385 |
| `thenardite` | Na₂SO₄ | 2Na⁺ + SO₄²⁻ | 0 | 解析式 | 447–450 |
| `epsomite` | MgSO₄·7H₂O | Mg²⁺ + SO₄²⁻ | 7 | 解析式 | 304–308 |
| `carnallite` | KMgCl₃·6H₂O | K⁺ + Mg²⁺ + 3Cl⁻ | 6 | 解析式 | 268–272 |
| `nahcolite` | NaHCO₃ | Na⁺ + HCO₃⁻ | 0 | **298.15 Kだけ** | 389–392 + 134–139 |
| `natron` | Na₂CO₃·10H₂O | 2Na⁺ + CO₃²⁻ | 10 | **298.15 Kだけ** | 393–395 |
| `calcite` | CaCO₃ | Ca²⁺ + CO₃²⁻ | 0 | 解析式 | 263–267 |

Nahcolite原式はNaHCO₃→Na⁺+H⁺+CO₃²⁻、logK=−10.742。CO₃²⁻+H⁺→HCO₃⁻の解析式を加え、公開する生成物をNa⁺+HCO₃⁻へ統一した。25 ℃は `−10.742 + 10.3392543785 = −0.4027456215`。原固相logKに温度式・ΔHがないため、この正規化も25 ℃以外を禁止する。Natronは原logK=−0.825のみ。

Thermonatriteとammonium_chloride（NH₄Cl固相）は両方の固定原本にエントリがなく、`phases()` に入れない。`log10_k()` はMissingエラーを返し、`missing_reason()` で理由を照会できる。NH₄Clの水溶液の存在と、その固相の温度依存飽和定数を取得できたことを混同しない。

pitzer.dat の多くの解析式は末尾参照3（Appelo, 2015, Applied Geochemistry 55, 62–71）を引用し、CalciteはEllis1959 / Plummer and Busenberg1982も明記する。エントリのこの注記を保持した。式がない固相の温度係数をその論文から推測・外挿して追加していない。準安定水和物・相間の安定性・核生成速度はこの定数表だけでは保証しない。

## 公開インターフェース

モジュールは `chemifacta_core::brine_data`。新規依存なし。

```rust
BrineDatabase::builtin() -> Result<BrineDatabase, BrineDataError>
BrineDatabase::from_toml(&str) -> Result<BrineDatabase, BrineDataError>
db.log10_k(id: &str, temperature: Temperature) -> Result<f64, BrineDataError>
db.evaluate(id, temperature) -> Result<ConstantEvaluation, BrineDataError>
db.warnings(id) -> Result<Vec<BrineDataWarning>, BrineDataError>
db.temperature_range(id) -> Result<Range, BrineDataError>
db.henry_mol_kg_atm(gas: &str, temperature: Temperature) -> Result<f64, BrineDataError>
db.phase(id) -> Option<&Phase>
db.phases() -> impl Iterator<Item = &Phase>
db.get(id) -> Option<&BrineConstant>
db.iter() -> impl Iterator<Item = &BrineConstant>
db.sources() -> impl Iterator<Item = &BrineSource>
db.source_reactions() -> impl Iterator<Item = &SourceReaction>
db.missing_reason(id) -> Option<&str>
```

`henry_mol_kg_atm` のgas引数は `"co2"` / `"nh3"`。`Phase` の公開フィールドは `id:String`、`formula:String`、`products:Vec<(String,f64)>`、`water_coefficient:f64`。productsの文字列はM1の化学式文法（Mg^2+、SO4^2-等）で、H₂Oはproductsには含めない。全固相の定数IDは固相IDと同一。

`ConstantEvaluation` はlog10_kとwarningsを持つ。log10_k単独の便利APIを使う呼出側もwarningsを確認・表示できる。範囲外はOutsideTemperatureRange、欠損はMissing、非有限値はNonfinite、不正TOML・反応不足・非有限係数・重複・不均衡固相は読込み時エラー。BTreeMapと固定したterms順序を使い、温度式の和を非決定的なコンテナ順序に依存させない。

## 検証

2026-10-27実行: `cargo test -p chemifacta-core --test brine_data --locked` **9件成功、失敗0**。`cargo clippy -p chemifacta-core --test brine_data --locked -- -D warnings` と、専有する2 Rustファイルへの `rustfmt --edition 2024 --check` も成功。初回の統合コンパイルでは親ワーカー作業中のbrine.rsの型推論エラーを確認・通知し、その修正後に9件すべて通過した。

- KClの0/25/50/100 ℃のlogKを60桁Decimalで別計算した値と3e−13 dex以内で比較。解析式優先と第6係数を検証。
- CO₂/NH₃の0/25/100 ℃Henry Hを独立の高精度計算と照合、絶対差2e−11 mol/(kg atm)以内。
- 炭酸2段・硫酸の反転と温度依存、Nahcoliteへの会合反応加算、水解離第6係数、アンモニウム式の回帰値。
- 11固相すべての元素・電荷と水和水収支。基準温度で全固相定数が有限。
- 273.15/373.15 K両端、微小範囲超過、NaN/∞/0/負温度の拒否。Nahcolite/Natronは298.15 Kから微小に離れても拒否。
- 欠損固相・未知ID・未知気体・不正TOML・非有限係数・ソース参照欠損・温度law欠損・不均衡式を拒否。
- 選択した原20反応について、保存原本の行範囲から解析係数と明示log_kを全照合。両ソースの固定コミットを確認。
- Mgの加水分解/錯体と近似警告、温度範囲警告、気体フガシティ・標準圧力警告。

## 独立PHREEQC実行による参照値

Pitzer担当ワーカーが一時領域にビルドした公式CLIを共有して使用。取得物は [公式release asset phreeqc-3.9.0-17591.tar.gz](https://github.com/phreeqc-dev/phreeqc3/releases/download/v3.9.0/phreeqc-3.9.0-17591.tar.gz)、取得tarball SHA-256=`fda26290d96f6785e440c05217bf4b9fa9cd1efbf2fee155591e05b30165c6cd`。configureのpackage versionは3.9.0-17591だが、実行バナーは **PHREEQC_3.8.9 / October 13, 2025** であり両者を区別して記録する。今回使ったLinux実行ファイルSHA-256=`d4ae93e76e590a5117156470852770d5e777656c5420ee8e9bcbe434c80c2439`。リポジトリの依存・ビルド設定へPHREEQCを追加していない。

入力 `data/brine-reference.pqi`、selected output原文 `data/brine-reference.tsv`、標準計算出力原文 `data/brine-reference.out` を保存。固定した上記pitzer.datをCLI第三引数へ指定した。再実行例は、出力先の一時ディレクトリを作業ディレクトリとして `phreeqc /absolute/path/data/brine-reference.pqi brine-reference.out /absolute/path/data/pitzer.dat`。TSVは相対名 `brine-reference.tsv` に出力される。

入力の **`pH 7 charge`** は初期純水を電荷中性にし、実際のpHを6.997375758157へ調整する。pH7を固定した入力は、このデータのpKw=13.9947515422では微小な正味電荷を持ち、CO₂平衡の比較に約1.18e−4 pHの系統差を作る。最初の比較でこの条件差を見つけ、保存した最終入力・出力では全ケースを電荷中性に揃えた。

| ケース（25 ℃・初期水1 kg） | PHREEQC実行値 |
| --- | --- |
| CO₂(g) log10フガシティ/atm=−3.5、十分なリザーバー | pH=`5.652904635724`、全無機炭素=`1.305602988363e−5 mol/kg-water` |
| 同上の分配 | CO₂=`1.083294283566e−5`、HCO₃⁻=`2.223041033639e−6`、CO₃²⁻=`4.601433593067e−11 mol/kg-water` |
| Haliteを1 mol供給 | 全溶解、Na/Cl=`1.000000000657 mol/kg-water`、SI=`−1.946183813614` |
| Haliteを10 mol供給 | Na/Cl=`6.129227564788 mol/kg-water`、固相残量=`3.870772430140 mol`、SI=`−4.122480135038e−12` |

1 kg水への食塩1 molだけでは飽和に足りないため、10 mol供給との対照を残した。親ソルバーのCO₂比較値pH=`5.652904708057063`、DIC=`1.3056050694963786e−5 mol/kg`との差は、それぞれ約7.23e−8 pH・2.08e−11 mol/kg。これらを完全一致と呼ばず、PHREEQCの微小水量変化・フガシティ処理・活量処理の詳細との差を含む比較とする。個別の誤差寄与の切り分けは未実施。

実行は正常終了。無改変pitzer.dat先頭行の `.#` に対して **Unknown input, no keyword has been specified** の警告1件が出る。原本のバイトハッシュを保つためその行を編集せず、出力にも警告を残した。計算エラーや収束失敗はない。TSVの `-999.999` はPHREEQCの未存在種/無定義SI等の番兵値で、物理的な活量として使わない。

ソルバー全体の多成分平衡、気体在庫、断熱連成、Pitzer活量係数、UI/Godot/Wasm、外部実測への精度照合は本データ担当の対象外。全中核の統合検証は親ワーカーが担当する。画像・デザイン・追加アセットなし。
