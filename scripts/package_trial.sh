#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/packages
stage=$(mktemp -d target/package.XXXXXXXX)
trap 'rm -rf "$stage"' EXIT
version=$(cargo metadata --no-deps --format-version 1 --locked | python3 -c '
import json, sys
print(next(p["version"] for p in json.load(sys.stdin)["packages"] if p["name"]=="guider-daemon"))')
for arch in amd64 arm64; do
    case $arch in
        amd64) cpu=x86_64 ;;
        arm64) cpu=aarch64 ;;
    esac
    triple=$cpu-unknown-linux-musl
    cargo build --release --locked -p guider-daemon --target "$triple" \
        --config "target.$triple.linker=\"rust-lld\""
    root=$stage/$arch
    mkdir -p "$root/DEBIAN"
    cat > "$root/DEBIAN/control" <<CONTROL
Package: openastro-guider-rs
Version: $version~trial1
Architecture: $arch
Maintainer: OpenAstro Guider RS contributors <noreply@localhost>
Description: Loopback-only OpenAstro guider compatibility trial
CONTROL
    install -Dm755 "target/$triple/release/guider-daemon" "$root/usr/bin/openastro-guider-rs"
    install -Dm644 packaging/openastro-guider-rs.service "$root/usr/lib/systemd/system/openastro-guider-rs.service"
    dpkg-deb --root-owner-group --build "$root" "target/packages/openastro-guider-rs_$arch.deb"
done
