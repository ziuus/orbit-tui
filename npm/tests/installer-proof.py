"""Exercise actual install.js with isolated local fixture archives and mocked HTTPS.

On Linux, the macOS and Windows target checks use a synthetic process.platform and
benign shell fixture, not real macOS/Windows binaries or native OS behavior.
No package installation, external download or network is performed.
"""
import tempfile
import pathlib
import tarfile
import os
import subprocess
import io
import json
import shutil
import hashlib

ROOT = pathlib.Path(__file__).resolve().parent
NPM = ROOT.parent
VERSION = json.loads((NPM / 'package.json').read_text())['version']
TARGETS = [
    ('linux','x64','x86_64-unknown-linux-gnu'),
    ('darwin','x64','x86_64-apple-darwin'),
    ('darwin','arm64','aarch64-apple-darwin'),
    ('win32','x64','x86_64-pc-windows-msvc'),
]
SENTINEL = b'previous valid fixture: must remain byte-for-byte on failure'

def archive(path, member, version=VERSION, status=0, mode='regular'):
    content = f'#!/bin/sh\n[ "$1" = "--version" ] || exit 9\nprintf "orbit {version}\\n"\nexit {status}\n'.encode()
    with tarfile.open(path, 'w:gz') as tf:
        info = tarfile.TarInfo(member)
        info.mode = 0o755
        if mode in ('symlink', 'hardlink'):
            info.type = tarfile.SYMTYPE if mode == 'symlink' else tarfile.LNKTYPE
            info.linkname = 'harmless-fixture-target'
            tf.addfile(info)
        else:
            info.size = len(content)
            tf.addfile(info, io.BytesIO(content))
        if mode == 'multiple':
            extra = tarfile.TarInfo('extra-fixture')
            extra.size = 4
            tf.addfile(extra, io.BytesIO(b'safe'))

def run(platform, arch, case, target=None, prior=False, drive_path_guard=False):
    with tempfile.TemporaryDirectory() as tmp:
        p = pathlib.Path(tmp)
        package = p / ('C: drive fixture' if drive_path_guard else 'package'); package.mkdir()
        scratch = p / 'scratch'; scratch.mkdir()
        trace = p / 'trace'
        for name in ['install.js','package.json']:
            shutil.copy(NPM / name, package / name)
        fixture = p / 'download.tar.gz'
        member = 'orbit.exe' if platform == 'win32' else 'orbit'
        http = 200
        if case in ('good','bad-digest','size-header','missing-pin','wrong-pin-version'):
            archive(fixture, member)
        elif case == 'bad-version':
            archive(fixture, member, version='9.9.9')
        elif case == 'nonzero':
            archive(fixture, member, status=7)
        elif case == 'wrong-layout':
            archive(fixture, 'wrong-name')
        elif case == 'traversal':
            archive(fixture, '../harmless-fixture')
        elif case in ('symlink','hardlink','multiple'):
            archive(fixture, member, mode=case)
        elif case == 'malformed':
            fixture.write_bytes(b'not an archive')
        elif case == 'not-found':
            fixture.write_bytes(b'not found'); http = 404
        elif case == 'unsupported':
            fixture.write_bytes(b'unused')
        else:
            raise AssertionError(case)

        data = fixture.read_bytes()
        digest = hashlib.sha256(data).hexdigest()
        assets = {}
        if target and case != 'missing-pin':
            assets[f'orbit-{target}.tar.gz'] = {
                'size': len(data),
                'sha256': '0' * 64 if case == 'bad-digest' else digest,
            }
        (package / 'release-assets.json').write_text(json.dumps({
            'version': '9.9.9' if case == 'wrong-pin-version' else VERSION,
            'assets': assets,
        }))
        bin_dir = package / 'bin'
        dest = bin_dir / ('orbit-bin.exe' if platform == 'win32' else 'orbit-bin')
        if prior:
            bin_dir.mkdir()
            dest.write_bytes(SENTINEL)
        env = {
            **os.environ,
            'ORBIT_TEST_PLATFORM': platform,
            'ORBIT_TEST_ARCH': arch,
            'ORBIT_TEST_TMP': str(scratch),
            'ORBIT_TEST_TRACE': str(trace),
            'ORBIT_TEST_FIXTURE': str(fixture),
            'ORBIT_TEST_HTTP': str(http),
            'ORBIT_TEST_LENGTH': str(len(data) + 1) if case == 'size-header' else '',
        }
        if drive_path_guard:
            env['ORBIT_TEST_TAR_TRACE'] = str(p / 'tar-trace')
        result = subprocess.run(['node','--require',str(ROOT/'mock-https.cjs'),str(package/'install.js')],
                                env=env, text=True, capture_output=True, timeout=15)
        calls = trace.read_text().splitlines() if trace.exists() else []
        if target and case not in ('missing-pin','wrong-pin-version'):
            assert calls == [f'https://github.com/ziuus/orbit-tui/releases/download/v{VERSION}/orbit-{target}.tar.gz'], calls
        else:
            assert not calls, calls
        assert not list(bin_dir.glob('.orbit-stage-*')), 'staged artifacts leaked'
        assert not (p / 'harmless-fixture').exists()
        if case == 'good':
            assert result.returncode == 0 and dest.exists(), result.stderr
            assert b'printf "orbit ' in dest.read_bytes()
            assert 'installed — run' in result.stderr
            if drive_path_guard:
                assert (p / 'tar-trace').read_text().splitlines() == ['-tzf', '-tvzf', '-xOzf']
        else:
            assert result.returncode == 1 and 'installed — run' not in result.stderr, result.stderr
            if prior:
                assert dest.read_bytes() == SENTINEL, 'previous binary altered'
            else:
                assert not dest.exists(), 'failed installation left binary'
        print(f'{platform}-{arch}: {case}, prior={prior}: PASS')

for platform, arch, target in TARGETS:
    run(platform, arch, 'good', target)
run('win32','x64','good',TARGETS[3][2],drive_path_guard=True)
run('linux','arm64','unsupported')
run('win32','arm64','unsupported')
for case in ['not-found','malformed','wrong-layout','traversal','symlink','hardlink','multiple',
             'bad-version','nonzero','bad-digest','size-header','missing-pin','wrong-pin-version']:
    for prior in [False, True]:
        run('linux','x64',case,TARGETS[0][2],prior)
print('33 local fixture checks passed (including no prior binary and preserving prior binary).')
