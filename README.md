# VIctory AMD — a union of the best community builds

A source-only compatibility layer that runs an Xbox Series title natively on
Windows from files the user supplies. This branch is a union of the strongest
community forks, with the AMD/RDNA corrections and the input work kept on top.

| Upstream | What this build takes |
|---|---|
| [Marvisak/VIctory](https://github.com/Marvisak/VIctory) | loader, runtime services, Direct3D 12 back end, shader recompiler |
| [fxceless/victory-fork](https://github.com/fxceless/victory-fork) | base of the renderer-port line, texture read-back, memory work |
| [DexNom/VIctory](https://github.com/DexNom/VIctory) | AMD/RDNA corrections, FSR 4 bridge, ray tracing, sparse textures |
| [Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD) | renderer ports, thin list recording, async submission, land/timeline, card steps, ambient stand-in, replay |
| [FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY) | render-target and shader corrections |
| [myokex/victory-amd](https://github.com/myokex/victory-amd) | guarded views and reads into title memory |

Every ported change keeps its source commit and author in the history. The
measurements and the reasons are in [docs/findings.md](docs/findings.md).

## The goal

**A stable 30 fps or more without ray tracing, then as high a frame rate and as
low frame times as the PC allows**, on an AMD RX 7900 XTX first and on PCs with
32 GB (later 16 GB) of RAM.

The way there is **porting, not emulating**: patching the title's renderer so it
behaves the way a PC renderer does, rather than having the layer watch and copy
the console's shared memory every frame. Shaders are translated ahead of time
into a versioned store that is kept between builds. Ray tracing stays optional
and off by default. The picture comes after the frame rate: texture pop-in and
lighting that is too bright or too dark when walking indoors are next in line.

**This repository contains no game files, code or assets.** You need your own
copy of the game. It is not affiliated with or endorsed by the game's developer
or publisher.

## What this branch adds

- **DualSense over USB and Bluetooth**: the controller is opened on both buses,
  its padded Bluetooth report `0x01` and full report `0x31` are decoded, and it
  feeds the one-pad hub beside the XInput slots.
- **The AMD/RDNA corrections carried by the union**: non-uniform heap handles
  for buffer size queries, the compiler-fault guard around pipeline creation,
  the texture mip cap, and AVX2 changed-run compares.
- **The renderer-port and submission work of the Belobug `a-publier` tree**:
  constants, descriptor, CBV, guard and journal ports, thin list recording,
  async submission, land/timeline, and card steps.

The submission work is on in `scripts\play.ps1`; the switches below name each
one, and `-Safe` leaves the newest of them off. The five renderer ports are
measured but off by default, as in Belobug's own `play.ps1`; they go in through
`-More @{VICTORY_PORT_CONSTANTS='1'; VICTORY_PORT_CBV='1'; ...}` on a machine
with commit to spare (this 31.6 GB one ran out of commit while loading once the
texture cap was raised as well).

## Where it stands (2026-11-26)

The figures below are the upstream base's. This union has also been booted on an
RX 9070 (16 GB) at 3840x2160: 30 fps at the front end, 16 draws a frame, and
about 4 GB of private memory.

The upstream base was tested on one machine only: Windows 11, Intel i9-12900K,
64 GB RAM, Radeon RX 7900 XTX, ray tracing off.

| | |
|---|---|
| City street, Series S profile, renderer patches 1, 2, 5, 6 and 7 on | about 45 ms a frame (about 22 fps, 44.9 ms in run merge-5) |
| Same, patches 1, 2, 5 and 6 | 45.6 ms, p95 47 ms |
| Same, patches 1, 2 and 5 | 47.3 ms (about 21 fps), p95 49 ms |
| Series X profile, patches 1+2 | about 53 ms (about 19 fps) |
| Same scene before the patches | 57-75 ms (13-17 fps) |
| Shaders the title uses that translate | all of them (25,790 of 25,985; the rest are unused geometry shaders) |
| Memory | about 30 GB of private memory, 10.5 GB of VRAM: **64 GB of RAM recommended** for now |

It started at 280 ms a frame in the same scenes three days earlier. What sets
the frame now is the one thread that submits the title's work to the card
(about 40 ms); the card itself needs about 36 ms and now waits about 7 ms a frame with nothing queued.

### CPU per-thread speed sets the frame rate

**The numbers above are one fast desktop CPU: an i9-12900K at 5+ GHz.** The
frame is bound by a single submitting thread and by single-threaded memory
copy/merge work, so it scales with one core's clock and IPC, not with the
number of cores or with the GPU.

Measured on a **3.5 GHz first-generation Ryzen Threadripper 1920X** (12 cores /
24 threads, Zen 1), same build, same settings, Series X profile:

| | |
|---|---|
| World | **about 10 fps (100–112 ms a frame)** |
| GPU | 0–12 ms, idle between submissions |
| Threads beyond 6 | no gain: the submitting thread and the copies are the limit |

So the "20 fps and more" figures are for a modern 5 GHz high-IPC CPU. A part
with roughly half the per-thread throughput lands near **10 fps**, not 20+.
Correct the expectation by per-thread performance before comparing machines.

### Renderer patches (off by default while they are tested)

| Switch | What it does |
|---|---|
| `VICTORY_PORT_CONSTANTS=1` | The title's 174 MB constants heap is read by the card where the title writes it: no uploads, no fills |
| `VICTORY_PORT_DESCRIPTORS=1` | The title's descriptor-table stores are patched (byte-checked) to report the slots they write, instead of a scan of ~600,000 slots a frame |
| `VICTORY_PORT_CBV=1` | Translated shaders read constant buffers in place as raw bytes (~22,000 fills a frame to none; -4.7 ms) |
| `VICTORY_PORT_GUARD=1` | The write guards' lock is shared by faults and refreshes, with a claim per 64 KiB block; the submission's planning runs beside it (title threads' waits 29 ms to ~2 ms a frame; -2 ms) |
| `VICTORY_PORT_JOURNAL=1` | The heaps' records are asked for at the title's submit, and the journal's notes are split into 64 parts with locks of their own (the submit thread's waits ~5 ms + 1 ms to ~0.3 ms; -1 to -3 ms) |

### Other switches

| Switch | What it does |
|---|---|
| `--console series-s` | The Series S profile: 1080p output, about 5 ms faster, a softer picture |
| `VICTORY_OUTPUT=1920x1080` | The title renders to that output size itself (Series X profile; about 16 ms less card time) |
| `VICTORY_FRAME_INTERVAL_MS=16.667` | Lets the title go above 30 fps (menus and videos reach 60; the game's clock stays right) |
| `VICTORY_AMBIENT_SETTLE` | How fast light settles after walking indoors (on by default, `250,3`; `0` turns it off) |
| `VICTORY_TEXTURE_STORE=1` | Converted textures kept between runs (about 8 ms a frame for now: off) |

What is known to be wrong:

- Trees, signs and far objects flicker in the distance in some places.
- Lighting is too bright or too dark after walking indoors, until the title has
  run for a while; rooms with little direct light are too dark without `-RayTracing`.
- Textures of what just came into view appear late while the title streams.
- The first run of a new build stutters while the driver makes pipelines
  (`victory warm` makes them ahead).
- Recording a frame in the world makes the title's own watchdog end it.

## Archive run on Windows 10 (2026-11-28)

This tree was archived after a debugging session on a second machine. It is the
same code, with the CPU-side changes listed below. **That machine has a slow
per-thread CPU, so it runs at about 10 fps where the figures earlier in this
file, from a 5+ GHz CPU, say 20 fps and more.** The GPU is idle between
submissions; one core's speed is the frame.

**Test machine**

| | |
|---|---|
| OS | Windows 10 Enterprise LTSC 2021, 10.0.19044 x64 |
| CPU | AMD Ryzen Threadripper 1920X, 12 cores / 24 threads, 3.5 GHz base (Zen 1) |
| RAM | 64 GB (about 74 GB commit limit) |
| GPU | AMD Radeon RX 7900 XTX 24 GB (24,533 MB reported), driver 32.0.31036.15 |
| Display | Parsec virtual display, 2560×1440 desktop |
| D3D12 | DirectX 12 Agility SDK 1.620 (`D3D12Core.dll`) beside `victory.exe` |
| Build | `cargo build --locked --profile diag -p victory --features diagnostics` |

**What it measured**

| | |
|---|---|
| Menus, Series X profile | 28–30 fps |
| World, 4,800–5,200 draws/frame | **9–11 fps, about 100–112 ms a frame** |
| Dirty title copies | about 100 MB/frame, 28–31 ms |
| Copy-back (relay) | about 44 MB/frame, 53–62 ms |
| GPU | 0–11 ms |
| Frame time per 1,000 draws | 35.4 ms before this session's changes, **about 21 ms after** |
| Exception in 240 s runs | none (clean exit) |

The absolute frame rate is still CPU bound. What changed is how much scene fits
in the same time: earlier runs did 3,300–3,800 draws at the same fps; these do
4,800–5,200.

**Correcting the earlier figures:** a 20 fps result assumes a modern 5 GHz
high-IPC core. This 3.5 GHz Zen 1 part has roughly half that per-thread
throughput and lands at **10 fps**, with the same code and the GPU waiting.
Core count does not make it up — 12 cores / 24 threads change nothing because
one submitting thread and the copy/merge work are the limit.

**Changes in this session**

- **`Shadow::nothing_new` is lock free**: per-page copy state and the two
  whole-range shortcuts are one `RwLock<CopiedState>`, and `has_pending` is an
  `AtomicBool` mirror of `!pending.is_empty()`, so a refresh checks nothing
  with a mutex (was three locks per range, about 9,000 ranges a frame).
- **AVX2 compare in landings**: `take` uses `word_runs` (AVX2, 32 bytes at a
  time) instead of `dword_runs` with no gap.
- **Smaller work units**: `WIDE_JOB` 1 MiB → 256 KiB, `take_all` LONG/PART
  1 MiB/256 KiB → 256 KiB/128 KiB, so snapshots and long ranges spread over all
  workers.
- **Every title buffer lives in VRAM** in the launcher
  (`VICTORY_CARD_BUFFERS_MIN_KB=64`, the title's buffer granularity): shader
  writes there are compared on the card and only changed pieces come back.
  Carding buffers of 1 MiB and more gave about 108 ms a frame here; every
  buffer gave **about 102 ms** (prep 77 → 68 ms, copies 31 → 25 ms, at the
  same ~4,850 draws). The 24 GB card has room (the budget read 23,746 MB, of which 5,936 MB for buffers); the code's VRAM budget scales
  the limit down on smaller cards.
- **Thread counts**: `VICTORY_LAND_THREADS=12`, a new
  `VICTORY_WIDE_THREADS=12`, `VICTORY_VIEW_THREADS=8` and
  `VICTORY_UNDER_THREADS=8` in `scripts/play.ps1`.
- **Title priorities are left as the title sets them** (the earlier
  `VICTORY_TITLE_PRIORITIES=0` is gone), which keeps the audio and streaming
  threads from starving under our workers.
- **The mouse is no longer hidden or re-centred by default**:
  `VICTORY_KBM_LOCK=0` in `scripts/play.ps1` leaves the cursor free (buttons
  still work, the right-stick look is off). `VICTORY_KBM_LOCK=1` restores the
  look. Useful when debugging beside the game.
- **`VICTORY_XMEM_COMMIT=1`** (new, off): the title's page-pool sections are
  made `SEC_COMMIT` so the GPU side can open them as DX12 heaps, with an
  automatic fallback to `SEC_RESERVE` when Windows refuses the commit. Harmless
  on its own; kept for the in-place work.
- **`VICTORY_INPLACE=3`** (new, off): a prototype that opens a committed pool
  section as one cached `ID3D12Heap` and places read-only buffers at their
  section offsets. It is **parked**: merely opening the heaps is stable, but
  using placed buffers crashes the title at `victory-image+0x23cf683` during
  world load, because the pool remaps its views continuously and descriptor
  slots keep the retired buffers' addresses. `VICTORY_INPLACE_SECTION_MAX_MB`
  and `VICTORY_INPLACE_SECTION_OPEN_ONLY=1` are diagnostics from that work.
- **`scripts/play.ps1` fixes**: the slow-frame watcher is locale-aware (the
  engine prints `ms/frame` with a decimal comma here, which the old pattern
  never matched) and a broken regex that stopped the script before launch is
  fixed.

**Not done**: lazy copy-back. The title reads its own memory with plain loads,
and the fault handler only intercepts writes (and our own copies), so deferring
a landing would hand the title stale bytes. A sound version needs read faults or
per-flight holding buffers; it is not a flag.

**Tried on 2026-11-28, not adopted**

- **`VICTORY_RELAY_PREFETCH=1`** (new, off): the thread that lands flights
  keeps two groups of flights in hand and queues the next group's fetch
  while the one before it is merged, both on one copy queue so their copies
  still run in the order they were issued. The fetch wait fell (28 to
  20 ms a frame) but the frame did not: 240 s world medians were 104.5 ms
  with it off and 112.1 ms with it on, at the same ~4,860 draws (earlier
  off runs: 101.8 ms), all inside this machine's run-to-run spread. The
  thread that copies back is not what ends the frame; it stays off.
- **`VICTORY_REFRESH_MERGE=1`** (new, off): joins a flush's refreshes of
  one copy that overlap or touch before they run. Nothing to join: 4,442
  refreshing ranges came out as 4,442 (they are already disjoint when a
  flush is built), and the late median did not move (109.5 ms). It stays
  off.
- **`VICTORY_GUARD_MODE`** (new; 0 no guards, 1 a landing batch opens its
  blocks at once, 2 as before — the default): measured on the same scene,
  mode 0 is unusable (view memory is then not tracked and refreshes copy
  whole ranges: **2,076 ms a frame, 10 GB of copies**), mode 1 costs more
  than it saves (late median 114.8 ms against 105.5 ms, and it opens more
  blocks than the piece path, which opens only the pages that differ: 444
  against 324 guarded a frame). The guards' cost (34.6 ms a frame summed)
  is per block that really changes; it does not batch away. Default 2.
- **GPU compute detiling** of the tiled textures was planned from the
  earlier 12.8 ms (heap pass) + 9.4 ms (refreshes) figures. Rerun, that
  work is 1.0-1.4 ms a frame on the submitting thread and 1.8 ms in the
  refreshes, so a compute pass plus a buffer-to-texture copy would save
  about 2 ms at best. It was not written.

## How to run it

You need Windows 10/11 x64, a CPU with AVX2, a Direct3D 12 GPU with shader
model 6.6 and mesh shaders, Rust (the toolchain is pinned), the MSVC build
tools, and your own dump of the title.

```powershell
git clone https://github.com/xLunarDeveloper/VIctory-AMD.git
cd VIctory-AMD
copy victory.example.toml victory.toml      # then set your paths, outside this folder
cargo build --locked --profile diag -p victory --features diagnostics
scripts\play.ps1 -Exe <path of your copy's executable>
```

`scripts\play.ps1 -Safe` leaves out the newest, faster ways; try it first when
something is wrong. `-RayTracing` turns the title's ray-traced indirect light on.

For PC FSR 4.1.2, set `[paths].fidelityfx_dir` in `victory.toml` or
`VICTORY_FIDELITYFX_DIR` to the folder containing AMD's signed
`amd_fidelityfx_upscaler_dx12.dll`. Use the DirectX 12 upscaler in
`Kits/FidelityFX/signedbin`. [AMD FSR SDK 2.4.0](https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/tree/v2.4.0/Kits/FidelityFX/signedbin)

`scripts\play.ps1 -Exe <path> -Fsr4K quality` selects 2560×1440 input for
the retail 1.0.2.1 Series X 4K SDR profile. `balanced` selects 2258×1270
and `performance` selects 1920×1080. All three output 3840×2160. With
`victory run` directly, set `VICTORY_FSR_4K` to the preset name.
The log reports the provider at context creation and the actual input and
output sizes at the first successful temporal dispatch. The title profile
and PC FidelityFX bridge were ported from [DexNom/VIctory](https://github.com/DexNom/VIctory/commit/ab34a8b21477c94da2a6cf07249138e8bc84602e).

On a hybrid-graphics PC, the runtime and offline pipeline checks prefer a
high-performance adapter with Shader Model 6.6. The runtime logs its adapter
name, PCI vendor and device IDs, and dedicated VRAM. Set
`VICTORY_D3D12_ADAPTER` to a zero-based DXGI index or part of the adapter's
name to select it explicitly. With the launcher, pass
`-More @{VICTORY_D3D12_ADAPTER='NVIDIA'}`.

Before the first run, ahead of time (both can be stopped and go on later):

```powershell
target\diag\victory.exe shaders <the shader archives>   # every shader translated, minutes
target\diag\victory.exe warm --used                     # pipelines earlier runs drew with, for a new driver or build
```

Commands, debugging switches and upstream's own description:
[docs/README-fxceless.md](docs/README-fxceless.md). Every `VICTORY_...` switch is
described in a comment where it is read.

## Testing

`cargo test --workspace --locked --no-fail-fast` is green. One shader test is
ignored on purpose: on RDNA 4 the AMD compiler faults on
`the_record_count_of_a_structured_buffer_read_by_index` with an access
violation, while the same shader passes on WARP when
`VICTORY_D3D12_ADAPTER='Microsoft Basic Render Driver'` is set. The runtime's
pipeline guard catches the same compiler fault when the title hits it.

## What is different here

In short; the reasons and the measurements are in [docs/findings.md](docs/findings.md).

- **List calls are written down, not carried out, on the title's threads**
  (`VICTORY_THIN`): eight threads of ours translate them.
- **Submissions are prepared by a thread of ours and joined**
  (`VICTORY_ASYNC_SUBMIT`, `VICTORY_JOIN_PARTS`), with what can be spread over
  threads spread: refreshes, compares (AVX2), descriptor records, landings.
- **What shaders wrote comes back beside the write guards**, by the dwords that
  changed, on a thread of its own (`VICTORY_RELAY`, `VICTORY_LAND`).
- **Buffer fills that need bytes still on the card are done on the card**
  (`VICTORY_CARD_STEPS`) instead of waiting for it.
- **The title's writes are caught more cheaply**: one view opened at a fault,
  blocks that rest, places in the title's code that look before they write.
- **Textures go up on a copy queue of their own** and a slot shows one only after
  its upload ran, which also ended a device loss that came every 15 minutes or so.
- **Boats float**: textures that shaders write and the title's CPU reads go back
  to title memory (from fxceless and Geckomacabre, on by default here).
- **A DualSense of its own**: USB and Bluetooth, both report layouts, feeding
  the one-pad hub
  ([dualsense.rs](crates/victory-hle/src/modules/gameinput/dualsense.rs)).
- **Frame record and replay** with per-pass times and shader variants compared
  turn by turn ([docs/replay.md](docs/replay.md)).

## Credits

This is a tree of other people's work with more on top. The history is kept, and
commits taken from elsewhere name the commit and its author.

- **[xLunarDeveloper/VIctory-AMD](https://github.com/xLunarDeveloper/VIctory-AMD)**:
  this union, the DualSense Bluetooth input, and the AMD/RDNA branch work.
- **[VIctory](https://github.com/Marvisak/VIctory)** by Marvisak and its
  contributors: the loader, the runtime services, the Direct3D 12 back end and
  the shader recompiler.
- **[fxceless/victory-fork](https://github.com/fxceless/victory-fork)**: the fork
  this one started from, and the people whose pull requests it carries.
- **[DexNom/VIctory](https://github.com/DexNom/VIctory)**: ray tracing fixes,
  cube gradients, sparse textures.
- **[Belobug/VIctory-Belobug-AMD](https://github.com/Belobug/VIctory-Belobug-AMD)**:
  the ambient light idea, pipeline workers, and work by romainhedouin.
- **[FQY55kai/ZJOU-VICTORY](https://github.com/FQY55kai/ZJOU-VICTORY)**.
- **[myokex/victory-amd](https://github.com/myokex/victory-amd)**: the guard over
  every view of a page (with Spexivus, joroyt and tightfall), and Joshua Odom's
  reads into title memory.
- **Geckomacabre** and **cxy0072019-sketch**: the texture read-back.
- **[XCL](https://github.com/ivall/xcl)** (GPL-2.0-only) was read for how the same
  title behaves under another layer; no code of it is here.
- This fork's changes were made with [Claude Code](https://claude.com/claude-code).

## License

GPL-3.0-or-later, as VIctory. See [LICENSE](LICENSE); the one file that is not
covered is named in [docs/asset-policy.md](docs/asset-policy.md).
