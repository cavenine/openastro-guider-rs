# SHADOW-007 connected reader review

## Scope and isolation

I reviewed `probe.h`, `reader.cpp`, `trial.py`, `inspect_trace.py` and `compare.py` against the two synthetic daemon runs recorded in `target/p10control` and `target/p10stream`. I read the generated files separately without rerunning the daemon or changing the trials.

The C++ reader checks the input descriptor for read-only access and the expected storage size. It maps the channel with `PROT_READ` and writes to a separate file. It receives no inherited daemon control socket. The writer publishes a count after both axes finish, using a release store paired with the reader's acquire load. No acknowledgement, reader lock or reader I/O appears in the writer path. Correct pairing relies on the fixture's ordered, single-worker execution and immutable slots. The same-user process could reopen the channel by path, so this demonstrates the supplied reader's behavior and provides no sandbox against a hostile reader.

## What the comparison covers

Both runs include the probe and shared mapping. The comparison checks the two signed requests and the two signed limited durations, in order. Within each run the inspector joins frame numbers to GuideStep events, checks axis timing and success, and matches nonzero commands to the tail of the fake mount history. That suffix check leaves earlier commands outside the assertion. The live file must match every interleaved image and move from the shutdown dump, including end of file. Both derive from the same storage and serializer. The comparison does not require identical pixels or calibration across runs. Run these scripts with Python assertions enabled.

A restart reads again from slot one. The fixture stops recording at 24 slots and exercises neither rollover nor sustained overload. The connected process copies completed observations. Rust verification runs later on exported data. The measured interval ends at the RA dispatch hook and excludes publication after both axes. A single pair cannot bound reader overhead, isolate probe cost or establish a real-time latency guarantee.

## Independent observations

Control `trial-yiswmo8j` and restart `trial-9rpib8bt` each yielded 14 ordered image, move and GuideStep triples. I compared the raw pixel payloads and all four signed command fields across runs. They matched on every frame. Floating-point telemetry differed on every frame, including small differences in the calibration angles and rates. The result supports equal command output for these trials, with no claim of identical internal state.

The first reader's 4,918,098 bytes exactly matched frames 1–8. The harness held it stopped through two more steps, killed it, and restarted after step 11. The replacement's 8,606,693 bytes exactly matched the 14 pairs reconstructed from the shutdown trace. The final four of 52 fake pulses in each run were South 746 ms, West 421 ms, South 316 ms and West 184 ms. The last three fell on frames 9 and 10 during the stop. No request was clipped, so this pair provides no evidence for behavior at a limit.

| Trial | Median copy (µs) | Max copy (µs) | Median ready to RA hook (µs) | Max ready to RA hook (µs) |
| --- | ---: | ---: | ---: | ---: |
| Control | 286.0 | 447.2 | 694.5 | 1090.9 |
| Restart | 315.0 | 664.4 | 748.2 | 1235.5 |

These distributions mix reader states in the restart run. The larger observed times warrant repeat measurements before attributing any difference to the reader.
