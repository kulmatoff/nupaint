#!/usr/bin/env bash
# Use the same optimized export and startup check as the release workflow.
set -euo pipefail
cd "$(dirname "$0")"
exec python3 package.py
