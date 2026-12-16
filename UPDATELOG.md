# Update log

## v1.3.3 (2026-12-16)

### 中文

**Windows 版**

- 长任务的日志从首行到末行都能查看和搜索。可用鼠标或按住 Shift 配合方向键跨行、跨屏连续选择，复制时保留换行和完整字符。导出详细日志时保留发起操作时的任务记录，写入不完整时会提示。
- 修复小窗口和高 DPI 下的布局、滚动和焦点问题。调整位深或折叠设置时会保留已输入的值并正确移动焦点。对话框打开时，键盘操作只作用于对话框，任务完成后会自动关闭过期的停止确认框。
- 程序目录只读时，设置和日志自动保存到 `%LOCALAPPDATA%\DVD-Audio-Maker`。关闭更新检查窗口会取消请求，超时和限流提示会跟随界面语言。
- 主窗口改用 Mica Alt 系统背景质感，修复窗口最大化时标题栏按钮悬停区域的颜色溢出，并确保主题切换后 Slint 全局配色、系统对比度模式与版本徽章对比度始终保持一致。
- 全面支持实时跟随 Windows 系统主题色：读取 `Explorer\Accent\AccentPalette` 7 阶色板（缺省回退 `DWM\AccentColor` 与 Win11 蓝）并监听 `WM_DWMCOLORIZATIONCOLORCHANGED` 实现免重启实时切换；替换 Slint 内置写死蓝色的 `Button`、`Switch`、`LineEdit`、`ComboBox`、`Spinner` 为绑定实时强调色与 WCAG 2.1 对比度前景色的 WinUI 3 Fluent 2 控件，同步覆盖日志选区高亮、导航激活条、分段控件、滑块、进度条与徽章（完整保留高对比度模式覆盖）。
- 重排桌面应用图标使光盘圆心严格居中，将盘面高光升级为平滑无接缝的纯白羽化各向异性光学光泽（同步更新 `svg`、`png` 与 10 帧 `ico`）；新增纯 Rust 实时 2×2 超采样动态图标渲染器，使主窗口标题栏/任务栏、关于页大图标及许可证窗口图标随 Windows 主题色与深浅/高对比度模式即时变色，并根据背景亮度自动维持声波条高对比度。
- 消除对话框回调重入崩溃风险，支持确认对话框顺序排队、`Escape` 键关闭、原生文件选择器互斥保护及窗口句柄归属；为程序清单补充 Windows 10/11 兼容性声明与 `longPathAware` 长路径支持，多语言本地化日志导出提示，并修复更新检查 EOF 判定与打包脚本缺陷。
- 加速启动与界面运行时响应：优化内嵌组件校验与展开逻辑，节流桌面端系统视觉状态轮询，并将日志面板改为增量追加刷新；修复 `NumberBox` 数值输入框宽度溢出，恢复日志区手动拖动 10 秒暂停自动滚底（拖回底部即时恢复），统一屏蔽详细日志与底部活动栏中的原始 JSON 载荷，并移除 2,500 行内存日志截断上限以保留整场任务完整记录。
- 启用桌面端原生 SIMD 与汇编加速：x64 Rust 默认构建基线开启 `SSE4.1 / SSE4.2 / POPCNT` 指令集；Windows x64 与 Windows ARM64 内置 FFmpeg 9.1 静态库分别开启 NASM x86asm（移除 `--enable-small` 体积裁剪）与基于 `clang-cl` 的 AArch64 / NEON 汇编优化。

**Android 版**

- 日志按新增内容刷新，搜索和「只看提醒」覆盖本次任务的全部记录。切换全屏时保留筛选条件，复制时取当前显示的内容，导出时保留完整记录。修复切换任务后日志首行缺失、导出失败后诊断信息丢失的问题。
- 应用图标改用 Google 风格圆角方形构图并将光盘圆心严格置于几何正中心，盘面采用 120° 立体光影、连续无接缝中性纯白扫描光学光泽（消除明暗双模式下扇形硬边界）、数据轨道细环与透明夹持中心环，同步更新自适应桌面前景/背景矢量、Android 13+ 单色主题轮廓、状态栏通知小图标、品牌图标与「关于」页实时动态重绘（完整兼容 Material You 动态取色）。
- 深度打磨 Material 3 Expressive 动效与交互响应：按钮改用 `SpringCurve.fastEffects` 与标准 M3 `InkRipple` 涟漪反馈（消除点击拖沓感），补齐页面切换、任务头部状态变形、Split FAB / 下拉菜单、音频模式切换、对话框及折叠屏导航过渡并保留弹簧速度连续性；修复自定义光盘容量输入框标题位置偏移、窄屏 Split FAB 纵向拉伸、横竖屏头部溢出、安全区与无障碍审查问题，并在 WSA 环境下启用 Skia 规避冷启动黑块。
- 优化任务进度反馈：重平衡构建阶段权重并将 `ensure_ready` 纳入 `run_build` 区间（修复进度直接跳变至 76%/82%），细分 ISO 写入、校验与清理阶段提示，同步底部活动摘要，并在重新开始任务时重置任务页滚动位置。
- 新增专用 `dataSync` 前台服务，在长时间编码制作期间可靠维护后台运行与进度通知（含快速完成态同步与后台限制回退），关闭明文 HTTP 流量，并为终态与异常详情补充 TalkBack `liveRegion` 无障碍播报。
- 加固 SAF 目录导出/相对路径校验、跨边界文件复制回退、私有目录初始化保护、跨线程状态同步与返回手势行为；为 Android 内置 FFmpeg 9.1 启用 `fd` 协议并改用 `fcntl(F_DUPFD_CLOEXEC)` + `fstat` + `pread` 统一处理 SAF 描述符音频探测、缓存指纹与菜单封面解码（保持 `dvda-image` 全程无 `unsafe`），收敛 SAF 描述符并发读取上限并修复 AArch64 日志回调 `va_list` ABI 及跨音源目录切换时残留「继续制作」与旧任务状态的问题。
- 升级至 Flutter 3.50.3 与 Dart SDK `^3.13.0`（同步升级 `material_ui 1.13.0` 与 `shared_preferences ^2.5.6`），为 `dvda-android` 发布构建启用 `opt-level = 3` 与 Fat LTO 优化，优化日志面板增量渲染、波形进度条重绘、控制器刷新开销与 SAF 文档 I/O，并同步共用跨平台 JSON/噪声过滤规则且移除 300 行内存日志缓冲上限以保留完整任务日志。

**底层性能、媒体、合规与构建**

