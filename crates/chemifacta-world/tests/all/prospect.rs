//! FIX13: the signs of nearby deposits lead a new game's prospector to all
//! three deposits of the home region (seed 8141).
use chemifacta_world::*;

fn home() -> Region {
    Region::generate(8141).unwrap()
}

const DEPOSITS: [(Mineral, u32, u32, Geology); 3] = [
    (Mineral::Limestone, 28_500, 25_000, Geology::CarbonateHills),
    (Mineral::Coal, 13_500, 30_750, Geology::CoalBearingSediments),
    (Mineral::NativeSulfur, 29_500, 10_000, Geology::Volcanic),
];

fn at(x_m: u32, z_m: u32) -> Position {
    Position { x_m, z_m }
}

fn sign(region: &Region, p: Position, mineral: Mineral) -> Option<ProspectSign> {
    region
        .prospect_signs(p)
        .into_iter()
        .find(|s| s.mineral == mineral)
}

#[test]
fn the_home_deposits_stay_on_their_host_rock() {
    let region = home();
    let terrain = region.truth().terrain();
    let deposits = region.truth().deposits();
    assert_eq!(deposits.len(), DEPOSITS.len());
    for (deposit, (mineral, x, z, geology)) in deposits.iter().zip(DEPOSITS) {
        assert_eq!((deposit.mineral, deposit.position), (mineral, at(x, z)));
        let cell = terrain.cell_at(deposit.position).unwrap();
        assert_eq!(terrain.geology_at(cell), Some(geology));
        assert_eq!(deposit.surface_radius_m, 125);
    }
}

#[test]
fn signs_grow_stronger_towards_a_deposit() {
    let region = home();
    let coal = at(13_500, 30_750);
    let seen = |dx: u32| sign(&region, at(coal.x_m + dx, coal.z_m), Mineral::Coal);
    // Due east of the deposit: the bearing is west (6).
    let near = seen(2_500).unwrap();
    assert_eq!((near.level, near.bearing), (SignLevel::Near, 6));
    assert_eq!((near.distance_m, near.outcrop), (None, None));
    let outcrop = seen(620).unwrap();
    assert_eq!((outcrop.level, outcrop.bearing), (SignLevel::Outcrop, 6));
    assert_eq!(outcrop.distance_m, Some(600));
    assert_eq!(outcrop.outcrop, Some(coal));
    assert!(seen(20_000).is_none_or(|s| s.level == SignLevel::River));
    // The deposit that is sampled is not listed again.
    assert_eq!(seen(0), None);
    // Signs are a function of the point alone and read the world only.
    let before = region.save_json().unwrap();
    assert_eq!(
        region.prospect_signs(at(20_000, 30_000)),
        region.prospect_signs(at(20_000, 30_000))
    );
    assert_eq!(region.save_json().unwrap(), before);
}

#[test]
fn float_is_carried_down_a_river_beyond_the_far_reach_of_the_ground() {
    let region = home();
    let terrain = region.truth().terrain();
    let mut carried = 0;
    for river in region.truth().rivers() {
        for &cell in &river.path {
            let p = terrain.position(cell).unwrap();
            for s in region.prospect_signs(p) {
                if s.level == SignLevel::River {
                    carried += 1;
                    assert!(s.outcrop.is_none() && s.bearing < 8);
                }
            }
        }
    }
    assert!(carried > 0);
}

#[test]
fn a_prospector_follows_the_signs_to_every_home_deposit() {
    let region = home();
    for (mineral, x, z, _) in DEPOSITS {
        // A 10 km grid leaves no deposit outside the far reach.
        let mut samples = 0;
        let mut here = [5_000, 15_000, 25_000, 35_000]
            .iter()
            .flat_map(|&gz| [5_000, 15_000, 25_000, 35_000].map(|gx| at(gx, gz)))
            .filter_map(|p| {
                samples += 1;
                sign(&region, p, mineral).map(|s| (s.level, p))
            })
            .min_by_key(|&(level, _)| level)
            .map(|(_, p)| p)
            .unwrap_or_else(|| panic!("no sign of {mineral:?} on the grid"));
        let found = loop {
            assert!(samples < 40, "{mineral:?} not reached from the signs");
            samples += 1;
            let s = sign(&region, here, mineral).unwrap();
            if let Some(p) = s.outcrop {
                break p;
            }
            let step: i64 = if s.level == SignLevel::Far {
                3_000
            } else {
                1_000
            };
            let (ux, uz): (i64, i64) = [
                (0, -1000),
                (707, -707),
                (1000, 0),
                (707, 707),
                (0, 1000),
                (-707, 707),
                (-1000, 0),
                (-707, -707),
            ][usize::from(s.bearing)];
            let walk = |v: u32, u: i64| (i64::from(v) + u * step / 1000).clamp(0, 40_000) as u32;
            here = at(walk(here.x_m, ux), walk(here.z_m, uz));
        };
        // The mark takes a sample of the deposit itself.
        let deposit = region
            .truth()
            .deposits()
            .iter()
            .find(|d| d.position == at(x, z))
            .unwrap();
        assert_eq!(
            region.surface_target(found),
            Ok(SurveyTarget::Deposit(deposit.id))
        );
        let report = region
            .clone()
            .sample_surface(found, Grams(1000), WaterLiters(10))
            .unwrap()
            .analyse(
                SurveyId(1),
                AssayProtocol {
                    grade_resolution_ppm: 1000,
                    salinity_resolution_mg_per_water_liter: 100,
                },
            )
            .unwrap();
        assert_eq!(report.surface, Some(SurfaceObservation::Ore(mineral)));
    }
}
