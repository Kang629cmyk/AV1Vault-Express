# Express 串流驗收版

本機測試分支，版本 1.1.0-rc.2，請勿覆蓋正式安裝或對外發布。四種模式都在原有的抽樣區間內逐幀評分。完整解碼、三段驗收、CQ 補救與品質警告仍沿用原流程。新評分密度使用獨立提示鍵與報告識別，舊抽格成品可能重新編碼，驗收時請用隔離的片源副本。

## 建置

在 Windows 主機先用 build.cmd test --offline --locked 跑離線測試，再用 build.cmd build --release --offline --locked 編譯。在儲存庫根目錄執行以下命令，Base 指向乾淨的原始免安裝包。工具從 vmaf-stream.version 指定的共用版本複製實體檔，逐檔對照 src/vmaf-stream.json，並拒絕封裝目錄連結。選用 -Destination 指定全新輸出位置。不要直接壓縮開發目錄。

    ./tools/stage-stream-lab.ps1 -Base <原始免安裝版> -Zip

開發時可用共用庫的 Bind-Development.ps1 -Product Express -Repo <專案目錄> 綁定 package/stream-lab/bin/vmaf-stream。共用庫預設位於 J:/AV1Vault-Shared，打包時可用 AV1VAULT_SHARED 或 -Library 變更。新版本請同時更新鎖定版本、雜湊、重新編譯、重新綁定，再打包。接收端不需共用庫。

## 驗收

程式載入 bin/vmaf-stream 內的七個可選檔案，每片依編譯時內嵌的 SHA-256 核對。CUDA 12.9 的七組核心均含 sm_89、sm_120 和 compute_89 PTX。RTX 50 仍待實機驗證。使用雙路 FFmpeg 將 yuv420p10le 影格透過 Windows 匿名管線送到 CUDA 評分器。影格經過系統記憶體，不寫入額外 YUV 檔。

可在啟動前設定環境變數 AV1VAULT_VMAF=cpu 做 CPU 對照。此選項只控制 VMAF。不會停用硬體編碼、補幀或升頻。

檢查 quality_audit.vmaf_calls 的 stage、backend、reason、seconds 和 subsample。任一段平均或 P5 距 93 或 91 不超過 0.005，該次整組交由 CPU 重新評分，保留跨段時間特徵。元件缺失、雜湊不符、解碼或 CUDA 程序異常、逾時、缺幀和分數異常均改用 CPU 至本片結束。取消直接停止。CPU 也失敗時上報錯誤。

待實機驗證四種模式、1080p、4K、VR、短片、取消及 GPU 記憶體不足。離線測試使用模擬程序，無法證明 GPU 實際吞吐或分數一致。

## 評分狀態與警告

評分時狀態列會標示 GPU 加速、CPU 備援或門檻複驗。元件缺失、內容不符或無法讀取時，提示會列出檔名。前往下載會開啟 GitHub 最新正式版頁面，本機研究版本身尚未發布。請勿混用正式版與研究版的元件。按繼續使用 CPU 會關閉提示。故障提示不暫停批次，同一原因每次啟動僅提醒一次。正常門檻重評與手動指定 CPU 不彈窗。

## CUDA 跨架構複驗

在原 pipehandle-v1 建置的 Meson gencode 使用下列 nvcc 參數。

    --fatbin -gencode=arch=compute_89,code=sm_89 -gencode=arch=compute_120,code=sm_120 -gencode=arch=compute_89,code=compute_89

使用 tools/check-vmaf-targets.py 傳入新舊建置輸出目錄（舊版在前），核對 DLL 內七組核心與舊版 sm_89 雜湊。在獨立評分程序分別設定 CUDA_DISABLE_PTX_JIT=1 和 CUDA_FORCE_PTX_JIT=1 測試原生碼和 PTX。RTX 50 測試時先清除這些變數，記錄驅動版本及每次評分的 backend 和 reason。若出現 CPU 回退，另查原因。
