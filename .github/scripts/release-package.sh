#!/bin/sh
# What a release is made of: the archives, their checksums and the notes.
#
#   release-package.sh targets
#       the targets a release is built for, one per line
#   release-package.sh assets <version>
#       the names of the files a release carries: one archive per target, then SHA256SUMS
#   release-package.sh version
#       `version` of `[workspace.package]` in Cargo.toml: the version a dry run builds
#   release-package.sh archive <version> <target> <binary> <directory>
#       write <directory>/gatter-<version>-<target>.tar.gz. It holds one directory,
#       gatter-<version>-<target>, with the binary as `gatter`, LICENSE and README.md, each
#       with owner 0, the directory and the binary with mode 755, the two files with 644.
#       Refused unless `<binary> --version` prints `gatter <version>`, that line and no
#       other, and exits 0
#   release-package.sh sums <version> <directory>
#       write <directory>/SHA256SUMS over the archive of every target and verify it.
#       Refused when an archive is not there
#   release-package.sh notes [--dry-run] <version> [<CHANGELOG.md>]
#       print the section `## [<version>] - <YYYY-MM-DD>` of the changelog without its
#       heading and without the empty lines around it; with --dry-run the section may be
#       `## [<version>] - Unreleased`. Refused when it holds no change: no `- ` line under a
#       `### ` heading
#
# Cargo.toml, LICENSE, README.md and the default changelog are those of the repository this
# script is in. .github/workflows/release.yml calls `archive` once per target, then `sums` and
# `notes`.
#
# Exit 0: done. Exit 1: refused, with one line on standard error. Exit 2: the call is wrong.
# Needs `tar` and `sha256sum`.
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/../.." && pwd)
targets='x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-unknown-linux-musl'

usage() {
  echo "usage: release-package.sh targets" >&2
  echo "       release-package.sh assets <version>" >&2
  echo "       release-package.sh version" >&2
  echo "       release-package.sh archive <version> <target> <binary> <directory>" >&2
  echo "       release-package.sh sums <version> <directory>" >&2
  echo "       release-package.sh notes [--dry-run] <version> [<CHANGELOG.md>]" >&2
  exit 2
}

refuse() {
  echo "release-package: $1" >&2
  exit 1
}

# version_of <text>: refuse a text that is no bare version.
version_of() {
  printf '%s\n' "$1" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+$' \
    || refuse "$1 is no version of the form <major>.<minor>.<patch>"
}

command=${1-}
[ $# -gt 0 ] && shift

case $command in
  targets)
    [ $# = 0 ] || usage
    for target in $targets; do echo "$target"; done
    ;;

  assets)
    [ $# = 1 ] || usage
    version_of "$1"
    for target in $targets; do echo "gatter-$1-$target.tar.gz"; done
    echo SHA256SUMS
    ;;

  version)
    [ $# = 0 ] || usage
    [ -r "$root/Cargo.toml" ] || refuse "cannot read $root/Cargo.toml"
    version=$(awk '
      /^\[/ { table = $0; next }
      table == "[workspace.package]" && /^version[ \t]*=/ {
        value = $0
        sub(/^version[ \t]*=[ \t]*"/, "", value)
        sub(/".*$/, "", value)
        print value
        exit
      }' "$root/Cargo.toml")
    [ -n "$version" ] || refuse "Cargo.toml has no version in [workspace.package]"
    version_of "$version"
    echo "$version"
    ;;

  archive)
    [ $# = 4 ] || usage
    version=$1 target=$2 binary=$3 directory=$4
    version_of "$version"
    case " $targets " in
      *" $target "*) ;;
      *) refuse "$target is no target of a release: $targets" ;;
    esac
    [ -f "$binary" ] && [ -x "$binary" ] || refuse "$binary is no executable file"
    case $binary in
      */*) ;;
      *) binary=./$binary ;;
    esac
    status=0
    printed=$("$binary" --version 2> /dev/null) || status=$?
    [ "$status" = 0 ] || refuse "\`gatter --version\` exits $status"
    [ "$printed" = "gatter $version" ] \
      || refuse "the binary prints \"$(printf '%s\n' "$printed" | sed -n 1p)\", not \"gatter $version\""
    name=gatter-$version-$target
    rm -rf "${directory:?}/$name"
    mkdir -p "$directory/$name"
    cp "$binary" "$directory/$name/gatter"
    cp "$root/LICENSE" "$root/README.md" "$directory/$name/"
    chmod 755 "$directory/$name" "$directory/$name/gatter"
    chmod 644 "$directory/$name/LICENSE" "$directory/$name/README.md"
    tar -C "$directory" --owner=0 --group=0 --numeric-owner -czf "$directory/$name.tar.gz" "$name"
    rm -rf "${directory:?}/$name"
    echo "release-package: $name.tar.gz holds gatter ($version), LICENSE and README.md"
    ;;

  sums)
    [ $# = 2 ] || usage
    version=$1 directory=$2
    version_of "$version"
    set --
    for target in $targets; do
      [ -f "$directory/gatter-$version-$target.tar.gz" ] \
        || refuse "no gatter-$version-$target.tar.gz in $directory"
      set -- "$@" "gatter-$version-$target.tar.gz"
    done
    cd "$directory"
    sha256sum "$@" > SHA256SUMS
    sha256sum -c SHA256SUMS
    ;;

  notes)
    dry_run=0
    if [ "${1-}" = --dry-run ]; then dry_run=1; shift; fi
    [ $# = 1 ] || [ $# = 2 ] || usage
    version=$1 changelog=${2:-$root/CHANGELOG.md}
    version_of "$version"
    [ -r "$changelog" ] || refuse "cannot read $changelog"
    status=0
    notes=$(awk -v start="## [$version] - " -v dry="$dry_run" '
      inside && /^## / { exit }
      inside && /^### / { headed = 1 }
      inside && /^- / && headed { changes++ }
      inside { lines[++count] = $0; next }
      index($0, start) == 1 {
        rest = substr($0, length(start) + 1)
        if (rest ~ /^[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]$/ || (dry && rest == "Unreleased")) inside = 1
      }
      END {
        first = 1
        while (first <= count && lines[first] ~ /^[ \t]*$/) first++
        last = count
        while (last >= first && lines[last] ~ /^[ \t]*$/) last--
        for (i = first; i <= last; i++) print lines[i]
        exit changes ? 0 : 3
      }' "$changelog") || status=$?
    [ -n "$notes" ] || refuse "${changelog##*/} has no notes for $version"
    [ "$status" = 0 ] \
      || refuse "the section of $version in ${changelog##*/} holds no change line under a heading"
    printf '%s\n' "$notes"
    ;;

  *) usage ;;
esac
