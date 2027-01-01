"""Offline migration experiment for the synthetic full export only."""
import json
import math
from pathlib import Path
import tempfile

from astropy.io import fits


def stage(source, destination):
    if destination.exists() or destination.is_symlink():
        raise FileExistsError(destination)
    assets = Path("darks_defects")
    if (source / assets).is_symlink() or source.resolve() in destination.resolve().parents:
        raise ValueError("symlink or nested trial")
    with tempfile.TemporaryDirectory(dir=destination.parent) as temp:
        output = Path(temp) / "bundle"
        original = output / "original"
        (original / assets).mkdir(parents=True)

        def copy(path):
            item = source / path
            if item.is_symlink() or not item.is_file():
                raise ValueError("symlink or missing file")
            target = original / path
            target.write_bytes(item.read_bytes())
            return target

        header, *rows = copy("config.txt").read_text(encoding="utf-8").splitlines()
        if header != "PHD Config 1":
            raise ValueError("expected full export")
        settings = {}
        for row in rows:
            key, kind, value = row.split("\t", 2)
            if key in settings:
                raise ValueError("duplicate key")
            settings[key] = value
        pid = int(settings["/currentProfile"])
        prefix = f"/profile/{pid}/"
        cal = prefix + "scope/calibration/"
        dec = float(settings[cal + "declination"])
        if not settings[cal + "timestamp"] or abs(dec) > math.pi/2:
            raise ValueError("need known calibration")
        manifest = dict(profile_id=pid, name=settings[prefix+"name"],
                        declination_deg=math.degrees(dec), exposures_ms=[], defects=[])
        plane = 0
        shape = None
        for stem in ["dark_lib", "defect_map_master", "defect_map_master_filt"]:
            with fits.open(copy(assets / f"PHD2_{stem}_{pid}.fit"), memmap=False) as hdus:
                if stem != "dark_lib" and len(hdus) != 1:
                    raise ValueError("expected one master")
                for hdu in hdus:
                    pixels = hdu.data
                    if pixels.ndim != 2 or pixels.dtype.name != "uint16":
                        raise ValueError("expected unsigned 16-bit plane")
                    shape = shape or pixels.shape
                    if pixels.shape != shape:
                        raise ValueError("geometry mismatch")
                    if stem == "dark_lib":
                        manifest["exposures_ms"].append(1000 * hdu.header["EXPOSURE"])
                    (output / f"{plane}.u16le").write_bytes(pixels.astype("<u2").tobytes())
                    plane += 1
        height, width = shape
        manifest.update(width=width, height=height)
        header, *lines = copy(assets / f"PHD2_defect_map_{pid}.txt").read_text().splitlines()
        if header != "# PHD2 Defect Map v1":
            raise ValueError("unknown map")
        for line in lines:
            if not line.strip() or line.startswith("#"):
                continue
            x, y = map(int, line.split())
            if not (0 <= x < width and 0 <= y < height):
                raise ValueError("defect outside bounds")
            manifest["defects"].append([x, y])
        (output / "manifest.json").write_text(json.dumps(manifest, allow_nan=False))
        output.rename(destination)
