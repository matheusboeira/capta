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

5. The push is the last step: the version goes out about three minutes later, with nothing left to approve. Check that its release has `capta-setup.exe`, `capta.exe`, `latest.txt` and `licenses.zip`.

## What the workflow does

- Builds `capta.exe` on a Windows runner.
- Runs `scripts/release.ps1`, which checks that the tag matches `Cargo.toml`, signs the executable with the update key and writes `latest.txt`, the manifest that installed copies read from `releases/latest/download/latest.txt` to find updates.
- Builds `capta-setup.exe` from `installer/capta.iss` with Inno Setup, which the runner already has.
- Packs `licenses` and `LICENSE` into `licenses.zip`: the libraries capta uses ask for their notices to go with it. The installer copies them too.
- Creates the GitHub release with `capta-setup.exe`, `capta.exe`, `latest.txt` and `licenses.zip`. Its notes are the version's entry in `CHANGELOG.md`, followed by the commits since the previous tag.

It stops without publishing if the tag does not match `Cargo.toml` or if the key does not match `assets/update-key.pub`.

## The reader

The better text reading and its extra languages are files of a release of their own, `reader-1`, which capta downloads: the reader by itself when it opens without it, the languages from the Text tab of its settings. It takes only a file with the size and the SHA-256 written in `src/domain/reader_parts.rs`, so publish the very files those numbers came from: another build of the same code has other bytes.

1. Build it with the command below, which leaves the path of your user folder out of the program. Copy `target/release/capta-reader.exe` to `capta-reader-<number>.exe` and write its size and SHA-256 in the table.

```powershell
cargo build --release --locked -p capta-reader --config "target.x86_64-pc-windows-msvc.rustflags=['--remap-path-prefix=$HOME=home']"
```

2. Push `main`, so the tag of the release points at the source of that reader.
3. Publish it before the version of capta that has that table, with the reader and the packs alone in `target/test-build/reader-parts`, where a test build looks for them:

```powershell
Compress-Archive -Path licenses, LICENSE -DestinationPath target/licenses.zip -Force
gh release create reader-1 (Get-ChildItem target/test-build/reader-parts/*) target/licenses.zip --target (git rev-parse HEAD) --latest=false --title "Reader 1" --notes "Text reading for capta, which downloads it by itself. The licenses of the models and libraries in it are in licenses.zip."
```

`--latest=false` matters: installed copies look for updates in the latest release, and this one has no `latest.txt`.

A changed file gets the next number in its name and a new row in the table. The files of a published reader stay as they are, because older copies of capta still ask for them.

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
