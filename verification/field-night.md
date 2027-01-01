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
