//! Save-data originals written by the ammonia-recovery study.
//!
//! Evidence rationales and prediction statements are stored in the research
//! notebook. They are fixed originals, never display wording, so saves keep
//! the same records when the catalog is rewritten. The screen shows them
//! through `game/scripts/saved_text.gd`, which maps every original and
//! template below to catalog wording. Do not change these values.

/// RT1b-2: the specimen of a research job's record, 「試料 {番号}」 (the
/// number follows the prefix).
pub const WORK_SPECIMEN: &str = "試料 ";
/// RT1b-3 (rt1c-screens.md 追加 2): the names of research work, stored as
/// these originals (specimen, counts, panel and action keys), never as the
/// shown sentence. `{sample}` is a `WORK_SPECIMEN` name.
pub const WORK_BENCH_NAME: &str = "{sample} の実験（{operations} 操作）";
pub const WORK_BENCH_NAME_MANY: &str = "{sample} ほか {others} 試料の実験（{operations} 操作）";
/// `{panel}` and `{action}` are keys (e.g. `recovery`, `distill`).
pub const WORK_PANEL_NAME: &str = "{panel}：{action}";

/// The stored name of bench work on `specimen` with `samples` sample vessels.
pub fn work_bench_name(specimen: u64, samples: usize, operations: usize) -> String {
    let sample = format!("{WORK_SPECIMEN}{specimen}");
    if samples > 1 {
        chemifacta_core::saved_text::fill(
            WORK_BENCH_NAME_MANY,
            &[
                ("sample", &sample),
                ("others", &(samples - 1).to_string()),
                ("operations", &operations.to_string()),
            ],
        )
    } else {
        chemifacta_core::saved_text::fill(
            WORK_BENCH_NAME,
            &[("sample", &sample), ("operations", &operations.to_string())],
        )
    }
}

/// The stored name of tool-panel work.
pub fn work_panel_name(panel: &str, action: &str) -> String {
    chemifacta_core::saved_text::fill(WORK_PANEL_NAME, &[("panel", panel), ("action", action)])
}

/// MET1c (met1c-screens.md 研究ノート): the method of a metallurgy
/// record, stored as these originals. `{temperature}` and `{minutes}` are
/// whole numbers (℃, minutes), `{rate}` the heating rate in ℃/min as
/// written by `metallurgy_number`, `{atmosphere}` a key (`air`,
/// `charcoal`).
pub const METALLURGY_CRUCIBLE: &str = "るつぼ炉（{temperature} ℃、{atmosphere}、{minutes} 分）";
pub const METALLURGY_RETORT: &str = "乾留（最終 {temperature} ℃、{rate} ℃/分）";
pub const METALLURGY_ASSAY: &str = "重量分析（鉄）";

/// A number for a stored method: at most two decimals, no trailing zeros.
pub fn metallurgy_number(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" {
        "0".into()
    } else {
        text.into()
    }
}

pub fn metallurgy_crucible(temperature_c: f64, charcoal: bool, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        METALLURGY_CRUCIBLE,
        &[
            ("temperature", &format!("{:.0}", temperature_c)),
            ("atmosphere", if charcoal { "charcoal" } else { "air" }),
            ("minutes", &format!("{:.0}", minutes)),
        ],
    )
}

pub fn metallurgy_retort(temperature_c: f64, rate_c_per_min: f64) -> String {
    chemifacta_core::saved_text::fill(
        METALLURGY_RETORT,
        &[
            ("temperature", &format!("{:.0}", temperature_c)),
            ("rate", &metallurgy_number(rate_c_per_min)),
        ],
    )
}

