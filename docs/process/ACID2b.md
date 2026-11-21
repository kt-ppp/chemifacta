# ACID2b — 酸と肥料の中核（塩酸の吸収・過リン酸石灰・硫安・リンの分析）

> 設計：`docs/design/acid2-acids-fertilizer.md`（決定 1〜5、段階 ACID2b）  
> 調査・出典・比較基準：`docs/process/ACID2a.md`（決定の節、2〜6 章）  
> 関連仕様：`AGENTS.md`（2.2、4.2、8 章）、`docs/core/LEDGER1b.md`、`docs/design/research-time.md`（RT1）

---

## 1. 実装の範囲と構成

段階 **ACID2b** として、塩酸の水吸収・過リン酸石灰（混合・固化・熟成）・副生アンモニアからの硫安（晶析・母液・揮散）・リンの重量分析と酸の滴定を、エンジン独立の化学中核（`chemifacta-core`）から実験台（`chemifacta-lab`、所要時間 RT1 つき）および Godot 境界（`chemifacta-godot`）まで実装した。画面（`ACID2c`）、地域の工場・農業需要（`ACID2d`）、硝酸と黒色火薬（`ACID2e`）は本段階の範囲外とする。

### 1.1 モジュールとデータ構成

1. **台帳と熱化学データ**
   - `data/ledger/acid2b.toml`：リン酸塩鉱物・生成相（`substance.whitlockite`、`substance.fluorapatite`、`substance.hydroxyapatite`、`substance.monocalcium_phosphate_monohydrate`、`substance.dicalcium_phosphate_dihydrate`、`substance.strengite`、`substance.berlinite`、`substance.fluorite`、`substance.hydrogen_fluoride`、`substance.mascagnite`、`substance.magnesium_ammonium_phosphate_hexahydrate`、`substance.magnesium_pyrophosphate`）、水溶液リン酸種（`aqueous.po4_3minus`、`aqueous.h2po4_minus`、`aqueous.hpo4_2minus`、`aqueous.h3po4_aq`）、実験台ロット（`material.bone_ash`、`material.phosphate_rock`、`material.sulfuric_acid`、`material.hydrochloric_acid`、`material.hcl_generator_gas`、`material.salt_cake`、`material.superphosphate`、`material.ammonium_sulfate_crystal`、`material.ammonium_sulfate_mother_liquor`、`material.phosphate_extract`、`material.phosphate_precipitate`、`material.ignited_pyrophosphate`）、および出典（`us-census-1900-chemicals`、`usgs-ar21-1901-phosphate`、`nbs-moreno-1966`）。
   - `data/ledger/usgs-b2131.toml`：Robie & Hemingway (1995) USGS Bulletin 2131 から 298.15 K 標準生成エンタルピー（$\text{HCl(g)}$、$\text{Cl}^-(aq)$、$\text{NaCl(s)}$、$\text{Na}_2\text{SO}_4(s)$、$\text{H}_2\text{SO}_4(l)$、$\text{SO}_4^{2-}(aq)$、$\text{NH}_3(g)$、$\text{NH}_4^+(aq)$、$(\text{NH}_4)_2\text{SO}_4(s)$、$\text{CaSO}_4(s)$、$\text{CaSO}_4\cdot 2\text{H}_2\text{O}(s)$、$\text{Ca}_3(\text{PO}_4)_2(s)$、$\text{Ca}_5(\text{PO}_4)_3\text{F}(s)$、$\text{Ca}_5(\text{PO}_4)_3\text{OH}(s)$、$\text{FePO}_4\cdot 2\text{H}_2\text{O}(s)$、$\text{CaF}_2(s)$、$\text{HF}(g)$、$\text{P}_2\text{O}_5(s)$、$\text{PO}_4^{3-}(aq)$）および $\text{HCl(g)}$ の高温熱容量表（298.15〜1800 K）を収録。
   - `data/fertilizer/fertilizer.toml`：本モデルのすべての `[暫定]`・`[簡略化]` 設定値。
