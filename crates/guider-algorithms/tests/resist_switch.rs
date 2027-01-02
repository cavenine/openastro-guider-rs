use guider_algorithms::AxisController;
use guider_algorithms::resist_switch::{ResistSwitch, Veto};
use proptest::prelude::*;
use serde_json::{Value, json};

#[test]
fn reproduces_resist_switch_trace() {
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../verification/fixtures/resist-switch/case.json"
    ))
    .unwrap();
    let observed: Value = serde_json::from_str(include_str!(
        "../../../verification/fixtures/resist-switch/observed.json"
    ))
    .unwrap();
    let cases = fixture["cases"].as_array().unwrap();
    assert_eq!(cases.len(), observed.as_object().unwrap().len());
    for case in cases {
        let name = case["name"].as_str().unwrap();
        let mut controller = ResistSwitch::new(
            case["min_px"].as_f64().unwrap(),
            case["gain"].as_f64().unwrap(),
            case["fast"].as_bool().unwrap(),
        );
        let rows = observed[name].as_array().unwrap();
        let mut index = 0;
        for step in case["steps"].as_array().unwrap() {
            if step == "reset" {
                controller.reset();
            } else if let Some(v) = step["min_px"].as_f64() {
                controller.set_min_move(v);
            } else if let Some(v) = step["gain"].as_f64() {
                controller.set_aggression(v);
            } else if let Some(v) = step["fast"].as_bool() {
                controller.set_fast_switch(v);
            } else {
                let input = step.as_f64().unwrap();
                let result = controller.correct_with_veto(input);
                let veto = match result.veto {
                    Veto::None => "None",
                    Veto::BelowMinMove => "BelowMinMove",
                    Veto::NotCompelling => "NotCompelling",
                    Veto::NotGettingWorse => "NotGettingWorse",
                    Veto::Overshoot => "Overshoot",
                };
                let actual = json!([
                    result.correction_px,
                    result.direction,
                    veto,
                    result.fast_switched,
                    result.switched,
                    controller.history()
                ]);
                assert_eq!(
                    rows[index],
                    actual,
                    "RS-001 {name} step {} input {input} px",
                    index + 1
                );
                index += 1;
            }
        }
        assert_eq!(index, rows.len(), "RS-001 {name} length");
    }
}

proptest! {
    #[test]
    fn reversing_the_axis_mirrors_decisions(
        inputs in prop::collection::vec(-16i16..=16, 1..100),
        fast in any::<bool>(),
    ) {
        let mut positive = ResistSwitch::new(0.25, 0.75, fast);
        let mut negative = ResistSwitch::new(0.25, 0.75, fast);
        for input in inputs {
            let value = f64::from(input) / 16.0;
            let a = positive.correct_with_veto(value);
            let b = negative.correct_with_veto(-value);
            prop_assert_eq!(a.correction_px, -b.correction_px);
            prop_assert_eq!(a.direction, -b.direction);
            prop_assert_eq!(a.veto, b.veto);
            prop_assert_eq!(a.fast_switched, b.fast_switched);
            prop_assert_eq!(a.switched, b.switched);
        }
    }
}

#[test]
fn gain_update_preserves_direction_and_history() {
    let mut controller = ResistSwitch::new(0.25, 1.0, true);
    controller.correct_with_veto(1.0);
    let history = *controller.history();
    controller.set_aggression(0.5);
    assert_eq!(*controller.history(), history);
    let next = controller.correct_with_veto(0.25);
    assert!(!next.switched);
    assert_eq!(next.correction_px, 0.125);
}

#[test]
fn fast_switch_toggle_takes_effect_without_resetting_the_axis() {
    let mut controller = ResistSwitch::new(0.25, 1.0, true);
    controller.correct_with_veto(-1.0);
    let history = *controller.history();
    controller.set_fast_switch(false);
    assert_eq!(*controller.history(), history);
    let resisted = controller.correct_with_veto(1.0);
    assert!(!resisted.fast_switched);
    assert_eq!(resisted.direction, -1);
    assert_eq!(resisted.correction_px, 0.0);
    controller.set_fast_switch(true);
    let accepted = controller.correct_with_veto(1.0);
    assert!(accepted.fast_switched);
    assert_eq!(accepted.direction, 1);
    assert_eq!(accepted.correction_px, 1.0);
}
