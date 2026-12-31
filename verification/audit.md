# December 2026 audit triage

This is a proposed ownership and classification map. Source IDs use the area key and one-based position in `result.audits[key].findings` of the [archived audit](../docs/design.md#what-the-december-audit-changes). Grouping reflects a shared investigation and does not prove a common cause. Keep all IDs when splitting or merging work. Correct means there is a specific invariant to test. Every change still needs a reproduction and independent review. Investigate means the measurement, scope, or remedy remains unsettled.

| Source IDs | Owner | Class | Behavior to check |
|---|---|---|---|
| stats-1 | Guiding Assistant | Correct | GA-001 sliding window terminates across missing samples |
| star-2 | Alpaca adapter | Correct | Restore hardware region after star loss and verify returned dimensions |
| star-1 | Tracking | Investigate | Compare multi-star estimates with independent field motion |
| calib-1 | Calibration and Alpaca | Correct | Logical rotator sync leaves physical calibration unchanged |
| stats-2, real-2 | Guiding Assistant | Investigate | Validate polar estimate against projected sky drift |
| real-5 | ARA | Investigate | Compare repeat fit confidence and independent plate solves |
| ara-1, real-6 | ARA | Investigate | Distinguish requested pulses from observed motion in residuals |
| calib-2, real-1 | Calibration | Investigate | Separate axis projection, angle noise, and non-orthogonality |
| calib-3, real-3, ara-5 | Calibration | Investigate | Measure rate and angle bias under known drift |
| control-1 | Predictive PEC | Investigate | Measure learning before and after buffer rollover |
| control-2, stats-3, real-4, control-7 | Backlash | Investigate | Compare reversal, early stop, and erratic-motion checks to known play |
| star-6 | Image processing | Correct | Keep distinct hot pixels of equal brightness |
| stats-6 | Guiding Assistant | Investigate | Relate minimum move to injected seeing and residual variance |
| ara-3 | ARA | Investigate | Select a current and comparable alignment estimate |
| ara-2 | ARA | Investigate | Check aggressiveness adjustments in both directions |
| ara-4 | ARA | Correct | Distinguish saturated measurements from missing stars in replay |
| ara-6 | ARA | Investigate | Document RMS windows and populations |
| calib-4 | Calibration | Correct | Failed pulses cannot count as successful moves |
| calib-5 | Calibration | Investigate | Establish validity of high-declination compensation |
| calib-6 | Calibration | Investigate | Test physical rotation under both image parities |
| calib-7 | Calibration | Investigate | Check sidereal rate conversion and units |
| control-3 | Session | Investigate | Measure cumulative dither displacement |
| control-4 | Session | Correct | Use monotonic elapsed time for comet tracking |
| control-5 | Predictive PEC | Investigate | Check worm phase after dithering |
| control-6 | Predictive PEC | Investigate | Compare prediction horizon with actual capture and pulse times |
| control-8 | Protocol | Investigate | Compare reported dither direction across pier sides |
| stats-4, real-7 | Guiding Assistant | Investigate | Characterize high-frequency RMS versus cadence |
| real-8 | Equipment profile | Investigate | Check focal length against independently measured plate scale |
| star-3 | Tracking | Investigate | Estimate centroid efficiency on noisy frames |
| star-4 | Tracking | Investigate | Define the noise model and reported SNR |
| star-5 | Tracking | Correct | Reject blank sky near zero background |
| star-7 | Image processing | Correct | Detect raw saturation before dark subtraction |
| star-8 | Image processing | Correct | Verify software binning at uneven edges |
| star-9 | Alpaca adapter | Investigate | Check JSON orientation with asymmetric patterns on square and portrait sensors |
| stats-5 | Guiding Assistant | Investigate | Separate drift from seeing in exposure advice |
| stats-7 | Guiding Assistant | Correct | Dec drift uses monotonic elapsed time |
| stats-8 | Guide history | Investigate | Verify RMS and peak window reset after assistant run |

ARA and profile rows describe integration evidence. Keep their fixes in the owning projects. Prioritize the window hang and region restoration for operational follow-up independently of the Rust roadmap.
