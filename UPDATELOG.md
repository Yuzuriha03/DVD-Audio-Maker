# Update log

## v1.3.4 (2026-12-20)

### 中文

v1.3.4 聚焦运行性能、启动速度、自动更新可靠性与安全性加固：MLP 无损编码引入 AVX2 / NEON 向量化加速，菜单生成与成品验证显著减少重复计算和磁盘 I/O，自动更新升级为三级回退机制，同时清理了多余的 SHA-256 校验与非必要 `unsafe` 代码，并改善了 Windows 按钮文字渲染。

**MLP 编码与音频打包**

- 为 MLP 编码引擎引入比特精确的 AVX2（x86_64）与 NEON（ARM64 / Android / Windows on ARM）SIMD 加速，并新增零克隆脉冲自相关缓存与 `state_fit` 基矩阵优化，在保持 100% 比特精确无损输出的前提下大幅缩短高采样率与多声道音轨的编码耗时。
- 为全部 18 种位深与声道组合实现专用批量 LPCM 打包，并优化 MLP 探测流式跳过逻辑。

**菜单生成与成品验证**

- 批量化 LPCM 扇区验证，新增原始字节比对与零拷贝 MLP 接入单元验证，显著降低大型镜像校验开销。
- 合并复用重复的菜单静帧与背景 MPEG-2 编码；菜单验证改用栈上定长色表并直接流式校验 ISO 页面区间。

**启动速度、I/O 与校验去重**

- Windows 桌面端改为后台异步初始化内嵌运行时组件，加快主窗口启动响应；Android 端延迟至首帧渲染后再异步校验安装菜单字体，并按文件角色过滤 SAF 镜像扫描。
- 清理编码签名、断点恢复签名、小文件头尾采样、Windows 运行时热缓存复用及打包流程中的多余重复 SHA-256 计算；同时完整保留自动更新下载、Android SAF 写后回读及运行时防篡改校验。

**内存安全与稳定性**

- 全面清理非必要 `unsafe` 代码、废弃 C ABI 导出及冗余 Win32 声明，并按目标平台收紧 `unsafe_code` 编译期约束。
- 加固 Windows 内嵌运行时冷启动与修复路径的持锁逐字节校验及只读属性恢复，防范并发替换风险。
- 修复并行菜单构建时临时 XML 文件路径冲突问题。

**自动更新与界面细节**

- Windows 与 Android 端的自动更新检查和安装包下载均改为优先直连 GitHub，不可达时按顺序自动回退至镜像代理与备用更新服务，各层均保留严格 URL 白名单与 SHA-256 校验；Android 端候选地址列表由共享 Rust 核心通过 FRB 统一生成。
- 修复 Windows 桌面端主按钮文字发糊的问题，将主按钮字重调整为常规（400），避免微软雅黑在「下载」等汉字上出现笔画粘连。

**升级提示**

Windows 版与 Android 版均可从 v1.3.3 直接覆盖升级，Android 版沿用相同正式签名密钥，原有设置、方案和未完成进度均会保留。

### English

v1.3.4 focuses on encoding and verification performance, faster startup, auto-update resilience, and memory-safety hardening. The MLP lossless encoder gains AVX2 and NEON SIMD acceleration, menu authoring and disc verification eliminate redundant work and I/O, auto-updates gain a three-tier fallback chain, duplicate SHA-256 hashes and unnecessary `unsafe` code have been removed, and Windows button typography is cleaner.

**MLP encoding and audio packing**

- Added bit-exact AVX2 (x86_64) and NEON (ARM64 / Android / Windows on ARM) SIMD acceleration to the MLP encoder, along with a zero-clone impulse autocorrelation cache and `state_fit` base-matrix hoisting. High-rate and multichannel tracks encode noticeably faster while preserving bit-exact lossless output.
- Specialized batched LPCM packing across all 18 bit-depth and channel combinations, and optimized streaming skip paths in MLP probing.

**Menu generation and disc verification**

- Batched LPCM sector verification and added raw byte comparison and zero-copy MLP access-unit verification to cut overhead when checking large disc images.
- Deduplicated repeated menu still-picture and background MPEG-2 encodes; menu verification now uses a bounded stack palette and streams ISO page ranges directly.

**Startup speed, I/O, and hash deduplication**

- Deferred Windows embedded runtime initialization to a background thread for faster window startup; on Android, deferred menu font verification/installation until after the first frame and filtered SAF mirror scans by file role.
- Removed redundant duplicate SHA-256 computations across encoding signatures, resume signatures, small-file identity sampling, warm Windows runtime reuse, and release packaging while keeping all update, Android SAF read-back, and runtime tamper checks intact.

