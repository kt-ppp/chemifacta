# PET1c 蒸留と洗浄の実験台 — 実装の記録

2026-11-30。設計：`docs/design/pet1-petroleum-polymers.md`（決定 3：蒸留は史料の留分の表で、区切りは表の節だけ。決定 6：洗浄の硫酸は自分の鉛室の酸）。調査：`docs/process/PET1a.md` 1.2〜1.8。形の先例：`docs/core/ORG1c.md`。
中核・実験台・Godot の境界まで。**画面と画面の文言は作っていない（TODO）。**

## 1. 作ったもの

| 層 | ファイル | 内容 |
|---|---|---|
| 史料の値 | `data/petroleum/refining-tables.toml` | ページの画像で確かめた数値だけ。台帳の出典が「利用可」のときだけ使う |
| 暫定の値 | `data/petroleum/refining.toml` | [暫定] の比重・組成・熱・時間・実験台の在庫 |
| 台帳 | `data/ledger/pet1c.toml` | 出典 3 件（Redwood 1913 第 II 巻、Peckham 1885、Bell 1923。米国の公有。sha256 つき）、材料 17 件、数値の性質 12 件（データのファイルと一致することを試験で確かめる） |
| core | `src/petroleum_refining/` | 油のロット、表、蒸留、洗浄と蝋の圧搾、燃焼点と比重、レトルト、見た目の記号 |
| lab | `src/petroleum.rs` | 実験台の操作 11 件、標準の実験台、記録と再生 |
| economy | `regional/works/superphosphate.rs` の `issue_chamber_acid` | 鉛室の工場の倉庫の硫酸をロットで出す |
| godot | `petroleum_lab_session.rs`（`PetroleumLabSession`）、`economy_session/petroleum.rs`（`send_petroleum_to_bench_in`） | 境界。地域の原油・岩・鉛室の硫酸を実験台へ運ぶ |

## 2. 物の表し方

- 分子は分けない。油のロットは「部分」の集まりで、1 つの部分は **どの油の（パラフィン系・ナフテン系・含硫の重質・頁岩・燭炭）、どの留分の（ナフサ・灯油・中間油・重油・残油・コークス・ガス）、何か（油・硫酸が取るタール分・蝋）** の元素の質量。硫酸・水・苛性ソーダ・硫酸ナトリウム・アンモニアは化学式の質量で持つ。
- どの操作も、部分を分けて移すことと、加えた薬品の反応だけをする。元素と、分析のない岩の鉱物の質量は、操作ごとに中核で検査し、実験台でも毎回の収支で検査する。
- 蝋とコークスは決めた組成（[暫定]）。ほかの部分は残りの元素を同じ割合で持つ [簡略化]。

## 3. 蒸留（決定 3）

表の体積 % に「製品の比重 ÷ 原油の比重」を掛けて質量にした（原表は体積か質量かを書いていない。PET1a 1.2 のとおり体積とみた [未確認]）。

| 油 | ナフサ | 灯油 | 中間 | 重油（蝋を除く） | 蝋 | 残油 | 硫酸が取る分 | コークス | ガス・損失 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| パラフィン系（RW2 p.45、45 °B） | 14.48 | 54.00 | — | 18.90 | 2.25 | — | 5.37 | 3.00 | 2.00 |
| ナフテン系（RW2 p.49、幅の中点） | 4.76 | 28.53 | 5.48 | — | — | 57.82 | 2.32 | — | 1.09 |
| 含硫の重質（Bell p.7、22 °B） | — | 4.90 | 25.50 | — | — | 67.58 | 0.29 | — | 1.73 |
| 乾留の油（Young、RW2 p.124） | 5.12 | 29.47 | — | 23.83 | 13.92 | — | 22.16 | 3.50 | 2.00 |

（質量 %、各行の計は 100）

