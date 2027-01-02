use guider_protocol::{Setup, Snapshot, Target};
use serde_json::{Value, json};

fn rpc(s: &mut Setup, method: &str, params: Value) -> Value {
    let request = json!({"method":method,"params":params,"id":"client"});
    Target::Simulator(s)
        .dispatch(&Snapshot::default(), request.to_string().as_bytes())
        .unwrap()
}
#[test]
fn settings_survive_clients() {
    let mut s = Setup::default();
    for (name, value) in [
        ("get_exposure", json!(1000)),
        ("get_dec_guide_mode", json!("Auto")),
        ("get_connected", json!(false)),
        ("get_profile", json!({"id":1,"name":"Simulator"})),
        (
            "get_profiles",
            json!([{"id":1,"name":"Simulator","selected":true}]),
        ),
        ("get_pixel_scale", json!(1.5)),
        ("get_lock_shift_params", json!({"enabled":false})),
    ] {
        assert_eq!(rpc(&mut s, name, json!([]))["result"], value);
    }
    let responses=Target::Simulator(&mut s).dispatch(&Snapshot::default(),br#"[{"method":"set_exposure","params":[2000]},{"method":"set_dec_guide_mode","params":{"mode":"North"},"id":1},{"method":"get_exposure","id":2}]"#).unwrap();
    assert_eq!(
        responses,
        json!([{"jsonrpc":"2.0","id":1,"result":0},{"jsonrpc":"2.0","id":2,"result":2000}])
    );
    assert_eq!(
        rpc(&mut s, "get_dec_guide_mode", json!([]))["result"],
        "North"
    );
    assert_eq!(rpc(&mut s, "set_connected", json!([true]))["result"], 0);
    assert_eq!(rpc(&mut s, "set_camera_gain", json!([37.1]))["result"], 0);
    assert_eq!(
        rpc(&mut s, "get_camera_gain", json!([]))["result"],
        json!({"Gain":37,"HasGainControl":true})
    );
    assert_eq!(
        rpc(&mut s, "get_current_equipment", json!([]))["result"]["camera"]["connected"],
        true
    );
    assert_eq!(
        rpc(
            &mut s,
            "set_connected",
            json!({"connected":false,"device":"rotator"})
        )["result"],
        0
    );
    assert_eq!(rpc(&mut s, "get_connected", json!([]))["result"], false);
    assert_eq!(
        rpc(&mut s, "get_connected", json!(["camera"]))["result"],
        true
    );
    assert_eq!(
        rpc(&mut s, "get_connected", json!(["mount"]))["result"],
        true
    );
    assert_eq!(
        rpc(&mut s, "get_connected", json!(["rotator"]))["result"],
        false
    );
    assert!(
        Target::ReadOnly
            .dispatch(
                &Snapshot::default(),
                br#"{"method":"set_connected","params":[true],"id":1}"#
            )
            .unwrap()["error"]
            .is_object()
    );
}
#[test]
fn rejected_changes() {
    let mut s = Setup::default();
    for (method, params, code) in [
        ("set_connected", json!([1]), -32602),
        ("set_connected", json!([true, "scope"]), -32602),
        ("set_camera_gain", json!([-1]), -32602),
        ("set_camera_gain", json!([101]), -32602),
        ("set_dec_guide_mode", json!([]), 1),
        ("set_dec_guide_mode", json!(["Either"]), 1),
        ("set_exposure", json!([0]), 1),
        ("set_exposure", json!({}), -32602),
    ] {
        assert_eq!(rpc(&mut s, method, params)["error"]["code"], code);
    }
    assert_eq!(rpc(&mut s, "get_exposure", json!([]))["result"], 1000);
    assert_eq!(rpc(&mut s, "get_connected", json!([]))["result"], false);
    assert_eq!(
        rpc(&mut s, "get_camera_gain", json!([]))["result"]["Gain"],
        0
    );
}