**Memory safety and reliability**

- Removed unnecessary `unsafe` code, dead C ABI exports, and unused Win32 declarations, and tightened target-specific `unsafe_code` lints.
- Hardened Windows embedded runtime cold/repair extraction with locked byte-for-byte verification and read-only attribute restoration.
- Isolated temporary XML paths during parallel menu builds to avoid filename collisions.

**Auto-update and UI polish**

- Updated Windows and Android auto-update checks and package downloads to prefer direct GitHub connections and automatically fall back through proxy mirrors and a backup update endpoint when unreachable, keeping strict URL allowlists and SHA-256 verification on every tier; Android candidate URL lists are now generated centrally by the shared Rust core via FRB.
- Switched Windows primary button labels to regular font weight (400) so CJK glyphs such as 「下载」 no longer merge strokes under Microsoft YaHei.

**Updating**

Install directly over v1.3.3 on both Windows and Android to keep existing settings, profiles, and unfinished progress. The Android APK uses the same release signing key.

### 日本語

v1.3.4 は処理性能・起動速度・自動更新の信頼性・安全性の強化に焦点を当てたアップデートです。MLP ロスレスエンコーダーに AVX2 / NEON の SIMD 高速化を導入し、メニュー生成やディスク検証の重複処理と I/O を削減しました。自動更新は 3 段階フォールバックに対応し、不要な SHA-256 計算や `unsafe` コードを整理したほか、Windows 版ボタン文字の視認性も改善しています。

**MLP エンコードと音声パッキング**

- MLP エンコーダーにビット完全一致の AVX2（x86_64）・NEON（ARM64 / Android / Windows on ARM）SIMD 最適化を追加し、ゼロクローンのインパルス自己相関キャッシュおよび `state_fit` 基底行列最適化を実装しました。100% ビット完全一致のロスレス出力を保ったまま、高サンプリングレート・マルチチャンネル音源のエンコード時間を大幅に短縮しています。
- 全 18 通りのビット深度・チャンネル構成向けに一括 LPCM パッキングを専用化し、MLP 判定のストリーミングスキップ処理を最適化しました。

**メニュー生成と完成品検証**

- LPCM セクター検証を一括化し、生バイト比較およびゼロコピーの MLP アクセスユニット検証を追加して大規模 ISO の検証負荷を軽減しました。
- 重複するメニュー静止画・背景 MPEG-2 エンコードを再利用するように統合し、メニュー検証ではスタック上の固定長パレットと ISO ページ範囲の直接ストリーミング検証を採用しました。

**起動速度・I/O・ハッシュ重複の削減**

- Windows 版の内蔵ランタイム初期化をバックグラウンド化して起動応答を高速化しました。Android 版ではメニューフォントの検証・配置を初回フレーム描画後へ遅延させ、SAF ミラー走査をファイル種別で絞り込んでいます。
- 自動更新・Android SAF 書き出し後の読み戻し検証・ランタイム改ざん検知はそのまま維持しつつ、エンコード署名、再開署名、小ファイル識別、Windows ランタイムのウォームヒット再利用、パッケージング処理内の重複した SHA-256 計算を削除しました。

**メモリ安全性と安定性**

- 不要な `unsafe` コード、未使用の C ABI エクスポート、冗長な Win32 宣言を整理し、対象プラットフォーム単位で `unsafe_code` の制約を強化しました。
- Windows 内蔵ランタイムのコールド展開／修復経路において、ロック保持中のバイト単位一致検証と読み取り専用属性の復元を強化しました。
- 並列メニュー構築時の一時 XML ファイルパス衝突を修正しました。

**自動更新と UI の改善**

- Windows 版・Android 版の自動更新確認とパッケージダウンロードで GitHub への直接接続を優先し、接続できない場合はプロキシミラーと予備更新サービスへ順に自動フォールバックするようにしました。すべての段階で厳格な URL 許可リストと SHA-256 検証を維持し、Android の候補 URL リストは FRB 経由で共有 Rust コアから統一生成します。
- Windows 版の主要ボタンを通常ウェイト（400）に変更し、Microsoft YaHei 環境で「下载」などの漢字の画がつぶれる現象を修正しました。

**更新方法**

Windows 版・Android 版ともに v1.3.3 から上書きで更新でき、設定・プロファイル・未完了の進捗を引き継ぎます（Android 版は同じ正式署名鍵を使用します）。

## v1.3.3 (2026-12-18)

### 中文

