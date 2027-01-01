// Downloads the exact prebuilt Orbit artifact pinned in this npm package.
// Supported combinations match .github/workflows/release.yml.
const fs = require('fs');
const path = require('path');
const https = require('https');
const crypto = require('crypto');
const { execFileSync } = require('child_process');

const { version } = require('./package.json');
const pinned = require('./release-assets.json');
const TARGET_MAP = {
  linux: { x64: 'x86_64-unknown-linux-gnu' },
  darwin: { x64: 'x86_64-apple-darwin', arm64: 'aarch64-apple-darwin' },
  win32: { x64: 'x86_64-pc-windows-msvc' },
};
const TARGET = TARGET_MAP[process.platform]?.[process.arch];
const FROM_SOURCE = 'cargo install --git https://github.com/ziuus/orbit-tui.git --locked --bin orbit';
const MAX_ARCHIVE = 64 * 1024 * 1024;
const MAX_BINARY = 96 * 1024 * 1024;

if (!TARGET) {
  console.error(`orbit: no prebuilt binary for ${process.platform}-${process.arch}.`);
  console.error(`orbit: build it yourself with:  ${FROM_SOURCE}`);
  process.exit(1);
}

const isWin = process.platform === 'win32';
const ASSET = `orbit-${TARGET}.tar.gz`;
const URL = `https://github.com/ziuus/orbit-tui/releases/download/v${version}/${ASSET}`;

function permittedDownloadUrl(url) {
  const target = new URLClass(url);
  return target.protocol === 'https:' && !target.username && !target.password &&
    (!target.port || target.port === '443') &&
    ['github.com', 'release-assets.githubusercontent.com', 'objects.githubusercontent.com'].includes(target.hostname);
}
const URLClass = require('node:url').URL;

function download(url, expected, hops = 0) {
  return new Promise((resolve, reject) => {
    if (hops > 5 || !permittedDownloadUrl(url)) return reject(new Error('Unexpected release download redirect'));
    const MAX_TIME = 60_000;
    let timer;
    let settled = false;
    const succeed = value => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      resolve(value);
    };
    const fail = err => {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      reject(err);
    };
    const req = https.get(url, { headers: { 'user-agent': `@ziuus/orbit/${version}` } }, (res) => {
      if (res.statusCode >= 300 && res.statusCode < 400 && res.headers.location) {
        // Adopt the next bounded request without reading a redirect body.
        succeed(download(res.headers.location, expected, hops + 1));
        res.destroy();
        return;
      }
      if (res.statusCode !== 200) {
        fail(new Error(`HTTP ${res.statusCode} for release artifact`));
        res.destroy();
        return;
      }
      const length = res.headers['content-length'];
      if (length !== undefined && (!/^\d+$/.test(String(length)) || Number(length) !== expected.size)) {
        fail(new Error('Release archive size header mismatch'));
        res.destroy();
        return;
      }
      const chunks = [];
      let received = 0;
      res.on('data', (chunk) => {
        if (settled) return;
        received += chunk.length;
        if (received > expected.size) {
          fail(new Error('Release archive exceeds pinned size'));
          res.destroy();
          return;
        }
        chunks.push(chunk);
      });
      res.on('end', () => {
        if (received !== expected.size) return fail(new Error('Release archive size mismatch'));
        succeed(Buffer.concat(chunks, received));
      });
      res.on('aborted', () => fail(new Error('Release download aborted')));
      res.on('error', fail);
    });
    timer = setTimeout(() => {
      const err = new Error('Release download timed out');
      fail(err);
      req.destroy(err);
    }, MAX_TIME);
    req.on('error', fail);
  });
}

(async () => {
  const expected = pinned.assets?.[ASSET];
  if (pinned.version !== version || !expected ||
      !Number.isSafeInteger(expected.size) || expected.size <= 0 || expected.size > MAX_ARCHIVE ||
      typeof expected.sha256 !== 'string' || !/^[a-f0-9]{64}$/.test(expected.sha256))
    throw new Error('Missing pinned release digest for this package version/target');

  const binDir = path.join(__dirname, 'bin');
  const dest = path.join(binDir, isWin ? 'orbit-bin.exe' : 'orbit-bin');
  fs.mkdirSync(binDir, { recursive: true });
  console.error(`orbit: fetching ${ASSET}`);
  const bytes = await download(URL, expected);
  const hash = crypto.createHash('sha256').update(bytes).digest('hex');
  if (hash !== expected.sha256) throw new Error('Release archive SHA-256 mismatch');

  // All archive operations follow SHA-256 and size verification. Never extract
  // archive paths into binDir: list exactly one regular member, stream only its
  // bytes, and create the staged regular file ourselves.
  const stage = fs.mkdtempSync(path.join(binDir, '.orbit-stage-'));
  try {
    const archive = path.join(stage, 'release.tar.gz');
    const binName = isWin ? 'orbit.exe' : 'orbit';
    const candidate = path.join(stage, binName);
    fs.writeFileSync(archive, bytes, { flag: 'wx', mode: 0o600 });
    // GNU tar treats a drive-qualified path (C:...) as a remote archive.
    // Use a fixed relative name in the private stage for GNU and BSD tar.
    const tarOptions = { cwd: stage, timeout: 30_000 };
    const archiveName = path.basename(archive);
    const list = execFileSync('tar', ['-tzf', archiveName], { ...tarOptions, encoding: 'utf8', maxBuffer: 65_536 });
    const verbose = execFileSync('tar', ['-tvzf', archiveName], { ...tarOptions, encoding: 'utf8', maxBuffer: 65_536 });
    // Exact single archive member, no paths, directories, symlinks or hardlinks.
    if (list.replace(/\r\n/g, '\n') !== binName + '\n' ||
        !verbose.startsWith('-') || verbose.trimEnd().split(/\r?\n/).length !== 1)
      throw new Error('Unexpected release archive layout (expected one regular binary)');
    const binary = execFileSync('tar', ['-xOzf', archiveName, binName],
      { ...tarOptions, maxBuffer: MAX_BINARY });
    if (!binary.length || binary.length > MAX_BINARY) throw new Error('Invalid release binary size');
    fs.writeFileSync(candidate, binary, { flag: 'wx', mode: 0o755 });
    fs.chmodSync(candidate, 0o755);
    const actual = execFileSync(candidate, ['--version'], {
      encoding: 'utf8', timeout: 10_000, maxBuffer: 4096,
    }).trim();
    if (actual !== `orbit ${version}`) throw new Error('Release binary version mismatch');
    // Same-directory staged rename only after verification; a failed rename
    // does not remove the previous install. Native replacement tested by CI gate.
    fs.renameSync(candidate, dest);
  } finally {
    fs.rmSync(stage, { recursive: true, force: true });
  }
  console.error('orbit: installed — run `orbit`');
})().catch((err) => {
  console.error(`orbit: install failed — ${err.message}`);
  console.error(`orbit: build from source instead:  ${FROM_SOURCE}`);
  process.exitCode = 1;
});
