#!/usr/bin/env python3
"""Exercise the shipping CLI, editable client and MCP process on macOS or Windows."""
import argparse
from math import ceil, floor
from contextlib import contextmanager
from hashlib import sha256
import json
from pathlib import Path
import os
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / ("build/Windows/ogkiln.exe" if os.name == "nt" else "Core/target/release/ogkiln")
DESIGN = ROOT / "AppUI/OpenGraphiteUI.ogp"
SAMPLE = ROOT / "SampleProject/OpenGraphiteSample.ogp"
MCP = ROOT / "MCP/OpenGraphite/server.mjs"


@contextmanager
def test_workspace(prefix):
    """Give each test run its own state, including the WebView2 profile."""
    with TemporaryDirectory(prefix=prefix) as tmp:
        root = Path(tmp).resolve()
        try:
            yield root
        finally:
            # Chromium may still be releasing files after the last helper exits.
            # Only this run's profile can be removed. Surface persistent errors.
            if os.name == "nt":
                for attempt in range(41):
                    try:
                        shutil.rmtree(root / "state" / "WebView2")
                        break
                    except FileNotFoundError:
                        break
                    except PermissionError:
                        if attempt == 40:
                            raise
                        time.sleep(0.25)


def require(ok, message):
    if not ok:
        raise AssertionError(message)


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def contents(directory):
    return {p.relative_to(directory).as_posix(): digest(p) for p in directory.rglob("*")
            if p.is_file() and p.name != ".DS_Store"}


