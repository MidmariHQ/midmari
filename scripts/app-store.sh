#!/bin/sh
# Sends a build to App Store Connect, or asks Apple only to check it. It never gives a version to people.
# Usage: scripts/with-apple-keys.sh scripts/app-store.sh check|upload <file>
set -eu
case "$1" in
    check) what=--validate-app ;;
    upload) what=--upload-package ;;
    *) sed -n 's/^# //p' "$0" >&2; exit 2 ;;
esac
xcrun altool "$what" "$2" --api-key "$MIDMARI_API_KEY_ID" --api-issuer "$MIDMARI_API_ISSUER_ID" \
    --p8-file-path "$MIDMARI_API_KEY"