- 表の収率は洗ったあとの製品とみて [解釈]、**損失を分けた**：パラフィン系はコークス 3・損失 2（p.44）を引いた残りを、硫酸が取る分（洗える留分に持たせる）とした。乾留の油はコークス 3〜4 の中点（p.108）とガス 2（パラフィン系の値の類推 [暫定]）を引いた残り（Young の表の注「損失の大部分は硫酸で分けた物」と合う）。ナフテン系と含硫は損失の内訳がないので、硫酸が取る割合をパラフィン系と同じ（洗える製品 1 に 0.0599）とし、残りをガスにした [類推・暫定]。含硫の中間油（ガス油）は洗わない。
- **燭炭の油は頁岩の油の表**を使う [類推・暫定]。
- 区切りは「各受け器の一番上の節」の列（例：ナフサ・灯油・重油）。隣の節は 1 つの受け器に入れられる（混ざった留分）。途中で止めると残りは釜に残り、あとで続けられる（2 回に分けても 1 回と同じになることを試験した）。ガスは、出てきた留出分の割合だけ逃げる。
- 拒否：順序（`cut_order`）、その油にない節（`cut_absent`）、仕込み 0.05〜5 kg の外（`charge_range`）、油でない（`not_oil`）。
- 熱：留出分の顕熱と蒸発熱が凝縮器へ、釜の残りとガスの熱が残る。収支は閉じる。パラフィン系 2 kg で 1.48 MJ、約 2.5 時間（[暫定] の 500 W と準備・受け器の交換・冷却）。分解は扱わない（PET1e）。

## 4. 洗浄・蝋・燃焼点

- **硫酸**（RW2 p.41）：油 1 L に H2SO4 **0.0257〜0.0534 kg**（66 °B の酸 1.5 体積 % から、1 ガロンに 4 液量オンスまで。±0.5 %）。実験台の酸は鉛室の酸 77.7 % [暫定]。**質量分率 0.74 [暫定] 未満の酸は拒否**（`acid_weak`）。注：**この下限に測定はない**（史料の酸は 66 °B だけで、弱い酸で洗った測定も、洗えなくなる濃さの測定もない）。脱硝塔のある鉛室の工場の酸が使えるように置いた値。**弱い酸は量を H2SO4 で数えるので多く要る** [簡略化]。タール分は酸の泥へ、H2SO4 の 1 % [暫定] が油に残る。7¼ 時間。
- **苛性ソーダ**：油 1 L に NaOH **0.87〜1.74 g**（12 °B の液 1〜2 体積 %）。残った酸を Na2SO4 と水にする。2½ 時間。順序の拒否：`acid_first`、`not_sour`、`already_acid_washed`、`nothing_to_wash`。
- **冷やして搾る蝋**（RW2 pp.44–45）：重油だけを 26 °F（269.82 K）±0.6 K で 7 日冷やして搾る。ほかの温度は拒否。
- **燃焼点**：測定があるのは 1 つの油だけ。Peckham の表の灯油（RW2 p.44、燃焼点 125 °F）に、65 °B のベンジンを加えたときの下がり方（Peckham 1885 p.219 の油 7：1・3・5・10 % で −6・−12・−19・−33 °F。間は直線 [簡略化]）。**パラフィン系の灯油（ナフサと灯油の部分だけ）以外は `fire_test_unmeasured`、ナフサ 10 % 超は `fire_test_range`。** 試料 20 g は燃える。読みは 1 °F 刻み、±2 °F [暫定]。
- **比重**：留分の比重を体積で足す。ガスを含む油（蒸留前）は原油の比重。読みの誤差は ORG1c の浮きばかりと同じ。

## 5. レトルト（PET1b の岩から）

