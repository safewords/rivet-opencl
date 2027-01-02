# rivet-opencl

Runs [rivet's kernels](https://github.com/safewords/rivet-kernels) on Intel's and
AMD's cards through OpenCL. Imported as `opencl`.

It is one `gpu::driver::Driver`: how to load the OpenCL loader, how the cards are
found, and which form of the kernels each takes. The rest (memory, copies,
launches) is `gpu::driver::ComputeDevice` in
[rivet-gpu](https://github.com/safewords/rivet-gpu), the same for every card.

| Card | Driver | Kernels |
|---|---|---|
| Intel | `intel-opencl-icd` | SPIR-V |
| AMD | Mesa's, `mesa-opencl-icd` 25.2 or later with `RUSTICL_ENABLE=radeonsi` | SPIR-V, in Mesa's form (the feature `amd`) |
| AMD | ROCm's, `rocm-opencl-runtime` | machine code (the feature `amd`) |

It needs a loader and one of those at run time, and nothing at build time. It is
proven on an Intel Arc A310, and on an AMD RX 550 with Mesa 25.2.8. ROCm's OpenCL
has not run on a card yet: the tests, in rivet-codec, use the stand-in in
`src/standin.rs` (the feature `stand-in`).

What is particular to Mesa is in `src/mesa.rs`. Mind the sizes of buffers there:
with others, Mesa's cache can give two buffers one address, and that has hung a
card and its machine.

## An Arc card that OpenCL does not find

If QSV works on an Arc card and OpenCL says `CL_DEVICE_NOT_FOUND`, look for a
small BAR. The BAR is the window through which the CPU reaches the card's
memory. Without Resizable BAR it is 256 MiB, whatever the card has.

**How to tell.** Any of these:

- `clinfo -l`, or any OpenCL program, prints `WARNING: Small BAR detected` (newer
  versions: `Resizable BAR not detected`);
- `rivet devices` says `small` on its `PCI BAR` line;
- the kernel log has `Can't resize LMEM BAR - platform support is missing`.

**Why.** It is a decision of Intel's OpenCL runtime (`intel-opencl-icd`), and it
depends on the version and on the kernel's driver:

| Runtime | `i915` | `xe` |
|---|---|---|
| 25.18, and 25.22 | refuses the card | refuses the card |
| 25.27 and later | warns and uses it | refuses the card |

From 25.44 it also avoids copying through the small window. Read from Intel's
source ([the change](https://github.com/intel/compute-runtime/commit/60dfdda1a),
[the one for copies](https://github.com/intel/compute-runtime/commit/856c95432),
[`xe`](https://github.com/intel/compute-runtime/issues/997)). Checked on
an Arc A310 with a 256 MiB BAR, on `i915`: OpenCL finds no card with 25.18 and
25.22, and does with 25.27 and 26.01. With 26.01 all of rivet's general-core tests
pass there, as fast as on the same card with its whole BAR.

**What to do.**

- *A newer runtime*, with the card on `i915`. Nothing changes on the host. Intel's
  package repository for Ubuntu 24.04 ended at 25.18 when this was written
  (December 2026), so it comes from
  [Intel's releases](https://github.com/intel/compute-runtime/releases), with the
  compiler (IGC) and `libigdgmm12` each names. Never an older `libigdgmm12` than
  the installed one: that makes `apt` remove Intel's video driver, and QSV with
  it. Mind the version too: some of 2026 gave wrong results on
  this family of cards
  ([973](https://github.com/intel/compute-runtime/issues/973),
  [1031](https://github.com/intel/compute-runtime/issues/1031)).
- *The firmware*: Above 4G Decoding (Dell's servers may call it Memory Mapped I/O
  above 4 GB) and Resizable BAR, where it has them.
- *Not `xe`*: it refuses a small BAR in every version so far.
- *Not `pci=realloc`*, if the kernel log's `root bus resource` lines give no
  window above 4 GiB: there is no room to move a 4 GiB BAR to.

Seen on a Dell PowerEdge R330XL (BIOS 2.20.0) with an Arc A310, runtime 25.18: QSV
passed its tests and OpenCL found no card. When that happens rivet's error names
the installed runtime (on Debian and Ubuntu), the version the card needs, and the
kernel's driver if that is what is in the way. `rivet devices` says the same.

**Not QSV.** That is an Intel card's fixed-function encoder and decoder, in
[rivet-qsv](https://github.com/safewords/rivet-qsv).

## Committing

Formatting, clippy (with its pedantic lints) and the tests are checked before
a commit, so that what is pushed has passed them. Turn the hook on once in
each clone:

```sh
git config core.hooksPath .githooks
```

It runs the commands in [`.githooks/checks`](.githooks/checks) when a commit
stages something they could judge, and refuses the commit at the first that
fails.

## Licence

See [LICENSE.md](LICENSE.md) and [NOTICE](NOTICE).
