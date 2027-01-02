"""AH-008. Guard what the local and CI entry points actually run."""

import hashlib
import io
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import check
import ignored_test
import oracle


class RunnerTests(unittest.TestCase):
    def test_catalog_covers_every_oracle(self):
        paths = set(oracle.ROOT.glob("scripts/*_reference.py"))
        paths.update(oracle.ROOT.glob("verification/fixtures/*/check.py"))
        paths.update(
            oracle.ROOT / path
            for path in (
                "scripts/desi.py",
                "scripts/rc51.py",
                "scripts/ignored_test.py",
                "scripts/image_samples.py",
                "verification/fixtures/bridge/run.py",
            )
        )
        registered = {oracle.ROOT / item.cmd[1] for item in check.ORACLES.values()}
        self.assertEqual(paths, registered)
        self.assertEqual(len(registered), len(check.ORACLES))

    def test_default_includes_mismatches_and_excludes_optional_builds(self):
        commands = list(check.commands(check.arguments([])))
        for path in ("scripts/check_negative.py", "verification/fixtures/image/selection.py"):
            self.assertIn([check.PY, path], commands)
        self.assertFalse(
            any(list(s.cmd) == cmd for s in check.ORACLES.values() for cmd in commands)
        )
        self.assertEqual(commands, list(check.commands(check.arguments(["--fetch"]))))

    def test_combined_run_leaves_package_services_opt_in(self):
        all_steps = list(check.commands(check.arguments(["--oracles"])))
        for name, item in check.ORACLES.items():
            self.assertEqual(
                list(item.cmd) in all_steps,
                name not in {"package", "samples", "bridge", "long-pec"},
            )
        self.assertNotIn(["bash", "scripts/package_trial.sh"], all_steps)
        package = list(check.commands(check.arguments(["--only", "package"])))
        self.assertEqual(
            package,
            [
                ["bash", "scripts/package_trial.sh"],
                [check.PY, "verification/fixtures/package/check.py"],
            ],
        )

    def test_default_blocks_inherited_download_settings(self):
        probe = """import os
keys = ("GUIDER_FETCH", "CARGO_NET_OFFLINE", "GIT_NO_LAZY_FETCH")
if [os.getenv(k) for k in keys] != ["0", "true", "1"]:
    raise SystemExit("inherited download settings")
"""
        with (
            patch.dict(os.environ, GUIDER_FETCH="1", CARGO_NET_OFFLINE="false"),
            patch.object(check, "ROUTINE", (check.Oracle((check.PY, "-c", probe), "offline"),)),
            patch.object(check.sys, "argv", ["check.py"]),
            patch("builtins.print"),
        ):
            check.main()

    def test_first_failure_propagates_and_stops_the_suite(self):
        with tempfile.TemporaryDirectory() as tmp:
            marker = Path(tmp) / "unexpected"
            steps = (
                check.Oracle((check.PY, "-c", "raise SystemExit(17)"), "failure"),
                check.Oracle(
                    (
                        check.PY,
                        "-c",
                        "import pathlib,sys; pathlib.Path(sys.argv[1]).touch()",
                        str(marker),
                    ),
                    "marker",
                ),
            )
            with (
                patch.object(check.sys, "argv", ["check.py"]),
                patch("builtins.print"),
                patch.object(check, "ROUTINE", steps),
                self.assertRaises(SystemExit) as failure,
            ):
                check.main()
            self.assertEqual(failure.exception.code, 17)
            self.assertFalse(marker.exists())

    def test_ignored_case_must_run_once(self):
        with (
            tempfile.TemporaryDirectory() as tmp,
            patch.object(ignored_test, "ROOT", Path(tmp)),
            patch("builtins.print"),
        ):
            root = Path(tmp)
            (root / "Cargo.toml").write_text(
                '[package]\nname="probe"\nversion="0.0.0"\nedition="2021"\n'
            )
            (root / "tests").mkdir()
            (root / "tests/suite.rs").write_text(
                "#[test] #[ignore] fn exact_case() {}\n#[test] #[ignore] fn other() {}"
            )
            env = dict(CARGO_NET_OFFLINE="true", CARGO_TARGET_DIR=str(root / "target"))
            subprocess.run(
                ["cargo", "generate-lockfile", "--offline"], cwd=root, check=True, timeout=15
            )
            with self.assertRaisesRegex(SystemExit, "exactly one"):
                ignored_test.run_ignored("probe", "suite", "renamed", env=env)
            ignored_test.run_ignored("probe", "suite", "exact_case", env=env)

            both = subprocess.run(
                ["cargo", "test", "--offline", "--locked", "--test", "suite", "--", "--ignored"],
                env={**os.environ, **env},
                cwd=root,
                text=True,
                capture_output=True,
                check=True,
                timeout=15,
            )
            with self.assertRaisesRegex(SystemExit, "exactly one"):
                ignored_test.require_one_pass(both, "two matches")

    def test_fixture_imports_are_inert_and_optimized_checks_refuse_to_run(self):
        fixtures = oracle.ROOT / "verification/fixtures"
        for name in (
            "migration/check",
            "simulation/check",
            "shadow/check",
            "shadow/daemon/build",
            "shadow/daemon/trial",
            "shadow/daemon/inspect_trace",
            "shadow/daemon/compare",
            "shadow/capture",
            "package/check",
        ):
            with self.subTest(name=name):
                script = fixtures / (name + ".py")
                # A missing guard must never launch manual builds or service trials.
                env = dict(
                    os.environ,
                    PYTHONPATH=str(oracle.ROOT / "scripts"),
                    PATH="",
                    GUIDER_CPP="/missing-for-test",
                    GUIDER_FETCH="0",
                )
                subprocess.run(
                    [check.PY, "-c", "import " + script.stem],
                    env=env,
                    cwd=script.parent,
                    check=True,
                    timeout=10,
                )
                if name != "simulation/check":
                    denied = subprocess.run(
                        [check.PY, "-O", script],
                        env=env,
                        text=True,
                        capture_output=True,
                        timeout=10,
                    )
                    self.assertEqual(denied.returncode, 1)
                    self.assertIn("requires Python assertions", denied.stderr)

    def test_list_includes_each_executable_step(self):
        with (
            patch.object(check.sys, "argv", ["check.py", "--list"]),
            patch("sys.stdout", new_callable=io.StringIO) as listing,
        ):
            check.main()
        for step in (*check.ROUTINE, *check.ORACLES.values()):
            self.assertIn(" ".join(step.cmd), listing.getvalue())

    def test_daemon_consumers_build_once(self):
        steps = list(check.commands(check.arguments(["--only", "http", "insight"])))
        self.assertEqual(steps[0], ["cargo", "build", "--locked", "-p", "guider-daemon"])
        self.assertEqual(len(steps), 3)


