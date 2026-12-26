"""Refresh the reviewed archive allow-list from an installed playwright-core package."""
import concurrent.futures
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import zipfile


def fetch(cache, url):
    target = cache / url.rsplit('/', 1)[1]
    if not target.exists():
        partial = target.with_suffix('.partial')
        subprocess.run(['curl', '-q', '-fsSL', '--retry', '3', '--proto', '=https',
                        '-o', partial, url], check=True)
        partial.replace(target)
    print(target.name, target.stat().st_size, flush=True)
    return target


def archive(cache, url, expected=None):
    path = fetch(cache, url)
    h = hashlib.sha256()
    with path.open('rb') as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b''):
            h.update(chunk)
    if expected and h.hexdigest() != expected:
        raise ValueError(url)
    with zipfile.ZipFile(path) as files:
        if not files.namelist() or files.testzip() is not None:
            raise ValueError(url)
    return dict(url=url, bytes=path.stat().st_size, sha256=h.hexdigest())


def main(core, cache):
    cache.mkdir(parents=True, exist_ok=True)
    version = json.loads((core / "package.json").read_text())['version']
    browsers = {b['name']: b for b in json.loads((core / 'browsers.json').read_text())['browsers']}
    metadata = subprocess.check_output(['curl', '-q', '-fsSL', '--proto', '=https',
                                        f'https://pypi.org/pypi/playwright/{version}/json'])
    wheels = json.loads(metadata)['urls']
    records = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=3) as tasks:
        for platform in ('mac14', 'mac14-arm64', 'mac15', 'mac15-arm64',
                         'mac26', 'mac26-arm64', 'win64'):
            arch = 'win_amd64' if platform == 'win64' else (
                'macosx_11_0_arm64' if platform.endswith('arm64') else 'macosx_10_13_x86_64')
            info = next(w for w in wheels if w['filename'].endswith(arch + '.whl'))
            if arch not in records:
                records[arch] = tasks.submit(archive, cache, info['url'], info['digests']['sha256'])
            output = subprocess.check_output(['node', core / 'cli.js', 'install', '--dry-run',
                                              '--no-shell', 'chromium', 'webkit'],
                                             env=dict(os.environ, PLAYWRIGHT_HOST_PLATFORM_OVERRIDE=platform), text=True)
            for url in re.findall(r'Download url:\s+(https://cdn\.playwright\.dev/\S+)', output):
                if '/webkit/' in url or '/cft/' in url:
                    key = platform if '/webkit/' in url else 'chromium-' + arch
                    if key not in records:
                        records[key] = tasks.submit(archive, cache, url)
    result = dict(version=version,
                  chromium=browsers['chromium']['revision'],
                  chromiumVersion=browsers['chromium']['browserVersion'],
                  webkit=browsers['webkit']['revision'],
                  webkitOverrides=browsers['webkit'].get('revisionOverrides', {}),
                  webkitVersion=browsers['webkit']['browserVersion'],
                  archives={k: v.result() for k, v in sorted(records.items())})
    if len(records) != 13:
        raise ValueError('Incomplete catalog')
    Path(__file__).with_name('catalog.json').write_text(json.dumps(result, indent=2) + '\n')


if __name__ == '__main__':
    main(*map(Path, sys.argv[1:]))