2. **中核モデル（`crates/chemifacta-core/src/fertilizer/`）**
   - `mod.rs`：ロット組成（`Amounts`）、USGS B2131 の 298.15 K 反応エンタルピー（`Enthalpy298`）、元素・電荷の保存検証（`check_conservation`）。
   - `params.rs`：`data/fertilizer/fertilizer.toml` の読み込みと境界検証。
   - `lots.rs`：食塩、硫酸（50° Bé 鉛室酸 62.3 %、60° Bé 強酸 77.7 %）、塩酸、塩化水素ガス、水、骨灰（`BoneAshComposition`）、リン鉱石（`PhosphateRockComposition`：サウスカロライナ鉱 ~27.5 % $\text{P}_2\text{O}_5$、フロリダ高品位鉱 32.0 % $\text{P}_2\text{O}_5$）、コークス炉アンモニア水（`material.retort_liquor`）の組成保持ロット生成。
   - `hcl.rs`：食塩と硫酸からの塩化水素発生（低温の硫酸水素ナトリウム段階と高温焙焼の芒硝段階）および水の吸収塔（接触 NTU、水量、冷却コンダクタンス $UA$、吸収熱 $-74.8\text{ kJ/mol}$ と温度依存濃度上限 $w_{\max}(T_{\text{out}})$ の連成）。
   - `superphosphate.rs`：骨灰・リン鉱石と硫酸の混合・固化・熟成。炭酸塩による酸消費と $\text{CO}_2(g)$ 発生、フッ素アパタイトからの $\text{HF}(g)$ 発生、発熱による水蒸気揮散、無水石膏の水和（$\text{CaSO}_4 + 2\text{H}_2\text{O} \to \text{CaSO}_4\cdot 2\text{H}_2\text{O}$）による固化、鉄・アルミ酸化物不純物による酸消費とリン酸の戻り（不溶性のストレング石 $\text{FePO}_4\cdot 2\text{H}_2\text{O}$・ベルリナイト $\text{AlPO}_4$ 生成）、酸不足時および熟成時のクエン酸可溶リン酸水素カルシウム二水和物（$\text{CaHPO}_4\cdot 2\text{H}_2\text{O}$、brushite）生成。水溶性 $\text{P}_2\text{O}_5$・クエン酸可溶 $\text{P}_2\text{O}_5$・可給態 $\text{P}_2\text{O}_5$・不溶性（未反応＋戻り）$\text{P}_2\text{O}_5$・遊離酸・自由水分を個別に保持。
   - `ammonium_sulfate.rs`：コークス炉副生アンモニア水（`MET1b-2` の `material.retort_liquor` と直接接続）または回収母液と硫酸の中和、接触 NTU と酸不足に応じたアンモニア揮散（$\text{NH}_3(g)$）、水分蒸発、溶解度上限を超える硫酸アンモニウム結晶（`substance.mascagnite`）の晶析と飽和母液（`material.ammonium_sulfate_mother_liquor`、次バッチへ再利用可能）の分離。
   - `analysis.rs`：リンの古典的重量分析（①水抽出＝水溶性リン、②規定クエン酸抽出＝可給態リン、③強酸全分解＝全リン → マグネシア混液による $\text{MgNH}_4\text{PO}_4\cdot 6\text{H}_2\text{O}$ 沈殿 → $873.15\text{ K}$ 以上での強熱によるピロリン酸マグネシウム $\text{Mg}_2\text{P}_2\text{O}_7$ への変換 → 天秤の秤量値のみからの $\text{P}_2\text{O}_5$ および $\text{P}$ 質量分率算出）と、標準水酸化ナトリウムによる酸の滴定（天秤とビュレットの読みのみからの酸当量・$\text{HCl}$ 質量分率・$\text{H}_2\text{SO}_4$ 質量分率算出）。
   - `view.rs`：真の組成や数値を漏らさない定性的観察（固体・粉末・脆い塊・湿った粘着ペースト・結晶・発煙液・アンモニア臭・刺激性ガス）。
