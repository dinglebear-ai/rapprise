#!/usr/bin/env bash
set -euo pipefail
repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${repo_root}"

python3 <<'PY'
import datetime, re
from pathlib import Path

errors = []
workflow_dir = Path(".github/workflows")
for workflow in sorted(workflow_dir.glob("*.yml")):
    text = workflow.read_text()
    for line_no, line in enumerate(text.splitlines(), 1):
        match = re.search(r"\buses:\s*([^\s]+)", line)
        if not match or match.group(1).startswith("./"):
            continue
        ref = match.group(1).rsplit("@", 1)[-1]
        if not re.fullmatch(r"[0-9a-f]{40}", ref):
            errors.append(f"{workflow}:{line_no}: external Action is not pinned to a full commit SHA")

docker = (workflow_dir / "docker-publish.yml").read_text()
for required in [
    "release:\n    types: [published]",
    "dinglebear-ai/workflows/.github/workflows/hosted-container-release.yml@2b3ffb0e3d961eb38b4a4299afdeeebbdda56b93",
    "security-events: write",
    "needs: preflight",
    "git merge-base --is-ancestor HEAD origin/main",
    "needs: container",
]:
    if required not in docker:
        errors.append(f"docker-publish.yml: missing policy marker {required!r}")
for forbidden in ["workflow_run:", "workflow_dispatch:", "self-hosted"]:
    if forbidden in docker:
        errors.append(f"docker-publish.yml: release publication must not contain {forbidden!r}")

release = (workflow_dir / "release.yml").read_text()
if "workflow_dispatch:" in release:
    for required in [
        "tag_name:",
        "required: true",
        "EVENT_REF: ${{ github.ref }}",
        'tag_ref="refs/tags/${tag}"',
        '[[ "$EVENT_REF" == "$tag_ref" ]]',
        'dispatch with --ref ${tag}',
        'echo "tag_ref=$tag_ref"',
        "ref: ${{ github.sha }}",
        "RELEASE_TAG_REF: ${{ needs.release-meta.outputs.tag_ref }}",
        'test "$(git rev-parse HEAD)" = "$GITHUB_SHA"',
    ]:
        if required not in release:
            errors.append(
                "release.yml: manual recovery must resolve an explicit immutable tag ref; "
                f"missing {required!r}"
            )
preflight = release.find("preflight:")
build = release.find("build:")
if preflight < 0 or build < preflight or "needs: [release-meta, preflight]" not in release:
    errors.append("release.yml: build/publish jobs must depend on complete preflight")
# Platform-specific release tests must run on native hosted runners. A
# canonical temporary directory on macOS preserves the symlink refusal tests.
for required in [
    "runner: windows-2025",
    "runner: macos-15",
    "Get-FileHash $archive -Algorithm SHA256",
    "cargo build --release --locked --target x86_64-pc-windows-msvc",
    'TMPDIR="$(cd "$test_tmp" && pwd -P)"',
    "cargo test --workspace --all-features --locked",
    "file target/aarch64-apple-darwin/release/rapprise",
    "lipo target/aarch64-apple-darwin/release/rapprise -verify_arch arm64",
]:
    if required not in release:
        errors.append(f"release.yml: missing native build/test marker {required!r}")
if "cargo xwin" in release or "self-hosted" in release:
    errors.append("release.yml: native release builds must use GitHub-hosted platform runners")
if release.find("file target/aarch64-apple-darwin/release/rapprise") >= release.find("lipo target/aarch64-apple-darwin/release/rapprise -verify_arch arm64"):
    errors.append("release.yml: inspect Mach-O type before running lipo")

recipe = Path("config/Dockerfile").read_text()
if recipe.count("apt-get dist-upgrade -y --no-install-recommends") != 2:
    errors.append("config/Dockerfile: both builder and runtime must apply available package updates")

if "NODE_AUTH_TOKEN" in release or "NPM_TOKEN" in release:
    errors.append("release.yml: npm publication must use trusted publishing, not a long-lived token")
for required in [
    "dinglebear-ai/workflows/.github/workflows/npm-trusted-publish.yml@2b3ffb0e3d961eb38b4a4299afdeeebbdda56b93",
    "expected-version: ${{ needs.release-meta.outputs.version }}",
    "working-directory: packages/apprise-rmcp",
    'install-command: "true"',
    "verify-command: npm test && npm run check",
]:
    if required not in release:
        errors.append(f"release.yml: missing trusted npm publisher marker {required!r}")
if "npm publish --provenance" in release:
    errors.append("release.yml: direct npm publishing must remain in the approved reusable workflow")
if 'gh release upload "$RELEASE_TAG" dist/release-assets/* --clobber' not in release:
    errors.append("release.yml: release recovery must upload verified assets without mutating release metadata")
if "softprops/action-gh-release@" in release:
    errors.append("release.yml: release recovery must not use an action that updates existing release metadata")
top_level_permissions = release.split("\nenv:", 1)[0]
if "permissions:\n  contents: read\n  id-token: write" not in top_level_permissions:
    errors.append("release.yml: trusted npm publishing requires top-level id-token: write")

audit = Path(".cargo/audit.toml").read_text()
expiry = re.search(r"expires (\d{4}-\d{2}-\d{2})", audit)
if "RUSTSEC-2023-0071" in audit and (not expiry or datetime.date.today() >= datetime.date.fromisoformat(expiry.group(1))):
    errors.append(".cargo/audit.toml: RSA advisory exception is missing an active expiry")
inventory = Path("docs/INVENTORY.md").read_text()
if expiry and f"expires on {expiry.group(1)}" not in inventory:
    errors.append("docs/INVENTORY.md: advisory expiry must match .cargo/audit.toml")

for installer in [Path("install.sh"), Path("scripts/install.sh"), Path("packages/apprise-rmcp/scripts/install.js")]:
    text = installer.read_text()
    for marker in ["sha256", "timeout", "redirect"]:
        if marker.lower() not in text.lower():
            errors.append(f"{installer}: missing installer trust marker {marker}")
    for marker in ["attestation", "signer-workflow", "source-ref"]:
        if marker not in text:
            errors.append(f"{installer}: missing provenance policy marker {marker}")

if errors:
    raise SystemExit("\n".join(f"ERROR: {error}" for error in errors))
print("CI supply-chain policy checks passed")
PY
