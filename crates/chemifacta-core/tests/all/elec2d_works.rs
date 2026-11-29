//! ELEC2d: the cell house template per mole of electrons closes every
//! element, the charge and the electric energy, and the pan and chamber use
//! only what it makes.
use chemifacta_core::electro::{
    FARADAY_C_PER_MOL,
    chlor_alkali::{AnodeMaterial, works},
};

#[test]
fn the_cell_house_template_closes_elements_charge_and_energy() {
    for anode in [AnodeMaterial::Carbon, AnodeMaterial::Magnetite] {
        for draw in [1.0, 1.5, 2.0] {
            let t = works::template(anode, draw).unwrap();
            let p = &t.per_faraday;
            let (carbon, magnetite) = match anode {
                AnodeMaterial::Carbon => (p.anode_used, 0.0),
                AnodeMaterial::Magnetite => (0.0, p.anode_used),
            };
            let l = &p.product;
            let sodium =
                p.feed_salt - l.na_mol - l.salt_solid_mol - p.chlorate_purge - p.caustic_purge;
            let chlorine = p.feed_salt
                - l.cl_mol
                - l.salt_solid_mol
                - 2.0 * p.cl2
                - p.chlorate_purge
                - p.acid_purge
                - l.chlorate_mol;
            let oxygen = p.feed_water + 4.0 * magnetite
                - l.water_mol
                - l.oh_mol
                - 3.0 * l.chlorate_mol
                - p.cathode_steam
                - 2.0 * (p.o2 + p.co2)
                - p.anode_steam
                - 3.0 * p.chlorate_purge
                - p.caustic_purge
                - 4.0 * p.sludge_magnetite;
            let hydrogen = 2.0 * p.feed_water
                - 2.0 * l.water_mol
                - l.oh_mol
                - l.h_mol
                - 2.0 * (p.h2 + p.cathode_steam + p.anode_steam)
                - p.acid_purge
                - p.caustic_purge;
            let carbon_left = carbon - p.co2 - p.sludge_carbon;
            let iron = magnetite - p.sludge_magnetite;
            for (name, gap) in [
                ("Na", sodium),
                ("Cl", chlorine),
                ("O", oxygen),
                ("H", hydrogen),
                ("C", carbon_left),
                ("Fe", iron),
            ] {
                assert!(gap.abs() < 1e-9, "{anode:?} {draw} {name}: {gap}");
            }
            // One electron a hydrogen atom at the cathode: H2 is half of F.
            assert!((2.0 * p.h2 - 1.0).abs() < 1e-9, "{}", p.h2);
            // The direct current is the charge times the mean voltage, and
            // the efficiency the hydroxide drawn per electron.
            assert!((p.electric_j - t.mean_voltage_v * FARADAY_C_PER_MOL).abs() < 1e-6);
            assert!((l.oh_mol - t.current_efficiency).abs() < 1e-12);
            assert!(p.heat_released_j < p.electric_j);
            assert!((0.5..0.9).contains(&t.current_efficiency));
        }
    }
    // Out of the draw-off range.
    for bad in [0.9, 2.1, f64::NAN] {
        assert!(works::template(AnodeMaterial::Carbon, bad).is_err());
    }
}