3. **実験台と所要時間 RT1（`crates/chemifacta-lab/src/fertilizer.rs`）**
   - `Lab::new_fertilizer` / `fertilizer_lab`、`Operation` の 12 操作、`operation_seconds` によるベンチ時計の進行、全ステップでの元素・電荷保存検証、`StepResult::player_view` によるバックエンド真値（`Warning::Fertilizer`）の秘匿、`Lab::replay` / `Lab::replay_prefix` による完全再現。
4. **Godot 境界（`crates/chemifacta-godot/src/fertilizer_session.rs`）**
   - `FertilizerSession`（`GodotClass`）：容器 ID・材料 ID・計器読み・観察コード・所要秒数・拒否コードのみを返し、真の組成やモデル内部値を一切返さない境界。JSON 保存・再生検証（`export_json` / `restore_json`）を備える。

---

## 2. 出典と許諾（台帳記録）

| 出典 ID | 書誌情報 | SHA-256 | 許諾状態 | 用途と範囲 |
|---|---|---|---|---|
| `usgs-b2131` | Robie, R.A. & Hemingway, B.S. (1995), *USGS Bulletin 2131* | `ca89fc07fd110a0441f3bc01d5fe67d749a944da2e7f2537520dbaf367f49dd8` | `cleared`（米国政府著作物・公有） | 298.15 K 標準生成エンタルピー（HCl(g), Cl⁻(aq), NaCl, Na₂SO₄, H₂SO₄(l), SO₄²⁻(aq), NH₃(g), NH₄⁺(aq), (NH₄)₂SO₄, CaSO₄, CaSO₄·2H₂O, Ca₃(PO₄)₂, Ca₅(PO₄)₃F, Ca₅(PO₄)₃OH, FePO₄·2H₂O, CaF₂, HF(g), P₂O₅, PO₄³⁻(aq)）および HCl(g) 熱容量表 |
| `us-census-1900-chemicals` | Munroe, C.E. & Chatard, T.M. (1902), *Twelfth Census of the United States (1900), Vol. X, Part IV: Chemicals and Allied Products*, Census Bulletin No. 210 | `9a7405de0adaddf7930668a0977b2d15fbef464ad9b450109364bbf6405a27e7` | `cleared`（米国政府著作物 17 U.S.C. §105・1902 年刊公有） | 史料との照合基準（p.534 鉛室硫酸 50° Bé = 62.2〜62.5 %、60° Bé = 77.67 %；p.538 塩酸 20° Bé；p.564 過リン酸石灰の等量混合と約 10 % のガス・水蒸気揮散損失）。モデルのパラメータ合わせ込みには不使用 |
| `usgs-ar21-1901-phosphate` | Parker, E.W. (1901), *Twenty-First Annual Report of the USGS, 1899–1900, Part VI-b: Phosphate Rock* | `991de92941a6372dbbbd5872aede65e1acdeb9409493792f813017ea86ef26fb` | `cleared`（USGS 著作物・公有） | サウスカロライナおよびフロリダ産リン鉱石の品位範囲（55〜78 % BPL $\approx 25$〜$36\%$ $\text{P}_2\text{O}_5$）の背景確認 |
| `nbs-moreno-1966` | Moreno, E.C., Gregory, T.M. & Brown, W.E. (1966), *J. Res. NBS* 70A(6), 545–552 | `00b36f838e61f2fb6afe03d618a3cf768eee5ac55d6ca3d4e677cf308c06cf13` | `on_hold`（数値輸入ゼロ） | 著者が米国歯科医師会（ADA）の Research Associates であり NBS 職員ではないため、NIST 公有声明の対象外。さらに 37.5 °C 希薄溶液のデータであり濃厚な過リン酸石灰ペーストに直接適用できないため保留とし、数値は一切輸入しない |

