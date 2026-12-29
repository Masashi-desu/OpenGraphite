#!/usr/bin/env python3
"""Exercise the shipping CLI, editable client and MCP process on macOS or Windows."""
import argparse
from math import ceil, floor
from contextlib import contextmanager
from hashlib import sha256
from html.parser import HTMLParser
import json
from pathlib import Path
import os
import shlex
import shutil
import subprocess
import sys
from tempfile import TemporaryDirectory
import time
from urllib.parse import unquote, urlsplit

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


class ExportedPage(HTMLParser):
    """Read ordinary HTML and declarative shadow templates without executing page scripts."""
    def __init__(self, path):
        super().__init__()
        self.ids = set()
        self.links = set()
        self.keys = set()
        self.examples = {}
        self.language = None
        self.source = path.read_text(encoding="utf8")
        self.feed(self.source)
        self.close()

    def handle_starttag(self, tag, attrs):
        require(tag != "og-instance", "Unexpanded component in static output")
        if tag == "code":
            self.language = dict(attrs).get("data-language")
            if self.language:
                self.examples.setdefault(self.language, []).append("")
        for key, value in attrs:
            if key == "id":
                self.ids.add(value)
            elif key == "data-i18n-key":
                self.keys.add(value)
            elif key in ("src", "href", "poster") and value:
                self.links.add(value)

    def handle_data(self, data):
        if self.language:
            self.examples[self.language][-1] += data

    def handle_endtag(self, tag):
        if tag == "code":
            self.language = None


def verify_export(dest, pages, *, website=False):
    # Given the expected pages, language variants share a single output path.
    # When reading the export, resolve URLs relative to each page, including fragment-only links.
    documents = {path.relative_to(dest).as_posix(): ExportedPage(path) for path in dest.rglob("*.html")}
    require(pages == documents.keys(), f"Unexpected site files: {pages ^ documents.keys()}")
    for name, page in documents.items():
        for href in page.links:
            url = urlsplit(href)
            if url.scheme or url.netloc:
                continue
            path = dest / name
            if url.path:
                path = ((dest if url.path.startswith("/") else path.parent) / unquote(url.path.lstrip("/"))).resolve()
            # Then every local link is deployable, including direct links to reference entries.
            require(path.is_relative_to(dest) and path.is_file(), f"Broken link: {name} → {href}")
            target = path.relative_to(dest).as_posix()
            if url.fragment and target in documents:
                require(unquote(url.fragment) in documents[target].ids, f"Missing anchor: {name} → {href}")
    keys = set().union(*(page.keys for page in documents.values()))
    for locale in ("ja", "eng"):
        resource = json.loads((dest / "locales" / f"{locale}.json").read_bytes())
        missing = keys - resource.keys()
        require(not missing, f"Missing {locale} resources: {missing}")
        if website:
            require(resource.keys() == keys, f"Unused website translations: {resource.keys() - keys}")
    print(f"Verified {dest.name} — {len(pages)} HTML files and {len(keys)} translation keys", flush=True)
    return documents


