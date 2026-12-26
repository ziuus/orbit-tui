// Run the real npm installer and installed shim against the exact release
// archive on a native runner. Only archive delivery is mocked; no external
// downloads, user config, or package publication occur here.
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { version } = require('../package.json');

const target = {
  'linux-x64': 'x86_64-unknown-linux-gnu',
  'darwin-arm64': 'aarch64-apple-darwin',
  'darwin-x64': 'x86_64-apple-darwin',
  'win32-x64': 'x86_64-pc-windows-msvc',
}[`${process.platform}-${process.arch}`];
const archive = path.resolve(process.argv[2] || '.');
assert(target, 'No release target matches this native runner');
const asset = `orbit-${target}.tar.gz`;
assert.equal(path.basename(archive), asset, 'Archive target must match native runner');
const stat = fs.statSync(archive);
assert(stat.isFile() && stat.size > 0 && stat.size <= 64 * 1024 * 1024, 'Unexpected archive size');
const sha256 = createHash('sha256').update(fs.readFileSync(archive)).digest('hex');

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'orbit-release-smoke-'));
try {
  const home = path.join(tmp, 'home');
  const bin = path.join(tmp, 'bin');
  const shim = path.join(bin, 'orbit.js');
  const trace = path.join(tmp, 'requests');
  fs.mkdirSync(home);
  fs.mkdirSync(bin);
  for (const name of ['install.js', 'package.json']) {
    fs.copyFileSync(path.join(__dirname, '..', name), path.join(tmp, name));
  }
  fs.copyFileSync(path.join(__dirname, '..', 'bin', 'orbit.js'), shim);
  fs.writeFileSync(path.join(tmp, 'release-assets.json'), JSON.stringify({
    version, assets: { [asset]: { size: stat.size, sha256 } },
  }));
  const env = {
    PATH: process.env.PATH, SystemRoot: process.env.SystemRoot, WINDIR: process.env.WINDIR,
    HOME: home, USERPROFILE: home, APPDATA: home, LOCALAPPDATA: home, XDG_CONFIG_HOME: home,
    TMPDIR: tmp, TMP: tmp, TEMP: tmp, NO_COLOR: '1',
    ORBIT_TEST_PLATFORM: process.platform, ORBIT_TEST_ARCH: process.arch,
    ORBIT_TEST_TMP: tmp, ORBIT_TEST_TRACE: trace, ORBIT_TEST_FIXTURE: archive,
  };
  for (const key of Object.keys(env)) if (env[key] === undefined) delete env[key];
  function run(args, purpose) {
    const result = spawnSync(process.execPath, args, {
      cwd: tmp, env, encoding: 'utf8', timeout: 90_000, maxBuffer: 128 * 1024,
    });
    if (result.error) throw result.error;
    assert.equal(result.status, 0, `${purpose} failed: ${result.stderr}`);
    return result.stdout;
  }
  run(['--require', path.join(__dirname, 'mock-https.cjs'), path.join(tmp, 'install.js')], 'Install');
  assert.equal(fs.readFileSync(trace, 'utf8'),
    `https://github.com/ziuus/orbit-tui/releases/download/v${version}/${asset}\n`);
  assert.equal(run([shim, '--version'], 'Installed version check').trim(), `orbit ${version}`);
  assert.match(run([shim, '--help'], 'Installed help check'), /\bUsage:\s+orbit\b/);
  assert.deepEqual(fs.readdirSync(home), [], 'Version/help must not write user configuration');
  fs.writeFileSync(`${archive}.sha256`, `${sha256}\n`);
  console.log(`${asset}: native install, version and help passed.`);
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
