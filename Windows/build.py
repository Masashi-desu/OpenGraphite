#!/usr/bin/env python3
"""Build the Windows x64 host, CLI and capture executable on macOS or Windows."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys
import tarfile
import tempfile
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
OUTPUT = ROOT / 'build/Windows'
BUILD = ROOT / '.build/windows'
CACHE = BUILD / 'dependencies'
TARGET = ROOT / 'Core/target'
CROSS = sys.platform == 'darwin'
TRIPLE = 'x86_64-pc-windows-gnu' if CROSS else 'x86_64-pc-windows-msvc'
SDK_VERSION = '1.0.4443.33'
TOOLCHAIN = '20261215'
VERSION = re.search(r'MARKETING_VERSION: (\d+\.\d+\.\d+)', (ROOT / 'project.yml').read_text(encoding='utf-8'))[1]
GNU = 'x86_64-w64-mingw32-'
SYS_LIBS = 'user32 ole32 shell32 uuid dwmapi gdi32 advapi32 kernel32 ntdll userenv ws2_32 dbghelp synchronization'.split()


def run(*command, **kwargs):
    kwargs.setdefault('cwd', ROOT)
    return subprocess.run(command, check=True, **kwargs)


def sha256(path):
    digest = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            digest.update(block)
    return digest.hexdigest()


def fetch(name, url, expected):
    destination = CACHE / name
    destination.parent.mkdir(parents=True, exist_ok=True)
    if not destination.exists():
        with tempfile.TemporaryDirectory(dir=CACHE) as stage:
            target = Path(stage) / 'download'
            run('curl.exe' if not CROSS else 'curl', '--fail', '--show-error', '--silent', '--location',
                '--proto', '=https', '--retry', '3', '--output', target, url)
            if sha256(target) != expected:
                raise ValueError('Download failed SHA-256 verification: ' + url)
            target.replace(destination)
    if sha256(destination) != expected:
        raise ValueError(f'Unexpected build input. Remove the damaged file and retry: {destination}')
    return destination


def dependencies():
    sdk = fetch(f'webview2-{SDK_VERSION}.zip',
                f'https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/{SDK_VERSION}/microsoft.web.webview2.{SDK_VERSION}.nupkg',
                'a570cb0767db31c525040c4f889aa32cedbd71ff92d5fc2e0e98b85f9530d44b')
    with zipfile.ZipFile(sdk) as archive:
        for name in ('LICENSE.txt', 'NOTICE.txt', 'build/native/include/WebView2.h',
                     'build/native/x64/WebView2Loader.dll', 'build/native/x64/WebView2Loader.dll.lib'):
            archive.extract(name, BUILD / 'WebView2')
    release = fetch('nlohmann/json-3.12.0.tar.xz',
                    'https://github.com/nlohmann/json/releases/download/v3.12.0/json.tar.xz',
                    '42f6e95cad6ec532fd372391373363b62a14af6d771056dbfc86160e6dfff7aa')
    with tarfile.open(release, 'r:xz') as archive:
        for name in ('json/single_include/nlohmann/json.hpp', 'json/LICENSE.MIT'):
            member = archive.getmember(name)
            if not member.isfile():
                raise ValueError(f'Expected a regular file in nlohmann/json: {name}')
            with archive.extractfile(member) as stream:
                (CACHE / 'nlohmann' / Path(name).name).write_bytes(stream.read())
    if CROSS:
        name = f'llvm-mingw-{TOOLCHAIN}-ucrt-macos-universal'
        tool = fetch(name + '.tar.xz',
                     f'https://github.com/mstorsjo/llvm-mingw/releases/download/{TOOLCHAIN}/{name}.tar.xz',
                     'b4351e7d29b9b0a706802a29e9006b0c617e06608d8d781d521d463c783bf46c')
        if not (BUILD / name / 'bin' / (GNU + 'clang++')).is_file():
            with tempfile.TemporaryDirectory(dir=BUILD) as stage:
                run('tar', '-xf', tool, '-C', stage)
                (Path(stage) / name).rename(BUILD / name)
        os.environ['PATH'] = os.pathsep.join([str(BUILD / name / 'bin'), str(Path.home() / '.cargo/bin'), os.environ['PATH']])
        os.environ.update(CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=str(HERE / 'rust-link-llvm.sh'),
                          CC_x86_64_pc_windows_gnu=GNU+'clang', CXX_x86_64_pc_windows_gnu=GNU+'clang++',
                          AR_x86_64_pc_windows_gnu='llvm-ar')
    else:
        if not shutil.which('cl.exe') or not shutil.which('rc.exe'):
            raise RuntimeError('Use the x64 Native Tools Command Prompt with the Windows SDK installed.')
        os.environ['CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS'] = '-C target-feature=+crt-static'
    os.environ['CARGO_TARGET_DIR'] = str(TARGET)


def resources():
    # Repackage the original PNG entries from the app icon without resampling.
    icon = (ROOT / 'App/Resources/AppIcon/OpenGraphite.icns').read_bytes()
    images, pos = {}, 8
    while pos < len(icon):
        length = struct.unpack_from('>I', icon, pos + 4)[0]
        if length < 8 or pos + length > len(icon):
            raise ValueError('Invalid icon')
        data = icon[pos+8:pos+length]
        pos += length
        if data.startswith(b'\x89PNG'):
            width, height = struct.unpack_from('>II', data, 16)
            if width == height and 0 < width <= 256:
                images[width] = data
    if not images:
        raise ValueError('Missing PNG representations')
    header = struct.pack('<HHH', 0, 1, len(images))
    bitmap = bytearray()
    for width, data in sorted(images.items()):
        header += struct.pack('<BBBBHHII', width % 256, width % 256, 0, 0, 1, 32,
                              len(data), 6 + 16 * len(images) + len(bitmap))
        bitmap.extend(data)
    (BUILD / 'OpenGraphite.ico').write_bytes(header + bitmap)
    (BUILD / 'version.h').write_text(f'#define OG_VERSION "{VERSION}"\n#define OG_PARTS {VERSION.replace(".", ",")},0\n', encoding='ascii')
    shutil.copyfile(HERE / 'OpenGraphite.manifest', BUILD / 'OpenGraphite.manifest')
    shutil.copyfile(HERE / 'OpenGraphite.rc', BUILD / 'OpenGraphite.rc')
    if CROSS:
        run(GNU+'windres', '-i', 'OpenGraphite.rc', '-O', 'coff', '-o', 'icon.o', cwd=BUILD)
        return BUILD / 'icon.o'
    run('rc.exe', '/nologo', '/foicon.res', 'OpenGraphite.rc', cwd=BUILD)
    return BUILD / 'icon.res'


def native(output, tools, test):
    sdk = BUILD / 'WebView2/build/native'
    includes = [HERE, ROOT / 'Core/og-ffi/include', sdk / 'include', CACHE]
    definitions = ['UNICODE', '_UNICODE', 'WIN32_LEAN_AND_MEAN', 'NOMINMAX', '_WIN32_WINNT=0x0A00']
    loader = sdk / 'x64/WebView2Loader.dll.lib'
    rust = TARGET / TRIPLE / 'release' / ('libog_ffi.a' if CROSS else 'og_ffi.lib')

    def compile_one(name):
        src = HERE / (name + '.cpp')
        obj = BUILD / (name + ('.o' if CROSS else '.obj'))
        if CROSS:
            run(GNU+'clang++', '-std=c++20', '-Os', '-ffunction-sections', '-fdata-sections',
                '-Werror', '-Wall', '-Wextra', *['-D'+d for d in definitions],
                *['-I'+str(p) for p in includes[:2]], '-isystem', includes[2], '-isystem', includes[3], '-include', BUILD / 'version.h', '-c', src, '-o', obj)
        else:
            run('cl.exe', '/nologo', '/std:c++20', '/Zc:__cplusplus', '/permissive-', '/utf-8', '/EHsc',
                '/O2', '/MT', '/Gy', '/W4', *['/D'+d for d in definitions],
                *['/I'+str(p) for p in includes], '/FI'+str(BUILD / 'version.h'), '/c', src, '/Fo'+str(obj))
        return name, obj

    # Prepare the same version.h for the RC file and every C++ translation unit.
    icon = resources()
    names = ['Native', 'Core', 'Editor', 'main', 'Capture'] + (['Tests'] if test else [])
    with ThreadPoolExecutor(max_workers=min(4, os.cpu_count() or 1)) as pool:
        objects = dict(pool.map(compile_one, names))

    def link(exe, modules, gui=False):
        files = [objects[mod] for mod in modules] + [icon, loader]
        if 'Core' in modules:
            files.append(rust)
        if CROSS:
            run(GNU+'clang++', '-static', '-municode', '-mwindows' if gui else '-mconsole',
                '-Wl,--gc-sections,--no-insert-timestamp', '-s', *files, *['-l'+lib for lib in SYS_LIBS], '-o', exe)
        else:
            run('link.exe', '/nologo', '/incremental:no', '/opt:ref', '/opt:icf', '/manifest:no',
                '/subsystem:' + ('windows' if gui else 'console'), *files, *[lib+'.lib' for lib in SYS_LIBS],
                'bcrypt.lib', 'crypt32.lib', 'oleaut32.lib', 'secur32.lib', '/out:'+str(exe))

    link(output / 'OpenGraphite.exe', ['Native', 'Core', 'Editor', 'main'], True)
    link(output / 'ogcapture.exe', ['Native', 'Capture'])
    shutil.copyfile(TARGET / TRIPLE / 'release/ogkiln.exe', output / 'ogkiln.exe')
    shutil.copyfile(loader.with_suffix(''), output / 'WebView2Loader.dll')
    if test:
        tools.mkdir(exist_ok=True, parents=True)
        link(tools / 'og-host-tests.exe', ['Native', 'Core', 'Editor', 'Tests'])
        shutil.copyfile(loader.with_suffix(''), tools / 'WebView2Loader.dll')
    notices = output / 'Licenses'
    notices.mkdir()
    for source, name in [(BUILD / 'WebView2/LICENSE.txt', 'WebView2.txt'),
                         (BUILD / 'WebView2/NOTICE.txt', 'WebView2-NOTICE.txt'),
                         (CACHE / 'nlohmann/LICENSE.MIT', 'nlohmann-json.txt'), (ROOT / 'LICENSE', 'OpenGraphite.txt')]:
        shutil.copyfile(source, notices / name)


def write_zip(folder, name, items):
    target = ROOT / f'dist/OpenGraphite-{VERSION}-windows-x64{name}.zip'
    target.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as scratch:
        pending = Path(scratch) / target.name
        with zipfile.ZipFile(pending, mode='w', compression=zipfile.ZIP_DEFLATED, compresslevel=8) as z:
            for path, source in sorted(items.items()):
                z.write(source, folder + '/' + path)
        with zipfile.ZipFile(pending) as z:
            if z.testzip() is not None:
                raise ValueError('Windows ZIP failed its CRC check')
        pending.replace(target)
    print(target, sha256(target))


def payload(root):
    return {p.relative_to(root).as_posix(): p for p in root.rglob('*') if p.is_file()}


def test_package(output, tools):
    # This companion ZIP runs the same checks as a checkout. No Rust toolchain,
    # Xcode, Visual Studio or git history is needed on the test machine.
    from verify_package import check_pe
    check_pe(tools / 'og-host-tests.exe', False, True)
    files = {name: ROOT / name for name in (
        'OpenGraphite.contract.json', 'LICENSE', 'Scripts/build_client.py',
        'package.json', 'Scripts/pages.mjs',
        'Scripts/verify_workspace.py', 'Scripts/verify_previews.py',
        'MCP/OpenGraphite/server.mjs', 'MCP/OpenGraphite/server.test.mjs',
        'Windows/verify_package.py', 'Windows/verify.py', 'Windows/README.md'
    )}
    for name in ('og-host-tests.exe', 'WebView2Loader.dll'):
        files['build/WindowsTests/' + name] = tools / name
    for folder, prefix in [(output / 'Examples/Sample', ''), (output / 'Examples/AppUI', 'AppUI/'),
                           (output / 'Licenses', 'Licenses/')]:
        files.update({prefix + name: path for name, path in payload(folder).items()})
    for pattern in ('Client/*.js', 'Client/*.html', 'Client/*.json', 'Tests/Client/*.test.mjs'):
        files.update({p.relative_to(ROOT).as_posix(): p for p in ROOT.glob(pattern)})
    write_zip('OpenGraphiteTests', '-tests', files)


def package(output, archive):
    manifest = dict(version=VERSION, target=TRIPLE, files={
        p.relative_to(output).as_posix(): sha256(p) for p in sorted(output.rglob('*')) if p.is_file()
    })
    (output / 'package.json').write_bytes((json.dumps(manifest, ensure_ascii=False, indent=2)+'\n').encode())
    run(sys.executable, HERE / 'verify_package.py', output)
    if archive:
        write_zip('OpenGraphite', '', payload(output))


def build(args):
    if sys.platform not in ('darwin', 'win32'):
        raise RuntimeError('Use macOS or Windows 11 x64.')
    dependencies()
    cargo = ('cargo', 'build', '--release', '--locked', '--manifest-path', ROOT / 'Core/Cargo.toml')
    if CROSS:
        run(*cargo, '-p', 'ogkiln')
    run(*cargo, '--target', TRIPLE, '-p', 'og-ffi', '-p', 'ogkiln')
    OUTPUT.parent.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=OUTPUT.parent) as temporary:
        stage = Path(temporary) / 'Windows'
        stage.mkdir()
        native(stage, OUTPUT.parent / 'WindowsTests', args.test_tools)
        cli = TARGET / 'release/ogkiln' if CROSS else stage / 'ogkiln.exe'
        run(sys.executable, ROOT / 'Scripts/build_client.py', '--cli', cli, '--output', stage)
        package(stage, args.zip)
        if args.zip and args.test_tools:
            test_package(stage, OUTPUT.parent / 'WindowsTests')
        if OUTPUT.is_symlink():
            raise ValueError(f'Unexpected symlink: {OUTPUT}')
        previous = stage.parent / 'previous'
        if OUTPUT.exists():
            OUTPUT.rename(previous)
        try:
            stage.rename(OUTPUT)
        except OSError:
            if previous.exists():
                previous.rename(OUTPUT)
            raise
    print('Built', OUTPUT)


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--test-tools', action='store_true', help='Build the independent desktop test executable')
    parser.add_argument('--zip', action='store_true', help='Package the verified application in dist/')
    build(parser.parse_args())
