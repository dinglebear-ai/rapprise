#!/usr/bin/env bash
# Offline native Mac installer fixture. Never downloads or installs on the host.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
fixture="$(mktemp -d)"
trap 'rm -rf "$fixture"' EXIT
mkdir -p "$fixture/bin" "$fixture/archive" "$fixture/target" "$fixture/assets"
archive=rapprise-macos-arm64.tar.gz
printf '#!/bin/sh\nprintf "fixture binary\\n"\n' >"$fixture/archive/rapprise"
chmod +x "$fixture/archive/rapprise"
COPYFILE_DISABLE=1 tar -C "$fixture/archive" -czf "$fixture/assets/$archive" rapprise
# Apple ships shasum, not sha256sum.
if command -v shasum >/dev/null 2>&1; then
  shasum -a 256 "$fixture/assets/$archive" >"$fixture/assets/$archive.sha256"
else
  sha256sum "$fixture/assets/$archive" >"$fixture/assets/$archive.sha256"
fi
printf '{}\n' >"$fixture/assets/$archive.sigstore.json"
cat >"$fixture/bin/uname" <<'SH'
#!/bin/sh
case "$1" in -s) echo Darwin;; -m) echo arm64;; *) exit 1;; esac
SH
cat >"$fixture/bin/curl" <<'SH'
#!/bin/sh
while [ "$#" -gt 0 ]; do
  case "$1" in
    https://*) url="$1"; shift;;
    -o) output="$2"; shift 2;;
    *) shift;;
  esac
done
[ -n "${url:-}" ] && [ -n "${output:-}" ] || exit 1
# Only approved local fixture assets, and only when requested by exact name.
cp "$FIXTURE_ASSETS/${url##*/}" "$output"
SH
cat >"$fixture/bin/gh" <<'SH'
#!/bin/sh
if [ "$1" = "--version" ]; then echo "gh version 2.68.0"; exit 0; fi
[ "$1" = attestation ] && [ "$2" = verify ] || exit 1
printf '%s\n' "$@" >"$FIXTURE_ASSETS/verification"
SH
chmod +x "$fixture/bin/"*
PATH="$fixture/bin:$PATH" FIXTURE_ASSETS="$fixture/assets" \
  INSTALL_DIR="$fixture/target" APPRISE_RMCP_VERSION=v0.0.1 \
  APPRISE_RMCP_RELEASE_BASE_URL=https://example.invalid bash "$root/scripts/install.sh"
test -x "$fixture/target/rapprise"
test "$("$fixture/target/rapprise")" = "fixture binary"
grep -Fx -- '--deny-self-hosted-runners' "$fixture/assets/verification"
grep -Fx -- 'refs/tags/v0.0.1' "$fixture/assets/verification"
echo "Mac arm64 installer contract passed"
