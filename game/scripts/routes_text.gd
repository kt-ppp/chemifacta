extends RefCounted
## PH3c: the words of the screen 「製法」 and of the card's route steps
## (docs/design/ph3-routes.md, ph3b-route-texts.md). The session answers with
## codes; every catalog key is written out here.

# --- tables (generated from data/process/routes.toml) ---
## route key: the catalog keys of its texts (no "era" or "source" where unconfirmed).
const ROUTES := {
	"salt_open_pan": {"name": "routes.route.salt_open_pan.name", "era": "routes.route.salt_open_pan.era", "summary": "routes.route.salt_open_pan.summary", "pros": "routes.route.salt_open_pan.pros", "cons": "routes.route.salt_open_pan.cons", "needs": "routes.route.salt_open_pan.needs", "source": "routes.route.salt_open_pan.source"},
	"salt_solar_pond": {"name": "routes.route.salt_solar_pond.name", "era": "routes.route.salt_solar_pond.era", "summary": "routes.route.salt_solar_pond.summary", "pros": "routes.route.salt_solar_pond.pros", "cons": "routes.route.salt_solar_pond.cons", "needs": "routes.route.salt_solar_pond.needs", "source": "routes.route.salt_solar_pond.source"},
	"salt_purified": {"name": "routes.route.salt_purified.name", "summary": "routes.route.salt_purified.summary", "pros": "routes.route.salt_purified.pros", "cons": "routes.route.salt_purified.cons", "needs": "routes.route.salt_purified.needs"},
	"preserve_salted": {"name": "routes.route.preserve_salted.name", "era": "routes.route.preserve_salted.era", "summary": "routes.route.preserve_salted.summary", "pros": "routes.route.preserve_salted.pros", "cons": "routes.route.preserve_salted.cons", "needs": "routes.route.preserve_salted.needs", "source": "routes.route.preserve_salted.source"},
	"preserve_pickled": {"name": "routes.route.preserve_pickled.name", "era": "routes.route.preserve_pickled.era", "summary": "routes.route.preserve_pickled.summary", "pros": "routes.route.preserve_pickled.pros", "cons": "routes.route.preserve_pickled.cons", "needs": "routes.route.preserve_pickled.needs", "source": "routes.route.preserve_pickled.source"},
	"lime_kiln": {"name": "routes.route.lime_kiln.name", "era": "routes.route.lime_kiln.era", "summary": "routes.route.lime_kiln.summary", "pros": "routes.route.lime_kiln.pros", "cons": "routes.route.lime_kiln.cons", "needs": "routes.route.lime_kiln.needs", "source": "routes.route.lime_kiln.source"},
	"charcoal_kiln": {"name": "routes.route.charcoal_kiln.name", "era": "routes.route.charcoal_kiln.era", "summary": "routes.route.charcoal_kiln.summary", "pros": "routes.route.charcoal_kiln.pros", "cons": "routes.route.charcoal_kiln.cons", "needs": "routes.route.charcoal_kiln.needs", "source": "routes.route.charcoal_kiln.source"},
	"charcoal_retort": {"name": "routes.route.charcoal_retort.name", "era": "routes.route.charcoal_retort.era", "summary": "routes.route.charcoal_retort.summary", "pros": "routes.route.charcoal_retort.pros", "cons": "routes.route.charcoal_retort.cons", "needs": "routes.route.charcoal_retort.needs", "source": "routes.route.charcoal_retort.source"},
	"starch_grating": {"name": "routes.route.starch_grating.name", "summary": "routes.route.starch_grating.summary", "pros": "routes.route.starch_grating.pros", "cons": "routes.route.starch_grating.cons", "needs": "routes.route.starch_grating.needs", "source": "routes.route.starch_grating.source"},
	"glue_liming": {"name": "routes.route.glue_liming.name", "era": "routes.route.glue_liming.era", "summary": "routes.route.glue_liming.summary", "pros": "routes.route.glue_liming.pros", "cons": "routes.route.glue_liming.cons", "needs": "routes.route.glue_liming.needs", "source": "routes.route.glue_liming.source"},
	"glass_pot": {"name": "routes.route.glass_pot.name", "era": "routes.route.glass_pot.era", "summary": "routes.route.glass_pot.summary", "pros": "routes.route.glass_pot.pros", "cons": "routes.route.glass_pot.cons", "needs": "routes.route.glass_pot.needs", "source": "routes.route.glass_pot.source"},
	"glass_regenerative": {"name": "routes.route.glass_regenerative.name", "era": "routes.route.glass_regenerative.era", "summary": "routes.route.glass_regenerative.summary", "pros": "routes.route.glass_regenerative.pros", "cons": "routes.route.glass_regenerative.cons", "needs": "routes.route.glass_regenerative.needs", "source": "routes.route.glass_regenerative.source"},
	"soda_leblanc": {"name": "routes.route.soda_leblanc.name", "era": "routes.route.soda_leblanc.era", "summary": "routes.route.soda_leblanc.summary", "pros": "routes.route.soda_leblanc.pros", "cons": "routes.route.soda_leblanc.cons", "needs": "routes.route.soda_leblanc.needs", "source": "routes.route.soda_leblanc.source"},
	"soda_solvay": {"name": "routes.route.soda_solvay.name", "era": "routes.route.soda_solvay.era", "summary": "routes.route.soda_solvay.summary", "pros": "routes.route.soda_solvay.pros", "cons": "routes.route.soda_solvay.cons", "needs": "routes.route.soda_solvay.needs", "source": "routes.route.soda_solvay.source"},
	"iron_charcoal": {"name": "routes.route.iron_charcoal.name", "era": "routes.route.iron_charcoal.era", "summary": "routes.route.iron_charcoal.summary", "pros": "routes.route.iron_charcoal.pros", "cons": "routes.route.iron_charcoal.cons", "needs": "routes.route.iron_charcoal.needs", "source": "routes.route.iron_charcoal.source"},
	"iron_coke": {"name": "routes.route.iron_coke.name", "era": "routes.route.iron_coke.era", "summary": "routes.route.iron_coke.summary", "pros": "routes.route.iron_coke.pros", "cons": "routes.route.iron_coke.cons", "needs": "routes.route.iron_coke.needs", "source": "routes.route.iron_coke.source"},
	"iron_hot_blast": {"name": "routes.route.iron_hot_blast.name", "era": "routes.route.iron_hot_blast.era", "summary": "routes.route.iron_hot_blast.summary", "pros": "routes.route.iron_hot_blast.pros", "cons": "routes.route.iron_hot_blast.cons", "needs": "routes.route.iron_hot_blast.needs", "source": "routes.route.iron_hot_blast.source"},
	"coke_byproduct": {"name": "routes.route.coke_byproduct.name", "era": "routes.route.coke_byproduct.era", "summary": "routes.route.coke_byproduct.summary", "pros": "routes.route.coke_byproduct.pros", "cons": "routes.route.coke_byproduct.cons", "needs": "routes.route.coke_byproduct.needs", "source": "routes.route.coke_byproduct.source"},
	"soap_boiling": {"name": "routes.route.soap_boiling.name", "era": "routes.route.soap_boiling.era", "summary": "routes.route.soap_boiling.summary", "pros": "routes.route.soap_boiling.pros", "cons": "routes.route.soap_boiling.cons", "needs": "routes.route.soap_boiling.needs", "source": "routes.route.soap_boiling.source"},
	"superphosphate_sulfuric": {"name": "routes.route.superphosphate_sulfuric.name", "era": "routes.route.superphosphate_sulfuric.era", "summary": "routes.route.superphosphate_sulfuric.summary", "pros": "routes.route.superphosphate_sulfuric.pros", "cons": "routes.route.superphosphate_sulfuric.cons", "needs": "routes.route.superphosphate_sulfuric.needs", "source": "routes.route.superphosphate_sulfuric.source"},
	"amsulfate_gas_liquor": {"name": "routes.route.amsulfate_gas_liquor.name", "era": "routes.route.amsulfate_gas_liquor.era", "summary": "routes.route.amsulfate_gas_liquor.summary", "pros": "routes.route.amsulfate_gas_liquor.pros", "cons": "routes.route.amsulfate_gas_liquor.cons", "needs": "routes.route.amsulfate_gas_liquor.needs", "source": "routes.route.amsulfate_gas_liquor.source"},
	"amsulfate_synthetic": {"name": "routes.route.amsulfate_synthetic.name", "era": "routes.route.amsulfate_synthetic.era", "summary": "routes.route.amsulfate_synthetic.summary", "pros": "routes.route.amsulfate_synthetic.pros", "cons": "routes.route.amsulfate_synthetic.cons", "needs": "routes.route.amsulfate_synthetic.needs", "source": "routes.route.amsulfate_synthetic.source"},
	"bleach_electrolytic": {"name": "routes.route.bleach_electrolytic.name", "era": "routes.route.bleach_electrolytic.era", "summary": "routes.route.bleach_electrolytic.summary", "pros": "routes.route.bleach_electrolytic.pros", "cons": "routes.route.bleach_electrolytic.cons", "needs": "routes.route.bleach_electrolytic.needs", "source": "routes.route.bleach_electrolytic.source"},
	"alizarin_anthracene": {"name": "routes.route.alizarin_anthracene.name", "era": "routes.route.alizarin_anthracene.era", "summary": "routes.route.alizarin_anthracene.summary", "pros": "routes.route.alizarin_anthracene.pros", "cons": "routes.route.alizarin_anthracene.cons", "needs": "routes.route.alizarin_anthracene.needs", "source": "routes.route.alizarin_anthracene.source"},
	"copper_smelt": {"name": "routes.route.copper_smelt.name", "era": "routes.route.copper_smelt.era", "summary": "routes.route.copper_smelt.summary", "pros": "routes.route.copper_smelt.pros", "cons": "routes.route.copper_smelt.cons", "needs": "routes.route.copper_smelt.needs", "source": "routes.route.copper_smelt.source"},
	"copper_leach": {"name": "routes.route.copper_leach.name", "era": "routes.route.copper_leach.era", "summary": "routes.route.copper_leach.summary", "pros": "routes.route.copper_leach.pros", "cons": "routes.route.copper_leach.cons", "needs": "routes.route.copper_leach.needs", "source": "routes.route.copper_leach.source"},
	"copper_bought": {"name": "routes.route.copper_bought.name", "era": "routes.route.copper_bought.era", "summary": "routes.route.copper_bought.summary", "pros": "routes.route.copper_bought.pros", "cons": "routes.route.copper_bought.cons", "needs": "routes.route.copper_bought.needs", "source": "routes.route.copper_bought.source"},
	"lead_reverb": {"name": "routes.route.lead_reverb.name", "era": "routes.route.lead_reverb.era", "summary": "routes.route.lead_reverb.summary", "pros": "routes.route.lead_reverb.pros", "cons": "routes.route.lead_reverb.cons", "needs": "routes.route.lead_reverb.needs", "source": "routes.route.lead_reverb.source"},
	"lead_blast": {"name": "routes.route.lead_blast.name", "era": "routes.route.lead_blast.era", "summary": "routes.route.lead_blast.summary", "pros": "routes.route.lead_blast.pros", "cons": "routes.route.lead_blast.cons", "needs": "routes.route.lead_blast.needs", "source": "routes.route.lead_blast.source"},
	"ammonia_haber_electrolysis": {"name": "routes.route.ammonia_haber_electrolysis.name", "era": "routes.route.ammonia_haber_electrolysis.era", "summary": "routes.route.ammonia_haber_electrolysis.summary", "pros": "routes.route.ammonia_haber_electrolysis.pros", "cons": "routes.route.ammonia_haber_electrolysis.cons", "needs": "routes.route.ammonia_haber_electrolysis.needs", "source": "routes.route.ammonia_haber_electrolysis.source"},
	"ammonia_haber_coal": {"name": "routes.route.ammonia_haber_coal.name", "era": "routes.route.ammonia_haber_coal.era", "summary": "routes.route.ammonia_haber_coal.summary", "pros": "routes.route.ammonia_haber_coal.pros", "cons": "routes.route.ammonia_haber_coal.cons", "needs": "routes.route.ammonia_haber_coal.needs", "source": "routes.route.ammonia_haber_coal.source"},
	"nitric_retort": {"name": "routes.route.nitric_retort.name", "era": "routes.route.nitric_retort.era", "summary": "routes.route.nitric_retort.summary", "pros": "routes.route.nitric_retort.pros", "cons": "routes.route.nitric_retort.cons", "needs": "routes.route.nitric_retort.needs", "source": "routes.route.nitric_retort.source"},
	"nitric_ostwald": {"name": "routes.route.nitric_ostwald.name", "era": "routes.route.nitric_ostwald.era", "summary": "routes.route.nitric_ostwald.summary", "pros": "routes.route.nitric_ostwald.pros", "cons": "routes.route.nitric_ostwald.cons", "needs": "routes.route.nitric_ostwald.needs", "source": "routes.route.nitric_ostwald.source"},
	"aluminium_hall": {"name": "routes.route.aluminium_hall.name", "era": "routes.route.aluminium_hall.era", "summary": "routes.route.aluminium_hall.summary", "pros": "routes.route.aluminium_hall.pros", "cons": "routes.route.aluminium_hall.cons", "needs": "routes.route.aluminium_hall.needs", "source": "routes.route.aluminium_hall.source"},
	"lamp_crude": {"name": "routes.route.lamp_crude.name", "era": "routes.route.lamp_crude.era", "summary": "routes.route.lamp_crude.summary", "pros": "routes.route.lamp_crude.pros", "cons": "routes.route.lamp_crude.cons", "needs": "routes.route.lamp_crude.needs", "source": "routes.route.lamp_crude.source"},
	"lamp_shale": {"name": "routes.route.lamp_shale.name", "era": "routes.route.lamp_shale.era", "summary": "routes.route.lamp_shale.summary", "pros": "routes.route.lamp_shale.pros", "cons": "routes.route.lamp_shale.cons", "needs": "routes.route.lamp_shale.needs", "source": "routes.route.lamp_shale.source"},
	"rubber_vulcanize": {"name": "routes.route.rubber_vulcanize.name", "era": "routes.route.rubber_vulcanize.era", "summary": "routes.route.rubber_vulcanize.summary", "pros": "routes.route.rubber_vulcanize.pros", "cons": "routes.route.rubber_vulcanize.cons", "needs": "routes.route.rubber_vulcanize.needs", "source": "routes.route.rubber_vulcanize.source"},
	"resin_bakelite": {"name": "routes.route.resin_bakelite.name", "era": "routes.route.resin_bakelite.era", "summary": "routes.route.resin_bakelite.summary", "pros": "routes.route.resin_bakelite.pros", "cons": "routes.route.resin_bakelite.cons", "needs": "routes.route.resin_bakelite.needs", "source": "routes.route.resin_bakelite.source"},
	"resin_synthetic_phenol": {"name": "routes.route.resin_synthetic_phenol.name", "summary": "routes.route.resin_synthetic_phenol.summary", "pros": "routes.route.resin_synthetic_phenol.pros", "cons": "routes.route.resin_synthetic_phenol.cons", "needs": "routes.route.resin_synthetic_phenol.needs", "source": "routes.route.resin_synthetic_phenol.source"},
	"soda_plant_ash": {"name": "routes.route.soda_plant_ash.name", "era": "routes.route.soda_plant_ash.era", "summary": "routes.route.soda_plant_ash.summary", "pros": "routes.route.soda_plant_ash.pros", "cons": "routes.route.soda_plant_ash.cons", "needs": "routes.route.soda_plant_ash.needs", "source": "routes.route.soda_plant_ash.source"},
	"bleach_manganese": {"name": "routes.route.bleach_manganese.name", "era": "routes.route.bleach_manganese.era", "summary": "routes.route.bleach_manganese.summary", "pros": "routes.route.bleach_manganese.pros", "cons": "routes.route.bleach_manganese.cons", "needs": "routes.route.bleach_manganese.needs", "source": "routes.route.bleach_manganese.source"},
	"bleach_deacon": {"name": "routes.route.bleach_deacon.name", "era": "routes.route.bleach_deacon.era", "summary": "routes.route.bleach_deacon.summary", "pros": "routes.route.bleach_deacon.pros", "cons": "routes.route.bleach_deacon.cons", "needs": "routes.route.bleach_deacon.needs", "source": "routes.route.bleach_deacon.source"},
	"sulfuric_contact": {"name": "routes.route.sulfuric_contact.name", "era": "routes.route.sulfuric_contact.era", "summary": "routes.route.sulfuric_contact.summary", "pros": "routes.route.sulfuric_contact.pros", "cons": "routes.route.sulfuric_contact.cons", "needs": "routes.route.sulfuric_contact.needs", "source": "routes.route.sulfuric_contact.source"},
	"ammonia_cyanamide": {"name": "routes.route.ammonia_cyanamide.name", "era": "routes.route.ammonia_cyanamide.era", "summary": "routes.route.ammonia_cyanamide.summary", "pros": "routes.route.ammonia_cyanamide.pros", "cons": "routes.route.ammonia_cyanamide.cons", "needs": "routes.route.ammonia_cyanamide.needs", "source": "routes.route.ammonia_cyanamide.source"},
	"nitric_arc": {"name": "routes.route.nitric_arc.name", "era": "routes.route.nitric_arc.era", "summary": "routes.route.nitric_arc.summary", "pros": "routes.route.nitric_arc.pros", "cons": "routes.route.nitric_arc.cons", "needs": "routes.route.nitric_arc.needs", "source": "routes.route.nitric_arc.source"},
	"aluminium_sodium": {"name": "routes.route.aluminium_sodium.name", "era": "routes.route.aluminium_sodium.era", "summary": "routes.route.aluminium_sodium.summary", "pros": "routes.route.aluminium_sodium.pros", "cons": "routes.route.aluminium_sodium.cons", "needs": "routes.route.aluminium_sodium.needs", "source": "routes.route.aluminium_sodium.source"},
	"alizarin_madder": {"name": "routes.route.alizarin_madder.name", "era": "routes.route.alizarin_madder.era", "summary": "routes.route.alizarin_madder.summary", "pros": "routes.route.alizarin_madder.pros", "cons": "routes.route.alizarin_madder.cons", "needs": "routes.route.alizarin_madder.needs", "source": "routes.route.alizarin_madder.source"},
}
## step key: name, site sentence and ratio label.
const STEPS := {
	"salt_evaporate": {"name": "routes.step.salt_evaporate.name", "site": "routes.step.salt_evaporate.site"},
	"brine_purify": {"name": "routes.step.brine_purify.name", "site": "routes.step.brine_purify.site"},
	"preserve_salt": {"name": "routes.step.preserve_salt.name", "site": "routes.step.preserve_salt.site", "ratio": "routes.step.preserve_salt.ratio"},
	"preserve_vinegar": {"name": "routes.step.preserve_vinegar.name", "site": "routes.step.preserve_vinegar.site", "ratio": "routes.step.preserve_vinegar.ratio"},
	"limestone_burn": {"name": "routes.step.limestone_burn.name", "site": "routes.step.limestone_burn.site"},
	"wood_carbonize": {"name": "routes.step.wood_carbonize.name", "site": "routes.step.wood_carbonize.site"},
	"wood_distill": {"name": "routes.step.wood_distill.name", "site": "routes.step.wood_distill.site"},
	"starch": {"name": "routes.step.starch.name", "site": "routes.step.starch.site", "ratio": "routes.step.starch.ratio"},
	"glue_boil": {"name": "routes.step.glue_boil.name", "site": "routes.step.glue_boil.site"},
	"glass_melt": {"name": "routes.step.glass_melt.name", "site": "routes.step.glass_melt.site"},
	"glass_melt_regenerative": {"name": "routes.step.glass_melt_regenerative.name", "site": "routes.step.glass_melt_regenerative.site"},
	"hcl_saltcake": {"name": "routes.step.hcl_saltcake.name", "site": "routes.step.hcl_saltcake.site", "ratio": "routes.step.hcl_saltcake.ratio"},
	"black_ash": {"name": "routes.step.black_ash.name", "site": "routes.step.black_ash.site"},
	"ammonia_soda": {"name": "routes.step.ammonia_soda.name", "site": "routes.step.ammonia_soda.site"},
	"ammonia_recover": {"name": "routes.step.ammonia_recover.name", "site": "routes.step.ammonia_recover.site"},
	"iron_smelt_charcoal": {"name": "routes.step.iron_smelt_charcoal.name", "site": "routes.step.iron_smelt_charcoal.site"},
	"iron_smelt_coke": {"name": "routes.step.iron_smelt_coke.name", "site": "routes.step.iron_smelt_coke.site"},
	"iron_smelt_hot": {"name": "routes.step.iron_smelt_hot.name", "site": "routes.step.iron_smelt_hot.site"},
	"coke": {"name": "routes.step.coke.name", "site": "routes.step.coke.site"},
	"causticize": {"name": "routes.step.causticize.name", "site": "routes.step.causticize.site"},
	"saponify": {"name": "routes.step.saponify.name", "site": "routes.step.saponify.site"},
	"lead_chamber": {"name": "routes.step.lead_chamber.name", "site": "routes.step.lead_chamber.site", "ratio": "routes.step.lead_chamber.ratio"},
	"superphosphate": {"name": "routes.step.superphosphate.name", "site": "routes.step.superphosphate.site", "ratio": "routes.step.superphosphate.ratio"},
	"ammonium_sulfate": {"name": "routes.step.ammonium_sulfate.name", "site": "routes.step.ammonium_sulfate.site", "ratio": "routes.step.ammonium_sulfate.ratio"},
	"salt_electrolysis": {"name": "routes.step.salt_electrolysis.name", "site": "routes.step.salt_electrolysis.site"},
	"bleach": {"name": "routes.step.bleach.name", "site": "routes.step.bleach.site"},
	"tar_distill": {"name": "routes.step.tar_distill.name", "site": "routes.step.tar_distill.site"},
	"alizarin_synth": {"name": "routes.step.alizarin_synth.name", "site": "routes.step.alizarin_synth.site"},
	"copper_roast_smelt": {"name": "routes.step.copper_roast_smelt.name", "site": "routes.step.copper_roast_smelt.site"},
	"copper_wet": {"name": "routes.step.copper_wet.name", "site": "routes.step.copper_wet.site"},
	"copper_fire": {"name": "routes.step.copper_fire.name", "site": "routes.step.copper_fire.site"},
	"copper_refine": {"name": "routes.step.copper_refine.name", "site": "routes.step.copper_refine.site"},
	"lead_reverb": {"name": "routes.step.lead_reverb.name", "site": "routes.step.lead_reverb.site"},
	"lead_blast": {"name": "routes.step.lead_blast.name", "site": "routes.step.lead_blast.site"},
	"hydrogen_electro": {"name": "routes.step.hydrogen_electro.name", "site": "routes.step.hydrogen_electro.site", "ratio": "routes.step.hydrogen_electro.ratio"},
	"syngas_coal": {"name": "routes.step.syngas_coal.name", "site": "routes.step.syngas_coal.site"},
	"ammonia_synth": {"name": "routes.step.ammonia_synth.name", "site": "routes.step.ammonia_synth.site"},
	"ammonia_synth_electrolysis": {"name": "routes.step.ammonia_synth_electrolysis.name", "site": "routes.step.ammonia_synth_electrolysis.site"},
	"ammonia_synth_coal": {"name": "routes.step.ammonia_synth_coal.name", "site": "routes.step.ammonia_synth_coal.site"},
	"nitric_retort": {"name": "routes.step.nitric_retort.name", "site": "routes.step.nitric_retort.site", "ratio": "routes.step.nitric_retort.ratio"},
	"ammonia_oxidize": {"name": "routes.step.ammonia_oxidize.name", "site": "routes.step.ammonia_oxidize.site", "ratio": "routes.step.ammonia_oxidize.ratio"},
	"bayer": {"name": "routes.step.bayer.name", "site": "routes.step.bayer.site"},
	"anode": {"name": "routes.step.anode.name", "site": "routes.step.anode.site", "ratio": "routes.step.anode.ratio"},
	"fluoride": {"name": "routes.step.fluoride.name", "site": "routes.step.fluoride.site", "ratio": "routes.step.fluoride.ratio"},
	"al_electrolysis": {"name": "routes.step.al_electrolysis.name", "site": "routes.step.al_electrolysis.site"},
	"petroleum_refine": {"name": "routes.step.petroleum_refine.name", "site": "routes.step.petroleum_refine.site"},
	"shale_retort": {"name": "routes.step.shale_retort.name", "site": "routes.step.shale_retort.site"},
	"rubber_cure": {"name": "routes.step.rubber_cure.name", "site": "routes.step.rubber_cure.site", "ratio": "routes.step.rubber_cure.ratio"},
	"formalin": {"name": "routes.step.formalin.name", "site": "routes.step.formalin.site", "ratio": "routes.step.formalin.ratio"},
	"tar_phenol": {"name": "routes.step.tar_phenol.name", "site": "routes.step.tar_phenol.site"},
	"synth_phenol": {"name": "routes.step.synth_phenol.name", "site": "routes.step.synth_phenol.site"},
	"phenolic_cure": {"name": "routes.step.phenolic_cure.name", "site": "routes.step.phenolic_cure.site", "ratio": "routes.step.phenolic_cure.ratio"},
}
## material code: its name.
const MATERIALS := {
	"brine": "routes.material.brine",
	"salt": "great_work.item.salt",
	"soda_ash": "great_work.item.soda_ash",
	"quicklime": "great_work.item.quicklime",
	"purified_brine": "routes.material.purified_brine",
	"meat": "works.item.animal_meat",
	"crops": "routes.material.crops",
	"preserved_food": "great_work.item.preserved_food",
	"vinegar": "routes.material.vinegar",
	"limestone": "great_work.resource.limestone",
	"wood": "works.item.wood",
	"charcoal": "great_work.item.charcoal",
	"methanol": "works.item.methanol",
	"tuber": "works.item.ferm_tuber",
	"water": "routes.material.water",
	"dried_starch": "great_work.item.dried_starch",
	"hide_pieces": "works.item.hide_pieces",
	"bone": "works.item.animal_bone",
	"animal_glue": "great_work.item.animal_glue",
	"river_sand": "planet.resource.river_sand",
	"glass": "great_work.item.glass",
	"sulfuric_acid": "routes.material.sulfuric_acid",
	"salt_cake": "routes.material.salt_cake",
	"hydrochloric_acid": "works.item.hydrochloric_acid",
	"coal": "works.kiln_fuel.coal",
	"ammonia_gas": "routes.material.ammonia_gas",
	"ammonia_mother_liquor": "routes.material.ammonia_mother_liquor",
	"slaked_lime": "works.item.slaked_lime",
	"hematite": "planet.resource.hematite",
	"pig_iron": "great_work.item.pig_iron",
	"coke": "great_work.item.coke",
	"coal_tar": "works.item.tar",
	"ammonia_liquor": "works.item.liquor",
	"caustic_liquor": "works.item.caustic_liquor",
	"fat": "routes.material.fat",
	"soap": "great_work.item.soap",
	"sulfur": "planet.resource.native_sulfur",
	"nitre": "works.item.nitre",
	"phosphate": "routes.material.phosphate",
	"superphosphate": "works.item.superphosphate",
	"ammonium_sulfate": "works.item.ammonium_sulfate",
	"caustic_soda": "works.item.caustic_soda",
	"chlorine": "routes.material.chlorine",
	"hydrogen": "routes.material.hydrogen",
	"bleaching_powder": "works.item.bleaching_powder",
	"crude_anthracene": "works.item.crude_anthracene",
	"tar_oils": "routes.material.tar_oils",
	"alizarin_paste": "works.item.alizarin_paste",
	"copper_ore": "planet.resource.copper_ore",
	"blister_copper": "works.item.blister_copper",
	"oxide_copper_ore": "routes.material.oxide_copper_ore",
	"cement_copper": "works.item.cement_copper",
	"anode_copper": "works.item.anode_copper",
	"refined_copper": "works.item.refined_copper",
	"lead_ore": "planet.resource.lead_ore",
	"lead_bullion": "works.item.lead_bullion",
	"air": "routes.material.air",
	"synthesis_gas": "routes.material.synthesis_gas",
	"liquid_ammonia": "works.item.liquid_ammonia",
	"nitratine": "planet.resource.nitratine",
	"nitric_acid": "works.item.nitric_acid",
	"bauxite": "planet.resource.aluminium_ore",
	"alumina": "works.item.alumina",
	"pitch": "works.item.pitch",
	"carbon_anode": "works.item.carbon_anode",
	"fluorspar": "routes.material.fluorspar",
	"cryolite": "works.item.cryolite",
	"aluminium_fluoride": "works.item.aluminium_fluoride",
	"aluminium": "works.item.aluminium",
	"crude_oil": "routes.material.crude_oil",
	"lamp_oil": "works.market_item.lamp_oil",
	"oil_shale": "routes.material.oil_shale",
	"shale_crude_oil": "works.item.retort_crude_oil",
	"crude_rubber": "works.item.crude_rubber",
	"rubber_goods": "works.item.rubber_goods",
	"formalin": "works.item.formalin",
	"phenol": "works.item.phenol",
	"phenolic_resin": "works.item.phenolic_resin",
}
# --- end of tables ---

