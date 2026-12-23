# Space Trucking (VRChat)

A freighter, a rack that is too small, and a trader who won't say what he wants out loud. One to four people load it together, keep the cargo in one piece, and barter it for things to put on the cabin wall.

This is the first slice: one ship, one harbour, one trader. It has to prove that hauling and bartering work in VR. Everything in it is made in code until Cor models something better.

- [docs/PLAYTEST.md](docs/PLAYTEST.md) - what works, what is untested, and how to check
- [docs/SLICE.md](docs/SLICE.md) - what the slice is and what each player decides
- [docs/ART.md](docs/ART.md) - how the models, light and sounds are made, and how to replace one
- [docs/RESEARCH.md](docs/RESEARCH.md) - what it's based on, and which parts are guesses

## Development

Requires Unity 2022.3.22f1 (see `ProjectSettings/ProjectVersion.txt`) via a VPM
client (prefer [ALCOM](https://vrc-get.anatawa12.com/en/alcom/)).
Requires [.NET SDK](https://dotnet.microsoft.com/download) 11 for headless checks.

The scene is built from code: **Tools > Space Trucking > Build the world**.
Never edit it by hand.

Test (editor): Window > General > Test Runner, EditMode tab

```bash
scripts/check-meta.sh          # every visible file has a committed .meta
scripts/check-manifests.py     # package.json sanity across Packages/
scripts/format.sh --check      # dotnet-format over the CI-visible C#
scripts/test.sh                # headless NUnit run of Runtime/Core + Tests
scripts/build-packages.sh      # VPM .zip + .unitypackage per package -> dist/
```

### Advanced

Pre-commit hook and git filters: `scripts/setup-git.sh` (runs the meta and
manifest checks)

Release:

1. Bump `version` in the package's `package.json`
2. Commit and push
3. Push a tag named for that version (`v` and the number) — CI makes the GitHub release and attaches the `.zip`
   and `.unitypackage` for every package whose version matches the tag
4. Once per repository: add it to your listing's `githubRepos`
   ([CassidyPrather/vpm](https://github.com/CassidyPrather/vpm)), and give it
   a `VPM_DISPATCH_TOKEN` secret (that repository's README says what kind).
   The release job then asks the listing to rebuild as soon as the assets are
   up. Without the secret the release still publishes, with a warning, and
   the listing has to be rebuilt by hand from its Actions tab

## Legal

Copyright 2026 Cassidy Prather <cassidy@wirenook.net>

Everything in this repository henceforth is licensed under
[AGPLv3](https://www.gnu.org/licenses/agpl-3.0.html) (See `LICENSE`) unless
otherwise specified.

As a special exception, the copyright holders give permission to link this
Program with the VRChat SDK and with Unity Technologies' proprietary engine
components, and to convey the resulting work under terms of your choice,
provided that you also convey the Corresponding Source of this Program under
the terms of the GNU Affero General Public License version 3 in all other
respects. (This exception also in `LICENSE_ADDENDUM`.)

## Credits

Made from [vpm-package-template](https://github.com/CassidyPrather/vpm-package-template),
descended from https://github.com/vrchat-community/template-package
([VRCHAT DISTRO LICENSE FILE](https://github.com/vrchat-community/template-package/blob/d9cf13fe9f56867cbf7315a4dbbf1901bc1537ec/Packages/com.vrchat.core.bootstrap/License.md))

Vendored third-party material is inventoried in [CREDITS.md](CREDITS.md).