从 v1.3.2 升级后，制作速度与稳定性大幅提升，自动更新支持应用内直连下载与校验安装，长任务进度和日志追踪也更清晰完整。

**自动更新与安装**

- 自动检查更新与安装包下载切换至独立的更新分发服务，避免部分网络环境下 GitHub 不可达或 API 限流导致更新失败。
- Windows 版支持应用内直接下载并校验 SHA-256，校验通过后自动原地替换并重启（程序目录只读时自动保存到系统「下载」目录并可一键打开所在文件夹）。
- Android 版支持应用内后台下载 APK，完成 SHA-256 与包身份校验后自动拉起系统安装界面（不再跳转外部浏览器）；在「关于」页点击顶部版本号胶囊可直接跳转到「检查更新」并立即开始检查。

**制作性能与验证**

- 升级内置 FFmpeg 至 9.1 并启用 Windows x64 / ARM64 汇编加速，优化音频编码、封面处理、菜单生成与 ISO 写入流程，显著减少临时文件重复读写。
- 修复开启 16 位抖动后，MLP 和 LPCM 成品被误报为验证失败的问题；修复 Android SAF 环境下 ALAC 音源修复与缓存复用问题。

**任务进度与恢复**

- 重新平衡各阶段进度权重并修复进度突然跳跃的问题，写入 ISO、验证成品和清理临时文件会分别清晰显示当前步骤。
- 继续制作前会核对音源文件夹，避免切换专辑后误用上一次的未完成进度。

**日志与排错**

- 长任务完整保留从第一行开始的运行记录（不再在内存中截断），支持全文搜索、仅看问题筛选和导出完整日志。
- Windows 和 Android 的日志在窗口缩放或文字换行后仍保持自动跟随最新一行。Windows 上向上滚动可暂停跟随 10 秒，点击「回到底部」可立即恢复。

**界面、图标与日常使用**

- Windows 版主窗口采用 Mica Alt 材质，控件与运行图标实时跟随系统主题色；优化小窗口布局、键盘导航、高对比度与无障碍支持，程序目录只读时也能正常保存设置和日志。
- Android 版按官方 Material 3 Expressive 规范重构界面与配色体系：Android 14+ 直接读取系统动态配色角色并与系统应用保持一致，优化卡片表面层级与组件语义色，升级 64dp 底部导航栏、浮动工具栏、波浪形进度条、双图标开关、无刻度滑块与弹簧交互动效，并完善窄屏与折叠屏适配。
- Android 版应用图标统一为 Google 最新四色渐变白底家族风格（保留 Android 13+ 单色主题图标）；后台制作支持前台服务与通知栏进度展示，并修复 WSA 冷启动黑块问题。

**升级提示**

Windows 版与 Android 版均可从 v1.3.2 直接覆盖升级，Android 版沿用相同正式签名密钥，原有设置、方案和未完成进度均会保留。

### English

Upgrading from v1.3.2 brings faster and more reliable disc creation, direct in-app verified updates on both Windows and Android, clearer stage-by-stage progress, and full-history task logs.

**Automatic updates**

- Switched update checks and package downloads to a dedicated update distribution endpoint to avoid GitHub connectivity issues and API rate limits.
- On Windows, the app now downloads updates in-app with progress, verifies SHA-256 integrity, and replaces itself and restarts automatically (falling back to the Downloads folder with an Open Folder prompt when the app directory is read-only).
- On Android, updates now download in the background inside the app, verify SHA-256 and package identity, and launch the system package installer automatically instead of opening an external browser; tapping the version badge on the About page scrolls directly to **Check for updates** and starts checking immediately.

**Disc creation and verification**

- Upgraded bundled FFmpeg to 9.1 with Windows x64/ARM64 assembly optimizations, accelerated audio encoding, cover rendering, and menu generation, and reduced repeated disk I/O when writing ISOs.
- Fixed false verification failures on 16-bit MLP and LPCM output when dithering is enabled, and improved Android SAF ALAC repair and cache reuse.

**Progress and recovery**

- Rebalanced progress stage weights and fixed sudden progress jumps. Writing ISOs, verifying output, and cleaning temporary files are now shown as distinct steps.
- Before resuming an interrupted build, the app verifies that the saved workspace matches the selected source folder.

**Logs and troubleshooting**

- Long jobs keep every log line from the beginning without in-memory truncation. Search the full history, filter for warnings/errors, or export the complete log.
- Windows and Android keep following new log entries across window resizes and text wrapping. On Windows, scrolling up pauses auto-scroll for 10 seconds; select **Jump to bottom** to resume immediately.

