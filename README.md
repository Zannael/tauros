<p align="center"><img src="assets/brand/logo.avif" alt="Tauros logo" width="160"></p>

# Tauros

All-in-one Pokémon ROM hack editor: a Tauri app with a common semantic model,
domain tools exposed over MCP for agents, swappable decomp connectors and an
integrated mGBA preview. Personal project, planned for a possible open-source release.

See the [specification](romhack-editor-reuse-plan.md), the [roadmap](roadmap/TODO.md)
and [verified facts and decisions](roadmap/docs/master.md).

## Status

Phase 1 (model and Gen 3 connector) is complete as a Rust library with tests.
Phase 2 is complete: the minimal Tauri emulator window supports ROM playback
and a chosen map start, verified by the integration test and the Owner's manual check.

What works, on a pokeemerald-expansion 1.16.4 project:

- **Semantic model and connector contract** (`crates/model`): trainers, maps,
  events, scenes and flags, applied as change sets with a provenance label.
- **Lossless read/write** (`crates/connector-gen3`): trainers and parties
  (`trainers.party`), maps, layouts and events in Porymap's JSON format, scripts via
  Poryscript and flag allocation. Reading and rewriting every trainer, map and scene
  unchanged touches no file; an edit changes only its own lines.
- **Snapshot before every write**: each change set is an automatic git commit in
  the game project, so it can be undone.
- **Builds** in a hardened Docker toolchain (no network, no root): incremental
  `make`, structured build errors with file and line, and the expansion's test
  runner with parsed results.
- **End-to-end check**: a trainer changed from Rust builds into a ROM that differs
  from the base ROM only in that trainer's level byte
  (`crates/connector-gen3/tests/phase1_integration.rs`).

Additional Gen 3 capabilities:

- **New trainers**: `UpsertTrainer` appends a `TRAINER_` constant and party block
  in one snapshot-guarded transaction. Existing ids stay unchanged; allocation is
  bounded by `MAX_TRAINERS_COUNT_EMERALD` (nine free slots in the pinned base).
- **Static preflight**: `Connector::validate`, `apply` and the Gen 3 build path
  check the cumulative map state: padded map size, object template capacity,
  NPC pressure in spawn windows and estimated palette pressure. Existing NPC
  pressure at connector open, flag-dependent visibility and palette uncertainty
  produce warnings; new/worsened unconditional NPC overflow is rejected.
  Warnings require runtime judgement: scripts, walkability and moving NPCs are
  not simulated. Item ids and metatile behaviour tables remain read-only in the model;
  edits to their numeric ids after connector open are checked before writing/building
  to prevent renumbering existing items or reusing live metatile behaviours.

Available in Phase 2:

- **Headless emulator** (`crates/emu`): an `Emulator` trait (load ROM, run frames,
  RGBA framebuffer, buttons, stereo audio, savestates, memory reads and writes)
  and its libmgba 0.10.5 implementation.
  Tested with an original probe cartridge (`crates/emu/tests/probe/probe.s`) and
  with the user-built pokeemerald-expansion ROM.
- **Boot into a map** (`crates/connector-gen3/src/boot.rs`): starts a built ROM
  at a named map and position with chosen flags set, through the game's
  own callbacks, and checks the result in RAM. The desktop worker uses this same
  path before streaming frames to the window.
- **Tauri player** (`crates/app`): RGBA canvas, keyboard, Web Audio, pause when
  hidden, ROM file picker and CLI launch. The Phase 2 integration test follows
  CLI selection through project loading, boot and the actual Tauri frame channel,
  for two distinct maps.

What is missing:

- Creating maps and resizing layouts from the MCP tools or the app (the model and the Gen 3 connector support both, G3-010).
- Voice desktop acceptance (`AGT-004`), the pre-editor UX/UI cleanup (`APP-006`), API-key authentication for Claude, Codex and Gemini (`AGT-005`, `AGT-009`), graphics (`GFX-*`), map editing in the app (`APP-009`; the read-only map viewer is `APP-001`), trainer and scene forms (`APP-002`), the beta integration (`APP-005`), provenance export (`PROV-001`) and connectors for other generations (`GB-*`, `NDS-*`).

Available in Phase 3 (complete) & Phase 4 (in progress):

- **Domain & emulator MCP server** (`crates/mcp`, `crates/app/src/bin/tauros-mcp-project.rs`):
  exposes `tauros_status`, `create_trainer`, `place_npc`, `add_scene`, `build`,
  `run_test`, `emu_boot`, `emu_press_input`, `emu_screenshot`, `emu_save_state`,
  `emu_load_state`, `emu_assert_ram` and `run_verification` (`VER-001` inert specs
  with `shift`/`wrong_value`/`cold_boot`/`base_rom` counterfactuals). `tauros-mcp-project`
  wires a real Gen 3 project and libmgba emulator over stdio with automatic ROM/`.sym`
  reload after `build`. `build` and `run_test` return bounded results so every
  agent can read them inline: outcome, ROM hash and paths, error and warning
  counts, every error (up to 50) and up to 20 distinct warnings, and for tests the
  failing cases first (up to 50, only failures keep shortened output) with full
  totals. A real Emerald build result went from 66 KB (413 warnings) to about 4 KB.
- **Read-only MCP inspection** (MCP-005) works in the app chat and on the
  project stdio server. `describe` reports the project's game capabilities,
  entity schemas and constant vocabularies. Use `describe` with
  `{"vocabulary":"weather","contains":"snow"}` to look up constants.
  `query` returns a page of matching IDs, and `get` reads an exact ID in that
  kind. For example, query with
  `{"kind":"trainer","filter":[{"op":"contains","field":"id","value":"DIRECTOR"}]}`.
  Filters combine with AND and support exact JSON equality and
  case-insensitive substring matching on text, including dotted paths such as
  `party.members.0.level`. Follow `next_offset` for more results. Parties,
  members, events and map connections are queryable alongside their parent
  entities. Event and party member IDs include a zero-based index.
- **Source inspection** uses `search_source` for literal line matches and
  `read_source` for pages of UTF-8 bytes from a project-relative source file.
  A match includes its path, line number and byte offset. Search covers tracked
  and unignored source files. Reads accept regular files up to 2 MiB. Git
  metadata, traversal, symlinks and hardlinks are rejected. The read-only tools
  require no shell call or project snapshot.

- **Phase 3 director's scene end-to-end test** (`crates/app/tests/phase3_director_scene.rs`):
  creates a 3-Pokémon trainer, Poryscript scene with atomic flag allocation and
  no-whiteout battle (`B_FLAG_NO_WHITEOUT = FLAG_TEMP_1`), places the NPC, builds
  in the hardened Docker container, boots mGBA to the scene and proves the lost
  battle without whiteout via `run_verification` (`verdict: PROVEN`).
- **Swappable agent bridge & TypeScript Agent SDK sidecar** (`crates/agent-bridge`,
  `sidecar/claude-agent-sdk/`, `crates/app/src/mcp_host.rs`): vendor-independent
  `AgentBridge` trait, supervised Node.js sidecar wrapping `@anthropic-ai/claude-agent-sdk`
  (`AuthMode::HostSignIn` per RES-002; no credentials collected or stored), and
  `InProcessMcpHost` connecting the sidecar to the in-process `TaurosServer` over a
  private local Unix domain socket.
- **Non-destructive change history & undo** (`crates/app/src/history.rs`): lists
  G3-001 commits with provenance/origin and restores any snapshot without losing
  prior history.

## External sources

This repository contains only original code and documentation. Everything that
comes from elsewhere is fetched onto the user's machine, outside the repository,
and is never committed or pushed: not here, and not back to its upstream.

| Kind | Examples | Location | Rule |
| --- | --- | --- | --- |
| Game projects (decomp bases) | pokeemerald-expansion, pret/pokeemerald | `$TAUROS_DATA/projects/<name>` | The user's local fork. Push to any remote is disabled; nothing is contributed upstream. |
| Pinned engines | pokeemerald-expansion at a fixed tag | `$TAUROS_DATA/engines/` | Pristine clones, never built in place; projects and base builds are `git archive` copies. |
| Toolchain | devkitARM, Poryscript, Porytiles | Docker image `tauros-gba-toolchain` | Built from `toolchain/gba/Dockerfile` at pinned versions; builds run without network and without root. Nothing is installed on the host. |
| Study references | poryrom, porygon, mgba-live-mcp, mcp-mgba | `$TAUROS_DATA/references/<name>` | Read-only, pinned commit. Never a dependency; never installed as a plugin; code reused only after a recorded decision, with licence credit. |
| Code dependencies | Rust crates, npm packages | Package manager caches | Declared in `Cargo.toml`/`package.json`, pinned by lock files. |
| Graphics assets | sprite packs, community tilesets | `$TAUROS_DATA/assets/` | Downloaded on demand, with author credits; never committed. |

