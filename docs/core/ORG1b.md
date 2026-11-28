# ORG1b — 分子の構造グラフと、検証済みの反応の記録の器

> **日付**: 2026-11-29 / **作業ブランチ**: `org1b-structure`  
> **設計**: [org1-organic.md](../design/org1-organic.md)（決定 1〜7、段階 ORG1b）  
> **調査**: [ORG1a.md](../process/ORG1a.md)（3 章の接続点、4 章のデータ案と反応の記録の表、6 章の保存則と性能）  
> **台帳**: [LEDGER1a.md](LEDGER1a.md)・[LEDGER1a-classes.md](LEDGER1a-classes.md)・[LEDGER1b.md](LEDGER1b.md) / **基本仕様**: [AGENTS.md](../../AGENTS.md)（4.2、8 章）、[DISK1.md](../perf/DISK1.md)

---

## 1. 実装の範囲と構成

1. **分子の構造グラフと台帳検査（`crates/chemifacta-core/src/ledger.rs`）**
   - `Structure` に `graph: Option<MolecularGraph>` を追加。
   - `GraphAtom`：元素記号 `element`（`ElementTable` で検証）、同位体質量数 `isotope: Option<u16>`（指定時は $A \ge Z$ を検査）、形式電荷 `formal_charge: i32`、結合水素数 `hydrogens: u32`、立体配置 `stereo: Option<AtomStereo>`（要るときのみ）。
   - `GraphBond`：結合端点 `atoms: [usize; 2]`、結合次数 `order: u8`（1〜3）、芳香族フラグ `aromatic: bool`、二重結合立体配置 `stereo: Option<BondStereo>`（`E` / `Z` / `Cis` / `Trans`、要るときのみ）。
   - 照合用メタデータ：`source`、`chebi_id`、`smiles`、`inchi`、`inchi_key`。SMILES・InChI は照合用の欄であり、表記の揺れで台帳の正準 ID や構造グラフ同型判定を変えない。
   - `MolecularGraph::validate`：原子・元素の実在性、同位体質量数、自己ループ・重複結合・範囲外端点の拒否、二重結合以外の `BondStereo` 拒否、連結性（単一連結成分）、有機主要元素（H, C, N, O, F, Cl, Br, I）の形式電荷つき原子価整合、およびグラフから集計した元素組成 `composition()` と正味電荷 `net_charge()` が `Structure.formula` と完全一致することを検査。
   - `MolecularGraph::is_isomorphic_to`：明示的な天然存在比・中性 H 原子ノードの折り畳み、芳香環結合の Kekulé 単複交替に対する不変性、原子ラベル（元素・同位体・形式電荷・水素数・立体）・結合ラベル（非芳香族結合次数・芳香族フラグ・立体）を保つグラフ同型判定。
   - `Ledger::from_packs`：構造グラフを持つ全レコードについて、グラフ出典 `graph.source` が台帳に存在し `Permission::Cleared` であること、および `graph.validate` が通ることを必須化。

2. **台帳パックと最初の 12 物質＋位置異性体 3 種（`data/ledger/org1b.toml`、`data/ledger/identities.toml`、`crates/chemifacta-core/src/ledger/packs.rs`）**
   - 出典 `chebi`（EMBL-EBI Chemical Entities of Biological Interest、CC BY 4.0、`permission = "cleared"`）を `data/ledger/org1b.toml` に記録。
   - 最初の 12 物質（段 1 `Priority::One`）：
     - 既存の正準レコード 5 種（`identities.toml`）：`substance.benzene`（ベンゼン、`C6H6`、`l`）、`substance.toluene`（トルエン、`C7H8`、`l`）、`substance.naphthalene`（ナフタレン、`C10H8`、`s`）、`substance.anthracene`（アントラセン、`C14H10`、`s`）、`substance.phenol`（フェノール、`C6H6O`、`s`）。あわせて既存水溶液モデルの `species.legacy_077`（`C2H4O2(aq)` 酢酸）および `species.legacy_078`（`C2H3O2-(aq)` 酢酸イオン）にも ChEBI 構造グラフを付与。
     - 新規の正準レコード 7 種（`org1b.toml`）：`substance.methanol`（メタノール、`CH4O`、`l`）、`substance.acetic_acid`（酢酸、`C2H4O2`、`l`）、`substance.acetone`（アセトン、`C3H6O`、`l`）、`substance.aniline`（アニリン、`C6H7N`、`l`）、`substance.nitrobenzene`（ニトロベンゼン、`C6H5NO2`、`l`、ニトロ基の $\text{N}^+$ と $\text{O}^-$ 形式電荷つき）、`substance.alizarin`（アリザリン、`C14H8O4`、`s`）、`substance.indigo`（インジゴ、`C16H10N2O2`、`s`、中央 $\text{C=C}$ 二重結合の `stereo = "e"` つき）。
   - ニトロトルエン位置異性体 3 種（`org1b.toml`）：ORG1a 3 章の案に従い、一般名枠 `candidate.c16_058`（ニトロトルエン）は `Kind::Family`・`Priority::Two` のまま維持し、o/m/p 異性体に別々の正準構造 ID（`substance.o_nitrotoluene`、`substance.m_nitrotoluene`、`substance.p_nitrotoluene`、いずれも `Priority::Two`、式 `C7H7NO2`）を付与。
   - 未知・未測定有機残分の留保用材料レコード `material.unidentified_organic_residue` および名前空間 `org1` の `[[bindings]]` 15 件を追加。

