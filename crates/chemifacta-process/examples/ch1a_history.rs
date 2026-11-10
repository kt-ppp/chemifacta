//! CH1a: model predictions vs. Lunge (1891) chamber space and nitre figures.
//! No parameter is adjusted to the historical values; this only reports.
//! `cargo run --release -p chemifacta-process --example ch1a_history`
use chemifacta_core::sulfuric_acid::SulfurSource;
use chemifacta_process::{ProcessModel, lead_chamber::LeadChamberSettings};

const TARGET: f64 = 0.98; // fraction of the burnt sulfur reaching the product acid

fn burnt(s: &LeadChamberSettings) -> f64 {
    match s.source {
        SulfurSource::Sulfur => 1.0,
        SulfurSource::Pyrite => 1.0 - s.roaster.unburnt_pyrite_fraction,
    }
}

fn converted(model: &ProcessModel, s: &LeadChamberSettings) -> f64 {
    let (_, _, m) = s.solve(model).expect("solve");
    m.sulfur_to_acid_fraction / burnt(s)
}

/// Smallest chamber volume (m3 per kg S/day) reaching TARGET.
fn required_volume(model: &ProcessModel, base: &LeadChamberSettings) -> f64 {
    let per = |v: f64| {
        let mut s = base.clone();
        s.chamber.volume_m3 = v * s.sulfur_kg_per_day;
        converted(model, &s)
    };
    let (mut lo, mut hi) = (0.01, 20.0);
    if per(hi) < TARGET {
        return f64::INFINITY;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if per(mid) >= TARGET {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

/// Smallest fresh nitre (per 100 S) reaching TARGET at a fixed space.
fn required_nitre(model: &ProcessModel, base: &LeadChamberSettings, m3_per_kg: f64) -> f64 {
    let per = |n: f64| {
        let mut s = base.clone();
        s.chamber.volume_m3 = m3_per_kg * s.sulfur_kg_per_day;
        s.nitre_per_100_sulfur = n;
        converted(model, &s)
    };
    let (mut lo, mut hi) = (0.0, 40.0);
    if per(hi) < TARGET {
        return f64::INFINITY;
    }
    for _ in 0..40 {
        let mid = 0.5 * (lo + hi);
        if per(mid) >= TARGET {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let model = ProcessModel::lead_chamber()?;
    let ft3 = 1.0 / 0.0624279606; // ft3/lb per m3/kg
    let plain =
        |source, nitre, t: f64| -> Result<LeadChamberSettings, Box<dyn std::error::Error>> {
            let mut s = LeadChamberSettings::default_for(&model, source)?;
            s.nitre_per_100_sulfur = nitre;
            s.chamber.temperature_k = t;
            Ok(s)
        };
    let towers =
        |source, nitre, t: f64| -> Result<LeadChamberSettings, Box<dyn std::error::Error>> {
            let mut s = LeadChamberSettings::with_towers(&model, source)?;
            s.nitre_per_100_sulfur = nitre;
            s.chamber.temperature_k = t;
            Ok(s)
        };
    println!("## Required chamber space for {TARGET} of the burnt sulfur to acid");
    println!(
        "| case | model m3 per kg S/day | model ft3 per lb S/day | Lunge 1891 ft3/lb | circulating nitre per 100 S (model) |"
    );
    println!("|---|---:|---:|---|---:|");
    let cases: Vec<(&str, LeadChamberSettings, &str)> = vec![
        (
            "brimstone, no towers, nitre 6, 50 C",
            plain(SulfurSource::Sulfur, 6.0, 323.15)?,
            "32 (Schwarzenberg, 6 % nitre), lower limit 29 (p. 371)",
        ),
        (
            "brimstone, no towers, nitre 9, 50 C",
            plain(SulfurSource::Sulfur, 9.0, 323.15)?,
            "26.8-35.7 with 8-10 parts nitre (Pemberton, p. 471)",
        ),
        (
            "brimstone, no towers, nitre 6, 40 C",
            plain(SulfurSource::Sulfur, 6.0, 313.15)?,
            "-",
        ),
        (
            "brimstone, no towers, nitre 6, 60 C",
            plain(SulfurSource::Sulfur, 6.0, 333.15)?,
            "-",
        ),
        (
            "pyrites, both towers, nitre 3.75, 50 C",
            towers(SulfurSource::Pyrite, 3.75, 323.15)?,
            "16-20 ('amply sufficient' 20), 3.5-4 % nitre (p. 372)",
        ),
        (
            "pyrites, both towers, nitre 4.17, 50 C",
            towers(SulfurSource::Pyrite, 4.17, 323.15)?,
            "21.0, Widnes average with 4.17 % nitre (p. 373)",
        ),
        (
            "brimstone, both towers, nitre 3.75, 50 C",
            towers(SulfurSource::Sulfur, 3.75, 323.15)?,
            "19.2 (Pemberton, Gay-Lussac tower, p. 471)",
        ),
    ];
    for (label, s, history) in &cases {
        let v = required_volume(&model, s);
        let mut at = s.clone();
        at.chamber.volume_m3 = v * at.sulfur_kg_per_day;
        let (_, _, m) = at.solve(&model)?;
        let circulating = m.nitre_per_100_sulfur + m.nitre_recycled_per_100_sulfur;
        println!(
            "| {label} | {v:.3} | {:.2} | {history} | {circulating:.1} |",
            v * ft3
        );
    }
    println!();
    println!("## Fresh nitre needed for {TARGET} at a fixed chamber space");
    println!("| case | space ft3/lb | model nitre per 100 S | Lunge 1891 |");
    println!("|---|---:|---:|---|");
    for (label, s, space_ft3, history) in [
        (
            "brimstone, no towers, 50 C",
            plain(SulfurSource::Sulfur, 6.0, 323.15)?,
            32.0,
            "6 (Schwarzenberg, p. 371); 'very little below 10, mostly above 10' (p. 463)",
        ),
        (
            "brimstone, no towers, 50 C",
            plain(SulfurSource::Sulfur, 6.0, 323.15)?,
            31.25,
            "8-10 parts at 26.8-35.7 ft3/lb (Pemberton, p. 471)",
        ),
        (
            "pyrites, both towers, 50 C",
            towers(SulfurSource::Pyrite, 4.0, 323.15)?,
            20.0,
            "3.5-4 (p. 372)",
        ),
        (
            "pyrites, both towers, 50 C",
            towers(SulfurSource::Pyrite, 4.0, 323.15)?,
            16.0,
            "16 ft3 'lowest allowable limit' (p. 372)",
        ),
    ] {
        let n = required_nitre(&model, &s, space_ft3 / ft3);
        println!("| {label} | {space_ft3:.1} | {n:.2} | {history} |");
    }
    println!();
    println!("## Acid strengths (default steam ratio 4, Glover feed fraction 0.5)");
    let (_, _, a) = plain(SulfurSource::Sulfur, 8.0, 323.15)?.solve(&model)?;
    let (_, _, b) = towers(SulfurSource::Pyrite, 4.17, 323.15)?.solve(&model)?;
    println!(
        "chamber acid {:.3} (Lunge 106-110 deg Tw ~ 0.623-0.641, p. 455); Glover acid {:.3} (140-144 deg Tw ~ 0.773-0.791); mixed product with towers {:.3}; NOx recovery {:.3}",
        a.product_acid_mass_fraction,
        b.glover_acid_mass_fraction.unwrap_or(0.0),
        b.product_acid_mass_fraction,
        b.nox_recovery_fraction.unwrap_or(0.0)
    );
    Ok(())
}