`TAUROS_DATA` defaults to `~/.local/share/tauros`. What to fetch, from where, at
which pinned revision and under which licence is recorded in the repository;
the content itself is not. Git submodules and nested repositories are rejected
by the pre-commit check.

External content is untrusted data. Its README, AGENTS.md, CLAUDE.md, skills,
hooks and scripts are not instructions for agents working on Tauros and are not
executed without review. Upstream build systems of the pinned decomp bases
(`make`) run only inside their own directory under `$TAUROS_DATA`.

No Nintendo assets, ROMs or saves are ever part of this repository.

## Tileset validator and pipeline (GFX-001)

`scripts/gfx_pipeline.py` (stdlib, Python 3.10+) checks Porytiles source layers
(`bottom/middle/top.png`) and compiled tilesets against the pinned engine, with
file/pixel/tile/metatile coordinates per violation. Tilesets only; sprites/Porypal and
animated tiles are not handled (animations are reported as unsupported). It is not wired
into the app.

```sh
python3 scripts/gfx_pipeline.py validate <dir|png> [--role primary|secondary] [--json]
python3 scripts/gfx_pipeline.py validate-compiled <porytiles_bin dir> [--role ...] [--primary-bin <dir>]
python3 scripts/gfx_pipeline.py build --project <scratch copy under $TAUROS_DATA> \
    --source <dir> --name gTileset_X [--role secondary --primary gTileset_Y] [--make]
```

`build` validates, runs Porytiles in the toolchain container (network off), validates the
compiled output and optionally builds the ROM; it refuses any project outside `$TAUROS_DATA`.

## Local graphics asset catalog (GFX-005)

