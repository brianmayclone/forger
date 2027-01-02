#!/bin/sh
# Make the key that signs the package for Android, once and for all: without
# the same key no installed game can be updated. It never leaves this folder.
#
#     tools/new_android_keys.sh
set -eu
umask 077
keys=${FORGER_ANDROID_KEYS:-$HOME/.config/anyos-forger-android}
mkdir -p "$keys"
if [ -e "$keys/app.key" ]; then
    echo "there is a key in $keys already" >&2
    exit 1
fi
openssl genpkey -quiet -algorithm RSA -pkeyopt rsa_keygen_bits:4096 -out "$keys/app.key"
openssl req -x509 -new -key "$keys/app.key" -sha256 -days 18250 -subj "/CN=Forger" -out "$keys/app.crt"
echo "the key is in $keys, keep a copy of that folder"
