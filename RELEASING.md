# Releasing

A release is a tag: pushing `vX.Y.Z` runs [the release workflow](.github/workflows/release.yml). The workflow:

1. checks that the tag is the version in `Cargo.toml` and that `CHANGELOG.md` has a section for it;
2. runs the tests, including one against a real mumble-server;
3. publishes the crate to crates.io;
4. makes the GitHub release, with that CHANGELOG section as its notes.

A version with a suffix (`v0.2.0-rc.1`) becomes a pre-release.

## Steps

```sh
# 1. on main, up to date and green
git switch main && git pull

# 2. the version in Cargo.toml (cargo updates Cargo.lock), and in CHANGELOG.md:
#    rename "## [Unreleased]" to "## [0.2.0] - YYYY-MM-DD", add a new empty "## [Unreleased]" above it,
#    and update the links at the bottom
$EDITOR Cargo.toml CHANGELOG.md
cargo check

git commit -am "Release 0.2.0"
git push

# 3. the tag; the workflow does the rest
git tag -a v0.2.0 -m "mumble-ice 0.2.0"
git push origin v0.2.0
```

If the workflow fails before it publishes, fix the problem and move the tag:

```sh
git tag -d v0.2.0
git push origin :v0.2.0
# then tag and push again
```

Once a version is on crates.io, it can't be published again: release the fix as the next version.
`cargo yank --version X.Y.Z` hides a broken one from new users.

## One-time setup

- **GitHub:** create an environment named `release` (Settings → Environments). It can be limited to `v*`
  tags, and it can require you to approve each run.
- **crates.io, the first release.** Trusted publishing works only for a crate that already exists, so:
  - either publish 0.1.0 by hand: `cargo publish` with your own token;
  - or create an API token with the `publish-new` scope for `mumble-ice` and add it as the secret
    `CARGO_REGISTRY_TOKEN` of the `release` environment.
- **crates.io, after the first release:** on crates.io open the crate's Settings → Trusted Publishing and add:
  - repository `thejoeejoee/mumble-ice`;
  - workflow `release.yml`;
  - environment `release`.

  Then delete the `CARGO_REGISTRY_TOKEN` secret. The workflow uses trusted publishing when that secret isn't
  set, so no long-lived token is left.
