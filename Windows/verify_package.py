#!/usr/bin/env python3
"""Verify the Windows PE architecture and the exact application payload offline."""
import argparse
from pathlib import Path
import hashlib
import json
import struct


def check(condition, message):
    if not condition:
        raise ValueError(message)


def check_pe(path, gui, needs_webview):
    data = path.read_bytes()
    offset = struct.unpack_from('<I', data, 60)[0]
    sig, arch, count = struct.unpack_from('<IHH', data, offset)
    check(data[:2] == b'MZ' and sig == 0x4550 and arch == 0x8664, f'Expected x64 PE: {path}')
    optional = offset + 24
    check(struct.unpack_from('<H', data, optional)[0] == 0x20b, f'Expected PE32+: {path}')
    subsystem = struct.unpack_from('<H', data, optional + 68)[0]
    check(subsystem == (2 if gui else 3), f'Unexpected subsystem: {path}')
    sections = optional + struct.unpack_from('<H', data, offset + 20)[0]
    segments = [struct.unpack_from('<IIII', data, sections + 40 * n + 8) for n in range(count)]

    def position(address):
        for _, start, length, pos in segments:
            if start <= address < start + length:
                return pos + address - start
        raise ValueError(f'Invalid PE import table: {path}')

    imports = position(struct.unpack_from('<I', data, optional + 120)[0])
    libs = set()
    while True:
        pointer = struct.unpack_from('<I', data, imports + 12)[0]
        if pointer == 0:
            break
        at = position(pointer)
        libs.add(data[at:data.index(b'\0', at)].decode('ascii').lower())
        imports += 20
    check(('webview2loader.dll' in libs) == needs_webview, f'Unexpected WebView2 dependency: {path}')
    for lib in libs:
        check(not lib.startswith(('vcruntime', 'msvcp', 'libgcc', 'libc++', 'libunwind', 'libwinpthread', 'node.')),
              f'Unexpected redistributable dependency: {path.name} / {lib}')
    print(path.name, 'x64', 'GUI' if gui else 'console', len(data), 'bytes')


def verify(folder):
    package = json.loads((folder / 'package.json').read_bytes())
    files = {p.relative_to(folder).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
             for p in folder.rglob('*') if p.is_file() and p != folder / 'package.json'}
    check(files == package['files'], 'Package does not match file manifest')
    client = json.loads((folder / 'Client/ui-manifest.json').read_bytes())
    for name, digest in client['files'].items():
        check(files.get('Client/' + name) == digest, f'Client asset mismatch: {name}')
    for name in ['Examples/AppUI/OpenGraphiteUI.ogp', 'Examples/Sample/SampleProject/OpenGraphiteSample.ogp',
                 'Client/canvas.html', 'Client/index.html', 'Licenses/WebView2.txt', 'Licenses/nlohmann-json.txt']:
        check(name in files, 'Missing ' + name)
    binary = {p for p in files if p.lower().endswith(('.exe', '.dll', '.pdb', '.lib', '.node', '.dylib', '.a'))}
    check(binary == {'OpenGraphite.exe', 'ogcapture.exe', 'ogkiln.exe', 'WebView2Loader.dll'}, f'Binaries: {binary}')
    check(not any('node_modules/' in p or 'playwright/' in p.lower() for p in files), 'Extra browser runtime')
    for name in ['OpenGraphite', 'ogcapture', 'ogkiln']:
        check_pe(folder / (name + '.exe'), name == 'OpenGraphite', name != 'ogkiln')
    print(len(files), 'files checked, client', files['Client/ui-manifest.json'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('path', type=Path)
    verify(parser.parse_args().path)
