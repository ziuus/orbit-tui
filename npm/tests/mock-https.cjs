const { EventEmitter } = require('node:events');
const fs = require('node:fs');
const https = require('node:https');
const os = require('node:os');
Object.defineProperty(process,'platform',{value:process.env.ORBIT_TEST_PLATFORM});
Object.defineProperty(process,'arch',{value:process.env.ORBIT_TEST_ARCH});
os.tmpdir=()=>process.env.ORBIT_TEST_TMP;
https.get=(url,options,cb)=>{
  const u=String(url);
  fs.appendFileSync(process.env.ORBIT_TEST_TRACE,u+'\n');
  const res=new EventEmitter();
  res.resume=()=>{};
  res.destroy=()=>{};
  const req=new EventEmitter();
  process.nextTick(()=>{
    const fixture=process.env.ORBIT_TEST_FIXTURE;
    const bytes=fixture?fs.readFileSync(fixture):Buffer.alloc(0);
    res.statusCode=Number(process.env.ORBIT_TEST_HTTP||200);
    res.headers={'content-length':process.env.ORBIT_TEST_LENGTH||String(bytes.length)};
    cb(res);
    if(res.statusCode===200){res.emit('data',bytes);res.emit('end');}
    req.emit('close');
  });
  return req;
};
// Any accidental non-mocked HTTP path is denied. No external network calls.
require('node:http').get=()=>{throw new Error('Unexpected HTTP')};
require('node:http').request=()=>{throw new Error('Unexpected HTTP')};
https.request=()=>{throw new Error('Unexpected HTTPS request')};
// Regression guard for GNU tar's C: drive-letter interpretation. Keep real
// archive operations; assert that every tar invocation uses a relative name
// within the isolated staging directory rather than a drive-qualified path.
if (process.env.ORBIT_TEST_TAR_TRACE) {
  const assert = require('node:assert/strict');
  const path = require('node:path');
  const cp = require('node:child_process');
  const realExec = cp.execFileSync;
  cp.execFileSync = (file, args, options) => {
    if (file === 'tar') {
      assert.equal(args[1], 'release.tar.gz', 'tar archive must be a relative basename');
      assert.match(path.basename(options.cwd || ''), /^\.orbit-stage-/);
      fs.appendFileSync(process.env.ORBIT_TEST_TAR_TRACE, args[0] + '\n');
    }
    return realExec(file, args, options);
  };
}
