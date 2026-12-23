# Changelog

## v1.1.0-rc.2

- 繁中　GPU 評分加入 RTX 50 原生碼與 PTX，保留 RTX 40 原生碼。RTX 50 實機待驗，評分失敗時改用 CPU。
- 简中　GPU 评分加入 RTX 50 原生代码和 PTX，保留 RTX 40 原生代码。RTX 50 尚待实机验证，评分失败时改用 CPU。
- English　GPU scoring adds native RTX 50 code and PTX while retaining native RTX 40 code. RTX 50 hardware validation is pending. CPU scoring remains available as a fallback.

## v1.1.0-rc.1

### 繁體中文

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

#### 短片總耗時

項目|1.0.1|1.0.2-rc.2|降幅
---|---:|---:|---:
壓縮|46.5 s|36.5 s|-22%
補幀|55 s|43.5 s|-21%
升頻至 4K|150.5 s|93 s|-38%
補幀＋升頻|219.5 s|153 s|-30%
VR 壓縮|166 s|121 s|-27%
VR 補幀|170 s|120 s|-29%

壓縮畫質 · 整片 VMAF，越高越好: 第一支，成品小 8% 94.8 → 94.4; 第二支，大小相同 98.1 → 98.1

1080p30 · 兩支 40 秒影片的平均。
VR SBS 3840×1920 · 一支 8 秒影片。

RTX 4060 實測。測速版本為 1.0.2-rc.2，本候選版未重新計時。省下的主要是試壓和驗收時間，影片越長，節省比例可能越小。兩組影片長度不同，請勿互相比較。

#### 從 1.0.1 升級

程式不會自動掃描片庫。重新加入只在 1.0.1 轉過的原片時，會再轉一次，舊成品保留。批次加入前請先確認可用空間。

### 简体中文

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

#### 短片总耗时

项目|1.0.1|1.0.2-rc.2|降幅
---|---:|---:|---:
压缩|46.5 s|36.5 s|-22%
补帧|55 s|43.5 s|-21%
放大至 4K|150.5 s|93 s|-38%
补帧＋放大|219.5 s|153 s|-30%
VR 压缩|166 s|121 s|-27%
VR 补帧|170 s|120 s|-29%

压缩画质 · 整片 VMAF，越高越好: 第一段，成品小 8% 94.8 → 94.4; 第二段，大小相同 98.1 → 98.1

1080p30 · 两段 40 秒视频的平均。
VR SBS 3840×1920 · 一段 8 秒视频。

RTX 4060 实测。测速版本为 1.0.2-rc.2，本候选版未重新计时。省下的主要是试压和验收时间，视频越长，节省比例可能越小。两组视频长度不同，请勿互相比较。

#### 从 1.0.1 升级

程序不会自动扫描片库。重新加入只在 1.0.1 转过的原片时，会再次转码，旧成品保留。批量添加前请先确认可用空间。

### English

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

#### Total time on short clips

Area|1.0.1|1.0.2-rc.2|Change
---|---:|---:|---:
Compress|46.5 s|36.5 s|-22%
Interpolate|55 s|43.5 s|-21%
Upscale to 4K|150.5 s|93 s|-38%
Both effects|219.5 s|153 s|-30%
VR compress|166 s|121 s|-27%
VR interpolate|170 s|120 s|-29%

Compression quality · full-video VMAF, higher is better: First clip, 8% smaller output 94.8 → 94.4; Second clip, same size 98.1 → 98.1

1080p30 · mean of two 40 s clips.
VR SBS 3840×1920 · one 8 s clip.

Measured on an RTX 4060. These comparisons used 1.0.2-rc.2. They have not been repeated on 1.1.0-rc.1. Most savings come from test encodes and verification, so longer videos may save a smaller share. The two groups use different clip lengths and are not comparable.

#### Upgrading from 1.0.1

The app does not scan your library. Adding a source converted only by 1.0.1 converts it again and keeps the old output. Check free space before adding a folder.

## v1.0.2-rc.2

### 繁體中文

- 主程式靜態連結 MSVC 執行階段，移除對系統 VCRUNTIME140.dll 的直接依賴。免安裝包已補回三語使用說明。
- 首次把只在 1.0.1 轉過的原片加入此版時，會再轉一次，舊成品保留。批次加入前請確認可用空間。

### 简体中文

- 主程序静态链接 MSVC 运行库，移除对系统 VCRUNTIME140.dll 的直接依赖。便携包已补回三语使用说明。
- 首次将只在 1.0.1 转过的原片加入此版本时，会再次转码，保留旧成品。批量添加前请确认可用空间。

### English

- The executable now links the MSVC runtime statically and no longer imports VCRUNTIME140.dll. The portable package includes the trilingual user guide again.
- The first time you add a source converted only by 1.0.1, this build converts it again and keeps the old output. Check available space before adding a folder.

## v1.0.2-rc.1

### 繁體中文

