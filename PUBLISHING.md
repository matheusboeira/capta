# Publishing a version

A version is published by the [Release workflow](.github/workflows/release.yml) when its tag is pushed.

## Steps

1. Raise `version` in `Cargo.toml`.
2. Change the three lines of `news` in `src/domain/texts.rs`, in both languages: the About tab shows them as what is new in this version.
3. Turn `## Unreleased` in `CHANGELOG.md` into `## <version> — <date>`.
4. Commit, then tag and push:

```powershell
git tag v0.8.2
git push origin main v0.8.2
```

5. The push is the last step: the version goes out about three minutes later, with nothing left to approve. Check that its release has `capta-setup.exe`, `capta.exe` and `latest.txt`.

## What the workflow does

- Builds `capta.exe` on a Windows runner.
- Runs `scripts/release.ps1`, which checks that the tag matches `Cargo.toml`, signs the executable with the update key and writes `latest.txt`, the manifest that installed copies read from `releases/latest/download/latest.txt` to find updates.
- Builds `capta-setup.exe` from `installer/capta.iss` with Inno Setup, which the runner already has.
- Creates the GitHub release with `capta-setup.exe`, `capta.exe` and `latest.txt`. Its notes are the version's entry in `CHANGELOG.md`, followed by the commits since the previous tag.

It stops without publishing if the tag does not match `Cargo.toml` or if the key does not match `assets/update-key.pub`.

## The update key

The key is `%USERPROFILE%\.capta\update-key.bin`, created once by `scripts/update-keys.ps1`, which also wrote its public half to `assets/update-key.pub`. The workflow gets it from the `UPDATE_KEY` secret of the `release` environment.

> [!IMPORTANT]
> Keep a copy of `%USERPROFILE%\.capta\` off this computer. Installed copies only take updates signed with that key: a new key leaves every one of them behind, to be replaced by hand.

The `release` environment is set up once, in the repository's Settings > Environments:

- **Deployment branches and tags:** selected tags only, with the rule `v*`.
- **Secret `UPDATE_KEY`:** the key in Base64. From PowerShell, with the GitHub CLI:

```powershell
$key = [Convert]::ToBase64String([IO.File]::ReadAllBytes("$env:USERPROFILE\.capta\update-key.bin"))
gh secret set UPDATE_KEY --env release --repo matheusboeira/capta --body $key
```

Pass the key with `--body`: piped from Windows PowerShell 5.1, it reached GitHub as invalid Base64.
