#!/usr/bin/env bash
# Claude Code skill'lari, shadcn MCP va VS Code tavsiyalarini o'rniga qo'yadi (bir marta ishga tushiring).
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p .claude .vscode
cp -r claude-setup/skills .claude/
cp claude-setup/mcp.json .mcp.json
cp claude-setup/vscode-extensions.json .vscode/extensions.json
rm -rf claude-setup setup-claude.sh
echo "Tayyor: .claude/skills ($(ls .claude/skills | tr '\n' ' ')), .mcp.json, .vscode/extensions.json"
