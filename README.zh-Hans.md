<p align="center"><img src="docs/guide/moon-jade.png" alt="月影幽蘭 Moonshade Orchid" width="400"></p>

<h1 align="center">AV1Vault Express</h1>

<p align="center"><img src="docs/guide/moon-jade-icon.png" alt="" width="26"> Moonshade Orchid</p>

[繁體中文](README.md) ｜ **简体中文** ｜ [English](README.en.md)

<p align="center"><b>拖入视频，交给显卡转成 AV1。</b> 补帧、放大、压缩，一次完成。原片保留在原处。</p>

<p align="center"><strong>1.1.0-rc.1 · 候选版</strong> · Windows 10 / 11 x64 · NVIDIA RTX 40+</p>

[**查看公开版与 SHA-256**](https://github.com/Kang629cmyk/AV1Vault-Express/releases/latest) · [Changelog](CHANGELOG.md)

此链接指向最新公开版。RC1 测试包单独提供。

<p align="center"><img src="docs/screenshots/preview-1.1.0-zh-Hans.png" width="720" alt="1.1.0-rc.1 编码中 · 2 倍截图，FPS 为合成短片的实时读数"><br><em>1.1.0-rc.1 编码中 · 2 倍截图，FPS 为合成短片的实时读数</em></p>

## 1.1.0 改进了什么？

本版为测试用候选版。补充了自编译 VMAF 评分组件的来源说明和运行库许可文本。

这次重点是更可靠、等待更短。正式编码速度、补帧和放大的效果没有改变。

项目|1.0.1|1.1.0-rc.1
---|---|---
无损剪辑的视频|部分会丢失开头画面，验收失败|保留可见的开头画面，正常完成
MKV 转封装的 MP4|可能抽错一帧，误判未达标并重压|抽样已对齐
画质评分|CPU|GPU 优先，不可用时改用 CPU
成品比原片大|没有提示|完成时提醒
Visual C++ 运行库|系统没有时可能无法打开|主程序不再需要另外安装
正式编码速度|相同|相同
补帧、放大效果|相同|相同

**短片总耗时减少约 20～38%**，实测为 RTX 4060 上的 1.0.2-rc.2 对比 1.0.1。同一段 MKV 转封装 MP4 的额外重压从 **2 次降至 0 次**，成品从 **51.4 MB 降至 44.3 MB**。

### 短片总耗时

1080p30 · 两段 40 秒视频的平均。
VR SBS 3840×1920 · 一段 8 秒视频。

项目|1.0.1|1.0.2-rc.2|降幅
---|---:|---:|---:
压缩|46.5 s|36.5 s|-22%
补帧|55 s|43.5 s|-21%
放大至 4K|150.5 s|93 s|-38%
补帧＋放大|219.5 s|153 s|-30%
VR 压缩|166 s|121 s|-27%
VR 补帧|170 s|120 s|-29%

RTX 4060 实测。测速版本为 1.0.2-rc.2，本候选版未重新计时。省下的主要是试压和验收时间，视频越长，节省比例可能越小。两组视频长度不同，请勿互相比较。

**纯压缩整片 VMAF**　第一段 94.8 → 94.4，成品小 8%。第二段 98.1 → 98.1，大小相同。

> [!WARNING]
> **从 1.0.1 升级**　程序不会自动扫描片库。首次重新加入只在 1.0.1 处理过的原片时，会再次转码并保留旧成品。批量添加前请检查可用空间。

<details>
<summary>逐片秒数、测试方法与画质</summary>

斜线前后分别为两段 1080p30 短片，各 40 秒。每版每段的压缩和补帧各跑两次，交换顺序后取平均。放大、补帧加放大和 8 秒 VR SBS（3840×1920）每版各跑一次。测试依次进行，GPU 无其他任务。降幅按各组平均秒数计算，四舍五入至整数。

模式|1.0.1（秒）|1.0.2-rc.2（秒）|平均节省
---|---:|---:|---:
压缩|44 / 49|34 / 39|10 s (22%)
补帧|54 / 56|43 / 44|11.5 s (21%)
放大至 4K|151 / 150|93 / 93|57.5 s (38%)
补帧＋放大|228 / 211|158 / 148|66.5 s (30%)
VR SBS 压缩|166|121|45 s (27%)
VR SBS 补帧|170|120|50 s (29%)

只有 2D 纯压缩测试了整片 VMAF。第一段从 94.8 降至 94.4，成品小 8%。第二段的分数和容量均相同。文件不保证变小。

[测试详情与历史记录](docs/BENCHMARKS.md)

</details>

## 第一次转码

请先更新 NVIDIA 驱动程序。处理 4K 建议至少 16 GB 系统内存。

1. 将 `AV1Vault-Express-v1.1.0-rc.1-win64.zip` 完整解压到独立文件夹。
2. 打开 `AV1Vault-Express.exe`。只想转格式就选“仅压缩”。
3. 拖入视频即开始。完成后，在原片旁的 `AV1Vault-Express` 文件夹中查看成品。

<p align="center"><img src="docs/guide/start-zh-Hans.png" width="640" alt="选模式、拖入原片，在原片旁的子文件夹查看成品"></p>

## 该选哪种模式？

我想要|选择模式|1080p30 示例
---|---|---
只转 AV1|仅压缩|**1080p30**
动作更流畅|补帧＋压缩|**1080p60**
画面更大|放大＋压缩|**4K30**
两者都要|补帧＋放大＋压缩|**4K60**

上表以 16:9 SDR 视频为例。最多放大 2 倍，上限 3840×2160。仅在低于 60 fps 时补帧，优先整数倍，例如 25 → 50、23.976 → 47.952。**补帧或放大后，成品可能更大。**

## 转完后看哪里？

- **完成**　打开“详细信息”查看记录和输出文件夹。同名成品会加上编号。
- **跳过**　同版、相同设置且记录与成品匹配时不重做。想重转可先移走旧成品，再拖入原片。可变帧率（VFR）也会跳过。
- **画质未达标**　最多重试两次，仍未达标会保留最后一版。同版本、同设置下再次加入会保留警告。

**VR 与 HDR**　左右式用 `SBS`，上下式用 `TB` 或 `OU`。没有立体标记和文件名提示时按 2D 处理。左右眼分别补帧和放大。HDR 不补帧，补帧输出为 8-bit。

<details>
<summary>验收流程与画质分数</summary>

<p align="center"><img src="docs/guide/checks-zh-Hans.png" width="640" alt="试压、编码、解码和画质复验"></p>

通常取三段各约一秒的片段试压，搜索 CQ。每段平均 VMAF 至少 93，P5（第 5 百分位）至少 91。补帧和放大以处理后的参考画面评估压缩损失，分数无法判断动作是否自然。成品会完整解码，并核对音轨、字幕、章节与时长。SHA-256 和验收结果保存在输出文件夹的 `.reports`。

</details>

<details>
<summary>进度与界面</summary>

搜索画质时显示 CQ 和试压轮次，编码时显示 FPS。程序会记住语言、配色和模式。拖到 EXE 图标会沿用上次模式。

</details>

---

<details>
<summary>从源代码构建</summary>

Rust MSVC + Visual Studio 2022 Build Tools（C++）。

```
build.cmd build --release
build.cmd test --release
```

</details>

## 授权

Express 源代码采用 [MIT](LICENSE)。自行编译的 VMAF 评分组件基于 Netflix/vmaf（BSD-2-Clause-Patent），另附 LLVM、MinGW 运行库。NVEncC、FFmpeg 和 NVIDIA 组件各自保留原许可。

[Third-party notices](THIRD-PARTY-NOTICES.md) · [License texts](docs/third-party/)

---

<p align="center"><img src="docs/guide/moon-jade.png" alt="月影幽蘭 Moonshade Orchid" width="175"></p>

[AV1Vault Express](https://github.com/Kang629cmyk/AV1Vault-Express)