/// CER1c (cer1c-screens.md 研究ノート): the methods of the ceramics panel's
/// records, stored as these originals. `{temperature}`, `{minutes}` and
/// `{count}` are whole numbers (℃, minutes), `{days}` written by
/// `metallurgy_number`; `{ventilation}` (`covered`, `air`), `{shape}`
/// (`briquette`, `prism`, `cylinder`, `slab_one`, `slab_two`), `{place}`
/// (`air`, `moist`, `sealed`, `water`) and `{mode}` (`tension`,
/// `compression`) are keys.
pub const GLASS_MELT: &str = "ガラスの溶融（{temperature} ℃、{minutes} 分）";
pub const GLASS_FORM: &str = "成形（{temperature} ℃）";
pub const GLASS_ANNEAL: &str = "徐冷（{temperature} ℃、{minutes} 分）";
pub const LIME_CALCINE: &str = "石灰の焼成（{temperature} ℃、{minutes} 分、{ventilation}）";
pub const LIME_SLAKE: &str = "消化";
pub const LIME_MOULD: &str = "モルタルの成形（{shape}、{count} 本）";
pub const LIME_CURE: &str = "養生（{place}、{days} 日）";
pub const LIME_TEST: &str = "強度の試験（{mode}）";
/// GEO1d-3b: the methods of the porcelain bench's records (TODO text until the coordinator
/// writes it). `{temperature}` and `{minutes}` are whole numbers (℃, minutes).
pub const PORCELAIN_FIRE: &str = "素地の焼成（{temperature} ℃、{minutes} 分）";
pub const PORCELAIN_GLAZE: &str = "釉の焼成（{temperature} ℃、{minutes} 分）";
pub const PORCELAIN_ABSORPTION: &str = "磁器の吸水の試験";

fn whole(value: f64) -> String {
    format!("{value:.0}")
}

pub fn glass_melt(temperature_c: f64, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        GLASS_MELT,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
        ],
    )
}

pub fn glass_form(temperature_c: f64) -> String {
    chemifacta_core::saved_text::fill(GLASS_FORM, &[("temperature", &whole(temperature_c))])
}

pub fn glass_anneal(temperature_c: f64, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        GLASS_ANNEAL,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
        ],
    )
}

pub fn lime_calcine(temperature_c: f64, minutes: f64, covered: bool) -> String {
    chemifacta_core::saved_text::fill(
        LIME_CALCINE,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
            ("ventilation", if covered { "covered" } else { "air" }),
        ],
    )
}

pub fn lime_mould(shape: &str, count: u32) -> String {
    chemifacta_core::saved_text::fill(
        LIME_MOULD,
        &[("shape", shape), ("count", &count.to_string())],
    )
}

pub fn lime_cure(place: &str, days: f64) -> String {
    chemifacta_core::saved_text::fill(
        LIME_CURE,
        &[("place", place), ("days", &metallurgy_number(days))],
    )
}

pub fn lime_test(mode: &str) -> String {
    chemifacta_core::saved_text::fill(LIME_TEST, &[("mode", mode)])
}

pub fn porcelain_fire(temperature_c: f64, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        PORCELAIN_FIRE,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
        ],
    )
}

pub fn porcelain_glaze(temperature_c: f64, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        PORCELAIN_GLAZE,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
        ],
    )
}

/// ACID2c (acid2c-screens.md 研究ノート): the methods of the acids and
/// fertilizer panel's records, stored as these originals. `{temperature}` and
/// `{days}` are whole numbers (℃, days); `{mode}` (`water`, `citrate`, `acid`)
/// is a key.
pub const FERTILIZER_HCL_GENERATE: &str = "塩化水素の発生（{temperature} ℃）";
pub const FERTILIZER_HCL_ABSORB: &str = "塩酸の吸収";
pub const FERTILIZER_SSP_MIX: &str = "過リン酸石灰の混合";
pub const FERTILIZER_SSP_CURE: &str = "熟成（{days} 日）";
pub const FERTILIZER_AMMONIUM_SULFATE: &str = "硫安の晶析";
pub const FERTILIZER_PHOSPHORUS_ASSAY: &str = "リンの重量分析（{mode}）";
pub const FERTILIZER_TITRATION: &str = "酸の滴定";
pub const FERTILIZER_AMMONIA_ASSAY: &str = "アンモニアの定量";

pub fn fertilizer_hcl_generate(temperature_c: f64) -> String {
    chemifacta_core::saved_text::fill(
        FERTILIZER_HCL_GENERATE,
        &[("temperature", &whole(temperature_c))],
    )
}

pub fn fertilizer_ssp_cure(days: f64) -> String {
    chemifacta_core::saved_text::fill(FERTILIZER_SSP_CURE, &[("days", &whole(days))])
}