class Check:
    def __init__(self, args, tmp):
        self.tmp = tmp
        self.cli = args.cli.resolve()
        self.screens_enabled = args.screens
        self.env = dict(os.environ, OPENGRAPHITE_STATE_HOME=str(tmp / "state"),
                        OPENGRAPHITE_OGKILN=str(self.cli), PYTHONDONTWRITEBYTECODE="1")
        self.requests = 0
        self.graphs = 0
        self.nodes = 0

    def run(self, command, ok=True, stdin=None, cwd=ROOT):
        result = subprocess.run([str(item) for item in command], cwd=cwd, capture_output=True,
                                env=self.env, input=stdin, timeout=120)
        if (result.returncode == 0) != ok:
            raise AssertionError(f'{command} (exit {result.returncode})\n' +
                                 (result.stderr + result.stdout)[:1000].decode("utf8", "replace"))
        return result

    def cli_json(self, command, *options, ok=True, cwd=ROOT):
        self.requests += 1
        proc = self.run([self.cli, *command.split(), *options, "--json"], ok, cwd=cwd)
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
        if project == SAMPLE:
            verify_export(dest, {entry["path"] for entry in summary["pages"]})
            self.website_export(summary)
        print(f"Verified {project.name} — {self.graphs} graphs and {self.nodes} nodes so far", flush=True)

    def website_export(self, summary):
        # Given the editable sample, both kinds of tutorial must stay in the app.
        lessons = {e["path"] for e in summary["pages"] if e["chapterID"] == "tutorials"}
        components = {e["path"] for e in summary["components"] if e["collectionID"] == "tutorials"}
        require(len(lessons) >= 12 and len(components) >= 3, "Missing in-app tutorials")
        # When exporting the same snapshot used by the local server.
        dest = self.tmp / "website"
        self.run(["node", ROOT / "Scripts/pages.mjs", "--output", dest])
        # Then all website links resolve without the lessons, their CSS or their translations.
        pages = verify_export(dest, {"index.html", "downloads.html", "docs.html"}, website=True)
        files = contents(dest)
        files.pop("site.sha256")
        manifest = "".join(f"{files[path]}  {path}\n" for path in sorted(files))
        require((dest / "site.sha256").read_bytes() == manifest.encode("utf-8"),
                "GitHub Pages manifest must match the complete public export")
        for name in lessons | components:
            require(not (dest / name).with_suffix(".css").exists(), f"Published lesson CSS: {name}")
        # An older full export must never be silently reused for publication.
        self.run(["node", ROOT / "Scripts/pages.mjs", "--output", self.tmp / SAMPLE.stem], ok=False)
        self.reference_examples(pages["docs.html"].examples)

    def reference_examples(self, examples):
        # Given the published snippets and an empty folder, no sample project is available.
        root = self.tmp / "reference"
        root.mkdir()
        project = root / "Site.ogp"
        public = root / "public"
        commands = [shlex.split(line) for block in examples["bash"] for line in block.splitlines() if line]
        commands.remove(["node", "MCP/OpenGraphite/server.mjs"])  # Started by self.mcp below.

        def example(name, *args, capture=False):
            # Only execute known CLI arguments. Never pass published text to a shell.
            expected = ["ogkiln", *name.split(), *args, "--json"]
            require(expected in commands, f"Missing reference example: {expected}")
            commands.remove(expected)
            if not capture or self.screens_enabled:
                return self.cli_json(name, *args, cwd=root)

        # When using the literal filenames and project IDs from the command reference.
        example("project create", "--root", ".", "--output", project.name)
        for name in ("Site.ogp", "public/index.html", "public/index.css", "CSS/OpenGraphite.css"):
            require((root / name).is_file(), f"Missing initial file: {name}")
        example("project page create", project.name, "--page-id", "news", "--path", "news.html",
                "--title", "News")
        require(b">News</h1>" in (public / "news.html").read_bytes() and (public / "news.css").is_file(),
                "Missing generated heading or CSS")
        master, links, instance, source = examples["html"]
        style, = examples["css"]
        about = public / "about.html"
        about.write_bytes(source.encode())
        about.with_suffix(".css").write_bytes(style.encode())
        target = (project.name, "--page-id", "about")
        example("project page add", *target, "--path", about.name)
        require(about.read_bytes() == source.encode(), "Registration changed the existing file")
        pages = example("project inspect", project.name)["pages"]
        require({p["id"] for p in pages} == {"home", "about", "news"}, "Unexpected page IDs")

        # Then an ordinary HTML id, an ephemeral reference and an internal ID are distinguishable.
        home = (project.name, "--page-id", "home")
        node, = example("node query", *home, "--tag", "h1")["nodes"]
        require(node["referenceStability"] == "session" and not node["internalID"]
                and node["attributes"]["id"] == "headline", "Unexpected identity in starter HTML")
        failure = self.cli_json("node get", *home, "--id", "headline", cwd=root, ok=False)
        require(failure["diagnostics"][0]["code"] == "missing-node", "HTML id treated as internal ID")
        self.cli_json("node get", project.name, "--id", node["reference"], cwd=root, ok=False)
        before = contents(root)
        proposal = example("node adopt", *home, "--selector", "#headline", "--scope", "node", "--dry-run")
        require(proposal["targetReference"] and proposal["diff"]["unifiedDiff"] and not proposal["applied"]
                and contents(root) == before, "Adoption preview modified the document or omitted the diff")

        # Given the MCP argument block, substitute only the documented absolute project path.
        query, = examples["json"]
        args = json.loads(query)
        require(args == dict(projectPath="/path/to/Site.ogp", pageID="home", tag="h1"), "MCP query changed")
        args["projectPath"] = str(project)
        found, = self.mcp([("query_nodes", args, True)])
        ref = found["nodes"][0]["reference"]
        require(ref == node["reference"], "CLI and MCP disagree about the target")
        # When editing once and trying to reuse that reference after its source changed.
        args = dict(projectPath=str(project), pageID="home", id=ref)
        inspected, saved, rejected = self.mcp([
            ("get_node", args, True), ("set_text_content", dict(args, text="Welcome"), True),
            ("set_text_content", dict(args, text="Stale"), False)
        ])
        require("edit-text" in inspected["node"]["capabilities"] and saved["updated"]
                and "stale-node-reference" in rejected, "Unexpected MCP session edit")
        # Then the first edit survives, without adopting the element automatically.
        require(b'<h1 id="headline">Welcome</h1>' in (public / "index.html").read_bytes(),
                "Unexpected update to a standard element")
        current = self.cli_json("node query", *home, "--tag", "h1", cwd=root)["nodes"][0]
        self.cli_json("node attr set", *home, "--id", current["reference"], "--name", "data-i18n-key",
                      "--value", "home.title", cwd=root)
        self.cli_json("i18n recommend", *home, "--locales", "ja,en", cwd=root)
        result = example("i18n inspect", *home, "--key", "home.title", "--locales", "ja,en")
        require({r["locale"] for r in result["resources"] if r["editable"]} == {"ja", "en"},
                "Missing locale in the reference example")

        # Given the two authored CSS scopes, edit both using the published arguments.
        heading = (*target, "--id", "title01")
        prop = (*heading, "--var", "font-size", "--value")
        media = ("--active-media", "(max-width: 760px)")
        base = example("node get", *heading)["node"]
        example("node style set", *prop, "32px")
        narrow = example("node get", *heading, *media)["node"]
        example("node style set", *prop, "24px", *media)
        example("node text set", *heading, "--value", "About us")
        require(base["cssResolvedValues"]["font-size"] == "20px" and
                narrow["cssResolvedValues"]["font-size"] == "18px", "Unexpected font-size before editing")
        require(about.with_suffix(".css").read_text() == style.replace("20px", "32px").replace("18px", "24px"),
                "The documented CSS edits affected another scope")
        # When replacing the starter definition with the published master and slot examples.
        component = "_components/status-badge.html"
        example("project component create", project.name, "--component-id", "status-badge",
                "--path", component, "--title", "Status")
        require((public / "OpenGraphite.runtime.js").is_file() and
                (public / component).with_suffix(".css").is_file(), "Missing component resources")
        master_file = public / component
        starter = master_file.read_text(encoding="utf8")
        require("<slot>" in starter, "Missing default slot")
        master_file.write_bytes((starter.split("<body>")[0] + "<body>" + master + "</body></html>").encode())
        index = public / "index.html"
        page = index.read_text(encoding="utf8").replace("</body>", instance + "</body>")
        index.write_bytes(page.replace("</head>", links + "</head>").encode())
        require(example("validate", project.name)["valid"], "Invalid project in the documentation")
        example("screenshot page", *home, "--width", "390", "--height", "844", "--full-page",
                "--output", "home.png", "--details", capture=True)
        if self.screens_enabled:
            from verify_previews import read_png
            require(read_png(root / "home.png")[0] == 390, "Wrong reference screenshot width")
        require(example("build", project.name, "--output", "dist")["built"], "Reference build failed")
        # Then the text and slots survive in the standalone output.
        require(b">About us</h1>" in (root / "dist/about.html").read_bytes(), "Stale text in export")
        status = (root / "dist/index.html").read_bytes()
        require(b'shadowrootmode="open"' in status and b'part="label"' in status and b'Published' in status,
                "The documented slot example did not expand")
        require(not commands, f"Unverified commands in the reference: {commands}")
        print("Verified standalone CLI, MCP, HTML and CSS examples from docs.html", flush=True)

    def lesson_edits(self):
        # Given a disposable copy of the in-app exercises, keep the live project untouched.
        root = self.tmp / "lessons"
        for name in ("SampleProject", "public", "CSS"):
            shutil.copytree(ROOT / name, root / name)
        project = root / SAMPLE.relative_to(ROOT)

        def nodes(page):
            graph = self.cli_json("page graph", project, "--page-id", page)
            return {node["id"]: node for node in graph["nodes"] if node.get("id")}

        def style(page, key, prop, value, *args):
            result = self.cli_json("node style set", project, "--page-id", page, "--id", key,
                                   "--var", prop, "--value", value, *args)
            require(result["updated"], f"Lesson edit had no effect: {page} {key} {prop}")

        # When following the exercises on copies, layouts, icons and locked layers,
        # each change must leave the adjacent comparison example alone.
        page = "tutorial-objects"
        rows = self.cli_json("node query", project, "--page-id", page,
                             "--tag", "article", "--text-contains", "SESSION")["nodes"]
        require([(row["annotationStatus"], row["referenceStability"]) for row in rows] ==
                [("none", "session"), ("partial", "session")], "Unexpected session references")
        frame = "tutobjframedemo"
        self.cli_json("node copy", project, "--page-id", page, "--id", frame, "--target", frame,
                      "--position", "after", "--id-prefix", "second-")
        style(page, frame, "width", "80%")
        cards = nodes(page)
        require([cards[key]["cssResolvedValues"]["width"] for key in ("frame-demo", "second-frame-demo")]
                == ["80%", "100%"], "Lesson 01 changed both copies")

        page = "tutorial-auto-layout"
        style(page, "tutlayvstack02", "gap", "24px")
        media = ("--active-media", "(max-width: 760px)")
        row = self.cli_json("node query", project, "--page-id", page, "--id-contains", "horizontal-card-row",
                            "--capability", "edit-layout")["nodes"]
        require(len(row) == 1 and row[0]["internalID"] == "tutlayhrow0002" and
                row[0]["cssResolvedValues"]["gap"] == "12px", "Lesson 02 changed both gaps")
        narrow = self.cli_json("node get", project, "--id", row[0]["reference"], *media)["node"]
        require(narrow["cssResolvedValues"]["flex-direction"] == "column", "Missing narrow layout")
        css = root / "public/tutorial-auto-layout.css"
        before = css.read_bytes()
        style(page, row[0]["internalID"], "flex-direction", "row", *media)
        after = css.read_bytes()
        start = len(os.path.commonprefix((before, after)))
        require(before[start:].startswith(b"column") and after == before[:start] + b"row" + before[start + 6:],
                "The walkthrough should change only the narrow flex direction")

        page = "tutorial-media-icons"
        for prop, value in (("width", "36px"), ("height", "36px"), ("stroke-width", "1.5")):
            style(page, "tutmedicomove5", prop, value)
        icons = nodes(page)
        for key, size, stroke in (("icon-move", "36px", "1.5"), ("icon-layers", "54px", "1.7")):
            icon = icons[key]
            require(all(icon["cssResolvedValues"][dim] == size for dim in ("width", "height")) and
                    icon["renderingTargets"][0]["resolvedValues"]["stroke-width"] == stroke,
                    f"Unexpected rendering change in lesson 05: {key}")

        page = "tutorial-motion"
        self.cli_json("node attr remove", project, "--page-id", page, "--id", "tutmotlocked06",
                      "--name", "data-og-locked")
        style(page, "tutmotlocked06", "padding", "32px")
        states = nodes(page)
        require([states[key]["cssResolvedValues"]["padding"] for key in ("normal-state-card", "locked-state-card")]
                == ["20px", "32px"], "Lesson 06 changed both cards")
        # Then the project, including duplicated IDs and responsive edits, must still validate.
        require(self.cli_json("validate", project)["valid"], "Invalid project after lesson edits")
        print("Verified in-app exercises and responsive CSS edits", flush=True)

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
        require(self.cli_json("node get", project, "--id", ref)["node"] == node,
                "A complete node reference must identify its placement")
        dry = self.cli_json("node adopt", *flags, "--selector", "#caption")
        require(dry["dryRun"] and not dry["applied"], "Unexpected adoption")
        # Given a real write target, unsupported filters and preview switches must not be ignored.
        for operation, options, rejected in (
            ("node text set", ["--id", "a", "--value", "unwanted", "--dry-run"], "--dry-run"),
            ("node text set", ["--id", "a", "--value", "--dry-run"], "--dry-run"),
            ("node text set", ["--id", "a", "--value"], "--json"),
            ("node text set", ["--id", "a", "--value=unwanted", "--json"], "--json"),
            ("node text set", ["--id", "a", "--id", "b", "--value", "unwanted"], "--id"),
            ("node text set", ["--id", "a", "--value", "unwanted", "--text-file", "missing"], "--text-file"),
            ("node html replace", ["--id", "a", "--html", "<p>text</p>", "--html-file", "missing"], "--html-file"),
            ("node query", ["--selector", "#caption"], "--selector"),
            ("node style set", ["--id", "a", "--var", "gap", "--value", "8px", "--active-meda", "print"], "--active-meda"),
            ("node adopt", ["--reference", dry["targetReference"], "--dry-run", "--apply"], "--dry-run"),
        ):
            # When the CLI parses incompatible arguments, it must reject them before execution.
            result = self.run([self.cli, *operation.split(), *flags, *options, "--json"], ok=False)
            # Then the error names the option and the working copy stays unchanged.
            require(result.returncode == 2 and rejected.encode() in result.stderr, "Missing usage error")
            require(contents(root) == before, "Invalid arguments modified a file")
        self.cli_json("node rename", *flags, "--id", "a", "--value", "art", ok=False)
        self.cli_json("node attr set", *flags, "--id", "a", "--name", "style", "--value", "width:5px", ok=False)
        require(contents(root) == before, "Read, proposal or rejection modified a file")
        rejected = self.cli_json("node adopt", *flags, "--selector", "#caption", "--apply", ok=False)
        require(rejected["diagnostics"][0]["code"] == "adoption-apply-requires-snapshot-reference",
                "Adoption must use the exact proposal")
        applied = self.cli_json("node adopt", *flags, "--reference", dry["targetReference"], "--apply")
        require(applied["applied"] and applied["adoptedReferences"], "Unannotated HTML not adopted")
        # Exercise the MCP selector omission path for real reads and writes.
        target = dict(projectPath=str(project), id=ref)
        text = "旅 🎨 e\u0301 <x>&"
        export = self.tmp / "site"
        saved = html.read_bytes()
        read, _, _, edited, _, _ = self.mcp([
            ("get_node", target, True),
            ("set_text_content", dict(target, text=text), True),
            ("set_css_variable", dict(target, variable="width", value="329px"), True),
            ("get_node", target, True),
            ("get_node", dict(target, pageID="test", id="missing"), False),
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
                # Given a complete reference, when the caller omits the page the crop must match.
                ref = self.cli_json("node get", project, *flags)["node"]["reference"]
                typed = self.tmp / "typed.png"
                self.cli_json("screenshot node", project, "--id", ref, "--output", typed)
                require(read_png(typed) == size, "Typed reference changed the crop")
                # Then an inconsistent placement must fail without overwriting an existing image.
                saved_image = digest(typed)
                self.cli_json("screenshot node", project, "--page-id", "home", "--id", ref,
                              "--output", typed, ok=False)
                require(digest(typed) == saved_image, "Mismatched node reference overwrote an image")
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
        self.responsive_crop()
        self.sample_screens()
        require(self.cli_json("engine list")["packs"] == packs, "Implicit pack installation")
        print(f"System renderer {data['engine']['name']} {data['engine']['version']} — page, node, canvas", flush=True)

    def responsive_crop(self):
        # Given identical swatches in the viewport and across the long document's page boundary.
        root = self.tmp / "crop"
        root.mkdir()
        project = root / "Site.ogp"
        self.cli_json("project create", "--root", root, "--output", project)
        (root / "public/index.html").write_text("""<!doctype html><html><head><style>
            html { scrollbar-width: none }
            body { margin: 0; background: #dadada; min-width: 480px; height: 15000px }
            div { position: absolute; left: 64px; top: 16px; width: 64px; height: 64px;
                  background: #198f66; box-shadow: 0 0 0 6px #198f66 }
            #end { top: 14368px; left: 384px }
            @media (min-width: 400px), (min-height: 400px) { #end { top: 124px } }
        </style></head><body><div data-og-internal-id="base"></div>
        <div data-og-internal-id="end" id="end"></div></body></html>""", encoding="utf8")
        # When capturing both swatches, changing the viewport after measurement would move the second.
        images = []
        for key in ("base", "end"):
            path = root / f"{key}.png"
            shot = self.cli_json("screenshot node", project, "--page-id", "home", "--id", key,
                                 "--width", 320, "--height", 240, "--details", "--output", path)
            require((shot["width"], shot["height"]) == (64, 64), "Responsive crop dimensions")
            images.append(digest(path))
        # Then check the image itself. A crop at stale coordinates still has the correct dimensions.
        require(shot["measurement"]["selected"][0]["rect"]["y"] == 14368, "Wrong viewport during measurement")
        require(images[0] == images[1], "The offscreen crop did not preserve the measured viewport")
        print("Verified responsive node crop across the full-page boundary", flush=True)

    def sample_screens(self):
        # Given three states of one master and a placement targeting its template's title.
        source = ROOT / "public/_components/tutorial-components-states.html"
        original = (digest(SAMPLE), digest(source))
        # When rendering with the native engine, each state has different visible content.
        states = self.cli_json("screenshot page", SAMPLE, "--component-id", "tutorial-components-states",
                               "--details", "--output", self.tmp / "states.png")
        nodes = states["measurement"]["nodes"]
        heights = {node["id"]: node["rect"]["height"] for node in nodes}
        # Then copies render without adding extra editable nodes or changing the master.
        require(heights["tutcmpstaexppl"] > heights["tutcmpstaloadpl"] > heights["tutcmpstacolpl"] > 0,
                "Empty or indistinguishable component placements")
        require(heights.get("tutcmpstatitlepl", 0) >= heights["tutcmpstatitle"] > 0,
                "The title in the master's shadow tree was not rendered in its placement")
        require(sum(n["id"] == "tutcmpstatitle" for n in nodes) == 1, "Placement repeated the master ID")
        require(original == (digest(SAMPLE), digest(source)), "Rendering placements changed the source")
        # Given the responsive header, when capturing a narrow screen the navigation must be collapsed.
        mobile = self.cli_json("screenshot page", SAMPLE, "--page-id", "home", "--width", 390, "--height", 740,
                               "--details", "--output", self.tmp / "mobile.png")
        require(mobile["measurement"]["size"]["width"] == 390, "Horizontal overflow on home page")
        require(not any(n["name"] == "nav-language" and n["rect"]["width"] for n in mobile["measurement"]["nodes"]),
                "Mobile menu captured before responsive layout")
        # Given long commands, each page must keep the code viewport within the article.
        for page in ("docs", "downloads"):
            # When rendering the editable source at phone width.
            shot = self.cli_json("screenshot page", SAMPLE, "--page-id", page, "--width", 390, "--height", 844,
                                 "--details", "--output", self.tmp / f"{page}-mobile.png")
            nodes = shot["measurement"]["nodes"]
            blocks = [n["rect"] for n in nodes if n["tag"] == "pre"]
            # Then a long line extends beyond its own block without widening the document.
            require(shot["measurement"]["size"]["width"] == 390 and blocks and
                    all(0 <= b["x"] and b["x"] + b["width"] <= 390 for b in blocks),
                    f"Code blocks widened {page}")
            require(any(n["tag"] == "code" and " > pre:" in n["path"] and n["rect"]["width"] > 390
                        for n in nodes), f"Long command wrapped in {page}")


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
        check.lesson_edits()
        check.graphs_and_export(DESIGN, {"pages": 3, "components": 8})
        check.client(args.compare_client)
        print(f"Passed {check.requests} CLI checks")


if __name__ == "__main__":
    main()
