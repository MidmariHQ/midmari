#!/bin/sh
# Writes the cask for Homebrew. The release workflow puts it into the public repository homebrew-tap.
# Usage: scripts/cask.sh <version> < SHA256SUMS > midmari.rb
set -eu
version=$1
list=$(cat)
sum() {
    found=$(printf '%s\n' "$list" | awk -v name="$1" '$2 == name { print $1 }')
    if [ -z "$found" ]; then
        echo "The list has no checksum of $1 in version $version." >&2
        exit 1
    fi
    echo "$found"
}
mac=$(sum Midmari-macos-arm64.dmg)
linux_arm=$(sum Midmari-linux-aarch64.AppImage)
linux_intel=$(sum Midmari-linux-x86_64.AppImage)
cat <<END
# The release workflow of Midmari writes this file. A change here is lost with the next version.
cask "midmari" do
  arch arm: "aarch64", intel: "x86_64"

  version "$version"
  sha256 arm:          "$mac",
         arm64_linux:  "$linux_arm",
         x86_64_linux: "$linux_intel"

  on_macos do
    url "https://github.com/MidmariHQ/packages/releases/download/v#{version}/Midmari-macos-arm64.dmg"

    depends_on arch: :arm64

    app "Midmari.app"

    # Without a check by Apple, macOS refuses an app that has the mark of a download.
    # Homebrew compares the checksum first.
    preflight_steps do
      run "/usr/bin/xattr", args: ["-dr", "com.apple.quarantine", "{{staged_path}}/Midmari.app"]
    end

    zap trash: "~/Library/Application Support/Midmari"
  end
  on_linux do
    url "https://github.com/MidmariHQ/packages/releases/download/v#{version}/Midmari-linux-#{arch}.AppImage"

    app_image "Midmari-linux-#{arch}.AppImage", target: "Midmari.AppImage"

    zap trash: "~/.local/share/midmari"
  end

  name "Midmari"
  desc "Interval timer, focus timer, and day planner"
  homepage "https://midmari.rekiba.me/"

  livecheck do
    skip "The release workflow updates the cask"
  end
end
END