pub fn fertilizer_phosphorus_assay(mode: &str) -> String {
    chemifacta_core::saved_text::fill(FERTILIZER_PHOSPHORUS_ASSAY, &[("mode", mode)])
}

/// ELEC1c (elec1c-screens.md 研究ノート): the methods of the electricity
/// panel's records, stored as these originals. `{source}` is a key
/// (`battery`, `supply`). The evidence rationales are the same originals.
pub const ELEC_EMF: &str = "起電力の測定";
pub const ELEC_DISCHARGE: &str = "電池の放電";
pub const ELEC_ELECTROLYSIS: &str = "電気分解（{source}）";
pub const ELEC_WEIGH: &str = "電極の秤量";
pub const ELEC_GAS_VOLUME: &str = "気体の体積の測定";

/// ORG1e (org1e-screens.md 研究ノート): the methods of the organic bench's
/// records, stored as these originals. `{still}` is a key (`retort`,
/// `column`). The evidence rationales are the stage and gravity originals.
pub const ORGANIC_TAR: &str = "タールの分留（{still}）";
pub const ORGANIC_SPIRIT: &str = "アルコールの分留";
pub const ORGANIC_STAGES: &str = "塔の段数の測定";
pub const ORGANIC_GRAVITY: &str = "比重の測定";

/// ELEC2c (elec2c-screens.md 研究ノート): the methods of the salt cell's
/// records, stored as these originals. `{anode}` is a key (`magnetite`,
/// `carbon`). The evidence rationales are the catholyte, gas and chlorine
/// originals.
pub const SALT_ELECTROLYSIS: &str = "食塩の電気分解（{anode}の陽極）";
pub const SALT_GAS: &str = "ガスの分析";
pub const SALT_CATHOLYTE: &str = "陰極の側の液の滴定";
pub const SALT_BLEACH: &str = "さらし粉づくり";
pub const SALT_CHLORINE: &str = "有効塩素の測定";

/// ELEC3b: the methods of the copper refining bench's records. TODO(ELEC3-2):
/// these are placeholders; ELEC3-2 writes the stored originals (ELEC3.md,
/// chapter 9). `{grade}` is a key (`fire_refined`, `blister`, `nickeliferous`).
pub const COPPER_REFINING: &str = "TODO(ELEC3-2) copper refining run";
pub const COPPER_BATH_ASSAY: &str = "TODO(ELEC3-2) copper bath assay";
pub const COPPER_SOLID_ASSAY: &str = "TODO(ELEC3-2) copper solid assay";

/// ADV1b: the methods of the lead-acid bench's records (shown through saved_text.gd).
pub const ACCUMULATOR_CHARGE: &str = "鉛蓄電池の充電";
pub const ACCUMULATOR_DISCHARGE: &str = "鉛蓄電池の放電";
pub const ACCUMULATOR_ACID_ASSAY: &str = "電池の酸の滴定";
pub const ACCUMULATOR_HYDROMETER: &str = "電池の酸の比重";
/// ADV1f: the methods of the dry-cell bench's records (shown through saved_text.gd).
pub const DRY_CELL_DISCHARGE: &str = "乾電池の放電";
pub const DRY_CELL_REST: &str = "乾電池の休止";
pub const DRY_CELL_ORE_ASSAY: &str = "マンガン鉱の分析";
/// ADV1f-2: the methods of the nickel bench's records (shown through saved_text.gd).
pub const NICKEL_ROAST: &str = "鉱石の焙焼";
pub const NICKEL_SMELT: &str = "マットの溶錬";
pub const NICKEL_REFINE: &str = "マットの吹き";
pub const NICKEL_DEAD_ROAST: &str = "死焼き";
pub const NICKEL_REDUCE: &str = "酸化ニッケルの還元";
pub const NICKEL_HYDROXIDE: &str = "水酸化ニッケルの沈殿";
pub const NICKEL_IRON_CHARGE: &str = "ニッケル・鉄電池の充電";
pub const NICKEL_IRON_DISCHARGE: &str = "ニッケル・鉄電池の放電";
pub const NICKEL_ASSAY: &str = "ニッケルの分析";

