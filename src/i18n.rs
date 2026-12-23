//! UI and progress text in Traditional Chinese, Simplified Chinese and English.
use std::sync::atomic::{AtomicU8, Ordering};

static LANG: AtomicU8 = AtomicU8::new(0);
pub const NAMES: [&str; 3] = ["繁體中文", "简体中文", "English"];
pub const CODES: [&str; 3] = ["zh-Hant", "zh-Hans", "en"];

pub fn set(l: u8) { LANG.store(l.min(2), Ordering::Relaxed) }
pub fn get() -> u8 { LANG.load(Ordering::Relaxed) }

/// Language of the Windows UI, used until the user picks one.
pub fn system_default() -> u8 {
    let id = unsafe { crate::ffi::GetUserDefaultUILanguage() };
    match id {
        0x0404 | 0x0C04 | 0x1404 => 0,
        0x0804 | 0x1004 => 1,
        _ if id & 0x3ff == 0x04 => 0,
        _ => 2,
    }
}

#[derive(Clone, Copy)]
#[allow(dead_code)] // some strings are only used by the older layout
pub enum K {
    Title, Modes, ModeCompress, ModeInterp, ModeUpscale, ModeBoth, Drop, Idle, Stop, OpenOut, Language,
    Preflight, Missing, Corrupt, NoAv1, NoVideoFound, Added, FileHead, Skipped, Vfr, CutDecode, CutError, NoVideoStream, Vr, Hdr,
    Already4k, Already60, Prepare, TryCq, Gpu, Mux, Verify, Retry, BelowTarget, SkippedBelow, Larger, Done, Failed, Stopped, BatchDone, LowQuality,
    TooShort, Busy, Stopping, Plan, Eyes, Start,
}

