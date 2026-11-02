# R2 helper A: モデル・出典と再計算の境界

`None` はR1の式・定数・段数ごとの円筒費・保存JSONを維持する。新形式は研究状態を参照せず、同じ条件なら未研究でも同じ結果になる。画面への公開・ノートからの予測は担当B/親の層で行う。

## 出典と確認の範囲

- **一次論文** Onda, Takeuchi, Okumoto (1968), *J. Chem. Eng. Japan* 1, 56–62, [DOI](https://doi.org/10.1252/jcej.1.56)。[EPA所蔵の原論文スキャン](https://semspub.epa.gov/work/09/1429.pdf)を取得して本文・式1〜3・図・物性定義を確認した。陶器のRaschig ring等を扱い、濡れ面積と液側係数の原論文の一致幅は約±20%。これは今回のNH3/塩水塔の精度保証ではない。論文は長い塔の液偏流にも言及する。
- **一次ソフトウェア実装資料** Aspen Technology, *Aspen Plus 2004.1 User Models*, ch.20, RateSep user subroutine AIChE 58。公開[原マニュアルPDFの検索索引](https://sites.ualberta.ca/CMENG/che312/F06ChE416/HysysDocs/AspenPlus20041UserModels.pdf)で、bubble cap/valve/sieve用のNG/NL相関の実装コードを確認した。現URLの直接openは404。原AIChE委員会 *Bubble Tray Design Manual* (1958) 自体は書誌のみ確認、全原文を独立確認できていない。この制約を隠さない。
- ChemSep開発者自身の[実装解説](https://www.chemsep.org/book/docs/sample.pdf)、ch.18, eqs.18.5–18.9の検索本文も数式を照合する補助に使った。こちらを1958年の原実験そのものとは扱わない。
- [EPA Control Cost Manual, wet/dry scrubbers (2021)](https://www.epa.gov/sites/default/files/2021-05/documents/wet_and_dry_scrubbers_section_5_chapter_1_control_cost_manual_7th_edition.pdf)、運転・充填の濡れ・洪水の説明。今回の価格・堰高・洪水速度にこの資料の実測値を与えたという意味ではない。
- Henry値・熱化学・有限石灰はR1/M3a/M12aの出典・権利通知をそのまま継承。相関式の数値・短い要約だけを記録し、論文の全文・図表は再配布しない。

## 実装式

SI単位、tはK。**下記物性/荷重/幾何はすべて工学推算**であり、NH3-高濃度母液の実測・一次相関ではない。

```text
muL = 0.00089 exp[-0.0153(t-298.15)] Pa s
rhoL = 997 - 0.55(t-298.15) kg/m3
muG = 1.85e-5(t/298.15)^0.7 Pa s
rhoG = 101325*0.02897/(R*t) kg/m3
DG = 2.3e-5(t/298.15)^1.75 m2/s
DL = 1.6e-9(t/298.15)*0.00089/muL m2/s
sigma = 0.072 - 0.00016(t-298.15) N/m
gas_load = stripper steam_ratio/0.3; absorber gas_load = 1
liquid_load = stripper 1; absorber water_ratio
uG = 0.5 gas_load m/s; L = 5 liquid_load kg/(m2 s)
```

荷重は寸法を合わせた並列モジュールの代表荷重で、実プラントの流動を解いた値ではない。空気の物性を蒸気キャリアへ近似しており、実蒸気/NH3の拡散係数とは異なる。原料濃度・塩析・泡立ち・固体付着を相関へ追加していない。

棚段の使用相関（上記一次ソフトウェア資料のAIChE 58実装）：

```text
F = uG sqrt(rhoG); ScG = muG/(rhoG DG)
NG = [0.776 + 4.57 hw - 0.238 F + 104.8 QL/W]/sqrt(ScG)
NL = 19700 sqrt(DL) (0.4 F + 0.17) tL
m = 1/(Henry_mol_kg_atm*0.018015)
lambda = m*0.3*gas_load/liquid_load
NOG = 1/(1/NG + lambda/NL); eta = 1-exp(-NOG)
```

推算幾何：穴あきhw=0.04m、泡鐘hw=0.10m、QL/W=0.005 liquid_load m2/s、tL=5s。穴あきは定格40%未満、泡鐘は10%未満でetaにload/minimumを掛ける。この低流量補正・形式差は未較正の推算。泡鐘が常に現実で高効率だと結論しない。

充填は25mm陶器Raschig ringを代理とし、a=190 m2/m3、sigmaC=0.061 N/mを推算入力とする。コークスの独立な性能データは未収録。

```text
ReL=L/(a muL), FrL=L^2 a/(rhoL^2 g), WeL=L^2/(rhoL sigma a)
aw/a=1-exp[-1.45(sigmaC/sigma)^0.75 ReL^0.1 FrL^-0.05 WeL^0.2]
kL=0.0051(muL g/rhoL)^(1/3) [L/(aw muL)]^(2/3)
    [muL/(rhoL DL)]^-0.5 (a dp)^0.4
kG_velocity=5.23 a DG [rhoG uG/(a muG)]^0.7
    [muG/(rhoG DG)]^(1/3) (a dp)^-2
partition=Henry rhoL R t/101325
KG_velocity=1/[1/kG_velocity + 1/(partition kL)]
HOG=uG/(KG_velocity aw)
```

**HETP=HOG/[1-exp(-contact_time_s/300)]と置く箇所は今回独自の局所駆動力近似**で、Onda原論文が一般的にこの等式を保証するものではない。等価段=高さ/HETP、同じ総キャリア/総溶媒を使う隣接整数段の有限収支解の残留NH3を線形補間し、R1の交差流Henry平衡へ接続する。厳密な向流充填塔solverではない。追い出し側の300s尺度も旧未較正近似として維持する。充填ではcontact_time_sを既知の1m当たりの秒数とし、総時間=高さ×contact_time_s。HETPへ時間補正を含め、各等価段へ二重に掛けない。トレーは従来どおり1段ごとの秒数。

ソフトウェア運転範囲：温度298.15〜373.15K、蒸気比0〜0.6、吸収水比0〜4、高さ0〜20m、等価段4096以下。0流量/0高さは接触停止。これらは原相関の実験範囲だと主張しない。範囲外・NaN/InfはErr。圧損/洪水/最小灌液を実流量から評価するモデルは未実装。

## 建設・能力

旧段別円筒積算は`None`で維持。新形式は塔1基につき、既存M7単価×`[(1+0.45*段数)^cost_exponent + 内部費]`。充填は高さを使う。内部費は穴あき0.03/段、泡鐘0.08/段、陶器0.10/m。価格の一次見積は未確認の**推算**で、全係数を検索計算の前に`data/industry/contactors.toml`へ固定した。既存BAL2較正・価格・融資・班人数は変えない。

充填の容積能力は既知の高さと既知の総滞留時間から既存M7液保持量proxyを拡張。実際の充填物の液ホールドアップ・圧損・冷却負荷は未較正。棚段も旧容器の1段保持量proxyを維持する。

## 再計算

`cargo run -p chemifacta-economy --example r2_balance --release --locked > tools/r2-acceptance.csv`

seed8141・SX1の3地点×4倍率。初期は穴あき2段/2段、80℃・蒸気0.08・300秒。探索は100℃・蒸気0.3・1800秒に固定し、両塔それぞれ穴あき/泡鐘8,16,32段、陶器充填2,4,8mの9候補、組合せ81件。各地点/倍率で最短の正の回収年を選び、全赤字なら差引が最大の候補を選ぶ。全候補は984行、選択結果24行。全地域・全運転条件の最適解とはしない。

検索中は実見積と上流精製費の既存式を使い、各選択候補はR1同様に実際の初日調達を行って見積/帳簿を照合する。原料調達の1日検証を972回繰り返したという主張ではない。営業費・地域市場＋有限輸出・730日返済は既存SX1計算そのもの。730日の資源枯渇/物理連続操業ではなく、負残高は追加資金必要額。研究助成・借入を利益に算入しない。
