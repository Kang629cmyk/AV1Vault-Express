AV1Vault Express — third-party components
==========================================

Components retain their respective licenses. The optional VMAF build in item 7 includes local modifications.

1. NVEncC 9.44 (r4350) by rigaya                                   bin\NVEncC\NVEncC64.exe
   License: MIT (see NVEncC-license.txt; source https://github.com/rigaya/NVEnc).
   Release used: https://github.com/rigaya/NVEnc/releases/tag/9.44
   Archive NVEncC_9.44_x64.7z, SHA-256 c0624adae3e66229cc661ec3f8a6d381bf20b50e55aae41c616e596081792be2
   NVEncC-license.txt also carries the notices for the code NVEncC includes or depends on
   (NVIDIA CUDA Samples / Video Codec SDK / Optical Flow SDK sample code, FFmpeg, VapourSynth, ...).
   "This software contains source code provided by NVIDIA Corporation."

2. FFmpeg libraries shipped inside the NVEncC release                bin\NVEncC\av*.dll, swresample-7.dll
   Taken unmodified from the NVEncC 9.44 release above; FFmpeg is LGPL/GPL, see
   https://ffmpeg.org/legal.html and NVEncC-license.txt. Source: https://ffmpeg.org/ and
   https://github.com/rigaya/NVEnc (build scripts).

3. NVIDIA runtime components shipped inside the NVEncC release
   nvngx_vsr.dll (RTX Video Super Resolution, NVIDIA RTX Video SDK / NGX)
   NvOFFRUC.dll  (NVIDIA Optical Flow SDK frame rate up-conversion)
   cudart64_110.dll, cudart64_12.dll, nvrtc64_112_0.dll, nvrtc-builtins64_118.dll (CUDA runtime / NVRTC)
   Copyright NVIDIA Corporation. Redistributed unmodified, exactly as NVEncC's official release
   redistributes them, under NVIDIA's SDK / CUDA Toolkit license terms, which allow these runtime
   files to be shipped with an application. They may not be modified or reverse engineered.
   NVEncNVOFFRUC.dll, NVEncNVSDKNGX.dll are NVEncC's own wrappers (MIT, item 1).

4. Microsoft Visual C++ runtime (msvcp140.dll, vcruntime140.dll, vcruntime140_1.dll)
   Redistributable files from the NVEncC release; Microsoft Visual C++ redistributable terms.

5. FFmpeg / ffprobe, BtbN static "gpl" build N-128532-g5d85b7bfb2-20261106     bin\ffmpeg.exe, bin\ffprobe.exe
   License: GNU GPL version 3 (built with --enable-gpl --enable-version3); full text in FFmpeg-GPLv3.txt.
   Download: https://github.com/BtbN/FFmpeg-Builds/releases (ffmpeg-master-latest-win64-gpl.zip,
   SHA-256 0b15f3fbb8f2467a5051d8e61db70847d672715183e9724482e2c6a4f1154b5d).
   Corresponding source: FFmpeg git commit 5d85b7bfb2 (https://git.ffmpeg.org/ffmpeg.git) built with the
   scripts at https://github.com/BtbN/FFmpeg-Builds. The executables are separate programs that
   AV1Vault Express starts as child processes; they are not linked into it.
   Includes libvmaf (Netflix, BSD-2-Clause-Patent) and its built-in VMAF models.

6. AV1Vault Express itself (AV1Vault-Express.exe), written in Rust, uses the crates serde_json
   (MIT/Apache-2.0) and sha2 (MIT/Apache-2.0).

7. Optional GPU scoring runtime — bin/vmaf-stream (3.2.1-sm89-pipe.1)

   vmaf.exe and libvmaf.dll are locally built from Netflix/vmaf 3.2.1 with
   Windows/CUDA changes and the pipehandle-v1 input interface. Built for
   Windows x64, CUDA 12.9, sm_89. This is not an official Netflix binary.
   https://github.com/Netflix/vmaf/tree/f85a853692a8c730d0270cd733c8bb30b5b93b7c

   vmaf_v0.6.1neg.json and vmaf_4k_v0.6.1.json are unchanged model files
   from that source tree. These are separate from FFmpeg's built-in models.
   Copyright (c) 2020 Netflix, Inc. — BSD-2-Clause-Patent.
   See VMAF-BSD-2-Clause-Patent.txt and VMAF-component-notices.txt.

   LLVM-MinGW 20261215 UCRT x86_64 runtime files (unmodified):
   libc++.dll and libunwind.dll — Apache-2.0 with LLVM exceptions.
   libwinpthread-1.dll — mingw-w64 winpthreads terms.
   See LLVM-LICENSE.txt, Winpthreads.txt and MinGW-w64-runtime.txt.
   https://github.com/mstorsjo/llvm-mingw

   The license texts above and Rust-dependencies.txt are in LICENSES/
   in the portable archive and docs/third-party/ in the source tree.
   The seven scoring files are pinned in src/vmaf-stream.json.

Hardware / driver requirements: NVIDIA GeForce RTX 40 series or newer (AV1 hardware encoder),
recent NVIDIA driver. Windows 10/11 64-bit.