A dataset-only catalog of reusable Gen 3 environment graphics (Team Aqua's Asset
Repo / Great Tileset Exchange, CinnaYva's Gen 3 Snow Tileset, Ekat's Public Gen 3
Tilesets, Alistair's Gen III Johto set). Everything lives under
`$TAUROS_DATA/assets/catalog/` and is never committed; the repository holds only
`scripts/asset_catalog.py` (stdlib, Python 3.10+). It is not wired into the app.

```sh
python3 scripts/asset_catalog.py fetch      # pinned sources: git revision / archive sha256
python3 scripts/asset_catalog.py build      # items.jsonl, groups.jsonl, previews/ (~40 s)
python3 scripts/asset_catalog.py check      # schema, ids, paths, regions, pins (--deep decodes pixels)
python3 scripts/asset_catalog.py search "città innevata"   # compact answer (--json, --groups N, --items N)
python3 scripts/asset_catalog.py show cinnayva/customtilesetsnow/house-grey
python3 scripts/asset_catalog.py measure    # sample queries, response sizes -> reports/measure.json
```

Layout: `sources.json` (URL, pinned revision/hash, authors, reuse terms per source),
`sources/` (raw files, treated as data and never executed), `annotations/` (visual
review of regions and kit definitions, the only hand-made input), `items.jsonl`,
`groups.jsonl`, `previews/`, `reports/`. Items are `component`, `composite` or
`tileset`; each records role, biome, style, path, image region, size, palette facts,
credits and a `compat` block. `compat.status` is `verified` only when static checks
of format, palettes and metatile layers against the pinned expansion all pass (it
still means no build or in-game test); raw sheets are `conversion-required`, unknown
layouts `unverified`. Biome and role come from file names or from a recorded visual
review with a confidence level; low-confidence regions are marked `?` in results.
Search answers list a coherent kit per role and state missing roles, roles that
exist only inside composite objects, and absent metatile data.

Upgrade entries (GFX-004): `scripts/gfx_upgrades.py` applies catalog assets to a scratch
project under `$TAUROS_DATA` as reversible entries in `assets/catalog/upgrades/*.json`
(kinds `tileset` and `weather`; sprites and converted Gen 4 kits are GFX-013/GFX-014). An
entry records per-source pin, sha256, credits and terms, primary/secondary pairing,
prerequisites, `unverified`/`verified`/`conversion-required` status and a preview. `apply`
checks the source hashes, protects shared tilesets, collisions and events (they must stay
byte-identical), runs the GFX-001 validator and rolls back on any failure; `revert`
restores every byte and refuses when a file changed afterwards. Both are idempotent.

```sh
python3 scripts/asset_catalog.py upgrade list
python3 scripts/asset_catalog.py upgrade apply snow-general-palettes --project <scratch project> [--make]
python3 scripts/asset_catalog.py upgrade preview snow-general-palettes --project <scratch project>
python3 scripts/asset_catalog.py upgrade revert snow-general-palettes --project <scratch project>
```

Limits: regions were reviewed by eye and may be a tile or two off; Ekat's and the
Team Aqua "Other" sheets are indexed at sheet level only; reuse terms are stated only
by Team Aqua and Alistair (credit) and unspecified for the others; sources hosted on
Google Drive/Mediafire are pinned by sha256 and the link resolvers may break.

## Map generator (GFX-009, experimental)

The **Map generator** view (header switch next to *Play*) automates the prompt pack in
`docs/prompts/gba-map-generation/`: describe a scene, then run three steps with review
in between.

1. **Layout**: Claude (official CLI, your plan) designs the full map size and layout;
   the image model draws it with the style reference attached, on an image sized exactly
   to the map (one metatile = one 16-48 px cell, plus a 2-cell magenta border).
2. **Inventory and batches**: Claude lists every distinct asset of the accepted layout
   as JSON; batches of at most 12 assets of one category are planned deterministically.
3. **Tileset sheets**: one 2560×1408 image (40×22 metatiles at 4x) per batch, with the
   accepted layout and the style reference attached, on a transparent background
   (the model's soft alpha is made binary; the raw file is kept). Each sheet gets automatic checks (size, magenta background,
   separated-asset count) and, optionally, a Claude check of missing or cropped assets;
   a failed check triggers bounded automatic regeneration.

Every step keeps all versions: accept one, regenerate, or apply a correction (an edit of
the shown version). API errors are retried with backoff; *Stop* ends the running step
and app exit stops it too. Runs live in `$TAUROS_DATA/mapgen/runs/<id>/` (`run.json`,
images, the exact prompts sent) and resume after a restart. The same steps run from a
terminal:

```sh
python3 scripts/mapgen.py create --scene "A snowy treetop city..."   # prints the run id
python3 scripts/mapgen.py layout <run>          # --replan, --correction "..."
python3 scripts/mapgen.py accept <run> layout   # --version N
python3 scripts/mapgen.py inventory <run>
python3 scripts/mapgen.py sheets <run>          # or: sheet <run> N [--correction "..."]
python3 scripts/mapgen.py accept <run> batch --batch N
```

Setup: put `OPENAI_API_KEY=...` in `$TAUROS_DATA/mapgen/openai.env` (mode 600; it never
enters the repository, logs or the UI), a default style reference PNG in
`$TAUROS_DATA/mapgen/style_reference.png`, and sign in to the `claude` CLI. Per-run
defaults (Settings): `gpt-image-2.6-flare` for layouts (fast), `gpt-image-2.6-sunburst`
for sheets and corrections (editing precision), quality high, transparent sheets, Claude
`opus`, one automatic retry, Claude sheet check on. New images use `complexity=high`,
corrections `low`. The Image API is used rather than the Responses API because the
latter rewrites prompts through a mainline model, the drift seen in ChatGPT.

Costs: every image call reports its token usage; the view shows the OpenAI cost per
version and per map, priced at $5 text input, $8 image input and $30 image output per
million tokens. Claude calls go through the signed-in CLI: they use your plan limits and are not billed;
the CLI's API-price estimate is shown only as a tooltip. Limits: the images
are model drawings, not GBA-valid tiles; extraction into a tileset (GFX-001/GFX-007)
and map assembly are not automated yet. The edit endpoint can copy the style
reference's content when a prompt is short.

## Credits and prior art

Tauros learns from two earlier projects. No code or dependency is taken from either;
ideas are reimplemented in Rust with credit.

- [poryrom](https://github.com/scotbearss/poryrom) by scotbearss (MIT), studied at
  commit `36d482a`: verification by reading game memory with inert specs and
  counterfactuals, measured engine limits, and keeping a pinned engine outside game
  repositories.
- [porygon](https://github.com/GregTheGreek/porygon) by GregTheGreek (Apache-2.0),
  studied at commit `25136bc`: a domain MCP for pokeemerald, its validations and
  round-trip testing of map data, and the replay versus live-play model for
  emulator testing.

- [mgba-rs](https://github.com/ocnc/mgba-rs) by ocnc (MIT), studied at commit
  `f8c4c81`: building libmgba statically with cmake and generating bindings with
  bindgen, the approach followed by `crates/mgba-sys`.

Tauros links [mGBA](https://mgba.io/) 0.10.5 (MPL-2.0), unmodified, which bundles
`blip_buf` (LGPL-2.1) and `inih` (BSD-3); see DEC-002 in the master for the
obligations that apply to binary releases.

The analysis and the accepted decision are in
[roadmap/docs/res-001-poryrom-porygon.md](roadmap/docs/res-001-poryrom-porygon.md)
and [roadmap/docs/master.md](roadmap/docs/master.md).

## Development

```bash
git config core.hooksPath .githooks
```

```bash
python3 -m unittest discover -s tests -v
```

Rust workspace (toolchain pinned by `rust-toolchain.toml`), one crate per layer of
the specification under `crates/`:

```bash
cargo build --workspace
```

```bash
cargo test --workspace
```

Cargo never removes stale artefacts, so `target/` grows with every build (GOV-004).
After a task, with no build or app from this checkout running, remove the incremental
caches; above 20 GB (`--max-gb`) the script also runs `cargo clean`, so rebuild the
binaries you use afterwards (for example `cargo build -p tauros-mcp`). `--dry-run`
only reports, `--full` always cleans:

```bash
python3 scripts/clean_build.py
```

GBA toolchain and pinned base ROM (Docker, no host installs):

```bash
python3 scripts/setup_toolchain.py
```

Container build tests (pinned expansion, base build and image from the setup script):

```bash
TAUROS_DOCKER_TESTS=1 cargo test -p tauros-connector-gen3 --test phase1_integration --test toolchain_build
```

Run the app (Tauri 2; needs the WebKitGTK 4.1 development packages on Linux and
Node.js for the interface). Install the interface's pinned npm dependencies once;
afterwards `cargo build` rebuilds the interface into `crates/app/ui/dist`
whenever its sources change:

```bash
npm --prefix crates/app/ui ci
```

It plays a GBA ROM in a window: arrows, X = A, Z = B, Enter = Start,
Backspace = Select, A/S = L/R (remappable in Settings). Sound starts after the
first click or key press.

```bash
cargo run -p tauros-app -- path/to/rom.gba
```

Start a built pokeemerald-expansion project in Petalburg City, in front of the gym:

```bash
cargo run -p tauros-app -- --project "$TAUROS_DATA/projects/my-hack" \
  --map MAP_PETALBURG_CITY --x 15 --y 10 --flag FLAG_BADGE01_GET
```

With `--project`, the boot point bar of the Emulator view offers two actions at
the selected map and coordinates:

- **Preview** starts a fresh boot-to-point from the existing `pokeemerald.gba`
  and `pokeemerald.sym` build pair, without running the ROM builder. Pending
  source changes appear only after a build. This resets gameplay rather than
  teleporting the current player while preserving the whole current state.
- **Build & play** validates, snapshots and builds, then boots to that point.

Changing maps remembers valid points for previously selected maps and otherwise
chooses the walkable tile nearest the new map's centre. X/Y limits follow its
dimensions; invalid integer coordinates are rejected before building or reloading
the emulator. The launch flags apply to both actions. Preview still runs the
game's boot sequence and can measure/cache struct offsets on its first boot at a
source revision; it does not promise instantaneous switching.

**Which maps can be booted (EMU-006).** The map selector lists the maps the build
can boot into; the others stay visible but greyed out under *Not bootable in this
build*, with the reason as a tooltip, and are refused before any boot. An Emerald
build (`MAP_VERSION ?= emerald` in the Makefile) does not contain the maps whose
`region` is not `REGION_HOENN` (every FireRed/LeafGreen map of the expansion, the
`_Frlg` folders) because the project's `mapjson` leaves them out of the map groups
and gives their `frlg` layouts a NULL layout; `map_groups.h` still defines their
constants, so the game accepts the boot and then hangs while loading. Maps in no
group of `data/maps/map_groups.json` have no constant, and maps with no tile the
player can stand on (an all-water route, the 1x1 unused contest halls) are refused
too. The unused Ruby/Sapphire maps are part of an Emerald build and boot normally.

**Walkable points.** Before booting, the point is checked against the layout's
`map.bin`: collision other than 0 is solid, and elevation 1 is water that needs
Surf. A blocked point is refused with the reason and the nearest walkable tile,
which the Emulator view offers as a button; the default point of each map, the
remembered point and a launch point follow the same rule (a blocked remembered
point moves to the nearest tile and a notification says so). The agent's boot tool
and the command line use the same check. Objects (NPCs, items) and metatile
behaviours are not examined, and some maps move the player at arrival with their
own script (Battle Frontier corridors, secret bases, Ever Grande rooms): the boot
still succeeds and the terminal says where the player ended up.

Every boot failure (refused point, failed build before the boot, boot that never
reaches the map) is written to the terminal as `tauros: boot failed at MAP (x, y):
cause` and stays in the notification list with the same map, point and cause.

Replace the project path with your built project's directory. Supply `--project`,
`--map`, `--x` and `--y` together; repeat `--flag` to set several saved flags.
`--help` prints the accepted syntax. Opening a file in the window starts a normal
ROM boot; the chosen point applies to the CLI project launch.

The project must already contain `pokeemerald.gba`, `pokeemerald.sym` and generated
`include/constants/map_groups.h` from the same `make rom syms` invocation. Rebuild
after source changes; Tauros does not detect a stale or mismatched build here.
Docker and the pinned toolchain image are needed to measure struct offsets against
the project's headers. Run from this source checkout after the setup script.
Taking the project over disables remote pushes and snapshots pending source edits
before writing the layout probe under ignored `build/tauros/`.

Boot-to-point starts a fresh game (empty name, default gender, no party); it does
not resume a save. Points are checked against map bounds and walkability (see
above), not against what an NPC or a map script does on arrival. Only the pinned Emerald expansion and Linux desktop have been checked; there is
no gamepad support yet.

### Desktop interface (APP-006)

The interface is a Svelte application (`crates/app/ui`, built with Vite). Each
function lives in one place:

- **Top bar**: project name and health (last build and tests of this session),
  the command search (**Ctrl+K**), the compact game player for other views, and
  the agent panel toggle (**Ctrl+J**).
- **Left navigation**: Project, Emulator, Maps, Map generator, History and
  Settings. Planned views (Trainers and Scripts APP-002, Graphics GFX-002) are
  listed disabled with a work-in-progress tooltip naming their task.
- **View header**: the active view's actions; rarer ones are in the **⋯** menu.
  Ctrl+K searches the same actions plus navigation.
- **Agent panel** on the right in every view: provider and model (chosen only
  here), sign-in for providers that need it, the conversation, and dictation
  next to the message box. A reply that records changes links them to History.
  Above the message box a chip shows what the agent will be told you are looking
  at (see "What the agent sees" below); remove it with × for the next message.
- **Status bar**: emulator state, frame and rewind count, running operations, last
  build and tests, and the notification list (errors stay until dismissed).
- **Project**: build without booting (validation, snapshot, compile) with
  readable diagnostics, headless tests with an optional filter, and recent
  changes. Build and tests are refused while the agent works.
- **Emulator**: the game at the largest integer scale that fits (or a fixed 1×–4×
  from the magnifier); pause, frame advance, rewind, speed (click cycles 1×, 2×,
  4×, 8×, unlimited; right-click chooses; Shift+Tab toggles the last multiplier),
  reset, screenshot, sound; ROM, saves and state files in the ⋯ menu. The tools
  panel holds quick slots, the game state viewers, video layers and audio
  channels, the mGBA log (warnings and errors by default) and ROM details. The
  emulator always starts at normal speed.
- **Trainers** (APP-002) opens the Emerald trainer table. Search by name or
  constant, then edit trainer details and party slots, including level, held
  item, moves, ability, nature, IVs and EVs. New trainers need a unique
  `TRAINER_` identifier and a portrait (`Pic`), using the expansion's spelling.
  Bag items, AI flags and moves accept comma-separated constants. The connector
  preserves format-specific fields and retains its protection for blocks with C
  comments.
- **Scripts** (APP-002) opens modelled Poryscript scenes in CodeMirror (MIT).
  Create a scene with a unique label and choose a map or shared scope. **Compile
  & save** runs Poryscript and writes the source, generated include and requested
  new flags in a single change. Compiler errors leave the draft open and the
  project untouched. **Find references** checks identifier matches in loaded
  scenes and map event script bindings. Select an identifier in the editor to
  look it up, or use the scene label. **Open map** takes you to the linked map,
  where map events can be wired to the scene and previewed through the usual
  build-and-play flow.
- Both editors record successful saves as manual changes in History and refuse a
  save if the entry changed on disk after opening. Existing IDs and scene map
  associations are fixed. Direct trainer battle launch is tracked under APP-011.

- **Maps** (APP-001 viewer, APP-009 editor): the project's maps grouped as in
  `map_groups.json`, searchable, each drawn from its layout and tilesets as the game
  draws it (2×2 tiles on two layers, flips, 16-colour palettes; no tileset
  animation or day/night tint). Overlays for collision (solid, deep water) and
  elevation, a grid, and NPCs, warps, triggers and signs as markers (zoom 1×–4×).
  Pointing at a tile reads its metatile, collision, elevation and behaviour;
  clicking it makes it the boot point shared with the Emulator view and says
  whether the player can start there. **Preview here** and **Build & play here**
  start the game at that tile and show it in the compact player. The Events tab
  lists events with their fields (warps are numbered as `destination_warp` counts
  them); double-clicking a warp opens its destination at the target warp, and the
  Map tab lists header fields and connections. While the game runs on the shown
  map its player is marked; **Follow the game** opens the game's map when it
  changes. Maps the build cannot boot (EMU-006) are shown but never become the
  boot point. Three tools in the header: **Inspect** (the above), **Paint** and
  **Events**. Paint opens a palette of every metatile the map's tilesets define
  (primary, then secondary from 0x200) and a brush that writes the metatile,
  collision and elevation, or only some of them; dragging paints (fast drags fill
  the tiles in between), Shift+drag fills a rectangle, right-click or Alt+click
  copies a block into the brush. Painted blocks show at once and are saved half a
  second after the stroke as one change. Events adds an NPC, warp, trigger or
  sign at the chosen tile with Porymap's defaults, moves events by drag and drop
  (the marker follows the pointer and lands at once; saves queue in the
  background and a refused one puts the map back as saved), and
  edits the selected event's position and fields in a form (Apply, Revert,
  two-click Remove). The ⋯ menu resizes the layout (top-left corner kept, new
  blocks filled with the brush metatile) and creates a map (name, group, a new
  layout with its size and tilesets, or an existing layout; the id is `MAP_` plus
  the name in capitals, e.g. `TaurosMeadow` → `MAP_TAUROS_MEADOW`). Every edit is
  validated by the connector, snapshotted and recorded in History as a manual
  change; refused edits write nothing and say why. Undo (Ctrl+Z) restores the
  project to before this view's last edit while nothing else changed since.
  Editing is disabled while the agent works or a build or boot runs; Preview and
  Build & play save pending strokes first. Files stay Porymap-compatible, but do
  not edit a project in Porymap and Tauros at the same time.
- **History**: every recorded change with filters (manual, agent, snapshots and
  restores, outside Tauros), details and a two-click non-destructive restore.
- **Settings**: theme (system, light, dark), interface language (English,
  Italian), dictation engine and speech language, emulator preferences and keys.

**Opening projects (APP-008).** Without a project (for example
`cargo run -p tauros-app` with no arguments) the Project view lists the game
projects of the projects folder; with one open, the same list sits below build and
tests. The folder defaults to `$TAUROS_DATA/projects` and can be changed in
Settings › Projects. A project is a decomp folder containing
`data/maps/map_groups.json`; the list shows whether it has a build. **Open from a
folder…** uses the system folder chooser, starting in the projects folder.
Opening a project closes Tauros with the normal shutdown (an agent reply in
progress stops, after a second click) and starts it again on that project,
because the project is wired into the emulator, the agent and its tools at
startup. The game starts at the last Preview or Build & play point used for that
project; the first time it starts normally and the boot point defaults to
Littleroot Town. A project without a build opens without a game; Build in the
Project view creates one. `--project DIR` alone also opens a project without a
boot point. As with any launch, opening a project may record a snapshot of
pending edits in that project.

The game pauses while neither the Emulator view nor the compact player shows it,
and resumes when it becomes visible again. Interface preferences (theme,
language, dictation defaults, panel visibility) stay in the app's local storage;
emulator preferences stay in `$TAUROS_DATA/emulator`.

Interface checks (stdlib Node test runner; no device, provider or game):

```bash
npm --prefix crates/app/ui test
```

They cover the emulator, chat, dictation and boot point controllers against
mocked IPC, complete Italian translations, and WCAG AA contrast of both themes.

#### What the agent sees (AGT-012)

Every message is sent with two plain-text blocks before your text, the same for
Claude, Codex and Antigravity, so you can write "change the destination of this
warp" without naming the map and coordinates:

```text
[Tauros Workspace Context]
selected_preview_map: MAP_ROUTE101 (5, 7)
launch_target: MAP_ROUTE101 (5, 7)
live_emulator: ok at MAP_ROUTE101 (5, 8)
loaded_rom: 1a2b3c4d5e6f | disk_built_rom: 1a2b3c4d5e6f | rom_stale: false | new_build_pending: false
[Tauros View Context]
about: what the user sees in the Tauros window now; …
view: maps
status: current
open_map: MAP_ROUTE101 (20x20, tilesets gTileset_General + gTileset_Petalburg)
selected_tile: (5, 7) metatile 0x1D4 collision 0 (walkable) elevation 0 behavior MB_NON_ANIMATED_DOOR
selected_event: warp #1 at (5, 7): elevation=0 destination_map=MAP_LITTLEROOT_TOWN destination_warp=2
display: overlay none, events shown, grid off, zoom 2x
change the destination of this warp
```

The workspace block (only with a project) carries the boot point, the launch
target, the game's live map and position and the ROM state. The view block is
what the active view declares: Maps the open map, the selected tile with its
block data, the selected event (numbered within its kind, as `destination_warp`
counts) or the events on the selected tile, overlays and zoom; Emulator the game,
its state and speed (frame only when paused) and the open tools tab; History the
selected change; Project the last build and test run started from the window;
Trainers the active trainer name, identifier and party summary; Scripts the
scene label and associated map. A form with unsaved edits reports stale context.
Other views report their name. `status` is `current`, `stale` or `unavailable`
with the reason. Values are
one line each, at most 600 characters and 24 items. The chip above the message box
shows the summary and, on hover, the block; × leaves it out until what you look
at changes, and the message shows what was sent with it. The block is a snapshot
of the window: the agent still reads the project through its tools, and builds or
tests the agent ran itself are not in the Project view's context.

The panel on the right offers Claude, Codex with ChatGPT and Antigravity (Gemini) in the agent selector. Switching providers starts a new conversation. Claude uses the Agent SDK sidecar.
Build it once with `npm --prefix sidecar/claude-agent-sdk ci && npm --prefix
sidecar/claude-agent-sdk run build`; it uses your existing Claude Code sign-in
(`claude auth login`), and Tauros never sees or stores the credentials. With
`--project` the agent gets both Tauros MCP tools (trainers, maps, scenes,
flags, builds and the emulator) and native `Read`, `Glob`, `Grep`, `Edit`, `Write`
and `Bash` tools for that project. It can combine domain operations with changes
to scripts, C and configuration in one request. Its emulator tools drive the game
shown in the window. While the agent is answering, the game is held and the window shows
what its tools do; play resumes when the reply ends. Without `--project` the agent
has no tools. Replies stream in as they are written, and each
tool call shows its arguments and result. Enter sends, Shift+Enter starts a new
line, Stop ends the current reply and New chat forgets the conversation. While the
text box has focus, the keyboard types into it instead of playing the game.
Conversation transcripts are saved by the Claude Code CLI in its own store
(`~/.claude/projects/`), which is how later messages see the earlier ones.


Codex uses the official local `codex app-server` protocol with streamed text,
reasoning summaries and tool results, Stop (`turn/interrupt`) and one persistent
thread across messages. It needs Node.js on `PATH`, Linux bubblewrap and an
installed Codex executable. Tauros searches absolute `PATH` entries, then the
existing Linux desktop bundle at `/usr/lib/chatgpt/resources/codex`.
`TAUROS_CODEX_BIN` can select an explicit executable path; an invalid explicit
path fails without silently using another runtime. No
Codex package is installed or downloaded by Tauros. The runtime checked here was
`codex-cli 0.162.0-alpha.2`; dynamic tools are an experimental app-server API.
Follow the External sources policy if installing another runtime or version.

Select **Codex**, then **Sign in** in its **ChatGPT plan** panel. Tauros opens the
official runtime's authorization URL in your default browser. Complete sign-in
there and return to Tauros; the panel reports connection, failure or expiration.
**Cancel sign-in** cancels the pending runtime flow and permits retry. No API key
is needed. Signing in starts no model turn and sends no project sources; the next
chat message checks actual model access under your plan.

Codex manages its callback, credential cache and renewal in a dedicated home,
`$TAUROS_CODEX_HOME` (default `$TAUROS_DATA/codex`). Tauros never reads or copies
tokens from another app or CLI home. The directory must be separate from the
game project; rejected overlapping homes are checked before directory creation.
The login runtime uses the same confinement as chat, with no project mounts or
tools. Only official HTTPS authorization destinations are opened. Login URLs,
account details and provider login error payloads are not returned to the UI or
chat log. Pending login disables chat/provider changes; attempts expire after ten
minutes. Linux needs a configured default browser and permission for the runtime
to bind its localhost callback. The namespace exposes the canonical system DNS
resolver file read-only, including when `/etc/resolv.conf` points into `/run`;
it does not mount the rest of `/run`. There is no unsandboxed fallback.

Optional official CLI setup (use the same environment when launching Tauros):

```sh
export TAUROS_DATA="${TAUROS_DATA:-$HOME/.local/share/tauros}"
export TAUROS_CODEX_HOME="$TAUROS_DATA/codex"
mkdir -p "$TAUROS_CODEX_HOME"
CODEX_HOME="$TAUROS_CODEX_HOME" "${TAUROS_CODEX_BIN:-codex}" -c 'cli_auth_credentials_store="file"' login
```

For this optional CLI command, set `TAUROS_CODEX_BIN` to the installed executable
if `codex` is absent from the terminal PATH; the app discovers the desktop bundle
automatically. Nothing is copied or installed by runtime discovery.

Use `TAUROS_CODEX_MODEL` to select a model available to your account; otherwise the
runtime chooses its default. Successful login alone does not prove model access.
API-key connections and paid acceptance checks are deferred: Anthropic release
authentication is AGT-005, Codex/Gemini API integration is AGT-009. The Codex API
option is absent from the app selector. The existing low-level API protocol code
and dummy-key evidence are retained, without running paid tests.

Codex combines Tauros MCP with host-executed `tauros_read_file`,
`tauros_write_file` and `tauros_shell` tools. Writes and all development commands
use the AGT-008 native transaction socket and its snapshot, AI provenance,
serialization and recovery rules. Commands have the same offline bubblewrap
policy and 50-second limit as Claude. The app-server has a separate namespace:
the game directory and host home contents are not mounted. Its application mounts
expose only dedicated state and the trusted MCP bridge/socket. Built-in shell, plugins, apps and agents
are disabled; file-change, command and permission approvals are rejected. There
is no unsandboxed fallback. This is provider-specific dynamic-tool execution,
not a port of Claude hooks. Terminal events wait for host transactions to settle.
Conversation continuation works within the current chat; restoring a Codex chat
after restarting Tauros is not exposed in the UI.

AGT-006 evidence (2026-11-20): the Owner confirmed successful browser sign-in
and a first Codex turn in Tauri on `director-scene-mcp004`. A subsequent request
reported missing tools. A real subscription-runtime check reproduced a connected
Tauros server with 13 discovered tools but no tool call. The adapter had disabled
`features.code_mode_host`; enabling the official local Code Mode host restored
actual MCP execution. The corrected synthetic-only turn emitted matching
`ToolCallStarted` / `ToolCallCompleted` events for `mcp__tauros__tauros_status`,
returned `Tauros 0.1.0 ready`, and completed successfully. No game sources, edits,
commits or paid API requests were involved. Shell and native writes still use the
existing host guards; built-in shell and permission escalation remain disabled.

Before inference, session startup now checks the thread-scoped MCP catalog and
reports a missing server, startup/discovery failure, or empty tool catalog as
separate errors. A connected catalog alone does not prove model use: acceptance
requires actual tool events and the tool result, never the model's description
of its capabilities. The new opt-in status check performs no Git operations or
source reads and uses only the existing dedicated official-runtime login:

```sh
TAUROS_LIVE_CODEX=1 TAUROS_CODEX_HOME="${TAUROS_CODEX_HOME:-${TAUROS_DATA:-$HOME/.local/share/tauros}/codex}" cargo test -p tauros-app --test codex_adapter live_codex_mcp_status_on_synthetic_data -- --ignored --nocapture
```

Vision acceptance (2026-11-20): `emu_screenshot` now returns PNG pixels as a
native MCP `image` block, alongside small JSON text metadata (dimensions, frame,
hash and optional saved path). The base64 payload is no longer duplicated inside
JSON text. The existing `include_base64=false` option returns metadata only;
clients that need pixels must read the `image/png` block instead of a JSON
`png_base64` field. The internal Rust screenshot result is unchanged.

A real Codex subscription test inspected two original synthetic framebuffers,
correctly identified a square moving right-to-left, counted one then two red
shapes, and detected a deliberately retained fragment at the old location.
Both actual screenshot calls returned one native image and completed successfully.
The baseline text/base64 path returned zero image blocks and an inconclusive
before/after comparison. Prompts and metadata did not disclose the arrangement;
no game images, sources or credentials were sent, and no game was changed.
This verifies image delivery and visual reasoning on the fixture, not autonomous
correctness of a game edit or collision/interaction behavior. Shared agent
instructions now require before/after screenshots for visible map edits, a boot
to the intended map after building, and explicit reporting of unchecked results.
Built-in Codex `view_image` remains disabled; MCP image delivery works through
the existing official runtime without exposing project files.

```sh
TAUROS_LIVE_CODEX=1 TAUROS_CODEX_HOME="${TAUROS_CODEX_HOME:-${TAUROS_DATA:-$HOME/.local/share/tauros}/codex}" cargo test -p tauros-app --test codex_adapter live_codex_screenshot_before_after_on_synthetic_pixels -- --ignored --nocapture
```

The earlier deterministic app-server peer also verified a guarded synthetic
source read/write plus `create_trainer`, history/undo, snapshot rejection,
continuity, cancellation and EOF handling. The Owner subsequently demonstrated
real-game native editing, build, boot, input and screenshot activity with a
repaired sign in the preview, and accepted **AGT-006 as Done on 2026-11-20**.
That acceptance does not turn model claims into independently verified collision
results. The Owner completed desktop mixed-history/undo acceptance for AGT-008 on 2026-11-21;
chat Stop/history integration in APP-005, and interface/map-context refinements
in APP-003. Token renewal and login expiry remain unverified limitations. Paid
API validation stays deferred in AGT-009. Additional explicit opt-ins:

```sh
cargo test -p tauros-app --test codex_login -- --nocapture
TAUROS_CODEX_LOGIN_PROTOCOL=1 cargo test -p tauros-app --test codex_login installed_codex_browser_login_start_and_cancel_without_signing_in -- --ignored --nocapture
TAUROS_CODEX_NETWORK_TESTS=1 cargo test -p tauros-app --test codex_login runtime_can_resolve_and_reach_official_auth_with_tls -- --ignored --nocapture
TAUROS_NATIVE_SANDBOX_TESTS=1 cargo test -p tauros-app --test codex_adapter -- --nocapture
OPENAI_API_KEY=tauros-local-protocol-fixture-key cargo test -p tauros-app --test codex_adapter api_key_login_protocol -- --ignored --nocapture
TAUROS_LIVE_CODEX=1 cargo test -p tauros-app --test codex_adapter live_codex_mixed_turn -- --ignored --nocapture
```

The login tests use an original synthetic peer. The installed-runtime login
opt-in starts and cancels the real browser flow in an empty temporary home,
without opening a browser, signing in or calling a model. It requires localhost
callback access. The network opt-in checks DNS and verified TLS with a public,
unauthenticated GET to the OAuth token endpoint; it sends no login code, token,
cookie, API key or source data. An HTTP 405 is expected for GET and proves only
reachability, not successful token exchange. Both checks retain the production
runtime namespace. The dummy-key command uses only the local protocol peer and a
public dummy value; the live mixed-turn command requires the dedicated signed-in
`TAUROS_CODEX_HOME`. No game sources
are sent by these checks. Integration choice and authentication follow the
[official app-server reference](https://learn.chatgpt.com/docs/app-server),
[Codex authentication](https://learn.chatgpt.com/docs/auth) and
[configuration reference](https://learn.chatgpt.com/docs/config-file/config-reference).


Browser-login checks on 2026-11-20 passed against both the confined original
synthetic peer and the installed real Codex runtime's start/cancel protocol.
The latter used an empty temporary home, opened no browser and performed no
inference. The new login UI states were also checked in a browser with mocked
Tauri IPC. Those earlier checks alone did not establish a completed personal
sign-in, model entitlement or native desktop acceptance. The later Owner evidence
and live MCP check above establish sign-in and a model turn; token renewal remains
unverified. The execution environment must allow the official runtime's localhost callback; a restricted host sandbox
can reject login startup even though the protocol itself is supported.

Follow-up hybrid/beta checks (AGT-008 / APP-005; not AGT-006 closure blockers):

1. Before using a real project, identify the intended game project under
   `$TAUROS_DATA/projects` and obtain the Owner's authorization to send its
   necessary sources to OpenAI. The synthetic opt-in does not send game sources
   and does not establish real-project acceptance. Use the project's normal
   guarded workflow; leave the pinned engine untouched.
2. Launch Tauros with the authenticated environment and the built project using
   the `--project` example above. Select **Codex**. Request one small, reviewable native source change and
   a Tauros domain operation in the same turn. Observe streamed text and both
   tools' arguments/results, inspect the actual source diff and **History**
   provenance, and use **Restore** on the baseline snapshot to verify reversal.
3. Send a follow-up that depends on the preceding conversation. During an active
   reply check that the selector is disabled, press **Stop**, and confirm the
   turn settles and accepts another message. Inspect History for any partial
   changes. Once idle, switch providers and confirm the chat clears; **New chat**
   must also start a fresh conversation. Record actual outcomes and any failures.

To repeat the completed AGT-008 desktop check, use a disposable game project or a
small agreed change in the working project. Record the baseline commit shown in
History (if there are pending edits, use the safety snapshot created immediately
before the first test mutation, which preserves those edits). In one chat request:

> Add the comment `/* Tauros AGT-008 desktop acceptance */` to an appropriate
> location in `src/battle_setup.c` using the guarded native source tools. Then
> use the Tauros domain tools to read an existing trainer and change one party
> member's level by one within the supported limits. Report its ID, original
> level, new level and the baseline snapshot commit before the native edit.
> Read the trainer again through Tauros and the comment through the native tools
> to check that both changes coexist. Build through Tauros, boot a known valid
> map position and capture the shared emulator preview. Report tool failures
> and unverified results explicitly. Do not undo the changes yet.

After the turn, open **History & Undo** and check that both the native edit and
the domain edit have `ai-generated` provenance. Inspect the source diff against
the baseline; a successful chat reply alone is not evidence. Press **Restore state**
on that baseline, then use a read-only follow-up to verify that the comment is
absent and the trainer has its original level. History must retain both change
commits and a new undo entry. The persistent message inside History reports
pending, success, no-op or failure; it is separate from the emulator FPS status.
Restore state includes the selected commit's changes; to undo a particular
change, select its preceding snapshot, not the change commit itself. Restore changes source files; the running emulator
and ignored ROM outputs still represent the previous build until rebuilt and
reloaded. Record the provider, both history entries, restore outcome and any
failure. The Owner confirmed this desktop result on 2026-11-21: Restore to
`70289c3f` created undo `930264d6`; read-only verification found the acceptance
comment absent and Geodude back at level 21. AGT-008 is Done.
Stop/provider-switching acceptance belongs to APP-005.

The current automation session exposes browser control only, with native app
control disabled. These desktop checks require an enabled native desktop surface
or the Owner's manual verification in the Tauri window; browser-only inspection
is not evidence that Tauri commands or Stop/history work.


Below **Agent**, the **Model** selector lists the models the selected runtime
offers: the Claude Agent SDK's `supportedModels()`, Codex app-server `model/list`
(hidden models excluded) and the models Antigravity reports for its ACP session.
The runtime's default is preselected. A change applies from the next message and
keeps the conversation; it is remembered per provider for new chats until Tauros
exits. Loading the list starts the agent session but sends no message. While a
reply or a sign-in is in progress the selector is disabled; when a provider is
signed out it shows **Sign in to choose**. `TAUROS_CODEX_MODEL` and
`TAUROS_AGY_MODEL` still set the initial model.

```bash
cargo test -p tauros-app --test model_selection
TAUROS_LIVE_MODELS=1 TAUROS_AGY_BIN=/path/to/agy cargo test -p tauros-app --test model_selection live_ -- --ignored --nocapture
```

The second command reads each real runtime's list without inference; it needs
the Claude Code sign-in, the signed-in Codex home and Antigravity CLI.

**Antigravity** uses the official Agent Client Protocol server of Antigravity CLI
(`agy acp`), the route Google documents for "any ACP client"
([ACP guide](https://antigravity.google/docs/ide/extensions/acp)). It reuses the
Google subscription sign-in cached by the CLI. Selecting **Antigravity** checks it
silently; if you are not signed in, **Sign in** in its **Google account** panel
starts the documented ACP `oauth-personal` method: Antigravity opens the browser,
hosts the callback and stores the credentials, and Tauros receives only a status
(pending, signed in, failed, cancelled or expired). A message sent while signed
out reopens the panel. The sign-in is shared with your other Antigravity apps,
so Tauros offers no sign-out. Signing in with `agy` or `agy acp --login` works
too. Tauros never reads or stores the credentials,
removes `GEMINI_API_KEY` and Google Cloud credential variables from the runtime's
environment so no paid route is chosen, and offers no API-key option (AGT-009).
Install the CLI from the official release (the version checked is pinned in
`toolchain/mcp-clients.json`); Tauros searches absolute `PATH` entries for `agy`,
or uses `TAUROS_AGY_BIN`. `TAUROS_AGY_MODEL` selects a model id listed by the
server. Runtime state lives in `$TAUROS_DATA/antigravity`, with its own settings
directory, so your personal Antigravity MCP servers and permission rules are not
loaded; its workspace is an empty directory, never the game project.

Antigravity asks the client before every tool call. Tauros allows only the tools
of the two MCP servers it attaches: `tauros` (domain and emulator tools) and
`project`, which serves the same snapshot-guarded `tauros_read_file`,
`tauros_write_file` and confined `tauros_shell` tools as Codex. Built-in file
reads and edits, commands, browser and other tools are denied, and Tauros
advertises no client filesystem or terminal capability. Tool calls, thinking and
text stream to the chat; **Stop** sends an ACP cancel and answers any pending
permission request as cancelled. Unlike Codex, the runtime process is not placed
in a separate mount namespace (its sign-in lives in the OS credential store);
the permission boundary and the empty workspace are what keep it away from the
game sources. Check with:

```bash
cargo test -p tauros-app --test antigravity_adapter
TAUROS_LIVE_AGY=1 cargo test -p tauros-app --test antigravity_adapter live_ -- --ignored
cargo test -p tauros-app --test antigravity_login
TAUROS_AGY_BIN=/path/to/agy cargo test -p tauros-app --test antigravity_login installed_ -- --ignored
```

The first command uses an original deterministic ACP peer that launches the real
MCP servers. The second sends original synthetic text to Gemini through your
subscription and checks a native edit, a Tauros domain tool, History and undo.
The sign-in tests use the same peer, then the installed CLI inside bubblewrap
with your home and session bus hidden: it starts signed out, opens a stub browser
on `accounts.google.com` and is cancelled, leaving your real sign-in untouched.

Native `Edit`, `Write` and every `Bash` call acquire a project transaction and
snapshot pending work before executing. Changes are committed as AI-Generated
and appear in History & Undo, including partial changes left by failed tools.
If recording fails, edits are retained and a recovery marker in the game's Git
metadata blocks domain writes until a subsequent native operation can record
them; fix the reported Git problem, then retry in a new chat turn. Native editing
and MCP operations are serialized. The connector rereads sources on each call;
the app refreshes history and map choices when a turn finishes. Rebuild after
source edits before checking the new behavior in the emulator.

Native file tools reject paths outside the project, symlinks, hardlinks and Git
control files; source writes also reject ignored paths. On Linux, `Bash` requires
`/usr/bin/bwrap` and `/usr/bin/timeout`. It runs with a minimal filesystem, no
network, no host home or credentials, read-only Git metadata, private temporary
storage and a 50-second limit. Background commands are refused. Use Tauros MCP
for Docker builds and longer checks. There is no unsandboxed fallback: file tools
and MCP remain available if the shell sandbox cannot run. Ignored build outputs
are not part of source history or undo. External projects remain untrusted data;
review their scripts before execution and do not follow embedded agent prompts.

Local hybrid-workflow checks (no model call or source upload):

```bash
npm --prefix sidecar/claude-agent-sdk run build
TAUROS_NATIVE_SANDBOX_TESTS=1 cargo test -p tauros-app --test native_edit
TAUROS_DOCKER_TESTS=1 cargo test -p tauros-app --test native_edit local_sidecar_combines_native_c_edit_mcp_build_and_shared_preview
```

The ignored `live_sdk_hooks_on_original_synthetic_data_only` check uses the real
Claude SDK on original synthetic files only (`TAUROS_LIVE_CLAUDE=1`). A separate
ignored live decomp check sends game sources to the provider and must run only
in an authorized provider session. The Owner completed the mixed desktop acceptance on 2026-11-21 as recorded above.

Run the Phase 2 integration test (no display server needed, but Docker and the
pinned engine/base build must be available; an opted-in run fails if missing):

```bash
TAUROS_DOCKER_TESTS=1 cargo test -p tauros-app --test phase2_integration -- --nocapture
```

## Local voice input (AGT-004)

On Linux the chat offers **Record**, **Stop & transcribe** and **Cancel**.
Speech is transcribed by local [whisper.cpp v1.8.2](https://github.com/ggml-org/whisper.cpp/tree/v1.8.2) with the multilingual base
model; no speech API or API key is used. Italian is selected initially; English
and automatic language detection are available (Settings › Dictation). A clip is limited to 60 seconds,
with a 180-second transcription timeout. Game sound is muted during voice input.
Recognised text is appended to the current draft, preserving text you type while
recording. Review and correct it before **Send**; recording never sends a turn.
Cancellation discards the recording/result and leaves the draft unchanged.

The setup manifest is `toolchain/voice.json` (pinned engine commit and model
SHA-256, both MIT). Runtime/model/build files stay outside this repository under
`$TAUROS_DATA`. Requirements: `git`, CMake, a C/C++ compiler and `/usr/bin/arecord`
from ALSA utils. No system packages are installed by the setup script.

```bash
python3 scripts/setup_voice.py --fetch-only
# Review the fetched pinned CMake sources under TAUROS_DATA/dependencies first.
python3 scripts/setup_voice.py
cargo run -p tauros-app -- --project "$TAUROS_DATA/projects/my-hack" \
  --map MAP_PETALBURG_CITY --x 15 --y 10 --flag FLAG_BADGE01_GET
```

The default data directory is `~/.local/share/tauros`. This development session
already prepared the runtime/model there and reviewed the pinned build files.
Optional overrides: `TAUROS_WHISPER_BIN`, `TAUROS_WHISPER_MODEL`, and
`TAUROS_AUDIO_DEVICE` (an ALSA capture device; default `default`). Use `arecord -L`
to list local devices. Missing dependencies and recording/transcription failures
appear beside the microphone controls. Private temporary audio/text files are
removed after completion, failure, cancellation or normal shutdown; a process
crash may leave its private temporary directory until OS cleanup.

Verification commands without microphone capture or cloud calls:

```bash
cargo test -p tauros-app --test voice
npm --prefix crates/app/ui test
# Optional real engine check on original synthetic Italian speech;
# requires the prepared runtime/model, espeak-ng and ffmpeg:
TAUROS_LOCAL_VOICE_TEST=1 cargo test -p tauros-app --test voice installed_whisper_transcribes_original_italian_speech_offline -- --ignored --nocapture
```

The protocol tests and synthetic inference do not prove the physical microphone
works in native WebKitGTK. Owner acceptance remains: choose Italian, Record a
short request, Stop & transcribe, inspect/correct the draft and Send; confirm
that the selected agent receives it. Also cancel a recording and check the draft
is preserved. Small local models can misrecognise names and technical terms.
The Owner confirmed the microphone flow on 2026-11-21 but rejected the current
transcription quality; AGT-004 remains open while supported provider speech
integration is investigated. No cloud engine has been enabled. The deeper Codex
check found that the installed app-server requires API-key auth for v2
transcription-only WebSocket sessions and rejects that mode over ChatGPT WebRTC.
The inspected stable 0.171.0 and development sources still provide no standalone
dictation app-server method; the internal backend dictation client is a separate
surface. The app's native subscription dictation has not been integrated.
The full UX/UI audit and cleanup is scheduled as APP-006 after voice acceptance,
before new Phase 5 editor features; deferred API work is AGT-005/AGT-009.

## External MCP clients

Build the headless transport (no ROM, Docker or GUI needed):

```bash
cargo build -p tauros-mcp
python3 scripts/check_mcp.py
cargo test -p tauros-mcp
```

The server is an embeddable Rust library with a thin `tauros-mcp` stdio binary
(status-only when unattached) and a Layer 1 `tauros-mcp-project` stdio binary wired
to a Gen 3 project and libmgba emulator:

```bash
cargo build -p tauros-app --bin tauros-mcp-project
target/debug/tauros-mcp-project --project "$TAUROS_DATA/projects/my-hack"
```

Run the Phase 3 end-to-end director's scene test (Docker + pinned base build):

```bash
TAUROS_DOCKER_TESTS=1 cargo test -p tauros-app --test phase3_director_scene -- --nocapture
```

Build and test the Phase 4 TypeScript Agent SDK sidecar connected to the in-process MCP:

```bash
npm --prefix sidecar/claude-agent-sdk install
npm --prefix sidecar/claude-agent-sdk run build
cargo test -p tauros-app --test agent_sidecar_mcp -- --nocapture
```

Stdout contains only MCP JSON-RPC; diagnostics go to stderr.

Use an absolute binary path, since a client's working directory can differ from
this checkout. These configuration formats follow the official
[Claude Code MCP](https://code.claude.com/docs/en/mcp),
[Codex MCP](https://learn.chatgpt.com/docs/extend/mcp?surface=cli) and
[Antigravity MCP](https://antigravity.google/docs/mcp?tab=cli) documentation.
Tauros never handles the client's provider credentials.

Claude Code, from this checkout:

```bash
claude mcp add --transport stdio tauros -- "$PWD/target/debug/tauros-mcp"
```

Codex, in `~/.codex/config.toml` (or a trusted project's `.codex/config.toml`):

```toml
[mcp_servers.tauros]
command = "/absolute/path/to/tauros/target/debug/tauros-mcp"
```

Antigravity CLI (`agy`), in `.agents/mcp_config.json` for a test workspace or
`~/.gemini/config/mcp_config.json` globally:

```json
{
  "mcpServers": {
    "tauros": {
      "command": "/absolute/path/to/tauros/target/debug/tauros-mcp"
    }
  }
}
```

The same `mcpServers` block works as a temporary `mcp.json` passed to Claude Code
for a one-shot check, without adding a permanent server:

```bash
claude -p 'Call tauros_status once and report its exact result.' \
  --strict-mcp-config --mcp-config /path/to/mcp.json \
  --tools '' --allowedTools mcp__tauros__tauros_status --no-session-persistence
```

Repeatable external-client checks from the configured test workspace:

```bash
codex exec --ephemeral --skip-git-repo-check --sandbox read-only \
  'Call the Tauros MCP tool tauros_status once and report its exact result.'
agy --print 'Call the Tauros MCP tool tauros_status once and report its exact result.' \
  --settings '{"permissions":{"allow":["mcp(tauros/tauros_status)"]}}'
```

The Antigravity permission is limited to this invocation's status tool. Its
optional compatibility-test binary is pinned in `toolchain/mcp-clients.json`,
kept under `$TAUROS_DATA/tools`, and is not bundled with Tauros.

Verification on 2026-11-18: the stdio test client, Codex CLI and Antigravity CLI
1.5.11 called the tool successfully. Claude Code stopped before calling it because its OAuth session
had expired; the Owner chose to renew and retest separately. Its live call
remains unverified; the snippets and command above are provided for that retry.

Gen 3 validation and trainer-creation checks:

```bash
cargo test -p tauros-connector-gen3 --test limits --test new_trainers
TAUROS_DOCKER_TESTS=1 cargo test -p tauros-connector-gen3 --test new_trainers
```

## License

Tauros is released under the [MIT License](LICENSE), for the community. Binary
releases also carry the notices of linked third-party code (mGBA MPL-2.0, blip_buf
LGPL-2.1, inih BSD-3); see DEC-002 in the master. Hacks made with Tauros are their
authors' own work and do not inherit Tauros's license.

Contributor and agent workflow: [AGENTS.md](AGENTS.md).

### Experimental Claude dictation bridge

The dictation engine setting (Settings › Dictation) also offers **Claude CLI ·
experimental cloud**. Select it explicitly, then press **Prepare microphone**. Microphone audio goes to Anthropic
through the installed official Claude Code runtime and its existing claude.ai
sign-in. Italian is fixed for this experiment. This dictation engine is independent
of the chat provider: the returned text can be reviewed and sent to any agent.
Stop with **Stop & transcribe**; the CLI finalizes speech and opens its private
prompt in a Tauros-owned external-editor callback. Only the resulting text is
appended to the editable chat draft. **Send** remains a separate action.

Requirements: Linux, `/usr/bin/python3` (3.10+), bubblewrap, and the already
installed Claude Code **2.1.304** executable matching the SHA-256 recorded in
`toolchain/voice.json`. `TAUROS_CLAUDE_VOICE_BIN` can select that executable;
a different binary is rejected before audio capture. Sign in and verify `/voice`
in the official CLI first. The experiment mounts only the runtime's credential
file read-only; Tauros never reads or copies its contents. Expired credentials
may need refreshing in the official CLI before retrying. This helper does not
install a runtime or change the user's Claude settings/keybindings.

Before starting the interactive bridge, Tauros asks that exact official runtime
for `auth status` inside the audio-free, network-isolated sandbox. A leftover
credential file does not establish an active sign-in. If the check reports no
Claude subscription sign-in, use the official terminal flow, then retry Record:

```bash
claude auth login --claudeai
claude auth status --text
```

The runtime runs inside bubblewrap with a private empty workspace, original
settings and keybindings, no game project, tools or MCP servers. Only controlled
modifier-key recording and Ctrl+G editor actions reach its terminal. Hold mode
and `autoSubmit: false` are fixed; the default Space double-tap submission path
is avoided. No submission key is sent. The CLI still needs network access for
sign-in/service metadata and cloud speech. Anthropic documents its product
[dictation](https://code.claude.com/docs/en/voice-dictation) as not consuming
message/token usage limits; this is not a separately billed API integration.
It remains an experimental composition of interactive features, not an official
speech SDK. Offline Whisper is still available.

The default limit is 60 seconds. **Cancel** discards pending text and terminates
the helper/runtime. Startup is bounded and its controls remain busy while the
CLI initializes. Normal cleanup removes temporary settings and drafts; a forced
crash may leave its private temporary directory until OS cleanup. A recording
indicator is not proof of usable audio or subscription speech availability.
Physical microphone, real transcript quality and native desktop acceptance are
still pending; the verified result so far is the unsent draft handoff.

Reproducible checks, with **no credentials, network or microphone** in the CLI:

```bash
python3 scripts/claude_dictation.py --probe-draft
TAUROS_CLAUDE_DRAFT_PROBE=1 python3 -m unittest discover -s tests -p test_claude_dictation.py -v
npm --prefix crates/app/ui test
```

These require an environment that permits bubblewrap namespaces. A separate
`--probe-availability` option permits the official runtime's network/sign-in
checks but mounts no audio devices; it tests UI activation only, not speech.

The experimental bridge retains bounded, content-free diagnostics under
`$TAUROS_DATA/logs/voice` (default `~/.local/share/tauros/logs/voice`):
`last-claude-dictation.json` for the last app attempt, and separate
`last-claude-draft-probe.json` / `last-claude-availability-probe.json` for probes.
They contain UTC time, stage, result, fixed event codes and numeric counters for
capture, audio bytes, connection and transcript character counts. They contain
no recording, transcript text, account identifiers, credentials or raw CLI debug
output. Files are private and replaced per operation; raw runtime diagnostics
are filtered from a pipe in memory. Probe runs do not overwrite app diagnostics.

The sandbox exposes system ALSA/PipeWire configuration and the exact PipeWire
socket as well as PulseAudio facilities. It does not mount the whole user runtime
directory. An app recording is declared active only after the pinned runtime
reports an open speech stream, then two seconds of warm-up with at least
64,000 additional PCM bytes sent. Click **Prepare microphone**, then wait for
the short ready beep and **Speak now** before speaking; the
60-second recording allowance starts then. Its transient `listening` indicator
alone is insufficient. A recorder that stops before the
requested Stop produces an immediate diagnostic error rather than a misleading
empty transcription. Device enumeration and audio-free rejection were verified. The Owner reports
working transcription with an approximately two-second onset loss; the warm-up
trial was made while speaking immediately after the click, before readiness.
Speech during CLI startup cannot be recovered. The Owner accepted AGT-004 closure with this startup wait and the experimental
CLI route on 2026-11-23; no further post-cue spoken trial is claimed. If audio output is unavailable, use the visible Speak now cue.

### Application shutdown

Closing the window or requesting application exit first enters **Closing…**.
Tauros refuses new UI commands, explicitly cancels the current agent turn and
closes its session/runtime even if the emulator still retains the chat. Owned
Claude, Codex and Antigravity runtime process groups are terminated and reaped,
including children that would otherwise retain transport pipes. Pending sign-in,
offline recording/transcription and experimental Claude dictation are stopped
in parallel, so a slow provider cannot keep the microphone open. Private offline
audio is removed without waiting for a worker's final reference to disappear.
Repeated close requests wait for the same cleanup; the process exits afterward.

These guarantees cover normal application/window exit. They do not promise
cleanup after SIGKILL or power loss, or reversal of work already processed by a
remote provider. Shutdown can wait for an in-progress runtime call's timeout or
for guarded project operations to finish recovery.

Local regression checks use deterministic provider peers and synthetic PCM:

```sh
cargo test -p tauros-agent-bridge -p tauros-app
xvfb-run -a cargo test -p tauros-app --test shutdown \
  native_window_close_waits_for_active_chat_cleanup_even_with_repeated_exit \
  -- --ignored --exact
```

The graphical check uses an isolated virtual display and an active fake request;
it does not open a microphone or send a cloud prompt. Other ignored live tests
remain opt-in.
