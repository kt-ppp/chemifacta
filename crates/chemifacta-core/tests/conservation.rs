//! Fixed-seed generative checks of accounting, not of reaction feasibility.
//! This local PRNG is test-only; production simulation does not use randomness.

use std::collections::BTreeSet;

use chemifacta_core::{
    element::ElementTable,
    formula::Formula,
    mixture::Mixture,
    reaction::{Reaction, Term},
    species::{Phase, Species},
    units::AmountOfSubstance,
};

struct FixedRng(u64);

impl FixedRng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    fn fraction(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1_u64 << 53) as f64
    }
}

type Definition<'a> = &'a [(&'a str, Phase, u32)];

fn reaction_pool(table: &ElementTable) -> Vec<Reaction> {
    let definitions: &[(Definition<'_>, Definition<'_>)] = &[
        (
            &[("H2", Phase::Gas, 2), ("O2", Phase::Gas, 1)],
            &[("H2O", Phase::Liquid, 2)],
        ),
        (
            &[("Ag+", Phase::Aqueous, 1), ("Cl-", Phase::Aqueous, 1)],
            &[("AgCl", Phase::Solid, 1)],
        ),
        (
            &[("CaCO3", Phase::Solid, 1)],
            &[("CaO", Phase::Solid, 1), ("CO2", Phase::Gas, 1)],
        ),
        (
            &[("H+", Phase::Aqueous, 1), ("OH-", Phase::Aqueous, 1)],
            &[("H2O", Phase::Liquid, 1)],
        ),
        (&[("H2O", Phase::Liquid, 1)], &[("H2O", Phase::Gas, 1)]),
        (
            &[("Fe^3+", Phase::Aqueous, 1), ("CN-", Phase::Aqueous, 6)],
            &[("[Fe(CN)6]3-", Phase::Aqueous, 1)],
        ),
    ];
    let mut pool = Vec::new();
    for (left, right) in definitions {
        // Random selection from several integer scalings also exercises coefficients.
        for scale in [1, 3, 17] {
            let terms = |side: Definition<'_>| -> Vec<Term> {
                side.iter()
                    .map(|(f, p, n)| Term::new(Species::parse(f, *p, table).unwrap(), n * scale))
                    .collect()
            };
            pool.push(Reaction::new(terms(left), terms(right)).unwrap());
            pool.push(Reaction::new(terms(right), terms(left)).unwrap());
        }
    }
    pool
}

fn initial_mixture(pool: &[Reaction], table: &ElementTable, rng: &mut FixedRng) -> Mixture {
    let mut all = BTreeSet::new();
    for reaction in pool {
        for term in reaction.reactants().iter().chain(reaction.products()) {
            all.insert(term.species.clone());
        }
    }
    // A spectator ion helps detect charge drift even when neutral pairs cancel.
    all.insert(Species::parse("Na+", Phase::Aqueous, table).unwrap());
    let mut mixture = Mixture::new();
    for species in all {
        mixture
            .set_amount(species, AmountOfSubstance(1.0 + 100.0 * rng.fraction()))
            .unwrap();
    }
    mixture
}

fn close(actual: f64, expected: f64, absolute: f64) {
    let tolerance = absolute + 1e-11 * expected.abs();
    assert!(
        (actual - expected).abs() <= tolerance,
        "{actual} != {expected}; tolerance {tolerance}"
    );
}

#[test]
fn fixed_seed_random_reaction_sequences_conserve_elements_mass_and_charge() {
    let table = ElementTable::builtin().unwrap();
    let pool = reaction_pool(&table);
    // 64 fixed independent initial states × 256 steps = 16,384 applications.
    for case in 0..64_u64 {
        let mut rng = FixedRng(0x4348_454D_4946_4143 ^ case);
        let mut mixture = initial_mixture(&pool, &table, &mut rng);
        let elements = mixture.element_amounts().unwrap();
        let mass = mixture.total_mass(&table).unwrap();
        let charge = mixture.total_charge().unwrap();
        for step in 0..256 {
            let reaction = &pool[(rng.next() as usize) % pool.len()];
            let maximum = mixture.max_extent(reaction).unwrap().unwrap();
            let fraction = match step % 17 {
                0 => 1.0, // Exact limiting-reagent boundary.
                1 => 0.0, // No-op.
                _ => rng.fraction(),
            };
            mixture
                .apply_extent(reaction, AmountOfSubstance(maximum.0 * fraction))
                .unwrap();
            let after = mixture.element_amounts().unwrap();
            assert_eq!(
                after.keys().collect::<Vec<_>>(),
                elements.keys().collect::<Vec<_>>()
            );
            for (symbol, initial) in &elements {
                close(after[symbol].0, initial.0, 1e-10); // mol of atoms
            }
            close(mixture.total_mass(&table).unwrap().0, mass.0, 1e-12); // kg
            close(mixture.total_charge().unwrap().0, charge.0, 2e-7); // C
            assert!(
                mixture
                    .amounts()
                    .values()
                    .all(|n| n.0.is_finite() && n.0 >= 0.0)
            );
        }
    }
}

fn replay(seed: u64, pool: &[Reaction], table: &ElementTable) -> (Mixture, Vec<u64>) {
    let mut rng = FixedRng(seed);
    let mut mixture = initial_mixture(pool, table, &mut rng);
    let mut bits = Vec::new();
    for _ in 0..512 {
        let reaction = &pool[(rng.next() as usize) % pool.len()];
        let maximum = mixture.max_extent(reaction).unwrap().unwrap();
        mixture
            .apply_extent(reaction, AmountOfSubstance(maximum.0 * rng.fraction()))
            .unwrap();
        bits.extend(mixture.amounts().values().map(|n| n.0.to_bits()));
        bits.extend(
            mixture
                .element_amounts()
                .unwrap()
                .values()
                .map(|n| n.0.to_bits()),
        );
        bits.push(mixture.total_mass(table).unwrap().0.to_bits());
        bits.push(mixture.total_charge().unwrap().0.to_bits());
    }
    (mixture, bits)
}

#[test]
fn identical_inputs_replay_bit_for_bit_including_every_intermediate_total() {
    let table = ElementTable::builtin().unwrap();
    let pool = reaction_pool(&table);
    assert_eq!(
        replay(0x2026_1027, &pool, &table),
        replay(0x2026_1027, &pool, &table)
    );
}

#[test]
fn inventory_insertion_order_does_not_change_results() {
    let table = ElementTable::builtin().unwrap();
    let pool = reaction_pool(&table);
    let mut rng = FixedRng(2468);
    let mut forward = initial_mixture(&pool, &table, &mut rng);
    let mut reverse = Mixture::new();
    for (species, amount) in forward.amounts().iter().rev() {
        reverse.set_amount(species.clone(), *amount).unwrap();
    }
    for reaction in &pool {
        let extent = forward.max_extent(reaction).unwrap().unwrap() * 0.25;
        forward.apply_extent(reaction, extent).unwrap();
        reverse.apply_extent(reaction, extent).unwrap();
        assert_eq!(forward, reverse);
        assert_eq!(
            forward.total_mass(&table).unwrap().0.to_bits(),
            reverse.total_mass(&table).unwrap().0.to_bits()
        );
        assert_eq!(
            forward.total_charge().unwrap().0.to_bits(),
            reverse.total_charge().unwrap().0.to_bits()
        );
    }
}

#[test]
fn fixed_seed_malformed_unicode_inputs_never_panic() {
    let table = ElementTable::builtin().unwrap();
    let alphabet = [
        'H', 'O', 'a', '0', '1', '9', '(', ')', '[', ']', '.', '·', '^', '+', '-', '\0', 'é', '🧪',
    ];
    let mut rng = FixedRng(0x5041_5253_4552);
    for _ in 0..4096 {
        let len = (rng.next() % 96) as usize;
        let mut input = String::new();
        for _ in 0..len {
            input.push(alphabet[(rng.next() as usize) % alphabet.len()]);
        }
        // Any panic makes the test fail; either a valid parse or Err is acceptable.
        let _ = Formula::parse(&input, &table);
    }
}
