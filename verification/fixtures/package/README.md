# PACKAGE-001 · Isolated Linux trial

The project previously had no Linux package. Build from the repository root on x86-64 Linux with a running user systemd manager, dpkg-deb, QEMU user mode, a C compiler and the fork's build dependencies including system GoogleTest. Set `GUIDER_CPP` to a local mirror of open-astro/openastro-guider containing the [pinned fork](../../reference/source.json).

```sh
rustup target add aarch64-unknown-linux-musl x86_64-unknown-linux-musl
GUIDER_CPP="$PWD/target/fork.git" python3 scripts/check.py --only package
```

The [probe](check.py) exports the pinned fork into a fresh temporary directory and builds its rollback executable with downloads disabled. The [builder](../../../scripts/package_trial.sh) produces two trial debs in target/packages. Neither installs automatically. The packaged [system unit](../../../packaging/openastro-guider-rs.service) defaults to idle loopback RPC, with a separate binary name and no activation hooks. Keep the C++ service for imaging.

On December 31 the [probe](check.py) started C++ 3.2.0 with a disposable home, no auto-connect and a [loopback guard](local.c). It then checked each extracted unit with systemd-analyze and started its binary as a temporary user service on the same test port. Both native amd64 and emulated arm64 reported version 0.0.0, Stopped and disconnected. After each stop, six replay decision rows matched across architectures, including W100 and star loss. C++ restarted on that port with the original version and state.

This tests process rollback and transient service startup. Full system unit sandboxing, boot, package-manager upgrades, native ARM64 timing and restoration of an active imaging session remain unverified. Never switch processes during guiding.