- 统一方案校验、日志筛选和诊断级别判定。打开旧方案时保留原始输入，保存或启动任务前提示无效参数。恢复任务或重试导出时沿用原有的中间文件保留设置，归档中断后可以重试。
- 命令行试运行（`--dry-run`）使用独立的临时工作区，保留已有的未完成任务。正式制作完成后，若选择保留中间文件，命令行会显示归档路径。
- 修复选择 16-bit 位深并开启 TPDF 加抖时逐轨 PCM 校验必然失败的问题：改用基于音频流不变参数派生的确定性 `SplitMix64` 抖动种子（兼容 Windows 路径与 Android SAF 描述符），在 `mlp_index.json` 与缓存签名中记录各受管音轨的加抖标记（外部导入 MLP 保持禁用），并在成品校验与独立音源复核重建源 PCM 时精确重放一致的 TPDF 抖动序列，确保 MLP 与 LPCM 16-bit 加抖成品均通过 100% 逐采样比对。
- 全链路零本地常驻缓存性能优化：消除 ISO、MLP、校验、日志与断点恢复路径上的无缓冲 I/O 风暴、冗余临时文件 `sync_all` 刷盘及重复哈希计算；优化 Rust MLP 预测/搜索/残差/熵编码热循环、PCM 解码与 FFmpeg 缓冲区复用；重构光栅合成、快速 PNG 掩码、进程内文本/字形布局缓存、Y4M 流式输出、无多余分配的 AOB/SPU 封包路径、查表式 CRC 计算、多页共享内存菜单字体及并行封面预处理。
- 加固 ISO 解析与工作区租约锁定（支持非 Windows 环境 `flock`、Android `F_DUPFD_CLOEXEC` 及一致的磁盘空间挂载点估算）、按音源目录隔离未完成任务进度并在续跑及 ALAC 修复/缓存复用期间保留逻辑 SAF 源路径与实时描述符映射、静默预检阶段可自动修复的 ALAC 缺尾标误报、MLP 输出路径防遍历与重名拦截、校验多生产端反压队列，以及 FFmpeg/menu/SPU/VM 边界检查。
- 三平台内置静态 FFmpeg 统一升级至 **9.1**（Windows x64、Windows ARM64 与 Android ARM64 全线启用对应架构汇编优化），同步升级 Rust 依赖（含 `rfd 0.18.0`、`unicode-segmentation 1.14` 等传递依赖），并全面校对 `FFMPEG-LICENSE.txt`（FFmpeg 9.1 GPL-3.0-or-later 与 `libsoxr 0.1.3` LGPL-2.1-or-later）、`NOTICE-Image.txt`、`NOTICE-Menu.txt`（附带 Noto CJK SIL OFL 1.1 与 `lzma-rust2` Apache-2.0 全文）及双端第三方声明文本。
- 收紧 GitHub Actions 工作流权限与独立签名隔离，固定全部引用 Action 至不可变 Commit SHA 并升级至最新版本（`checkout v7.0.1`、`setup-python v7.1.0`、`setup-java v6.3.0`、`upload-artifact v7`、`download-artifact v8`），同时修复 `publish-release` 在复用绿色 CI Android APK 时被跳过的问题。

**升级提示**

- Windows 版和 Android 版均可从 v1.3.2、v1.3.1、v1.3.0（以及早期 v1.3.3 版本）直接覆盖升级。Android 版沿用相同的正式发布签名密钥。原有设置、方案与未完成的进度均会自动保留。

### English

**Windows**

- Long task logs are searchable from the first line to the last. Drag or use Shift with the arrow keys to select across lines and screens. Copying preserves line breaks and whole characters. Detailed exports capture the task log at the time of the request and flag incomplete writes.
- Fixed layout, scrolling, and focus in small windows and at high DPI. Changing bit depth or collapsing settings preserves edits and moves focus to an available control. Keyboard input stays in the active dialog, and the stop prompt closes when the task finishes.
- When the program folder is read-only, settings and logs are saved under `%LOCALAPPDATA%\DVD-Audio-Maker`. Closing the update dialog cancels the request. Timeout and rate limit messages now use the interface language.
- Switched the main desktop window backdrop to Mica Alt, eliminated maximized caption-button hover bleed, ensured Slint color-scheme globals always follow resolved theme transitions, and improved version badge contrast.
- Added live Windows system accent color support: reads the 7-step `Explorer\Accent\AccentPalette` (falling back to `DWM\AccentColor` HSL synthesis and Windows 11 blue), listens to `WM_DWMCOLORIZATIONCOLORCHANGED` for instant updates without restarting, computes WCAG 2.1 contrast foregrounds, preserves High Contrast overrides, and replaces Slint's hardcoded-blue `Button`, `Switch`, `LineEdit`, `ComboBox`, and `Spinner` with live-accent WinUI 3 Fluent 2 implementations alongside live log selection, nav indicators, segmented controls, sliders, progress bars, and badges.
- Centered the optical disc in the Fluent desktop icon (`svg`, `png`, and 10-frame `ico`) with smooth feathered pure-white anisotropic optical reflections, and added a pure-Rust 2×2 supersampled dynamic icon renderer so the main window titlebar/taskbar, About hero emblem, and License window icon tint live with the active Windows accent color, light/dark mode, and High Contrast palette while keeping waveform bars legible.
- Eliminated `RefCell` dialog re-entrancy crashes with queued confirmations, `Escape` dismissal, native picker mutual exclusion, and proper window ownership; added `longPathAware` and Windows 10/11 compatibility declarations to `app.manifest`, localized log export status text, fixed update-check EOF handling, and repaired `tools/win-build` packaging bugs.
- Improved startup and runtime UI responsiveness with faster embedded resource validation/staging, throttled OS visual polling, and incremental desktop log updates; fixed `NumberBox` width overflow, restored the 10-second manual log-scroll hold (resuming immediately when scrolled back to the bottom), prevented raw JSON payload leaks in both detailed logs and the activity bar, and removed the 2,500-line in-memory log cap so full task sessions remain visible.
- Enabled native SIMD and assembly acceleration: activated `SSE4.1 / SSE4.2 / POPCNT` as the Windows x64 Rust baseline, enabled Windows x64 FFmpeg 9.1 NASM assembly (dropping `--enable-small`), and enabled Windows ARM64 FFmpeg 9.1 AArch64/NEON assembly via `clang-cl`.

**Android**

- The log view updates incrementally. Search and the issues filter cover the entire task and stay in sync in full screen. Copying uses the current view, while exporting includes the full log. Fixed missing first lines when switching tasks and lost diagnostics after an export failure.
- Redesigned the rounded-square launcher and in-app emblem with the optical disc centered cleanly at the viewport midpoint, featuring 120° ambient lighting, continuous neutral-white sweep optical sheen (eliminating hard pie-slice seams in both Light and Dark modes), a subtle data track ring, and a translucent clamping hub across adaptive foreground vectors, Android 13+ monochrome icons, notification glyphs, `app_icon.png`, and `ExpressiveAppLogo` (with full Material You dynamic color compatibility).
- Polished Material 3 Expressive motion, responsiveness, and layout: switched buttons to `SpringCurve.fastEffects` and M3 `InkRipple` (removing sluggish tap fade-in), smoothed page/dialog/control/split-FAB/menu/audio-mode/task-hero/foldable transitions while preserving spring velocity, fixed custom disc capacity `SettingTextField` label placement, narrow-screen Split FAB vertical stretching, responsive header/safe-area/validation/a11y audit findings, and used Skia on WSA to prevent cold-start black regions.
- Refined build progress reporting by rebalancing stage weights, scoping `ensure_ready` inside `run_build` (preventing 76%/82% progress jumps), distinguishing ISO writes, verification, and cleanup stages, syncing the activity summary, and resetting task scroll (`PageStorageKey`) when a new task starts.
- Added a dedicated `dataSync` foreground service (`BuildForegroundService`) for reliable long-running build notifications and completion handoff, disabled cleartext network traffic (`usesCleartextTraffic="false"`), and added TalkBack `liveRegion` announcements for terminal build details.
- Hardened SAF relative-path validation, private-directory initialization, atomic task state synchronization, and back navigation handling; enabled the FFmpeg 9.1 `fd` protocol on Android ARM64, switched SAF descriptor audio probing, cache fingerprinting, and cover decoding to `fcntl(F_DUPFD_CLOEXEC)` + `fstat` + `pread` (keeping `dvda-image` `#![forbid(unsafe_code)]`), bounded Android SAF descriptor worker concurrency, and fixed AArch64 `va_list` log callback ABI and stale cancelled/resume state when switching source folders.
- Upgraded to Flutter 3.50.3 and Dart SDK `^3.13.0` (`material_ui 1.13.0`, `shared_preferences ^2.5.6`), enabled `opt-level = 3` and Fat LTO for `dvda-android` release builds, optimized incremental log rendering, wavy progress indicator repaints, controller refresh overhead, and SAF document I/O, and aligned with shared JSON/noise log filtering while removing the 300-line in-memory log ring cap.

**Performance, Core, Media, Compliance & CI**