/// ELEC4b (elec1-electrochemistry.md ELEC4 研究ノート): the methods of the
/// aluminium bench's records, stored as these originals.
pub const SMELTER_RUN: &str = "アルミニウムの電解";
pub const SMELTER_HEATING: &str = "浴の加熱";
pub const SMELTER_BATH_ASSAY: &str = "浴の分析";

/// NUC1S (nuc1-nuclear.md 研究ノート): the methods of the radiation bench's
/// records, stored as these originals.
pub const NUCLEAR_MEASURE: &str = "放射能の測定";
pub const NUCLEAR_BACKGROUND: &str = "背景の測定";
pub const NUCLEAR_SEPARATE: &str = "元素の分離";
pub const NUCLEAR_FIT: &str = "半減期の当てはめ";

/// ELEC4d: the methods of the Bayer bench's records. TODO(ELEC4-4 screens): placeholders; the
/// stored originals are written with the screens' text.
pub const BAYER_DIGESTION: &str = "TODO(ELEC4-4) bauxite digestion";
pub const BAYER_PRECIPITATION: &str = "TODO(ELEC4-4) hydrate precipitation";
pub const BAYER_CALCINATION: &str = "TODO(ELEC4-4) hydrate calcination";
pub const BAYER_ASSAY: &str = "TODO(ELEC4-4) Bayer assay";

/// ELEC4e: the methods of the anode and fluoride bench's records (shown through saved_text.gd).
pub const ANODE_CALCINATION: &str = "コークスの仮焼";
pub const ANODE_BAKING: &str = "陽極の焼成";
pub const ANODE_ASSAY: &str = "陽極の分析";
pub const HYDROFLUORIC_ACID: &str = "ふっ化水素酸の発生";
pub const CRYOLITE_SYNTHESIS: &str = "氷晶石の合成";
pub const ALUMINIUM_FLUORIDE_SYNTHESIS: &str = "ふっ化アルミニウムの合成";
pub const FLUORIDE_ASSAY: &str = "ふっ化物の分析";

/// ADV1c: the methods of the photographic bench's records (shown through saved_text.gd).
pub const PHOTO_COAT: &str = "感光紙の塗布";
pub const PHOTO_EXPOSE: &str = "露光";
pub const PHOTO_DEVELOP: &str = "現像";
pub const PHOTO_FIX: &str = "定着";
pub const PHOTO_DENSITY: &str = "濃度の読み";
pub const SILVER_MIRROR: &str = "銀鏡";
pub const SILVER_RECOVERY: &str = "銀の回収";
/// ADV1f-3: the methods of the dry-plate bench's records (shown through saved_text.gd).
pub const BROMINE_STRIP: &str = "苦汁からの臭素の追い出し";
pub const POTASSIUM_BROMIDE: &str = "臭化カリの調製";
pub const BROMIDE_ASSAY: &str = "臭化物の分析";
pub const EMULSION_MAKE: &str = "乳剤の調製";
pub const EMULSION_RIPEN: &str = "乳剤の熟成";
pub const EMULSION_WASH: &str = "乳剤の水洗";
pub const DRY_PLATE_COAT: &str = "乾板の塗布";

/// ADV1f-4: the methods of the cuprous oxide bench's records (shown through saved_text.gd).
pub const COPPER_PLATE_OXIDATION: &str = "銅板の酸化";
pub const COPPER_PLATE_POLISH: &str = "黒い皮の研磨";
pub const COPPER_SUGAR_REDUCTION: &str = "フェーリング液の還元";
pub const COPPER_FILTRATION: &str = "沈殿のろ過";
pub const COPPER_TUBE_TEST: &str = "溶け方の試験";
pub const COPPER_HYDROGEN_ASSAY: &str = "水素還元の減量";

/// FIX5: the method of the record of a lot carried to another bench.
pub const BENCH_TRANSFER: &str = "実験台の間の移し替え";

/// FERM3S: the methods of the provisions bench's records.
pub const GLUE_STOCK_PREPARATION: &str = "皮と骨の下ごしらえ";
pub const BONE_LEACHING: &str = "骨の脱灰";
pub const GLUE_BOILING: &str = "膠の煮出し";
pub const GLUE_FINISHING: &str = "膠の仕上げ";
pub const STARCH_WASHING: &str = "デンプンの洗い出し";
pub const FOOD_CURING: &str = "食べ物の漬け込み";
pub const PROVISION_TEST: &str = "膠と保存食の試験";

