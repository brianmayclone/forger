#!/bin/sh
# Makes the key that signs new versions, once. Only its owner runs this.
#
#   tools/new_update_key.sh FILE
#
# The private key goes to FILE, which must not exist yet, and to the secrets
# of this repository on GitHub, where the builds sign with it. The public one
# goes to packaging/update-key.txt and into every game. Keep FILE in a safe
# place: without it and the secret no installed game takes updates any more.
#
# GH names the GitHub program if it is not in PATH.
set -eu
[ $# = 1 ] || { sed -n '2,12s/^# \{0,1\}//p' "$0"; exit 1; }
[ ! -e "$1" ] || { echo "$1 is there already, nothing changed"; exit 1; }
root=$(cd "$(dirname "$0")/.." && pwd)
umask 077
openssl genpkey -algorithm ed25519 -out "$1"
"${GH:-gh}" secret set FORGER_UPDATE_KEY --repo brianmayclone/forger < "$1"
public=$(openssl pkey -in "$1" -pubout -outform DER | tail -c 32 | od -An -tx1 | tr -d ' \n')
{ grep '^#' "$root/packaging/update-key.txt"; echo "$public"; } > "$root/packaging/update-key.new"
cat "$root/packaging/update-key.new" > "$root/packaging/update-key.txt"
rm "$root/packaging/update-key.new"
echo "The private key is in $1 and on GitHub. The public one is $public"