- Unified profile validation, log filtering, and diagnostic severity rules. Older profiles retain their original values, and invalid settings are flagged before saving or starting a task. Resumed tasks and export retries honor the original setting for keeping intermediate files. Interrupted archiving can be retried.
- The CLI now runs `--dry-run` in a separate temporary workspace to preserve unfinished tasks. After a successful build, it prints the archive path if you chose to keep intermediate files.
- Fixed bit-exact PCM verification always failing when 16-bit output and TPDF dither are both enabled: switched TPDF seeding to a deterministic format-derived `SplitMix64` seed (independent of file paths or Android SAF file descriptors), persisted per-track `dither` flags in `mlp_index.json` (while keeping external imported MLPs undithered) and bumped dithered cache signatures, and replayed matching TPDF dither on the source side during both post-build verification and standalone source-reference re-verification for MLP and LPCM outputs.
- End-to-end performance overhaul with zero persistent local caches: eliminated unbuffered I/O storms, redundant temporary-file `sync_all` calls, and duplicate hashing across ISO, MLP, verification, logging, and resume paths; optimized Rust MLP prediction/search/residual/entropy/encoding hot loops, PCM decoding, and FFmpeg buffer reuse; optimized raster compositing, fast PNG masks, in-memory text/glyph layout caching, streaming Y4M output, allocation-free AOB/SPU packet paths, table-driven CRCs, shared in-memory menu fonts across pages, and parallel cover preparation.
- Hardened ISO directory traversal/cycle limits, cross-platform workspace leases (`flock` on Unix), `F_DUPFD_CLOEXEC` descriptor duplication on Android, source-folder-scoped unfinished progress with live SAF descriptor refresh and preserved logical SAF source paths during ALAC repair and cache reuse, pre-repair suppression of speculative decode stderr for repairable ALAC tracks, `st_dev` volume-root grouping, non-hardlink copy fallback, MLP output uniqueness checks, bounded verification backpressure, and FFmpeg/menu SPU & VM bounds checks.
- Upgraded bundled static FFmpeg to **9.1** across all three platforms (with architecture-specific assembly enabled on Windows x64, Windows ARM64, and Android ARM64), updated Rust dependencies (`rfd 0.18.0`, `unicode-segmentation 1.14`, transitive crates), and aligned `FFMPEG-LICENSE.txt` (GPL-3.0-or-later FFmpeg 9.1 + LGPL-2.1-or-later `libsoxr 0.1.3`), `NOTICE-Image.txt`, `NOTICE-Menu.txt` (including SIL OFL 1.1 and Apache-2.0 for `lzma-rust2`), and third-party attribution files across Windows and Android.
- Scoped GitHub Actions workflow permissions, isolated APK signing artifacts, pinned updated workflow actions to immutable commit SHAs (`checkout v7.0.1`, `setup-python v7.1.0`, `setup-java v6.3.0`, `upload-artifact v7`, `download-artifact v8`), and fixed `publish-release` skipping when reusing a green CI Android APK.

**Upgrade notes**

- Both Windows and Android support upgrading directly from v1.3.2, v1.3.1, v1.3.0, or earlier v1.3.3 builds. The Android app uses the same release signing key. Existing settings, profiles, and unfinished progress are kept automatically.

### 日本語

**Windows 版**

- 長時間のタスクでも先頭行から最終行までログを表示・検索できます。ドラッグや Shift キーと矢印キーの組み合わせで画面をまたいで選択でき、改行や文字のまとまりを保ったままコピーできます。詳細ログは書き出しを指定した時点の内容を保存し、書き込みが不完全な場合は警告を表示します。
- 小さなウィンドウや高 DPI 環境でのレイアウト、スクロール、フォーカスの問題を修正しました。ビット深度の変更時や設定欄を折りたたむ際に入力値を保持し、操作可能な項目にフォーカスを移します。ダイアログの表示中はキー操作が背後の画面に伝わらず、タスクが完了すると停止確認が自動で閉じます。
- プログラムのフォルダーが読み取り専用の場合、設定とログを `%LOCALAPPDATA%\DVD-Audio-Maker` 配下に保存します。更新確認の画面を閉じると通信を中止し、タイムアウトやアクセス回数制限のメッセージは表示言語に合わせます。
- メインウィンドウの背景に Mica Alt を適用し、最大化時のキャプションボタン周辺の色滲みを解消しました。テーマ切り替え時に Slint の配色グローバルとバージョンバッジのコントラストが常に同期するよう改善しました。
- Windows システムアクセントカラーへのリアルタイム追従を実装しました。`Explorer\Accent\AccentPalette` の 7 段階パレット（フォールバックとして `DWM\AccentColor` と Windows 11 ブルー）を読み取り、`WM_DWMCOLORIZATIONCOLORCHANGED` の監視により再起動なしで即時反映します。Slint 標準の固定ブルーだった `Button` / `Switch` / `LineEdit` / `ComboBox` / `Spinner` をライブアクセント・WCAG 2.1 コントラスト対応の WinUI 3 Fluent 2 コンポーネントへ置き換え、ログ選択ハイライト・ナビゲーション指標・セグメント・スライダー・プログレスバーまで全面連動させました（ハイコントラストモード対応を維持）。
- デスクトップアプリアイコンの光ディスク中心をキャンバス中央に配置し直し、継ぎ目のない滑らかな純白フェザー光学光沢へ刷新しました（SVG / PNG / 10 サイズ ICO を再生成）。さらに Rust 製の 2×2 スーパーサンプリング動的アイコンレンダラーを導入し、タイトルバー・タスクバー・「このアプリについて」ページ・ライセンスウィンドウのアイコンもシステムアクセント色・明暗・ハイコントラストに合わせてリアルタイムに変化します。
- ダイアログの `RefCell` 再入クラッシュを解消し、確認ダイアログの順次キュー処理、`Escape` キーでの閉じる動作、ネイティブファイル選択の排他制御および親ウィンドウ紐付けを実装しました。あわせてマニフェストへの長パス（`longPathAware`）と Windows 10/11 互換性宣言の追加、ログ出力メッセージの多言語化、更新確認の EOF 判定順序およびビルドスクリプトの不具合を修正しました。
- 起動とランタイムの応答性を高速化し、内蔵コンポーネントの検証・展開処理の最適化、OS 視覚設定ポーリングの間引き制御、およびデスクトップログの差分追記更新を実装しました。あわせて `NumberBox` の幅オーバーフロー修正、手動スクロール時の 10 秒間自動追従停止（最下部への復帰で即時再開）、詳細ログとアクティビティバーでの生 JSON 露出防止、および 2,500 行のメモリ内ログ上限撤廃によりタスク全体のログを欠損なく保持できるようにしました。
- ネイティブ SIMD とアセンブリ最適化を有効化しました。Windows x64 の Rust ビルド基準に `SSE4.1 / SSE4.2 / POPCNT` を有効化し、内蔵 FFmpeg 9.1 静的ライブラリでは Windows x64 向け NASM アセンブリ（`--enable-small` を撤廃）および Windows ARM64 向け `clang-cl` AArch64 / NEON アセンブリを有効化しています。

**Android 版**