class Check:
    def __init__(self, args, tmp):
        self.tmp = tmp
        self.cli = args.cli.resolve()
        self.env = dict(os.environ, OPENGRAPHITE_STATE_HOME=str(tmp / "state"),
                        OPENGRAPHITE_OGKILN=str(self.cli), PYTHONDONTWRITEBYTECODE="1")
        self.requests = 0
        self.graphs = 0
        self.nodes = 0

    def run(self, command, ok=True, stdin=None):
        result = subprocess.run([str(item) for item in command], cwd=ROOT, capture_output=True,
                                env=self.env, input=stdin, timeout=120)
        if (result.returncode == 0) != ok:
            raise AssertionError(f'{command} (exit {result.returncode})\n' +
                                 (result.stderr + result.stdout)[:1000].decode("utf8", "replace"))
        return result

    def cli_json(self, command, *options, ok=True):
        self.requests += 1
        proc = self.run([self.cli, *command.split(), *options, "--json"], ok)
        if not proc.stdout and not ok:
            require(proc.returncode in (1, 2, 64) and proc.stderr, "Missing diagnostic")
            return {}
        value = json.loads(proc.stdout)
        if ok:
            require(not value.get("diagnostics"), f'{command} — {value.get("diagnostics")}')
        else:
            require(value.get("diagnostics") and proc.returncode == 1, "Incorrect error exit")
        return value

    def graphs_and_export(self, project, counts):
        require(self.cli_json("validate", project)["valid"], str(project))
        summary = self.cli_json("project inspect", project)
        for group, flag in (("pages", "--page-id"), ("components", "--component-id")):
            entries = summary[group]
            require(len(entries) >= counts[group], f"Incomplete {group} in {project}")
            for entry in entries:
                target = entry["id"]
                cases = [[]]
                if target in ("home", "docs", "tutorial-objects", "tutorial-components-basics",
                              "tutorial-media-icons", "editor"):
                    cases.append([word for px in (640, 680, 760, 900, 960)
                                  for word in ("--active-media", f"(max-width: {px}px)")])
                for media in cases:
                    data = self.cli_json("page graph", project, flag, target, *media)
                    require(data["nodes"] and data["activeMediaQueries"] == media[1::2], target)
                    for node in data["nodes"]:
                        require(node["capabilities"] == sorted(set(node["capabilities"])), node["internalID"])
                        require("cssSourceTrace" in node and "cssResolvedValues" in node, target)
                    self.nodes += len(data["nodes"])
                    self.graphs += 1
                    del node, data
        dest = self.tmp / project.stem
        self.cli_json("build", project, "--output", dest)
        require(any(dest.rglob("*.html")), "Export has no HTML")
        print(f"Verified {project.name} — {self.graphs} graphs and {self.nodes} nodes so far", flush=True)

    def client(self, compare):
        before = contents(DESIGN.parent)
        cmd = [sys.executable, "-B", ROOT / "Scripts/build_client.py", "--cli", self.cli, "--output"]
        first, second = self.tmp / "product", self.tmp / "repeat"
        self.run([*cmd, first])
        self.run([*cmd, second])
        assets = contents(first / "Client")
        require(assets == contents(second / "Client"), "Non-reproducible application assets")
        if compare:
            require(assets == contents(compare.resolve()), "Packaged client differs from a clean build")
        require(contents(first / "Examples/AppUI") == before, "Incomplete design copy")
        for name in ("shell.js", "canvas.js", "check.js"):
            self.run(["node", "--check", first / "Client" / name])
        manifest = json.loads((first / "Client/ui-manifest.json").read_bytes())
        require(all(assets.get(k) == v for k, v in manifest["files"].items()), "Bad resource digest")
        copy = first / "Examples/AppUI"
        css = copy / "public/_components/engine-picker.css"
        saved = css.read_bytes()
        self.cli_json("node style set", copy / DESIGN.name, "--component-id", "engine-picker",
                      "--id", "uienginepicker", "--var", "gap", "--value", "8px")
        require(css.read_bytes() == saved.replace(b"gap: 4px", b"gap: 8px"), "Unexpected picker edit")
        check = [*cmd, second, "--without-examples", "--project", copy / DESIGN.name]
        self.run(check)
        changed = contents(second / "Client")
        modified = {name for name in set(changed) | set(assets) if changed.get(name) != assets.get(name)}
        require(modified == {"_components/engine-picker.css", "ui-manifest.json"}, f"Unexpected changes {modified}")
        # A missing control, an added script or an inaccessible asset cannot replace the last good build.
        picker = copy / "public/_components/engine-picker.html"
        source = picker.read_bytes()
        for invalid in (source.replace(b' id="engine-picker"', b' id="not-present"'),
                        source.replace(b"<span", b"<span onclick='void 0'", 1),
                        source.replace(b"</span>", b'</span><img src="./missing.png">', 1)):
            require(invalid != source, "Invalid fixture is a no-op")
            picker.write_bytes(invalid)
            self.run(check, ok=False)
            require(contents(second / "Client") == changed, "Rejected build replaced a valid client")
        picker.write_bytes(source)
        language = copy / "public/locales/en.json"
        saved_language = language.read_bytes()
        translations = json.loads(saved_language)
        for invalid in ({}, dict(translations, added="Extra"), dict(translations, **{"保存": 1})):
            language.write_bytes(json.dumps(invalid).encode())
            self.run(check, ok=False)
            require(contents(second / "Client") == changed, "Invalid labels replaced the running UI")
        translations["保存"] = "</script><script>throw 1</script>"
        language.write_bytes(json.dumps(translations).encode())
        self.run(check)
        index = (second / "Client/index.html").read_bytes()
        require(b"<script>throw 1" not in index and b"throw 1" in index, "Executable interface label")
        language.write_bytes(saved_language)
        css.write_bytes(saved)
        self.run(check)
        require(contents(second / "Client") == assets and contents(DESIGN.parent) == before, "Restore failed")
        print(f"Reproducible UI — {assets['ui-manifest.json']}", flush=True)


    def mcp(self, commands):
        messages = [{"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {}},
                    {"jsonrpc": "2.0", "method": "notifications/initialized"}]
        for i, (name, args, ok) in enumerate(commands, start=1):
            messages.append({"jsonrpc": "2.0", "id": i, "method": "tools/call",
                             "params": {"name": name, "arguments": args}})
        stream = b"".join((json.dumps(item, ensure_ascii=False) + "\n").encode() for item in messages)
        result = self.run(["node", MCP], stdin=stream)
        responses = [json.loads(row) for row in result.stdout.splitlines()]
        require([r["id"] for r in responses] == list(range(len(commands)+1)), "Lost MCP response")
        require("tools" in responses[0]["result"]["capabilities"], "Missing tools")
        values = []
        for (name, _, ok), reply in zip(commands, responses[1:]):
            require("result" in reply, f"{name} — {reply.get('error')}")
            tool = reply["result"]
            text = tool["content"][0]["text"]
            require(tool["isError"] != ok, f"{name} — {text[:300]}")
            values.append(json.loads(text) if ok else text)
        return values

    def editing(self):
        root = self.tmp / "日本語 + space"
        project = root / "校正.ogp"
        self.cli_json("project create", "--root", root, "--output", project)
        body = ('<main data-og-internal-id="root" data-og-id="art" '
                'style="background:#142032;color:#ffeeaa;height:400px;padding:32px;">'
                '<h1 data-og-internal-id="a" data-og-id="title">原稿</h1><p id="caption">CSS</p></main>')
        flags = (project, "--page-id", "test")
        self.cli_json("project page create", *flags, "--path", "nested/test.html",
                      "--title", "旅行", "--body-html", body)
        manifest = json.loads(project.read_bytes())
        for index, p in enumerate(manifest["chapters"][0]["pages"]):
            p["canvas"].update(x=index * 500, y=-25, width=480, height=320)
        first = manifest["chapters"][0]
        card = next(p for p in first["pages"] if p["id"] == "test")
        ref = f'ogref:node:{first["internalID"]}:{card["internalID"]}:a'
        manifest["chapters"].append({
            "id": "cutout", "internalID": "checkref", "title": "参照", "pages": [],
            "references": [{"internalID": "placed", "referenceID": ref,
                            "x": 25, "y": -12, "width": 410, "height": 200}]
        })
        manifest["userKey"] = {"🌐": 1}
        project.write_bytes(json.dumps(manifest, ensure_ascii=False).encode())
        html = root / "public/nested/test.html"
        css = html.with_suffix(".css")
        html.write_bytes(html.read_text(encoding="utf8").replace("\n", "\r\n").encode())
        css.write_bytes(b"/* retain */\r\n")
        before = contents(root)
        node = self.cli_json("node get", *flags, "--id", "a")["node"]
        ref = node["reference"]
        dry = self.cli_json("node adopt", *flags, "--selector", "#caption")
        require(dry["dryRun"] and not dry["applied"], "Unexpected adoption")
        self.cli_json("node rename", *flags, "--id", "a", "--value", "art", ok=False)
        self.cli_json("node attr set", *flags, "--id", "a", "--name", "style", "--value", "width:5px", ok=False)
        require(contents(root) == before, "Read, proposal or rejection modified a file")
        rejected = self.cli_json("node adopt", *flags, "--selector", "#caption", "--apply", ok=False)
        require(rejected["diagnostics"][0]["code"] == "adoption-apply-requires-snapshot-reference",
                "Adoption must use the exact proposal")
        applied = self.cli_json("node adopt", *flags, "--reference", dry["targetReference"], "--apply")
        require(applied["applied"] and applied["adoptedReferences"], "Unannotated HTML not adopted")
        target = dict(projectPath=str(project), pageID="test", id=ref)
        text = "旅 🎨 e\u0301 <x>&"
        export = self.tmp / "site"
        saved = html.read_bytes()
        read, _, _, edited, _, _ = self.mcp([
            ("get_node", target, True),
            ("set_text_content", dict(target, text=text), True),
            ("set_css_variable", dict(target, variable="width", value="329px"), True),
            ("get_node", target, True),
            ("get_node", dict(target, id="missing"), False),
            ("build_project", dict(projectPath=str(project), outputPath=str(export)), True),
        ])
        current = self.cli_json("node get", *flags, "--id", ref)
        require(read["node"]["textContent"] == "原稿" and current == edited, "CLI and MCP disagree")
        require(current["node"]["textContent"] == text, "Unicode round-trip failed")
        expected = "旅 🎨 e\u0301 &lt;x&gt;&amp;".encode()
        require(html.read_bytes() == saved.replace("原稿".encode(), expected), "Unexpected HTML diff")
        require(css.read_bytes().startswith(b"/* retain */\r\n") and b"329px" in css.read_bytes(),
                "Companion CSS edit missing")
        require(any(expected in file.read_bytes() for file in export.rglob("test.html")), "Stale build")
        after = contents(root)
        for name in (html, css):
            del before[name.relative_to(root).as_posix()], after[name.relative_to(root).as_posix()]
        require(after == before, "Unrelated file changed")
        require(self.cli_json("validate", project)["valid"], "Fixture validation")
        print("CLI and MCP edits, source preservation, static export and rejection checks passed", flush=True)
        return project

    def languages(self, project, screens):
        # Add a binding to a nested page. Inspect with MCP, save with the CLI,
        # then reject the stale MCP write without touching the original text.
        flags = (project, "--page-id", "test")
        key = "lesson.title"
        self.cli_json("node attr set", *flags, "--id", "a", "--name", "data-i18n-key", "--value", key)
        target = dict(projectPath=str(project), pageID="test")
        _, inspected = self.mcp([
            ("recommend_i18n", dict(target, locales="ja,eng"), True),
            ("inspect_i18n", dict(target, key=key), True)
        ])
        resources = {entry["locale"]: entry for entry in inspected["resources"]}
        old = resources["eng"]
        require(old["editable"] and old["value"] == resources["ja"]["value"], "Missing translation")
        value = '<span style="display:block;width:173px">Tea &amp; Coffee</span>'
        self.cli_json("i18n resource set", *flags, "--key", key, "--locale", "eng",
                      "--expected", old["expected"], "--value", value)
        saved = contents(project.parent)
        stale = dict(target, key=key, locale="eng", expected=old["expected"], value="")
        _, after = self.mcp([("set_i18n_resource", stale, False), ("inspect_i18n", dict(target, key=key), True)])
        current = next(entry for entry in after["resources"] if entry["locale"] == "eng")
        require(current["value"] == value and current["expected"] != old["expected"], "Stale translation")
        if screens:
            png = self.tmp / "translated.png"
            shot = self.cli_json("screenshot node", *flags, "--id", "a", "--language", "eng",
                                 "--details", "--output", png)
            require(shot["measurement"]["language"] == "eng", "Preview language")
        require(saved == contents(project.parent), "Capture or rejected update changed a file")
        [updated] = self.mcp([("set_i18n_resource", dict(stale, expected=current["expected"]), True)])
        require(updated["updated"] and updated["value"] == "", "Dropped blank translation")
        require(json.loads(Path(resources["ja"]["path"]).read_bytes())[key] == old["value"],
                "Translated the wrong locale")
        print("Verified nested locale JSON, CLI/MCP revision checks and empty translations", flush=True)

    def screens(self, project):
        from verify_previews import read_png
        saved = contents(project.parent)
        packs = self.cli_json("engine list")["packs"]
        require(len(packs) == 2 and not any(p["present"] for p in packs), "Unclean profile")
        out = self.tmp / "MCP.png"
        [page] = self.mcp([("screenshot_page", dict(projectPath=str(project), pageID="test",
                                                     width=480, height=320, outputPath=str(out)), True)])
        require(read_png(out) == (480, 320) and "engine" not in page, "Default screenshot contract")
        for kind, flags in (("page", ["--page-id", "test"]), ("node", ["--page-id", "test", "--id", "a"]),
                            ("canvas", ["--chapter-id", "main"])):
            dest = self.tmp / f"{kind}.png"
            data = self.cli_json("screenshot " + kind, project, *flags, "--details", "--output", dest)
            size = read_png(dest)
            require(data["engine"]["engine"] == "system" and data["kind"] == kind, "Wrong renderer")
            require(size == (data["width"], data["height"]), "PNG mismatch")
            if kind == "canvas":
                require(size == (980, 320) and len(data["pages"]) == 2, "Canvas crop")
            elif kind == "node":
                require(size[0] == 329 and size[1] > 0, "Node CSS width")
                # The crop of a page covers both fractional edges. A reference
                # is laid out at its own origin and uses the measured width/height.
                box = data["measurement"]["selected"][0]["rect"]
                node_bounds = (ceil(box["x"] + box["width"]) - floor(box["x"]),
                               ceil(box["y"] + box["height"]) - floor(box["y"]))
                require(size == node_bounds, f"Node crop {size} does not cover {box}")
                reference_size = (ceil(box["width"]), ceil(box["height"]))
            else:
                require(size == (480, 320), "Page viewport")
        dest = self.tmp / "cutout.png"
        [cutout] = self.mcp([("screenshot_canvas", dict(projectPath=str(project), chapterID="cutout",
                              outputPath=str(dest), engine="system", details=True), True)])
        require(read_png(dest) == reference_size and cutout["engine"]["engine"] == "system",
                f"Unexpected crop {read_png(dest)} for {box} (expected {reference_size}), {cutout.get('engine')}")
        failed_output = self.tmp / "missing.png"
        for pack in packs:
            self.cli_json("screenshot page", project, "--page-id", "test", "--engine", pack["engine"],
                          "--output", failed_output, ok=False)
            require(not failed_output.exists(), "Unavailable engine substituted")
        require(saved == contents(project.parent), "Captures modified sources")
        require(self.cli_json("engine list")["packs"] == packs, "Implicit pack installation")
        print(f"System renderer {data['engine']['name']} {data['engine']['version']} — page, node, canvas", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cli", type=Path, default=CLI)
    parser.add_argument("--compare-client", type=Path)
    parser.add_argument("--screens", action="store_true")
    args = parser.parse_args()
    with test_workspace("OpenGraphite CLI ") as tmp:
        check = Check(args, tmp)
        fixture = check.editing()
        if args.screens:
            check.screens(fixture)
        check.languages(fixture, args.screens)
        check.graphs_and_export(SAMPLE, {"pages": 18, "components": 9})
        check.graphs_and_export(DESIGN, {"pages": 3, "components": 8})
        check.client(args.compare_client)
        print(f"Passed {check.requests} CLI checks")


if __name__ == "__main__":
    main()
