const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const assert = require('node:assert/strict');
const { spawnSync } = require('node:child_process');
const npm = path.join(__dirname, '..');
const pinned = require('../release-assets.json');
const { version } = require('../package.json');
const tag = `v${version}`;
assert.equal(pinned.version, version);
function fresh() {
  return {
    tag_name: tag, draft: false, prerelease: false,
    assets: Object.entries(pinned.assets).map(([name, a]) => ({
      name, size: a.size, digest: `sha256:${a.sha256}`, state: 'uploaded',
      browser_download_url: `https://github.com/ziuus/orbit-tui/releases/download/${tag}/${name}`,
    })),
  };
}
const cases = [
  ['valid', () => {}, true],
  ['missing digest', x => delete x.assets[0].digest, false],
  ['extra asset', x => x.assets.push(x.assets[0]), false],
  ['wrong tag', x => x.tag_name = 'v9.9.9', false],
  ['draft', x => x.draft = true, false],
  ['missing final flag', x => delete x.prerelease, false],
  ['wrong repository URL', x => x.assets[0].browser_download_url = 'https://example.invalid/a', false],
  ['invalid size', x => x.assets[0].size = 999999999, false],
  ['duplicate asset', x => x.assets[1] = x.assets[0], false],
  ['not uploaded', x => x.assets[0].state = 'new', false],
];
for (const [name, mutate, pass] of cases) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(),'orbit-manifest-'));
  try {
    for (const f of ['sync-release-assets.js','package.json']) fs.copyFileSync(path.join(npm,f),path.join(tmp,f));
    const data = fresh(); mutate(data);
    const r = spawnSync(process.execPath,[path.join(tmp,'sync-release-assets.js'),tag],{input:JSON.stringify(data),encoding:'utf8'});
    assert.equal(r.status,pass?0:1,r.stderr);
    const out = path.join(tmp,'release-assets.json');
    if (pass) assert.deepEqual(JSON.parse(fs.readFileSync(out,'utf8')), pinned);
    else assert(!fs.existsSync(out));
    console.log(`manifest fixture ${name}: PASS`);
  } finally { fs.rmSync(tmp,{recursive:true,force:true}); }
}
