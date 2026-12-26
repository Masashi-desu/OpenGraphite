#!/usr/bin/env python3
"""Build the exact same client from the editable AppUI project for either host."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = {
    'check.js': ('labels', 'check'),
    'shell.js': ('labels', 'bridge', 'dom', 'session', 'projects', 'editor', 'layers', 'values', 'properties', 'fonts', 'translations', 'inspector', 'engines', 'shell'),
    'canvas.js': ('bridge', 'marks', 'geometry', 'viewport', 'sheets', 'tools', 'canvas')
}


def invoke(cli, *args):
    result = subprocess.run([cli, *args, '--json'], cwd=ROOT, stdout=subprocess.PIPE, check=False)
    if not result.stdout:
        raise SystemExit(result.returncode or 1)
    data = json.loads(result.stdout)
    if result.returncode != 0 or data.get('diagnostics'):
        raise SystemExit(json.dumps(data.get('diagnostics', data), ensure_ascii=False, indent=2))
    return data


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def assemble(cli, out, project):
    invoke(cli, 'validate', project)
    invoke(cli, 'build', project, '--output', out, '--product-ui')
    manifest_path = out / 'ui-manifest.json'
    manifest = json.loads(manifest_path.read_bytes())
    for name, value in manifest['files'].items():
        if digest(out / name) != value:
            raise ValueError(f'Unexpected client resource: {name}')
    client = ROOT / 'Client'
    manifest['behavior'] = {}
    for target, modules in SCRIPTS.items():
        parts = ['(() => {', '"use strict";']
        if target == 'shell.js':
            contract = json.loads((ROOT / 'OpenGraphite.contract.json').read_bytes())
            parts.append('const editableAttributes = ' + json.dumps(contract['editableAttributes']) + ';')
            groups = {item["name"]: item["category"] for item in contract["cssVariables"] if item.get("editable")}
            parts.append("const editableProperties = " + json.dumps(groups) + ";")
            fonts = json.loads((client / 'font-families.json').read_bytes())
            parts.append("const googleFamilies = " + json.dumps(fonts) + ";")
        for module in modules:
            path = client / (module + '.js')
            parts.append(path.read_text(encoding='utf-8'))
            manifest['behavior'][path.name] = digest(path)
        parts.append('})();\n')
        (out / target).write_bytes('\n'.join(parts).encode())
    shutil.copyfile(client / 'canvas.html', out / 'canvas.html')
    manifest['behavior']['canvas.html'] = digest(client / 'canvas.html')
    for name in (*SCRIPTS, 'canvas.html'):
        manifest['files'][name] = digest(out / name)
    manifest_path.write_bytes((json.dumps(manifest, sort_keys=True, indent=2) + '\n').encode())


def examples(root):
    sample = root / 'Sample'
    ignored = shutil.ignore_patterns('.DS_Store', '.git', 'node_modules', '*.tmp', '*.bak')
    for directory in ('SampleProject', 'CSS', 'public'):
        shutil.copytree(ROOT / directory, sample / directory, ignore=ignored)
    shutil.copytree(ROOT / 'AppUI', root / 'AppUI', ignore=ignored)


def build(cli, output, project, include_examples):
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output) as temporary:
        stage = Path(temporary)
        assemble(cli, stage / 'Client', project)
        if include_examples:
            examples(stage / 'Examples')
        for folder in sorted(stage.iterdir()):
            dest = output / folder.name
            if dest.is_symlink():
                raise ValueError(f'Refusing to replace symlink: {dest}')
            if dest.exists():
                previous = stage / ('previous-' + folder.name)
                dest.rename(previous)
                try:
                    folder.rename(dest)
                except OSError:
                    previous.rename(dest)
                    raise
            else:
                folder.rename(dest)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--cli', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--project', type=Path, default=ROOT / 'AppUI/OpenGraphiteUI.ogp')
    parser.add_argument('--without-examples', action='store_true')
    args = parser.parse_args()
    build(args.cli.resolve(), args.output.resolve(), args.project.resolve(), not args.without_examples)
