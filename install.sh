#!/bin/sh
{ # The whole script is one { } block, so a download that is cut off
  # is a syntax error and runs nothing.
# Install amatl on macOS or Linux.
#
#   curl -fsSL https://github.com/tbosier/amatl/releases/latest/download/install.sh | sh
#
# It downloads one archive from GitHub, checks its SHA-256, and puts one file,
# `amatl`, in ~/.local/bin. It never uses sudo and never edits a shell profile.
#
# Settings, as environment variables:
#   AMATL_VERSION       a release such as v0.2.0 (default: the latest)
#   AMATL_INSTALL_DIR   where to put the program (default: ~/.local/bin)
#   AMATL_DOWNLOAD_URL  a folder that holds the archives, for mirrors and tests
#
set -eu

REPO=https://github.com/tbosier/amatl
NAME=
TMP=
STAGED=
CURL_PROTO=

amatl_say() { printf '%s\n' "$*" >&2; }
amatl_fail() {
  amatl_say "error: $1"
  shift
  for line in "$@"; do amatl_say "  $line"; done
  exit 1
}
amatl_have() { command -v "$1" >/dev/null 2>&1; }

# Remove only the files this script made.
amatl_cleanup() {
  if [ -n "$STAGED" ]; then rm -f "$STAGED"; fi
  if [ -n "$TMP" ]; then
    rm -f "$TMP/archive.tar.gz" "$TMP/SHA256SUMS" "$TMP/$NAME/amatl"
    rmdir "$TMP/$NAME" "$TMP" 2>/dev/null || :
  fi
}

amatl_target() {
  os=$(uname -s)
  arch=$(uname -m)
  # A shell under Rosetta says x86_64 on an Apple silicon Mac.
  if [ "$os" = Darwin ] && [ "$(sysctl -n hw.optional.arm64 2>/dev/null || :)" = 1 ]; then
    arch=arm64
  fi
  case "$os/$arch" in
    Darwin/arm64) echo aarch64-apple-darwin ;;
    Darwin/x86_64) echo x86_64-apple-darwin ;;
    Linux/x86_64 | Linux/amd64) echo x86_64-unknown-linux-musl ;;
    Linux/aarch64 | Linux/arm64) echo aarch64-unknown-linux-musl ;;
    *)
      amatl_fail "there is no prebuilt amatl for $os on $arch." \
        "On Windows, follow $REPO#install" \
        "Elsewhere, with a recent stable Rust, build it:" \
        "cargo install --locked --git $REPO amatl"
      ;;
  esac
}

# Some curl versions exit 0 after a failed connection when --retry is set,
# so the exit status is not trusted alone: the file must also be there.
amatl_fetch() { # url file
  rm -f "$2"
  if amatl_have curl; then
    # shellcheck disable=SC2086 # CURL_PROTO is two words or none
    curl $CURL_PROTO -fsSL -o "$2" "$1" || return 1
  elif amatl_have wget; then
    # wget follows a redirect to plain HTTP and cannot be told not to, so
    # it is used only for a mirror the user chose.
    [ -z "$CURL_PROTO" ] || amatl_fail "this needs curl to download over HTTPS only; wget cannot refuse a redirect to HTTP." \
      "Install curl and run this again, or download the archive yourself from $REPO/releases" \
      "Nothing was installed."
    wget -q -O "$2" "$1" || return 1
  else
    amatl_fail "this needs curl or wget, and neither was found."
  fi
  [ -s "$2" ]
}

amatl_sha256() { # file
  if amatl_have sha256sum; then
    sha256sum <"$1" | cut -d ' ' -f 1
  elif amatl_have shasum; then
    shasum -a 256 <"$1" | cut -d ' ' -f 1
  elif amatl_have openssl; then
    openssl dgst -sha256 <"$1" | sed 's/^.* //'
  else
    amatl_fail "cannot check the download: no sha256sum, shasum or openssl was found." \
      "Nothing was installed."
  fi
}

amatl_path_help() { # dir
  case "$1" in
    *[!A-Za-z0-9/._+@,=-]*)
      amatl_say "$1 is not on your PATH. Add it to PATH in your shell's startup file."
      return
      ;;
  esac
  case "${SHELL:-}" in
    */fish)
      amatl_say "$1 is not on your PATH. To add it, run:"
      amatl_say "  fish_add_path \"$1\""
      return
      ;;
    */zsh) profile=.zshrc ;;
    */bash) if [ "$(uname -s)" = Darwin ]; then profile=.bash_profile; else profile=.bashrc; fi ;;
    *) profile=.profile ;;
  esac
  amatl_say "$1 is not on your PATH. To use amatl in this terminal, run:"
  amatl_say "  export PATH=\"$1:\$PATH\""
  amatl_say "To keep it for new terminals, run this once:"
  amatl_say "  echo 'export PATH=\"$1:\$PATH\"' >> ~/$profile"
}

