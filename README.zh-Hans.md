# AV1Vault Express

[繁體中文](README.md) ｜ **简体中文** ｜ [English](README.en.md)

拖入即转码的 AV1 工具：把视频或文件夹拖进窗口，自动完成**补帧、放大与 AV1 压缩**，并自动验收成品。
解压即可使用，无需安装 Python、FFmpeg 或其他环境。整条处理流程都在 NVIDIA 显卡上运行。

<p align="center">
  <img src="docs/screenshots/main-light-amber-zh-Hans.png" width="49%" alt="浅色＋橘黄色">
  <img src="docs/screenshots/main-dark-teal-zh-Hant.png" width="49%" alt="深色＋湖水绿">
</p>

## 功能

| 模式 | 内容 |
|---|---|
| 仅压缩 | 保留原分辨率和帧率，只做 AV1 硬件编码 |
| 补帧＋压缩 | 低于 60 fps 才补帧，优先整数倍（30→60、29.97→59.94、25→50、23.976→47.952）；已达 60 fps 则保持原帧率 |
| 放大＋压缩 | 分辨率放大 2 倍，最高 4K（长边 3840、短边 2160） |
| 补帧＋放大＋压缩 | 两者都做 |

- **全部固定为最快设置**，只需选择以上四种模式之一，无需调整任何参数。
- **自动找画质**：每个视频自动搜索 CQ，抽样片段须达到平均 VMAF ≥ 93，且最差 5% 的帧（P5）≥ 91。上一个视频的 CQ 只作为搜索起点，最终一定实测确认。
- **自动验收**：成品经 GPU 完整解码，核对帧数、音轨、字幕、章节与时长，抽样片段重新评分 VMAF，并计算 SHA-256。报告保存在输出文件夹的 `.reports`。
- **不碰原文件**：成品存到原视频旁的 `AV1Vault-Express` 文件夹，不会覆盖任何文件，重名时自动加编号。
- **智能跳过**：已转码且实际设置相同的视频直接跳过。
- **VR 支持**：左右式（SBS）、上下式（TB／OU）视频**左右眼分开**补帧和放大，避免两眼画面互相混入。
- **界面**：繁中／简中／English，深色／浅色／跟随系统，五种强调色；语言、配色和模式自动记忆。

进度条上方会显示“批次进度 · 当前阶段 · 文件名”，例如：

- 搜索质量时：`1/2 · 搜索质量：试 CQ 31（第 1 轮） · 视频.mp4`
- 正式编码时：`2/2 · GPU 编码中（CQ 41） · 视频.mp4`，实时 FPS 显示在右侧

## 使用方法

1. 在 [Releases](../../releases) 下载 `AV1Vault-Express-v1.0.0-win64.zip`，解压到任意位置，中文路径也可以。
2. 打开 `AV1Vault-Express.exe`，选择模式。
3. 把视频或文件夹拖进窗口，或点击“选择视频并开始”。也可以把视频直接拖到 exe 图标上，会沿用上次选择的模式。

**需求**：NVIDIA GeForce RTX 40 系列或更新显卡（需要 AV1 硬件编码器）、较新的驱动、Windows 10/11 64 位。

**限制**：
- 可变帧率（VFR）视频会跳过。
- HDR 视频不补帧，因为硬件补帧只支持 8-bit。补过帧的成品为 8-bit AV1。
- 文件没有立体标记、文件名也不含 SBS／TB／OU 的 VR 视频，会按 2D 处理。

## 本机测速与管线优化

测试机：RTX 4060 8 GB、8 线程 CPU。详见 [docs/BENCHMARKS.md](docs/BENCHMARKS.md)（繁体中文）。

| 项目（1080p） | 旧方法 | 现在 |
|---|---:|---:|
| 30→60 fps 补帧 | FFmpeg minterpolate（CPU）1.96 fps | NVIDIA FRUC＋AV1 编码 **140.8 fps** |
| 1080p→4K 放大 | AnimeVideo ncnn 约 1 fps | RTX VSR Q2＋AV1 编码 **68.0 fps** |
| 1080p30→4K60 一次完成 | — | VSR＋FRUC＋AV1 **44.8 fps** |
| CQ 搜索次数 | 每个 4–5 次 | 上一个视频的 CQ 猜中时 **2 次** |

## 授权

本仓库源代码采用 [MIT](LICENSE)。Release 包附带的第三方组件（NVEncC、FFmpeg、NVIDIA 运行时 DLL）各自保留原授权，详见 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。