## The experiment screens by their code in routes.toml: [title key, panel
## script]. "bench" is the lab bench itself.
const SCREENS := {
	"bench": ["sandbox_bar.navigation.text_5", ""],
	"recovery": ["lab_bench.build_header.button", "res://scripts/recovery_panel.gd"],
	"sulfuric": ["sulfuric_panel.title", "res://scripts/sulfuric_panel.gd"],
	"metallurgy": ["metallurgy_panel.title", "res://scripts/metallurgy_panel.gd"],
	"ceramics": ["ceramics_panel.title", "res://scripts/ceramics_panel.gd"],
	"soap": ["soap_panel.title", "res://scripts/soap_panel.gd"],
	"fertilizer": ["fertilizer_panel.title", "res://scripts/fertilizer_panel.gd"],
	"elec": ["elec_panel.title", "res://scripts/elec_panel.gd"],
	"organic": ["organic_panel.title", "res://scripts/organic_panel.gd"],
	"high_pressure": ["hp_panel.title", "res://scripts/high_pressure_panel.gd"],
	"polymer": ["polymer_panel.title", "res://scripts/polymer_panel.gd"],
	"petroleum": ["petroleum_lab.title", "res://scripts/petroleum_lab_panel.gd"],
	"chemistry": ["chem_panel.title", "res://scripts/chem_panel.gd"],
}
const STATES := {"untried": "routes.state.untried", "bench": "routes.state.bench",
	"pilot": "routes.state.pilot", "factory": "routes.state.factory"}


static func t(key: String) -> String:
	return str(TranslationServer.translate(key))


## A route's text ("name", "era", "summary", "pros", "cons", "needs",
## "source"); "" for one that is not shown.
static func route(key: String, part: String) -> String:
	var texts: Dictionary = ROUTES.get(key, {})
	return t(str(texts[part])) if texts.has(part) else ""


static func step(key: String, part: String) -> String:
	var texts: Dictionary = STEPS.get(key, {})
	return t(str(texts[part])) if texts.has(part) else ""


static func material(code: String) -> String:
	return t(MATERIALS[code]) if MATERIALS.has(code) else code


static func materials(codes: Array) -> String:
	var names: PackedStringArray = []
	for code: Variant in codes:
		names.append(material(str(code)))
	return t("great_work.next.separator").join(names)


static func screen_name(code: String) -> String:
	return t(SCREENS[code][0]) if SCREENS.has(code) else code
