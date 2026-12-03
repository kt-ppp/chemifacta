//! ECON2c old-save check: load a planet save written by the base revision,
//! save it again (the bytes must be equal), advance days, report.
//! Run: econ2c_oldsave <save.json> [days]
use chemifacta_planet::*;

fn main() {
    let mut args = std::env::args().skip(1);
    let path = args.next().expect("save path");
    let days: u32 = args.next().map_or(40, |d| d.parse().unwrap());
    let bytes = std::fs::read(&path).unwrap();
    let mut world = World::load_json(&bytes).unwrap();
    let resaved = world.save_json().unwrap();
    println!(
        "loaded {} bytes; resaved equal: {}",
        bytes.len(),
        resaved == bytes
    );
    println!(
        "review pending before the day: {}",
        world.economy().merchant_price_review_pending()
    );
    let text = String::from_utf8_lossy(&bytes);
    println!(
        "save mentions the review: {}",
        text.contains("adopt_merchant_price_review")
    );
    let funds0 = world.economy().funds();
    for day in 0..days {
        world.advance_day().unwrap();
        if day == 0 {
            println!(
                "review pending after day 1: {}",
                world.economy().merchant_price_review_pending()
            );
        }
        assert!(world.conservation_audit().unwrap().balanced, "day {day}");
    }
    let saved = world.save_json().unwrap();
    std::fs::write("/dev/shm/ec2c-new-save.json", &saved).unwrap();
    let reloaded = World::load_json(&saved).unwrap();
    println!(
        "after {days} days: balanced, funds {} -> {}, save {} bytes, reload equal: {}",
        funds0,
        world.economy().funds(),
        saved.len(),
        reloaded.save_json().unwrap() == saved
    );
    let view = world.economy().chemical_market_view(1).unwrap();
    println!(
        "acid cap {:?} remaining {:?}; ammonia cap {:?}",
        view.chemicals[0].outside_annual_cap_kg,
        view.chemicals[0].outside_remaining_kg,
        view.chemicals[1].outside_annual_cap_kg
    );
    println!(
        "the review in the save: {}",
        String::from_utf8_lossy(&saved).contains("adopt_merchant_price_review")
    );
}
