AV1Vault Express v1.1.0-rc.1　拖曳即轉檔 / 拖入即转码 / Drop-and-convert
月影幽蘭 Moonshade Orchid
1.1.0-rc.1  /  候選版  /  候选版  /  Release candidate
Windows 10 / 11 x64   ·   NVIDIA RTX 40+   ·   AV1
https://github.com/Kang629cmyk/AV1Vault-Express

繁體中文   /   简体中文   /   English


──────────────────────────────────
【繁體中文】

首次把只在 1.0.1 轉過的原片加入此版時，會再轉一次，舊成品保留。批次加入前請確認可用空間。

使用方式
1. 解壓縮整個資料夾到任何位置，不需要安裝，也不需要 Python 或 FFmpeg。
2. 開啟 AV1Vault-Express.exe，點選一種處理模式。
3. 把影片或資料夾拖曳進視窗，或按「選擇影片並開始」，就會自動開始。
   也可以把影片直接拖到 AV1Vault-Express.exe 圖示上，會用上次選的模式處理。
4. 成品放在原影片旁的「AV1Vault-Express」資料夾。原檔不會被修改或覆蓋。
   成品複驗未達標時，會降低 CQ 自動重試最多兩次。到達 CQ 下限即停止。
   若仍未達標，保留最後一版並顯示警告。同版本、設定及檔案未變時，下次略過並保留未達標提示。

處理模式
- 僅壓縮：AV1 硬體編碼，保留原解析度與幀率。
- 補幀＋壓縮：低於 60 fps 才補幀，優先整數倍（30→60、29.97→59.94、25→50、23.976→47.952；45、50→60）。已達 60 fps 則不補。使用 NVIDIA FRUC 硬體光流。
- 升頻＋壓縮：放大 2 倍，最高 4K（長邊 3840、短邊 2160）。已達 4K 則不放大。使用 NVIDIA RTX VSR。
- 補幀＋升頻＋壓縮：兩者都做。

畫面說明
- 右上角：主題（跟隨系統／淺色／深色）、強調色（五種）、語言。設定會自動記住。
- 進度條上方：批次進度、目前階段與檔名。檔名太長時會自動省略。
  搜尋畫質時會顯示正在試壓的 CQ 與輪次，正式編碼時右側會顯示 FPS。
- 「詳細資訊」：顯示處理紀錄，以及「開啟輸出資料夾」按鈕。

畫質與驗收
- 每部影片自動搜尋 CQ，抽樣片段的平均 VMAF 要 ≥ 93，P5 要 ≥ 91。上一部片的 CQ 只當搜尋起點，一定會實測確認。
- 成品會用 GPU 完整解碼，核對影格數、音軌、字幕、章節與長度，抽樣片段重新評分 VMAF，並計算 SHA-256。
- 報告存放在輸出資料夾的 .reports 裡。

VR（左右式 SBS／上下式 TB、OU）
- 檔名含 SBS／TB／OU，或檔案帶有立體標記時，左右眼會分開補幀與升頻。
- 沒有任何標記的 VR 片會被當成 2D 處理，左右式請加 SBS，上下式請加 TB 或 OU。

限制
- 可變幀率（VFR）影片會跳過。
- HDR 影片不補幀，因為硬體補幀只支援 8-bit。補過幀的成品是 8-bit AV1。

系統需求
- NVIDIA GeForce RTX 40 系列或更新（AV1 硬體編碼）、較新的驅動程式、Windows 10/11 64 位元。
- 處理 4K 影片建議 16 GB 以上系統記憶體。

──────────────────────────────────
【简体中文】

首次将只在 1.0.1 转过的原片加入此版本时，会再次转码，保留旧成品。批量添加前请确认可用空间。

使用方法
1. 解压整个文件夹到任意位置，无需安装，也不需要 Python 或 FFmpeg。
2. 打开 AV1Vault-Express.exe，选择一种处理模式。
3. 把视频或文件夹拖进窗口，或点击“选择视频并开始”，即自动开始。
   也可以把视频直接拖到程序图标上，会沿用上次的模式。
