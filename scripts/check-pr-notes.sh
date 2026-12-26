#!/bin/sh
# A user-facing PR (feat, fix or perf) must carry its release note:
# notes/<PR number>.en.md and notes/<PR number>.tr.md, a sentence or two for
# people using Yaltri (see CONTRIBUTING.md, "Release notes for users").
# Usage: scripts/check-pr-notes.sh "<title>" <PR number>   (run from the repo root)
title="$1"
pr="$2"

if ! printf '%s' "$title" | grep -Eq '^(feat|fix|perf)(\([a-z0-9._/-]+\))?!?: '; then
  exit 0
fi

status=0
for lang in en tr; do
  file="notes/$pr.$lang.md"
  if [ ! -s "$file" ] || ! grep -q '[^[:space:]]' "$file"; then
    echo "✗ $file is missing or empty"
    status=1
  fi
done
if [ $status -ne 0 ]; then
  echo "  \"$title\" changes what users see: add notes/$pr.en.md and notes/$pr.tr.md"
fi
exit $status
