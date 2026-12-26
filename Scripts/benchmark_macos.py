#!/usr/bin/env python3
"""Measure the real Release host with a private project per test process."""
import argparse
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[1]
PAGES = (1, 2, 10)


def run(command, log, env):
    with log.open("wb") as stream:
        process = subprocess.run(command, stdout=stream, stderr=subprocess.STDOUT, env=env, cwd=ROOT)
    if process.returncode:
        print(log.read_text(errors="replace")[-2600:], file=sys.stderr)
        raise SystemExit(f"Failed ({process.returncode}) — {log}")


def summarize(rows):
    def median(values):
        return round(statistics.median(values), 3)
    result = {}
    for count in PAGES:
        selected = [r for r in rows if r["pages"] == count]
        if not selected:
            continue
        case = result[count] = {"trials": len(selected)}
        case["medianMs"] = {k: median(r["timesMs"][k] for r in selected) for k in selected[0]["timesMs"]}
        for key in ("pan", "flowPan"):
            values = sorted(t for r in selected for t in r[key])
            case[key] = {"medianMs": median(values), "p95Ms": round(values[(len(values) * 95 - 1) // 100], 3)}
        memory = {}
        for stage in selected[0]["memoryKiB"]:
            points = [r["memoryKiB"][stage] for r in selected]
            sizes = {k: median(point[k] for point in points) for k in points[0]}
            sizes["sumRSS"] = median(p["app"] + p["children"] + p["webKit"] for p in points)
            memory[stage] = sizes
        case["medianKiB"] = memory
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repeat", type=int, default=3)
    parser.add_argument("--pages", choices=PAGES, type=int, nargs="+", default=PAGES)
    parser.add_argument("--packs", type=Path, help="Copy installed Preview/ into each test profile. No download.")
    parser.add_argument("--output", type=Path, default=ROOT / "build/verification/performance")
    parser.add_argument("--derived-data", type=Path, default=ROOT / "build/Performance")
    args = parser.parse_args()
    if sys.platform != "darwin" or args.repeat < 1:
        parser.error("Run on macOS, with at least one trial")
    env = os.environ.copy()
    for name in ("OG_TEST_PREVIEW", "OG_PERF_PAGES", "OG_SCREENSHOTS", "OG_SOURCE_ROOT"):
        env.pop(name, None)
        env.pop("TEST_RUNNER_" + name, None)
    if args.packs:
        if not args.packs.is_dir():
            parser.error("The Preview directory does not exist")
        env["TEST_RUNNER_OG_TEST_PREVIEW"] = str(args.packs.resolve())
    out = args.output.resolve()
    out.mkdir(parents=True, exist_ok=True)
    command = ["xcodebuild", "-project", "OpenGraphite.xcodeproj", "-scheme", "OpenGraphite",
               "-configuration", "Release", "-destination", "platform=macOS",
               "-derivedDataPath", str(args.derived_data.resolve()), "CODE_SIGNING_ALLOWED=NO",
               "ENABLE_TESTABILITY=YES", "ONLY_ACTIVE_ARCH=YES"]
    run(["xcodegen", "generate"], out / "generate.log", env)
    run([*command, "build-for-testing"], out / "build.log", env)
    rows = []
    for trial in range(1, args.repeat + 1):
        for pages in args.pages:
            env["TEST_RUNNER_OG_PERF_PAGES"] = str(pages)
            log = out / f"case-{pages}-{trial}.log"
            run([*command, "-only-testing:OpenGraphiteTests/EditorTests/performance()", "test-without-building"], log, env)
            records = [json.loads(line.split("OG_PERF ", 1)[1]) for line in log.read_text(errors="replace").splitlines()
                       if "OG_PERF {" in line]
            if len(records) != 1 or records[0]["pages"] != pages:
                raise SystemExit(f"Missing or ambiguous measurement — {log}")
            row = records[0]
            if bool(args.packs) != ("chromiumFirst" in row["timesMs"]):
                raise SystemExit(f"Incorrect engine set — {log}")
            rows.append(row)
            print(f"Trial {trial}, {pages} pages", {k: round(v, 1) for k, v in row["timesMs"].items()}, flush=True)
            report = {"host": platform.platform(), "utc": datetime.now(timezone.utc).isoformat(),
                      "processor": platform.machine(), "release": True, "optional": bool(args.packs),
                      "summary": summarize(rows), "samples": rows}
            (out / "results.json").write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