3. **既存の式・相キー（`species.rs`）との対応と有機ロット（`crates/chemifacta-core/src/organic.rs`）**
   - `Phase`（`s`, `l`, `g`, `aq`）に `Serialize` / `Deserialize` を実装。
   - `OrganicLot`：正準構造 ID と相の組 `(record, Phase)` ごとの物質量を持つ `components: Vec<OrganicComponent>` と、未同定の残りを保持する `unidentified: Vec<UnidentifiedComposition>`、および保存互換ヘッダ `ledger: Option<LedgerStamp>`。
   - `OrganicLot::from_legacy_species`：台帳の `legacy_species` に明示結合された一意な既存種（78 種：水、硫酸、硝酸、既存水溶液ソルバが酢酸と定義する `C2H4O2(aq)` 等）のみを正準構造 ID へ結び、異性体が複数あり一意に決まらない式・相（`C7H7NO2(l)`、`C3H6O(l)`、`C2H4O2(l)` 等）は任意の異性体へ推測せず、`unidentified` に元の式・相・元素量・電荷・質量を明示的に保持する。
   - `OrganicLot::from_metallurgy_lot`：`MET1b-2` 等の既存 `metallurgy::lot::Lot` から、確定化学種（`substance.benzene` 等）を `components` へ、タール等の元素組成マトリクス（`Component::Matrix`）および元素未報告の灰分等（`Component::Unresolved`）を `unidentified` へ保存則を保って変換する。
   - `OrganicLot::save_toml` / `OrganicLot::load_toml`：`LedgerStamp` を付与して保存し、ヘッダを持たない旧セーブや同一スキーマ（`ledger-1`）で内容ハッシュが異なるセーブを読み込んで再保存時に現在のスタンプへ更新する。未来・未知の版（`ledger-2` 等）や台帳に存在しない構造 ID の参照は拒否する。