- 修正部分 MKV 轉封裝 MP4 抽樣錯一格造成的低分和重壓。
- 對含隱藏預解碼影格的剪輯片改用 FFmpeg 解碼可見畫面。B 幀片尾允許約兩格時長差，成品仍須完整解碼驗收。
- 抽樣區間內逐幀評分，支援 GPU 評分和 CPU 備援。成品大於原片時顯示提醒。
- 升級不會自動掃描片庫。首次把只在 1.0.1 轉過的原片加入此版時，會再轉一次，舊成品保留。批次加入前請確認可用空間。同一版使用相同設定且驗收紀錄及成品仍相符時，重複拖入也會略過。

### 简体中文

- 修复部分 MKV 转封装 MP4 抽样错一帧导致的低分和重复转码。
- 剪辑片含隐藏预解码帧时使用 FFmpeg 解码可见画面。B 帧片尾允许约两帧时长差，成品仍需完整解码验收。
- 对采样区间逐帧评分，支持 GPU 评分和 CPU 回退。成品比原片大时显示提醒。
- 升级不会自动扫描片库。首次将只在 1.0.1 转过的原片加入此版本时，会再次转码，保留旧成品。批量添加前请确认可用空间。同一版本使用相同设置且验收记录和成品仍匹配时，重复拖入也会跳过。

### English

- Correct sample alignment for MP4 files remuxed from MKV to avoid false low scores and retries.
- Decode visible frames with FFmpeg for cuts with hidden preroll. Allow about two frames of extra declared duration for B-frame cuts while verifying the full decoded output.
- Score every frame within sampled spans with GPU scoring and CPU fallback. Warn when the output grows.
- Upgrading does not scan your library. The first time you add a source converted only by 1.0.1, this build converts it again and keeps the old output. Check available space before adding a folder. Dragging the same input again with matching settings, a verified report and unchanged output skips it in this build.

## v1.0.1

### 繁體中文

品質驗收修正版。轉檔核心、品質門檻（抽樣平均 VMAF ≥ 93、P5 ≥ 91）與隨附元件都和 v1.0.0 相同。

**行為改變**

1. **複驗未達標自動重試**：成品抽樣複驗未達標時，自動以 CQ − 1 重新編碼，最多重試兩次，到達 CQ 下限即停止。少數影片的轉檔時間會變長，成品會稍大。
2. **v1.0.0 未達標的成品會重新處理**：v1.0.0 曾把複驗未達標的成品記為完成。升級後第一次執行時，這些影片會重新轉檔，舊成品留在原處，旁邊多一個新檔。
3. **同版本、同設定的未達標影片會略過並警告**：自動重試後仍未達標的影片，保留 CQ 最低的一版。之後以相同版本與設定再處理時不會重做，但會顯示警告。
4. **批次統計新增「品質未達標」**：例如「處理完成｜成功 95 部｜略過 3 部｜品質未達標 2 部｜失敗 0 部」。有品質未達標時，進度條顯示 100%，並自動展開詳細紀錄。
5. **命令列結束碼**：有品質未達標時結束碼為 1（v1.0.0 為 0）。用腳本呼叫 Express 的人請留意。
6. **結構性驗收錯誤會保留 `.partial` 檔**：例如影格數不符時，未通過的檔案會以 `.partial` 保留在輸出資料夾，並在紀錄中附上位置，需要自行刪除。

**修正**

- 很短的影片（例如 2 秒）三段抽樣互相重疊時，複驗擷取的影格數不足，導致驗收錯誤。現在改為分段擷取後串接。
- 缺少複驗結果的舊報告不會被當成已完成而略過。

**其他**

- 處理 4K 影片建議 16 GB 以上的系統記憶體。

### English

Quality-check fix release. The conversion core, the quality targets (sampled mean VMAF ≥ 93, P5 ≥ 91) and the bundled components are unchanged from v1.0.0.

**Behaviour changes**

1. **Automatic retry when the final check fails**: if the re-scored samples of the output miss the targets, the video is re-encoded at CQ − 1, up to two retries, stopping at the CQ floor. A few videos take longer and come out slightly larger.
2. **v1.0.0 results that missed the targets are redone**: v1.0.0 recorded them as completed. The first run after upgrading converts them again; the old file stays and a new one is added beside it.
3. **Below-target results are skipped with a warning**: when retries still miss the targets, the lowest-CQ output is kept. Later runs with the same version and settings do not redo it, but warn.
4. **New "below quality target" count in the batch summary**, e.g. "All done | 95 converted | 3 skipped | 2 below quality target | 0 failed". The progress bar shows 100% and the details open automatically.
5. **Command-line exit code**: 1 when any video is below the quality target (v1.0.0 returned 0). Scripts that call Express should take note.
6. **Structural check failures keep a `.partial` file** (e.g. a frame-count mismatch) in the output folder, and the log shows where it is. Delete it yourself.

**Fixes**

- Very short videos (e.g. 2 seconds) whose three sample spans overlap no longer fail the final check for missing frames; the spans are now extracted separately and joined.
- Older reports without a final check result are never treated as done.

**Other**

- 16 GB or more of system memory is recommended for 4K.