amatl_main() {
  [ $# -eq 0 ] || amatl_fail "this script takes no arguments; set AMATL_VERSION or AMATL_INSTALL_DIR instead."
  for tool in uname mktemp tar cut awk; do
    amatl_have "$tool" || amatl_fail "this needs $tool, which was not found."
  done

  version=${AMATL_VERSION:-latest}
  case "$version" in
    latest) default_url=$REPO/releases/latest/download ;;
    *[!A-Za-z0-9.+-]*) amatl_fail "AMATL_VERSION should look like v0.2.0, not \"$version\"." ;;
    v*) default_url=$REPO/releases/download/$version ;;
    *) default_url=$REPO/releases/download/v$version ;;
  esac
  url=${AMATL_DOWNLOAD_URL:-$default_url}
  url=${url%/}
  # Without a mirror, refuse anything but HTTPS, redirects included.
  CURL_PROTO=
  [ -n "${AMATL_DOWNLOAD_URL:-}" ] || CURL_PROTO="--proto =https --tlsv1.2"

  dir=${AMATL_INSTALL_DIR:-}
  if [ -z "$dir" ]; then
    [ -n "${HOME:-}" ] || amatl_fail "HOME is not set; set AMATL_INSTALL_DIR to a folder."
    dir=$HOME/.local/bin
  fi

  NAME=amatl-$(amatl_target)
  archive=$NAME.tar.gz

  trap amatl_cleanup EXIT
  trap 'exit 130' HUP INT TERM
  TMP=$(mktemp -d "${TMPDIR:-/tmp}/amatl-install.XXXXXX")

  amatl_say "downloading $url/$archive"
  amatl_fetch "$url/SHA256SUMS" "$TMP/SHA256SUMS" ||
    amatl_fail "could not download $url/SHA256SUMS" \
      "Check your connection and that the release exists: $REPO/releases" \
      "Nothing was installed."
  amatl_fetch "$url/$archive" "$TMP/archive.tar.gz" ||
    amatl_fail "could not download $url/$archive" \
      "This release may not have a build for your computer: $REPO/releases" \
      "Nothing was installed."

  want=$(awk -v f="$archive" '($2 == f || $2 == "*" f) && $1 ~ /^[0-9a-f]+$/ { print $1; exit }' "$TMP/SHA256SUMS")
  [ ${#want} -eq 64 ] || amatl_fail "SHA256SUMS has no entry for $archive. Nothing was installed."
  got=$(amatl_sha256 "$TMP/archive.tar.gz")
  [ "$got" = "$want" ] ||
    amatl_fail "the download does not match its checksum. Nothing was installed." \
      "expected $want" \
      "got      $got" \
      "Try again. If it happens twice, report it: $REPO/issues"

  tar -xzf "$TMP/archive.tar.gz" -C "$TMP" "$NAME/amatl" ||
    amatl_fail "could not unpack $archive. Nothing was installed."
  if [ ! -f "$TMP/$NAME/amatl" ] || [ -L "$TMP/$NAME/amatl" ]; then
    amatl_fail "$archive does not hold a program file. Nothing was installed."
  fi

  mkdir -p "$dir" || amatl_fail "cannot create $dir. Set AMATL_INSTALL_DIR to a folder you can write to."
  # Files go to the folder's real path; messages and the PATH check use the
  # path as the user knows it, which may go through a link.
  shown=$(CDPATH='' cd -- "$dir" && pwd)
  dir=$(CDPATH='' cd -P -- "$dir" && pwd -P)
  [ ! -d "$dir/amatl" ] || amatl_fail "$dir/amatl is a folder; move it or set AMATL_INSTALL_DIR."

  # Copy beside the target, try it, then rename, so a failure leaves any
  # earlier version in place.
  # mktemp creates a new file that no one else has, so nothing already in
  # the folder is written through or removed.
  STAGED=$(mktemp "$dir/.amatl-install.XXXXXX") ||
    amatl_fail "cannot write to $dir. Set AMATL_INSTALL_DIR to a folder you can write to."
  cat "$TMP/$NAME/amatl" >"$STAGED"
  chmod 755 "$STAGED"
  installed=$("$STAGED" --version) ||
    amatl_fail "the downloaded program does not run on this computer. Nothing was installed." \
      "Please report it, with the output of \`uname -a\`: $REPO/issues"
  case "$installed" in
    "amatl "*) ;;
    *) amatl_fail "the downloaded program is not amatl (it says \"$installed\"). Nothing was installed." ;;
  esac
  mv -f "$STAGED" "$dir/amatl"
  STAGED=

  amatl_say "installed $installed to $shown/amatl"
  case ":$PATH:" in
    *":$shown:"* | *":$dir:"*)
      found=$(command -v amatl || :)
      if [ "$found" != "$shown/amatl" ] && [ "$found" != "$dir/amatl" ]; then
        amatl_say "note: \`amatl\` runs $found, which comes first on your PATH."
      fi
      ;;
    *) amatl_path_help "$shown" ;;
  esac
  amatl_say "next: amatl init --kind explainer my-first"
}

amatl_main "$@"
}