/// ADV1d: the methods of the silicon bench's records (shown through saved_text.gd).
pub const SILICON_FURNACE: &str = "電気炉でのケイ素の還元";
pub const SILICON_ASSAY: &str = "ケイ素の分析";
pub const SILICON_CHLORINATION: &str = "ケイ素の塩素化";
pub const SILICON_RECTIFICATION: &str = "塩化物の精留";
pub const SILICON_ANALYSIS: &str = "塩化物の分析";

/// MET2a: the methods of the wet copper bench's records. TODO(MET2-screens):
/// placeholders; the stored originals are written with the screens' text.
pub const WET_COPPER_RUN: &str = "TODO(MET2-screens) wet copper tank run";
pub const WET_COPPER_LIQUOR_ASSAY: &str = "TODO(MET2-screens) wet copper liquor assay";
pub const WET_COPPER_SOLID_ASSAY: &str = "TODO(MET2-screens) wet copper solid assay";

/// MET2b: the methods of the fire-refining bench's records. TODO(MET2-screens):
/// placeholders; the stored originals are written with the screens' text.
pub const COPPER_FIRE_BLOW: &str = "TODO(MET2-screens) copper hearth blow";
pub const COPPER_FIRE_POLE: &str = "TODO(MET2-screens) copper hearth poling";
pub const COPPER_FIRE_SAMPLE_ASSAY: &str = "TODO(MET2-screens) copper sample assay";

/// HP1c (hp1c-screens.md 研究ノート): the methods of the high-pressure
/// bench's records, stored as these originals. `{pressure}` is whole atm
/// (the cylinder's), `{temperature}` whole ℃ (the bed's). The gas analysis
/// original is the salt bench's. The evidence rationales are the titration
/// and analysis originals.
pub const HP_SYNTHESIS: &str = "アンモニアの合成（{pressure} atm・{temperature} ℃）";
pub const HP_TITRATE: &str = "アンモニアの滴定";
pub const HP_WATER: &str = "水分の測定";
pub const HP_ANALYSE: &str = "ガスの分析";

/// HP1f-1.2 (hp1-high-pressure.md 研究ノート): the methods of the coal gas
/// bench's records, stored as these originals. `{gas}` is a key
/// (`water_gas`, `producer_gas`). The gas analysis original is the salt
/// bench's; a synthesis' and an ammonia titration's are the high-pressure
/// bench's. The evidence rationales are the carbon monoxide and analysis
/// originals.
pub const COAL_GENERATE: &str = "ガスの発生（{gas}）";
pub const COAL_SHIFT: &str = "CO の転化";
pub const COAL_SCRUB: &str = "水洗";
pub const COAL_COPPER: &str = "銅の液の洗浄";
pub const COAL_MONOXIDE: &str = "微量の CO の分析";

pub fn coal_generate(gas: &str) -> String {
    chemifacta_core::saved_text::fill(COAL_GENERATE, &[("gas", gas)])
}

/// HP1f-2.2 (hp1-high-pressure.md 研究ノート): the methods of the air
/// separation bench's and the coke-oven gas bench's records, stored as these
/// originals. `{machine}` is `linde` or `claude`, `{columns}` is `single` or
/// `double`. The gas analysis original is the salt bench's.
pub const AIR_LIQUEFY: &str = "空気の液化（{machine}）";
pub const AIR_PLANT: &str = "空気の分離（{machine}・{columns}）";
pub const COKE_SEPARATE: &str = "コークス炉ガスの低温分離";

pub fn air_liquefy(machine: &str) -> String {
    chemifacta_core::saved_text::fill(AIR_LIQUEFY, &[("machine", machine)])
}

pub fn air_plant(machine: &str, columns: &str) -> String {
    chemifacta_core::saved_text::fill(AIR_PLANT, &[("machine", machine), ("columns", columns)])
}

pub fn hp_synthesis(pressure_atm: &str, temperature_c: &str) -> String {
    chemifacta_core::saved_text::fill(
        HP_SYNTHESIS,
        &[("pressure", pressure_atm), ("temperature", temperature_c)],
    )
}

