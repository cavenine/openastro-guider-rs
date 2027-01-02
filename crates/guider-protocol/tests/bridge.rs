use guider_protocol::{Bridge, Snapshot, Target};
use serde_json::{Value, json};
fn call(v: Value) -> Value {
    let mut called = false;
    let reply = Target::Bridge(Bridge {
        connected: true,
        apply: &mut |command| {
            assert!(matches!(command, guider_protocol::bridge::Command::Stop));
            called = true;
            Ok(())
        },
    })
    .dispatch(&Snapshot::bridge(), &serde_json::to_vec(&v).unwrap())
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
    assert_eq!(call(json!(1))["error"]["code"], -32700);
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
        Target::Bridge(Bridge {
            connected: false,
            apply: &mut |_| unreachable!()
        })
        .dispatch(&Snapshot::bridge(), b"?")
        .unwrap()["error"]
            .is_object()
    );
}

#[test]
fn fixed_settings_accept_both_parameter_forms_and_report_accurate_readbacks() {
    for (setter, input, getter, value) in [
        (
            "set_exposure",
            json!({"exposure":1000}),
            "get_exposure",
            json!(1000),
        ),
        (
            "set_dec_guide_mode",
            json!(["Auto"]),
            "get_dec_guide_mode",
            json!("Auto"),
        ),
    ] {
        assert_eq!(
            call(json!({"method":setter,"params":input,"id":"ok"})),
            json!({"jsonrpc":"2.0","id":"ok","result":0})
        );
        assert_eq!(call(json!({"method":getter,"id":1}))["result"], value);
    }
    for (method, params) in [
        ("set_exposure", json!({"exposure":500})),
        ("set_dec_guide_mode", json!(["North"])),
    ] {
        assert_eq!(
            call(json!({"method":method,"params":params,"id":"bad"}))["error"]["code"],
            1
        );
    }
    assert_eq!(
        call(json!({"method":"get_exposure","id":1}))["result"],
        1000
    );
    assert_eq!(
        call(json!({"method":"get_dec_guide_mode","id":1}))["result"],
        "Auto"
    );
}

#[test]
fn bridge_notification_executes_without_reply() {
    use guider_protocol::bridge::Command;
    let mut calls = 0;
    for line in [
        json!({"method":"set_connected","params":{"connected":true,"device":"all"}}),
        json!({"method":"guide","params":[{"pixels":1,"time":0,"timeout":5},false,null]}),
        json!({"method":"set_dec_guide_mode","params":["Off"]}),
        json!({"method":"bad"}),
    ] {
        let reply = Target::Bridge(Bridge {
            connected: false,
            apply: &mut |cmd| {
                calls += 1;
                match cmd {
                    Command::Connect(true) => Ok(()),
                    Command::Guide(_) => Err("busy"),
                    _ => panic!("unexpected command"),
                }
            },
        })
        .dispatch(&Snapshot::bridge(), line.to_string().as_bytes());
        assert!(reply.is_none());
    }
    assert_eq!(calls, 2);
}
