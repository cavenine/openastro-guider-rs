# LOG-001 · Read a replay with OpenAstro Guide Insight

Build the daemon, then run the consumer check from the project root.

```sh
cargo build --offline --locked -p guider-daemon
python3 verification/fixtures/insight/check.py
```

The [check](check.py) requires Git, Python 3.10+, a C++17 compiler and wx-config with wxWidgets base libraries. Set `GUIDER_INSIGHT` to a local Git repository containing `0e8bfb29b43771f9db203ef959a53766d301fd7d` if the sibling `../openastro-guide-insight` is absent. Git exports just logparser.cpp and logparser.h from this revision (GPL-3.0-or-later). The [reader](read.cpp) links them in a temporary directory under target/insight. No upstream scripts, display, network service outside loopback or equipment are needed.

## Independent expectations

Feed [SESSION-001](../session/oracle.md) frames in file order through stdin. Frame 1 acquires the lock. For frames 2–5, subtract (16,16) from the [reference centroids](../session/observed.txt) for dx and dy. With perpendicular axes and Identity control the raw and guide distances both equal the reference mount offsets before limiting. The four synthetic stars each have 2500 counts. With zero background variance and gain 0.5, SNR is √1250, or 35.36 at log precision.

Insight's `ParseEntry` negates west and south durations. The reference counts those directions as positive, so negate **both limited** columns. The consumer also reads XStep and YStep after the pulse columns, so a stray zero there would erase a pulse.

| Frame | Elapsed seconds | Insight RA, Dec (ms) | Included |
|---|---|---|---|
| 2 | 2 | −100, −120 | yes |
| 3 | 4 | 200, 120 | yes |
| 4 | 6 | −300, 250 | yes |
| 5 | 8 | 300, −250 | yes |
| 6 | 9 | 0, 0 | no |

For blank frame 6, mass zero fails the 10-count threshold before the SNR check. The guider fork at `c6a483dcfeceb6f2a3ebb637c4a261530a821b4e` maps LowMass to error 3 in src/star_find_core.cpp, src/star.cpp and src/star.h. Require the text “Star lost”, zero mass, SNR and distances, and exclusion by Insight. Require a single dated session with guiding enabled. Allow 10⁻⁷ px absolute for Insight's single-precision distances (half a float spacing below 2 px is about 6 × 10⁻⁸ px). Allow 2 × 10⁻⁶ for half a float spacing at SNR 35.36. Compare all other checked values exactly.

## Evidence

The baseline daemon rejected `--guide-log`. The updated daemon passed the check with wxWidgets 3.2.9. Insight read all five entries as shown above. A temporary reversal of frame 2 from W to E made the comparator report −100 ms expected and 100 ms actual. Changing the loss code from 3 to 0 also failed at frame 6 (included instead of excluded). The consumer check covers parsed values for this fixture. It does not exercise the desktop interface, computed statistics, physical delivery or arbitrary log versions.

To write a log directly, supply a new path to `cargo run --locked -p guider-daemon -- --replay --port 0 --guide-log replay.txt < verification/fixtures/session/frames.txt`. Existing files are refused. Times use the synthetic epoch 2000-01-01 UTC plus the supplied milliseconds. The replay exports the Identity fixture's requested offsets and limited durations. It does not log live equipment, profile changes or inferred actuator movement.