- ログは追加分だけを反映し、検索と警告・エラーの絞り込みはタスク全体を対象にします。全画面表示に切り替えても条件を保持し、コピーは現在の表示内容、書き出しはログ全体を対象にします。タスク切り替え時に先頭行が欠ける問題と、書き出し失敗時に診断情報が消える問題を修正しました。
- 角丸スクエアアイコン全体の光学ディスク中心をキャンバス中央に揃えて再設計し、120° 立体ライティング、明暗両モードで継ぎ目の出ない連続スイープ純白光学光沢、データトラック細環、半透明クランプハブを備え、108dp アダプティブアイコン、`monochrome` シルエット、通知アイコン、`app_icon.png`、およびアプリ内 `ExpressiveAppLogo` を同期更新しました（Material You ダイナミックカラー完全対応）。
- Material 3 Expressive のモーション・応答性・レイアウトを全面的に磨き上げました。ボタンに `SpringCurve.fastEffects` と標準 M3 `InkRipple` を採用してタップ時のもたつきを解消し、画面遷移・タスクヒーロー状態変化・Split FAB／メニュー・音声モード切替・ダイアログ・折りたたみナビゲーションの遷移をスプリング速度を保持したまま滑らかに統合しました。カスタム容量入力欄のタイトル位置ずれ、狭幅画面での Split FAB 縦伸び、ヘッダー／セーフエリア／入力検証／アクセシビリティ監査項目を修正し、WSA 環境では Skia を使用してコールドスタート時の黒画面領域を回避しています。
- ビルド進捗の精度を改善し、ステージ重みの再調整、`run_build` 内への `ensure_ready` スコープ統合（76%/82% への急な進捗ジャンプを解消）、ISO 書き込み／検証／クリーンアップ段階の明確化、アクティビティ要約の同期、および新規開始時のタスク画面スクロール位置リセットを実装しました。
- 長時間ビルドを安定動作させる `dataSync` フォアグラウンドサービス（`BuildForegroundService`）を導入して高速完了時の通知競合を解消し、平文 HTTP 通信（`usesCleartextTraffic="false"`）を無効化するとともに、終了状態詳細の TalkBack `liveRegion` 読み上げを追加しました。
- SAF パス検証、プライベートディレクトリの初期化保護、スレッド間状態同期および戻るナビゲーションを強化しました。あわせて Android ARM64 内蔵 FFmpeg 9.1 で `fd` プロトコルを有効化し、SAF 記述子の音声解析・キャッシュ指紋・カバー画像デコードを `fcntl(F_DUPFD_CLOEXEC)` + `fstat` + `pread` ベースへ統一（`dvda-image` の `unsafe` 禁止を維持）、SAF 記述子並列数の上限制御、AArch64 ログコールバックの `va_list` ABI 修正、および音源フォルダ切替時に以前の未完了・キャンセル状態が残留する問題を修正しました。
- Flutter 3.50.3 および Dart SDK `^3.13.0`（`material_ui 1.13.0`・`shared_preferences ^2.5.6`）へ更新し、`dvda-android` リリースビルドで `opt-level = 3` と Fat LTO を有効化するとともに、ログパネルの増分描画、波形プログレスバーの再描画、コントローラー更新処理、および SAF ドキュメント I/O を最適化しました。さらに共通の JSON／ノイズフィルタリングへ統一し、300 行のメモリ内ログ上限を撤廃しています。

**パフォーマンス・コア基盤・ライセンス・CI**

- プロファイルの検証、ログの絞り込み、診断の重要度判定を共通化しました。旧プロファイルの入力値を保持し、保存やタスク開始の前に無効な設定を知らせます。タスク再開時や書き出しの再試行時も中間ファイルの保持設定を引き継ぎ、中断したアーカイブ処理を再試行できます。
- コマンドラインの `--dry-run` は専用の一時作業領域を使い、未完了のタスクを保持します。中間ファイルを残す設定で作成に成功すると、アーカイブの保存先を表示します。
- 16-bit 出力と TPDF ディザを同時に有効にした場合、逐次 PCM 検証が必ず不一致で失敗する不具合を修正しました。ファイルパスや Android SAF 記述子に依存しないストリーム固有パラメータ由来の決定的 `SplitMix64` シードへ変更し、`mlp_index.json`（外部取り込み MLP は無効固定）とキャッシュ署名へディザ設定を保存するとともに、ビルド後検証および独立ソース再検証のソース側デコードで同一の TPDF ディザを再現することで、MLP / LPCM 双方の 16-bit ディザ出力が完全ビット一致で検証を通過するよう改善しています。
- ローカル永続キャッシュを一切残さずに処理全体を高速化しました。ISO / MLP / 検証 / ログ / レジューム処理における無緩衝 I/O・過剰な `sync_all` 呼び出し・重複ハッシュ計算を削減し、Rust MLP の予測・探索・残差・エントロピー・エンコード処理、PCM デコードおよび FFmpeg バッファ再利用を最適化しました。さらにラスター合成、高速 PNG マスク生成、メモリ内テキスト/グリフレイアウトキャッシュ、Y4M ストリーミング出力、低アロケーションの AOB/SPU パケット処理、テーブル駆動 CRC、複数メニューページ間でのフォントメモリ共有、およびカバー画像の並列前処理を実装しています。
- ISO 構造検証、クロスプラットフォームのワークスペース排他ロック（Unix `flock` 対応）、Android での `F_DUPFD_CLOEXEC` 複製、音源フォルダ単位の未完了進捗分離と再開・ALAC 修復・キャッシュ再利用時の論理 SAF ソースパスおよび最新記述子引き継ぎ、自動修復可能な ALAC 曲の事前検査エラー出力抑制、ボリューム単位の空き容量集約、MLP 出力重複検証、検証バックプレッシャー制御、および FFmpeg / メニュー SPU・VM の境界チェックを強化しました。
- 3 プラットフォームの内蔵静的 FFmpeg を **9.1** へ刷新して各アーキテクチャ向けアセンブリ最適化を有効化し、Rust 依存クレート（`rfd 0.18.0`、`unicode-segmentation 1.14` ほか）を更新するとともに、`FFMPEG-LICENSE.txt`（FFmpeg 9.1 GPL-3.0-or-later と `libsoxr 0.1.3` LGPL-2.1-or-later）、`NOTICE-Image.txt`、`NOTICE-Menu.txt`（Noto CJK SIL OFL 1.1 および `lzma-rust2` Apache-2.0 全文を含む）と各種サードパーティ表記を現行構成に一致させました。
- GitHub Actions の最小権限設定と署名分離を徹底して利用 Action（`checkout v7.0.1`、`setup-python v7.1.0`、`setup-java v6.3.0`、`upload-artifact v7`、`download-artifact v8`）を新しいコミット SHA で固定し、合格済み CI の Android APK 再利用時に `publish-release` がスキップされる不具合を修正しました。

**アップグレードについて**

- Windows 版・Android 版ともに v1.3.2、v1.3.1、v1.3.0、および従来の v1.3.3 ビルドからの上書きアップグレードに対応しています。Android 版は従来と同じ正式署名鍵を使用しており、設定やプロファイル、未完了の進行状況はそのまま引き継がれます。

## v1.3.2 (2026-12-09)

### 中文

**Windows 版**

- 界面按 Windows 11 Fluent 2 设计规范升级：支持「跟随系统 / 浅色 / 深色」三种主题模式，自动响应 Windows 主题切换与高对比度模式，并遵循系统「动画效果」无障碍设置。
- Windows 11 上界面字体与日志字体分别优先使用 `Segoe UI Variable` 和 `Cascadia Mono`，旧版系统自动回退为 `Segoe UI` 与 `Consolas`。
- 优化左侧导航栏（支持展开/收起切换以及实心/描边状态图标）、卡片方向性高光描边质感及视觉细节，并重设计 Windows 11 Fluent 风格应用图标。

**Android 版**

- 深度打磨 Material 3 Expressive 界面：支持 5 种子实时 Material You 动态配色（Android 12 及以上随壁纸与系统主题即时更新，不支持时默认使用 Vibrant 青蓝色）、`w800` 强调排版与 20dp 圆角菜单、平滑折叠大标题、侧边扩展导航栏、形变分段按钮组、可恢复进度的 Split 按钮、带浮动工具栏的全屏日志查看器，以及平板与横屏双栏自适应布局和预测性返回手势。
- 按 Material 3 Expressive 规范重设计应用图标（12 瓣唱片轮廓与悬浮音频波形胶囊）：Android 12 及以上桌面自适应图标与冷启动闪屏自动随系统莫奈取色与深浅色模式变色，Android 13 及以上支持桌面「主题图标」单色化渲染；应用内「关于」页图标支持随应用主题实时重绘与点击回弹。
- 正式发布构建启用 R8 代码优化与资源压缩，减小安装包体积。

**构建与发布**

- GitHub Actions 优化为并行构建 Windows x64 与 Windows ARM64 单文件 EXE，按平台路径精准触发构建与检测；Android CI 构建接入正式发布密钥库签名，确保 `CI Build & Check` 产物可直接覆盖安装，发布流程校验签名证书一致后直接复用绿色 CI 产物。
- 新增 Android 端 Google Stitch `DESIGN.md` 设计规范与自动化界面校验测试。

**升级提示**

