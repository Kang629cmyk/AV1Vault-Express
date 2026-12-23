# AV1Vault Express

**繁體中文** ｜ [简体中文](README.zh-Hans.md) ｜ [English](README.en.md)

拖曳即轉檔的 AV1 工具：把影片或資料夾拖進視窗，自動完成**補幀、升頻與 AV1 壓縮**，再自動驗收成品。
解壓縮就能用，不需要安裝 Python、FFmpeg 或任何其他環境。使用 NVIDIA 顯示卡編碼，部分剪輯片會由 CPU 解碼。

<p align="center">
  <img src="docs/screenshots/main-dark-teal-zh-Hant.png" width="49%" alt="深色＋湖水綠">
  <img src="docs/screenshots/main-light-violet-zh-Hant.png" width="49%" alt="淺色＋電競紫">
</p>

## 功能

| 模式 | 內容 |
|---|---|
| 僅壓縮 | 保留原解析度與幀率，只做 AV1 硬體編碼 |
| 補幀＋壓縮 | 低於 60 fps 才補幀，優先整數倍（30→60、29.97→59.94、25→50、23.976→47.952）；已達 60 fps 則保持原幀率 |
| 升頻＋壓縮 | 解析度放大 2 倍，最高 4K（長邊 3840、短邊 2160） |
| 補幀＋升頻＋壓縮 | 兩者都做 |

- **全部固定最快設定**，不用調任何參數，只要選擇上面四種模式之一。
- **自動找畫質**：每部影片自動搜尋 CQ，抽樣片段必須達到平均 VMAF ≥ 93，且最差 5% 的影格（P5）≥ 91。上一部片的 CQ 只當作搜尋起點，最後一定實測確認。
- **自動驗收**：成品用 GPU 完整解碼，核對影格數、音軌、字幕、章節與長度，抽樣片段重新評一次 VMAF，並計算 SHA-256。複驗未達標時，自動把 CQ 降 1 重新編碼，最多重試兩次；仍未達標就保留最後一版並標示「品質未達標」。報告存在輸出資料夾的 `.reports`。
- **不碰原檔**：成品存到原影片旁的 `AV1Vault-Express` 資料夾。不會覆蓋任何檔案，同名時自動加上編號。
- **智慧跳過**：已經轉過、而且實際設定相同的影片會直接跳過。同版本、同設定下品質未達標的影片也不會重做，但批次結果會列入「品質未達標」並提示。
- **VR 支援**：左右式（SBS）、上下式（TB／OU）的片子會**左右眼分開**補幀與升頻，避免兩眼的畫面互相混入。
- **介面**：繁中／简中／English；深色、淺色或跟隨系統；五種強調色。語言、配色與模式都會自動記住。

<p align="center">
  <img src="docs/screenshots/progress-cq-search-zh-Hant.png" width="49%" alt="搜尋 CQ 中">
  <img src="docs/screenshots/progress-encoding-details-en.png" width="49%" alt="編碼中，顯示 FPS 與詳細資訊">
</p>

進度條上方會顯示「批次進度 · 目前階段 · 檔名」，例如：

- 搜尋品質時：`1/2 · 搜尋品質：試 CQ 31（第 1 輪） · 影片.mp4`
- 正式編碼時：`2/2 · GPU 編碼中（CQ 41） · 影片.mp4`，即時 FPS 顯示在右側

## 使用方式

1. `AV1Vault-Express-v1.0.2-rc.2-win64.zip` — 候選版請解壓到獨立資料夾。 升級不會自動掃描片庫。首次把只在 1.0.1 轉過的原片加入此版時，會再轉一次，舊成品保留。批次加入前請確認可用空間。同一版使用相同設定且驗收紀錄及成品仍相符時，重複拖入也會略過。
2. 開啟 `AV1Vault-Express.exe`，選擇模式。
3. 把影片或資料夾拖進視窗，或按「選擇影片並開始」。也可以把影片直接拖到 exe 圖示上，會沿用上次選的模式。

**需求**：NVIDIA GeForce RTX 40 系列或更新的顯示卡（需要 AV1 硬體編碼器）、較新的 NVIDIA 驅動程式、Windows 10/11 64 位元。處理 4K 影片建議 16 GB 以上的系統記憶體（實測 4K 10-bit 短片驗收階段約用 4.5–4.9 GB）。

**限制**：
- 可變幀率（VFR）的影片會跳過。
- HDR 影片不補幀，因為硬體補幀只支援 8-bit。補過幀的成品是 8-bit AV1。
- 檔案沒有立體標記、檔名也沒有 SBS／TB／OU 的 VR 片，會被當成 2D 處理。

## 處理流程

```
來源 ─► NVDEC 硬體解碼 ─► RTX VSR 升頻（2×，最高 4K）─► NVIDIA FRUC 硬體光流補幀 ─► AV1 NVENC
          │                                                                         │
          └──────────── 抽樣 3 段 × 1 秒，二分搜尋 CQ（VMAF 93／P5 91）◄──────────────┘
                                                                                    ▼
                         完整 GPU 解碼驗收、抽樣 VMAF 複評、SHA-256、報告 ─► 成品
```

VR 片：兩個 NVEncC 程序各自處理一隻眼睛，輸出原始影格（Y4M），由程式拼回左右或上下排列，再交給第三個 NVEncC 編碼。這樣補幀和升頻不會跨越兩眼的交界。

## 本機測速與管線優化

詳細數字見 [docs/BENCHMARKS.md](docs/BENCHMARKS.md)。測試機：RTX 4060 8 GB、8 執行緒 CPU。

| 項目（1080p） | 舊方法 | 現在 |
|---|---:|---:|
| 30→60 fps 補幀 | FFmpeg minterpolate（CPU）1.96 fps | NVIDIA FRUC＋AV1 編碼 **140.8 fps** |
| 1080p→4K 升頻 | AnimeVideo ncnn 約 1 fps | RTX VSR Q2＋AV1 編碼 **68.0 fps** |
| 1080p30→4K60 一次完成 | — | VSR＋FRUC＋AV1 **44.8 fps** |
| CQ 搜尋次數 | 每部 4–5 次 | 上一部的 CQ 猜中時 **2 次** |

## 從原始碼建置

需要 Rust（MSVC 工具鏈）和 Visual Studio 2022 Build Tools（C++）。

```
build.cmd build --release
build.cmd test --release
```

產生的 `target\release\AV1Vault-Express.exe` 要跟 `bin\`（NVEncC、ffmpeg、ffprobe）以及 `SHA256SUMS.txt` 放在同一層才能執行。直接從 Release 的 ZIP 取用最簡單。

## 授權

- 本倉庫的原始碼：[MIT](LICENSE)。
- Release 套件附帶的第三方元件（NVEncC：MIT；FFmpeg：GPLv3；NVIDIA 執行階段 DLL：依 NVIDIA SDK 條款、未經修改再散布）各自保留原本的授權。詳見 [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md)。