- **輸入しなかった外部データ**：
  - NIST Chemistry WebBook の数表（許諾未確認）。
  - EPA (2019) Appendix A Table A-1 / A-2 および SRNL (2010) 内の第三者（Perry / Fritz & Fuget 等）由来の濃厚 $\text{HCl}$–$\text{H}_2\text{O}$ 気液平衡蒸気圧表（元出典の再配布条件が未確認のため台帳に入れず、TASK 項目 1 の指示に従い温度依存濃度上限モデル `[簡略化]` を採用）。

---

## 3. 知見の分類（確認済みの知見・簡略化・暫定）

1. **確認済みの知見 / 公有データ（`cleared`）**
   - 塩化水素の発生・吸収、炭酸塩の酸分解、リン酸三カルシウム・フルオロアパタイト・ヒドロキシアパタイトの硫酸分解、無水石膏の二水石膏への水和、アンモニアと硫酸の中和、リン酸アンモニウムマグネシウム六水和物の強熱によるピロリン酸マグネシウム $\text{Mg}_2\text{P}_2\text{O}_7$ への変換の化学量論と元素・電荷収支。
   - USGS B2131 に基づく 298.15 K 標準反応エンタルピー：
     - 塩化水素の無限希釈吸収熱 $\text{HCl(g)} \to \text{H}^+(aq) + \text{Cl}^-(aq)$：$-167.1 - (-92.3) = -74.8\text{ kJ/mol}$。
     - 水の蒸発エンタルピー $\text{H}_2\text{O}(l) \to \text{H}_2\text{O}(g)$：$-241.8 - (-285.8) = +44.0\text{ kJ/mol}$。
     - 芒硝反応 $2\text{NaCl(s)} + \text{H}_2\text{SO}_4(l) \to \text{Na}_2\text{SO}_4(s) + 2\text{HCl(g)}$：$+69.4\text{ kJ/mol}$。
     - 無水石膏の水和 $\text{CaSO}_4(s) + 2\text{H}_2\text{O}(l) \to \text{CaSO}_4\cdot 2\text{H}_2\text{O}(s)$：$-17.0\text{ kJ/mol}$。
2. **ゲーム上の簡略化（`[簡略化]`）**
   - **HCl 水吸収塔の気液平衡上限**：濃厚 $\text{HCl}$–$\text{H}_2\text{O}$ 蒸気圧表を台帳に入れないため、`vle_table_cleared = false` と明示し、接触移動率 $\eta = 1 - \exp(-\text{NTU})$ と、出口液温 $T_{\text{out}}$ に応じて $293.15\text{ K}$ で $38\text{ wt\%}$ から沸点 $373.15\text{ K}$ で $20\text{ wt\%}$（常圧共沸組成相当）へ直線的に低下する濃度上限 $w_{\max}(T_{\text{out}})$、および無限希釈吸収熱 $-74.8\text{ kJ/mol}$ と冷却熱除去 $UA(T_{\text{out}} - T_{\text{in}})t$ の熱収支を連成して吸収量の上限を決める。
   - **過リン酸石灰の反応熱と熟成速度**：$\text{Ca(H}_2\text{PO}_4)_2\cdot\text{H}_2\text{O}$ と $\text{CaHPO}_4\cdot 2\text{H}_2\text{O}$ の生成エンタルピーは USGS B2131 にないため `phosphate_hydration_heat_evaluated = false` とし、熟成速度は公有の速度表がないため `curing_kinetics_evaluated = false` として混合時の初期転化率（$0.78$）から熟成上限日数（14 日）で化学量論上限に到達するモデルとした。またフッ素発生はすべて $\text{HF(g)}$ として代表させ（$\text{SiF}_4$ への分岐は省略）、鉄・アルミ不純物の戻りは $\text{FePO}_4\cdot 2\text{H}_2\text{O}$（strengite）および $\text{AlPO}_4$（berlinite）で代表させた。
   - **硫安の晶析溶解度と未中和アンモニア揮散**：母液中の $(\text{NH}_4)_2\text{SO}_4$ 飽和溶解度を温度の一次式（$273.15\text{ K}$ で $0.706\text{ kg/kg H}_2\text{O}$、温度係数 $0.00334\text{ K}^{-1}$）で表し、接触 NTU で捕集されなかった $\text{NH}_3$ および酸不足で未中和のまま残った遊離 $\text{NH}_3(aq)$ が蒸発濃縮率に応じて $\text{NH}_3(g)$ として揮散するモデルとした。
