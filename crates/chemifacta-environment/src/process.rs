use crate::{
    Chemical, Emission, Micrograms, Point, Release, Result, Stock, ensure, material::rounded_ug,
};
use chemifacta_process::{ProcessModel, Stream, soda::LocationLoad};

impl Emission {
    /// Select an actual outgoing boundary port explicitly. Products/recovered
    /// acid are not automatically emissions; transport_required is NOT a
    /// disposal flag. Wet mass including solvent and trace species is retained.
    pub fn from_location_load(
        day: u64,
        facility_id: u64,
        position: Point,
        load: &LocationLoad,
        product_t_per_day: f64,
        release: Release,
    ) -> Result<Self> {
        ensure(
            !load.incoming,
            "incoming process load cannot be an emission",
        )?;
        ensure(
            product_t_per_day.is_finite() && product_t_per_day >= 0.0,
            "invalid daily product rate",
        )?;
        ensure(
            load.mass_kg_per_t_product.is_finite() && load.mass_kg_per_t_product >= 0.0,
            "invalid load mass",
        )?;
        let mut stock = Stock::default();
        let mut mass = 0.0;
        for (species, kg) in &load.species_kg_per_t_product {
            ensure(kg.is_finite() && *kg >= 0.0, "invalid species load")?;
            stock.add_one(
                Chemical::from_species(species)?,
                rounded_ug(*kg * product_t_per_day)?,
            )?;
            mass += kg;
        }
        ensure(
            (mass - load.mass_kg_per_t_product).abs() <= 1e-7 * mass.max(1.0),
            "inconsistent boundary load total",
        )?;
        Ok(Self {
            day,
            facility_id,
            port: load.port.clone(),
            position,
            release,
            stock,
        })
    }
    /// Generic boundary output for salt bittern / other process graphs. Stream
    /// amounts are mol/s. Caller proves it is an unconsumed outgoing boundary,
    /// then supplies its port identity and actual operating seconds in this day.
    #[allow(clippy::too_many_arguments)] // Explicit process/environment adapter context.
    pub fn from_boundary_stream(
        day: u64,
        facility_id: u64,
        port: &str,
        position: Point,
        stream: &Stream,
        operating_seconds: f64,
        release: Release,
        model: &ProcessModel,
    ) -> Result<Self> {
        stream
            .validate()
            .map_err(|e| crate::Error::Invalid(e.to_string()))?;
        ensure(
            operating_seconds.is_finite() && (0.0..=86400.0).contains(&operating_seconds),
            "operating duration outside day",
        )?;
        let stock = Stock::new(
            stream
                .rates
                .amounts()
                .iter()
                .map(|(s, n)| {
                    let mass = s
                        .formula()
                        .molar_mass(&model.elements)
                        .map_err(|e| crate::Error::Invalid(e.to_string()))?
                        .0;
                    Ok((
                        Chemical::from_species(s)?,
                        Micrograms(rounded_ug(n.0 * mass * operating_seconds)?),
                    ))
                })
                .collect::<Result<Vec<_>>>()?,
        )?;
        Ok(Self {
            day,
            facility_id,
            port: port.into(),
            position,
            release,
            stock,
        })
    }
}
