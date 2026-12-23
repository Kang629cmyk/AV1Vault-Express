<p align="center"><img src="docs/guide/moon-jade.png" alt="月影幽蘭 Moonshade Orchid" width="400"></p>

<h1 align="center">AV1Vault Express</h1>

<p align="center"><img src="docs/guide/moon-jade-icon.png" alt="" width="26"> Moonshade Orchid</p>

[繁體中文](README.md) ｜ [简体中文](README.zh-Hans.md) ｜ **English**

<p align="center"><b>Drop a video. Let your GPU encode AV1.</b> Smooth motion, upscale and compress in one pass. Keep the original.</p>

<p align="center"><strong>1.1.0-rc.1 · Release candidate</strong> · Windows 10 / 11 x64 · NVIDIA RTX 40+</p>

[**Public releases and SHA-256**](https://github.com/Kang629cmyk/AV1Vault-Express/releases/latest) · [Changelog](CHANGELOG.md)

This link opens the latest public release. The RC1 test archive is distributed separately.

<p align="center"><img src="docs/screenshots/preview-1.1.0-en.png" width="720" alt="1.1.0-rc.1 during encoding · 2× capture. FPS is a live reading for a synthetic clip."><br><em>1.1.0-rc.1 during encoding · 2× capture. FPS is a live reading for a synthetic clip.</em></p>

## What changed in 1.1.0?

Release candidate for testing. Includes notices for the custom VMAF build and license texts for its runtime libraries.

More reliable, with less waiting. Encoding speed, interpolation and upscaling results are unchanged.

Area|1.0.1|1.1.0-rc.1
---|---|---
Losslessly cut videos|Some lost opening frames and failed verification|Visible opening frames kept, conversion completes
MP4 remuxed from MKV|Could sample one frame off, then re-encode|Samples line up
Quality scoring|CPU|GPU first, CPU as fallback
Output larger than source|No notice|Notice when done
Visual C++ runtime|App might not open without it|No separate install for the app
Encoding speed|Same|Same
Interpolation and upscaling|Same|Same

**About 20–38% less total time** on short clips tested on an RTX 4060 with 1.0.2-rc.2 versus 1.0.1. On one MP4 remuxed from MKV, extra encodes fell from **two to zero** and output size dropped from **51.4 MB to 44.3 MB**.

### Total time on short clips

1080p30 · mean of two 40 s clips.
VR SBS 3840×1920 · one 8 s clip.

Area|1.0.1|1.0.2-rc.2|Change
---|---:|---:|---:
Compress|46.5 s|36.5 s|-22%
Interpolate|55 s|43.5 s|-21%
Upscale to 4K|150.5 s|93 s|-38%
Both effects|219.5 s|153 s|-30%
VR compress|166 s|121 s|-27%
VR interpolate|170 s|120 s|-29%

Measured on an RTX 4060. These comparisons used 1.0.2-rc.2. They have not been repeated on 1.1.0-rc.1. Most savings come from test encodes and verification, so longer videos may save a smaller share. The two groups use different clip lengths and are not comparable.

**Full-video VMAF, compression only** · Clip one scored 94.8 → 94.4 with an 8% smaller file. Clip two scored 98.1 → 98.1 with unchanged size.

> [!WARNING]
> **Upgrading from 1.0.1?** The app does not scan your library. Adding a source converted only by 1.0.1 will create another output and keep the old one. Check free space before dropping a folder.

<details>
<summary>Per-clip times, method and quality</summary>

Slash-separated values refer to two different 40-second 1080p30 clips in the same order. Compression and interpolation each averaged two runs per clip per version, alternating order. Upscaling, both effects and the 8-second 3840×1920 VR SBS tests ran once per case per version. Jobs ran sequentially on an otherwise idle GPU. Percentages use mean times per row, rounded to whole percentages.

Mode|1.0.1 (s)|1.0.2-rc.2 (s)|Time saved
---|---:|---:|---:
Compress|44 / 49|34 / 39|10 s (22%)
Interpolate|54 / 56|43 / 44|11.5 s (21%)
Upscale to 4K|151 / 150|93 / 93|57.5 s (38%)
Both effects|228 / 211|158 / 148|66.5 s (30%)
VR SBS compress|166|121|45 s (27%)
VR SBS interpolate|170|120|50 s (29%)

Full-video VMAF was measured only for 2D compression. The first clip scored 94.8 → 94.4 with an 8% smaller file. The second had the same score and size. Smaller outputs are not guaranteed.

[Method and earlier tests (Traditional Chinese)](docs/BENCHMARKS.md)

</details>

## Convert your first video

Use a recent NVIDIA driver. For 4K, 16 GB of system RAM is recommended.

1. Extract `AV1Vault-Express-v1.1.0-rc.1-win64.zip` into a separate folder.
2. Open `AV1Vault-Express.exe`. Choose **Compress only** to keep the size and frame rate.
3. Drop a video to start. Find the result in the `AV1Vault-Express` folder next to the source.

<p align="center"><img src="docs/guide/start-en.png" width="640" alt="Pick a mode, drop a file and find its output in a subfolder"></p>

## Which mode should I use?

Goal|Mode|From 1080p30
---|---|---
AV1 only|Compress only|**1080p30**
Smoother motion|Interpolate|**1080p60**
Larger picture|Upscale|**4K30**
Both|Interpolate + upscale|**4K60**

Examples assume 16:9 SDR. Upscaling stops at 2× or 3840×2160. Interpolation applies below 60 fps and favors whole multiples, such as 25 → 50 or 23.976 → 47.952. **Either effect can increase file size.**

## Read the result

- **Done** · Open Details for logs and the output folder. Name conflicts get a number.
- **Skipped** · Matching settings, a valid report and an unchanged result skip a repeat conversion. To redo it, move the output first. Variable frame rate (VFR) inputs are also skipped.
- **Below target** · After up to two retries the last file is kept. The same version and settings retain the warning on a repeat run.

**VR and HDR** · Use `SBS` for side-by-side or `TB` / `OU` for top-bottom in the filename. Without stereo metadata or a filename tag the video is treated as 2D. Effects run per eye. HDR skips interpolation. Interpolated output is 8-bit.

<details>
<summary>How quality checks work</summary>

<p align="center"><img src="docs/guide/checks-en.png" width="640" alt="Sample, encode, decode and recheck"></p>

CQ search typically samples three one-second clips. Each must average at least 93 VMAF with a 5th percentile of at least 91. Scores measure compression loss against processed reference frames. They cannot judge whether motion looks natural. Verification decodes the complete file and checks audio, subtitles, chapters and duration. Find SHA-256 and results in `.reports`.

</details>

<details>
<summary>Progress and appearance</summary>

The search shows CQ and trial number. Encoding shows live FPS. The app remembers your language, theme and mode. Drop a file onto the EXE to reuse the last mode.

</details>

---

<details>
<summary>Building from source</summary>

Needs Rust (MSVC toolchain) and Visual Studio 2022 Build Tools with C++.

```
build.cmd build --release
build.cmd test --release
```

`target\release\AV1Vault-Express.exe` must sit next to `bin\` (NVEncC, ffmpeg, ffprobe) and `SHA256SUMS.txt`; the release ZIP is the easiest starting point.

</details>

## License

Express source is licensed under [MIT](LICENSE). The custom scoring build uses Netflix/vmaf (BSD-2-Clause-Patent) and LLVM and MinGW runtime libraries. NVEncC, FFmpeg and NVIDIA components retain their respective licenses.

[Third-party notices](THIRD-PARTY-NOTICES.md) · [License texts](docs/third-party/)

---

<p align="center"><img src="docs/guide/moon-jade.png" alt="月影幽蘭 Moonshade Orchid" width="175"></p>

[AV1Vault Express](https://github.com/Kang629cmyk/AV1Vault-Express)
