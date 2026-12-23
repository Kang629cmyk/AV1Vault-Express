<p align="center"><img src="docs/guide/moon-jade.png" alt="月影幽蘭 Moonshade Orchid" width="400"></p>

<h1 align="center">AV1Vault Express</h1>

<p align="center"><img src="docs/guide/moon-jade-icon.png" alt="" width="26"> Moonshade Orchid</p>

**繁體中文** ｜ [简体中文](README.zh-Hans.md) ｜ [English](README.en.md)

<p align="center"><b>拖入影片，交給顯卡轉成 AV1。</b> 補幀、升頻、壓縮，一次完成。原片留在原處。</p>

<p align="center"><strong>1.1.0-rc.1 · 候選版</strong> · Windows 10 / 11 x64 · NVIDIA RTX 40+</p>

[**查看公開版與 SHA-256**](https://github.com/Kang629cmyk/AV1Vault-Express/releases/latest) · [Changelog](CHANGELOG.md)

此連結指向最新公開版。RC1 測試包另行提供。

<p align="center"><img src="docs/screenshots/preview-1.1.0-zh-Hant.png" width="720" alt="1.1.0-rc.1 編碼中 · 2 倍擷取，FPS 為合成短片的即時讀值"><br><em>1.1.0-rc.1 編碼中 · 2 倍擷取，FPS 為合成短片的即時讀值</em></p>

## 1.1.0 提升了什麼？

本版為測試用候選版。已補齊自製 VMAF 評分元件的來源說明及執行庫授權文字。

這次重點是更可靠、等待更短。正式編碼速度、補幀和升頻的效果沒有改變。

項目|1.0.1|1.1.0-rc.1
---|---|---
無損剪輯的影片|部分會少掉片頭畫面，驗收失敗|保留可見的片頭畫面，正常完成
MKV 轉封裝的 MP4|可能抽錯一格，誤判未達標並重壓|抽樣已對齊
畫質評分|CPU|GPU 優先，不能用時改用 CPU
成品比原片大|沒有提示|完成時提醒
Visual C++ 執行元件|系統沒有時可能無法開啟|主程式不再需要另外安裝
正式編碼速度|相同|相同
補幀、升頻效果|相同|相同

**短片總耗時少約 20～38%**，實測為 RTX 4060 上的 1.0.2-rc.2 對比 1.0.1。同一支 MKV 轉封裝 MP4 的額外重壓從 **2 次降到 0 次**，成品從 **51.4 MB 降至 44.3 MB**。

### 短片總耗時

1080p30 · 兩支 40 秒影片的平均。
VR SBS 3840×1920 · 一支 8 秒影片。

項目|1.0.1|1.0.2-rc.2|降幅
---|---:|---:|---:
壓縮|46.5 s|36.5 s|-22%
補幀|55 s|43.5 s|-21%
升頻至 4K|150.5 s|93 s|-38%
補幀＋升頻|219.5 s|153 s|-30%
VR 壓縮|166 s|121 s|-27%
VR 補幀|170 s|120 s|-29%

RTX 4060 實測。測速版本為 1.0.2-rc.2，本候選版未重新計時。省下的主要是試壓和驗收時間，影片越長，節省比例可能越小。兩組影片長度不同，請勿互相比較。

**純壓縮整片 VMAF**　第一支 94.8 → 94.4，成品小 8%。第二支 98.1 → 98.1，容量相同。

> [!WARNING]
> **從 1.0.1 升級**　程式不會自動掃描片庫。第一次重新加入只在 1.0.1 處理過的原片時，會再轉一次並保留舊成品。批次加入前請先確認可用空間。

<details>
<summary>逐片秒數、測試方式與畫質</summary>

斜線前後依序為兩支 1080p30 短片，各 40 秒。每版每支的壓縮和補幀各跑兩次，交換順序後取平均。升頻、補幀加升頻和 8 秒 VR SBS（3840×1920）每版各跑一次。測試依序進行，GPU 無其他工作。降幅以各組平均秒數計算，四捨五入至整數。

模式|1.0.1（秒）|1.0.2-rc.2（秒）|平均省時
---|---:|---:|---:
壓縮|44 / 49|34 / 39|10 s (22%)
補幀|54 / 56|43 / 44|11.5 s (21%)
升頻至 4K|151 / 150|93 / 93|57.5 s (38%)
補幀＋升頻|228 / 211|158 / 148|66.5 s (30%)
VR SBS 壓縮|166|121|45 s (27%)
VR SBS 補幀|170|120|50 s (29%)

只有 2D 純壓縮測了整片 VMAF。第一支從 94.8 降至 94.4，成品小 8%。第二支的分數和容量均相同。檔案不保證變小。

[測試細節與歷史紀錄](docs/BENCHMARKS.md)

</details>

## 第一次轉檔

請先更新 NVIDIA 驅動程式。處理 4K 建議至少 16 GB 系統記憶體。

1. 將 `AV1Vault-Express-v1.1.0-rc.1-win64.zip` 完整解壓到獨立資料夾。
2. 開啟 `AV1Vault-Express.exe`。只想轉格式就選「僅壓縮」。
3. 拖入影片就會開始。完成後，在原片旁的 `AV1Vault-Express` 資料夾找成品。

<p align="center"><img src="docs/guide/start-zh-Hant.png" width="640" alt="選模式、拖入原片，在原片旁的子資料夾查看成品"></p>

## 該選哪一種模式？

我想要|選這個模式|1080p30 範例
---|---|---
只轉 AV1|僅壓縮|**1080p30**
動作更流暢|補幀＋壓縮|**1080p60**
畫面更大|升頻＋壓縮|**4K30**
兩者都要|補幀＋升頻＋壓縮|**4K60**

上表以 16:9 SDR 影片為例。放大最多 2 倍，上限 3840×2160。低於 60 fps 才補幀，優先整數倍，例如 25 → 50、23.976 → 47.952。**補幀或升頻後，成品可能更大。**

## 轉完後看哪裡？

- **完成**　打開「詳細資訊」查看紀錄和輸出資料夾。同名成品會加上編號。
- **略過**　同版、相同設定且紀錄與成品相符時不重做。想重轉可先移走舊成品，再拖入原片。可變幀率（VFR）也會略過。
- **品質未達標**　最多重試兩次，仍未達標會保留最後一版。同版本、同設定下再次加入會保留警告。

**VR 與 HDR**　左右式請用 `SBS`，上下式用 `TB` 或 `OU`。沒有立體標記和檔名提示會按 2D 處理。左右眼分開補幀和升頻。HDR 不補幀，補幀輸出為 8-bit。

<details>
<summary>驗收流程與畫質分數</summary>

<p align="center"><img src="docs/guide/checks-zh-Hant.png" width="640" alt="試壓、編碼、解碼及畫質複驗"></p>

通常取三段各約一秒的片段試壓，搜尋 CQ。每段平均 VMAF 至少 93，P5（第 5 百分位）至少 91。補幀和升頻以處理後的參考畫面評估壓縮損失，分數無法判斷動作是否自然。成品會完整解碼，並核對音軌、字幕、章節與長度。SHA-256 和驗收結果記在輸出資料夾的 `.reports`。

</details>

<details>
<summary>進度與介面</summary>

搜尋品質時會顯示 CQ 與試壓輪次，編碼時顯示 FPS。程式會記住語言、配色與模式。把影片拖到 EXE 圖示上會沿用上次模式。

</details>

---

<details>
<summary>從原始碼建置</summary>

需要 Rust（MSVC 工具鏈）和 Visual Studio 2022 Build Tools（C++）。

```
build.cmd build --release
build.cmd test --release
```

產生的 `target\release\AV1Vault-Express.exe` 要跟 `bin\`（NVEncC、ffmpeg、ffprobe）以及 `SHA256SUMS.txt` 放在同一層才能執行。直接從 Release 的 ZIP 取用最簡單。

</details>

## 授權

Express 原始碼採用 [MIT](LICENSE)。自製 VMAF 評分元件基於 Netflix/vmaf（BSD-2-Clause-Patent），另附 LLVM、MinGW 執行庫。NVEncC、FFmpeg 和 NVIDIA 元件各自保留原授權。

[Third-party notices](THIRD-PARTY-NOTICES.md) · [License texts](docs/third-party/)

---

<p align="center"><img src="docs/guide/moon-jade.png" alt="月影幽蘭 Moonshade Orchid" width="175"></p>

[AV1Vault Express](https://github.com/Kang629cmyk/AV1Vault-Express)