- Windows 版和 Android 版均可从 v1.3.1 或 v1.3.0 直接覆盖升级。Android 版沿用与 v1.3.1 相同的正式发布签名密钥。原有设置、方案与未完成的进度均会自动保留。

### English

**Windows**

- Aligned the desktop interface with Windows 11 Fluent 2 design guidelines: added Follow system / Light / Dark theme modes, live Windows High Contrast palette support, and adherence to system animation accessibility settings.
- Preferred `Segoe UI Variable` for UI text and `Cascadia Mono` for logs on Windows 11, falling back cleanly to `Segoe UI` and `Consolas` on older systems.
- Refined navigation pane collapse/expand controls, filled/regular icon states, and directional elevation strokes, and redesigned the Windows 11 Fluent app icon.

**Android**

- Deepened the Material 3 Expressive interface: live 5-seed Material You dynamic palette blending (updating immediately with wallpaper and system theme changes on Android 12+, with Vibrant cyan fallback), `w800` editorial headlines and 20dp rounded menus, collapsible page headers, an extended navigation rail, connected shape-morphing button groups, a split build action for resumable tasks, a full-screen log viewer with a floating toolbar, adaptive two-pane tablet/landscape layouts, and predictive back gestures.
- Redesigned the app logo (12-lobed optical disc with a floating audio-waveform capsule) to Material 3 Expressive standards: on Android 12+, the adaptive launcher icon and cold-start splash screen bind to system Material You accent colors in light and dark modes; Android 13+ adds a monochrome themed-icon silhouette; and the in-app About hero icon recolors live with the active `ColorScheme` and responds with spring bounce on tap.
- Enabled R8 code minification and resource shrinking for Android release builds to reduce APK size.

**Build & Release Pipeline**

- Parallelized Windows x64 and Windows ARM64 single-EXE jobs in GitHub Actions with platform-scoped asset checks, signed CI Android ARM64 APKs with the release keystore for direct installation, and verified signing-certificate SHA-256 parity before reusing green CI APKs in releases.
- Added the Android Stitch `DESIGN.md` design specification and automated UI specification tests.

**Upgrade notes**

- Both Windows and Android support upgrading directly from v1.3.1 or v1.3.0. The Android app uses the same release signing key as v1.3.1. Existing settings, profiles and unfinished progress are kept automatically.

### 日本語

**Windows 版**

- デスクトップ UI を Windows 11 Fluent 2 ガイドラインに合わせて刷新しました。「システムに従う / ライト / ダーク」の 3 つのテーマモード、Windows ハイコントラスト配色、およびシステムのアニメーション効果設定への追従に対応しています。
- Windows 11 では UI フォントに `Segoe UI Variable`、ログ表示に `Cascadia Mono` を優先使用し、未導入環境では `Segoe UI` / `Consolas` へ自動フォールバックします。
- 左ナビゲーションの開閉切り替えや塗りつぶし／輪郭アイコン、立体感のある境界線トークンを整え、Windows 11 Fluent スタイルのアプリアイコンも再設計しました。

**Android 版**

- Material 3 Expressive インターフェースをさらに磨き上げました。5 シードのリアルタイム Material You ダイナミック配色（Android 12 以降で壁紙・システムテーマの変更に即座に追従、非対応時は Vibrant シアン）、`w800` 見出しと 20dp 角丸メニュー、折りたたみヘッダー、拡張ナビゲーションレール、連動ボタンバー、再開可能なタスク向けの Split ボタン、フローティングツールバー付き全画面ログビューア、大画面向け 2 ペインレイアウト、予測型「戻る」ジェスチャーに対応しています。
- Material 3 Expressive 基準でアプリアイコン（12 葉ディスクとオーディオ波形カプセル）を再設計しました。Android 12 以降ではアダプティブアイコンとスプラッシュ画面がシステムのダイナミックカラーとライト／ダークモードに追従し、Android 13 以降ではモノクロテーマアイコンにも対応します。アプリ内の「このアプリについて」アイコンも現在のテーマ色にリアルタイムで追従し、タップ時にスプリングアニメーションで反応します。
- Android リリースビルドで R8 によるコード最適化とリソース縮小を有効化し、APK サイズを削減しました。

**ビルド・リリース基盤**

- GitHub Actions で Windows x64 と Windows ARM64 の単一 EXE ビルドを並列化し、CI の Android APK にも正式リリース鍵で署名してそのままインストールできるようにしました。リリース時は署名証明書の SHA-256 一致を確認したうえで合格済み CI 成果物を再利用します。
- Android 向けの Google Stitch `DESIGN.md` 設計仕様書と UI 自動検証テストを追加しました。

**アップグレードについて**

- Windows 版と Android 版は、どちらも v1.3.1 や v1.3.0 から上書きでアップグレードできます。Android 版は v1.3.1 と同じ正式リリース用の署名鍵を使います。既存の設定、プロファイル、未完了の進行状況は自動で引き継がれます。

## v1.3.1 (2026-12-06)

### 中文

**Windows 版**

- 修复拖动主窗口边缘调整大小时的回调重入问题，并改进回调异常处理，使缩放和关闭窗口更稳定。改进日志复制到剪贴板的可靠性，修复打开含特殊字符的路径时的编码问题。
- 重构后台任务事件队列，日志达到上限时不再阻塞，并合并进度更新。大量日志输出时仍可取消任务，任务完成状态也能正常显示。检查更新增加总超时上限，避免慢速网络导致长时间卡住。
- 加强单文件 EXE 的运行时解压校验、只读句柄锁定和退出清理，防止重解析点或进程 ID 复用导致误操作，并改进跨卷移动文件时的原子性。

**Android 版**

- 通过系统文件选择器（SAF）导出成品时，会将事务日志写入磁盘，整批提交 ISO。崩溃恢复时仅按日志中的文档 ID 操作，未提交的批次整批回滚，避免误动无关文件或混留新旧 ISO。镜像临时文件使用独立暂存目录，避免覆盖同名 `.part` 文件。
- 只读状态查询独立处理，避免干扰或清空正在制作的任务日志和进度。修复任务刚启动时取消请求丢失的问题，并防止同时打开多个文件或文件夹选择器。
- 将方案导入和导出、字体导入的 SAF 读写移到后台线程，并限制文件大小，避免大文件导致界面卡顿或内存耗尽。字体缓存同时校验文件大小和 SHA-256。

**底层媒体与构建发布**

- 修复 FFmpeg 菜单帧缓冲区的内存安全问题、转码失败时的资源泄漏，以及多线程日志回调的竞态问题。
- Windows x64、Windows ARM64 和 Android ARM64 发布包改用 GitHub Actions 自动构建，按固定的 SHA-256 值校验依赖，并将 Android 签名放在独立任务中。

**升级提示**

- Windows 版和 Android 版均可从 v1.3.0 直接覆盖升级。Android 版沿用 v1.3.0 的正式发布签名密钥。原有设置、方案与未完成的进度均会自动保留。

### English

**Windows**

- Fixed callback re-entry when dragging to resize the main window and improved error handling in callbacks, making resizing and closing more stable. Copying logs to the clipboard is more reliable, and paths with special characters now open correctly.
- Reworked the background task queue to handle the log limit without blocking and combine progress updates. Heavy log output no longer blocks cancellation or hides task completion. Update checks now have an overall timeout on slow connections.
- The single-file EXE now verifies extracted runtime files more thoroughly, locks them with read-only handles, and cleans up more safely on exit. It guards against reparse points and reused process IDs and improves the atomicity of moves across volumes.

**Android**

- Exports through the system file picker (SAF) now save a transaction journal to disk and commit the whole batch of ISOs together. Crash recovery uses the exact document IDs in the journal and rolls back any uncommitted batch, protecting unrelated files and preventing a mix of old and new ISOs. Temporary images use a separate staging directory to avoid overwriting same-named `.part` files.
- Read-only status checks run separately so they no longer interfere with or clear the active build’s logs and progress. Cancellation works as soon as a task starts, and only one file or folder picker can be open at a time.
- Profile imports and exports and font imports now use background threads for SAF file access and enforce file size limits, to prevent large files from freezing the interface or exhausting memory. Font cache checks verify both file size and SHA-256.