3. **暫定設定（`[暫定]`、`data/fertilizer/fertilizer.toml`）**
   - 食塩＋硫酸の焙焼開始温度 $523.15\text{ K}$・完全焙焼温度 $773.15\text{ K}$・時定数 $900\text{ s}$。
   - 過リン酸石灰の初期混合転化率 $0.78$、熟成時定数 $4.0\text{ d}$、上限到達日数 $14.0\text{ d}$、酸不足時の $\text{DCPD}$ 転化率上限 $0.65$、鉄・アルミ酸化物の初期戻り率 $0.15$・熟成戻り率 $0.30$、反応硫酸 $1\text{ mol}$ あたりの水蒸気揮散係数 $1.35\text{ mol H}_2\text{O}/\text{mol H}_2\text{SO}_4$（自由水分の $55\%$ を上限）、湿潤ペースト判定閾値 $12\text{ wt\%}$（遊離酸＋自由水分）。
   - ピロリン酸マグネシウム強熱の最低温度 $873.15\text{ K}$（$600\text{ }^\circ\text{C}$、鉄重量分析の `MINIMUM_IGNITION_K` と共通）、最高温度 $1473.15\text{ K}$。
   - RT1 操作所要時間：HCl 発生の前処理 $1200\text{ s} + \text{hold\_s}$、HCl 吸収 $600\text{ s}$、過リン酸石灰混合・固化 $3600\text{ s}$、熟成 $\text{days} \times 86400\text{ s}$、硫安晶析 $2400\text{ s}$、リン抽出 $1800\text{ s}$、リン沈殿 $1800\text{ s}$、強熱 $2700\text{ s}$、酸滴定 $600\text{ s}$、観察 $60\text{ s}$。

---

## 4. 史料・化学量論基準（ACID2a 6 章）との比較

パラメータを史料値へ合わせ込むことなく、化学量論と上記の物理モデルから得られる結果を `docs/process/ACID2a.md` 6 章の基準値と照合した。

