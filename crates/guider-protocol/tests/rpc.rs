use guider_protocol::*;
use serde_json::{Value, json};

#[test]
fn idle_contract() {
    let cases: Vec<[Value; 2]> =
        serde_json::from_str(include_str!("../../../verification/fixtures/rpc/idle.json")).unwrap();
    for (i, [request, expected]) in cases.into_iter().enumerate() {
        let reply = Snapshot::default().respond(request.to_string().as_bytes());
        assert_eq!(
            reply.as_ref(),
            Some(&expected),
            "RPC-001 exchange {}",
            i + 1
        );
    }
}
#[test]
fn version_and_framing() {
    let view = Snapshot::default();
    let events = view.catch_up("local", 12345);
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[0],
        json!({"Event":"Version","Timestamp":12.345,"Host":"local","Inst":1,"PHDVersion":"0.0.0","PHDSubver":"rs","OverlapSupport":true,"MsgVersion":1,"Fork":"openastro-guider"})
    );
    assert_eq!(
        events[1],
        json!({"Event":"AppState","Timestamp":12.345,"Host":"local","Inst":1,"State":"Stopped"})
    );
    assert_eq!(
        view.respond(br#"{"method":"get_version","id":"x"}"#)
            .unwrap(),
        json!({"id":"x","jsonrpc":"2.0","result":{"version":"0.0.0-rs","phd_version":"0.0.0","phd_subver":"rs","msg_version":1,"fork":"openastro-guider","overlap_support":true}})
    );
    for invalid in [b"[".as_slice(), b"1", b""] {
        assert_eq!(view.respond(invalid).unwrap()["error"]["code"], -32700);
    }
    assert!(view.respond(br#"[{"method":"get_version"}]"#).is_none());
    assert_eq!(
        view.respond(format!("[{}]", vec!["1"; 101].join(",")).as_bytes())
            .unwrap()["error"]["code"],
        -32600
    );
    assert_eq!(
        view.respond(format!("[{}]", vec!["1"; 100].join(",")).as_bytes())
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        100
    );
}
