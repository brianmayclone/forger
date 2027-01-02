#!/bin/sh
# Make the two keys of the Android version, once and for all: without the same
# key no installed game can be updated. They never leave this folder.
#
#     tools/new_android_keys.sh
#
# app.key and app.crt sign the package, update.key signs the list of files.
# Only the public half of the last one goes to packaging/android/update-key.txt.
set -eu
umask 077
keys=${FORGER_ANDROID_KEYS:-$HOME/.config/anyos-forger-android}
here=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$keys"
if [ -e "$keys/app.key" ] || [ -e "$keys/update.key" ]; then
    echo "there are keys in $keys already" >&2
    exit 1
fi
openssl genpkey -quiet -algorithm RSA -pkeyopt rsa_keygen_bits:4096 -out "$keys/app.key"
openssl req -x509 -new -key "$keys/app.key" -sha256 -days 18250 -subj "/CN=Forger" -out "$keys/app.crt"
openssl genpkey -algorithm ed25519 -out "$keys/update.key"
public=$(openssl pkey -in "$keys/update.key" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n')
umask 022
cat > "$here/packaging/android/update-key.txt" <<END
# The public key of the updates for Android, made with
# tools/new_android_keys.sh. Without a key here the game does not look for any.
$public
END
echo "the keys are in $keys, keep a copy of that folder"
