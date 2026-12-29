#!/usr/bin/env zsh
# Local product gate. With OG_TEST_PREVIEW set, exercise both verified engines
# from a private copy. The default gate has no browser download or pack dependency.
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="$ROOT_DIR/Core/target"
source "$ROOT_DIR/Scripts/open_graphite_process.sh"

if [[ "$(open_graphite_process_count)" != "0" ]]; then
  echo "==> stop running OpenGraphite before tests"
  stop_running_open_graphite
fi

state="$(mktemp -d -t OpenGraphiteQuality)"
trap 'rm -rf -- "$state"' EXIT
export OPENGRAPHITE_STATE_HOME="$state"
if [[ -n "${OG_TEST_PREVIEW:-}" ]]; then
  [[ -d "$OG_TEST_PREVIEW" ]] || { echo "OG_TEST_PREVIEW must be a Preview directory" >&2; exit 1; }
  /usr/bin/ditto "$OG_TEST_PREVIEW" "$state/Preview"
  export TEST_RUNNER_OG_TEST_PREVIEW="$state/Preview"
else
  unset TEST_RUNNER_OG_TEST_PREVIEW
fi

echo "==> Rust editing, storage, preview and C ABI"
workspace=(--manifest-path Core/Cargo.toml --locked --workspace)
cargo fmt --manifest-path Core/Cargo.toml --all -- --check
cargo clippy "${workspace[@]}" --all-targets -- -D warnings
cargo test "${workspace[@]}"
if [[ -n "${OG_TEST_PREVIEW:-}" ]]; then
  cargo test --manifest-path Core/Cargo.toml --locked -p og-preview --test engines -- --ignored --test-threads=1
fi

echo "==> xcodegen generate"
xcodegen generate

derived="$ROOT_DIR/build/QualityGate"
products="$derived/Build/Products/Debug"
xcode_arguments=(-project OpenGraphite.xcodeproj -configuration Debug -destination "platform=macOS,arch=$(uname -m)"
  -derivedDataPath "$derived" CODE_SIGNING_ALLOWED=NO ONLY_ACTIVE_ARCH=YES)
echo "==> xcodebuild test"
xcodebuild "${xcode_arguments[@]}" -scheme OpenGraphite test

echo "==> xcodebuild build ogkiln"
xcodebuild "${xcode_arguments[@]}" -scheme ogkiln build

export OPENGRAPHITE_OGKILN="$products/ogkiln"
for file in SampleProject/OpenGraphiteSample.ogp AppUI/OpenGraphiteUI.ogp; do
  echo "==> ogkiln validate $file (no warnings or errors)"
  "$OPENGRAPHITE_OGKILN" validate "$file" --json | jq -er '
    if .valid == true and .diagnostics == [] then
      "Validation passed (0 diagnostics)"
    else
      error("Validation failed\n" + ([.diagnostics[] |
        "[\(.severity)] \(.code) \(.path // "") \(.message)"
      ] | join("\n")))
    end
  '
done
echo "==> validate tutorial synchronization"
./Scripts/validate_tutorial_sync.sh

echo "==> GitHub Pages and app release policy"
python3 -B -m unittest discover -s Tests/Release

echo "==> MCP and client behavior"
node --test MCP/OpenGraphite/server.test.mjs Tests/Client/*.test.mjs

echo "==> CLI, MCP, native screenshots and reproducible product UI"
python3 -B Scripts/verify_workspace.py --cli "$OPENGRAPHITE_OGKILN" --screens \
  --compare-client "$products/OpenGraphite.app/Contents/Resources/Client"
echo "==> OpenGraphite quality gate passed"
