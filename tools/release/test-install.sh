#!/bin/sh
# Test install.sh without a network or a real build: a stand-in program is
# packed the way tools/release/package.sh packs a release, served from a
# file:// URL, and installed into temporary folders. Needs curl.
#
#   sh tools/release/test-install.sh
#
# TRUNC_STEP sets how many byte positions apart the cut-off downloads are
# tried (default 1, every position).

set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/../.." && pwd)
installer=$root/install.sh
T=$(mktemp -d "${TMPDIR:-/tmp}/amatl-install-test.XXXXXX")
failures=0

pass() { printf 'ok   %s\n' "$1"; }
fail() { printf 'FAIL %s\n' "$1"; failures=$((failures + 1)); }
sum() { if command -v sha256sum >/dev/null; then sha256sum "$@"; else shasum -a 256 "$@"; fi; }

# A release folder holding a stand-in for every Unix target. $1 is the folder,
# $2 what the stand-in prints for --version.
release() {
  mkdir -p "$1"
  for t in aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl; do
    mkdir -p "$1/amatl-$t"
    printf '#!/bin/sh\necho "%s"\n' "$2" >"$1/amatl-$t/amatl"
    chmod 755 "$1/amatl-$t/amatl"
    (cd "$1" && tar -czf "amatl-$t.tar.gz" "amatl-$t")
  done
  (cd "$1" && sum ./*.tar.gz | sed 's| \./| |' >SHA256SUMS)
}

# Run the installer; $1 is the release folder, $2 the install folder.
install() {
  env AMATL_DOWNLOAD_URL="file://$1" AMATL_INSTALL_DIR="$2" sh "$installer" >"$T/out" 2>&1
}

release "$T/good" "amatl 9.9.9"

if install "$T/good" "$T/a/bin" && [ "$("$T/a/bin/amatl" --version)" = "amatl 9.9.9" ]; then
  pass "installs into a new folder"
else
  fail "installs into a new folder"; cat "$T/out"
fi
if grep -q "is not on your PATH" "$T/out" && grep -q "export PATH=\"$T/a/bin:" "$T/out"; then
  pass "says how to add the folder to PATH"
else
  fail "says how to add the folder to PATH"; cat "$T/out"
fi
if command -v dash >/dev/null &&
  env AMATL_DOWNLOAD_URL="file://$T/good" AMATL_INSTALL_DIR="$T/a/bin" PATH="$T/a/bin:$PATH" dash "$installer" >"$T/out" 2>&1 &&
  ! grep -q "not on your PATH" "$T/out"; then
  pass "runs under dash, and is quiet about PATH when the folder is on it"
else
  fail "runs under dash, and is quiet about PATH when the folder is on it"; cat "$T/out"
fi
if [ -z "$(find "$T/a/bin" -name '.amatl-install*')" ] && [ -z "$(find "${TMPDIR:-/tmp}" -maxdepth 1 -name 'amatl-install.*' 2>/dev/null)" ]; then
  pass "leaves no temporary files"
else
  fail "leaves no temporary files"
fi

# Each failure below must exit non-zero, say why, and leave the earlier
# install as it was.
before=$(sum <"$T/a/bin/amatl")
refused() { # name, release folder, expected message
  if install "$2" "$T/a/bin"; then
    fail "$1: exited 0"; cat "$T/out"
  elif ! grep -q "$3" "$T/out"; then
    fail "$1: message"; cat "$T/out"
  elif [ "$(sum <"$T/a/bin/amatl")" != "$before" ]; then
    fail "$1: changed the installed program"
  else
    pass "$1"
  fi
}

cp -R "$T/good" "$T/badsum"
sed 's/^[0-9a-f]/0/' "$T/good/SHA256SUMS" >"$T/badsum/SHA256SUMS"
refused "refuses a wrong checksum" "$T/badsum" "does not match its checksum"

cp -R "$T/good" "$T/cut"
for f in "$T/cut"/*.tar.gz; do head -c 100 "$f" >"$f.part" && mv "$f.part" "$f"; done
refused "refuses an archive cut off partway" "$T/cut" "does not match its checksum"

refused "reports a missing release" "$T/nothing-here" "could not download"

mkdir -p "$T/nosums"
cp "$T/good"/*.tar.gz "$T/nosums/"
grep -v ' amatl-' "$T/good/SHA256SUMS" >"$T/nosums/SHA256SUMS"
echo "0000000000000000000000000000000000000000000000000000000000000000  amatl-other.tar.gz" >>"$T/nosums/SHA256SUMS"
refused "refuses an archive with no checksum entry" "$T/nosums" "no entry for"

release "$T/other" "something else 1.0"
refused "refuses a program that is not amatl" "$T/other" "is not amatl"

mkdir -p "$T/link"
for t in aarch64-apple-darwin x86_64-apple-darwin x86_64-unknown-linux-musl aarch64-unknown-linux-musl; do
  mkdir -p "$T/link/amatl-$t"
  ln -s /bin/sh "$T/link/amatl-$t/amatl"
  (cd "$T/link" && tar -czf "amatl-$t.tar.gz" "amatl-$t")
done
(cd "$T/link" && sum ./*.tar.gz | sed 's| \./| |' >SHA256SUMS)
refused "refuses an archive whose program is a link" "$T/link" "does not hold a program file"

mkdir -p "$T/fake"
# shellcheck disable=SC2016 # $1 belongs to the stub
printf '#!/bin/sh\ncase "$1" in -m) echo amd64 ;; *) echo FreeBSD ;; esac\n' >"$T/fake/uname"
chmod 755 "$T/fake/uname"
if env PATH="$T/fake:$PATH" AMATL_DOWNLOAD_URL="file://$T/good" AMATL_INSTALL_DIR="$T/b" sh "$installer" >"$T/out" 2>&1; then
  fail "refuses an unsupported platform: exited 0"
elif grep -q "no prebuilt amatl for FreeBSD on amd64" "$T/out" && [ ! -e "$T/b" ]; then
  pass "refuses an unsupported platform"
else
  fail "refuses an unsupported platform"; cat "$T/out"
fi

mkdir -p "$T/c/amatl"
if install "$T/good" "$T/c"; then fail "refuses when the target is a folder"; else pass "refuses when the target is a folder"; fi

if env AMATL_VERSION='v1;x' sh "$installer" >"$T/out" 2>&1 || ! grep -q "should look like" "$T/out"; then
  fail "refuses a malformed AMATL_VERSION"
else
  pass "refuses a malformed AMATL_VERSION"
fi

# wget cannot be held to HTTPS across redirects, so without a mirror the
# installer refuses it and says to use curl, before downloading anything.
mkdir -p "$T/nocurl"
for c in uname sysctl mktemp rm rmdir tar cut awk mkdir mv cp cat chmod sed shasum sha256sum gzip; do
  p=$(command -v "$c") && ln -sf "$p" "$T/nocurl/$c"
done
printf '#!/bin/sh\necho wget >>"%s/wget-called"\nexit 0\n' "$T" >"$T/nocurl/wget"
chmod 755 "$T/nocurl/wget"
if env PATH="$T/nocurl" AMATL_INSTALL_DIR="$T/w" HOME="$T/home" /bin/sh "$installer" >"$T/out" 2>&1; then
  fail "refuses wget for HTTPS downloads"; cat "$T/out"
elif [ -e "$T/wget-called" ] || ! grep -q "curl" "$T/out"; then
  fail "refuses wget for HTTPS downloads"; cat "$T/out"
else
  pass "refuses wget for HTTPS downloads"
fi
if env PATH="$T/nocurl" AMATL_DOWNLOAD_URL="file://$T/good" AMATL_INSTALL_DIR="$T/w" HOME="$T/home" /bin/sh "$installer" >"$T/out" 2>&1; :; [ -e "$T/wget-called" ]; then
  pass "still uses wget for a mirror"
else
  fail "still uses wget for a mirror"; cat "$T/out"
fi

# A download cut off at any point after the first line, and before the
# closing brace, must run no command and must not exit 0. Every command it could reach is a stub that logs.
mkdir -p "$T/stubs"
for c in curl wget mkdir mv cp cat tar mktemp chmod rm rmdir awk sed cut uname sysctl say fetch sha256 amatl; do
  printf '#!/bin/sh\necho %s >>"%s/called"\n' "$c" "$T" >"$T/stubs/$c"
  chmod 755 "$T/stubs/$c"
done
first=$(head -n 1 "$installer" | wc -c)
# The last two bytes are the closing brace and its newline.
size=$(($(wc -c <"$installer") - 1))
step=${TRUNC_STEP:-1}
for shell in sh dash; do
  command -v "$shell" >/dev/null || continue
  bad=0
  n=0
  i=$((first + 1))
  while [ "$i" -lt "$size" ]; do
    head -c "$i" "$installer" >"$T/prefix.sh"
    : >"$T/called"
    if env PATH="$T/stubs:/usr/bin:/bin" HOME="$T/home" "$shell" "$T/prefix.sh" </dev/null >/dev/null 2>&1; then
      bad=$((bad + 1)); [ "$bad" -le 3 ] && printf '  prefix of %s bytes exited 0\n' "$i"
    fi
    if [ -s "$T/called" ]; then
      bad=$((bad + 1)); [ "$bad" -le 3 ] && printf '  prefix of %s bytes ran: %s\n' "$i" "$(tr '\n' ' ' <"$T/called")"
    fi
    n=$((n + 1))
    i=$((i + step))
  done
  if [ "$bad" -eq 0 ]; then pass "$shell: $n cut-off downloads ran nothing and failed"; else fail "$shell: $bad of $n cut-off downloads"; fi
done

printf '%s failed; files are in %s\n' "$failures" "$T"
[ "$failures" -eq 0 ]