- スコットランドのやり方 1 通りだけ（RW2 pp.100・105）：油は 900 °F、下の水蒸気の段は 1300 °F、通過 24 時間。**温度は選ばない。** 水蒸気は 1 t（LT）に 80〜120 英ガロンの中点 = 岩 1 kg に 0.447 kg。仕込み 0.1〜5 kg。
- 油の量は岩の地面の値（L/t × 0.9 kg/L）、組成は [暫定]。アンモニアは硫安の収量から。残った有機物のうち酸素の半分が水に、炭素の 3 割が残渣の固定炭素に [暫定]。残りがガス。**岩の有機物の元素で足りない収量は拒否**（`rock_yield`）。
- 惑星の規則が作れる鉱床の端の値（鉱物分・油への転換・アンモニアの回収の各上下限）は、すべてレトルトを通る（試験）。
- 熱：2 kg の頁岩で 4.54 MJ（反応熱は数えない [簡略化]）。時間は 24 時間と準備で 88,200 秒。

## 6. 実験台と境界

- 操作：`ReceivePetroleum`・`PourPetroleum`・`WeighPetroleum`・`RetortShale`・`DistillPetroleum`・`WashOilAcid`・`WashOilSoda`・`PressParaffin`・`FireTestOil`・`MeasureOilGravity`・`ObservePetroleum`。各操作は先に実験台を変えずに計画し、同じ計画から `operation_seconds` を出す。拒否した操作は、実験台・記録・乱数を変えない。
- 真の組成は `Warning::Petroleum` にだけあり、`player_view` と境界の表示には出ない。
- 標準の実験台 [暫定]：原油 3 系 各 2 kg（組成は PET1b の原油の系と一致）、頁岩 5 kg、燭炭 2 kg、硫酸 0.5 kg（77.7 %）、ソーダ液 0.5 kg（8 %）、水 20 kg、はかり・温度計・浮きばかり・燃焼点の器具。
- `PetroleumLabSession`：ほかの実験台と同じ関数の組（`open_bench`・`step_seconds`・`work_now`・`start_work`・`start_estimate`・保存と復元）。手順は `pour`・`weigh`・`retort`・`distill`・`wash_acid`（`acid` で持ち込んだ酸を選べる）・`wash_soda`・`press`・`fire_test`・`gravity`・`observe`。同じ仕事の中で作る物は `auto:<tag>[:<番号>]` で指す。
- `EconomySession.send_petroleum_to_bench_in(world, region, kind, id, grams, bench)`：`kind` は `crude`（油井のタンク）・`rock`（採掘場の岩の山）・`acid`（鉛室の工場の倉庫）。**実験台が受け取ったときだけ**世界の在庫が減る。拒否の記号は `amount`・`bench`（`reason` つき）と、油の欄の既存の記号。運賃は数えない（ほかの実験台への払い出しと同じ）。

## 7. 照らし合わせ（合わせ込んでいない）

| 比べたもの | 史料 | このモデル | 注 |
|---|---|---|---|
| 粗い蝋の量（RW2 p.45：重油 1 ガロンに ¾ lb） | 10.35 質量 % | 10.64 %（表の蝋の割合） | 別の記載どうし |
| 最初の凝縮物のアンモニア水の割合（RW2 p.105） | 75 %（何の割合か不明） | 質量で頁岩 80.8 %、燭炭 68.4 % | |
| Broxburn と Young（ナフサ・灯油・潤滑・蝋・損失、体積 %） | 3・39・18・10・30 | 6.09・31.84・23.97・13.53・24.57 | 差は 8 ポイント以内 |
| バクーの平均（RW2 p.50） | 2・30・4・60 | 表の中点 5.5・30・5.5・55 | Nobel の試験の 6・27 とも近い |
| White の引火点の下がり（1・2・5・10 %） | −10・−21・−30・−54 °F | 燃焼点 −6・−9・−19・−33 °F | 別の油・別の試験。同じ向き |
| Peckham の油 8 の燃焼点（2・10 %） | −5・−18 °F | −9・−33 °F | 油で差が大きい |
| ナフサを抜くと上がる測定（4・10.6 %） | 上がる | 扱わない（区切りは節だけ） | |
| 1880 年のセンサスの硫酸（灯油の 2.5〜2.8 質量 %、PET1a 1.5） | H2SO4 で約 2.3〜2.6 % | 受け付ける下限 3.2 % | **全国の平均は下限より低い。範囲は直していない** |
| スコットランドの頁岩（RW2 pp.84–85） | 平均 23 gal/LT（約 103 L/t）。貧しい頁岩は約 81 L/t で硫安 27〜31 kg/t | 実験台の頁岩 110 L/t・硫安 20 kg/t | 在庫の値は [暫定] で、独立の照合ではない |

