# Publishing a version

## What you need

- [GitHub CLI](https://cli.github.com), signed in with `gh auth login`.
- The signing key, `%USERPROFILE%\.capta\update-key.bin`. It was created once by `scripts/update-keys.ps1`, which also wrote its public half to `assets/update-key.pub`.

> [!IMPORTANT]
> Keep a copy of `%USERPROFILE%\.capta\`. Installed copies only take updates signed with that key: a new key leaves every one of them behind, to be replaced by hand.

## Steps

1. Raise `version` in `Cargo.toml`.
2. Turn `## Unreleased` in `CHANGELOG.md` into `## <version> — <date>`.
3. Commit both, then run:

```powershell
powershell -File scripts/publish.ps1
```

## What the script does

- Builds the release and signs `capta.exe` with the update key.
- Tags the commit `v<version>` and pushes the tag.
- Creates the GitHub release with two files:
  - `capta.exe`
  - `latest.txt`, the manifest that installed copies read from `releases/latest/download/latest.txt` to find updates.
- Writes the release notes from the version's entry in `CHANGELOG.md`, followed by the commits since the previous tag.

It stops before tagging if the working tree has changes, if the tag already exists or if the signature does not match `assets/update-key.pub`. It pushes only the tag, so push `main` as well.
