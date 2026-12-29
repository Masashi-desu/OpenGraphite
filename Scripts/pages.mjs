import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { dirname, extname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const root = fileURLToPath(new URL("../", import.meta.url));
const cli = process.env.OPENGRAPHITE_OGKILN || (process.platform === "win32"
  ? join(root, "build", "Windows", "ogkiln.exe")
  : join(root, "Scripts", "ogkiln"));
const types = {
  ".sha256": "text/plain; charset=utf-8",
  ".html": "text/html; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".json": "application/json",
  ".svg": "image/svg+xml",
  ".png": "image/png"
};

// The sample also contains editable tutorials. New sample files stay private by default.
const website = [
  "index.html", "index.css", "downloads.html", "downloads.css", "docs.html", "docs.css",
  "OpenGraphite.css", "site.js", "i18n.js", "docs-code.js", "docs.js",
  "assets/site.css", "assets/snippets.css", "assets/scrollbars.css", "assets/scrollbars.js",
  "assets/OpenGraphite.png",
  "assets/opengraphite-editor-workspace.png",
  "_components/design-system.css", "_components/site-header.js",
  "_components/assets/panel-left-open.svg", "_components/assets/panel-left-close.svg"
];

function buildSite() {
  const dir = mkdtempSync(join(tmpdir(), "opengraphite-pages-"));
  try {
    const result = spawnSync(cli, [
      "build", "SampleProject/OpenGraphiteSample.ogp", "--output", dir, "--json"
    ], { cwd: root, encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
    if (result.error) throw result.error;
    if (result.status !== 0) throw new Error(result.stdout.trim() || "ogkiln build に失敗しました。");

    const files = new Map(website.map(path => [path, readFileSync(join(dir, path))]));
    for (const locale of ["ja", "eng"]) {
      const path = `locales/${locale}.json`;
      const resources = JSON.parse(readFileSync(join(dir, path), "utf8"));
      const entries = Object.entries(resources).filter(([key]) => /^(site|home|downloads|docs)\./.test(key));
      files.set(path, Buffer.from(JSON.stringify(Object.fromEntries(entries), null, 2) + "\n"));
    }
    // Compare the actual published bytes, including deletions and renames.
    // Do this after filtering both locales so private edits never affect Pages.
    const manifest = [...files.keys()].sort().map(path =>
      createHash("sha256").update(files.get(path)).digest("hex") + "  " + path + "\n"
    ).join("");
    files.set("site.sha256", Buffer.from(manifest));
    return files;
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}

function exportSite(dir, files) {
  mkdirSync(dir, { recursive: true });
  if (readdirSync(dir).length) throw new Error(`出力先には空のフォルダを指定してください。 ${dir}`);
  for (const [path, content] of files) {
    const dest = join(dir, path);
    mkdirSync(dirname(dest), { recursive: true });
    writeFileSync(dest, content, { flag: "wx" });
  }
  console.log(`OpenGraphite  ${dir}  (${files.size} files)`);
}

// Only the in-memory website is addressable. No request path reaches the filesystem.
function serve(files, req, res) {
  if (req.method !== "GET" && req.method !== "HEAD") {
    res.writeHead(405, { Allow: "GET, HEAD" }).end();
    return;
  }
  let path;
  try {
    path = decodeURIComponent(req.url.split("?", 1)[0].slice(1));
  } catch {
    res.writeHead(400).end();
    return;
  }
  if (path === "") path = "index.html";
  const content = files.get(path);
  if (!content) {
    res.writeHead(404).end();
    return;
  }
  res.writeHead(200, {
    "Content-Type": types[extname(path).toLowerCase()] ?? "application/octet-stream",
    "Content-Length": content.length,
    "Cache-Control": "no-store"
  });
  res.end(content);
}

const { values: { output, port } } = parseArgs({ options: {
  output: { type: "string" }, port: { type: "string" }
} });
if (output !== undefined) {
  if (!output || port !== undefined) throw new Error("書き出す場合は --output <ディレクトリ> だけを指定してください。");
  exportSite(resolve(output), buildSite());
} else {
  const files = buildSite();
  const server = createServer((req, res) => serve(files, req, res));
  server.listen(Number(port ?? 0), "127.0.0.1", () => {
    console.log(`OpenGraphite  http://127.0.0.1:${server.address().port}/  (Ctrl+C で停止)`);
  });
}
