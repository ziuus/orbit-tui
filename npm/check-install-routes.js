// Offline consistency guard for first-party install instructions; no package install.
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const root = path.join(__dirname, '..');
const read = p => fs.readFileSync(path.join(root, p), 'utf8');
const source = 'cargo install --git https://github.com/ziuus/orbit-tui.git --locked --bin orbit';
const files = ['README.md', 'npm/bin/orbit.js', 'npm/install.js', 'src/cli.rs',
  'docs/EXTENSIONS.md', 'SPONSORS.md', '.github/ISSUE_TEMPLATE/bug_report.yml'];
for (const file of files) {
  const contents = read(file);
  assert(!/\bcargo\s+(?:install|binstall)\s+orbit-tui\b/.test(contents),
    `wrong crates.io route in ${file}`);
  assert(!/\b(?:npm\s+(?:install|i|update)|npx)\s+(?:-g\s+)?@ziuus\/orbit-tui\b/.test(contents),
    `wrong npm identity in ${file}`);
  assert(!/https:\/\/github\.com\/ziuus\/orbit(?:\.git)?(?=[\s"'`]|$)/.test(contents),
    `wrong Git repository in ${file}`);
}
for (const file of ['README.md', 'npm/bin/orbit.js', 'npm/install.js', 'src/cli.rs'])
  assert(read(file).includes(source), `missing canonical locked source route: ${file}`);
const pkg = JSON.parse(read('npm/package.json'));
assert.equal(pkg.name, '@ziuus/orbit');
assert.equal(pkg.repository.url, 'git+https://github.com/ziuus/orbit-tui.git');
assert.equal(pkg.bin.orbit, 'bin/orbit.js');
assert(read('README.md').includes('https://github.com/ziuus/orbit-tui/releases/latest'));
assert(read('docs/EXTENSIONS.md').includes('git clone https://github.com/ziuus/orbit-tui.git'));
assert(read('npm/install.js').includes('https://github.com/ziuus/orbit-tui/releases/download/v'));
console.log('Install route identities consistent across README, package, shim, source hints and issue template.');

// Exercise the actual shim in a disposable directory without the installer or
// binary. This takes the real missing-binary error branch without any network.
const os = require('node:os');
const { spawnSync } = require('node:child_process');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'orbit-install-route-'));
try {
  const bin = path.join(tmp, 'bin');
  fs.mkdirSync(bin);
  const shim = path.join(bin, 'orbit.js');
  fs.copyFileSync(path.join(root, 'npm/bin/orbit.js'), shim);
  const result = spawnSync(process.execPath, [shim], { encoding: 'utf8' });
  assert.equal(result.status, 1);
  assert(result.stderr.includes('npm install -g @ziuus/orbit`'));
  assert(!result.stderr.includes('@ziuus/orbit-tui'));
  assert(result.stderr.includes(source));
  console.log('Missing-binary shim: exit 1, correct npm and Cargo hints, no installer/network.');
} finally {
  fs.rmSync(tmp, { recursive: true, force: true });
}
