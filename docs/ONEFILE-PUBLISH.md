# Windows 单 EXE 发布

Windows 标准发布资产为两个单文件 EXE：`DVD-Audio-Maker-<版本>-win-x64.exe`（Intel/AMD）与 `DVD-Audio-Maker-<版本>-win-arm64.exe`（Windows on ARM）。`dvda-toolchain package --single-exe` 直接产出可上传的 EXE；不生成、不手工打包、也不上传 ZIP。输出目录中的 `MANIFEST.txt` 与 `release-build.json` 是开发核对记录，不作为发布资产。

## GitHub Actions 自动发布（默认发布流程）

项目默认通过 GitHub Actions 的 `Release` 工作流发布 Windows x64、Windows ARM64 和 Android ARM64 三个平台。

1. 更新 `apps/android/pubspec.yaml` 中的版本（如 `1.3.3+7`）。这是 Android 与 Windows 开发构建读取的唯一版本来源。同步 `rust/crates/dvda-desktop/ui/app.slint` 中的 `version` 属性默认预览值（如 `v1.3.3`），并在 `UPDATELOG.md` 顶部标题下新增 `## vX.Y.Z (YYYY-MM-DD)` 段落，包含 `中文`、`English`、`日本語` 三节，保留历史段落。
2. 推送到 `main`，确认受影响的平台（`win-x64`、`win-arm64`、`android-arm64`）均通过 **CI Build & Check**。版本更新同时涉及 Android 和 Windows 时，三平台均须通过。 [ci-build.yml](../.github/workflows/ci-build.yml)
3. 推荐对通过 CI 的 `main` 提交使用 **`workflow_dispatch`（由工作流自动创建标签）** 触发 `Release`。

   ```powershell
   gh workflow run release.yml --ref main -f version=v1.3.3 -f draft=false
   ```

   也可在 GitHub Actions 页面选择 `Release` 工作流并在 `main` 上手动运行。`draft` 默认为 `true`，用于生成草稿 Release 供发版前验收。设置 `draft=false` 会直接公开发布。

   三个平台的发布资产全部通过构建、校验和签名流程后，`publish-release` 才会执行 `gh release create "$RELEASE_VERSION" --target "$GITHUB_SHA"`。Git 标签在发布时与 Release 一并原子创建，构建失败不会留下悬空标签。

   也支持推送 `v*` 标签触发发布。可用 `git tag vX.Y.Z && git push origin vX.Y.Z` 创建并推送标签。若标签已在本地创建，直接运行 `git push origin vX.Y.Z` 即可。首次发布该版本时，工作流会创建公开的 GitHub Release。若同版本草稿已存在，标签触发的运行会更新草稿的资产与说明，验收后需在 GitHub Releases 中手动发布。 [release.yml](../.github/workflows/release.yml)

### Release 工作流的自动构建、校验与发布

- 从隐藏的 `prebuilt-deps` 草稿 Release 下载预编译静态 FFmpeg、`menu-assets.zip` 和 `DvdaNotoCJK-Regular.ttc`。解压前按固定的 SHA-256 校验值验证各归档，打包前按固定的 SHA-256 校验值验证字体，任一校验失败都会中止构建。解压后还按 `build-manifest.json` 核对 Windows `.lib` 的字节数和 SHA-256。
- 用 `build-rust-author.py`、`dvda-toolchain package --single-exe` 和 `test-rust-package.py` 构建并校验 Windows x64 与 Windows ARM64 单 EXE。
- Flutter/Gradle 构建未签名的 Android ARM64 Release APK（内置已校验的菜单字体，并用 `zipalign -c -P 16 4` 验证对齐），执行期间不接触签名密钥库或签名 secrets。随后的独立签名步骤（`ci-build.yml` 与 `release.yml` 中的 `sign-android-release`）使用 `apksigner` 结合 `DVDA_KEYSTORE_*` 完成签名并用 `apksigner verify` 与 `zipalign` 验签；`ci-build.yml` 会在推送 `main` 和手动触发时直接产出正式签名的可安装 CI APK（无密钥 secrets 时回退为临时调试签名），`release.yml` 在复用 CI 产物时先通过证书 SHA-256 校验与正式密钥匹配后再直接沿用。仓库的 **Settings → Secrets and variables → Actions** 中配置 `DVDA_KEYSTORE_BASE64`、`DVDA_KEYSTORE_PASSWORD`、`DVDA_KEY_ALIAS` 和可选的 `DVDA_KEY_PASSWORD`。
- 校验推送的标签解析到 `GITHUB_SHA`，并拒绝用草稿运行覆盖已公开发布的 Release。发布任务从 `UPDATELOG.md` 提取对应版本的中文、English、日本語更新说明并附加三平台 SHA-256 校验表，将 `DVD-Audio-Maker-vX.Y.Z-win-x64.exe`、`DVD-Audio-Maker-vX.Y.Z-win-arm64.exe` 和 `DVD-Audio-Maker-vX.Y.Z-android-arm64.apk` 一并上传至 GitHub Releases。

