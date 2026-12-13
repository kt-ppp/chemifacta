//! Save-data originals written by the economy.
//!
//! Ledger descriptions and generated special orders are stored in the save,
//! and loading replays every command and compares the result with the saved
//! state. These fixed originals therefore never change, and they are never
//! display wording: the screen shows each through
//! `game/scripts/saved_text.gd`, which maps every original and `{name}`
//! template below to catalog wording. Add a new original (and its mapping)
//! rather than editing one.

use crate::regional::FactoryMethod;
use chemifacta_industry::Material;

pub const LEDGER_SURVEY: &str = "調査";
pub const LEDGER_LABOR: &str = "人件費";
pub const LEDGER_TRANSPORT: &str = "輸送";
pub const LEDGER_DISPOSAL: &str = "処分";
/// Planet base establishment (W1); the same original the adapter books for
/// construction, already mapped in saved_text.gd.
pub const LEDGER_CONSTRUCTION: &str = "建設";
/// OPS1: the daily upkeep of a region's factories.
pub const LEDGER_UPKEEP: &str = "維持費";
/// RT1b-2 (rt1c-screens.md 追加): researchers' wages, apart from factory labour.
pub const LEDGER_RESEARCHER_WAGES: &str = "研究員の給与";
/// RT1b-2: the apparatus of one more laboratory bench.
pub const LEDGER_BENCH_APPARATUS: &str = "実験台の器具";
/// ACID2d-1: fertilizer sales and raw phosphate feedstock purchases.
pub const LEDGER_FERTILIZER: &str = "肥料";
pub const LEDGER_PHOSPHATE_ROCK: &str = "リン鉱石";
pub const LEDGER_BONE_ASH: &str = "骨灰";

pub fn fertilizer_feedstock(feed: crate::FertilizerFeedstock) -> &'static str {
    match feed {
        crate::FertilizerFeedstock::PhosphateRock => LEDGER_PHOSPHATE_ROCK,
        crate::FertilizerFeedstock::BoneAsh => LEDGER_BONE_ASH,
    }
}
/// FAT1d: feedstock purchases and soap sales / works construction.
/// ORG1f: the merchants' chemicals of the alizarin works (the items' names
/// of docs/design/org1-organic.md).
pub const LEDGER_DICHROMATE: &str = "重クロム酸カリ";
pub const LEDGER_FUMING_ACID: &str = "発煙硫酸";
pub const LEDGER_CHLORATE: &str = "塩素酸カリ";
pub const LEDGER_TALLOW: &str = "獣脂";
pub const LEDGER_COCONUT_OIL: &str = "ヤシ油";
pub const LEDGER_SOAP: &str = "石けん";
pub const LEDGER_SOAP_WORKS: &str = "石けん工場";
/// POLY1e: the port's crude rubber, the rubber works' sulphur (the
/// material's name) and its cloth and compounding materials.
pub const LEDGER_CRUDE_RUBBER: &str = "生ゴム（洗う前）";
pub const LEDGER_SULFUR: &str = "硫黄";
/// ELEC3d: the blister the electrolytic refinery buys (the item's name).
pub const LEDGER_BLISTER_COPPER: &str = "粗銅";
/// MET4: the zinc a Parkes silver refinery buys (the item's name).
pub const LEDGER_ZINC: &str = "亜鉛";
/// MET5: the merchants' scrap iron and lime of a tin smelter, copper of a bronze foundry, and
/// black plate, acid and tallow of a tinplate works.
pub const LEDGER_SCRAP_AND_LIME: &str = "くず鉄と石灰";
pub const LEDGER_COPPER: &str = "銅";
pub const LEDGER_TINPLATE_MATERIALS: &str = "黒い鉄板と酸と獣脂";
pub const LEDGER_RUBBER_MATERIALS: &str = "布と配合剤";
/// POLY1c-2: the dairy skim milk bought for the casein plastic works.
pub const LEDGER_SKIM_MILK: &str = "脱脂乳";
/// FERM1-2: the crops bought for the fermentation works (names of the three
/// crops from docs/design/ferm1-fermentation.md; the line's wording is a
/// TODO for FERM1-3).
pub const LEDGER_CROPS: &str = "作物（穂実・甘根・丸芋）";
/// FERM3: the ledger line of hide pieces, bones and meat.
pub const LEDGER_ANIMAL_SUPPLIES: &str = "獣の皮・骨・肉の買い入れ";
/// POLY1c-2: the merchants' chemicals of the resin works (the name decided in
/// POLY1c-2.1).
pub const LEDGER_MERCHANT_CHEMICALS: &str = "薬品代";
/// ACID2e: commercial explosives, repairs, and accident compensation.
pub const LEDGER_BLACK_POWDER: &str = "黒色火薬";
pub const LEDGER_DYNAMITE: &str = "ダイナマイト";
pub const LEDGER_REPAIR: &str = "修理";
pub const LEDGER_COMPENSATION: &str = "事故の補償";