**Media & Release Pipeline**

- Fixed memory safety issues in FFmpeg menu frame buffers, resource leaks on transcoding errors, and a race in multithreaded log callbacks.
- GitHub Actions now builds the Windows x64, Windows ARM64, and Android ARM64 release packages automatically, verifies dependencies against pinned SHA-256 hashes, and signs the Android package in a separate job.

**Upgrade notes**

- Both Windows and Android support upgrading directly from v1.3.0. The Android app uses the same release signing key as v1.3.0. Existing settings, profiles and unfinished progress are kept automatically.

### 日本語

**Windows 版**

- メインウィンドウの端をドラッグしてサイズを変えるときにコールバックが再入する問題を修正し、コールバックの例外処理を見直しました。サイズ変更やウィンドウを閉じる操作がより安定しました。ログのクリップボードへのコピーを改善し、特殊な文字を含むパスを開く際の文字コードの問題を修正しました。
- バックグラウンドのタスクキューを見直し、ログが上限に達しても処理を止めず、進捗の更新もまとめるようにしました。ログが大量に出ても作業を中止でき、完了状態が正しく表示されます。更新の確認には全体の制限時間を設け、通信が遅いときも長時間待たされません。
- 単一 EXE の実行時に展開するファイルの検証、読み取り専用ハンドルによるロック、終了時の後片付けを強化しました。再解析ポイントやプロセス ID の再利用による誤操作を防ぎ、別ボリュームへのファイル移動の原子性も改善しました。

**Android 版**

- システムのファイル選択機能（SAF）で完成品を書き出すときは、処理記録をディスクに保存し、すべての ISO を一括で確定します。異常終了からの復旧では、記録された文書 ID だけを使い、未確定の書き出しは一括で取り消します。無関係なファイルへの影響や、新旧の ISO が混在する状態を防ぎます。一時イメージは専用フォルダーに置くため、同名の `.part` ファイルを上書きしません。
- 状態の参照を独立した処理にし、制作中のログや進捗に影響したり、それらを消去したりしないようにしました。開始直後の中止操作が取りこぼされる問題を修正し、ファイルやフォルダーの選択画面が同時に開かないようにしました。
- プロファイルの読み込み・書き出しとフォントの取り込みに伴う SAF の読み書きをバックグラウンドに移し、ファイルサイズに上限を設けました。大きなファイルによる画面の停止やメモリ不足を防ぎます。フォントのキャッシュは、ファイルサイズと SHA-256 の両方で検証します。

**基盤・リリース**

- FFmpeg のメニューフレーム用バッファーのメモリ安全性に関する問題、変換エラー時のリソースリーク、複数スレッドからのログコールバックで起きる競合を修正しました。
- Windows x64、Windows ARM64、Android ARM64 の配布パッケージは GitHub Actions で自動ビルドします。依存ファイルは固定の SHA-256 ハッシュで検証し、Android パッケージの署名は独立したジョブで行います。

**アップグレードについて**

- Windows 版と Android 版は、どちらも v1.3.0 から上書きでアップグレードできます。Android 版は v1.3.0 と同じ正式リリース用の署名鍵を使います。既存の設定、プロファイル、未完了の進行状況は自動で引き継がれます。

## v1.3.0 (2026-12-02)

### 中文

**Windows 版：全新界面**

- 界面改用 Slint 重建，由 Direct3D 渲染，采用 Windows 11 Fluent 设计。Windows 11 上主窗口使用 Mica 材质、许可证窗口使用 Acrylic 材质，强调色跟随系统；不支持时自动使用不透明界面。
- 设置改为分组卡片，每项说明直接显示在标题下方，不再需要点开小图标。左侧导航为「基本设置 / 音频编码 / 光盘菜单 / 任务状态」，新增「偏好设置」页集中放置主题、语言和设置方案。窗口较窄时导航自动收为图标栏，较宽时内容保持适宜宽度。
- 光盘容量、采样率、位深、视频制式与主题改用分段按钮；音频编码方式改为三张可选卡片。高级选项改为页面内可展开的分组，不再需要全局开关。
- 任务状态页显示状态、进度、用时与提醒四项统计；底部状态栏带状态图标和进度条，日志为空时显示提示。更新提醒改为页面内横幅，对话框与提示采用新样式，许可证在独立窗口中阅读。
- 自定义控件支持键盘操作与屏幕阅读器。菜单字体说明更新为：留空使用内置 Noto CJK，也可选择 TTF、OTF 或 TTC 字体。

**Android 版：Material 3 Expressive 界面**

- 全面采用 Material 3 Expressive 设计。Android 12 及以上可跟随壁纸取色（可在设置中关闭），默认使用取自应用图标的青蓝色；支持预测性返回手势和全面屏显示。
- 新增「设置」页，取代原来的「更多设置」面板和顶栏菜单，集中放置主题、动态取色、语言、高级设置、设置方案、清理进度与「关于」。
- 「基本设置」顶部显示是否可以开始制作，列出尚未选择的文件夹和当前输出规格。编码方式改为卡片，采样率、位深、光盘容量和视频制式改用按钮组，每页曲目数可用加减按钮调整。
- 「任务管理」改为随状态变色的状态卡片：有进度时显示波浪形进度环，进度未知时显示变形加载动画，并显示用时与提醒数；日志可筛选，并可全屏查看。
- 手机使用底部导航栏和悬浮的「开始制作」按钮，向下滚动时按钮自动隐藏，不再遮挡设置项；平板和横屏使用侧边导航栏。页面标题随滚动平滑缩小，切换页面和选择选项时有弹性动画；系统开启「移除动画」时自动减少动效。
- 「关于」页显示应用图标，点按可打开项目主页或复制链接。

**升级提示**

- 原有设置、方案与未完成的进度均会保留。

### English

**Windows: new interface**

- The interface was rebuilt with Slint, rendered with Direct3D, and follows the Windows 11 Fluent design. On Windows 11 the main window uses Mica and the license window uses Acrylic, with the system accent color; unsupported systems get an opaque interface.
- Settings are grouped cards with each description shown under its title, instead of behind small info icons. The navigation pane lists Basic settings, Audio, Disc menu and Task status, and a new Preferences page holds the theme, language and settings profile. Narrow windows collapse the pane to an icon rail; wide windows keep the content at a comfortable width.
- Disc capacity, sample rate, bit depth, video standard and theme use segmented buttons, and the audio encoding mode is a choice of three cards. Advanced options are expandable groups on each page instead of a global switch.
- The task page shows status, progress, elapsed time and notices as tiles; the status bar has a status icon and progress bar, and an empty log shows a hint. Update notices appear as an in-page banner, dialogs and toasts have the new style, and licenses open in their own reading window.
- Custom controls work with the keyboard and screen readers. The menu font help now explains that an empty value uses the bundled Noto CJK font and that TTF, OTF or TTC files can be chosen.

**Android: Material 3 Expressive interface**

- The app now uses Material 3 Expressive. On Android 12 and later it can take its colors from the wallpaper (switchable in Settings); otherwise it uses a cyan taken from the app icon. Predictive back and edge-to-edge display are supported.
- A new Settings page replaces the "More settings" sheet and the top-bar menus, with theme, dynamic color, language, advanced settings, profiles, progress cleanup and About in one place.
- Setup now opens with a summary of whether a build can start, listing missing folders and the current output format. The encoding mode is a choice of cards; sample rate, bit depth, disc capacity and video standard use button groups; tracks per page has −/+ buttons.
- Task management has a status card that changes color with the task: a wavy progress ring when progress is known, a shape-morphing loading indicator when it is not, plus elapsed time and notices. The log can be filtered and opened full screen.
- Phones use a bottom navigation bar with a floating Start build button that hides while scrolling down, so it no longer covers settings; tablets and landscape use a navigation rail. Page titles shrink smoothly while scrolling, and page changes and selections use spring motion, reduced when the system asks to remove animations.
- About shows the app icon and can open the project page or copy its link.

