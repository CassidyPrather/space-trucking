---
name: space-trucking-vrc
description: The VRChat slice of Space Trucking — engine-free haul rules, UdonSharp glue, and a scene, models and sounds all built from code; world flavor of Cassidy's vpm-package-template
---

# space-trucking-vrc

Unity 2022.3 project at the repository root (the "main project", which is the
dev harness) with redistributable VPM packages as directories under
`Packages/`. The VRChat SDK arrives through the vendored bootstrapper on first
editor open and never enters git. Code is AGPL-3.0-or-later with the
VRChat/Unity linking exception in `LICENSE_ADDENDUM`.

## Repo Map

- `art/` — Python that makes every model, texture, baked light and sound. [docs/ART.md](docs/ART.md) says how.
- `Assets/SpaceTrucking/` — the generated scene and materials. Output of the builder; never edit it.
- `Packages/net.wirenook.space-trucking/` — the game:
  - `Runtime/Core/HaulRules.cs` — the whole game over one `int[]`. `Runtime/Core/ShipLayout.cs` — every dimension.
  - `Runtime/HaulGame.cs` — the one synced object; asks the rules, decides nothing. `CargoGrip`, `LongBody`, `HaulButton`, `HaulView` — hands, long pieces, presses, looks. `TraderFace` — the trader's feelings. `Scenery` — what sways, and what passes the windows.
  - `Editor/WorldBuilder.cs` — Tools > Space Trucking > Build the world. `ArtKit` (models and materials), `SetKit` (what stands where), `LightKit` (probes, reflections, bloom) and `ArtImport` (import settings) help it.
  - `Art/`, `Sound/` — made by `art/`; replace a file by one of the same name, never edit `things.json` by hand.
  - `Tests/Editor/HaulSim.cs` — simulated crews over a bad network; `HaulPlayTests.cs` — the gates below.
- `Packages/com.vrchat.core.bootstrap/` — VRChat's resolver bootstrapper, vendored byte-for-byte. Don't touch.
- `Packages/vpm-manifest.json` — the main project's VPM dependencies. Holds the VRChat Worlds SDK. Edit it with a VPM client (ALCOM / `vrc-get`), not by hand.
- `Packages/.gitignore` — allowlist inversion keeping resolver-installed packages out of git. Load-bearing.
- `ProjectSettings/` — pinned Unity project configuration (`ProjectVersion.txt` names the editor build).
- `scripts/` — the checks and builds; CI runs these same scripts, nothing else.
- `.github/workflows/ci-cd.yml` — lint-and-test on push/PR, package publish on release.
- `.githooks/pre-commit` — the fast checks; opt in with `scripts/setup-git.sh`, which also sets the filter that keeps a setting the editor flips on its own out of `ProjectSettings.asset` diffs. It refuses a scene with NDMF's hidden activator in it; `Assets/DevTools/Editor/SceneSaveTidy.cs` keeps that object out of saved scenes.
- `Website/index.html` — placeholder package page; unthemed, unpublished, awaiting a future pass.
- `CREDITS.md` — intake ledger for everything third-party.

## Commands

```bash
scripts/check-meta.sh          # every visible file has a committed .meta
scripts/check-manifests.py     # package.json sanity across Packages/
scripts/format.sh --check      # dotnet-format over the CI-visible C#
scripts/test.sh                # headless NUnit run of Runtime/Core + Tests
scripts/build-packages.sh      # VPM .zip + .unitypackage per package -> dist/
```

## The SDK Boundary

- The VRChat SDK and Unity are proprietary; the repository must stay clonable,
  checkable, and testable without either installed.
- `Packages/*/Runtime/Core/` is engine-free C#. `scripts/test.sh` compiles it
  with plain dotnet against NUnit alone, so a `using UnityEngine` in Core is a
  CI failure, not a style nit. Engine and SDK glue lives outside Core and is
  exercised in the editor instead.
- Tests use classic NUnit asserts only: the same files must pass `dotnet test`
  and the editor's Test Runner, and the classic API is the overlap.
- Never weaken the `Packages/.gitignore` allowlist; it is what makes committing
  non-redistributable material structurally impossible.

## UdonSharp

- `HaulRules` and `ShipLayout` compile twice, as C# and as Udon. No static fields, structs, generic collections, `?.`, local functions, exceptions, overloads or recursion.
- Keep behaviours thin. Anything that decides something belongs in `HaulRules`, where a test can reach it.
- Public methods that must not be called over the network start with `_`.

## Design Rules

- No words anywhere a player can see: VRChat's crowd shares no language. Give pickups and buttons a single space as their label, because an empty one shows a default.
- No state by colour alone. Amber means "put your hand here" and nothing else.
- Every rule must clearly move the result of some simulated crew (aim for 10%) or be deleted, and every bad habit must cost a crew at least 10%. `HaulPlayTests` checks both. Tune the rules, never the margins.
- Never move the floor under someone in a headset.

## House Rules

- Every asset gets a `CREDITS.md` line at intake — source, author, license, URL. CC0 first.
- No Synty or other store assets, not even privately, and no generated pictures. The art is made in code until Cor models something better; a file of hers with the same name wins.
- Unity editor stays on 2022.3.22f1, the version VRChat supports. Runtime Unity packages in `Packages/manifest.json` (Timeline, TextMeshPro, AI Navigation, uGUI) stay at the versions the VRChat client ships. Only editor-only tooling (IDE integrations, Test Framework) tracks the latest.
- An agent works in the open editor through [UnityMCP](https://github.com/isuzu-shiranui/UnityMCP) (`jp.shiranui-isuzu.unity-mcp`, pinned in `Packages/manifest.json`): `isuzu-unity-cli tools --search <words>` finds a tool, `isuzu-unity-cli call <tool>` runs it, and `isuzu-unity-cli verify` recompiles and lists the errors.
- Version lives in `package.json`; a release publishes every package whose version matches the tag.
- `main` is the only long-lived branch. Commit to it; work that runs beside other work (a cloud session, a parallel task) goes on a short-lived branch of its own and comes back by pull request, and GitHub deletes the branch once it is merged.
- The linking exception in `LICENSE_ADDENDUM` is load-bearing legal text. Don't reword it casually.
