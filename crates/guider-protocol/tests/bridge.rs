use guider_protocol::Snapshot;
use serde_json::{Value, json};
fn call(v: Value) -> Value {
    let mut called = false;
    let reply = Snapshot::bridge()
        .bridge_call(&serde_json::to_vec(&v).unwrap(), true, &mut |command| {
            assert!(matches!(command, guider_protocol::bridge::Command::Stop));
            called = true;
            Ok(())
        })
        .unwrap();
    assert_eq!(
        called,
        v["method"] == "stop_capture" && v.get("params").is_none(),
        "{v}"
    );
    reply
}

#[test]
fn fixed_profile() {
    assert_eq!(call(json!({"method":"stop_capture","id":4}))["result"], 0);
    for (method, params, expected) in [
        ("get_connected", json!(["camera"]), json!(true)),
        ("get_connected", json!(["rotator"]), json!(false)),
        ("get_calibrated", json!([]), json!(true)),
        (
            "get_camera_gain",
            json!([]),
            json!({"HasGainControl":false}),
        ),
        ("set_dec_guide_mode", json!({"mode":"Auto"}), json!(0)),
        ("set_exposure", json!([1000]), json!(0)),
    ] {
        assert_eq!(
            call(json!({"method":method,"params":params,"id":2}))["result"],
            expected,
            "{method}"
        );
    }
    assert_eq!(
        call(json!({"method":"get_current_equipment","id":0}))["result"]["mount"]["connected"],
        true
    );
    for (method, params) in [
        ("get_connected", json!(["unknown"])),
        ("set_connected", json!([true, "rotator"])),
        ("guide", json!([{}, true])),
        ("guide", json!([{}, false, [1]])),
        ("guide", json!({"roi":[1]})),
        ("guide", json!({"settle":{"pixels":0,"time":1,"timeout":1}})),
        ("guide", json!({"settle":{"pixels":1,"time":1,"timeout":1}})),
        ("dither", json!([1, false, {}])),
        ("dither", json!([0, true, {}])),
        ("dither", json!([5, true, {}])),
        ("set_exposure", json!([1500])),
        ("set_dec_guide_mode", json!({"mode":"Off"})),
        ("stop_capture", json!(5)),
        ("set_camera_gain", json!([0])),
    ] {
        assert!(
            call(json!({"method":method,"params":params,"id":3}))["error"].is_object(),
            "{method}"
        );
    }
    assert!(call(json!([{"method":"get_connected","id":1}]))["error"].is_object());
    assert!(
        Snapshot::bridge()
            .bridge_call(b"?", false, &mut |_| unreachable!())
            .unwrap()["error"]
            .is_object()
    );
}