### 维护预编译依赖

手动运行 `Build Prebuilt Native Deps` 可重新构建 Windows x64、Windows ARM64 和 Android ARM64 的裁剪版静态 FFmpeg + soxr 归档并上传到隐藏的 `prebuilt-deps` 草稿 Release。菜单素材和字体也存放在该草稿中。每次刷新 `prebuilt-deps` 资产时，必须同步更新 `ci-build.yml` 和 `release.yml` 中对应的固定 `*_SHA256` 常量。 [build-deps.yml](../.github/workflows/build-deps.yml)

## 本地离线打包（备用）

以下是 Windows 单 EXE 的本地离线构建与验收步骤。

### 组件布局

必要的 C ABI DLL、共享 FFmpeg 库、制盘组件、菜单素材和一份中日韩字体集合内嵌到 Rust EXE。许可证、FFmpeg/libsoxr、第三方与图像/菜单声明也内嵌到 GUI「关于」窗口；仓库内同时保留文本。打包器在平铺运行目录时比较同名组件的内容；相同文件只保留一份，内容不同则报错，不能按文件名盲目删除。

打包前核对媒体、图像、author 的构建记录、实际文件集合、大小/SHA-256、目标架构 PE、普通/延迟导入及共享 FFmpeg profile。原始四份 OTF 可以直接合并为共享 TTC；已有 TTC 也须通过 SC/JP/KR/TC 顺序、名称、覆盖和表校验。可变字体源须先实例化为 400 字重的静态 Regular，不能只改文件名把默认 Thin 当作 Regular。候选目录与单 EXE 全部完成后事务提交，失败保留上一份发布。

启动时把组件释放到 `%TEMP%/DVD-Audio-Maker-tasks/task-*/runtime/` 中的独立任务目录，不再保留共享运行库缓存。逐个核对文件大小和完整 SHA-256；退出清理助手等待主进程释放 DLL 后删除该目录，异常残留在下次启动回收。归档路径拒绝越界，释放目录拒绝重解析点。新版 `DVDRUN02` 归档按文件使用 XZ 压缩（preset 6、CRC64），解码器静态编入 x64 和 WoA 单 EXE，不依赖外部解压程序或 DLL。旧版 `DVDRUN01` 归档使用 Windows Cabinet 的 XPRESS Huffman；开发校验脚本同时支持两种格式。

制盘和 ISO writer 静态编入 GUI，通过 Rust 进程内接口调用；独立开发 author EXE 不进入内嵌运行时。媒体解码、转换、MLP 编码和图像处理通过 Rust 接口与第三方库完成。单 EXE 是交付形式，运行时释放所需第三方库、字体和菜单素材。

### 构建

无参数运行 `tools\win-build\build-all.cmd` 可直接完成当前版本的 Windows GUI-only 打包：脚本读取 `apps/android/pubspec.yaml` 的版本，先构建 x64 工具链，再依次生成 x64 与 ARM64 单 EXE 到 `build/gui-only-release/<架构>`。可用 `DVDA_PACKAGE_VERSION` 覆盖版本；带参数时仍按原有方式透传自定义 `package` 参数。脚本不替代下面的结构与实机验收。

