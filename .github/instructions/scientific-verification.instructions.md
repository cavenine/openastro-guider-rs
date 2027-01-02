---
applyTo: "verification/**,crates/guider-algorithms/**,crates/guider-calibration/**,crates/guider-core/**,crates/guider-image/**,crates/guider-stars/**,crates/guider-simulator/**"
---
# When to recommend a stronger research agent

Use the current agent for implementation against approved expectations, repeatable checks, and documentation. Spend additional reasoning effort where it could change **what counts as correct**.

## Recognize the decision

Recommend a stronger reasoning agent or independent domain specialist when a consequential result depends on an unresolved derivation, competing physical models, or a disagreement between measurements and the reference implementation. Identify the specific question first.

| Area | Example of a question worth escalating |
|---|---|
| Calibration | Does apparent cross-axis motion come from projection geometry or drift during calibration? |
| Multi-star guiding | Does the estimator reduce actual field motion or bias the reported error downward? |
| Predictive PEC | Does the prediction horizon account for exposure timing and mount latency? |
| Closed-loop simulation | Which disturbances and controller assumptions determine whether the simulated loop is stable? |
| Scientific acceptance | Can an independent calculation justify the expected value and tolerance across the claimed operating range? |

For [GA-001](../../verification/fixtures/assistant-gap/review.md), implementing the two approved synthetic sequences is routine. Choosing a production gap cutoff across camera cadences requires separate evidence. If the missing input is a recording or hardware measurement, identify that need explicitly. More reasoning alone cannot supply it.

## Tell the owner early

When the trigger applies, notify the owner during the task. Give the case ID, decision at risk, evidence so far, why stronger or independent reasoning would help, and the smallest useful deliverable. Distinguish a recommendation from an agent already running. Follow the session's delegation and model permissions.

> GA-001 is ready for the reviewed pilot. Before using the cutoff in production, I recommend an independent time-series review of how exposure cadence affects window selection. The useful output is a reproducible counterexample or a justified range of valid cadences.

## Keep the investigation bounded

1. Record the unresolved question and evidence in the case directory. Mark only the disputed scope **Investigate** in the [queue](../../verification/README.md). Continue independent work against approved cases.
2. Give the reviewer the inputs, units, assumptions, source revisions and observable outcome. Ask for an independent derivation or experiment before comparing with the candidate answer. Request a reproducible check, limitations and a tolerance rationale.
3. Compare the evidence. If reviewers disagree, preserve both explanations and identify a test that distinguishes them. Keep the disputed expectation open until independently justified.
4. Record the verdict and its scope. Turn accepted results into executable specifications for routine implementation. Update [project status](../../STATUS.md) when the decision affects readiness or the next milestone.
