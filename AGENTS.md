# OpenAstro Guider RS agent instructions

You can start with just “Take the next task.” This is a headless Rust guider. Check the work queue for the current phase. The [repository](https://github.com/cavenine/openastro-guider-rs) is public.

## Active owner instruction · Architecture hardening

The owner authorized a local commit after the [external review](verification/architecture-hardening-review.md). Do not push or open a PR until the owner explicitly authorizes it.

[AH-001 through AH-010](verification/architecture-hardening.md) passed locally. Keep new production integrations paused pending owner clearance. Keep current supported behavior under test. Use the architecture checklist for scope and evidence. Report the working tree and residual risks for review.

## Start here

1. Read the [instruction index](docs/agent-instructions.md) and the relevant topic files in full. Select by behavior even if your client ignores automatic rules. Read the [glossary](CONTEXT.md) when terms are unfamiliar.
2. For an explicit request, follow its scope. For open-ended work, take the first ready item in the [work queue](verification/README.md) that you can verify independently. Check for existing work before editing. If a dependency is unavailable, record the blocker and pick an independent item. Never manufacture approval.
3. Run `python3 scripts/check.py` from the project root. Inspect any failure before attributing it to your work. Use the task’s focused check during development and repeat the complete check at handoff.
4. Finish one verifiable change. Update the queue with evidence and the next actionable step. Report changed paths, checks, actual outcomes, and open risks. Keep unrelated work intact.

## Commits and milestone pushes after the hold

- Commit each completed task after verification. Include its tests and documentation, and leave unrelated work out of the commit.
- Push the accumulated commits to the repository when a milestone in [STATUS.md](STATUS.md) is complete, including a phase exit. Keep intermediate task commits local until then.
- Verify the remote commit and check any triggered CI run. Fix failures and push the verified correction before reporting the milestone as green.

## Fork fixes

At phase boundaries use the [fork review](verification/fork-review.md) and [issue inventory](verification/fork-issues.md). Check open and closed issues, PRs and source changes for the area. Record which fixes have executable Rust evidence and which are pending. If GitHub is unavailable continue with the pinned cases and record the missing refresh.

## Independent review

The owner authorizes clean-context agents for review, verification and assessment without asking again. When the client supports delegation, use a fresh session with no inherited conversation for independent checks. Give the reviewer the project path, case or phase, scope, constraints and where to record evidence. Let them derive their verdict from the project and reproducible checks. Keep the review separate from implementation.

Resolve findings against the evidence, rerun affected checks and request a fresh assessment of material fixes. If no independent reviewer is available, leave the verdict pending and continue other ready work. The [scientific verification guidance](.github/instructions/scientific-verification.instructions.md) still applies when stronger reasoning would help.

## Keep the human status page current

At handoff, check [STATUS.md](STATUS.md) against the work queue and evidence. Update it in the same change whenever a checklist item passes or reopens, a phase starts or closes, release readiness changes, or a blocker, decision or next step changes what the owner needs to know. Leave it alone for routine claims, reruns and edits with no status impact.

- For calibration wizard or tuning work, preserve the [ARA compatibility baseline](verification/ara-wizard-review.md). Track proposed [tuning goals](STATUS.md#future-guiding-and-tuning-goals) by TUNE ID in the queue and update the checklist with reviewed evidence when their status changes.
- Write for the person deciding whether to use the guider. Refresh the date, opening summary, affected checkboxes, phase label and next step together. Keep the queue consistent.
- Link evidence before checking an item. Check a parent only when its children pass. Reopen affected items on regression. Follow the design exit criteria for phase completion and distinguish proposed targets from demonstrated capabilities.
- Add a dated decision and evidence link for phase exits, release decisions or material setbacks. Keep detailed test output in the case records. Verify the contents links after changing headings.

## Method

Use [pstack](https://github.com/cursor/plugins/tree/main/pstack) when available. The method works without installing plugins. Frame one observable outcome (sharpen), establish a baseline, show a failing example, make the smallest change that passes (TDD), and check the real artifact (prove-it-works). Break larger work into independently verifiable units. Use the [factory rules](.github/instructions/verification.instructions.md) for case discovery, independent review, and regression checks.

For every behavior, production change or defect, apply the [coverage requirements](docs/coverage.md). Include the focused test, workspace result and measured coverage in the handoff. State which targets remain unmeasured.

When unresolved scientific reasoning could change an acceptance decision, **tell the owner early** if a stronger reasoning agent or independent specialist would help. Follow the [scientific verification guidance](.github/instructions/scientific-verification.instructions.md). Continue routine work on approved cases.

## Project boundaries

- All physical equipment access goes through **ASCOM Alpaca**. Vendor SDKs, USB, serial drivers, direct device protocols, and bundled vendor binaries belong outside this project. Use a simulator or replay for routine development.
- The deterministic core consumes inputs and returns decisions. It cannot depend on a UI, network, device, filesystem, or wall clock. Clients may disappear without changing guiding behavior.
- Keep sibling checkouts read-only. Never use live hardware, send external messages, publish changes, or upload private observations as part of routine checks. Do not include secrets, machine paths, or raw personal sessions in fixtures.
- Keep shared rules here, topic details in the indexed instructions, and rationale in [the design](docs/design.md). Maintain one canonical rule per topic across agent clients.
