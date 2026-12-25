# Release readiness gate

This document is a verification plan, **not authorization to tag or publish**.

## Package identity and version

- Canonical source: https://github.com/ziuus/orbit-tui. The unscoped crates.io `orbit-tui` package points to another project; never publish or install that bare crate. The npm identity is `@ziuus/orbit`, its command `orbit`, the Arch identity is `orbit-tui-bin`, and the canonical Homebrew tap is `ziuus/tap/orbit`.
- Verify the proposed version is unused both as a GitHub tag/release and in the npm registry. At version-preparation time change `Cargo.toml`, refresh the `orbit-tui` entry in `Cargo.lock`, run `node npm/sync-version.js <version>`, and compare exact package metadata, the prospective tag `v<version>`, and native binary output. Do not reuse a published version.
- The npm install manifest must agree on the same version. The checked-in `npm/release-assets.json` is exact metadata for existing v0.11.17; a new version stays closed until its *new* official digest manifest has been generated. An old package cannot be silently republished.

## Local no-publication tests

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --locked
node npm/check-install-routes.js
python3 npm/tests/installer-proof.py
node npm/tests/manifest-proof.js
```

The installer proof runs actual installer JS on Linux with mocked HTTPS, actual GNU tar, harmless local synthetic executables, and synthetic platform values for macOS and Windows. It tests address/target selection, missing/corrupt archive and digest, layout, nonregular members, wrong version, failed execution, and preservation of a pre-existing binary. It does not establish native macOS or Windows behavior, network reliability, signing or actual release binary safety.

Package the candidate in a disposable checkout with the workflow's README and LICENSE copies and run `npm --offline pack --dry-run --ignore-scripts --json`. Check that only `package.json`, `README.md`, `LICENSE`, `bin/orbit.js`, `install.js`, and `release-assets.json` are packed. No package scripts or install. Check that the package version and all four pinned digests match the exact intended release.

## Native candidate acceptance before authorizing publication

For each target use an appropriate native machine/runner (cross-compiled artifacts alone are insufficient):

| Target | Archive name | Exact member |
| --- | --- | --- |
| Linux x64 | orbit-x86_64-unknown-linux-gnu.tar.gz | orbit |
| macOS Intel | orbit-x86_64-apple-darwin.tar.gz | orbit |
| macOS Apple Silicon | orbit-aarch64-apple-darwin.tar.gz | orbit |
| Windows x64 | orbit-x86_64-pc-windows-msvc.tar.gz | orbit.exe |

Build from the exact candidate commit with `cargo build --release --locked --target <target>`. Prepare only internal candidate archives before a tag. Record SHA-256 and byte size, inspect single expected regular member, and test native tar list/stream output. Run `--version` on locally built, verified candidate only; exact expected `orbit <version>`. Test the npm shim/installer in disposable directory with synthetic fixture/pinned digest and mock transport, including fresh install, wrong digest, malformed archive, wrong/nonzero version, existing binary preservation and native atomic replacement failure. Verify Windows locked executable behavior and both mac architectures; do not delete a previous install to force replacement. Test actual UI only with synthetic config and demonstrably denied external networking; ordinary runtime may use network services.

The existing release workflow may be run manually on a branch to build/upload Actions artifacts only (no tag-publish). Do not dispatch a publishing tag run or incur costs without authorizing the release. Native runtime smoke evidence is currently outstanding unless explicitly recorded.

## Official release digest gate

After all four artifact uploads finish for the approved tag, the npm publish job obtains exact-tag release metadata via GitHub's authenticated API using read-only workflow credentials. `npm/sync-release-assets.js` checks exact tag, final release status, exactly four named assets, uploaded state, canonical GitHub URLs, bounded positive sizes, and official SHA-256 digest for each. A missing/mismatched field aborts before npm publication; do not log the token. The generated pinned manifest is included in the wrapper; install verifies size and SHA-256 before tar or executing any downloaded bytes. No trust-on-first-use or runtime registry search.

The installer validates a single regular archive member and streams its bytes rather than extracting filesystem paths. It writes a private staged candidate, checks exact native version under timeout, and only then replaces the final binary; previous good binary survives prior failures. Download and staged stdout limits are bounded. This is integrity pinning to the approved GitHub release via npm package trust, not independent code signing, platform notarization, or a substitute for reviewing the source.

After owner-approved release, verify exact tag/commit, four GitHub asset digest/size/contents, npm tarball integrity/manifest and actual native install receipts on each platform, then update AUR PKGBUILD and Homebrew formulas with corresponding version and SHA-256. Never claim current old published packages contain new fixes. Do not modify unrelated crates.io package, AUR or Homebrew before verified release.
