# Changelog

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
