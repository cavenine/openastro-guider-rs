# Instruction index

This index is the canonical router. Path globs help clients discover instructions. Start with [AGENTS.md](../AGENTS.md). Read every applicable row before working. Revisit the table if scope expands. Multiple rows can apply.

| Work | Canonical instructions | Supporting material |
|---|---|---|
| Progress, phase transitions, release readiness or handoff | [Status update rule](../AGENTS.md#keep-the-human-status-page-current) | [Human status page](../STATUS.md) |
| Choosing work, changing a case, baselines, scripts, tests or review | [Verification](../.github/instructions/verification.instructions.md) | [Factory workflow](software-factory.md), [queue](../verification/README.md) and [audit map](../verification/audit.md) |
| Scientific research, disputed expectations, physical models or tolerance decisions | [Scientific verification and agent selection](../.github/instructions/scientific-verification.instructions.md) | [Audit map](../verification/audit.md) |
| Test coverage, production changes or defect fixes | [Coverage policy](coverage.md) | [Status](../STATUS.md#test-coverage) |
| Rust changes, architecture, timing, guiding math or dependencies | [Engine](../.github/instructions/engine.instructions.md) | [Workspace boundaries](design.md#4-proposed-rust-workspace) |
| Calibration wizard, Guiding Assistant or automatic tuning | [Wizard behavior and API gaps](../verification/ara-wizard-review.md) | [Future tuning goals](../STATUS.md#future-guiding-and-tuning-goals) and [research queue](../verification/README.md#future-investigation) |
| Camera, mount, rotator, API, client, session, shadow, recording or simulator behavior | [Equipment and clients](../.github/instructions/equipment.instructions.md) | [API strategy](design.md#7-api-strategy) |

When editing instructions, keep the root file and this index discoverable by Codex, Claude Code, Copilot and Cursor. Client adapters point here. They carry no separate project policy.
