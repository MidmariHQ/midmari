#!/bin/sh
# Builds Midmari for Linux: an AppImage, a .deb for Debian and Ubuntu, an .rpm for Fedora and openSUSE, and a package
# for Arch. Run it on Linux. They all hold the same files.
# The AppImage runs from a small program of the AppImage project, which cargo-bundle loads.
# Needs curl, cargo-bundle, and cargo-about: make setup
# Usage: scripts/package.sh
set -e
cd "$(dirname "$0")/.."

# nfpm makes the packages. A new version needs the sums of its files from its release page.
nfpm_version=2.49.2
case $(uname -m) in
    x86_64) ARCH=amd64 file=x86_64 sum=494554fc9105c0bcea5c5e8e6cb9b4ac155ff5b22f27501c9e9e8d8803ca1c15 ;;
    aarch64) ARCH=arm64 file=arm64 sum=c8fbda66464c76d0dff238ac6edbca5d818c14b333a10611f7dd9a492b7cefde ;;
    *) echo "There is no package for $(uname -m)." >&2; exit 1 ;;
esac
tools=target/nfpm/$nfpm_version
if [ ! -x "$tools/nfpm" ]; then
    mkdir -p "$tools"
    curl --fail --silent --show-error --location --retry 3 --output "$tools/nfpm.tar.gz" \
        "https://github.com/goreleaser/nfpm/releases/download/v$nfpm_version/nfpm_${nfpm_version}_Linux_$file.tar.gz"
    echo "$sum  $tools/nfpm.tar.gz" | sha256sum --check --quiet
    tar -xzf "$tools/nfpm.tar.gz" -C "$tools" nfpm
    rm "$tools/nfpm.tar.gz"
fi

out=target/release/bundle
scripts/licenses.sh
rm -rf "$out/appimage" "$out/linux"
(cd crates/app && cargo bundle --release --format appimage)
mkdir -p "$out/linux"
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
HOMEPAGE=$(sed -n 's/^homepage = "\(.*\)"/\1/p' Cargo.toml)
FILES=$(echo "$out"/appimage/*/AppDir/usr)
export ARCH VERSION HOMEPAGE FILES
for format in deb rpm archlinux; do
    "$tools/nfpm" package --config assets/nfpm.yaml --packager "$format" --target "$out/linux"
done
mv "$out"/appimage/*.AppImage "$out/linux"
ls "$out/linux"