/// POLY1b-2 (poly1b2-screens.md 研究ノート): the methods of the rubber
/// bench's records, stored as these originals. `{temperature}` is whole ℃
/// and `{minutes}` whole minutes, as set. The evidence rationale is the
/// determination's original.
pub const RUBBER_CURE: &str = "加硫（{temperature} ℃・{minutes} 分）";
pub const RUBBER_ASSAY: &str = "結合硫黄の定量";
pub const RUBBER_TRIAL: &str = "膨れと伸びの試験";

pub fn rubber_cure(temperature_c: &str, minutes: &str) -> String {
    chemifacta_core::saved_text::fill(
        RUBBER_CURE,
        &[("temperature", temperature_c), ("minutes", minutes)],
    )
}

/// POLY1c-3 (pet1-petroleum-polymers.md 「樹脂の縮合（%s）」「樹脂の硬化（%s）」):
/// the resin bench's two methods that carry a setting. The condensation names
/// its catalyst (the parameter's content is the worker's choice, reported);
/// the cure its whole ℃. The other works are named by their action.
pub const RESIN_CONDENSE_AMMONIA: &str = "樹脂の縮合（アンモニア）";
pub const RESIN_CONDENSE_ACID: &str = "樹脂の縮合（酸）";
pub const RESIN_CURE: &str = "樹脂の硬化（{temperature} ℃）";

pub fn resin_cure(temperature_c: &str) -> String {
    chemifacta_core::saved_text::fill(RESIN_CURE, &[("temperature", temperature_c)])
}

/// POLY1d-3 (pet1-petroleum-polymers.md 「蒸解（%s）」「ビスコースの調製」「紡糸（%s）」「膜の製造」「糸と膜の試験」).
pub const CELLULOSE_COOK_SULFITE: &str = "蒸解（亜硫酸法）";
pub const CELLULOSE_COOK_SODA: &str = "蒸解（ソーダ法）";
pub const CELLULOSE_VISCOSE: &str = "ビスコースの調製";
pub const CELLULOSE_SPIN_VISCOSE: &str = "紡糸（ビスコース法）";
pub const CELLULOSE_SPIN_CUPRA: &str = "紡糸（銅アンモニア法）";
pub const CELLULOSE_CAST: &str = "膜の製造";
pub const CELLULOSE_TEST: &str = "糸と膜の試験";

/// HP1e-3: the nitric acid bench's record methods. The titration's and the
/// hydrometer's originals are the evidence rationales too.
pub const NITRIC_RETORT: &str = "硝酸の蒸留（{temperature} ℃）";
pub const NITRIC_OXIDATION: &str = "アンモニアの酸化";
pub const NITRIC_TITRATE: &str = "硝酸の滴定";
/// HP1e-3.1: titrations of the other acids of the nitric bench.
pub const NITRIC_SULFURIC_TITRATE: &str = "硫酸の滴定";
pub const NITRIC_CAKE_TITRATE: &str = "遊離の酸の滴定";
pub const NITRIC_HYDROMETER: &str = "比重の測定";

pub fn nitric_retort(pot_c: f64) -> String {
    chemifacta_core::saved_text::fill(NITRIC_RETORT, &[("temperature", &format!("{pot_c:.0}"))])
}
/// PET1c-2 (pet1c2-screens.md 研究ノート): the methods of the petroleum
/// bench's records, stored as these originals. A gravity record's original is
/// the organic bench's. The evidence rationales are the fire test and gravity
/// originals.
pub const PETROLEUM_DISTILL: &str = "石油の蒸留";
/// PET1e: a slow (cracking) distillation's record.
pub const PETROLEUM_DISTILL_CRACKING: &str = "石油の蒸留（分解）";
pub const PETROLEUM_RETORT: &str = "乾留";
pub const PETROLEUM_ACID_WASH: &str = "硫酸の洗浄";
pub const PETROLEUM_PRESS: &str = "蝋の圧搾";
pub const PETROLEUM_FIRE_TEST: &str = "燃焼点の試験";
pub const PETROLEUM_GRAVITY: &str = "比重の測定";