| 工程・項目 | ACID2a 6 章の基準値（化学量論 / 1900 年米国国勢調査） | ACID2b モデルの出力 | 備考 |
|---|---|---|---|
| **30 % 塩酸 1,000 kg の水吸収**（300 kg $\text{HCl(g)}$ + 700 kg $\text{H}_2\text{O}$） | 300 kg HCl + 700 kg $\text{H}_2\text{O}$ → 1,000 kg（30.0 wt% HCl）、吸収熱 $-74.8\text{ kJ/mol}$ | 十分冷却・高 NTU（$T_{\text{in}}=293.15\text{ K}, UA=10^6\text{ W/K}, \text{NTU}=8$）で回収液 **999.9 kg、濃度 30.00 wt% HCl**。無冷却（$UA=0$）または水量不足（200 kg $\text{H}_2\text{O}$）・低 NTU（0.5）では液温上昇と上限濃度到達により未吸収 HCl が排ガスに残る | 合わせ込みなし。水量・放熱・NTU の 3 要素すべてが回収率と濃度を支配 |
| **過リン酸石灰 1,000 kg**（32 % $\text{P}_2\text{O}_5$ リン鉱石 556 kg + 62.3 % 鉛室硫酸 556 kg = 純 $\text{H}_2\text{SO}_4$ 346 kg + 水 210 kg） | 投入合計 1,112 kg から $\text{CO}_2$・$\text{HF}$・水蒸気約 10 %（112 kg）が揮散して製品約 1,000 kg、可給態 $\text{P}_2\text{O}_5$ 約 16〜18 % | フロリダ高品位鉱ロット（32.0 % $\text{P}_2\text{O}_5$ = 75.77 % $\text{Ca}_5(\text{PO}_4)_3\text{F}$、6.0 % $\text{CaCO}_3$、2.5 % $\text{Fe}_2\text{O}_3$、2.0 % $\text{Al}_2\text{O}_3$、12.23 % $\text{SiO}_2$、1.5 % $\text{H}_2\text{O}$）556 kg + 鉛室酸 556 kg で、$\text{CO}_2$・$\text{HF}$・水蒸気揮散後の製品質量 **約 1,020 kg**、14 日熟成後の可給態 $\text{P}_2\text{O}_5$ **約 16.5 wt%**（戻り不溶性 $\text{P}_2\text{O}_5$ 約 1.0 wt%、脆い固体 `FriableSolid`） | 炭酸塩・鉄・アルミ不純物による硫酸消費と戻りを反映した上で 1900 年国勢調査（p.564）の収支と整合 |
| **硫安 1,000 kg**（乾燥結晶 $(\text{NH}_4)_2\text{SO}_4$） | 純 $\text{H}_2\text{SO}_4$ 742 kg、$\text{NH}_3$ 258 kg、窒素含有率 21.2 wt% N | 結晶 `substance.mascagnite` の窒素質量分率 **21.20 wt% N**、結晶 1,000 kg あたりの化学量論消費は純 $\text{H}_2\text{SO}_4$ **742.2 kg**・$\text{NH}_3$ **257.8 kg**。単回晶析では母液に飽和溶解分が残るが、`combine_ammonia_feeds` で母液を次バッチへ戻すことで化学量論収率に漸近 | MET1b-2（USBM B510 石炭乾留）の `material.retort_liquor` をそのまま原料ロットとして受け入れ可能 |
| **硫酸需要の感度（ACID2a 6 章）** | 50 % 硝酸・過リン酸石灰・硫安を各 100 t/年作ると純 $\text{H}_2\text{SO}_4$ 換算で $77.8 + 34.6 + 74.2 = 186.7\text{ t/年}$ | 過リン酸石灰（34.6 t $\text{H}_2\text{SO}_4$ / 100 t SSP）と硫安（74.2 t $\text{H}_2\text{SO}_4$ / 100 t 硫安）の合計 **108.8 t/年**（50 % 硝酸 100 t/年の 77.8 t と合わせて **186.7 t/年**） | 既存の鉛室法パイロット・工場の拡張を促す需要規模と一致 |

---

## 5. 検証と試験