4. **反応の記録の形、仮説の分離、逆引き実行器（`crates/chemifacta-core/src/organic.rs`）**
   - `ReactionClass`：ニトロ化（`Nitration`）、スルホン化（`Sulfonation`）、ハロゲン化（`Halogenation`）、還元・水素化（`ReductionHydrogenation`）、酸化（`Oxidation`）、エステル化（`Esterification`）、アミノ化・アルキル化（`AminationAlkylation`）、縮合（`Condensation`）、ジアゾ化・カップリング（`DiazotizationCoupling`）の 9 列挙。反応を自動生成する規則ではなく設備・観察の共通語彙。
   - `VerifiedReactionRecord`（ORG1a 4 章の表の 4 区分）：
     - **同一性と収支**：安定 `id`、`version`、`class`、`reactants`、`catalysts`、`media`（すべて `SpeciesRef { record, phase }`）、競合枝を含む経路 `pathways: Vec<ReactionPathway>`（符号付き化学量論 `SignedStoichiometryTerm`、任意の原子対応 `AtomMapEntry`、標準反応エンタルピー `standard_enthalpy_j_per_mol: Option<f64>`）。登録時に全経路の元素収支・電荷収支および構造グラフ上の原子対応を検査。
     - **観測と適用範囲（`ReactionObservationScope`）**：`temperature_k`、`pressure_pa`、`residence_time_s`、`composition_range` / `composition_unit`、`equipment_kind`、`scale`（`Lab` / `Pilot` / `Industrial`）、`catalyst_state`、`feed_mixing_notes`、`measured_lot`、`analytical_method`、`detection_limit`、`replicates`、`uncertainty`、`source`、`locator`、`permission`。数値の未報告（`ReportedValue::Unreported`）と報告されたゼロ（`ReportedValue::ReportedZero { unit }`）と実数値（`ReportedValue::Value { value, unit }`）を型で区別。
     - **応答の型（`ReactionResponse`）**：`ResponseModelKind`（`MeasuredNode` / `ValidatedInterpolation` / `IndustrialAggregate` / `RateLaw`）、制限反応物 `limiting_reactant`、転化率 `ConversionSpec`（分母は `YieldDenominator::LimitingReactantFed` 必須）、経路別選択性 `PathwaySelectivity`（分母は `YieldDenominator::LimitingReactantConsumed` 必須）、単離収率 `IsolatedYieldSpec`（分母は `YieldDenominator::LimitingReactantFed` 必須、反応器内生成率 $\text{conversion} \times \text{selectivity}$ を超える値を拒否し、速度や平衡の代用にしない）、基準 `YieldBasis`（`Mole` / `Carbon` / `Mass`）、選択性の和が $1$ 未満のときの未測定副生流の留保先 `unmeasured_retention_record`。
     - **採否の区分**：`classification: Evidence`（`LEDGER1b` と共通）、評価済みフラグ `evaluated: bool`、レビュー済みフラグ `reviewed: bool`。物理実行器への登録は `reviewed == true` かつ `permission == Permission::Cleared`（出典も `Cleared`）の記録のみを受理。
   - `ReactionHypothesis`：予測の根拠 `rationale`、不確かさ `uncertainty_notes`、確かめる観測 `verifying_observations` を持つ独立の型。`VerifiedReactionRegistry::from_catalog` は `Verified` と `Hypothesis` を分離し、仮説は実行器に登録されない。
   - `VerifiedReactionRegistry`：必要な反応物の `(record, Phase)` から反応インデックスへの逆引き表 `by_reactant` を構築。`candidate_reactions` はロット内の活性種（`mol > 0`）だけから逆引きし、反応物・触媒・媒体がすべて揃う候補だけを反応 ID の固定順で返す（台帳全体を走査しない）。
   - `ConservationAudit`：実行前後（単離時は単離生成物ロット＋母液ロットの合算）で元素別物質量・総質量・総電荷・未分解質量・熱エネルギー（$\Delta H_{\text{rxn}} = Q_{\text{ext}}$、熱化学未確定時は `EnergyAudit::PendingThermochemistry` または `require_thermochemistry = true` での保留拒否）を監査する。
   - 段階 ORG1b の指示に従い、反応の記録は試験用の固定データ（`crates/chemifacta-core/tests/all/org1b_organic.rs` 内）で器を検証し、ゲームの同梱データ（`data/`）には未確認の反応データを入れていない。また、画面と Godot の境界は作っていない。

---

## 2. 出典と許諾

### 2.1 台帳に収録した構造出典（`data/ledger/org1b.toml`）

- **出典 ID**: `chebi`
- **書誌・提供元**: Chemical Entities of Biological Interest (ChEBI), EMBL-EBI (`https://www.ebi.ac.uk/chebi/`)
- **利用条件・許諾**: Creative Commons Attribution 4.0 International (`CC BY 4.0`, `permission = "cleared"`).
  - 原文抜粋（`https://www.ebi.ac.uk/chebi/about`、2026-11-29 確認）：`"The data on this website is available under the Creative Commons License (CC BY 4.0)"`
- **収録した 16 件の ChEBI レコードと API 応答（JSON / V2000 MOL）の SHA-256**:

| 台帳 ID | 名称 | ChEBI ID | 式 | 電荷 | 相 | 段 | JSON SHA-256 | V2000 MOL SHA-256 | Standard InChIKey |
|---|---|---|---|---:|---|---|---|---|:---|
| `substance.benzene` | benzene | `CHEBI:16716` | `C6H6` | 0 | `l` | 段 1 | `276dd2632c186e079ddd487125ebbd207499e11ba12dea8338d54ddc97823fe3` | `f3a9f045a889f79227a2a81886c7cbbdbe47e06b888cb38bee28966232d85c30` | `UHOVQNZJYSORNB-UHFFFAOYSA-N` |
| `substance.toluene` | toluene | `CHEBI:17578` | `C7H8` | 0 | `l` | 段 1 | `b89f83c8df5cbbe3c394a429b0399108f5f91419eebcc026936fd3e6720908b1` | `c195aeb153e0dd48acf8bcf078ad008327f73e5b34740543a9f0a2dec29148eb` | `YXFVVABEGXRONW-UHFFFAOYSA-N` |
| `substance.naphthalene` | naphthalene | `CHEBI:16482` | `C10H8` | 0 | `s` | 段 1 | `cb12390d7b4708c5890ba17a24c984f27d59461d44f17fcc475709383b2e47e9` | `79b797c5559d79aa060c2774474ab581efeb5979e7f91e06b381a96c57bd2ee0` | `UFWIBTONFRDIAS-UHFFFAOYSA-N` |
| `substance.anthracene` | anthracene | `CHEBI:35298` | `C14H10` | 0 | `s` | 段 1 | `db6625e9f5537517d9167934f6ec9ba8ebc100012af5a7fd077d981bc4f1a799` | `f6066b49d80cfa4b4a7ff99e0e80e52240c9770eb6d653c46bb0275112016ce8` | `MWPLVEDNUUSJAV-UHFFFAOYSA-N` |
| `substance.phenol` | phenol | `CHEBI:15882` | `C6H6O` | 0 | `s` | 段 1 | `eba8f1b4b9d2a0108a3f15df0bc9a38e9522a309ac0edb99f846bdc5a8e458bc` | `7d5ee794f1eab869192bc7aa91eada8af09ccc0f86778b8adf9e5b619daa5c03` | `ISWSIDIOOBJBQZ-UHFFFAOYSA-N` |
| `substance.methanol` | methanol | `CHEBI:17790` | `CH4O` | 0 | `l` | 段 1 | `bd42741dc32aa894632b47466724e5bb5c7c99f2a4139d79d69611755227fe0a` | `50c3b7208f9f7e7e60104c3675369df10d8b677adc8423230a83deb837ffb9d3` | `OKKJLVBELUTLKV-UHFFFAOYSA-N` |
| `substance.acetic_acid` / `species.legacy_077` | acetic acid | `CHEBI:15366` | `C2H4O2` | 0 | `l` / `aq` | 段 1 | `db3b3651d06f19972bdd4fb989202c4d47a6910de0a67b54598df91b94060614` | `ee27dbd21b852e213f6a1d651e0aeedea5f5e3664ba1a1d96273b7e643c69cef` | `QTBSBXVTEAMEQO-UHFFFAOYSA-N` |
| `species.legacy_078` | acetate | `CHEBI:30089` | `C2H3O2-` | -1 | `aq` | 段 1 | `c5334574919e96bf81a4f7b110d20dc8218493c548009f6196b0189f4e27247a` | `00d7973c9335e285b35714ca41e2715350618746798f88101c16622854784d9f` | `QTBSBXVTEAMEQO-UHFFFAOYSA-M` |
| `substance.acetone` | acetone | `CHEBI:15347` | `C3H6O` | 0 | `l` | 段 1 | `f4daf16aa57caf25024bc7e887460b5678ec91d85174a039cc0ca72c7205cbd2` | `f43a17228d5c7af81f4e61e6577caa9cc84d3f9416f757fd8562e74832722617` | `CSCPPACGZOOCGX-UHFFFAOYSA-N` |
| `substance.aniline` | aniline | `CHEBI:17296` | `C6H7N` | 0 | `l` | 段 1 | `bdd09aaa6abfd7b6cb1f63cb59a77f3bf20454a8a6c9afdba1fc578e972e68c2` | `0941c308af605a9f16a713013a053660cf61de7dd735e4774a6dfc152d86a521` | `PAYRUJLWNCNPSJ-UHFFFAOYSA-N` |
| `substance.nitrobenzene` | nitrobenzene | `CHEBI:27798` | `C6H5NO2` | 0 | `l` | 段 1 | `41bd11ef101b41abb279cb26ff02bbf0805828fbe05843edab37216c231ceae3` | `fb2db8bc652465dcada7b29486dce8536d45663330f57714bf61386f19c4e4f4` | `LQNUZADURLCDLV-UHFFFAOYSA-N` |
| `substance.alizarin` | alizarin | `CHEBI:16866` | `C14H8O4` | 0 | `s` | 段 1 | `3c32d07d352f1ae5fe78c2f88fcb00ecb2f8feee8da9d69148f096651d76557a` | `8de207cc3fa66cc0d8aeff14e8331f1ec19a9bf1bc8dfb577f4fdf8d9554ac29` | `RGCKGOZRHPZPFP-UHFFFAOYSA-N` |
| `substance.indigo` | indigo | `CHEBI:749117` | `C16H10N2O2` | 0 | `s` | 段 1 | `7a09fd6c583ef0db41e177b69fcf0bd7d3987c26717b1f9b4fe86ae7ec4a4531` | `8cb97563a8a4cb9ac1163cd5351592486c668ec44807cb3bfc13e26a29145318` | `COHYTHOBJLSHDF-BUHFOSPRSA-N` |
| `substance.o_nitrotoluene` | 2-nitrotoluene | `CHEBI:33098` | `C7H7NO2` | 0 | `l` | 段 2 | `bc35c7b9af4dbd6b5f918794b87ae44cc88171114c18767f94d043a7d3db90a6` | `ca66c64de1a8aa39d6d1ca463161cb7e4eb31b26840421a6df58f0fbdf57d701` | `PLAZTCDQAHEYBI-UHFFFAOYSA-N` |
| `substance.m_nitrotoluene` | 3-nitrotoluene | `CHEBI:39931` | `C7H7NO2` | 0 | `l` | 段 2 | `5d317f166fdee538ccceb7261229963005f4902bdd1d410cd71b8f28e1a06396` | `59576aa947416090075c9b1b1eae4abf0c51e60da087910e79696b65ab7a72c4` | `QZYHIOPPLUPUJF-UHFFFAOYSA-N` |
| `substance.p_nitrotoluene` | 4-nitrotoluene | `CHEBI:35227` | `C7H7NO2` | 0 | `s` | 段 2 | `96f579f35414f9ce309fe4e4f35b28b81382131d8b4e159283a6f35ee15d34af` | `da4de91ca3c31680b20d3e24af00c93c7546258106ba9f87d6b97655614c13c1` | `ZPTVNYMJQHSSEA-UHFFFAOYSA-N` |

