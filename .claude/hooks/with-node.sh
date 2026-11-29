#!/usr/bin/env sh
# with-node.sh — run a .mjs hook with node from PATH (sh wrapper so the
# command works from the hook runner's default shell).
exec node "$1"
