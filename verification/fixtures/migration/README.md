# MIGRATE-001 · Offline staging on copies

Run from the repository root with Python 3.14 and uv.

```sh
uv venv target/p8-venv
uv pip install --python target/p8-venv/bin/python astropy==8.0.3 numpy==2.6.0
target/p8-venv/bin/python verification/fixtures/migration/check.py
```

The [case](check.py) constructs a temporary full export and instance-one assets. The independent reference assessment used the [pinned fork](https://github.com/open-astro/openastro-guider/tree/c6a483dcfeceb6f2a3ebb637c4a261530a821b4e/src) files phdconfig.cpp (SaveAll), calibration_codec.cpp (SaveCalibration), myframe.cpp (asset paths) and image_math.cpp (map format). The expected conversion uses π/6 radians for 30 degrees. Exposure headers of 1 and 2 seconds correspond to 1000 and 2000 ms.

The [staging experiment](stage.py) was missing on the first run. On December 31 it selected profile 7 over profile 2 and copied the export and four assets into independent files. Source bytes, unknown settings, calibration metadata and all FITS headers were preserved. The decoded little-endian planes matched all 24 pixels across both dark exposures and both masters. Defect coordinates retained their order. Existing destinations, out-of-bounds coordinates, wrong master dimensions and a symlink were rejected. The test discards the entire temporary tree.

This verifies preservation and selected conversions on the synthetic input. It does not establish a supported import format. The daemon cannot yet consume this bundle. Keep real exports private. Before alpha, test the Rust loader with typed and escaped settings, unknown angles, multiple instances, camera geometry and binning checks, then verify calibrated measurements and rollback against the fork.