### 2.2 除外・不使用としたデータ
- **NIST WebBook / SRD / ThermoML** および **Open Reaction Database (CC BY-SA 4.0)**：指示および設計決定 6 に従い一切取り込んでいない。

---

## 3. 検証と試験

`crates/chemifacta-core/tests/all/org1b_organic.rs`（5 件）および既存の台帳・保存互換試験で以下を検証した：

1. **`first_twelve_substances_and_nitrotoluene_isomers_match_formula_charge_and_chebi_provenance`**
   - 最初の 12 物質・酢酸水溶液種・酢酸イオン・ニトロトルエン 3 異性体の全構造グラフについて、グラフから計算した組成と正味形式電荷が `Formula::parse` と一致すること。
   - ニトロベンゼンの形式電荷（$\text{N}^+$, $\text{O}^-$）、インジゴの中央二重結合の `BondStereo::E`、明示的 H ノード表現と重原子水素数表現の同型性、同位体指定（$^{13}\text{C}$ メタノール）の検証と非同型性、SMILES 表記変更に対する ID・同型性の不変性。
   - 不正な式・電荷不一致・原子価違反・非連結グラフ・不正同位体質量数・単結合への `BondStereo` 指定の拒否。
2. **`positional_isomers_have_distinct_ids_non_isomorphic_graphs_and_never_collide_in_lots`**
   - `substance.o_nitrotoluene`・`substance.m_nitrotoluene`・`substance.p_nitrotoluene` が同じ分子式 `C7H7NO2`・電荷 `0` を持ちながら互いに非同型（`!is_isomorphic_to`）であり、原子番号の並べ替えに対しては同型であること。
   - 同一相（`Phase::Liquid`）の 3 異性体を同じ `OrganicLot` に入れても衝突・合算されず、分割（`split`）・合流（`merged`）で各異性体の量と元素・質量・電荷が保存されること。
