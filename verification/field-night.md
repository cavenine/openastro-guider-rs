# Field night with ARA and OpenAstro Guider

Keep the working C++ guider as the only controller. Run the normal imaging plan. Leave Rust, the Bridge simulator and experimental capture clients disconnected from the rig.

## Before imaging

- [ ] Record ARA and guider versions, guide camera and optics, exposure, gain, binning, pixel scale and the dark library or defect map in use.
- [ ] Locate the existing guide log, diagnostic log and ARA session log. Note their time zones and any clock offsets. Check storage before saving optional images.
- [ ] Note the current guide settings and calibration. Preserve the existing profile and use normal operating limits.

## During the session

- [ ] Record UTC start and stop times. If using [Get guiding ready](ara-wizard-review.md), note Auto, Always or Skip, which stages actually ran, calibration step counts, backlash, recommendations and applied changes. A screenshot of the summary helps. Keep the normal short path if ARA reuses prior tuning.
- [ ] Mark the start of steady guiding. Note any natural dithers and settling, star losses, reacquisitions, flips, clouds or interruptions. No deliberate failures are needed.
- [ ] If already available, save original guide-camera FITS frames, preferably consecutive frames around an event, with timestamps, frame IDs and ROI origins. Record any preprocessing. A matching dark from the same camera, exposure, gain, temperature and binning helps distinguish persistent bright pixels from stars. Keep it separate from the active library.
- [ ] If collection interferes with imaging, stop collecting. Follow normal rig procedures for any equipment issue.

## Afterwards

- [ ] Copy logs, optional frames and notes together under a private dated folder in `verification/replay/local/` (ignored by Git). Keep originals intact. Review copies for credentials, paths, coordinates, site details and FITS metadata before sharing.

Logs alone help reconstruct wizard timing and equipment behavior. Images let us repeat [star measurements](fixtures/desi/README.md). A preview or saved frame may have been stretched or calibrated. [Phase 10](shadow-source-review.md#evidence-that-would-change-the-verdict) still requires a verified synchronized record of all input images, initial state, lock and calibration changes, commands, timing, requested and limited pulses, and delivery outcomes.

## TUNE-006 Guide exposure comparison

Optional supervised AM5 experiment with the C++ guider. The [PHD2 discussion](https://groups.google.com/g/open-phd-guiding/c/dFkk2PQK7f4/m/E8qXEFixCgAJ) motivates testing shorter exposures. Check that multiple stars remain usable at 0.5 s as [PHD2 recommends](https://openphdguiding.org/man-dev/Supplemental_Info.htm).

- [ ] Save the original settings. Confirm matching darks and multi-star operation. Hold automatic tuning, target, gain, binning, calibration, aggressiveness, minimum moves and imaging settings constant.
- [ ] Run four 15-minute blocks at **1.5 → 1.0 → 0.5 → 1.5 seconds**. Verify each exposure by readback. Repeat the baseline to check for changing conditions. Record seeing changes and mark dithers, settling and interruptions separately.
- [ ] Compare settled RA, Dec and combined RMS in arcseconds, frame intervals, pulse frequency and reversals, star count, SNR, losses and recovery. Report exposure-to-pulse latency separately where timestamps support it. Frame spacing alone cannot establish pulse delivery time.
- [ ] Compare main-camera star eccentricity and FWHM on matched images. Treat a changing baseline or conflicting evidence as inconclusive. Restore and verify the original settings even if the test stops early.
