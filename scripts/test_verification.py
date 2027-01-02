"""AH-008. Guard what the local and CI entry points actually run."""
import hashlib
import io
import subprocess
import os
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check
import ignored_test
import oracle


class RunnerTests(unittest.TestCase):
    def test_catalog_covers_every_oracle(self):
        paths = set(oracle.ROOT.glob("scripts/*_reference.py"))
        paths.update(oracle.ROOT.glob("verification/fixtures/*/check.py"))
        paths.update(oracle.ROOT / path for path in (
            "scripts/desi.py", "scripts/rc51.py", "scripts/image_samples.py",
            "verification/fixtures/bridge/run.py",
        ))
        registered = {oracle.ROOT / item.cmd[1] for item in check.ORACLES.values()}
        self.assertEqual(paths, registered)
        self.assertEqual(len(registered), len(check.ORACLES))

    def test_default_includes_mismatches_and_excludes_optional_builds(self):
        commands = list(check.commands(check.arguments([])))
        for path in ("scripts/check_negative.py", "verification/fixtures/image/selection.py"):
            self.assertIn([check.PY, path], commands)
        self.assertFalse(any(list(s.cmd) == cmd for s in check.ORACLES.values() for cmd in commands))
        self.assertEqual(commands, list(check.commands(check.arguments(["--fetch"]))))

    def test_combined_run_leaves_package_services_opt_in(self):
        all_steps = list(check.commands(check.arguments(["--oracles"])))
        for name, item in check.ORACLES.items():
            self.assertEqual([check.PY, item.cmd[1]] in all_steps, name not in {"package", "samples", "bridge"})
        self.assertNotIn(["bash", "scripts/package_trial.sh"], all_steps)
        package = list(check.commands(check.arguments(["--only", "package"])))
        self.assertEqual(package, [["bash", "scripts/package_trial.sh"],
                                   [check.PY, "verification/fixtures/package/check.py"]])

    def test_default_blocks_inherited_download_settings(self):
        with patch.dict(os.environ, GUIDER_FETCH="1", CARGO_NET_OFFLINE="false"), \
             patch.object(check.sys, "argv", ["check.py", "--only", "star"]), \
             patch.object(check.subprocess, "run") as run, patch("builtins.print"):
            run.return_value.returncode = 0
            check.main()
            env = run.call_args.kwargs["env"]
        self.assertEqual(env["GUIDER_FETCH"], "0")
        self.assertEqual(env["CARGO_NET_OFFLINE"], "true")
        self.assertEqual(env["GIT_NO_LAZY_FETCH"], "1")

    def test_first_failure_propagates_and_stops_the_suite(self):
        with patch.object(check.sys, "argv", ["check.py"]), patch("builtins.print"), \
             patch.object(check.subprocess, "run") as run:
            run.return_value.returncode = 17
            with self.assertRaises(SystemExit) as failure:
                check.main()
            self.assertEqual(failure.exception.code, 17)
            run.assert_called_once()

    def test_ignored_case_must_run_once(self):
        with patch.object(ignored_test.subprocess, "run") as run, patch("builtins.print"):
            for count in (0, 2, 11):
                run.return_value.stdout = f"test result: ok. {count} passed; 0 failed;"
                with self.assertRaisesRegex(SystemExit, "exactly one"):
                    ignored_test.run_ignored("package", "suite", "renamed")
            run.return_value.stdout = "test result: ok. 1 passed; 0 failed;"
            ignored_test.run_ignored("package", "suite", "exact_case")

    def test_list_includes_each_executable_step(self):
        with patch.object(check.sys, "argv", ["check.py", "--list"]), \
             patch("sys.stdout", new_callable=io.StringIO) as listing:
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

    def test_corrupt_local_blob_rejected(self):
        name = next(iter(oracle.PINS["historical"]["sha256"]))
        with patch.object(oracle, "local_blob", return_value=b"wrong"):
            with self.assertRaisesRegex(ValueError, "mismatch"):
                oracle.pinned("historical", name)

    def test_missing_implicit_blob_only_fetches_pinned_inputs(self):
        with tempfile.TemporaryDirectory() as folder, patch.object(oracle, "ROOT", Path(folder)), \
             patch.dict(os.environ, GUIDER_FETCH="1"), patch.object(oracle, "urlopen") as opened, \
             patch.object(oracle, "checkout", return_value=(Path(folder) / "absent", False)), \
             patch.dict(oracle.PINS["fork"]["sha256"], {"sample": hashlib.sha256(b"ok").hexdigest()}):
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
