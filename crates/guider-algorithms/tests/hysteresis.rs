use guider_algorithms::AxisController;
use guider_algorithms::Hysteresis;
use proptest::prelude::*;
use serde_json::Value;

fn expected() -> Vec<f64> {
    let evidence: Value = serde_json::from_str(include_str!(
        "../../../verification/reference/observed.json"
    ))
    .unwrap();
    serde_json::from_value(evidence["HYS-001"]["corrections_px"].clone()).unwrap()
}

fn compare(expected: &[f64], actual: &[f64]) -> Result<(), String> {
    for (i, (want, got)) in expected.iter().zip(actual).enumerate() {
        if want != got {
            return Err(format!(
                "HYS-001 step {}: expected {want} px, actual {got} px",
                i + 1
            ));
        }
    }
    if expected.len() != actual.len() {
        return Err(format!(
            "HYS-001 step {}: expected {} corrections, actual {}",
            expected.len().min(actual.len()) + 1,
            expected.len(),
            actual.len()
        ));
    }
    Ok(())
}

#[test]
fn identifies_first_mismatch_even_one_float_apart() {
    let reference = expected();
    let mut candidate = reference.clone();
    candidate[6] = 0.13482;
    candidate[9] = 1.0;
    assert_eq!(
        compare(&reference, &candidate).unwrap_err(),
        "HYS-001 step 7: expected 0.13482000000000002 px, actual 0.13482 px"
    );
    assert_eq!(compare(&reference, &reference), Ok(()));
}

#[test]
fn detects_missing_and_extra_corrections() {
    assert_eq!(
        compare(&[0.0], &[]).unwrap_err(),
        "HYS-001 step 1: expected 1 corrections, actual 0"
    );
    assert!(compare(&[0.0], &[0.0, 0.0]).unwrap_err().contains("step 2"));
}

#[test]
fn reproduces_reviewed_cpp_trace() {
    let case: Value = serde_json::from_str(include_str!(
        "../../../verification/fixtures/hysteresis/case.json"
    ))
    .unwrap();
    let mut controller = Hysteresis::new(
        case["aggression"].as_f64().unwrap(),
        case["hysteresis"].as_f64().unwrap(),
        case["min_move_px"].as_f64().unwrap(),
    );
    let mut actual = Vec::new();
    for step in case["steps_px"].as_array().unwrap() {
        if step == "reset" {
            controller.reset();
        } else {
            actual.push(controller.correct(step.as_f64().unwrap()));
        }
    }
    let reference = expected();
    assert_eq!(reference.len(), 10);
    compare(&reference, &actual).unwrap();
}

proptest! {
    #[test]
    fn suppressed_motion_clears_history(prior in -100.0..100.0, small in -0.199..0.199, next in 0.2..100.0) {
        let mut controller = Hysteresis::new(0.7, 0.1, 0.2);
        controller.correct(prior);
        prop_assert_eq!(controller.correct(small), 0.0);
        prop_assert_eq!(controller.correct(next), (0.9 * next) * 0.7);
    }
}
