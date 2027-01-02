#!/bin/sh
# Sign the package for Android on this computer and add it to a release.
#
#     tools/release_android.sh v0.7.34
#
# Do it before the release becomes the latest one, see docs/android.md. Needs
# gh, openssl and the keys of tools/new_android_keys.sh.
set -eu
tag=$1
here=$(cd "$(dirname "$0")" && pwd)
home=brianmayclone/forger
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
# The run that has made this release. Runs for a tag carry its name.
run=$(gh run list -R $home -w build.yml -b "$tag" -s success -L 1 --json databaseId -q '.[0].databaseId')
[ -n "$run" ] || { echo "no finished build for $tag" >&2; exit 1; }
gh run download "$run" -R $home -n android-unsigned
python3 "$here/sign_apk.py" forger-android-unsigned.apk forger-android.apk
gh release upload "$tag" -R $home forger-android.apk
gh workflow run android-list.yml -R $home -f tag="$tag"
echo "$tag has its package for Android, GitHub signs the list now"
