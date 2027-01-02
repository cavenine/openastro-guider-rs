"""Read pinned reference inputs and build isolated C++ drivers."""
import json
import os
import subprocess
from dataclasses import dataclass
from hashlib import sha256
from pathlib import Path
from urllib.request import urlopen

ROOT = Path(__file__).resolve().parents[1]
REF = ROOT / "verification/reference"
PINS = json.loads((REF / "source.json").read_text())
CPP_FLAGS = ("-std=c++17", "-O2", "-ffp-contract=off")


def require_assertions():
    if not __debug__:
        raise SystemExit("Verification requires Python assertions")


def cxx(default="c++"):
    return os.environ.get("CXX", default)


def compile_c(binary, source, *, flags=(), libs=()):
    subprocess.run([os.getenv("CC", "cc"), "-Wall", "-Werror", *flags,
                    source, "-o", binary, *libs], check=True, timeout=30)
    return binary


def compile_cpp(binary, *sources, includes=(), flags=(), libs=(), compiler=None, timeout=60):
    command = [compiler or cxx(), *flags, *CPP_FLAGS]
    for folder in includes:
        command.extend(["-I", folder])
    subprocess.run([*command, *sources, *libs, "-o", binary], check=True, timeout=timeout)
    return binary


def verified(path, url, digest, size=None):
    """Download only explicitly hash-pinned inputs, and verify cache hits too."""
    cached = path.is_file()
    if cached:
        data = path.read_bytes()
    else:
        if os.getenv("GUIDER_FETCH") != "1":
            raise SystemExit(f"Missing {path.name}. Run scripts/check.py with --fetch to cache it.")
        with urlopen(url, timeout=60) as response:
            data = response.read((size or 1_000_000) + 1)
    if (size is not None and len(data) != size) or sha256(data).hexdigest() != digest:
        raise ValueError(f"Unexpected reference size or digest for {path.name}")
    if not cached:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
    return data


@dataclass(frozen=True)
class Checkout:
    path: Path
    explicit: bool


def checkout(key):
    """Explicit checkouts are authoritative. Only implicit siblings may lack a blob."""
    pin = PINS[key]
    for name in (pin["env"], pin.get("fallback_env")):
        if name and os.getenv(name):
            path = Path(os.environ[name])
            if not path.is_dir():
                raise SystemExit(f"Missing checkout: {path}")
            return Checkout(path, True)
    return Checkout(ROOT.parent / pin["repo"].split("/")[-1], False)


def local_blob(key, name):
    source = checkout(key)
    path = source.path
    if not path.is_dir():
        return None
    spec = f"{PINS[key]['revision']}:{name}"
    blob = subprocess.run(
        ["git", "--no-replace-objects", "-C", path, "cat-file", "blob", spec],
        capture_output=True, timeout=30, env=dict(os.environ, GIT_NO_LAZY_FETCH="1"),
    )
    if blob.returncode == 0:
        return blob.stdout
    if source.explicit:
        raise SystemExit(f"{path} missing {spec}: {blob.stderr.decode()}")
    return None


def pinned(key, name):
    """Only digest-pinned blobs are eligible for cache or download fallback."""
    pin = PINS[key]
    revision = pin["revision"]
    digest = pin.get("sha256", {}).get(name)
    data = local_blob(key, name)
    if data is not None:
        if digest and sha256(data).hexdigest() != digest:
            raise ValueError(f"Reference source mismatch for {name} at {revision}")
        return data
    if not digest:
        raise SystemExit(f"Set {pin['env']} to a checkout containing {revision}:{name}")
    url = f"https://raw.githubusercontent.com/{pin['repo']}/{revision}/{name}"
    return verified(ROOT / "target/oracle-cache" / revision / name, url, digest)


def export(key, dest, names):
    """Stage pinned headers and translation units in one flat build directory."""
    sources = []
    for name in names:
        path = dest / Path(name).name
        data = pinned(key, name)
        with path.open("xb") as output:
            output.write(data)
        if path.suffix == ".cpp":
            sources.append(path)
    return sources