先构建 x64 工具链（x64 与 WoA 共用同一个 x64 构建工具）。使用项目的 MSVC 包装脚本，保证在干净 shell 中可用：

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\win-build\cargo-msvc.ps1 build --manifest-path rust\Cargo.toml --target x86_64-pc-windows-msvc --release --offline -p dvda-toolchain
```

该包装脚本初始化 MSVC 环境并默认设置 `DVDA_FFMPEG_PREFIX=build\msvc-native\ffmpeg-static\install`（需先准备 Native inputs）。打包用的 `dvda-toolchain.exe` 自行初始化 MSVC 环境并记录已校验的 prefix，可在干净 shell 直接运行，但要求 Rust/Cargo 与 Python 在 PATH。

x64：

```powershell
rust/target/x86_64-pc-windows-msvc/release/dvda-toolchain.exe package --repo . --output <输出目录> --version <版本> --target x86_64-pc-windows-msvc --media-runtime build/msvc-native/ffmpeg-static/install --image-author build/gui-only-author-v1.1/x64 --prebuilt build/gui-only-author-v1.1/x64 --source build/gui-only-author-v1.1/x64/data --single-exe
```

WoA（ARM64，使用同一个 x64 工具）：

```powershell
rust/target/x86_64-pc-windows-msvc/release/dvda-toolchain.exe package --repo . --output <输出目录> --version <版本> --target aarch64-pc-windows-msvc --media-runtime build/msvc-native/ffmpeg-arm64/install --image-author build/gui-only-author-v1.2/arm64 --prebuilt build/gui-only-author-v1.2/arm64 --source build/gui-only-author-v1.2/arm64/data --single-exe
```

- `--source` 必须指向包含 `menu/` 的 data 目录；`--prebuilt` 必须指向包含 `fonts/` 的架构目录；x64 与 WoA 的 target、构建目录和输出目录必须一一对应，禁止混用。
- 官方 static 媒体运行时不需要 `--ffmpeg-prefix`；使用 shared/legacy 媒体运行时必须显式追加 `--ffmpeg-prefix <已验证的 shared FFmpeg 前缀>`（static 运行时会拒绝与之不同的 prefix）。
- 两个架构都必须使用 `--single-exe`；不要手工复制 EXE、不要手工 `Compress-Archive`，也不要另写打包流程。
- 本地 Android 打包入口为 `powershell -ExecutionPolicy Bypass -File tools/android/build-flutter.ps1`，不进入 Windows 打包流程。

### 验证

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/win-build/test-rust-workflow.ps1 -OtherVolume D:\
python -X utf8 tools/win-build/test-rust-gui.py --exe <输出目录>/DVD-Audio-Maker-<版本>-win-x64.exe
python -X utf8 tools/win-build/test-rust-onefile.py --exe <输出目录>/DVD-Audio-Maker-<版本>-win-x64.exe
powershell -NoProfile -ExecutionPolicy Bypass -File tools/win-build/test-app-icon.ps1 -Executable <输出目录>/DVD-Audio-Maker-<版本>-win-x64.exe
python -X utf8 tools/win-build/test-rust-package.py <x64输出目录> <WoA输出目录> --output build/package-validation.json
```

第一个脚本指定冻结基准使用的原生库，并启用全部集成测试。GUI 脚本用隔离配置检查三语言、保存与恢复、非法输入、滚动和文件对话框。单文件脚本只复制 EXE，移除开发组件环境覆盖，生成测试音频与封面，通过实际 GUI 完成 MLP/LPCM 制作与成品验证，再损坏缓存 DLL 验证自动修复。图标脚本直接核对 EXE 内嵌图标与 `assets/dvd-audio-maker.ico` 的逐帧一致性；ICO 由唯一母版 `assets/dvd-audio-maker.png` 生成。发布包校验脚本读取每个单 EXE 输出目录中的 `release-build.json` 与 `MANIFEST.txt`，核对 `single_exe=true`、EXE SHA-256、PE 架构、记录输入（`--source`、`--prebuilt`、FFmpeg prefix 等）以及 `DVDRUN01` 或 `DVDRUN02` 内嵌资源哈希；必须指向真实输出目录，它不启动制盘、不删除文件。旧归档校验需要 Windows Cabinet API，新归档校验使用 Python 标准库 `lzma`。

`-OtherVolume` 指向另一可写卷，仅创建并清理测试自己的临时子目录；没有第二个卷时省略该参数会明确跳过跨卷替换专项，其余集成测试照常执行。

### 手动发布前的验收

1. x64 EXE、WoA EXE 与 Android APK 三个产物全部构建完成，并分别计算 SHA-256。
2. 保留上一份 release log（`UPDATELOG.md` 的历史段落）与既有 Release 说明，再追加本版本与三平台 SHA-256；重新打包时必须更新对应 SHA-256，不得用半成品覆盖已发布资产。
3. 三平台产物与 SHA-256 全部就绪后再手动上传到 GitHub Releases。推送版本标签仍会触发自动发布。Windows Release 只上传两个单 EXE（x64 与 WoA），不上传 ZIP；Android 只上传 APK。

发布产物只留在 Git 忽略目录中；上传 GitHub Release 是单独的发布操作。工具链的旧 ZIP 模式仅用于历史核对，不进入当前发布流程。