/// ORG1d-2 (org1d2-screens.md 研究ノート): the methods of the dyeing bench's
/// records, stored as these originals. `{fibre}` (`wool`, `cotton`),
/// `{mordant}` (`none`, `alum`, `iron`) and `{dyestuff}` (`madder`,
/// `alizarin_paste`) are keys, `{tests}` the keys `light`, `washing`,
/// `rubbing` joined by [`DYEING_TEST_SEPARATOR`]. The evidence rationales are the two
/// originals.
pub const DYEING_DYE: &str = "染色（{fibre}・{mordant}・{dyestuff}）";
pub const DYEING_TEST: &str = "堅牢度の試験（{tests}）";
pub const DYEING_RATIONALE_DYE: &str = "染色";
pub const DYEING_RATIONALE_TEST: &str = "堅牢度の試験";
/// Joins the test keys in `{tests}`.
pub const DYEING_TEST_SEPARATOR: &str = "・";

pub fn dyeing_dye(fibre: &str, mordant: &str, dyestuff: &str) -> String {
    chemifacta_core::saved_text::fill(
        DYEING_DYE,
        &[
            ("fibre", fibre),
            ("mordant", mordant),
            ("dyestuff", dyestuff),
        ],
    )
}

pub fn dyeing_test(tests: &[&str]) -> String {
    chemifacta_core::saved_text::fill(
        DYEING_TEST,
        &[("tests", &tests.join(DYEING_TEST_SEPARATOR))],
    )
}

pub fn salt_electrolysis(anode: &str) -> String {
    chemifacta_core::saved_text::fill(SALT_ELECTROLYSIS, &[("anode", anode)])
}

/// FERM1-3 (docs/design/ferm1-fermentation.md 「手法の欄」): the fermentation
/// bench's record methods. `{method}` is `malt` or `acid`; `{strain}` is a
/// strain code (`brewing_1`, `brewing_2_cold`, `wild_monosaccharide`,
/// `slow_cask`, `fast_tower`).
pub const FERM_JUICE: &str = "搾汁";
pub const FERM_SACCHARIFY: &str = "糖化（{method}）";
pub const FERM_FERMENT: &str = "発酵（{strain}）";
pub const FERM_POLARIMETER: &str = "旋光の測定";
pub const FERM_FEHLING: &str = "フェーリングの滴定";
pub const FERM_IODINE: &str = "ヨウ素の試験";
pub const FERM_BALLING: &str = "糖度の測定";
pub const FERM_ACID_TITRATE: &str = "酸の滴定";
pub const FERM_METHANOL_TEST: &str = "メタノールの試験";

pub fn ferm_saccharify(method: &str) -> String {
    chemifacta_core::saved_text::fill(FERM_SACCHARIFY, &[("method", method)])
}

pub fn ferm_ferment(strain: &str) -> String {
    chemifacta_core::saved_text::fill(FERM_FERMENT, &[("strain", strain)])
}

pub fn organic_tar(still: &str) -> String {
    chemifacta_core::saved_text::fill(ORGANIC_TAR, &[("still", still)])
}

pub fn elec_electrolysis(source: &str) -> String {
    chemifacta_core::saved_text::fill(ELEC_ELECTROLYSIS, &[("source", source)])
}

/// FAT1c (fat1c-screens.md 研究ノート): the methods of the soap panel's
/// records, stored as these originals. `{temperature}` and `{minutes}` are
/// whole numbers (℃, minutes), `{grams}` is written by `metallurgy_number`;
/// `{method}` is a key (`saponification`, `acid`, `free_alkali`).
pub const SOAP_CAUSTICIZE: &str = "苛性化（{temperature} ℃、{minutes} 分）";
pub const SOAP_SAPONIFY: &str = "けん化（{temperature} ℃、{minutes} 分）";
pub const SOAP_SALT_OUT: &str = "塩析（食塩 {grams} g）";
pub const SOAP_HARDNESS: &str = "硬度の試験（Clark）";
pub const SOAP_TITRATE: &str = "滴定（{method}）";

pub fn soap_causticize(temperature_c: f64, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        SOAP_CAUSTICIZE,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
        ],
    )
}

