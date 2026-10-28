# M10 地域データ

`region.toml` は CHEMIFACTA の検証用に作成した**創作の乾燥盆地**の生成パラメーター。
外部の地形・地質・化学データセットは使用していない。外部素材のライセンス・クレジット追加はない。
数値は実測値や特定惑星の確定設定ではなく、ゲーム上の暫定値である。

`GenerationConfig::bundled()` が同ファイルをコンパイル時に取り込み、
`GenerationConfig::from_toml()` で代替設定も読める。
既存の `data/thermo.toml` や M12 の熱化学データとは独立している。

生成規則、保存則の境界、単位、API、性能は [M10.md](../../docs/world/M10.md) を参照。
