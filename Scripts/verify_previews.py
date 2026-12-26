#!/usr/bin/env python3
"""Exercise the actual OS capture helper and the optional engines on every lesson."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
import math
from pathlib import Path
import platform
import re
import struct
import subprocess
import sys
from time import monotonic
import zlib

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ("system", "webkit", "chromium")
WIDTHS = (1180, 720)
WINDOWS = sys.platform == "win32"
HOST = "windows" if WINDOWS else "macos"
DEFAULT_CLI = ROOT / ("build/Windows/ogkiln.exe" if WINDOWS else "Core/target/release/ogkiln")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def sources(project):
    """Cover linked masters, fonts, images and runtime, including file additions."""
    root = project.parent / json.loads(project.read_bytes()).get("repositoryRoot", ".")
    files = [project]
    for subdir in ("public", "CSS"):
        files.extend(p for p in (root / subdir).rglob("*") if p.is_file() and not p.name.startswith("."))
    return {p.relative_to(root.resolve()).as_posix(): digest(p) for p in (v.resolve() for v in files)}


def read_png(path):
    """Check chunks and actual compressed pixels, not just the file extension."""
    data = path.read_bytes()
    require(data.startswith(b"\x89PNG\r\n\x1a\n"), "Invalid PNG")
    offset = 8
    compressed = bytearray()
    size = None
    while offset < len(data):
        length, tag = struct.unpack_from(">I4s", data, offset)
        end = offset + 8 + length
        require(zlib.crc32(data[offset+4:end]) == struct.unpack_from(">I", data, end)[0], "PNG CRC")
        if tag == b"IHDR":
            size = struct.unpack_from(">II", data, offset + 8)
        if tag == b"IDAT":
            compressed.extend(data[offset+8:end])
        offset = end + 4
        if tag == b"IEND":
            break
    require(size and tag == b"IEND" and offset == len(data), "Truncated PNG")
    raw = zlib.decompress(compressed)
    require(len(raw) >= size[0] * size[1] and len(compressed) > size[0] * size[1] // 200,
            "Unexpectedly empty image")
    return size


def verify(data, engine, card, width, image):
    actual = data["engine"]
    measurement = data["measurement"]
    viewport = measurement["viewport"]
    require(data["pageID"] == card["id"] and measurement["card"] == card["internalID"], "Wrong placement")
    require(actual["engine"] == engine and actual["version"], "Engine identity mismatch")
    if engine == "system":
        require(actual["name"] == ("WebView2" if WINDOWS else "WKWebView"), "Not the OS renderer")
    else:
        require(actual["driver"] and actual["build"], "Missing engine build")
    require(re.fullmatch("[0-9a-f]{64}", measurement["revision"]), "Missing document revision")
    require(viewport["width"] == width and viewport["height"] == card["canvas"]["height"], "Wrong viewport")
    require(read_png(image) == (data["width"], data["height"]), "PNG size mismatch")
    require(data["width"] == width and data["height"] >= viewport["height"], "Horizontal overflow or truncated page")
    require(data["height"] >= measurement["size"]["height"] - 1, "Incomplete full-page capture")
    nodes = measurement["nodes"]
    require(len(nodes) >= 10, "Missing document measurements")
    for node in nodes:
        rect = node["rect"]
        require(all(math.isfinite(rect[k]) for k in ("x", "y", "width", "height")), "Invalid geometry")
    # Check authored boxes on every lesson, even if screenshots are valid PNGs.
    # Absolute-layout and animation exercises deliberately overlap siblings.
    authored = {n["path"]: n for n in nodes if n["id"] and n["rect"]["width"] and n["rect"]["height"]}
    siblings = {}
    for path, node in authored.items():
        parent_path = path.rpartition(" > ")[0]
        parent = authored.get(parent_path)
        child = node["rect"]
        if parent:
            box = parent["rect"]
            for axis, length in (("x", "width"), ("y", "height")):
                require(box[axis] - 1 <= child[axis] and
                        child[axis] + child[length] <= box[axis] + box[length] + 1,
                        f'{node["name"]} outside {parent["name"]}')
        if card["id"] == "tutorial-absolute-layout":
            continue
        for sibling in siblings.setdefault(parent_path, []):
            if card["id"] == "tutorial-motion" and {sibling["name"], node["name"]} == {"motion-object", "motion-track"}:
                continue
            other = sibling["rect"]
            overlap = all(min(child[a] + child[d], other[a] + other[d]) - max(child[a], other[a]) > 1
                          for a, d in (("x", "width"), ("y", "height")))
            require(not overlap, f'{node["name"]} overlaps {sibling["name"]}')
        siblings[parent_path].append(node)
    if card["id"] == "tutorial-preview-engines":
        require(not any(n["name"] == "result" for n in nodes), "Content of closed details is selectable")
        visible = {n["name"] for n in nodes if n["rect"]["width"] and n["rect"]["height"]}
        require(("narrow" if width == 720 else "wide") in visible, "Wrong responsive sample")
        require(any("tutorial-design-opengraphite.html" in link["path"] for link in measurement["links"]), "Broken lesson link")
    if card["id"] == "tutorial-design-opengraphite":
        require(any(n["id"] == "designvalues12" for n in nodes), "Missing self-design exercise")
    require(not data["diagnostics"], str(data["diagnostics"][:3]))


def capture(cli, project, out, engine, card, width):
    start = monotonic()
    name = f'{engine}/{card["id"]}-{width}'
    png = out / (name + ".png")
    png.parent.mkdir(parents=True, exist_ok=True)
    row = {"case": name, "ok": False}
    try:
        command = [str(cli), "screenshot", "page", str(project), "--page-id", card["id"],
                   "--engine", engine, "--width", str(width), "--height", str(card["canvas"]["height"]),
                   "--output", str(png), "--full-page", "--details", "--json"]
        result = subprocess.run(command, cwd=ROOT, capture_output=True, timeout=80)
        if result.returncode:
            raise ValueError((result.stderr or result.stdout).decode("utf-8", "replace")[:800])
        data = json.loads(result.stdout)
        # Retain useful measurements without recording the user's directory.
        details = {k: v for k, v in data.items() if k not in ("pageURL", "outputPath")}
        png.with_suffix(".json").write_text(json.dumps(details, ensure_ascii=False), encoding="utf-8")
        metrics = data["measurement"]
        row.update(engine=data["engine"], revision=metrics["revision"], viewport=metrics["viewport"],
                   document=metrics["size"], nodes=len(metrics["nodes"]), links=len(metrics["links"]),
                   activeMedia=metrics["media"], sha256=digest(png))
        verify(data, engine, card, width, png)
        row["ok"] = True
    except (OSError, subprocess.SubprocessError, ValueError, TypeError, KeyError, struct.error, zlib.error) as error:
        row["error"] = str(error)
    row["seconds"] = round(monotonic() - start, 3)
    print("ok" if row["ok"] else "FAIL", name, row.get("error", ""), flush=True)
    return row


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=DEFAULT_CLI)
    parser.add_argument("--project", type=Path, default=ROOT / "SampleProject/OpenGraphiteSample.ogp")
    parser.add_argument("--output", type=Path, default=ROOT / "build/verification" / HOST)
    parser.add_argument("--engine", choices=ENGINES, action="append", help="Repeatable. Default tests all three.")
    parser.add_argument("--jobs", type=int, choices=(1, 2, 3), default=2)
    args = parser.parse_args()
    cli, project, out = args.cli.resolve(), args.project.resolve(), args.output.resolve()
    require(sys.platform in ("darwin", "win32"), "A supported desktop host is required")
    require(cli.is_file(), f"Missing CLI: {cli}")
    before = sources(project)
    chapters = json.loads(project.read_bytes())["chapters"]
    pages = next(g["pages"] for g in chapters if g["id"] == "tutorials")
    require(len(set(p["path"] for p in pages)) == len(pages) >= 12, "Incomplete tutorial set")
    engines = list(dict.fromkeys(args.engine or ENGINES))
    cases = [(engine, card, width) for engine in engines for card in pages for width in WIDTHS]
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        rows = list(pool.map(lambda case: capture(cli, project, out, *case), cases))
    after = sources(project)
    changed = sorted(path for path in set(before) | set(after) if before.get(path) != after.get(path))
    passed = sum(row["ok"] for row in rows)
    summary = {"host": platform.platform(), "arch": platform.machine(), "expected": len(rows), "passed": passed,
               "sources": sha256(json.dumps(before, sort_keys=True).encode()).hexdigest(),
               "changed": changed, "results": rows}
    out.mkdir(parents=True, exist_ok=True)
    (out / "results.json").write_text(json.dumps(summary, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    print(f"{HOST}: {passed}/{len(rows)}, changed sources: {changed}", flush=True)
    return 0 if passed == len(rows) and not changed else 1


if __name__ == "__main__":
    sys.exit(main())