1. **単体・統合テスト**
   - `crates/chemifacta-core/tests/all/acid2b_fertilizer.rs`：
     - 台帳レコード・出典許諾（`us-census-1900-chemicals` = `cleared`、`nbs-moreno-1966` = `on_hold`）・USGS B2131 エンタルピー値の検証。
     - 塩酸発生（低温パン段階 vs 高温焙焼段階）と水吸収塔（水量・冷却コンダクタンス $UA$・接触 NTU の感度、熱収支 $-\Delta H_{\text{abs}} = Q_{\text{cool}} + Q_{\text{sensible}}$、300 kg HCl + 700 kg $\text{H}_2\text{O}$ 基準試験）。
     - 過リン酸石灰（原料リン鉱石の可給態リン 0 % 確認、556 kg + 556 kg 国勢調査基準バッチ、14 日・30 日熟成の上限到達、酸不足時のクエン酸可溶 $\text{DCPD}$ 生成、酸過剰時の遊離酸と `WetPaste` 判定、高炭酸塩・高鉄アルミ鉱石での可給態 $\text{P}_2\text{O}_5$ 低下と戻り）。
     - 硫安（MET1b-2 USBM B510 石炭乾留 `material.retort_liquor` との直接接続、母液リサイクル、酸不足時のアンモニア揮散損失増加）。
     - リンの重量分析（同一試料に対する水抽出・クエン酸抽出・強酸全分解の 3 モードでそれぞれ水溶性・可給態・全 $\text{P}_2\text{O}_5$ が天秤読みから正確に求まること）と酸の滴定（塩酸・硫酸）。
     - 適用範囲外の拒否（発生温度、吸収塔温度、NTU $\le 0$、熟成日数 $\le 0$ または $>365$、蒸発率 $>0.98$、ピロリン酸マグネシウム強熱温度 $< 873.15\text{ K}$）、定性的観察、JSON シリアライズ往復。
   - `crates/chemifacta-lab/tests/all/acid2b_fertilizer.rs`：
     - 実験台の全 12 操作の実行、RT1 `operation_seconds` と `elapsed_s` の一致、全ステップの元素・電荷保存、`player_view()` での化学式・内部真値の非漏洩、`Lab::replay` と `Lab::replay_prefix` による完全再現。
   - `crates/chemifacta-godot/src/fertilizer_session.rs`（`fertilizer_session::tests`）：
     - Godot 境界での拒否コードとロールバック保証、`public_state` の組成非漏洩、`export_json` / `restore_json` 再生検証。
2. **全体検証コマンド**
   - `tools/test-rust.sh`
   - `cargo clippy --workspace --all-targets -- -D warnings`
   - `cargo fmt --all -- --check`
   - `python3 tools/check-ui-text.py`
   - `python3 tools/check-ledger.py`

---

## 6. 残りの作業と画面文言（ACID2c）の TODO

### 6.1 後続段階の作業
- **ACID2c**：酸・肥料・分析の実験台画面と研究ノートの接続。
- **ACID2d**：地域のリン鉱石採掘・過リン酸石灰工場・副生硫安回収設備と、農業の肥料需要・特別発注の接続。
- **ACID2e**：硝石と硫酸からの硝酸蒸留および黒色火薬（硝石・硫黄・木炭）の配合と試験。

### 6.2 画面の文言の TODO（ACID2c で `game/text/ja.csv` に追加すべき翻訳キー候補）

本段階（ACID2b）ではルールに従い `game/text/ja.csv` に画面文言を追加せず、`FertilizerSession` は内部コードと既存の共通入力エラーキー `RUST_COMMON_ERROR_INPUT` のみを返している。`ACID2c` で画面を作る際、以下のコードに対応する日本語文言を `game/text/ja.csv` に追加すること。

1. **操作名・画面見出し**
   - 塩化水素の発生（食塩＋硫酸の加熱・焙焼）
   - 塩酸の水吸収塔（水量・冷却・接触能力の設定）
   - 過リン酸石灰の混合・固化（骨灰／リン鉱石＋硫酸）
   - 過リン酸石灰の熟成（日数指定）
   - アンモニア水と母液の混合（母液の再利用）
   - 硫安の中和・濃縮・晶析（蒸発率・晶析温度・接触能力）
   - リンの抽出・分解（水抽出／クエン酸抽出／強酸全分解）
   - マグネシア混液によるリン酸塩の沈殿
   - 沈殿の強熱（ピロリン酸マグネシウム $\text{Mg}_2\text{P}_2\text{O}_7$ への灰化・秤量）
   - 天秤の読みからの $\text{P}_2\text{O}_5$・$\text{P}$ 含有率計算
   - 標準アルカリによる酸の滴定
