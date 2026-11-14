use chemifacta_core::brine_purification::PurificationSettings;
use chemifacta_industry::capital::PurificationEquipment;
use chemifacta_process::ProcessModel;
fn close(a: f64, b: f64) {
    assert!(
        (a - b).abs() < 1e-10 * a.abs().max(b.abs()).max(1.0),
        "{a} != {b}"
    );
}
#[test]
fn purification_geometry_meets_both_physical_requirements_without_a_flow_cap() {
    let mut s = PurificationSettings::bundled().unwrap();
    let model = ProcessModel::soda().unwrap();
    let q = 0.001;
    let g = PurificationEquipment::for_flow(&s, q, 0.7).unwrap();
    close(g.working_volume_each_m3 / q, s.settling_time_s);
    assert!(q / g.plan_area_each_m2 <= s.settling_velocity_m_s);
    close(g.dimensions().liquid_depth_m(), s.liquid_depth_m);
    close(g.dimensions().working_volume_m3(), g.working_volume_each_m3);
    close(g.footprint_m2, 2.0 * g.plan_area_each_m2);
    let larger = PurificationEquipment::for_flow(&s, q * 4.0, 0.7).unwrap();
    close(larger.footprint_m2 / g.footprint_m2, 4.0);
    close(
        larger.installed_cost_silver(&model).unwrap() / g.installed_cost_silver(&model).unwrap(),
        4.0_f64.powf(model.parameters.cost_exponent),
    );
    s.settling_velocity_m_s *= 0.1;
    let slow = PurificationEquipment::for_flow(&s, q, 0.7).unwrap();
    close(q / slow.plan_area_each_m2, s.settling_velocity_m_s);
    assert!(slow.working_volume_each_m3 / q > s.settling_time_s);
    s.settling_velocity_m_s = 0.0;
    assert!(PurificationEquipment::for_flow(&s, q, 0.7).is_err());
}
