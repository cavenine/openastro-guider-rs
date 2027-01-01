# OpenAstro Guider RS

![A telescope tracks a guide star in Ara as star trails give way to NGC 6188, the Dragons of Ara, in blue and gold SHO colors.](docs/images/openastro-guider-rs.png)

A headless Rust autoguider based on OpenAstro Guider and PHD2. The daemon owns the guiding session and communicates with simulated equipment through ASCOM Alpaca. The [ARA and AlpacaBridge trial](verification/fixtures/ara/README.md#alpha-001--ara-session-with-two-alpacabridge-fakes) exercises guiding, dithering, settling and stop. Keep using the C++ guider for imaging.

**[Project status and milestone checklist](STATUS.md)** — See what works today, what comes next, and when the Rust guider can replace the C++ service.

[Real guide images](verification/fixtures/desi/README.md) show how Rust, OpenAstro Guider and PHD2 measured the same 1,452 cutouts and where all three disagreed with DESI.

## Contribute with an agent

Open this directory in your coding agent and give it this prompt.

> Read AGENTS.md. Take the next ready task, verify it, and leave the next contributor a clear handoff.

The [queue](verification/README.md) contains bounded tasks and evidence requirements. No pstack installation, audit archive, telescope, or vendor SDK is required for the pilots. The [design](docs/design.md) covers the architecture and migration phases.

## Run the checks

From the project root run `python3 scripts/check.py`. Use Python 3.10+, stable Rust supporting edition 2024 with rustfmt and Clippy, and a C++17 compiler (`CXX` defaults to `c++`). The script also looks in `~/.cargo/bin`. With rustup, add missing components with `rustup component add rustfmt clippy`.

For the Rust line coverage gate run `python3 scripts/coverage.py`. See [coverage tools and targets](docs/coverage.md) for setup.

The [reference runner](verification/README.md#running-the-reference) reads six pinned files from a local Git checkout or downloads and checksum-verifies them from GitHub. It builds only isolated calculations in a temporary directory. A reported GA-001 timeout is the expected historical failure. The Rust Hysteresis and [ResistSwitch](verification/fixtures/resist-switch/README.md) controllers must match their reviewed traces. The Rust Guiding Assistant pilot must terminate and match its independently reviewed recommendations.

Run `cargo test --locked -p guider-image` for the [image corpus](verification/fixtures/image/README.md). The [CCD crops and credits](verification/fixtures/image/README.md#observational-data-and-attribution) are included for offline verification. The [controller replays](verification/phase2.md) and [image reference rebuild](verification/fixtures/image/README.md#historical-replay) document additional local checks.

Run `cargo test --locked -p guider-stars` for [star detection, recovery and field motion](verification/fixtures/stars/README.md). The [fork review](verification/fork-review.md) tracks newer OpenAstro fixes and remaining gaps.

Run `cargo test --locked -p guider-calibration` for [axis measurements, simulated calibration and reuse](verification/fixtures/calibration/README.md).

Run `cargo test --locked -p guider-session -p guider-recording` for [headless session and replay checks](verification/fixtures/session/README.md). The [historical guide log comparison](verification/rc51-review.md) runs separately with a local fork checkout.

Run `cargo test --locked -p guider-alpaca` for [camera, mount, rotator and recovery tests](verification/fixtures/alpaca/README.md). These use a stateful HTTP simulator on loopback.

Run `cargo run --locked -p guider-daemon -- --port 0` for the [read-only loopback endpoint](verification/fixtures/rpc/README.md). The [ARA transport probe](verification/fixtures/ara/README.md) and [active replay](verification/rpc-review.md) run without hardware. Use `--simulator --port 0` for [ARA setup](verification/ara-connect-spec.md) with one temporary profile. This mode is separate from replay. [Linux trial packages](verification/fixtures/package/README.md) start idle. Keep C++ for imaging.

## Continuous integration

[Guider verification](https://github.com/cavenine/openastro-guider-rs/actions/workflows/verification.yml) checks pull requests and pushes to main on a single standard Linux runner. Documentation-only updates skip automatic runs. New runs cancel superseded runs on the same ref and event. Routine jobs have an eight-minute timeout and upload no artifacts.

To reproduce the routine checks locally, run `python3 scripts/check.py` followed by `python3 scripts/check_negative.py`. The second command uses offline Cargo dependencies fetched by the first and verifies both failure and recovery in a temporary copy.

For the [extended checks](docs/coverage.md#extended-checks), use **Actions → Guider verification → Run workflow** and enable **extended**. The extended job has a 25-minute timeout. All runs share the organization's compute allowance.