4. 成品在原视频旁的“AV1Vault-Express”文件夹，原文件不会被修改或覆盖。
   成品复验未达标时会降低 CQ 自动重试最多两次，到达 CQ 下限即停止。
   若仍未达标，保留最后一版并显示警告。同版本、设置及文件未变时，下次跳过并保留未达标提示。

处理模式
- 仅压缩：AV1 硬件编码，保留原分辨率和帧率。
- 补帧＋压缩：低于 60 fps 才补帧，优先整数倍；已达 60 fps 不补（NVIDIA FRUC）。
- 放大＋压缩：放大 2 倍，最高 4K（NVIDIA RTX VSR）。
- 补帧＋放大＋压缩：两者都做。

界面说明
- 右上角：主题（跟随系统／浅色／深色）、强调色（五种）、语言，自动记忆。
- 进度条上方：批次进度、当前阶段和文件名。文件名过长时自动省略。
  搜索画质时显示正在试压的 CQ 和轮次，正式编码时右侧显示 FPS。
- “详细信息”：显示处理记录，以及“打开输出文件夹”按钮。

画质：自动搜索 CQ（抽样 VMAF ≥ 93、P5 ≥ 91），成品经 GPU 完整解码验收，报告在 .reports。

VR：文件名含 SBS／TB／OU 或文件带立体标记时，左右眼分开处理。

限制：可变帧率视频跳过；HDR 视频不补帧；补帧后输出 8-bit AV1。

需求：NVIDIA RTX 40 系列或更新显卡，Windows 10/11 64 位。处理 4K 视频建议 16 GB 以上系统内存。

──────────────────────────────────
【English】

The first time you add a source converted only by 1.0.1, this build converts it again and keeps the old output. Check available space before adding a folder.

How to use
1. Extract the whole folder anywhere. Nothing to install; no Python or FFmpeg needed.
2. Run AV1Vault-Express.exe and pick a mode.
3. Drop videos or folders on the window, or click "Select videos to start". It starts on its own.
   You can also drop videos onto the AV1Vault-Express.exe icon; it uses the last mode.
4. Results go to an "AV1Vault-Express" folder next to each video. Originals are never changed or overwritten.
   If final samples miss the targets, the app lowers CQ and retries up to twice, stopping at the CQ floor.
   If still below target, it keeps the last output and warns you. With the same version, settings and files, it skips that output and repeats the warning.

Modes
- Compress only: AV1 hardware encode, same resolution and frame rate.
- Interpolate: only below 60 fps, whole multiples first; 60 fps sources stay as they are (NVIDIA FRUC).
- Upscale: 2x, up to 4K (NVIDIA RTX VSR).
- Interpolate + upscale: both.

Window
- Top right: theme (System / Light / Dark), accent colour (five), language. All remembered.
- Above the progress bar: batch position, current stage and file name (long names are shortened).
  During the quality search it shows the CQ being tried and the round; while encoding, FPS appears on the right.
- "Details": the log and an "Open output folder" button.

Quality: CQ searched per video (sampled VMAF mean >= 93, P5 >= 91); the result is fully decoded on the GPU and checked.
Reports are in .reports inside the output folder.

VR: side-by-side / top-bottom videos (stereo tag, or SBS/TB/OU in the file name) are processed per eye.

Limits: variable-frame-rate videos are skipped; HDR videos are not interpolated; interpolated output is 8-bit AV1.

Requirements: NVIDIA GeForce RTX 40 series or newer, recent driver, Windows 10/11 64-bit. 16 GB or more of system memory is recommended for 4K.

第三方元件與授權 / 第三方组件与许可 / Third-party notices
THIRD-PARTY-NOTICES.md  ·  LICENSES/
GPU VMAF  ·  BSD-2-Clause-Patent

月影幽蘭 Moonshade Orchid