**Upgrade notes**

- Existing settings, profiles and unfinished progress are kept.

### 日本語

**Windows 版：新しいインターフェイス**

- インターフェイスを Slint で作り直し、Direct3D で描画し、Windows 11 の Fluent デザインに合わせました。Windows 11 ではメインウィンドウに Mica、ライセンスウィンドウに Acrylic を使い、アクセントカラーはシステムに従います。非対応の環境では不透明な表示になります。
- 設定はグループ化されたカードになり、各項目の説明をタイトルの下に直接表示します。ナビゲーションは「基本設定 / 音声 / ディスクメニュー / タスクの状態」で、テーマ・言語・設定プロファイルをまとめた「環境設定」ページを追加しました。狭いウィンドウではナビゲーションがアイコン列に縮み、広いウィンドウでは内容の幅を適切に保ちます。
- ディスク容量、サンプルレート、ビット深度、映像方式、テーマはセグメントボタンになり、エンコード方式は 3 枚のカードから選びます。詳細設定はグローバルスイッチではなく、各ページ内で展開できるグループになりました。
- タスクページには状態・進行状況・経過時間・注意の 4 つの統計を表示し、ステータスバーには状態アイコンと進行バーを表示します。ログが空のときは案内を表示します。更新のお知らせはページ内バナーになり、ダイアログと通知も新しいデザインになりました。ライセンスは専用のウィンドウで読めます。
- 独自のコントロールはキーボードとスクリーンリーダーに対応しました。メニューフォントの説明を「空欄なら同梱の Noto CJK を使用、TTF・OTF・TTC も選択可能」に更新しました。

**Android 版：Material 3 Expressive インターフェイス**

- Material 3 Expressive デザインになりました。Android 12 以降では壁紙の色に合わせた配色にでき（設定でオフにできます）、それ以外ではアプリアイコンのシアンを使います。予測型「戻る」ジェスチャーとエッジツーエッジ表示に対応しました。
- 新しい「設定」ページが「その他の設定」パネルと上部バーのメニューに代わり、テーマ、ダイナミックカラー、言語、詳細設定、プロファイル、進行状況の削除、「情報」をまとめています。
- 「基本設定」の先頭に制作を開始できるかどうかを表示し、未選択のフォルダーと現在の出力形式を示します。エンコード方式はカードから選び、サンプルレート・ビット深度・ディスク容量・映像方式はボタングループ、1 ページの曲数は −/+ ボタンで調整できます。
- 「タスク管理」は状態に応じて色が変わるカードになり、進行状況がわかるときは波形の進行リング、わからないときは形が変化する読み込み表示と、経過時間・注意の数を表示します。ログは絞り込みと全画面表示ができます。
- スマートフォンでは下部ナビゲーションと浮動の「制作を開始」ボタンを使い、下へスクロールするとボタンが隠れるため設定項目を覆いません。タブレットと横画面ではナビゲーションレールを使います。ページタイトルはスクロールに合わせて滑らかに縮み、ページ切り替えや選択にはばねのような動きがあります。システムで「アニメーションを削除」がオンの場合は動きを減らします。
- 「情報」ページにアプリアイコンを表示し、プロジェクトページを開くかリンクをコピーできます。

**アップグレードについて**

- 既存の設定、プロファイル、未完了の進行状況はそのまま引き継がれます。

## v1.2.1 (2026-11-19)

### 中文

- **Windows「关于」**：修复「检查更新」按钮未绘制的问题。「正在检查…」和普通状态使用相同按钮宽度。窄窗口下，「在文件夹中显示」和任务统计不再裁切。
- **Windows 弹窗**：提示与确认弹窗保留图标，把本次提示的标题在整个顶部栏内垂直居中，不再重复显示程序名。「关于」窗口不变。
- **Android 任务界面**：将「任务与成品」改为「任务管理」，将「打开目录」改为「在文件夹中显示」。日志没有变化时不再重复传输整段日志，进度仍按原频率刷新；状态通知不重复发送相同内容。

### English

- **Windows About**: Fixed the Check for updates button not being drawn. Its width stays the same while checking. The output-folder button and task statistics now fit in narrow windows.
- **Windows dialogs**: Message and confirmation dialogs keep the app icon and vertically center the dialog title without repeating the app name. The About window is unchanged.
- **Android tasks**: Renamed the task tab to “Task management” and the output action to “Show in folder”. Unchanged logs are no longer transferred on every progress refresh, and identical status notifications are not resent.

### 日本語

- **Windows の「情報」**：「更新を確認」ボタンが描画されない問題を修正しました。確認中もボタンの幅は変わりません。横幅の狭いウィンドウで、出力フォルダーを開くボタンや作業統計が途中で切れなくなりました。
- **Windows のダイアログ**：通知・確認ダイアログではアイコンを残し、アプリ名を繰り返さず、ダイアログのタイトルを上部バーの上下中央に表示します。「情報」ウィンドウは変更していません。
- **Android のタスク画面**：タブ名を「タスク管理」に変更し、出力先を開く操作を「フォルダーで表示」に変更しました。進捗の更新間隔は変えず、ログが変わらないときは再転送せず、同じ内容のステータス通知は再送しません。

## v1.2

### 中文

**新增 Android 版**

- Android 7.0 及以上的 ARM64 手机和平板可安装 APK，在设备上制作 DVD-Audio ISO。与 Windows 共用制作流程，支持 MLP / LPCM 编码、导入已有 MLP、自动分盘、选曲菜单、专辑索引和播放封面。
- 用系统文件夹选择器授权音源和成品目录，无需「所有文件访问」权限。支持直接读取音源的文件提供方无需先复制整个目录；不支持时使用应用内部的临时副本。成品在校验后导出，替换已有 ISO 前还会核对写入的副本；导出失败时会尝试恢复原 ISO，并保留可续作的数据。
- 可用系统选择器打开或保存 JSON 方案、导出单次任务的完整日志。支持五种界面语言和明暗主题。制作进度可显示在通知栏；Android 16 及以上在系统支持并允许通知时可使用 Live Updates。拒绝通知权限不影响应用内进度。
- 可续作或重新制作，也可从「更多设置」删除未完成的进度与应用内部缓存；不会删除已授权的目录或已导出的 ISO。

**Windows 版变化**

- 标准发布格式从 ZIP 改为可直接运行的单个 EXE，仍分别提供 x64 和 Windows on ARM 版本。新版新增可滚动、可调整大小的「关于」窗口，从标题栏打开即可查看作者、版本、项目主页及随包许可证。
- 提示、确认和任务恢复对话框改用与主窗口一致的样式。失败与主动停止会显示不同的提示；发生失败时，保留或删除进度的对话框可显示具体原因。
- 选择 LPCM 时，位深下拉列表只提供 16 位和 24 位；需要 20 位输出请选 MLP。关闭导航菜单会隐藏菜单专用设置，菜单字体的完整设置行仅在菜单和高级设置都开启时显示。窄窗口中的说明文字也改进了标点换行。
- ALAC 曲目经自动修复后，菜单仍按原专辑归类，并读取原目录中的封面。

**升级提示**

- 仍由一次制作操作自动完成音源检查、编码、生成 ISO 和成品验证，无需另外验证。旧的 `verify.cmd` 和开发命令行中的独立 `prepare`、`verify`、`quick-check`、`audit` 已移除（包括 `verify --iso` 单独校验指定镜像的用法）。普通 `build` 仍包含检查和验证。

### English

**New Android app**

