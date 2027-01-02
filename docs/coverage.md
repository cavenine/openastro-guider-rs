# Test coverage and acceptance

Every implemented behavior needs an executable specification. Every production change needs automated verification. Give each discovered defect a permanent regression case. If reproduction is still pending, keep the case open in the [queue](../verification/README.md).

## Targets

| Scope | Required evidence |
|---|---|
| Rust workspace | At least 95% line coverage and no decline from the reviewed baseline |
| Guiding algorithms and calibration math | 100% lines and branches |
| Image processing and star tracking | 100% lines |
| Guiding state machine | Exercise every specified transition, including cancellation and failure |
| Equipment and recovery | Pass every specified failure and recovery scenario |
| PHD2 compatibility | Test every supported method and event, including observable errors and ordering |
| Approved specifications and fixed defects | All applicable cases pass, with a regression test for each fix |

Track coverage as each capability lands. Keep approved cases that lack an implementation visible as pending. Report missing denominators as unmeasured. A crate with no executable lines contributes no evidence. Keep the inventory of transitions, scenarios and API operations alongside their specifications so gaps are visible.

## Run locally

1. Run `python3 scripts/check.py` for runner tests, formatting, Clippy, workspace tests, the historical pilots, defect maps, observer isolation and deliberate mismatch recovery. Use `--fetch` to populate missing caches as CI does. See [additional reference checks](../README.md#run-the-checks) for targeted rebuilds.
2. Install the coverage tools once with `rustup component add llvm-tools-preview` and `cargo install cargo-llvm-cov --locked --version 0.9.4`. For a project-local install add `--root target/tools` to the Cargo command.
3. Run `python3 scripts/coverage.py` after production or test changes. Inspect the per-file counts and `verification/reports/coverage.json`. Keep reports local because they include machine paths.
4. Record material changes to measured totals and outstanding gaps in [STATUS.md](../STATUS.md). Link the tests that support the claim.

The [line gate](../scripts/coverage.py) checks instrumented Rust source reported by cargo-llvm-cov. It excludes test harnesses by default and does not measure C++, Python or behavior completeness. The initial workspace baseline is 100% of 23 lines. This currently imposes a stronger limit than 95%. Review any change to measurement scope or baseline independently. Never lower a threshold or exclude code to pass a check.

## What each check tells us

- **Differential tests** compare reviewed reference outputs with Rust. For a known defect, a separate expectation defines the desired result.
- **Property tests** use proptest to vary inputs and histories. Preserve minimized failing examples as deterministic regression tests.
- **Branch coverage** needs a separate instrumented run. Run the nightly branch gate separately from stable line coverage. The initial run missed five input-validation outcomes. The gate rejected the 13/18 assistant result before the missing tests were added.
- **Mutation testing** with cargo-mutants should demonstrate that a changed operator or removed reset fails a test. Investigate surviving mutations and document equivalent ones.
- **Fuzz testing** with cargo-fuzz should exercise untrusted protocol and image inputs as those parsers land. Reduce any failure into a replayable case.
- **Scientific checks** compare measurements with independent calculations or known physical inputs. Executing all lines cannot establish an unbiased result.

## Extended checks

The [CI workflow](../.github/workflows/verification.yml) runs the extended checks on manual dispatch with the extended option enabled. Routine runs execute the pilots and negative controls. Run the coverage gates locally before handing off production or test changes. The nightly toolchain is separate from the default stable build. If you installed Cargo tools locally, add `$PWD/target/tools/bin` to PATH.

```sh
rustup toolchain install nightly --profile minimal --component llvm-tools-preview
cargo install --locked cargo-mutants --version 27.1.0
cargo install --locked cargo-fuzz --version 0.13.2
python3 scripts/coverage.py --branches
cargo mutants --file "crates/guider-algorithms/src/*.rs" -o target/mutation
cargo +nightly fuzz run assistant_windows -- -runs=10000 -seed=4101 -timeout=3
```

The branch gate rejects missed outcomes across instrumented workspace files and an empty overall branch report. Files without measurable branches supply no branch evidence. LLVM counts instrumented outcomes and does not establish all possible path combinations.

Mutation scope covers the guide algorithms crate. The [fuzz target](../fuzz/fuzz_targets/assistant_windows.rs) generates bounded irregular timestamps and offsets. It checks finite scatter, advancing windows, minimum span and gap isolation. This smoke run does not establish physical accuracy or exhaust all inputs. Preserve reproducible failures outside the ignored corpus before changing the implementation.
