#!/usr/bin/env bash
# Pre-commit hook: run lint checks before allowing a commit.
# Install: cp scripts/pre-commit.sh .git/hooks/pre-commit && chmod +x .git/hooks/pre-commit

set -euo pipefail

echo "Running pre-commit checks..."

# Rust clippy
echo "--- cargo clippy ---"
cargo clippy --workspace -- -D warnings

# Go vet
echo "--- go vet ---"
(cd control-plane && go vet ./...)

# Basic file-size guard (warn on files > 500 KB)
echo "--- file size check ---"
changed_files=$(git diff --cached --name-only --diff-filter=ACM)
big_files=""
for f in $changed_files; do
  if [ -f "$f" ]; then
    size=$(wc -c < "$f" 2>/dev/null || echo 0)
    if [ "$size" -gt 512000 ]; then
      big_files="$big_files $f (${size} bytes)"
    fi
  fi
done
if [ -n "$big_files" ]; then
  echo "WARNING: Large files detected:$big_files"
fi

echo "Pre-commit checks passed."
