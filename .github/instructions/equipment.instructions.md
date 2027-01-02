---
applyTo: "crates/guider-alpaca/**,crates/guider-equipment/**,crates/guider-session/**,crates/guider-protocol/**,crates/guider-daemon/**,crates/guider-shadow/**,crates/guider-recording/**,crates/guider-simulator/**"
---
# Equipment and clients

Physical equipment uses ASCOM Alpaca exclusively. Keep vendor code in external drivers or bridges. Do not add alternative device transports, bundled SDKs, or vendor-specific escape routes. Exercise the protocol with stateful fakes.

Distinguish requested, acknowledged, and observed state. A commanded pulse does not establish physical motion. A logical rotator sync does not establish camera rotation. Verify actual dimensions after changing an ROI and handle partial writes. Simulate disconnection and late completions.

Keep PHD2 JSON-RPC compatibility in the protocol adapter. Compare observable event ordering, failures and asynchronous completion. Bound telemetry queues. Test a slow client, a crash, and reconnection against a no-client control. Shadow runners must lack actuator access.
