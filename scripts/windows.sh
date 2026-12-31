#!/bin/sh
# Builds Midmari-Setup.exe, the installer for Windows. Run it on Windows in Git Bash, or on a Mac or Linux.
# Needs NSIS and cargo-about. A build on another system also needs cargo-xwin and LLVM. See docs/development.md.
# Usage: scripts/windows.sh
set -e
cd "$(dirname "$0")/.."
target=x86_64-pc-windows-msvc
out=target/$target/release/bundle
scripts/licenses.sh
case $(uname -s) in
    MINGW* | MSYS*)
        cargo build --release --locked --target "$target" -p midmari
        PATH="$PATH:/c/Program Files (x86)/NSIS"
        ;;
    *)
        PATH="/opt/homebrew/opt/llvm/bin:$PATH" AWS_LC_SYS_PREBUILT_NASM=1 \
            cargo xwin build --release --locked --target "$target" -p midmari
        ;;
esac
mkdir -p "$out"
# makensis reads each path from the folder of its script. On Windows it finds a file only with "\" in the path, and on
# the other systems it takes both.
makensis -V2 -INPUTCHARSET UTF8 \
    "-DVERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)" \
    "-DAPP=..\\target\\$target\\release\\midmari.exe" \
    "-DLICENSES=..\\crates\\app\\LICENSES.txt" \
    "-DICON=icon.ico" \
    "-DOUT=../$out/Midmari-Setup.exe" \
    assets/installer.nsi
echo "$out/Midmari-Setup.exe"