3. **`legacy_species_mapping_links_only_unambiguous_keys_and_leaves_ambiguous_formulas_unidentified`**
   - `legacy_species` に明示結合された既存種（`H2O(l)`、`H2SO4(l)`、`HNO3(l)`、`C2H4O2(aq)`）のみが正準 ID に対応し、異性体が曖昧な `C7H7NO2(l)`・`C3H6O(l)`・`C2H4O2(l)` は `None` となり、`OrganicLot::from_legacy_species` で未同定組成残分（`unidentified`）として元素・電荷・質量が保存されること。
   - `MET1b-2` の `metallurgy::lot::Lot`（ベンゼン化学種＋コールタール元素マトリクス＋未分解石炭灰）からの移行で元素量・未分解質量・総質量が一致すること。
   - ヘッダなしの旧セーブおよび旧 `content_hash`（`ledger-1`）からの読み込み・再保存時のスタンプ更新、および未来版（`ledger-2`）の拒否。
4. **`verified_reaction_container_executes_only_verified_records_audits_conservation_and_rejects_hypotheses_or_out_of_scope`**
   - 試験用の固定反応記録（トルエンのモノニトロ化 o/m/p 3 経路＋2% 未測定副生留保＋単離収率、およびニトロベンゼンのアニリンへの還元）と仮説 `ReactionHypothesis`（アントラセンからアリザリンへの直接酸化仮説）の分離。
   - 仮説や台帳上の構造の存在だけでは反応が起きないこと、検証済み記録の実行（単離なし／単離あり）で元素・質量・電荷・熱エネルギーの保存則監査（残差 $< 10^{-12}$）を通過すること。
   - 適用範囲外（温度・圧力・滞留時間・設備・規模・触媒状態・熱化学未確定時の厳密熱要求）の拒否、および未レビュー・未許諾・収支不一致・反応器内生成率を超える単離収率レコードの登録拒否。
   - `ReportedValue::Unreported` と `ReportedValue::ReportedZero` と `ReportedValue::Value` の区別。
5. **`determinism_and_scaling_invariance_when_unused_ledger_records_grow`**
   - ロット成分や反応登録順を逆順にしても候補反応リスト・評価順・出力ロット・保存 TOML バイト列が完全一致すること（決定論）。
   - 台帳に未使用の有機分子構造レコードを 500 件追加しても、同じ活性ロットに対する逆引き候補反応の数・ID および保存されるロットの TOML 文字列が 1 バイトも増えないこと。

### 3.1 全体検証コマンドの結果

- `tools/test-rust.sh`：`unit + integration: 1127 passed, 0 failed, 15 ignored`、`doc tests: 5 passed, 0 failed, 0 ignored`、`total passed: 1132`、`cargo check --workspace --examples` 成功。
- `cargo clippy --workspace --all-targets -- -D warnings`：警告・エラー 0 件で成功。
- `cargo fmt --all -- --check`：差分なし。
- `python3 tools/check-ledger.py`：`LEDGER PASS: 1778 names, 2172 records, 272 bindings, 804 properties, 43 sources`（`cleared: new=2232 inherited=432`, `on_hold: new=0 inherited=0`, `unconfirmed: new=0 inherited=1063`）。
- `python3 tools/check-ui-text.py`：`UI TEXT PASS: 2940 keys; 0 uncatalogued Japanese literals; 245 documented non-UI exceptions`。

---

## 4. 残りの作業（後続段階）

- **ORG1c**：高温コールタール 1 種の留分モデル（案 A：ベンゼン・トルエン・ナフタレン・アントラセン・フェノールの 5 代表成分と残り）と、許諾済み二成分気液平衡（エタノール–水：Rayleigh 1902 等）で較正する実験台の分留、`MET1b-2` 乾留タールロットとの接続。
- **ORG1d**：天然茜と合成アリザリンの染色比較試験（無媒染・アルミニウム媒染・鉄媒染、布の色と洗濯・耐光・摩擦の堅牢度）および用途品目「染料」。
- **ORG1e**：有機化学・分留・染色の画面と日本語文言（コーディネーター決定）の接続。
