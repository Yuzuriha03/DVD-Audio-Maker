"""Build the retained FFmpeg profiles and their dependencies with MSVC x64.

MSYS2 supplies only the POSIX configure/make shell. C compilation, archive
creation, and linking use Visual Studio. The static profile embeds all five
FFmpeg libraries and libsoxr with the static CRT; shared profiles remain
available for development comparisons. No MinGW runtime is included.
"""
from pathlib import Path
import argparse
import ctypes
import hashlib
import json
import os
import shlex
import shutil
import subprocess
import tarfile
import urllib.request
import zipfile

from msvc_env import msvc_environment
from native.pe_dependencies import Pe
from worker_policy import worker_count

TARGETS = {'x64': 'x86_64-pc-windows-msvc', 'arm64': 'aarch64-pc-windows-msvc'}
TARGET = TARGETS['x64']
VERSION = '9.1'
SOURCE_SHA256 = '1a4d394ae63d190a526cd052eb4415c156b5c5e2df37efab41a7de0b8fde2433'
SIGNER = 'FCF986EA15E6E293A5644F10B4322F04D67658D8'
SOXR_URL = 'https://codeload.github.com/chirlu/soxr/tar.gz/refs/tags/0.1.3'
SOXR_SHA256 = 'db6ca1b1e8405c6ef92f8294fc123d910abf0a114003b3f0f13fa57a95fd62d0'


def sha(path):
    with Path(path).open('rb') as file:
        return hashlib.file_digest(file, 'sha256').hexdigest()


def posix(path):
    value = Path(path).absolute().as_posix()
    if len(value) < 3 or value[1:3] != ':/':
        raise ValueError('An absolute Windows drive path is required: '+value)
    return '/'+value[0].lower()+value[2:]


def short_path(path):
    buffer = ctypes.create_unicode_buffer(32768)
    call = ctypes.windll.kernel32.GetShortPathNameW
    call.argtypes = [ctypes.c_wchar_p, ctypes.c_wchar_p, ctypes.c_uint]
    call.restype = ctypes.c_uint
    size = call(str(Path(path).resolve()), buffer, len(buffer))
    if not size or size >= len(buffer) or any(c.isspace() for c in buffer.value):
        raise OSError('Use a build directory with Windows short names or without spaces: '+str(path))
    return posix(buffer.value)


def native_short_path(path):
    value = short_path(path)
    return value[1].upper()+':'+value[2:]


def download(url, target, expected=None, cache=None):
    if not target.exists():
        cached = cache/target.name if cache else None
        if cached and cached.is_file():
            shutil.copyfile(cached, target)
        else:
            print('Downloading '+url, flush=True)
            request = urllib.request.Request(url, headers={'User-Agent': 'DVD-Audio-Maker-native-build'})
            with urllib.request.urlopen(request, timeout=90) as response:
                data = response.read()
            if expected and hashlib.sha256(data).hexdigest() != expected:
                raise ValueError('Downloaded archive hash mismatch: '+url)
            target.write_bytes(data)
    if expected and sha(target) != expected:
        raise ValueError('Cached archive hash mismatch: '+str(target))


def extract(archive, parent, dirname, patches=None):
    source = parent/dirname
    patches = patches or {}
    with tarfile.open(archive) as tar:
        if not source.is_dir():
            tar.extractall(parent, filter='data')
        else:
            for member in tar:
                if member.isfile():
                    original = tar.extractfile(member).read()
                    relative = Path(member.name).relative_to(dirname).as_posix()
                    if relative in patches:
                        old, new = patches[relative]
                        if old not in original:
                            raise ValueError('Expected source patch not found: '+relative)
                        original = original.replace(old, new)
                    path = parent/member.name
                    if not path.is_file() or sha(path) != hashlib.sha256(original).hexdigest():
                        raise ValueError('Extracted source changed; use a fresh build directory: '+str(path))
    for relative, (old, new) in patches.items():
        path = source/relative
        data = path.read_bytes()
        if old in data:
            path.write_bytes(data.replace(old, new))
    return source


def run_logged(command, log, env, cwd=None):
    subprocess.run([str(item) for item in command], cwd=cwd, env=env,
                   stdout=log, stderr=subprocess.STDOUT, check=True)