pub fn soap_saponify(temperature_c: f64, minutes: f64) -> String {
    chemifacta_core::saved_text::fill(
        SOAP_SAPONIFY,
        &[
            ("temperature", &whole(temperature_c)),
            ("minutes", &whole(minutes)),
        ],
    )
}

pub fn soap_salt_out(grams: f64) -> String {
    chemifacta_core::saved_text::fill(SOAP_SALT_OUT, &[("grams", &metallurgy_number(grams))])
}

pub fn soap_titrate(method: &str) -> String {
    chemifacta_core::saved_text::fill(SOAP_TITRATE, &[("method", method)])
}

pub const RATIONALE_TOWER: &str = "試験塔の入口と出口の濃度から性能を求めた";
pub const RATIONALE_TITRATION: &str = "吸収液を逆滴定して回収率を測った";
pub const RATIONALE_INDEPENDENT_SAMPLE: &str = "事前の予測と、別の試料で測った値を比べた";
pub const RATIONALE_REPLICATION: &str = "同じ条件で独立に行った再実験と比べた";
pub const RATIONALE_PILOT: &str = "物質と熱の収支を確かめたパイロット運転と、研究室の記録を比べた";
pub const PREDICTION_RECOVERY: &str = "選んだ運転条件での回収率を、測る前に予測した";
/// `{center}` and `{half}` are rendered with four decimals (`{:.4}`).
pub const PREDICTION_HETP: &str = "等価段の高さ {center} m（±{half}）";
pub const PREDICTION_EFFICIENCY: &str = "段効率 {center}（±{half}）";

/// A tower prediction statement: the interval centre and half-width.
pub fn tower_prediction(template: &str, low: f64, high: f64) -> String {
    chemifacta_core::saved_text::fill(
        template,
        &[
            ("center", &format!("{:.4}", 0.5 * (low + high))),
            ("half", &format!("{:.4}", 0.5 * (high - low))),
        ],
    )
}

// CH1c-1 sulfuric acid (docs/design/phase4-sulfuric-acid.md, 研究ノートの自動記入).
pub const RATIONALE_BELL_JAR: &str = "鐘の中で硫黄を燃やし、水に溶けた酸を滴定した";
pub const RATIONALE_PRECIPITATE: &str = "塩化バリウムの沈殿が希塩酸に溶けるかを確かめた";
pub const PREDICTION_SULFATE: &str = "選んだ条件で硫酸になる割合を、測る前に予測した";
pub const RATIONALE_LEAD_CHAMBER_PILOT: &str = "パイロットの鉛室の運転と、研究室の記録を比べた";
pub const RATIONALE_NITROUS_ABSORBER: &str = "回収塔の入口と出口の窒素酸化物から回収率を求めた";

// R3 pre-heater (docs/design/r3-preheater.md, 研究ノートの自動記入).
pub const RATIONALE_FREE_AND_FIXED: &str =
    "石灰を入れる前と後に分けて蒸留し、出てきたアンモニアをそれぞれ滴定した";
pub const RATIONALE_GAS_WASH: &str =
    "出てくる気体を水酸化バリウム水溶液に通し、二酸化炭素を確かめた";
pub const RATIONALE_PREHEATER_PILOT: &str =
    "予熱部の段数を変えたパイロットの運転と、研究室の記録を比べた";
/// Prospective predictions (wording fixed by the coordinator, R2's form).
/// `{center}`/`{half}`: two decimals (g/L).
pub const PREDICTION_FREE_AMMONIA: &str = "母液の遊離のアンモニア {center} g/L（±{half}）";
/// `{center}`/`{half}`: one decimal (kg per t of product).
pub const PREDICTION_LIMESTONE: &str = "製品 1 t あたりの石灰石 {center} kg（±{half}）";

/// A prediction statement: the interval centre and half-width with
/// `decimals` decimals.
pub fn interval_prediction(template: &str, low: f64, high: f64, decimals: usize) -> String {
    chemifacta_core::saved_text::fill(
        template,
        &[
            ("center", &format!("{:.*}", decimals, 0.5 * (low + high))),
            ("half", &format!("{:.*}", decimals, 0.5 * (high - low))),
        ],
    )
}
