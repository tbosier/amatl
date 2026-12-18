#!/bin/sh
# Pack one release build: tools/release/package.sh TARGET BINARY OUTDIR
#
# Writes OUTDIR/amatl-TARGET.tar.gz (a .zip for Windows) holding one folder,
# amatl-TARGET, with the program, the README and every license: Amatl's own
# and those of the fonts built into it. install.sh depends on this layout.

set -eu

[ $# -eq 3 ] || { echo "usage: $0 TARGET BINARY OUTDIR" >&2; exit 2; }
target=$1
binary=$2
out=$3
root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
name=amatl-$target

mkdir -p "$out"
out=$(CDPATH='' cd -- "$out" && pwd)
stage=$out/$name
for f in "$stage" "$stage.tar.gz" "$stage.zip"; do
  [ ! -e "$f" ] || { echo "$f already exists" >&2; exit 1; }
done
mkdir -p "$stage/licenses/fonts"

case "$target" in
  *windows*) exe=amatl.exe ;;
  *) exe=amatl ;;
esac
cp "$binary" "$stage/$exe"
chmod 755 "$stage/$exe"
cp "$root/README.md" "$root/LICENSE-MIT" "$root/LICENSE-APACHE" "$stage/"
cp "$root"/fonts/licenses/* "$stage/licenses/fonts/"

cd "$out"
case "$target" in
  *windows*) 7z a -tzip -bso0 "$name.zip" "$name" ;;
  *) tar -czf "$name.tar.gz" "$name" ;;
esac
rm -f "$stage/$exe" "$stage/README.md" "$stage/LICENSE-MIT" "$stage/LICENSE-APACHE" "$stage"/licenses/fonts/*
rmdir "$stage/licenses/fonts" "$stage/licenses" "$stage"
ls -l "$out"/"$name".*