def build_dependencies(work, downloads, cache, cmake, env, log, static_crt=False, arch='x64'):
    sources = work/'sources'
    sources.mkdir(exist_ok=True)
    prefix = work/'dependencies'
    for directory in ('include', 'lib'):
        (prefix/directory).mkdir(parents=True, exist_ok=True)
    soxr_archive = downloads/'soxr-archive.tar.gz'
    download(SOXR_URL, soxr_archive, SOXR_SHA256, cache)
    # Upstream 0.1.3 leaves this CMake path unquoted. Windows workspaces with
    # spaces need the quoted condition; no library source or engine changes.
    soxr_patches = {'CMakeLists.txt': (
        b'EXISTS ${PROJECT_SOURCE_DIR}/lsr-tests;',
        b'EXISTS \\"${PROJECT_SOURCE_DIR}/lsr-tests\\";')}
    soxr = sources/'soxr-0.1.3'
    if soxr.is_dir():
        path = soxr/'CMakeLists.txt'
        old, new = soxr_patches['CMakeLists.txt']
        if old in path.read_bytes():
            path.write_bytes(path.read_bytes().replace(old, new))
    soxr = extract(soxr_archive, sources, 'soxr-0.1.3', soxr_patches)
    soxr_build = work/'soxr-compile-msvc'
    soxr_build.mkdir(exist_ok=True)
    cmake_args = [cmake, '-S', native_short_path(soxr), '-B', native_short_path(soxr_build), '-G', 'NMake Makefiles',
                  '-DCMAKE_BUILD_TYPE=Release', '-DBUILD_SHARED_LIBS=OFF',
                  '-DBUILD_TESTS=' + ('OFF' if arch == 'arm64' else 'ON'),
                  '-DBUILD_EXAMPLES=OFF', '-DWITH_OPENMP=OFF',
                  '-DWITH_LSR_BINDINGS=OFF', '-DCMAKE_POLICY_DEFAULT_CMP0091=NEW',
                  '-DCMAKE_POLICY_DEFAULT_CMP0127=NEW',
                  '-DCMAKE_POLICY_VERSION_MINIMUM=3.5',
                  '-DCMAKE_MSVC_RUNTIME_LIBRARY='+('MultiThreaded' if static_crt else 'MultiThreadedDLL'),
                  '-DCMAKE_INSTALL_PREFIX='+native_short_path(prefix)]
    if arch == 'arm64':
        cmake_args += ['-DCMAKE_SYSTEM_NAME=Windows', '-DCMAKE_SYSTEM_PROCESSOR=ARM64', '-DWITH_SIMD=OFF']
    run_logged(cmake_args, log, env)
    run_logged([cmake, '--build', soxr_build], log, env)
    if arch != 'arm64':
        # Native libsoxr sanity tests exercise the compiled filter engines.
        ctest = Path(cmake).with_name('ctest.exe')
        run_logged([ctest, '--test-dir', soxr_build, '--output-on-failure'], log, env)
    run_logged([cmake, '--install', soxr_build], log, env)
    return prefix


