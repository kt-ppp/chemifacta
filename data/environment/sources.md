# M13 環境モデルの出典・分類

確認日 2026-10-29。原本、画像、表の全体、外部データセットは同梱しない。
参照先の少数の事実・数値を要約している。外部アセット・有料素材・追加パッケージなし。
元素量は既存 chemifacta-core の元素表、工程境界は既存 process のデータを継承する。

|項目|出典と使った範囲|分類・利用上の注意|
|---|---|---|
|塩化物 250 mg/L|[WHO, Chloride in Drinking-water, background document, 2003, Conclusions](https://www.who.int/docs/default-source/wash-documents/wash-chemicals/chloride-background-document.pdf)、[WHO fact sheet](https://cdn.who.int/media/docs/default-source/wash-documents/wash-chemicals/chloride-fs-new.pdf?sfvrsn=64880ee6_4)|約250 mg/Lを越えると味を感じ得る。対イオン等による。健康に基づく基準値ではない。原文の長い引用・転載なし。|
|水のpH 6.5–8.5|[US EPA, Secondary Drinking Water Standards](https://www.epa.gov/sdwa/secondary-drinking-water-standards-guidance-nuisance-chemicals)|非強制の二次的な運用・審美上の範囲。ゲーム世界の法律・飲用安全の判定にしない。|
|Ca/硬度の数値閾値なし|[WHO, Hardness fact sheet](https://cdn.who.int/media/docs/default-source/wash-documents/wash-chemicals/hardness-fs-new.pdf)|ここではCa濃度を返すだけ。健康上の上限を捏造しない。|
|HCl 0.02 mg/m³ = 20 µg/m³|[US EPA IRIS Hydrogen chloride, CASRN 7647-01-0](https://iris.epa.gov/ChemicalLanding/&substance_nmbr=396)、1995-07-01の吸入RfC|慢性暴露の参照濃度、信頼度Low。定常の日次推算との比較はスクリーニングのみ。急性上限、職業暴露限界、24時間の大気環境基準ではない。|
|水の自己解離|[IUPAC Gold Book, autoprotolysis constant](https://goldbook.iupac.org/terms/view/A00532.html)|25℃のKw ≈ 10⁻¹⁴という近似。IUPACの定義は活量であり、実装は希薄理想溶液の濃度に置換。|
|反射ガウス型プルームの形|[US EPA PTPLU, EPA-600/8-82-014, 1982](https://nepis.epa.gov/Exe/ZyPURL.cgi?Dockey=2000BFRH.TXT)、[NOAA READY educational Gaussian model](https://www.ready.noaa.gov/READY_gaussian.php)|式の構造だけを参考。EPA/NOAAモデルの実装、承認済み予測、現地較正ではない。NOAAはこの簡単なモデルを教育用として案内。|
|CaSの水との反応/H₂S|[GESTIS / DGUV, Calcium sulfide, 004420](https://gestis-database.dguv.de/data?name=004420)、[PubChem Calcium sulfide CID 10197613](https://pubchem.ncbi.nlm.nih.gov/compound/Calcium-Sulfide)|水/湿気との反応、酸接触・H₂S発生の性質を未対応として明示。反応速度、転化率、放出量は追加していない。外部レコードの一括取込なし。|

`model.toml` の風、σの切片と傾き、HCl/SO₂の除去速度、雨の係数、
乾いた面での0.25倍率は**未較正のゲーム上の簡略化**である。
河道の一日相当ホールドアップ、完全混合、固定湖岸・固定面積、
1 Lの溶媒水 = 1 kg、溶質体積の無視、濃度によらない移流も同じ分類。
これらの係数を資料の実測値、HCl/SO₂の普遍的物性、Briggsの式と呼ばない。

出典ページや文書の権利を本リポジトリのライセンスに置き換えていない。
WHO/IUPAC等の文書全体の再配布許諾を取得したという意味ではない。
既存のNIST/PHREEQC等の由来と利用条件・未解決事項は
`docs/process/M12b.md` / `data/M12a-sources.md` を引き継ぐ。