class ReferenceTests(unittest.TestCase):
    def test_compiler_builds_optimized_cpp17(self):
        with tempfile.TemporaryDirectory() as folder:
            source = Path(folder) / "version.cpp"
            source.write_text("""
                #if __cplusplus != 201703L || !defined(__OPTIMIZE__)
                #error expected optimized C++17
                #endif
                int main() { return 0; }
            """)
            exe = oracle.compile_cpp(Path(folder) / "test", source, flags=["-O0", "-std=c++14"])
            subprocess.run([exe], check=True, timeout=5)

    def test_explicit_checkout_never_falls_through_to_download(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(oracle, "verified") as fetch:
            name = next(iter(oracle.PINS["historical"]["sha256"]))
            with patch.dict(os.environ, GUIDER_HISTORICAL=folder):
                with self.assertRaisesRegex(SystemExit, "missing"):
                    oracle.pinned("historical", name)
            with patch.dict(os.environ, GUIDER_HISTORICAL=str(Path(folder) / "absent")):
                with self.assertRaisesRegex(SystemExit, "Missing checkout"):
                    oracle.pinned("historical", name)
            fetch.assert_not_called()

    def test_real_git_blob_and_invalid_digest_and_path(self):
        with tempfile.TemporaryDirectory() as folder:

            def git(*args, data=None):
                return subprocess.check_output(
                    ["git", *args], input=data, cwd=folder, timeout=10
                ).strip()

            git("init", "--quiet")
            contents = b"source\r\n"
            blob = git("hash-object", "-w", "--stdin", data=contents)
            tree = git("mktree", data=b"100644 blob " + blob + b"\tsource.cpp\n")
            pin = dict(
                repo="local/probe",
                env="PIN_TEST",
                revision=tree.decode(),
                sha256={"source.cpp": hashlib.sha256(contents).hexdigest()},
            )
            with patch.dict(os.environ, PIN_TEST=folder), patch.dict(oracle.PINS, probe=pin):
                dest = Path(folder) / "export"
                dest.mkdir()
                sources = oracle.export("probe", dest, ["source.cpp"])
                self.assertEqual(sources, [dest / "source.cpp"])
                self.assertEqual(sources[0].read_bytes(), contents)
                pin["sha256"]["source.cpp"] = "0" * 64
                with self.assertRaisesRegex(ValueError, "mismatch"):
                    oracle.pinned("probe", "source.cpp")
                with self.assertRaisesRegex(SystemExit, "missing"):
                    oracle.pinned("probe", "absent.cpp")

    def test_missing_implicit_blob_only_fetches_pinned_inputs(self):
        with (
            tempfile.TemporaryDirectory() as folder,
            patch.object(oracle, "ROOT", Path(folder)),
            patch.dict(os.environ, GUIDER_FETCH="1"),
            patch.object(oracle, "urlopen") as opened,
            patch.object(
                oracle, "checkout", return_value=oracle.Checkout(Path(folder) / "absent", False)
            ),
            patch.dict(
                oracle.PINS["fork"]["sha256"], {"sample": hashlib.sha256(b"ok").hexdigest()}
            ),
        ):
            with self.assertRaisesRegex(SystemExit, "checkout"):
                oracle.pinned("fork", "unlisted")
            opened.assert_not_called()
            opened.return_value = io.BytesIO(b"ok")
            self.assertEqual(oracle.pinned("fork", "sample"), b"ok")
            self.assertEqual(oracle.pinned("fork", "sample"), b"ok")
            opened.assert_called_once()

    def test_historical_and_later_sources_use_their_own_revision(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(oracle.subprocess, "run") as run:
            root = Path(tmp)
            (root / "old").mkdir()
            with patch.dict(os.environ, GUIDER_CPP=tmp, GUIDER_HISTORICAL=str(root / "old")):
                run.return_value.returncode = 0
                for key, checkout in [("historical", root / "old"), ("fork", root)]:
                    oracle.pinned(key, "source.cpp")
                    args = run.call_args.args[0]
                    self.assertEqual(args[-1], oracle.PINS[key]["revision"] + ":source.cpp")
                    self.assertIn(checkout, args)

    def test_fetch_needs_consent_and_verifies_cached_bytes(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, GUIDER_FETCH="0"):
            path = Path(tmp) / "sample"
            digest = hashlib.sha256(b"right").hexdigest()
            with patch.object(oracle, "urlopen") as opened:
                with self.assertRaisesRegex(SystemExit, "--fetch"):
                    oracle.verified(path, "https://invalid", digest)
                opened.assert_not_called()
            path.write_bytes(b"wrong")
            with self.assertRaisesRegex(ValueError, "digest"):
                oracle.verified(path, "https://invalid", digest)
            path.write_bytes(b"right")
            self.assertEqual(oracle.verified(path, "https://invalid", digest), b"right")


if __name__ == "__main__":
    unittest.main()
