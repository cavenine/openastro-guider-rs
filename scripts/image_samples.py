"""Recreate two 24 x 24 raw ADU crops from the credited CCD observations."""
import bz2
import hashlib
import json
from pathlib import Path
import struct
import tarfile
from io import BytesIO
from oracle import verified

ROOT = Path(__file__).resolve().parents[1]
FILES = ROOT / "verification/fixtures/image"


def crop(data, digest, width, offset, x, y):
    if hashlib.sha256(data).hexdigest() != digest:
        raise ValueError("unexpected data digest")
    return [[value + 32768 for value in struct.unpack_from(
        ">24h", data, offset + 2 * (width * row + x))] for row in range(y, y + 24)]


def compare(name, rows):
    out = ROOT / "verification/reports" / name
    out.parent.mkdir(exist_ok=True)
    out.write_text("[\n" + ",\n".join(json.dumps(row) for row in rows) + "\n]\n")
    if not (FILES / name).exists() or out.read_bytes() != (FILES / name).read_bytes():
        raise ValueError(f"compare {out} with {FILES / name}")


def fetch(record, name, digest, size):
    url = f"https://zenodo.org/api/records/{record}/files/{name}/content"
    return BytesIO(verified(ROOT / "target" / name, url, digest, size))


if __name__ == "__main__":
    with fetch(3254683, "example-cryo-LFC.tar.bz2",
               "318c947e228430080301dbe8d3c3f770545050d1cac85fd51d2341f70c5ba0a6", 21041152) as stream:
        with tarfile.open(fileobj=stream, mode="r|bz2") as archive:
            member = next(m for m in archive if m.name == "example-cryo-LFC/ccd.037.0.fits")
            data = archive.extractfile(member).read(17179201)
            compare("palomar.json", crop(data, "5d0e92f0c6a5749e2a264129d1821d29f8941b09adb36ce11a8e7cf5067296c3",
                                         2080, 5760, 951, 2018))
    with fetch(3312535, "dark-test-0002d1000.fit.bz2",
               "26b3321f3fbb27900231370692023aeb3d04cb4609f2286b06f9601221e1056a", 11337487) as stream:
        data = bz2.decompress(stream.read())
        compare("aspen.json", crop(data, "290d2313879b2af73840aa495450a1ceb56cfbbe8441c73e798b389b20980d8c", 4109, 2880, 927, 1936))