## 8. 保存・決定論・古いセーブ

- 同じ種と同じ操作で、記録の JSON が一致する。JSON を通した再生で同じ実験台になり、途中までの再生もできる。
- 記録は PET1c のデータの指紋を持つので、表や [暫定] の値を変えた記録は黙って通らない。台帳の内容のハッシュは持たない。
- 実験台の新しい欄（油のロット・岩）は、空のときは書かない。ほかの実験台の記録は変わらない。
- 惑星・経済の保存の形は変えていない（足したのは倉庫の酸を出す関数だけ）。**古いセーブのバイト列の突き合わせは、この段階では行っていない。**
- 台帳の並びは `… org1d, hp1b, pet1b, pet1c`（並びは内容のハッシュに入る）。PET1b を main に入れるとき `packs.rs` が衝突したら、この順にする。

## 9. 確認への答え（PET1c.1、2026-11-30）

コーディネーターの答え（main の `docs/design/pet1-petroleum-polymers.md`「PET1c の確認への答え」）。

1. **洗浄の酸の下限は 0.74 [暫定]**（0.77 から下げた）。測定がないことと、弱い酸は多く要ることは 4 章の注。史料どおりの 66 °B（約 93 %）にする酸の濃縮（鉛の鍋）は、後の段階の候補。
   - **訂正**：前の版に書いた工場の酸の濃さ（両塔は硫黄 75.8 %・黄鉄鉱 77.0 %、脱硝塔は 74.2 %・80.7 %）は、工程モデルの設定を自分で組んで解いた値で、ゲームが工場を作る道（実験の条件 `LeadChamberPilotConditions`）の値ではなかった。**前の下限 0.77 では、既定の条件の工場の酸は、黄鉄鉱を含めてどれも使えなかった。**
   - ゲームの工場の道で解いた既定の条件の値（質量 %）：

     | 塔 | 硫黄 | 黄鉄鉱 | 0.74 で洗える |
     |---|---:|---:|---|
     | なし・回収塔だけ | 64.5 | 64.5 | いいえ（回収塔は酸を濃くしない） |
     | 脱硝塔 | 75.3 | 75.7 | はい |
     | 両方 | 75.8 | 76.2 | はい |

   - 脱硝塔があれば使え、なければ使えないことを lab の試験で確かめる（工場の道の値が変わって崩れたら落ちる）。硝石・室の大きさ・温度・蒸気の条件を変えると濃さは変わり、確かめたのは既定の条件だけ。
2. **燃焼点**の測定がない灯油（パラフィン系以外と頁岩の灯油）の扱いは PET1d で決める（今は試験を拒否）。
3. 類推 [暫定] は了承：燭炭は頁岩の表、ナフテン系と含硫の酸の泥の割合、乾留の油のガス 2 %。
4. 油を注ぐ規則 [暫定] は了承：蒸留前の油は同じ種類の蒸留前の油とだけ混ぜる。薬品は同じ薬品の上にだけ注ぐ。
5. **研究との接続**（実験の日数・研究ノート・燃料の勘定）は画面の段階で行う。`research` の材料の集計は、まだ油の加熱を数えない（`PetroleumEvaluation::burner_j` を用意した）。

## 10. 画面の段階の TODO（文言はコーディネーター）