2. **容器・標準ストック表示名**
   - `fert-salt`（食塩）、`fert-chamber-acid`（鉛室硫酸 50° Bé）、`fert-strong-acid`（濃硫酸 60° Bé）、`fert-water`（水）、`fert-bone-ash`（骨灰）、`fert-sc-phosphate-rock`（リン鉱石・中品位）、`fert-fl-phosphate-rock`（リン鉱石・高品位）、`fert-ammonia-liquor`（アンモニア水・ガス液）
   - `fert-salt-cake`（芒硝・反応残渣）、`fert-hcl-gas`（塩化水素ガス）、`fert-hydrochloric-acid`（回収塩酸）、`fert-tail-gas`（吸収塔排ガス）、`fert-superphosphate`（過リン酸石灰）、`fert-ammonium-sulfate`（硫安結晶）、`fert-mother-liquor`（硫安母液）、`fert-phosphate-extract`（リン抽出液）、`fert-phosphate-precipitate`（リン酸アンモニウムマグネシウム沈殿）、`fert-ignited-pyrophosphate`（強熱残渣 $\text{Mg}_2\text{P}_2\text{O}_7$）
3. **観察コード（`FertilizerObservation` / `LotStateKind`）**
   - `GranularSolid`（粒状の鉱石）、`FinePowder`（白い微粉末）、`FriableCake`（乾いた脆い多孔質の塊）、`WetStickyPaste`（酸が残った湿った粘着質のペースト）、`CrystallineSalt`（白い結晶塩）、`ClearLiquid`（無色透明の液体）、`FumingLiquid`（空気中で白煙を立てる強酸）、`AmmoniacalLiquor`（アンモニア臭のある水溶液）、`PungentGas`（刺激臭のあるガス）
   - `TitratedAtOnce`（滴定開始前に終点に達しており、遊離酸は検出されなかった）
   - `UndersaturatedMotherLiquor`（溶液が未飽和のため結晶は析出せず、母液のみが残った）
4. **拒否コード（`FertilizerSession::refusal`）**
   - `short`：指定した量が容器の残量を超えているか、容器が存在しない
   - `generator_temperature`：塩化水素発生炉の温度が適用範囲（350〜950 K）の外にある
   - `not_salt`：食塩を含むロットではない
   - `not_sulfuric_acid`：硫酸ロットではない
   - `absorber_temperature`：吸収塔の入口水温が液体の水の範囲（273.15〜373.15 K 未満）の外にある
   - `no_hcl_gas`：ガス中に塩化水素が含まれていない
   - `not_absorbent`：吸収液は水または希塩酸でなければならない
   - `invalid_ntu`：接触能力（NTU）は正の値でなければならない
   - `not_phosphate_feed`：過リン酸石灰の原料は骨灰またはリン鉱石でなければならない
   - `not_superphosphate`：熟成できるのは過リン酸石灰ロットのみである
   - `curing_days`：熟成日数が適用範囲（0〜365 日）の外にある
   - `not_ammonia_liquor`：アンモニア水または硫安母液ロットではない
   - `evaporate_range`：水分蒸発率が適用範囲（0〜0.98）の外にある
   - `crystallize_temperature`：晶析温度が液体の水の範囲（273.15〜373.15 K）の外にある
   - `sample_measure`：分析試料の質量が分析手順の範囲（0.5〜250 g）の外にある
   - `not_phosphate_extract`：リン抽出液ロットではない
   - `not_precipitate`：リン酸アンモニウムマグネシウム沈殿ロットではない
   - `ignition_temperature`：強熱温度がピロリン酸マグネシウム定量範囲（873.15〜1473.15 K）の外にある
   - `reading_overflow`：秤量値または滴定値から計算した含有率が 100 % を超えている（読み値を確認）
   - `unknown_mode`：不明な抽出モードが指定された
   - `unsupported`：酸・肥料モデルの対象外成分が含まれている
   - `occupied`：出力先の容器が空ではないか、入出力に同じ容器が指定されている
