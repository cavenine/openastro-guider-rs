use guider_algorithms::{
    AxisController, Hysteresis,
    filters::{Identity, Lowpass, Lowpass2, ZFilter},
    resist_switch::ResistSwitch,
};

#[test]
fn resetting_each_controller_replays_the_same_corrections() {
    let controllers: [&mut dyn AxisController; 6] = [
        &mut Identity,
        &mut Hysteresis::new(0.9, 0.1, 0.08),
        &mut ResistSwitch::new(0.08, 0.75, true),
        &mut Lowpass::new(5., 0.25),
        &mut Lowpass2::new(80., 0.25),
        &mut ZFilter::new(2., 0.1),
    ];
    for controller in controllers {
        let trace =
            |c: &mut dyn AxisController| [1., -0.3, -0.1, 1., 0.5, 0.6, 0.7].map(|x| c.correct(x));
        let first = trace(controller);
        assert!(first.iter().any(|&x| x != 0.));
        controller.reset();
        assert_eq!(first, trace(controller));
    }
}