def main():
    repo = Path(__file__).resolve().parents[2]
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--msys-root', type=Path, default=Path(os.environ.get('MSYS2_ROOT', 'C:/msys64')))
    parser.add_argument('--work-directory', type=Path, default=repo/'build/msvc-native/ffmpeg')
    parser.add_argument('--source-cache', type=Path, help='Optional directory holding pinned FFmpeg/source archives')
    parser.add_argument('--cmake', type=Path, help='Native Windows CMake executable for MSVC libsoxr')
    parser.add_argument('--profile', choices=['mlp', 'menu', 'media', 'shared', 'static'], default='shared')
    parser.add_argument('--arch', choices=tuple(TARGETS), default='x64',
                        help='Target MSVC architecture (default x64)')
    parser.add_argument('--nasm', type=Path, help='Path to nasm.exe for x64 FFmpeg assembly')
    parser.add_argument('--clang-cl', type=Path,
                        help='Path to clang-cl.exe for ARM64 FFmpeg AArch64/NEON assembly')
    parser.add_argument('--host-cc', type=Path,
                        help='Path to host x64 C compiler for ARM64 cross-compile build tools')
    parser.add_argument('--require-asm', action='store_true',
                        help='Fail if target assembler (NASM for x64, clang-cl for arm64) cannot be enabled')
    args = parser.parse_args()
    if os.name != 'nt':
        parser.error('Run on Windows with the Visual Studio C++ build tools.')
    target = TARGETS[args.arch]
    env = msvc_environment(arch=args.arch)
    msys = args.msys_root.resolve()
    for name in ('bash.exe', 'make.exe', 'gpg.exe'):
        if not (msys/'usr/bin'/name).is_file():
            parser.error('Missing POSIX maintenance tool: '+str(msys/'usr/bin'/name))
    work = args.work_directory.resolve()
    work.mkdir(parents=True, exist_ok=True)
    cmake = args.cmake or shutil.which('cmake.exe', path=env['PATH'])
    if not cmake:
        candidate = work/'build-tools/cmake/data/bin/cmake.exe'
        if candidate.is_file():
            cmake = candidate
    if not cmake or not Path(cmake).is_file():
        parser.error('Native Windows CMake is required; supply --cmake (no MinGW CMake).')
    downloads = work/'downloads'
    downloads.mkdir(exist_ok=True)
    cache = args.source_cache.resolve() if args.source_cache else None
    source_url = f'https://ffmpeg.org/releases/ffmpeg-{VERSION}.tar.xz'
    archive = downloads/f'ffmpeg-{VERSION}.tar.xz'
    signature = downloads/(archive.name+'.asc')
    key = downloads/'ffmpeg-devel.asc'
    download(source_url, archive, SOURCE_SHA256, cache)
    download(source_url+'.asc', signature, cache=cache)
    download('https://ffmpeg.org/ffmpeg-devel.asc', key, cache=cache)
    gnupg = work/'gnupg'
    gnupg.mkdir(exist_ok=True)
    env['PATH'] += os.pathsep+str(msys/'usr/bin')
    gpg = [str(msys/'usr/bin/gpg.exe'), '--no-options', '--batch', '--no-autostart', '--homedir', short_path(gnupg)]
    subprocess.run(gpg+['--import', posix(key)], env=env, check=True, timeout=45)
    verified = subprocess.run(gpg+['--status-fd', '1', '--verify', posix(signature), posix(archive)],
                              env=env, check=True, timeout=45, capture_output=True)
    if f'[GNUPG:] VALIDSIG {SIGNER} ' not in verified.stdout.decode('utf-8', 'replace'):
        raise ValueError('Unexpected FFmpeg release signing key.')
    (work/'signature-verification.txt').write_bytes(verified.stdout+verified.stderr)
    sources = work/'sources'
    sources.mkdir(exist_ok=True)
    source = extract(archive, sources, f'ffmpeg-{VERSION}')
    build, prefix = work/'compile', work/'install'
    build.mkdir(exist_ok=True)
    prefix.mkdir(exist_ok=True)
    print('MSVC source build log: '+str(work/'build.log'), flush=True)
    with (work/'build.log').open('wb') as log:
        deps = build_dependencies(work, downloads, cache, Path(cmake).resolve(), env, log,
                                  static_crt=args.profile == 'static', arch=args.arch)
        for name in ('soxr.lib',):
            if not (deps/'lib'/name).is_file():
                raise FileNotFoundError('MSVC static FFmpeg dependency is missing: '+str(deps/'lib'/name))
        asm_enabled = False
        assembler_info = None
        if args.arch == 'arm64':
            clang_cl = args.clang_cl
            if not clang_cl:
                candidates = []
                vs_dir = env.get('VSINSTALLDIR')
                if vs_dir:
                    vs_root = Path(vs_dir)
                    candidates.extend([
                        vs_root/'VC/Tools/Llvm/x64/bin/clang-cl.exe',
                        vs_root/'VC/Tools/Llvm/ARM64/bin/clang-cl.exe',
                        vs_root/'VC/Tools/Llvm/bin/clang-cl.exe',
                    ])
                for pf in (os.environ.get('ProgramFiles'), os.environ.get('ProgramFiles(x86)')):
                    if pf:
                        candidates.append(Path(pf)/'LLVM/bin/clang-cl.exe')
                for candidate in candidates:
                    if candidate.is_file():
                        clang_cl = candidate
                        break
                if not clang_cl:
                    resolved = shutil.which('clang-cl.exe', path=env['PATH']) or shutil.which('clang-cl.exe')
                    clang_cl = Path(resolved) if resolved else None
            if clang_cl and Path(clang_cl).is_file():
                clang_cl = Path(clang_cl).resolve()
                arm64_as = work/'arm64-as.sh'
                arm64_as.write_text(
                    '#!/bin/sh\n'
                    f'exec {shlex.quote(posix(clang_cl))} --target=aarch64-pc-windows-msvc -Qunused-arguments "$@"\n',
                    encoding='utf-8',
                    newline='\n',
                )
                arm64_as.chmod(0o755)
                arch_flags = ['--enable-cross-compile', '--arch=aarch64', '--as='+short_path(arm64_as)]
                host_cc = args.host_cc
                if not host_cc:
                    for candidate in (msys/'usr/bin/gcc.exe', msys/'mingw64/bin/gcc.exe', msys/'ucrt64/bin/gcc.exe'):
                        if candidate.is_file():
                            host_cc = candidate
                            break
                if host_cc and Path(host_cc).is_file():
                    arch_flags.append('--host-cc='+short_path(Path(host_cc).resolve()))
                asm_enabled = True
                assembler_info = f'{clang_cl.name} (--target=aarch64-pc-windows-msvc)'
            elif args.require_asm:
                parser.error('clang-cl.exe is required for ARM64 FFmpeg assembly (--require-asm)')
            else:
                arch_flags = ['--enable-cross-compile', '--arch=aarch64', '--disable-asm']
        else:
            nasm = args.nasm
            if not nasm:
                for candidate in (msys/'mingw64/bin/nasm.exe', msys/'usr/bin/nasm.exe'):
                    if candidate.is_file():
                        nasm = candidate
                        break
                if not nasm:
                    resolved = shutil.which('nasm.exe')
                    nasm = Path(resolved) if resolved else None
            if nasm and Path(nasm).is_file():
                nasm = Path(nasm).resolve()
                arch_flags = ['--arch=x86_64', '--cpu=x86-64', '--x86asmexe='+short_path(nasm)]
                asm_enabled = True
                assembler_info = nasm.name
            elif args.require_asm:
                parser.error('NASM is required for x64 FFmpeg assembly (--require-asm)')
            else:
                arch_flags = ['--arch=x86_64', '--cpu=x86-64', '--disable-asm']
        configure = [short_path(source)+'/configure', '--prefix='+short_path(prefix),
                     '--toolchain=msvc', '--target-os=win32', *arch_flags,
                     '--disable-programs', '--disable-doc', '--disable-debug',
                     '--disable-autodetect', '--disable-zlib', '--disable-everything', '--disable-network',
                     '--disable-avdevice', '--disable-avfilter', '--disable-swscale', '--disable-swresample',
                     '--enable-avcodec', '--enable-avformat', '--enable-avutil',
                     '--enable-decoder=mlp', '--enable-parser=mlp',
                     '--enable-demuxer=mlp', '--enable-muxer=mlp', '--enable-protocol=file,pipe',
                     '--disable-pthreads', '--enable-w32threads', '--enable-gpl', '--enable-version3',
                     '--extra-cflags='+('-MT' if args.profile == 'static' else '-MD')+' -I'+native_short_path(deps/'include'),
                     '--extra-ldflags=-libpath:'+native_short_path(deps/'lib')]
        if args.profile == 'static':
            configure += ['--disable-shared', '--enable-static']
        else:
            configure += ['--enable-shared', '--disable-static']
        if args.profile in ('menu', 'media', 'shared', 'static'):
            configure = [item for item in configure if not item.startswith(('--enable-decoder=', '--enable-encoder=',
                         '--enable-parser=', '--enable-demuxer=', '--enable-muxer='))
                         and item not in ('--disable-swscale', '--disable-swresample')]
        if args.profile == 'menu':
            configure += ['--disable-swscale', '--disable-swresample',
                          '--enable-decoder=mlp', '--enable-encoder=mpeg2video,mp2',
                          '--enable-parser=mlp,mpegvideo,mpegaudio', '--enable-demuxer=mlp', '--enable-muxer=mlp,mpeg2dvd']
        if args.profile in ('media', 'shared', 'static'):
            configure += ['--enable-swscale', '--enable-swresample', '--enable-libsoxr',
                '--enable-decoder=mlp,flac,alac,aac,mpeg2video',
                '--enable-encoder=flac', '--enable-parser=mlp,flac,aac,mpegvideo,mpegaudio',
                '--enable-demuxer=mlp,flac,mov,mpegps,mpegvideo', '--enable-muxer=flac',
                '--enable-protocol=file,pipe']
        if args.profile in ('shared', 'static'):
            configure += ['--enable-encoder=mpeg2video,mp2', '--enable-parser=mpegaudio', '--enable-muxer=mpeg2dvd']
        commands = ['set -eu', 'export LC_ALL=C', 'export SOURCE_DATE_EPOCH=1789699562',
                    'cd '+shlex.quote(short_path(build)), shlex.join(configure),
                    f'make -j{worker_count()}', 'make install']
        script = work/'build.sh'
        script.write_text('\n'.join(commands)+'\n', encoding='utf-8', newline='\n')
        run_logged([msys/'usr/bin/bash.exe', '--noprofile', '--norc', posix(script)], log, env)
        if args.require_asm:
            config_h = (build/'config.h').read_text(encoding='utf-8', errors='replace')
            required_defines = (('#define HAVE_NEON 1', '#define HAVE_NEON_EXTERNAL 1')
                                if args.arch == 'arm64' else ('#define HAVE_X86ASM 1',))
            missing_defines = [define for define in required_defines if define not in config_h]
            if missing_defines:
                raise ValueError('Required FFmpeg assembly config missing in config.h: '+', '.join(missing_defines))
    libraries = {'avcodec': 'avcodec', 'avformat': 'avformat', 'avutil': 'avutil'}
    if args.profile in ('media', 'shared', 'static'):
        libraries.update({'swscale': 'swscale', 'swresample': 'swresample'})
    if args.profile == 'static':
        files = {}
        if list((prefix/'bin').glob('*.dll')):
            raise ValueError('Static profile requires a fresh installation without DLLs')
        for name in libraries.values():
            candidates = [prefix/'lib'/f'{name}.lib', prefix/'lib'/f'{name}-static.lib',
                          build/f'lib{name}'/f'{name}.lib']
            source_lib = next((path for path in candidates if path.is_file()), None)
            if source_lib is None:
                raise ValueError('Static FFmpeg archive is missing: '+name)
            members = subprocess.check_output([env['DVDA_LIB_TOOL'], '/nologo', '/list', source_lib], env=env)
            if not members.strip() or b'.dll' in members.lower():
                raise ValueError('FFmpeg archive contains DLL imports: '+name)
            if args.require_asm and args.arch == 'arm64' and name in ('avcodec', 'avutil', 'swresample', 'swscale'):
                if b'neon' not in members.lower():
                    raise ValueError('ARM64 FFmpeg static archive is missing NEON assembly objects: '+name)
            destination = prefix/'lib'/f'{name}.lib'
            if source_lib.resolve() != destination.resolve():
                shutil.copyfile(source_lib, destination)
            files[destination.name] = {'sha256': sha(destination), 'bytes': destination.stat().st_size}
        for name in ('soxr.lib',):
            destination = prefix/'lib'/name
            shutil.copyfile(deps/'lib'/name, destination)
            files[name] = {'sha256': sha(destination), 'bytes': destination.stat().st_size}
        actual = {path.name for path in (prefix/'lib').glob('*.lib') if path.name in files}
        if actual != set(files):
            raise ValueError('Unexpected static FFmpeg archive set: '+repr(actual))
        imports = {}
    else:
        expected = {f'{name}-{version}.dll' for name, version in [('avcodec', 63), ('avformat', 63), ('avutil', 61)]}
        if args.profile in ('media', 'shared'):
            expected |= {'swscale-10.dll', 'swresample-7.dll'}
        actual = {path.name for path in (prefix/'bin').glob('*.dll')}
        if actual != expected:
            raise ValueError('Unexpected FFmpeg DLL set: '+repr(actual))
        imports = {}
        expected_machine = 0xAA64 if args.arch == 'arm64' else 0x8664
        for name in sorted(expected):
            pe = Pe(prefix/'bin'/name)
            if pe.machine != expected_machine:
                raise ValueError(f'FFmpeg DLL is not {args.arch}: '+name)
            imports[name] = sorted(pe.imports())
            if any(item.startswith(('libgcc', 'libstdc++', 'libwinpthread', 'msys-')) for item in imports[name]):
                raise ValueError('GNU runtime dependency in MSVC FFmpeg DLL: '+name)
        # Save .def files consumed by the Rust layout/link build script.
        for path in build.glob('lib*/*.def'):
            shutil.copyfile(path, prefix/'lib'/path.name)
        files = {name: {'sha256': sha(prefix/'bin'/name), 'bytes': (prefix/'bin'/name).stat().st_size}
                 for name in sorted(expected)}
    record = {'version': VERSION, 'profile': args.profile, 'target': target, 'toolchain': 'msvc',
              'source_url': source_url, 'source_sha256': SOURCE_SHA256, 'signer': SIGNER,
              'compiler': env['CC'], 'asm': asm_enabled,
              **({'assembler': assembler_info} if assembler_info else {}),
              'configure': configure,
              'imports': imports,
              'dependencies': {'soxr': {'version': '0.1.3', 'source_url': SOXR_URL, 'source_sha256': SOXR_SHA256,
                                         'linkage': 'static', 'toolchain': 'msvc',
                                         'source_patch': 'Quote CMake lsr-tests path for workspaces containing spaces',
                                         'validation': ('cross-compiled for ARM64' if args.arch == 'arm64'
                                                        else '9 upstream native resampler tests')}},
              'linkage': 'static' if args.profile == 'static' else 'shared',
              'crt': 'static' if args.profile == 'static' else 'shared',
              'files': files}
    (prefix/'build-manifest.json').write_text(json.dumps(record, indent=2)+'\n', encoding='utf-8')
    print(json.dumps(record, indent=2), flush=True)


if __name__ == '__main__':
    main()