**Interface, icon, and everyday use**

- On Windows, the main window uses the Mica Alt backdrop and live system accent coloring across controls and the app icon, with improved small-window layouts, keyboard navigation, accessibility, and read-only folder settings/log persistence.
- On Android, the interface and color system are aligned with official Material 3 Expressive guidelines: Android 14+ reads system dynamic color roles directly to stay consistent with first-party Google apps, with refined card surface hierarchy and semantic component colors, 64dp flexible navigation bar and floating toolbar, wavy progress indicators, dual-icon switches, tickless sliders, spring transitions, and polished narrow/foldable layouts.
- On Android, the app icon adopts the unified Google four-color gradient white-background family style (while keeping the Android 13+ monochrome themed layer), background builds report progress via a foreground service notification, and cold-start black regions on WSA are fixed.

**Updating**

Install directly over v1.3.2 on both Windows and Android to keep existing settings, profiles, and unfinished progress. The Android APK uses the same release signing key.

### 日本語

v1.3.2 からのアップデートでは、ディスク作成の高速化と安定性向上に加え、アプリ内での検証付き自動更新、わかりやすい進捗表示、先頭から末尾まで残る完全なログ履歴に対応しました。

**自動アップデート**

- 更新確認とパッケージのダウンロード先を専用のアップデート配信サービスへ切り替え、GitHub 接続不良や API 回数制限による更新失敗を回避しました。
- Windows 版はアプリ内で進捗表示付きダウンロードと SHA-256 検証を行い、自動で置き換えて再起動します（フォルダーが読み取り専用の場合は「ダウンロード」フォルダーへ保存し、フォルダーを開く案内を表示します）。
- Android 版は外部ブラウザーを開かず、アプリ内で APK をバックグラウンドダウンロードし、SHA-256 とパッケージ署名の整合性を確認したうえでシステムインストーラーを自動起動します。「このアプリについて」画面の上部バージョンバッジをタップすると「アップデートを確認」へ自動スクロールして即座に確認を開始します。

**ディスク作成と検証**

- 同梱の FFmpeg を 9.1 に更新し、Windows x64 / ARM64 のアセンブリ最適化を有効化しました。音声エンコード、ジャケット処理、メニュー生成および ISO 書き出し時の重複した読み書きを削減しています。
- ディザ有効時の 16 ビット MLP / LPCM 出力で検証エラーが誤検出される問題を修正し、Android SAF 環境での ALAC 修復とキャッシュ再利用も改善しました。

**進捗と再開**

- 各工程の進捗配分を見直し、進捗率が急に跳ぶ問題を修正しました。ISO の書き込み、検証、一時ファイルの整理を明確に分けて表示します。
- 中断した制作を再開する前に音源フォルダーを照合し、別アルバムの進捗を誤って引き継がないようにしました。

**ログとトラブルシューティング**

- 長時間の処理でも先頭行から末尾までログを省略せずに保持し、全文検索・警告／エラーの絞り込み・ログ全体の書き出しができます。
- 画面サイズ変更や行の折り返し後も最新行を自動追従します。Windows 版では上にスクロールすると 10 秒間追従を一時停止し、「末尾に移動」で即座に再開できます。

**画面・アイコンと操作性**

- Windows 版はメインウィンドウに Mica Alt マテリアルを採用し、コントロールや実行中アイコンがシステムのアクセントカラーに連動します。小ウィンドウ表示、キーボード操作、アクセシビリティ、読み取り専用フォルダーでの設定・ログ保存も改善しました。
- Android 版は公式 Material 3 Expressive ガイドラインに沿って UI と配色体系を刷新しました。Android 14 以降ではシステムのダイナミックカラーロールを直接読み込んでシステムアプリと統一感を保ち、カード階層やコンポーネント配色、64dp ナビゲーションバー／フローティングツールバー、波形プログレスバー、デュアルアイコンスイッチ、目盛りなしスライダー、スプリングアニメーション、狭画面・折りたたみ端末レイアウトを磨き上げています。
- Android 版のアプリアイコンを Google 最新の 4 色グラデーション白背景ファミリースタイルへ統一しました（Android 13 以降のモノクロテーマアイコンにも対応）。バックグラウンド制作時の通知進捗表示に対応し、WSA コールドスタート時の黒画面も修正しています。

**更新方法**

Windows 版・Android 版ともに v1.3.2 から上書きで更新でき、設定・プロファイル・未完了の進捗を引き継ぎます（Android 版は同じ正式署名鍵を使用します）。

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
