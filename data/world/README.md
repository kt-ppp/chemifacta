# M10 地域データ

`region.toml` は CHEMIFACTA の検証用に作成した**創作の乾燥盆地**の生成パラメーター。
外部の地形・地質・化学データセットは使用していない。外部素材のライセンス・クレジット追加はない。
数値は実測値や特定惑星の確定設定ではなく、ゲーム上の暫定値である。

`GenerationConfig::bundled()` が同ファイルをコンパイル時に取り込み、
`GenerationConfig::from_toml()` で代替設定も読める。
既存の `data/thermo.toml` や M12 の熱化学データとは独立している。

生成規則、保存則の境界、単位、API、性能は [M10.md](../../docs/world/M10.md) を参照。

M10.1では生成規則をv2へ更新した。標準の40 km・250 m格子は維持する。
`side=321, spacing_m=125`による細格子も指定可能。保存version 1は拒否し、
新規地域としての再生成を明示的に選ぶ。詳細・前後統計・性能は [M10_1.md](../../docs/world/M10_1.md)。
`noise_amplitude_mm=0`かつ`quadratic_slope_mm=0`は、距離と勾配を独立に検証できる
従来の直線勾配の盆地を保つ。

SX1 の任意地点での地表採取、鉱床範囲、水分析の近似、旧保存との互換性、
アダプターの接続手順は [SX1.md](SX1.md) を参照。

W1.2 の `hot_spring.toml` は火山地帯の温泉水（Ball et al. 2001, USGS OFR 01-49 の Cistern Spring の実測値を中性塩に割り付けたもの、湧出量は暫定）。
出典・換算・表さない成分は [W1_2.md](../../docs/planet/W1_2.md)。
