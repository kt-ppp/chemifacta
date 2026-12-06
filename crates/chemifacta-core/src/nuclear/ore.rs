//! NUC1d: the nuclides of a dug ore. A deposit has no age (NUC1 answer 10):
//! its uranium or thorium stands in secular equilibrium with all its decay
//! products down to lead-210 or thallium-208/lead-212, and no stable end
//! product has accumulated [simplification]. Nothing here makes a nuclide the
//! table does not hold, and no process of the game changes the uranium's
//! natural composition.

use std::collections::BTreeMap;

use super::{AVOGADRO, NuclearError, NuclideInventory, NuclideTable};

/// The decay series an ore stands in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OreSeries {
    /// Natural uranium: U-238 and U-235 with their products.
    Uranium,
    /// Thorium-232 with its products.
    Thorium,
}

/// Elements the decay products of the two series take: lots carrying a
/// nuclide inventory follow these elements (and helium) through decay.
pub const SERIES_ELEMENTS: [&str; 13] = [
    "He", "Tl", "Pb", "Bi", "Po", "At", "Rn", "Fr", "Ra", "Ac", "Th", "Pa", "U",
];

/// Share of each nuclide of a series, as the number of nuclei per nucleus of
/// the parent at secular equilibrium: the cumulative branching ratio to the
/// nuclide times the ratio of the half-lives. Stable nuclides are absent.
pub fn equilibrium_ratios(
    table: &NuclideTable,
    parent: &str,
) -> Result<BTreeMap<String, f64>, NuclearError> {
    let p = table.index_of(parent)?;
    let nuclides = table.nuclides();
    let lambda_p = nuclides[p]
        .decay_constant()
        .ok_or_else(|| NuclearError::OutOfScope(parent.to_string()))?;
    // Cumulative branching to each node, by Kahn's order on the reachable graph.
    let n = nuclides.len();
    let mut reach = vec![false; n];
    let mut stack = vec![p];
    reach[p] = true;
    while let Some(i) = stack.pop() {
        for m in &nuclides[i].modes {
            if !reach[m.daughter] {
                reach[m.daughter] = true;
                stack.push(m.daughter);
            }
        }
    }
    let mut indegree = vec![0usize; n];
    for i in (0..n).filter(|&i| reach[i]) {
        for m in &nuclides[i].modes {
            indegree[m.daughter] += 1;
        }
    }
    let mut branch = vec![0.0f64; n];
    branch[p] = 1.0;
    let mut ready = vec![p];
    while let Some(i) = ready.pop() {
        for m in &nuclides[i].modes {
            branch[m.daughter] += branch[i] * m.fraction;
            indegree[m.daughter] -= 1;
            if indegree[m.daughter] == 0 {
                ready.push(m.daughter);
            }
        }
    }
    let mut out = BTreeMap::new();
    for i in (0..n).filter(|&i| reach[i]) {
        if let Some(l) = nuclides[i].decay_constant() {
            out.insert(nuclides[i].id.clone(), branch[i] * lambda_p / l);
        }
    }
    Ok(out)
}

/// The nuclides of `series` ore holding `parent_element_mol` mol of its parent
/// element (U or Th) as an element: natural isotopic composition of the
/// parents, every product at secular equilibrium. The element total of the
/// parent element equals `parent_element_mol` (the products of the same
/// element, U-234 and Th-230 for instance, are counted in it).
pub fn equilibrium_inventory(
    table: &NuclideTable,
    series: OreSeries,
    parent_element_mol: f64,
) -> Result<NuclideInventory, NuclearError> {
    if !(parent_element_mol.is_finite() && parent_element_mol >= 0.0) {
        return Err(NuclearError::InvalidAmount);
    }
    let mut inv = NuclideInventory::new();
    if parent_element_mol == 0.0 {
        return Ok(inv);
    }
    // Parent nuclei per mol of the element, from the natural composition.
    let (parents, element): (&[(&str, f64)], &str) = match series {
        OreSeries::Uranium => (&[("U-238", 1.0), ("U-235", 0.0)], "U"),
        OreSeries::Thorium => (&[("Th-232", 1.0)], "Th"),
    };
    let natural = NuclideInventory::natural(table, element, 1.0)?;
    let mut raw = NuclideInventory::new();
    for (parent, _) in parents {
        let n_parent = natural.amount(parent);
        for (id, ratio) in equilibrium_ratios(table, parent)? {
            raw.add(table, &id, n_parent * ratio)?;
        }
    }
    // The element's own total in the raw inventory: scale to the given amount.
    let total = raw.element_mol(table, element);
    if total <= 0.0 {
        return Err(NuclearError::NoNaturalComposition(element.to_string()));
    }
    let k = parent_element_mol / total;
    for (id, v) in raw.iter() {
        inv.add(table, id, v * k)?;
    }
    Ok(inv)
}

/// Activity of the radon isotopes a sample holds, Bq (the source of a radon
/// concentration in a room).
pub fn radon_activity_bq(table: &NuclideTable, inv: &NuclideInventory) -> f64 {
    ["Rn-222", "Rn-220", "Rn-219"]
        .iter()
        .filter_map(|id| {
            table
                .get(id)
                .ok()
                .and_then(|n| n.decay_constant())
                .map(|l| l * inv.amount(id) * AVOGADRO)
        })
        .sum()
}
