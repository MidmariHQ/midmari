#!/bin/sh
# For Debian and Ubuntu: installs the libraries that the build and the pictures need.
# Usage: scripts/libraries.sh
set -e
sudo apt-get update
sudo apt-get install --yes --no-install-recommends pkg-config \
    libfontconfig-dev libxkbcommon-dev libxkbcommon-x11-dev libx11-xcb-dev libxcursor-dev libxi-dev \
    libxcb-shape0-dev libxcb-xfixes0-dev libgl1-mesa-dri libegl1 \
    libasound2-dev libdbus-1-dev dbus xvfb xauth
