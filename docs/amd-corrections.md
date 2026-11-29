# AMD corrections in this build

This branch keeps the Radeon path of the upstream source and adds corrections
for RDNA 4 and for cards whose memory budget is reached early. It contains no
game data: only source code, documentation and build scripts.

## Tested hardware

| Component | System |
| --- | --- |
| GPU | AMD Radeon RX 9070, 16 GB (RDNA 4) |
| Driver | 32.0.32029.2010 |
| OS | Windows 11 x64 |

The RDNA 4 compiler fix comes from reports on RX 9060 XT and RX 9070 XT with
the same driver family; the memory work was measured on RX 7800 XT and
RX 7900 XT class cards.

## Corrections merged

| Source | Change | Switch |
| --- | --- | --- |
| DexNom PR 62 | A buffer's size query uses a non-uniform heap handle of its own; the clean-up pass list is pinned for nine programs. Stops the `amdxc64.dll` null read on RDNA 4. | always on |
| DexNom PR 7 | `createHandleFromHeap` and `annotateHandle` are lane effects, so they are never shared across control flow. Pipeline waits are capped against wall-clock time since the last present, and the structure builder defers instead of blocking a slow frame. | `VICTORY_PIPELINE_WAIT_MS` |
| DexNom PR 45 | Host pipelines are created on a guarded thread. A driver access violation parks that thread and leaves the pipeline out instead of ending the run; the key is kept in `driver-faults.txt` and skipped later. DXIL the validator rejects is refused before the driver sees it. | `VICTORY_DRIVER_GUARD=0`, `VICTORY_VALIDATE=0` |
| DexNom PR 51 | The texture copy floor is at most one third of the adapter's reported budget. | `VICTORY_TEXTURE_BUDGET_MB` |
| DexNom PR 60 | Streamed 2-D block-compressed textures may keep fewer of their largest mips when the card is full, instead of not appearing at all. | `VICTORY_TEXTURE_MAX` |
| DexNom PR 228 | The snapshot pool's byte limit can be raised; the old 512 MiB / 512 buffer limits remain the default. | `VICTORY_SNAPSHOT_POOL_MB` |
| DexNom PR 229 | Shaders mark the 64 KiB pages they write by raw address; landing compares only those pages. Cuts the copy-back and settle cost of unbounded writes. | `VICTORY_WRITE_MARKS=0` |
| DexNom PR 230 | A typed buffer view that cannot be expressed inside its host copy reads a small own copy instead of zeros. | `VICTORY_OWN_COPIES=0` |
| DexNom PR 95 | AVX2 changed-run compares, a persistent wide-each scratch pool and heap-buffer refreshes off the submitting thread. | always on |
| DexNom PR 82 | Mouse look, mouse buttons and rebindable keys through the stand-in pad; the client area keeps the picture's aspect. | `VICTORY_MNK=1` |
| DexNom PR 9 (6 of 8 commits) | Shader signatures are kept distinct in offline translation; DirectStorage fills spare staging space; texture-queue sorting is bounded while retry fairness stays; mesh indirect batching has a test; console colour formats are checked through texture creation; the indirect argument clamp is specialised for a single record. | always on |
| NVIDIA `41b4a056` | A pixel program whose console code tests depth before it runs declares D3D12's early depth-stencil test. Off by default. | `VICTORY_EARLY_DEPTH=1` |

The two commits of PR 9 that were not taken are the alternative GPU-detiling
staging path and the GPU-upload-heap copy of the descriptor-stride table.
Both replace code that the corrections above already changed, so taking them
would be a logical conflict rather than a textual one.

## Rendering and ray tracing on RDNA 4

- **Ray activation is already on.** `VICTORY_ACTIVATE_RAYS` is present in this
  base and enabled unless it is set to `0`; the screen-probe activation pass is
  not skipped when ray tracing is off. The dark-outdoor workaround reported
  for another branch therefore needs no code change here.
- **Early depth is applied** as the opt-in above. It stays off by default: the
  RDNA 4 reports prefer the late test for glass and refraction.
- **Water light** is left out on 32-lane hosts in the NVIDIA branch because
  its wave-splitting path leaves dark tiles. AMD keeps the console's 64-lane
  waves, so that workaround does not apply and is not ported.
- **Seam loads** (multi-dword raw loads across a 64 KiB page) are not in the
  NVIDIA main branch; they exist only in a private investigation branch, so
  there is no source to port. The base still performs one `rawBufferLoad` for
  a multi-dword access.
- **Ambient fallback** is already present in this base
  (`VICTORY_AMBIENT_FALLBACK`).

## Not merged, and why

The large opt-in copy-pipeline / second-queue / staging experiment (DexNom
PR 32) is not merged. It is a 5,400-line branch that rewrites the copy
pipeline, the queues and the staging path, and every switch is off by
default. It is not a correction, it was not measured in game on this base,
and merging it beside the memory corrections above would be a logical
conflict. Its switches remain available in its own upstream branch.

## Build

Requirements: Rust 1.98.1 (pinned by `rust-toolchain.toml`), Visual Studio
Build Tools with the C++ x64 workload and a Windows 10/11 SDK.

```powershell
.\Initialize-FormatTables.ps1
cargo build --locked --release -p victory --features diagnostics --bins
```

The three programs are written to `target\release`:

- `victory.exe`
- `victory-play.exe`
- `victory-warm.exe`

Place them together outside this checkout. The launcher reads the title
executable path from `game-path.txt` beside it, or from its first argument.

## Run

Start without ray tracing first:

```powershell
.\victory-play.exe --no-rt --console series-x "D:\path\to\title.exe"
```

For the FSR Quality profile, put a PC FidelityFX upscaler provider
(`amd_fidelityfx_upscaler_dx12.dll`) in `fidelityfx\` beside the launcher, then:

```powershell
.\victory-play.exe --rt --console series-x --local-gpu-memory --fsr-quality --sparse-textures --no-upload-ahead --capture-readbacks --rt-write-stats
```

Ray tracing remains experimental on RDNA 4. Start with it off to separate
compiler and memory corrections from ray-tracing behaviour.

## Verification

The branch passes:

```text
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo test --workspace --locked --no-fail-fast
cargo test -p xtask --locked policy::tests::repository_passes_policy
```

`modules::display::tests::sdr_and_display_deferrals` fails on a host where the
power-request API returns `ERROR_NOT_SUPPORTED` (0x80070032). The same test
fails on the unmodified upstream commit in the same environment; it is not
caused by these changes.

## Source-only policy

No game executable, archive, texture, save or log is tracked. The upstream
asset policy is enforced by `cargo xtask policy`, and `.gitignore` refuses
console archives and captures. Do not add them to a commit or a release.
