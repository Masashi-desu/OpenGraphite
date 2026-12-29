#!/usr/bin/env bash
# Compare a fresh export with the last site actually served by GitHub Pages.
set -euo pipefail

site="${1:?Specify the website export directory}"
url="${2:?Specify the GitHub Pages URL}"
[[ -s "${site}/site.sha256" ]] || { echo "Missing website manifest" >&2; exit 1; }

published="$(mktemp)"
trap 'rm -f "$published"' EXIT
status="$(curl --silent --show-error --location --proto '=https' \
  --retry 3 --max-time 30 --max-filesize 1048576 --output "$published" \
  --write-out '%{http_code}' \
  "${url%/}/site.sha256?run=${GITHUB_RUN_ID:-local}-${GITHUB_RUN_ATTEMPT:-1}")"

case "$status" in
  200)
    if cmp -s "${site}/site.sha256" "$published"; then
      echo "Published site is up to date." >&2
      echo "changed=false"
      exit 0
    fi
    echo "Public files have changed." >&2
    ;;
  404) echo "No published manifest yet." >&2 ;;
  *) echo "Cannot compare the published site (HTTP $status)." >&2; exit 1 ;;
esac
echo "changed=true"
