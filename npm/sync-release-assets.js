// Run only after all release builds have uploaded their official artifacts.
// Input is the authenticated GitHub API release metadata on stdin; never log it.
const fs = require('node:fs');
const path = require('node:path');
const { version } = require('./package.json');
const MAX_ARCHIVE = 64 * 1024 * 1024;
const names = [
  'orbit-aarch64-apple-darwin.tar.gz',
  'orbit-x86_64-apple-darwin.tar.gz',
  'orbit-x86_64-pc-windows-msvc.tar.gz',
  'orbit-x86_64-unknown-linux-gnu.tar.gz',
];
const expected = process.argv[2];
try {
  if (expected !== `v${version}`) throw new Error('Tag/package version mismatch');
  const release = JSON.parse(fs.readFileSync(0, 'utf8'));
  if (release.tag_name !== expected || release.draft !== false || release.prerelease !== false)
    throw new Error('Expected a final release for the exact tag');
  if (!Array.isArray(release.assets) || release.assets.length !== names.length)
    throw new Error('Unexpected release artifact set');
  const assets = {};
  for (const name of names) {
    const matches = release.assets.filter(a => a.name === name);
    const a = matches[0];
    if (matches.length !== 1 || a.state !== 'uploaded' ||
      a.browser_download_url !== `https://github.com/ziuus/orbit-tui/releases/download/${expected}/${name}` ||
      !Number.isSafeInteger(a.size) || a.size <= 0 || a.size > MAX_ARCHIVE ||
      typeof a.digest !== 'string' || !/^sha256:[a-f0-9]{64}$/.test(a.digest))
      throw new Error(`Missing or invalid official digest/size for ${name}`);
    assets[name] = { size: a.size, sha256: a.digest.slice(7) };
  }
  fs.writeFileSync(path.join(__dirname, 'release-assets.json'),
    JSON.stringify({ version, assets }, null, 2) + '\n');
  console.log('Pinned all four official GitHub release artifact digests.');
} catch (e) {
  console.error(`Release integrity gate failed: ${e.message}`);
  process.exitCode = 1;
}
