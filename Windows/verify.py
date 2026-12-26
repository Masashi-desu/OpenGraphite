#!/usr/bin/env python3
"""Exercise a packaged Windows build. Only --desktop starts WebView2."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

from verify_package import check, check_pe, verify

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ROOT / "Scripts"
PYTHON = [sys.executable, "-B"]
sys.path.insert(0, str(SCRIPTS))
from verify_workspace import test_workspace


def run(*cmd, env, log=None, timeout=240):
    print(">", " ".join(map(str, cmd)), flush=True)
    result = subprocess.run(cmd, env=env, cwd=ROOT, stdout=subprocess.PIPE if log else None, timeout=timeout)
    if log:
        log.write_bytes(result.stdout)
        print(result.stdout.decode("utf8", "replace"), end="", flush=True)
    result.check_returncode()


def desktop(args, env, state, cli):
    host = args.tools / "og-host-tests.exe"
    check_pe(host, False, True)
    check((args.tools / "WebView2Loader.dll").read_bytes() == (args.package / "WebView2Loader.dll").read_bytes(),
          "Unmatched desktop test tools")
    options = []
    if args.packs:
        # Use a copy of explicitly selected, already installed Windows packs.
        shutil.copytree(args.packs.resolve(strict=True), state / "Preview")
        packs = json.loads(subprocess.check_output([cli, "engine", "list", "--json"], env=env))["packs"]
        check(len(packs) == 2 and all(p["installed"] for p in packs), "Both Windows engines are required")
        options.append("--engines")
    args.output.mkdir(parents=True, exist_ok=True)
    ui_log = args.output / "desktop.jsonl"
    run(host, args.package, *options, env=env, log=ui_log, timeout=360)
    steps = {json.loads(line)["stage"] for line in ui_log.read_bytes().splitlines()}
    expected = {"ready", "design", "inspector", "system", "baseline", "rebuilt", "isolated",
                "restored", "second-build", "no-overwrite"}
    if args.packs:
        expected.update(f"{key}-selected" for key in ("webkit", "chromium", "system"))
    check(expected <= steps, f"Missed native UI checks: {expected-steps}")
    run(*PYTHON, SCRIPTS / "verify_previews.py", "--cli", cli, "--output", args.output,
        "--jobs", "1", *([] if args.packs else ["--engine", "system"]), env=env, timeout=2400)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--package", type=Path, default=ROOT / "build/Windows")
    parser.add_argument("--tools", type=Path, default=ROOT / "build/WindowsTests")
    parser.add_argument("--output", type=Path, default=ROOT / "build/verification/windows")
    parser.add_argument("--desktop", action="store_true", help="Test in an interactive Windows desktop session")
    parser.add_argument("--packs", type=Path, help="Copy a Preview directory to test both installed engines")
    args = parser.parse_args()
    if sys.platform != "win32":
        parser.error("Run on Windows x64. For offline inspection use verify_package.py.")
    if args.packs and not args.desktop:
        parser.error("--packs requires --desktop")
    args.package, args.tools, args.output = args.package.resolve(), args.tools.resolve(), args.output.resolve()
    cli = args.package / "ogkiln.exe"
    verify(args.package)
    with test_workspace("og-windows-") as temporary:
        state = temporary / "state"
        state.mkdir()
        env = dict(os.environ, OPENGRAPHITE_STATE_HOME=str(state), OPENGRAPHITE_OGKILN=str(cli),
                   PYTHONUTF8="1", PYTHONDONTWRITEBYTECODE="1")
        run("node", "--test", "MCP/OpenGraphite/server.test.mjs", *sorted((ROOT / "Tests/Client").glob("*.test.mjs")), env=env)
        run(*PYTHON, SCRIPTS / "verify_workspace.py", "--cli", cli, "--compare-client", args.package / "Client",
            *(["--screens"] if args.desktop else []), env=env)
        if args.desktop:
            desktop(args, env, state, cli)
        else:
            print("Only CLI, MCP, client and package tests ran. Desktop checks require --desktop.")
    verify(args.package)


if __name__ == "__main__":
    main()
