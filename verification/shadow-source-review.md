# SHADOW-001 · Independent source and evidence review

December 31, 2026 · **Phase 10 remains open.** The [exit criterion](../docs/design.md#9-implementation-sequence) requires field evidence. I found synthetic pairs and no eligible field sequence pairing the guider's input pixels with the corresponding C++ decisions. This review covers source and fixture suitability only. It does not certify a running observer.

## What the pinned fork exposes

- [Exposure completion][capture] numbers an image before transfer to the guider. [Capture failures][drop] can consume a number without producing pixels. [Frame numbers restart][jpeg] and the HTTP preview stretches counts to 8-bit JPEG. [Star images][crop] sample the current selected star on request, at most 63 × 63 pixels. Neither provides a reliable ordered feed of the original inputs.
- [GuideStep][step] rounds offsets and omits zero durations. [Mount processing][move] records axis results after the moves and can skip Dec after RA failure. [Scope processing][axis] can turn a nonzero request into a zero result on error. A missing RA duration therefore cannot distinguish a zero plan from a failed attempt. Comparing it to a Rust request could falsely report a controller difference.
- The [RPC method table][rpc] includes both image access and guide pulses. A client that simply refrains from writing still has a command path. [Threshold logging][logger] selects exceptional images and [image saving][save] writes to disk. Neither establishes complete capture or isolation from a slow consumer.

## Evidence that would change the verdict

1. Use a one-way copy at the guider input and at each axis decision before dispatch. Preserve bounded producer work, expose gaps and deny the observer access to control sockets and equipment. Compare C++ decisions and dispatch timing against a no-observer run under overload, crash and reconnection. Measure the cost of copying real frame sizes separately from consumer latency.
2. For an authorized, sanitized field trace retain the source revisions, initial state, lock, calibration, controller settings, frame geometry and exact input counts. Pair by run, capture epoch and ordered sequence. Include monotonic times in ms, commands, losses, requested and limited pulses by direction in ms, skipped axes and terminal replies. Distinguish capture failure from observer loss. Resume comparisons after a gap only from a known state.
3. Keep C++ in sole control during capture. Replay the same sequence offline. Compare signed integer pulse decisions exactly for matching settings. Preserve the first differing input, both outputs and enough history to reproduce it. Investigate or explicitly approve each difference before closing the phase. A matching trace alone cannot prove physical delivery or how the field would have moved under Rust control.

## Offline checks

The [session oracle](fixtures/session/oracle.md) has six generated 33 × 33 frames, five decision rows and a blank at 9000 ms. At 6000 ms the requested (+500, −400) ms becomes (+300, −250) ms after limits, with West and South positive. The [simulation](fixtures/simulation/README.md) supplies 960 generated cycles. The [session inventory](fixtures/session/README.md#what-each-input-can-prove) documents the missing pixels in the benchmark. The fork's [star fixture][star] tests detection. No private recording or real session was opened.

From the Rust root, all five extracted files matched the pinned Git blobs byte for byte. Repeat with a local fork mirror and extracted sources.

```sh
pin=c6a483dcfeceb6f2a3ebb637c4a261530a821b4e
for name in event_server mount scope myframe_events imagelogger; do
  git --git-dir=target/fork.git show "$pin:src/$name.cpp" | cmp - "target/cpp4/src/$name.cpp" || exit 1
done
git ls-files verification/replay verification/reference verification/fixtures
git --git-dir=target/fork.git ls-tree -r --name-only "$pin" | grep -Ei '\.(fits?|xisf)(\.gz)?$'
awk '{print $1,NF}' verification/fixtures/session/frames.txt
cat verification/fixtures/session/observed.txt
wc -l verification/fixtures/simulation/pulses.csv
```

[capture]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/myframe_events.cpp#L385-L409
[drop]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/myframe_events.cpp#L309-L323
[jpeg]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/event_server.cpp#L7206-L7232
[crop]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/event_server.cpp#L4697-L4746
[step]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/event_server.cpp#L7732-L7777
[move]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/mount.cpp#L786-L838
[axis]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/scope.cpp#L612-L658
[rpc]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/event_server.cpp#L6677-L6747
[logger]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/imagelogger.cpp#L209-L235
[save]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src/imagelogger.cpp#L84-L103
[star]: https://github.com/open-astro/openastro-guider/blob/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/tests/star/test_star_find.cpp#L191-L207