pub fn t(k: K) -> &'static str {
    let l = get() as usize;
    let row: [&str; 3] = match k {
        K::Title => ["AV1Vault Express　拖曳即轉檔", "AV1Vault Express　拖拽即转码", "AV1Vault Express — drop to convert"],
        K::Modes => ["處理方式", "处理方式", "What to do"],
        K::ModeCompress => ["僅壓縮（AV1）", "仅压缩（AV1）", "Compress only (AV1)"],
        K::ModeInterp => ["自動補幀＋壓縮（低於 60 fps 才補）", "自动补帧＋压缩（低于 60 fps 才补）", "Auto interpolate + compress (only below 60 fps)"],
        K::ModeUpscale => ["自動升頻＋壓縮（2 倍，最高 4K）", "自动放大＋压缩（2 倍，最高 4K）", "Auto upscale + compress (2×, max 4K)"],
        K::ModeBoth => ["補幀＋升頻＋壓縮", "补帧＋放大＋压缩", "Interpolate + upscale + compress"],
        K::Drop => ["把影片或資料夾拖曳到這裡，放開就自動開始\n成品放在原資料夾的 AV1Vault-Express 子資料夾，原檔不會被修改",
                    "把视频或文件夹拖到这里，松开就自动开始\n成品放在原文件夹的 AV1Vault-Express 子文件夹，原文件不会被修改",
                    "Drop videos or folders here to start automatically\nResults go to an AV1Vault-Express subfolder; originals are never changed"],
        K::Idle => ["待命中", "待命中", "Ready"],
        K::Stop => ["停止", "停止", "Stop"],
        K::OpenOut => ["開啟輸出資料夾", "打开输出文件夹", "Open output folder"],
        K::Language => ["語言", "语言", "Language"],
        K::Preflight => ["檢查元件與顯示卡…", "检查组件与显卡…", "Checking components and GPU…"],
        K::Missing => ["缺少元件：{0}。請重新解壓縮完整的資料夾。", "缺少组件：{0}。请重新解压完整的文件夹。", "Missing component: {0}. Please extract the whole folder again."],
        K::Corrupt => ["元件檔案損毀：{0}。請重新下載。", "组件文件损坏：{0}。请重新下载。", "Component file is corrupted: {0}. Please download again."],
        K::NoAv1 => ["這張顯示卡不支援 AV1 硬體編碼（需要 NVIDIA RTX 40 系列或更新，並更新驅動程式）。",
                     "这张显卡不支持 AV1 硬件编码（需要 NVIDIA RTX 40 系列或更新，并更新驱动程序）。",
                     "This GPU has no AV1 hardware encoder (needs an NVIDIA RTX 40 series or newer with a current driver)."],
        K::NoVideoFound => ["找不到影片檔：{0}", "找不到视频文件：{0}", "No video files found: {0}"],
        K::Added => ["已加入 {0} 個影片", "已加入 {0} 个视频", "Added {0} video(s)"],
        K::FileHead => ["[{0}/{1}] {2}", "[{0}/{1}] {2}", "[{0}/{1}] {2}"],
        K::Skipped => ["已完成過，略過：{0}", "已完成过，跳过：{0}", "Already done, skipped: {0}"],
        K::CutDecode => ["片頭含隱藏的預解碼影格，改用 FFmpeg 解碼可見畫面，再交給 GPU 編碼。", "片头含隐藏的预解码帧，改用 FFmpeg 解码可见画面，再交给 GPU 编码。", "Hidden preroll detected. Decoding visible frames with FFmpeg before GPU encoding."],
        K::CutError => ["無法完整讀取剪輯片的可見影格。請從剪輯工具重新編碼匯出固定幀率影片後再試。", "无法完整读取剪辑片的可见帧。请从剪辑工具重新编码导出固定帧率视频后再试。", "Cannot reliably decode the edited clip. Re-export with re-encoding at a constant frame rate and retry."],
        K::Vfr => ["可變幀率（VFR）影片不處理，略過", "可变帧率（VFR）视频不处理，跳过", "Variable frame rate (VFR) video is not supported; skipped"],
        K::NoVideoStream => ["找不到影片軌，略過", "找不到视频轨，跳过", "No video stream; skipped"],
        K::Vr => ["偵測到 VR {0}（{1}），左右眼分開處理", "检测到 VR {0}（{1}），左右眼分开处理", "VR {0} detected ({1}); each eye is processed separately"],
        K::Hdr => ["HDR 影片：硬體補幀只支援 8-bit，保持原幀率", "HDR 视频：硬件补帧只支持 8-bit，保持原帧率", "HDR video: hardware interpolation is 8-bit only; keeping the source frame rate"],
        K::Already4k => ["已達 4K，不升頻", "已达 4K，不放大", "Already 4K; not upscaled"],
        K::Already60 => ["來源已達 60 fps，不補幀", "源已达 60 fps，不补帧", "Source is already 60 fps; not interpolated"],
        K::Plan => ["{0}×{1} {2} fps → {3}×{4} {5} fps", "{0}×{1} {2} fps → {3}×{4} {5} fps", "{0}×{1} {2} fps → {3}×{4} {5} fps"],
        K::Prepare => ["準備抽樣片段", "准备抽样片段", "Preparing sample clips"],
        K::TryCq => ["搜尋品質：試 CQ {0}（第 {1} 輪{2}）", "搜索质量：试 CQ {0}（第 {1} 轮{2}）", "Searching quality: trying CQ {0} (round {1}{2})"],
        K::Gpu => ["GPU 處理中：{0}／{1} 張，{2} fps（CQ {3}）", "GPU 处理中：{0}／{1} 帧，{2} fps（CQ {3}）", "GPU encoding: {0}/{1} frames, {2} fps (CQ {3})"],
        K::Mux => ["合併音軌、字幕與章節", "合并音轨、字幕与章节", "Adding audio, subtitles and chapters"],
        K::Verify => ["驗證成品", "验证成品", "Verifying the result"],
        K::Retry => ["畫質未達標，自動改善中（{0}/{1}）", "画质未达标，自动改善中（{0}/{1}）", "Below target, retrying ({0}/{1})"],
        K::BelowTarget => ["抽樣畫質未達標，已保留 {0}（CQ {1}）；相同設定下次會略過", "抽样画质未达标，已保留 {0}（CQ {1}）；相同设置下次会跳过", "Sample quality below target. Kept {0} (CQ {1}); it will be skipped next time with the same settings."],
        K::SkippedBelow => ["上次抽樣畫質未達標（CQ {1}），相同設定不再重做，略過：{0}", "上次抽样画质未达标（CQ {1}），相同设置不再重做，跳过：{0}", "Below target last time (CQ {1}); same settings, not redone. Skipped: {0}"],
        K::Larger => ["成品比原片大（{0} → {1}），請確認畫質和容量後再決定保留哪個版本。", "成品比原片大（{0} → {1}），请确认画质和容量后再决定保留哪个版本。", "Output is larger than the original ({0} → {1}). Compare quality and size before deciding which to keep."],
        K::Done => ["完成：{0}（CQ {1}，抽樣 VMAF {2}，{3} 秒，{4} → {5}）", "完成：{0}（CQ {1}，抽样 VMAF {2}，{3} 秒，{4} → {5}）", "Done: {0} (CQ {1}, sampled VMAF {2}, {3} s, {4} → {5})"],
        K::LowQuality => ["注意：最低 CQ 仍未達畫質門檻，已用最低 CQ 輸出", "注意：最低 CQ 仍未达画质门槛，已用最低 CQ 输出", "Note: even the lowest CQ missed the quality target; encoded at the lowest CQ"],
        K::Failed => ["失敗：{0}：{1}", "失败：{0}：{1}", "Failed: {0}: {1}"],
        K::TooShort => ["影片太短，無法抽樣驗證", "视频太短，无法抽样验证", "Video is too short to sample-verify"],
        K::Stopped => ["已停止", "已停止", "Stopped"],
        K::Stopping => ["正在停止…", "正在停止…", "Stopping…"],
        K::BatchDone => ["處理完成｜成功 {0} 部｜略過 {1} 部｜品質未達標 {2} 部｜失敗 {3} 部", "处理完成｜成功 {0} 部｜跳过 {1} 部｜画质未达标 {2} 部｜失败 {3} 部", "All done | {0} converted | {1} skipped | {2} below quality target | {3} failed"],
        K::Busy => ["處理中，新加入的影片會排在後面", "处理中，新加入的视频会排在后面", "Busy; new videos are queued"],
        K::Eyes => ["左右式", "左右式", "side-by-side"],
        K::Start => ["，起點 {0}", "，起点 {0}", ", starting at {0}"],
    };
    row[l]
}

pub fn tf(k: K, args: &[&dyn std::fmt::Display]) -> String {
    let mut s = t(k).to_string();
    for (i, a) in args.iter().enumerate() { s = s.replace(&format!("{{{i}}}"), &a.to_string()); }
    s
}
