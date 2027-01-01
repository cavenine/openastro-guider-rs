"""DESI-001. Keep source and generated observations separate from reviewed fixtures."""

import hashlib
import json
import math
import os
from pathlib import Path
import subprocess
import tempfile
from urllib.request import urlopen

from astropy.io import fits
import numpy as np
import phd_star_reference
import star_reference

ROOT = star_reference.ROOT
FIXTURE = ROOT / "verification/fixtures/desi"
CACHE = ROOT / "target/guide-search"
WORK = ROOT / "target/desi"
BASE = "https://data.desi.lbl.gov/public/dr1/spectro/data/20210405/00083540/"
SELECTED = {1, 85, 87, 93, 103, 105, 112, 114, 115, 117}
FIELDS = ("status", "x", "y", "peak", "mass", "snr", "hfd", "found")


def fetch(name, size, digest):
    path = CACHE / name
    if not path.exists():
        with urlopen(BASE + name, timeout=60) as response:
            data = response.read(size + 1)
    else:
        data = path.read_bytes()
    if len(data) != size or hashlib.sha256(data).hexdigest() != digest:
        raise ValueError(f"DESI-001 unexpected input {name}")
    if not path.exists():
        path.write_bytes(data)
    return path


def fork_source(path):
    digests = {
        "src/star_find_core.cpp": "12a01e9b52c54489eae4f3980578d800e319c0ea6e3372b1a927b80a3f3185ca",
        "src/star_find_core.h": "07a8aa1de525997bf162c480130a2d24aa4673ae0d818ca10b37545c00725e11",
    }
    url = (
        f"https://raw.githubusercontent.com/open-astro/openastro-guider/{star_reference.PIN}/{path}"
    )
    with urlopen(url, timeout=30) as response:
        data = response.read(100_000)
    if hashlib.sha256(data).hexdigest() != digests[path]:
        raise ValueError(f"Unexpected source digest for {path}")
    return data


def samples():
    source = fetch(
        "guide-rois-00083540.fits.fz",
        5071680,
        "c60f115bf0b70c8d00b33c1622b96dd20a69fa8a273f03c2c0f3bbd956864350",
    )
    meta = fetch(
        "centroids-00083540.json",
        742355,
        "dd1d4759b30ec0ad52ebec560718cb6afaebb858ee2498b94f046c7ee9eb8fd2",
    )
    frames = json.loads(meta.read_bytes())["frames"]
    with fits.open(source) as hdus:
        names = sorted(h.name for h in hdus if h.name.startswith("GUIDE") and h.name[-1].isdigit())
        if len(names) != 12 or len(frames) != 121:
            raise ValueError("Incomplete DESI sequence")
        for name in names:
            table = hdus[name + "T"].data
            if hdus[name].shape != (121, 50, 50) or not np.all(np.diff(table["MJD-OBS"]) > 0):
                raise ValueError(f"Unexpected shape or chronology for {name}")
        for frame in range(1, 122):
            row = frames[str(frame)]
            valid = 0
            for name in names:
                obs = row[name]
                plane = hdus[name].data[frame - 1]
                if not np.isfinite(plane).all() or plane.min() < 0 or plane.max() >= 65535:
                    raise ValueError(f"Unexpected pixel range {name}/{frame}")
                pixels = np.rint(plane).astype("<u2")
                x, y = map(int, hdus[name].header["ROI"].split(","))
                ref = None
                if obs["enabled"] and obs["aligned"]:
                    valid += 1
                    ref = [obs["y_centroid"] - y + 24.5, obs["x_centroid"] - x + 24.5]
                yield frame, f"{name}/{frame}", pixels, ref
            if valid != row["nstars"]:
                raise ValueError(f"Frame {frame} star count mismatch")


def cpp(binary, pixels):
    request = "50 50 25 25 10 0 0 99 65535 16 0 0 " + " ".join(map(str, pixels.ravel().tolist()))
    values = subprocess.check_output([binary], text=True, timeout=5, input=request).split()
    if len(values) != 8 or values[-1] not in ("0", "1"):
        raise ValueError(values)
    return [values[0], *map(float, values[1:7]), int(values[7])]


def compare(key, expected, actual):
    for field, want, got in zip(FIELDS, expected, actual, strict=True):
        exact = field in ("status", "peak", "found") or want == 0
        if want != got if exact else not math.isclose(want, got, abs_tol=1e-9, rel_tol=0):
            raise ValueError(f"DESI-001 {key} {field} expected {want} got {got}")