- Install the APK on an ARM64 phone or tablet running Android 7.0 or later to create DVD-Audio ISOs on the device. It uses the same authoring workflow as Windows, with MLP / LPCM encoding, import of existing MLP files, automatic disc splitting, track menus, album indexes and covers during playback.
- Grant access to source and output folders through the system picker; all-files access is not required. The app reads sources directly when the provider supports it and otherwise uses a temporary app-private copy. It exports verified ISOs and checks the written copy before replacing an existing ISO. If export fails, it attempts to restore the old ISO and keeps the data needed to resume.
- Use the system picker to open or save JSON profiles and export the full log for a task. The app supports five interface languages and light and dark themes. Progress can appear in system notifications, including Live Updates on Android 16 or later when supported and permitted. In-app progress still works if notifications are denied.
- Resume or start over. More settings lets you discard unfinished progress and clear internal caches without deleting granted folders or exported ISOs.

**Windows changes**

- The standard release now comes as a single executable you can run directly instead of a ZIP, with separate builds for x64 and Windows on ARM as before. The new resizable, scrollable About window opens from the title bar and lists the author, version, project homepage and bundled licenses.
- Messages, confirmations and task recovery dialogs now match the main window. A failure and a user-requested stop show different messages; the dialog that asks whether to keep or discard progress can show the reason for a failure.
- Selecting LPCM now shows only 16-bit and 24-bit options in the bit-depth list; use MLP for 20-bit output. Disabling navigation menus hides menu-only settings. The full menu font rows appear only when menus and Advanced settings are both enabled. Explanatory text wraps punctuation better in narrow windows.
- Automatically repaired ALAC tracks now stay under their original albums in menus and can still use the covers from their original folders.

**Upgrade note**

- A single build still checks sources, encodes audio, creates the ISOs and verifies the output automatically. The old `verify.cmd` wrapper and standalone developer CLI commands `prepare`, `verify`, `quick-check` and `audit` have been removed, including `verify --iso` for checking one existing image. The regular `build` command still includes checks and verification.

### 日本語

**Android 版を追加**

- Android 7.0 以上の ARM64 スマートフォンやタブレットに APK をインストールし、端末上で DVD-Audio ISO を作成できます。Windows 版と共通の制作フローで、MLP / LPCM エンコード、既存 MLP の取り込み、ディスクへの自動振り分け、曲目メニュー、アルバム索引、再生中のカバー表示に対応します。
- 音源と出力先はシステムのフォルダー選択画面で許可します。「すべてのファイルへのアクセス」権限は不要です。直接読み込めない音源はアプリ内部に一時コピーします。検証済みの ISO を書き出し、書き込んだコピーを確認してから既存の ISO を置き換えます。書き出しに失敗した場合は元の ISO の復元を試み、再開に必要なデータを保持します。
- システムの選択画面から JSON プロファイルの保存・読み込みと、タスクごとの全ログの書き出しができます。5 言語とライト／ダークテーマに対応します。制作の進捗は通知に表示でき、Android 16 以上ではシステムが対応し通知が許可されていれば Live Updates を利用できます。通知を許可しなくても、アプリ内で進捗を確認できます。
- 中断した作業を再開するか、最初からやり直せます。設定メニューで未完了の進捗やアプリ内部のキャッシュを削除しても、許可済みのフォルダーや書き出し済みの ISO は削除されません。

**Windows 版の変更**

- 標準の配布形式を ZIP から、直接起動できる単一 EXE に変更しました。x64 版と Windows on ARM 版は引き続き別々に提供します。タイトルバーに新設した「情報」から、スクロールやサイズ変更が可能なウィンドウで、作者、バージョン、プロジェクトのホームページ、同梱ライセンスを確認できます。
- メッセージ、確認、タスク再開のダイアログをメインウィンドウと同じ外観にしました。失敗と利用者による中止では異なるメッセージを表示します。失敗後に進捗を保持または削除するダイアログでは、失敗の原因を確認できます。
- LPCM を選ぶと、ビット深度の選択欄には 16 ビットと 24 ビットのみが表示されます。20 ビットには MLP を使用してください。ナビゲーションメニューを無効にすると専用設定は非表示になります。メニューフォントの設定欄は、メニューと詳細設定の両方が有効な場合にだけ表示されます。横幅の狭いウィンドウでの説明文の句読点の折り返しも改善しました。
- 自動修復した ALAC の曲も、メニューでは元のアルバムに属し、元のフォルダーのカバー画像を使えるようになりました。

**アップグレード時の注意**

- これまでどおり、一度の制作操作で音源チェック、エンコード、ISO の作成、完成品の検証まで自動で行います。旧 `verify.cmd` と、開発用 CLI の単独コマンド `prepare`、`verify`、`quick-check`、`audit` は削除されました。既存の ISO を 1 枚だけ検証する `verify --iso` も対象です。通常の `build` にはチェックと検証が引き続き含まれます。

### 下载 / Download / ダウンロード

[GitHub Releases v1.2](https://github.com/Yuzuriha03/DVD-Audio-Maker/releases/tag/v1.2)

- Windows x64: `DVD-Audio-Maker-v1.2-win-x64.exe`
- Windows ARM64 / WoA: `DVD-Audio-Maker-v1.2-win-arm64.exe`
- Android ARM64: `DVD-Audio-Maker-v1.2-android-arm64.apk`

## v1.1

### 中文

- 新增繁体中文与韩语界面，支持系统语言检测与命令行语言选择。
- DVD-Audio 菜单文案与字形按语言本地化，默认使用简体中文、繁体中文、日文、韩文对应字形；用户路径、曲名与专辑名中的 Unicode 字符完整保留。
- 菜单字体集合做了无损优化：保留全部字符、四种地区字形、轮廓与排版，文件更小但显示效果不变。
- 改进 MLP 无损编码的兼容性与稳定性：修复部分第三方 MLP 文件被误判为不连续的问题，并使编码结果更接近历史版本的音质表现。
- 修复多页菜单在部分 DVD-Audio 项目中的生成问题。
- 菜单子画面与导航功能已完整内置，发布包保持 GUI-only 单文件形式，无需安装额外菜单组件。
- 新增 Windows ARM64（WOA）原生版本：x64 与 ARM64 均提供单 EXE、静态 CRT，无需另外安装运行库。

### English

- Added Traditional Chinese and Korean UI, with system-language detection and command-line language selection.
- DVD-Audio menu labels and glyphs are localized per language, defaulting to the appropriate Simplified Chinese, Traditional Chinese, Japanese or Korean regional glyphs; Unicode paths, track titles and album names are fully preserved.
- The menu font collection is now losslessly optimized: all characters, four regional glyph sets, outlines and layout are retained, with a smaller package and unchanged rendering.
- Improved MLP lossless encoding compatibility and stability: fixed cases where some third-party MLP files were wrongly rejected as discontinuous, and brought encoded results closer to historical quality.
- Fixed multi-page menu generation for some DVD-Audio projects.
- Menu subpictures and navigation are now fully built in; the release remains a GUI-only single-file package with no extra menu components to install.
- Added a native Windows on ARM64 (WOA) build: x64 and ARM64 both ship as single EXEs with the static CRT and need no additional runtime installation.

### 日本語

- 繁体字中国語と韓国語の UI を追加しました。システム言語の自動検出とコマンドラインでの言語選択に対応します。
- DVD-Audio メニューの文言と字形を言語ごとにローカライズし、簡体字中国語・繁体字中国語・日本語・韓国語の地域字形を既定で使用します。ユーザーのパス、曲名、アルバム名の Unicode 文字はそのまま保持されます。
- メニュー用フォントコレクションを可逆的に最適化しました。すべての文字、4 地域の字形、輪郭、レイアウトを保持したまま、ファイルサイズを削減し、表示は変わりません。
- MLP 可逆圧縮の互換性と安定性を改善しました。一部のサードパーティ製 MLP ファイルが不連続と誤判定される問題を修正し、従来の音質に近づけました。
- 一部の DVD-Audio プロジェクトで複数ページメニューが生成できない問題を修正しました。
- メニューのサブピクチャとナビゲーションを完全に内蔵しました。配布パッケージは引き続き GUI のみの単一ファイル形式で、追加のメニューコンポーネントは不要です。
- Windows on ARM64（WOA）ネイティブ版を追加しました。x64 と ARM64 の両方が単一 EXE・静的 CRT で、追加のランタイムインストールは不要です。
