"""Synthetic instance-one export. No paths outside the disposable tree."""

import json
import tempfile
from pathlib import Path

from oracle import require_assertions


def snapshot(root):
    return {f.relative_to(root): f.read_bytes() for f in root.rglob("*") if f.is_file()}


def image(path, arrays):
    from astropy.io import fits

    hdus = []
    for i, data in enumerate(arrays):
        hdu = (fits.ImageHDU if i else fits.PrimaryHDU)(data)
        hdu.header.update(EXPOSURE=i + 1.0, XBINNING=1, YBINNING=1, SATURATE=65535, GAIN=37)
        hdus.append(hdu)
    fits.HDUList(hdus).writeto(path, overwrite=True)


def main():
    require_assertions()
    import numpy as np
    from stage import stage

    with tempfile.TemporaryDirectory() as temp:
        source = Path(temp) / "copy"
        destination = Path(temp) / "trial"
        assets = source / "darks_defects"
        assets.mkdir(parents=True)
        prefix = "/profile/7/"
        calibration = dict(
            timestamp="2026-01-01",
            xAngle=0.0,
            yAngle=1.570796,
            xRate=0.004,
            yRate=0.005,
            binning=1,
            declination=0.5235987755982988,
            pierSide=1,
            raGuideParity=-1,
            decGuideParity=1,
            rotatorAngle=12.0,
            rotatorAngleOfKind=12.0,
            rotatorAngleKind=1,
            rotatorAngleReversed=0,
        )
        profile = {
            "name": "Trial π",
            "unknown": "keep",
            "camera/LastMenuChoice": "Alpaca",
            "scope/LastMenuChoice": "Alpaca",
            "alpaca/host": "127.0.0.1",
            "alpaca/port": 11111,
            "alpaca/camera_device": 0,
            "alpaca/telescope_device": 1,
        }
        profile.update({"scope/calibration/" + k: v for k, v in calibration.items()})
        entries = {"/currentProfile": 7, "/profile/2/name": "Other"}
        entries.update({prefix + k: v for k, v in profile.items()})
        types = {str: 1, int: 3, float: 4}
        (source / "config.txt").write_text(
            "PHD Config 1\n" + "".join(f"{k}\t{types[type(v)]}\t{v}\n" for k, v in entries.items())
        )
        a = np.array([[1, 2, 3], [4, 32768, 65535]], dtype=np.uint16)
        image(assets / "PHD2_dark_lib_7.fit", [a, a[::-1]])
        master = assets / "PHD2_defect_map_master_7.fit"
        image(master, [a])
        image(assets / "PHD2_defect_map_master_filt_7.fit", [a + 1])
        points = assets / "PHD2_defect_map_7.txt"
        points.write_text("# PHD2 Defect Map v1\n2 0\n0 1\n")
        original = snapshot(source)
        stage(source, destination)
        assert snapshot(source) == original == snapshot(destination / "original")
        for f in original:
            assert not (source / f).samefile(destination / "original" / f)
        data = json.loads((destination / "manifest.json").read_text())
        assert data["profile_id"] == 7 and data["name"] == "Trial π"
        assert abs(data["declination_deg"] - 30) < 1e-10
        assert data["defects"] == [[2, 0], [0, 1]] and data["exposures_ms"] == [1000, 2000]
        for i, expected in enumerate([a, a[::-1], a, a + 1]):
            assert (destination / f"{i}.u16le").read_bytes() == expected.astype("<u2").tobytes()
        saved = snapshot(destination)
        try:
            stage(source, destination)
            raise AssertionError("overwrote trial")
        except FileExistsError:
            assert saved == snapshot(destination)
        for bad in ("bounds", "geometry", "symlink"):
            if bad == "bounds":
                points.write_text("# PHD2 Defect Map v1\n3 0\n")
            elif bad == "geometry":
                points.write_bytes(original[points.relative_to(source)])
                image(master, [a[:1]])
            else:
                master.unlink()
                master.symlink_to(assets / "PHD2_defect_map_master_filt_7.fit")
            before = snapshot(source)
            rejected = Path(temp) / bad
            try:
                stage(source, rejected)
                raise AssertionError(bad)
            except ValueError as error:
                assert bad in str(error), error
                assert not rejected.exists() and snapshot(source) == before
        print(
            "Selected profile 7, 30 degrees, four pixel planes and two defects verified. Four rejections passed."
        )


if __name__ == "__main__":
    main()
