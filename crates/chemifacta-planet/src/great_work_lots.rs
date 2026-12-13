//! PH1g (docs/design/ph1g-friction.md 3): the lime kiln and the coal-heated
//! works of a great work take ore as dug, from the warehouse. While such a
//! great work of phase 1 is chosen, a new limestone or coal mine keeps its ore
//! as dug and issues its yard by itself, and so do the mines already there
//! when the works is built. Without it the player would have to change the
//! mine's output and press 「置き場から払い出す」 again and again.
//!
//! Only new actions of the player change a mine, so older saves and games
//! without such a great work run as before.
use chemifacta_world::Mineral;

use crate::{RegionNumber, Result, World};

impl World {
    /// The minerals whose lots the chosen phase-1 great work's works take.
    fn great_work_lot_minerals(&self) -> Vec<Mineral> {
        let Some(state) = self.great_works() else {
            return Vec::new();
        };
        let Some(work) = state.selected.as_deref().and_then(|key| {
            if state.completed_day(key).is_some() {
                return None;
            }
            self.great_work_data().work(key)
        }) else {
            return Vec::new();
        };
        if work.phase != 1 {
            return Vec::new();
        }
        let has = |items: &[&str]| work.goods.iter().any(|g| items.contains(&g.item.as_str()));
        let mut minerals = Vec::new();
        // The lime kiln takes limestone lots.
        if has(&["quicklime"]) {
            minerals.push(Mineral::Limestone);
        }
        // Coal heats the starch and glue works (and may fire the lime kiln).
        if has(&["quicklime", "dried_starch", "animal_glue"]) {
            minerals.push(Mineral::Coal);
        }
        minerals
    }

    /// Makes the mine `only` (or every mine) of region `number` whose mineral
    /// the chosen great work takes keep its ore as dug and issue it by itself.
    /// A mine the player already set to keep its ore is left as it is.
    pub(crate) fn auto_issue_mines(
        &mut self,
        number: RegionNumber,
        only: Option<u64>,
    ) -> Result<()> {
        let minerals = self.great_work_lot_minerals();
        if minerals.is_empty() {
            return Ok(());
        }
        let ids: Vec<u64> = self
            .region(number)?
            .industry()
            .mines()
            .values()
            .filter(|m| only.is_none_or(|id| m.id == id))
            .filter(|m| m.output.is_separated() && minerals.contains(&m.mineral))
            .map(|m| m.id)
            .collect();
        if ids.is_empty() {
            return Ok(());
        }
        self.with_region(number, |_, industry, _| {
            for id in ids {
                industry.set_mine_auto_issue(id)?;
            }
            Ok(())
        })
    }
}
