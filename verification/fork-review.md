# OpenAstro Guider changes to carry forward

December 31, 2026 · [Phase 4 source pin](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e) · [All 128 issues by phase](fork-issues.md)

The behavioral reference is the OpenAstro fork. PHD2 supplies client compatibility and background. The [earlier pin](reference/source.json) remains the basis for the historical comparisons. There are [19 newer first-parent merges](https://github.com/open-astro/openastro-guider/compare/407a47ba...c6a483dc). The newer pin includes changes after release 3.2.0.

I enumerated both issue states and the pull requests returned by the public GitHub issues endpoint. The snapshot contains 124 closed issues, four open issues, 244 merged PRs and six closed unmerged PRs. The inventory assigns every issue to a lead phase. This is triage. It does not establish parity for every fix, including changes without issues. I checked the newer merges and the relevant star, controller and image sources. Other areas still need source and test review when implemented.

## Open issues

Phase 6 refresh on December 31 local time found four issue timestamp changes. The open set, issue titles and pinned code are unchanged. #346 carries the testing label and #355 awaits human review.

- [#115](https://github.com/open-astro/openastro-guider/issues/115) Keep every client optional. Exercise disconnects, daemon startup and unattended operation in Phases 6–8.
- [#142](https://github.com/open-astro/openastro-guider/issues/142) Reuse characterization and fault scenarios. Verify real displacement in addition to reported error before accepting a simulator result.
- [#346](https://github.com/open-astro/openastro-guider/issues/346) Mechanical angle support landed in [#373](https://github.com/open-astro/openastro-guider/pull/373). Phase 5 must test a logical sync without motion and a real turn. The off-axis rig check remains open.
- [#355](https://github.com/open-astro/openastro-guider/issues/355) [#364](https://github.com/open-astro/openastro-guider/pull/364) changed clipped sky and saturation with darks. Preserve the current SNR convention and centroid weighting until camera gain, noise and field data support recalibration.

## Decisions and gaps

| Area | Evidence and next check |
|---|---|
| Assistant | The [pilot](fixtures/assistant-gap/README.md) covers a stall but lacks full #344 window parity. Test #352's 1.25 arcsec cap in poor seeing, #345 declination and #354 seeing, drift and exposure advice. The pilot still falls back to a default above the cap. |
| Predictive PEC | #353 is in main despite the [individual PR](https://github.com/open-astro/openastro-guider/pull/367) closing unmerged. Verify source directly. Compare our [rolling grid](phase2.md) with the new integration, subset location, signed gear shift and reset after more than 5400 s of gear time since the prior midpoint. Rust now also resets more than 5400 s after the previous gear midpoint. The 10240 s elapsed guard remains a backstop. Recheck before session use. |
| Images | #351 and #356 retain ties and drop partial bins as Rust does. The newer [bad_pixels.cpp](https://github.com/open-astro/openastro-guider/blob/c6a483dc/src/bad_pixels.cpp) also imposes a clipped five-sigma residual noise floor missing in IMG-003. Test normal and quantized darks before adopting it. [JSON columns](fixtures/alpaca/README.md#alpaca-001) passed asymmetric square, portrait and landscape checks. |
| Stars | [Phase 4 tests](fixtures/stars/README.md) cover #342 and #365 on brightening, #261 on recovery tolerance, #262 on removal, #343 and [#362](https://github.com/open-astro/openastro-guider/pull/362) on sustained field motion and #355 on clipped sky and raw saturation. #140 needs calibration context and #231 and #226 also need session timing. |
| Calibration | [Phase 5 evidence](fixtures/calibration/README.md) covers #348 inverse transform, #349 drift fit, #350 trial pulse, [#377](https://github.com/open-astro/openastro-guider/pull/377) late stalls and #357 high declination, parity, guide speeds and sidereal units. Session events, equipment readings and physical checks remain open. |
| Session and equipment | Test #358 dither and comet motion, #369 steady waits, #370 full-pause capture, #371 reconnect, #340 first-frame failure, #341 disconnected gear and #347 full-frame restoration including [#378](https://github.com/open-astro/openastro-guider/pull/378). Include [#337](https://github.com/open-astro/openastro-guider/pull/337) dark-build cancellation and [#338](https://github.com/open-astro/openastro-guider/pull/338) post-home position. |

[Phase 7 simulation](fixtures/alpaca/README.md) covers #347 and #378 retained regions, #294 pulse gating and #346 mechanical readings. It exercises the device side of #84 standalone camera use, #340 first-frame failure and #371 disconnect. The [daemon probes](alpaca-gear.md) for client events and connection policy remain open, as do dark cancellation and post-home behavior. A failed mount status read now withholds Dec. Failed ROI writes stop before exposure.

[Phase 8 RPC](rpc-review.md) covers #118 refused calls and #176 exposure while disconnected. The TCP tests exercise client loss (#270) and enable TCP_NODELAY (#175). [HTTP replay](fixtures/http/README.md) tests #259 frame identifiers and repeated image reads (#258). [Guide Insight](fixtures/insight/README.md) covers a fixed Identity replay. Live log changes (#323), log rotation (#326), dynamic profiles and full fork compatibility are still open.

[Phase 9](fixtures/simulation/README.md) refreshed all 378 issue and PR records at the same pin. The comparison exercises the fork’s single-star and Identity kernels. Its injected target step bypasses client dither handling (#358) and its discrete waits cannot establish actual scheduler behavior (#369). Multi-star field motion (#343 and #362) and PEC timing (#353) need their own closed-loop cases.

[Phase 10](shadow-concurrent-review.md) rechecked the 378 records at the same pin. The simulator pairs raw pixels by image ID and bypasses HTTP caching (#259). Its timing ends before RA dispatch, so it cannot verify exposure overlap (#119). All simulated moves succeeded. The failed RA case (#294) still needs paired field evidence to compare the two engines.

[Phase 11 preparation](trial-stop-review.md) checked all 378 records at the same revision. For #294, a cancelled mount request now skips remaining readiness checks. A blocking HTTP call can still delay stop. The session rehearsal verifies no Dec write after uncertain RA delivery. Live stop timing and operator handoff remain open.

## Refresh at phase boundaries

Run `python3 scripts/fork_review.py` with authenticated GitHub CLI access. It compares issue and PR states, update times and main against [the snapshot](fork.json). Review differences, including reopened issues, before refreshing. A newer revision does not invalidate the recorded historical comparison. Keep separate evidence for intentional changes. Compare relevant source, test and changelog changes even if the issue list is unchanged. Keep the last reviewed pin available offline.