- 拒否の記号（`kind: "petroleum_lab"`）：`input` `short` `composition` `charge_range` `cut_order` `cut_absent` `receivers` `not_oil` `not_liquid` `not_rock` `rock_yield` `not_water` `water_short` `not_distillate` `already_acid_washed` `nothing_to_wash` `not_acid` `acid_weak` `acid_dose` `acid_first` `not_sour` `not_soda` `soda_dose` `soda_short` `press_temperature` `not_wax_stock` `no_wax` `fire_test_range` `not_lamp_oil` `fire_test_unmeasured` `mix_chemicals` `mix_unrefined` `same_container` `container_busy`。移送の `amount` `bench`。
- 見た目の記号：`crude_dark` `wax_on_cooling` `retort_oil_green` `light_clear_liquid` `burning_oil_discoloured` `burning_oil_sour` `burning_oil_clear_pale` `heavy_oil` `mixed_distillate` `black_residue` `still_coke` `wax_scale` `pressed_oil` `acid` `soda` `water` `ammonia_liquor` `spent_soda` `acid_tar` `oil_shale` `cannel_coal` `spent_shale`。
- 仕事の名前の鍵：`petroleum_retort` `petroleum_distill` `petroleum_press` `petroleum_wash` `petroleum_fire_test` `petroleum_gravity` `petroleum_pour` `petroleum_weigh` `petroleum_observe` `petroleum_receive`。
- 手順の種類：`receive` `pour` `weigh` `retort` `distill` `wash_acid` `wash_soda` `press` `fire_test` `gravity` `observe`。節：`naphtha` `kerosene` `middle` `heavy`。
- 容器の役目：`crude_paraffinic` `crude_naphthenic` `crude_sour` `rock_shale` `rock_cannel` `acid` `soda` `water` `flask` `field` `cut` `residue` `oil` `liquor` `spent` `sludge` `waste` `scale` `pressed`。在庫の原油を系の名で呼ぶかどうかも画面の段階で決めてください。
- 台帳の新しい材料の日本語の名前（17 件）。燃焼点は K で返すので、画面で °F か ℃ にする。

## 11. 検証

触ったクレート（core・lab・economy・godot）だけ（DISK3）。cargo は `CARGO_BUILD_JOBS=8`（main の DISK4 も取り込んだ）。

| 確認 | 結果 |
|---|---|
| `cargo test -p chemifacta-core --test all` | 332 合格、13 除外（うち PET1c 13 件） |
| `cargo test -p chemifacta-lab --test all` | 117 合格、1 除外（うち PET1c 7 件） |
| `cargo test -p chemifacta-economy --test all` | 184 合格（うち PET1c 1 件） |
| `cargo test -p chemifacta-godot --lib`（結合試験の実行ファイルはない） | 148 合格、4 除外 |
| `cargo clippy`（4 クレート、`--all-targets -- -D warnings`）、`cargo fmt --all -- --check` | 合格 |
| `check-ui-text.py`（3708 鍵）、`check-ledger.py` | 合格 |
| 画面なしの Godot の読み込み（一時の脚本。残していない） | `PetroleumLabSession` が開き、所要時間・作業・拒否の記号が返る。`send_petroleum_to_bench_in` が登録されている。その後に足した移送の酸の分は Rust の試験だけで確かめた |

**PET1c.1（酸の下限）**：変えたのは `data/petroleum/refining.toml` と、core と lab の試験だけ。core `--test all` 332 合格・13 除外、lab `--test all` 118 合格・1 除外（PET1c は 8 件）、2 クレートの clippy、fmt、`check-ui-text.py`、`check-ledger.py` は合格。economy と godot はソースを変えていないので流し直していない（データは core に埋め込まれる）。上の表の economy と godot の結果は PET1c のもの。データの指紋が変わるので、0.77 のときの石油の実験台の記録は再生できない（画面がまだないので、利用者のセーブにはない）。

- 画面を作っていないので、画面の撮影と Godot の画面のスイートはない。
- `tools/test-rust.sh` の全部と workspace の clippy は流していない（マージの後にコーディネーターが流す）。
- 地域の鉛室の硫酸を Godot の `send_petroleum_to_bench_in` で実際の惑星から運ぶ通しの試験はない。経済の側（倉庫から出す）と、酸のロットを実験台が受け取る側を、別々に試験した。原油と岩は、惑星のタンクと置き場から実験台まで通しで試験した。