def summary(rows, engine):
    errors = {}
    missed = disabled_found = 0
    for name, ref, results in rows:
        result = results[engine]
        if ref is None:
            disabled_found += result[-1]
        elif not result[-1]:
            missed += 1
        else:
            errors[name] = math.dist(ref, result[1:3])
    worst = max(errors, key=errors.get)
    return dict(
        over_one_px=[name for name, d in errors.items() if d > 1],
        matched=len(errors),
        missed=missed,
        disabled_found=disabled_found,
        median_px=float(np.median(list(errors.values()))),
        p95_px=float(np.percentile(list(errors.values()), 95)),
        max_px=errors[worst],
        worst=worst,
    )


def main():
    for folder in (CACHE, WORK):
        folder.mkdir(parents=True, exist_ok=True)
    cases = list(samples())
    if len(cases) != 1452 or sum(ref is not None for _, _, _, ref in cases) != 1304:
        raise ValueError("Missing cutouts or changed validity mask")
    pixels = b"".join(data.tobytes() for _, _, data, _ in cases)
    with tempfile.TemporaryDirectory(dir=WORK) as temp:
        tmp = Path(temp)
        (tmp / "all.u16le").write_bytes(pixels)
        subprocess.run(
            [
                "cargo",
                "test",
                "--locked",
                "-p",
                "guider-stars",
                "--test",
                "desi",
                "--",
                "--ignored",
                "--exact",
                "full_sequence",
            ],
            check=True,
            cwd=ROOT,
            timeout=120,
            env=dict(os.environ, DESI_WORK=str(tmp)),
        )
        rust = json.loads((tmp / "rust.json").read_bytes())
        masked = iter(json.loads((tmp / "masked.json").read_bytes()))
        experiment = []
        corrections = []
        fork = star_reference.build(tmp, fork_source)
        upstream = phd_star_reference.build(tmp)
        rows = []
        subset = []
        selected_pixels = bytearray()
        for (number, name, data, ref), measured in zip(cases, rust, strict=True):
            expected = cpp(fork, data)
            rows.append(
                (name, ref, dict(fork=expected, upstream=cpp(upstream, data), rust=measured))
            )
            if name.startswith("GUIDE2_0/"):
                # Counterfactual only. The original frame remains the primary test.
                patch = data[26:29, 34:37].ravel()
                repaired = data.copy()
                repaired[27, 35] = int(np.median(np.delete(patch, 4)))
                control = cpp(fork, repaired)
                observed = next(masked)
                compare("DESI-002 " + name, control, observed)
                experiment.append((name, ref, dict(original=measured, masked=observed)))
                if number in {85, 103, 105, 112}:
                    corrections.append([name, ref, control])
            if number in SELECTED:
                selected_pixels.extend(data.tobytes())
                subset.append([name, expected])
    report = {engine: summary(rows, engine) for engine in ("fork", "upstream", "rust")}
    report["GUIDE2_0"] = {k: summary(experiment, k) for k in ("original", "masked")}
    (WORK / "measurements.json").write_text(json.dumps(rows, allow_nan=False) + "\n")
    (WORK / "summary.json").write_text(json.dumps(report, indent=2) + "\n")
    print(json.dumps(report, indent=2))
    for name, _, results in rows:
        compare("Rust " + name, results["fork"], results["rust"])
        compare("PHD2 " + name, results["fork"], results["upstream"])
    print("All 1452 Rust and PHD2 measurements matched the fork")
    for filename, data in [
        ("sample.u16le", selected_pixels),
        ("corrections.json", (json.dumps(corrections) + "\n").encode()),
        ("fork.json", (json.dumps(subset) + "\n").encode()),
    ]:
        (WORK / filename).write_bytes(data)
    for name, expected in [
        ("sample.u16le", selected_pixels),
        ("fork.json", subset),
        ("corrections.json", corrections),
    ]:
        saved = FIXTURE / name
        if (
            not saved.exists()
            or (saved.read_bytes() if name == "sample.u16le" else json.loads(saved.read_bytes()))
            != expected
        ):
            raise SystemExit(f"Review {WORK / name} against {saved}")
    print("120 reviewed samples reproduced")


if __name__ == "__main__":
    main()
