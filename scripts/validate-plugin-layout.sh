#!/usr/bin/env bash
# Validate plugin manifests, MCP config, and skills for this repo.
# The plugin intentionally ships no Claude Code hooks.
set -euo pipefail

plugin_root="${PLUGIN_ROOT:-}"
if [[ -z "${plugin_root}" ]]; then
  plugin_root="$(find plugins -mindepth 1 -maxdepth 1 -type d | sort | head -1)"
fi

[[ -n "${plugin_root}" ]] || { echo "MISSING: plugin root"; exit 1; }
[[ -d "${plugin_root}" ]] || { echo "MISSING: ${plugin_root}"; exit 1; }
command -v jq >/dev/null 2>&1 || { echo "MISSING: jq"; exit 1; }

claude_manifest="${plugin_root}/.claude-plugin/plugin.json"
codex_manifest="${plugin_root}/.codex-plugin/plugin.json"
mcp_json="${plugin_root}/.mcp.json"
skills_dir="${plugin_root}/skills"

for file in "${claude_manifest}" "${codex_manifest}" "${mcp_json}"; do
  [[ -f "${file}" ]] || { echo "MISSING: ${file}"; exit 1; }
  jq empty "${file}"
done

[[ ! -e "${plugin_root}/hooks" ]] || { echo "FORBIDDEN: ${plugin_root}/hooks"; exit 1; }
[[ "$(jq -er 'has("hooks")' "${claude_manifest}")" == "false" ]] || {
  echo "FORBIDDEN: ${claude_manifest} declares hooks"
  exit 1
}

for file in "${claude_manifest}" "${codex_manifest}"; do
  [[ "$(jq -er 'has("version")' "${file}")" == "false" ]] || {
    echo "FORBIDDEN: ${file} contains version"
    exit 1
  }
done

jq -er '.mcpServers | type == "object" and length > 0' "${mcp_json}" >/dev/null
expected="\${CLAUDE_PLUGIN_ROOT}/bin/rapprise"
[[ "$(jq -er '.mcpServers.apprise.command' "${mcp_json}")" == "${expected}" ]] || {
  echo "MISMATCH: ${mcp_json} must launch ${expected}"
  exit 1
}

[[ -d "${skills_dir}" ]] || { echo "MISSING: ${skills_dir}"; exit 1; }
skill_count=0
while IFS= read -r skill_file; do
  skill_count=$((skill_count + 1))
  grep -q '^name:' "${skill_file}" || { echo "MISSING name: ${skill_file}"; exit 1; }
  grep -q '^description:' "${skill_file}" || { echo "MISSING description: ${skill_file}"; exit 1; }
done < <(find "${skills_dir}" -mindepth 2 -maxdepth 2 -name SKILL.md | sort)
(( skill_count > 0 )) || { echo "MISSING: ${skills_dir}/*/SKILL.md"; exit 1; }

# Both portable packages mirror the Labby Agent Plugins 1.0 layout and
# neither depends on a Claude-only environment variable.
for host in claude codex; do
  native="${plugin_root}/${host}"
  jq -e '.["$schema"] == "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json"' "${native}/plugin.json" >/dev/null
  for config in "${native}/mcp.json" "${native}/.mcp.json"; do
    jq -e '.mcpServers.apprise == {"type":"stdio","command":"rapprise","args":["mcp"]}' "$config" >/dev/null
  done
  cmp "${skills_dir}/apprise/SKILL.md" "${native}/skills/apprise/SKILL.md"
done
jq -e '.mcpServers == "./.codex-mcp.json"' "${codex_manifest}" >/dev/null
jq -e '.mcpServers.apprise == {"type":"stdio","command":"rapprise","args":["mcp"]}' "${plugin_root}/.codex-mcp.json" >/dev/null
cmp "${skills_dir}/apprise/SKILL.md" "${plugin_root}/claude/.claude/skills/apprise/SKILL.md"
cmp "${skills_dir}/apprise/SKILL.md" "${plugin_root}/codex/.agents/skills/apprise/SKILL.md"

echo "OK"
