# OpenAstro Guider issue inventory

December 31, 2026 · [Review and follow-ups](fork-review.md) · [GitHub issue tracker](https://github.com/open-astro/openastro-guider/issues)

Each issue has one lead phase. Links use the fork’s issue titles at capture. State describes GitHub only. A closed issue still needs Rust evidence if its behavior applies.

## Phase 1 · Build, test infrastructure and inherited C++ hazards

- Closed · [#325 test_algorithm_slot fails the .deb build on Raspberry Pi 5: TSan does not support 47-bit VMA](https://github.com/open-astro/openastro-guider/issues/325)
- Closed · [#233 e2e faults lane: one failed guiding scenario cascades into later ones](https://github.com/open-astro/openastro-guider/issues/233)
- Closed · [#211 e2e faults lane: scenario_fake_killed is timing-flaky on the first Alert text](https://github.com/open-astro/openastro-guider/issues/211)
- Closed · [#168 UBSan: member calls on a null pFrame during MyFrame construction](https://github.com/open-astro/openastro-guider/issues/168)
- Closed · [#10 Epic: codebase-wide static-analysis cleanup (inherited PHD2 tree)](https://github.com/open-astro/openastro-guider/issues/10)
- Closed · [#9 cppcheck cleanup: performance / portability / misc (32)](https://github.com/open-astro/openastro-guider/issues/9)
- Closed · [#8 cppcheck cleanup: ignored return values (38)](https://github.com/open-astro/openastro-guider/issues/8)
- Closed · [#7 cppcheck cleanup: missing copy-control (copy ctor / operator=) (36)](https://github.com/open-astro/openastro-guider/issues/7)
- Closed · [#6 cppcheck cleanup: uninitialized member variables (80)](https://github.com/open-astro/openastro-guider/issues/6)
- Closed · [#5 cppcheck cleanup: real bugs (printf arg mismatch, pointer-arg, dead conditions)](https://github.com/open-astro/openastro-guider/issues/5)

## Phase 2 · Guide algorithms and assistant follow-up

- Closed · [#354 Guiding Assistant: seeing, RA drift rate and exposure advice do not show what they claim](https://github.com/open-astro/openastro-guider/issues/354)
- Closed · [#353 Predictive PEC loses the worm period after about 5–7 hours of unbroken guiding](https://github.com/open-astro/openastro-guider/issues/353)
- Closed · [#352 Minimum-move advice gets smaller when the seeing gets worse](https://github.com/open-astro/openastro-guider/issues/352)
- Closed · [#345 Guiding Assistant polar error is too high away from the celestial equator: 2x at Dec 60, almost 6x at Dec 80](https://github.com/open-astro/openastro-guider/issues/345)
- Closed · [#344 Guiding Assistant can loop forever when the star was lost for about a minute, which would freeze the guider](https://github.com/open-astro/openastro-guider/issues/344)
- Closed · [#235 Guiding Assistant run length and backlash measurement use the wall clock](https://github.com/open-astro/openastro-guider/issues/235)
- Closed · [#138 set_algo_param without a value crashes the guider; GP periodLength zeroes the other hyperparameters](https://github.com/open-astro/openastro-guider/issues/138)
- Closed · [#83 Headless Guiding Assistant over JSON-RPC (start/stop/status/apply), for Ara](https://github.com/open-astro/openastro-guider/issues/83)
- Closed · [#89 Follow-ups from #87 and #88](https://github.com/open-astro/openastro-guider/issues/89)

## Phase 3 · Pixel operations and image orientation (also Phase 7)

- Closed · [#356 Camera pictures: software binning breaks on odd sizes, and JSON pictures from a square sensor are turned](https://github.com/open-astro/openastro-guider/issues/356)
- Closed · [#351 Defect map leaves out hot pixels that have the same brightness](https://github.com/open-astro/openastro-guider/issues/351)

## Phase 4 · Detection, tracking, selection and recovery

- **Open** · [#355 Star finder: SNR is not a real SNR, saturated stars are not flagged with darks, and empty sky can count as a star](https://github.com/open-astro/openastro-guider/issues/355)
- Closed · [#343 Multi-star guiding hides part of the real star movement, so guiding looks better than it is](https://github.com/open-astro/openastro-guider/issues/343)
- Closed · [#342 A guide star that gets brighter as cloud clears is reported as lost (mass-change check)](https://github.com/open-astro/openastro-guider/issues/342)
- Closed · [#262 Multi-star refine counts a secondary star twice after a zero-count drop](https://github.com/open-astro/openastro-guider/issues/262)
- Closed · [#261 DistanceChecker keeps its forced 2.0 jump tolerance after a recovery](https://github.com/open-astro/openastro-guider/issues/261)
- Closed · [#231 PA session lease, multi-star distance wait and mass-change window run on the wall clock](https://github.com/open-astro/openastro-guider/issues/231)
- Closed · [#226 Star-lost distance and camera reconnect throttle use the wall clock](https://github.com/open-astro/openastro-guider/issues/226)
- Closed · [#140 Auto-select skips the calibration edge margin when guide{recalibrate:true} runs on a calibrated mount](https://github.com/open-astro/openastro-guider/issues/140)
- Closed · [#110 Low-priority cleanup from the #106 review: FindCandidates bin guard, AfterServerChange guard comment, one OneLine pass in CallErrorReason](https://github.com/open-astro/openastro-guider/issues/110)

## Phase 5 · Calibration, rotators and backlash

- Closed · [#357 Calibration edge cases: made above Dec 60, a rotator with an unmirrored view, and the sidereal rate constant](https://github.com/open-astro/openastro-guider/issues/357)
- Closed · [#350 Dec backlash measurement always reads too low and ignores its own check](https://github.com/open-astro/openastro-guider/issues/350)
- Closed · [#349 Calibration counts star drift as mount movement, which spoils the angles and rates](https://github.com/open-astro/openastro-guider/issues/349)
- Closed · [#348 Guide axes that are not square are corrected in the wrong direction, so RA error leaks into Dec](https://github.com/open-astro/openastro-guider/issues/348)
- **Open** · [#346 A rotator sync turns the guide calibration although the camera did not move](https://github.com/open-astro/openastro-guider/issues/346)
- Closed · [#285 Guider state machine: three AO (secondary mount) calibration quirks](https://github.com/open-astro/openastro-guider/issues/285)
- Closed · [#255 guide after a binning change clears the calibration and then guides uncalibrated](https://github.com/open-astro/openastro-guider/issues/255)
- Closed · [#252 Binning change of 2 to 3 is not seen as an image-scale change at guide start (integer division)](https://github.com/open-astro/openastro-guider/issues/252)
- Closed · [#157 "Calibration was too far from equator" alert on any Dec change above 60°](https://github.com/open-astro/openastro-guider/issues/157)
- Closed · [#156 Calibration backlash-clearing threshold shrinks with cos(Dec)](https://github.com/open-astro/openastro-guider/issues/156)
- Closed · [#154 Calibration South nudge: acos of an unclamped cosine can give NaN and stop the nudge](https://github.com/open-astro/openastro-guider/issues/154)
- Closed · [#148 set_dec_guide_mode from None during a calibration leaves the guider stuck in Calibrating](https://github.com/open-astro/openastro-guider/issues/148)
- Closed · [#141 Calibration fails above about Dec 79 because the step is sized for Dec 0](https://github.com/open-astro/openastro-guider/issues/141)
- Closed · [#139 Headless reconnects keep the pixel-scale latch and reset MinMove and the calibration step](https://github.com/open-astro/openastro-guider/issues/139)
- Closed · [#137 clear_calibration during calibration aborts the guider; the .deb ships with asserts enabled](https://github.com/open-astro/openastro-guider/issues/137)
- Closed · [#116 One failed frame aborts calibration: retry a step on a transient camera error](https://github.com/open-astro/openastro-guider/issues/116)

## Phase 6 · Session state, time, motion limits and shutdown

- Closed · [#370 A full pause during a single exposure leaves the guider stuck in Looping until a restart](https://github.com/open-astro/openastro-guider/issues/370)
- Closed · [#369 Setting the computer's clock back freezes guiding during a pulse wait, and other waits follow the wall clock too](https://github.com/open-astro/openastro-guider/issues/369)
- Closed · [#358 Dither and comet guiding: random dithers wander off, a clock step moves the comet lock, and a mirrored dither is logged wrong](https://github.com/open-astro/openastro-guider/issues/358)
- Closed · [#294 A hung mount request holds up stop for ~30 s and the Dec pulse is still sent after the RA PUT timed out](https://github.com/open-astro/openastro-guider/issues/294)
- Closed · [#289 A guide request never ends when the auto-selected star is never selected](https://github.com/open-astro/openastro-guider/issues/289)
- Closed · [#280 Leftovers from the algorithm guard: Dec-mode write race, and get/set_backlash_comp round trip on a new profile](https://github.com/open-astro/openastro-guider/issues/280)
- Closed · [#257 Settle timers run on the wall clock, so a system time step ends or stalls a settle](https://github.com/open-astro/openastro-guider/issues/257)
- Closed · [#213 Mount error count is never used while guiding: a mount that fails every pulse is never stopped or reported](https://github.com/open-astro/openastro-guider/issues/213)
- Closed · [#212 Limit-reached alert throttle and grace period use the wall clock](https://github.com/open-astro/openastro-guider/issues/212)
- Closed · [#210 Worker thread reads the noise-reduction method unsynchronized (HandleExpose)](https://github.com/open-astro/openastro-guider/issues/210)
- Closed · [#187 guiding_assistant_stop with multi-star on restarts guiding without a settle](https://github.com/open-astro/openastro-guider/issues/187)
- Closed · [#182 Worker thread reads guider recenter state unsynchronized (GetExposureDelay)](https://github.com/open-astro/openastro-guider/issues/182)
- Closed · [#181 MoveOffset drops an RA MOVE_ERROR when the Dec move succeeds](https://github.com/open-astro/openastro-guider/issues/181)
- Closed · [#173 Random dither never seeds rand(): every start repeats the same dither offsets](https://github.com/open-astro/openastro-guider/issues/173)
- Closed · [#165 Dither fast recenter counts a shortened or failed step as fully done](https://github.com/open-astro/openastro-guider/issues/165)
- Closed · [#164 AlertLimitReached throttle is shared across axes and restarted by suppressed calls](https://github.com/open-astro/openastro-guider/issues/164)
- Closed · [#153 Limit-reached alert fires on the 6th clamped guide step, not the 5th](https://github.com/open-astro/openastro-guider/issues/153)
- Closed · [#152 Recovery and AO-bump moves bypass the max-duration clamp and the Dec guide mode](https://github.com/open-astro/openastro-guider/issues/152)
- Closed · [#136 Guiding stops on a single failed frame; drop transient frames while guiding instead](https://github.com/open-astro/openastro-guider/issues/136)
- Closed · [#119 Next exposure waits for the full pulse: ~0.6 s dead time per correction on iOptron](https://github.com/open-astro/openastro-guider/issues/119)

## Phase 7 · Alpaca, frames, retries and exposure sequencing

- Closed · [#371 A guide camera that drops out during a polar-alignment session is not reconnected until the session ends](https://github.com/open-astro/openastro-guider/issues/371)
- Closed · [#347 With subframes on, a lost star leaves the camera stuck on a tiny corner of the picture](https://github.com/open-astro/openastro-guider/issues/347)
- Closed · [#341 Imaging gear poller logs three NotConnected errors every two seconds for hours after End Night](https://github.com/open-astro/openastro-guider/issues/341)
- Closed · [#340 Single-frame capture reports EquipmentReconnected when the first image after reconnect fails](https://github.com/open-astro/openastro-guider/issues/340)
- Closed · [#243 Camera auto-reconnect reports the camera back before any frame (removed ASI read as connected)](https://github.com/open-astro/openastro-guider/issues/243)
- Closed · [#237 Alpaca server dying mid-request (no response) still stops guiding without a reconnect](https://github.com/open-astro/openastro-guider/issues/237)
- Closed · [#236 Imaging-gear poller keeps reading the old Alpaca server after set_alpaca_server](https://github.com/open-astro/openastro-guider/issues/236)
- Closed · [#227 Transient-frame retry matches curl's timeout by message text, not CURLcode](https://github.com/open-astro/openastro-guider/issues/227)
- Closed · [#190 Alpaca server outage mid-guide: no reconnect attempted, get_connected stays true](https://github.com/open-astro/openastro-guider/issues/190)
- Closed · [#120 ImageReady polled every 20 ms during readout: back off](https://github.com/open-astro/openastro-guider/issues/120)
- Closed · [#104 A mount that fails to connect at start is never retried: guiding is refused until someone sends set_connected by hand](https://github.com/open-astro/openastro-guider/issues/104)
- Closed · [#103 Alpaca guide camera reported as not connected is never reconnected, and the Guider keeps saying it is connected](https://github.com/open-astro/openastro-guider/issues/103)
- Closed · [#97 Capture failures lose the camera's reason: "camera error -- see debug log" / "Stopped capturing"](https://github.com/open-astro/openastro-guider/issues/97)
- Closed · [#84 set_connected is all-or-nothing: a mount that is off blocks looping the guide camera](https://github.com/open-astro/openastro-guider/issues/84)
- Closed · [#82 Log imaging gear from AlpacaBridge (telescope, camera, filter, rotator, focuser, conditions) in the guide log](https://github.com/open-astro/openastro-guider/issues/82)
- Closed · [#79 Cannot set camera gain](https://github.com/open-astro/openastro-guider/issues/79)
- Closed · [#66 EquipmentDisconnected reconnect throttle abandons silently — no terminal event](https://github.com/open-astro/openastro-guider/issues/66)
- Closed · [#60 discover_alpaca_servers: cap num_queries / timeout_seconds](https://github.com/open-astro/openastro-guider/issues/60)

## Phase 8 · Daemon, API, client contracts, logging and persistence

- Closed · [#326 Debug logs: no size limit, and files named with the clock from before time sync](https://github.com/open-astro/openastro-guider/issues/326)
- Closed · [#323 Guide log does not record algorithm changes made over JSON-RPC while guiding, so the replay can't follow them](https://github.com/open-astro/openastro-guider/issues/323)
- Closed · [#295 Dark library status and enable quirks (ms in a seconds field, 9999 minimum, asymmetric disable)](https://github.com/open-astro/openastro-guider/issues/295)
- Closed · [#270 JSON-RPC socket handler may read freed client data after a LOST event (same shape as #258)](https://github.com/open-astro/openastro-guider/issues/270)
- Closed · [#259 frame.jpg ETag repeats across captures, so a new frame can get 304](https://github.com/open-astro/openastro-guider/issues/259)
- Closed · [#258 Heap use-after-free on every HTTP data-port request (frame.jpg, capture)](https://github.com/open-astro/openastro-guider/issues/258)
- Closed · [#232 rename_profile silently does nothing for a case-only rename](https://github.com/open-astro/openastro-guider/issues/232)
- Closed · [#209 UB: static_cast of wxSocketServer::Accept's wxSocketBase to wxSocketClient on every client connect](https://github.com/open-astro/openastro-guider/issues/209)
- Closed · [#208 set_guider_setup multistar_enabled writes the profile but does not change the running guider](https://github.com/open-astro/openastro-guider/issues/208)
- Closed · [#191 get_profile_setup multistar_enabled default disagrees with the guider's default](https://github.com/open-astro/openastro-guider/issues/191)
- Closed · [#189 get_calibration_data reports an unknown calibration Dec as 57123.9 and has no pier side](https://github.com/open-astro/openastro-guider/issues/189)
- Closed · [#188 Failed pulseguide Alerts are not throttled (two per frame)](https://github.com/open-astro/openastro-guider/issues/188)
- Closed · [#186 A failed capture frame sends LoopingExposuresStopped twice](https://github.com/open-astro/openastro-guider/issues/186)
- Closed · [#185 create_profile while connected creates the profile, then returns an error](https://github.com/open-astro/openastro-guider/issues/185)
- Closed · [#184 guiding_assistant_apply returns invalid JSON (unquoted names in "applied")](https://github.com/open-astro/openastro-guider/issues/184)
- Closed · [#176 get_exposure returns 0 while the camera is disconnected](https://github.com/open-astro/openastro-guider/issues/176)
- Closed · [#175 JSON-RPC setters take ~45 ms each (TCP_NODELAY not set?)](https://github.com/open-astro/openastro-guider/issues/175)
- Closed · [#174 set_variable_delay_settings truncates fractional seconds](https://github.com/open-astro/openastro-guider/issues/174)
- Closed · [#155 phd2_rpc_smoke.py fails 12 checks on the API-only daemon](https://github.com/open-astro/openastro-guider/issues/155)
- Closed · [#135 After a power loss the guider can hang at startup on a stale instance lock (invisible modal box under Xvfb)](https://github.com/open-astro/openastro-guider/issues/135)
- Closed · [#133 get_guide_history: millisecond timestamps lose precision and ra_dir/dec_dir are always empty](https://github.com/open-astro/openastro-guider/issues/133)
- Closed · [#132 Daemon step 2: guide history out of the graph window; delete the display windows](https://github.com/open-astro/openastro-guider/issues/132)
- Closed · [#118 Malformed JSON-RPC params get no response at all: return -32602](https://github.com/open-astro/openastro-guider/issues/118)
- Closed · [#117 set_profile_setup calibration_duration (and maybe other fields) only applies after a guider restart](https://github.com/open-astro/openastro-guider/issues/117)
- **Open** · [#115 Epic: daemon only — remove all wxGTK GUI code and Xvfb, link wxBase only](https://github.com/open-astro/openastro-guider/issues/115)
- Closed · [#100 RPC stops answering during a dark-library build; the client declares the guider down and restarts it](https://github.com/open-astro/openastro-guider/issues/100)
- Closed · [#93 Frames saved by capture_single_frame for remote fetch are never deleted](https://github.com/open-astro/openastro-guider/issues/93)
- Closed · [#80 guide refused with "polar-alignment session in progress" while get_pa_session reports active:false](https://github.com/open-astro/openastro-guider/issues/80)
- Closed · [#77 Serve saved capture frames over HTTP so a remote client can retrieve capture_single_frame output](https://github.com/open-astro/openastro-guider/issues/77)
- Closed · [#67 API consistency nits: get_version casing split + asymmetric BuildFailed field names](https://github.com/open-astro/openastro-guider/issues/67)
- Closed · [#65 Async option for build_dark_library / build_defect_map_darks (they block the RPC 2–3 min)](https://github.com/open-astro/openastro-guider/issues/65)
- Closed · [#61 parse_http_request: size_t overflow on huge Content-Length](https://github.com/open-astro/openastro-guider/issues/61)
- Closed · [#59 capture_single_frame writes to any caller-supplied absolute path](https://github.com/open-astro/openastro-guider/issues/59)
- Closed · [#58 json_escape drops control characters — can emit invalid JSON](https://github.com/open-astro/openastro-guider/issues/58)

## Phase 9 · End-to-end verification

- **Open** · [#142 Epic: guiding test plan (closed-loop sims, CI end-to-end, characterization before #115 steps 3-6)](https://github.com/open-astro/openastro-guider/issues/142)

## Deliberately excluded · Retired GUI and alignment tools, review any surviving API dependencies

- Closed · [#129 Remove the polar drift and drift align tools; Ara's polar alignment replaces them](https://github.com/open-astro/openastro-guider/issues/129)
- Closed · [#128 Daemon step 1: delete GUI-only features no RPC method reaches](https://github.com/open-astro/openastro-guider/issues/128)
- Closed · [#114 Remove the embedded web UI; keep the guider API-only for Ara](https://github.com/open-astro/openastro-guider/issues/114)
- Closed · [#113 Remove the Static PA tool; Ara's polar alignment replaces it](https://github.com/open-astro/openastro-guider/issues/113)
- Closed · [#112 Static PA (auto): motion safety guards GD-1..GD-15, a hardware-free motion-test harness, and RPC contract changes](https://github.com/open-astro/openastro-guider/issues/112)
- Closed · [#109 Static PA: staticpa_start / staticpa_get_status report uninitialised rotation values before the first frame of a run](https://github.com/open-astro/openastro-guider/issues/109)
- Closed · [#99 Static PA: live_adjustment stops as soon as a bolt adjustment moves the star out of the search region](https://github.com/open-astro/openastro-guider/issues/99)
- Closed · [#98 Static PA (auto): a frame exposed during the routine's own RA step can abort the run](https://github.com/open-astro/openastro-guider/issues/98)
- Closed · [#81 Web UI does not update during calibration (RPC state and debug log keep advancing)](https://github.com/open-astro/openastro-guider/issues/81)
