# AV1Vault Express

[繁體中文](README.md) ｜ [简体中文](README.zh-Hans.md) ｜ **English**

A drag-and-drop AV1 converter. Drop videos or folders on the window and it **interpolates frames, upscales and encodes to AV1** on its own, then checks the result.
Unzip and run: no install, no Python, no FFmpeg setup. Encoding uses the NVIDIA GPU. Some edited clips use CPU decoding.

<p align="center">
  <img src="docs/screenshots/main-dark-rose-en.png" width="49%" alt="Dark with rose accent">
  <img src="docs/screenshots/batch-done-en.png" width="49%" alt="Batch finished, details open">
</p>

## Features

| Mode | What it does |
|---|---|
| Compress only | Keeps resolution and frame rate; AV1 hardware encode |
| Interpolate | Only below 60 fps, whole multiples first (30→60, 29.97→59.94, 25→50, 23.976→47.952); 60 fps sources stay as they are |
| Upscale | 2× resolution, capped at 4K (3840 long side, 2160 short side) |
| Interpolate + upscale | Both |

- **Fixed fastest settings.** Nothing to tune: you only pick one of the four modes above.
- **Automatic quality.** CQ is searched per video so the sampled spans reach a mean VMAF ≥ 93 and P5 ≥ 91 (P5 is the worst 5% of frames). The previous video's CQ is only a starting point; the result is always measured.
- **Automatic checks.** The output is fully decoded on the GPU. Frame count, audio, subtitles, chapters and length are checked, the sampled spans are re-scored with VMAF, and a SHA-256 is computed. If the re-scored samples miss the targets, the video is re-encoded at CQ − 1, up to two retries; if it still misses, the last output is kept and marked "below quality target". Reports go to `.reports` in the output folder.
- **Originals are never touched.** Results go to an `AV1Vault-Express` folder beside each video. Nothing is overwritten; a number is added when a name already exists.
- **Smart skip.** Videos already converted with the same effective settings are skipped. A video that stayed below the quality target with the same version and settings is not redone either, but it is counted as "below quality target" in the batch result.
- **VR.** Side-by-side and top-bottom videos are interpolated and upscaled **per eye**, so the two views never bleed into each other.
- **Interface.** Traditional Chinese, Simplified Chinese and English; Light, Dark or System theme; five accent colours. Language, colours and mode are remembered.

The line above the progress bar shows batch position, stage and file name, for example `2/2 · GPU encoding (CQ 41) · video.mp4`. While encoding, the live FPS appears on the right.

## Usage

1. `AV1Vault-Express-v1.0.2-rc.2-win64.zip` — Extract the release candidate to a separate folder. Upgrading does not scan your library. The first time you add a source converted only by 1.0.1, this build converts it again and keeps the old output. Check available space before adding a folder. Dragging the same input again with matching settings, a verified report and unchanged output skips it in this build.
2. Run `AV1Vault-Express.exe` and pick a mode.
3. Drop videos or folders on the window, or click "Select videos to start". You can also drop videos onto the exe icon; it uses the last mode.

**Requirements:** NVIDIA GeForce RTX 40 series or newer (AV1 hardware encoder), a recent NVIDIA driver, Windows 10/11 64-bit. For 4K, 16 GB of system memory or more is recommended (a 4K 10-bit short clip used about 4.5–4.9 GB during verification).

**Limits:**
- Variable-frame-rate videos are skipped.
- HDR videos are not interpolated, because hardware frame interpolation is 8-bit only; interpolated results are 8-bit AV1.
- A VR video with no stereo tag and no SBS/TB/OU in its name is treated as 2D.

## Pipeline

```
source ─► NVDEC ─► RTX VSR (2×, max 4K) ─► NVIDIA FRUC optical-flow interpolation ─► AV1 NVENC
            │                                                                          │
            └──────── 3 × 1 s sample spans, CQ search to VMAF 93 / P5 91 ◄─────────────┘
                                                                                       ▼
                 full GPU decode check, sampled VMAF re-score, SHA-256, report ─► result
```

VR: two NVEncC processes each handle one eye and emit raw frames (Y4M). The app stacks them back side-by-side or top-bottom and feeds a third NVEncC that encodes.

## Local benchmarks

Test machine: RTX 4060 8 GB, 8-thread CPU. Full numbers in [docs/BENCHMARKS.md](docs/BENCHMARKS.md) (Traditional Chinese).

| Task (1080p) | Before | Now |
|---|---:|---:|
| 30→60 fps interpolation | FFmpeg minterpolate (CPU) 1.96 fps | NVIDIA FRUC + AV1 encode **140.8 fps** |
| 1080p→4K upscale | AnimeVideo ncnn ~1 fps | RTX VSR Q2 + AV1 encode **68.0 fps** |
| 1080p30→4K60 in one pass | — | VSR + FRUC + AV1 **44.8 fps** |
| CQ search trials | 4–5 per video | **2** when the previous video's CQ is right |

## Building from source

Needs Rust (MSVC toolchain) and Visual Studio 2022 Build Tools with C++.

```
build.cmd build --release
build.cmd test --release
```

`target\release\AV1Vault-Express.exe` must sit next to `bin\` (NVEncC, ffmpeg, ffprobe) and `SHA256SUMS.txt`; the release ZIP is the easiest starting point.

## License

Source code in this repository: [MIT](LICENSE). The third-party components bundled in the release package keep their own licenses: NVEncC (MIT), FFmpeg (GPLv3), and the NVIDIA runtime DLLs (redistributed unmodified under NVIDIA's SDK terms). See [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