/// Ledger description of a loan's borrowing and repayments.
pub(crate) fn loan_name(kind: crate::loan::LoanKind) -> &'static str {
    use crate::loan::LoanKind;
    match kind {
        LoanKind::Small => "小口",
        LoanKind::Medium => "中口",
        LoanKind::Large => "大口",
        LoanKind::Long => "長期借入",
    }
}

/// Ledger description of a factory's construction and running costs. The
/// game also accepts these as aliases when a factory method is named.
pub fn method(method: FactoryMethod) -> &'static str {
    match method {
        FactoryMethod::Sulfate => "硫酸塩法",
        FactoryMethod::Ammonia => "アンモニア法",
        // CH1b (phase4-sulfuric-acid.md: 製法「鉛室法」).
        FactoryMethod::LeadChamber => "鉛室法",
        // SALT1b-2 (salt1-salt-works.md: 「採塩（製塩所）」).
        FactoryMethod::Saltworks => "製塩所",
    }
}

/// Ledger description of a purchased factory feed.
pub fn material(material: Material) -> &'static str {
    match material {
        Material::Salt => "食塩",
        Material::Brine => "鹹水",
        Material::Limestone => "石灰石",
        Material::FuelCarbon | Material::ReducingCarbon => "炭",
        Material::Water => "水",
        Material::SulfuricAcid => "硫酸",
        Material::Sulfur => "硫黄",
        Material::Ammonia => "アンモニア",
        Material::CarbonDioxide => "炭酸ガス",
        Material::Product => "ソーダ灰",
        Material::SolidWaste => "残渣",
        Material::LiquidWaste => "廃液",
        Material::RecoveredAcid => "回収した塩酸",
        // CH1b (phase4-sulfuric-acid.md: 物質「黄鉄鉱」「硝石」).
        Material::Pyrite => "黄鉄鉱",
        Material::Nitre => "硝石",
    }
}

/// Provisional note of every order's inspection definition. It is part of
/// the stored assay session (compared on replay) and is not shown.
pub const ORDER_INSPECTION_NOTE: &str = "価格・報酬・条件は暫定のゲーム設定です。";

// Generated special orders (client, title, request and conditions are stored
// in the order definition; the reward ledger entry repeats the title).
pub const CLIENT_SALT_GUILD: &str = "交易都市の塩商組合";
pub const CLIENT_GLASS_GUILD: &str = "交易都市のガラス工房組合";
pub const CLIENT_SOAP_GUILD: &str = "交易都市の石けん職人組合";
/// Clients of a city outside the founding region (W3). `{region}` is the
/// planet slot number; the screen shows 「{都市名}の…」 from the catalog.
pub const CLIENT_SALT_GUILD_IN: &str = "地域{region}の塩商組合";
pub const CLIENT_GLASS_GUILD_IN: &str = "地域{region}のガラス工房組合";
pub const CLIENT_SOAP_GUILD_IN: &str = "地域{region}の石けん職人組合";
/// PH1c: the clients later phases add. Stored as keys (the screen words them);
/// the `_IN` forms are a city outside the founding region.
pub const CLIENT_HARBOUR_SHIPOWNERS: &str = "great_work.client.harbour_shipowners";
pub const CLIENT_HARBOUR_SHIPOWNERS_IN: &str = "great_work.client.harbour_shipowners@{region}";
pub const CLIENT_CAPITAL_OFFICES: &str = "great_work.client.capital_offices";
pub const CLIENT_CAPITAL_OFFICES_IN: &str = "great_work.client.capital_offices@{region}";
pub const CLIENT_STATE_GRANARY: &str = "great_work.client.state_granary";
pub const CLIENT_STATE_GRANARY_IN: &str = "great_work.client.state_granary@{region}";
pub const ORDER_SALT_TITLE: &str = "{client}の塩";
pub const ORDER_SODA_TITLE: &str = "{client}向けのソーダ灰";
/// `{quantity}` is "N kg" (whole kg); `{quality}` is "N%".
pub const ORDER_SALT_REQUEST: &str = "{client}で使う塩が足りない。{quantity}を{deadline}日以内に納めてほしい。質は{quality}以上で頼む。";
pub const ORDER_SODA_REQUEST: &str = "{client}でソーダ灰が不足している。{quantity}を{deadline}日以内に用意してほしい。純度は{quality}以上が必要だ。";
/// `{quality}` is a whole percentage; `{quantity}` whole kg.
pub const ORDER_QUALITY_CONDITION: &str = "{component} 純度 {quality}% 以上（乾燥物基準）";
pub const ORDER_QUANTITY_CONDITION: &str = "数量 {quantity} kg 以上";

/// NAME1: the persisted default name; freely editable player text thereafter.
pub const DEFAULT_INSTITUTION_NAME: &str = "中央理化研究院";
