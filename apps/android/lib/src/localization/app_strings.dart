/// One of the five UI languages preserved from the classic Android app.
class AppLanguage {
  const AppLanguage(this.code, this.label);

  final String code;
  final String label;

  static const List<AppLanguage> values = <AppLanguage>[
    AppLanguage('zh-CN', '简体中文'),
    AppLanguage('zh-TW', '繁體中文'),
    AppLanguage('en', 'English'),
    AppLanguage('ja', '日本語'),
    AppLanguage('ko', '한국어'),
  ];

  static AppLanguage fromCode(String? code) {
    for (final language in values) {
      if (language.code == code) {
        return language;
      }
    }
    return values.first;
  }
}

/// UI copy for the five supported languages.
///
/// Missing entries fall back to English so a partially translated map never
/// renders a raw key.
class AppStrings {
  const AppStrings._(this._values);

  final Map<String, String> _values;

  static const AppStrings english = AppStrings._(<String, String>{
    'appTitle': 'DVD-Audio Maker',
    'appTagline': 'Author DVD-Audio discs on your phone',
    'tabSetup': 'Setup',
    'tabAudio': 'Audio',
    'tabMenu': 'Menu',
    'tabTask': 'Task management',
    'setupSubtitle': 'Sources, output and disc options',
    'audioSubtitle': 'MLP / LPCM encoding and sampling',
    'menuSubtitle': 'Track menu, cover art and video standard',
    'taskSubtitle': 'Progress, logs and disc verification',
    'language': 'Language',
    'openProfile': 'Open profile',
    'saveProfile': 'Save profile',
    'storageAccess': 'Storage access',
    'discardProgress': 'Discard progress',
    'sectionStorage': 'Disc and folders',
    'sectionAdvanced': 'Advanced',
    'sectionEncoding': 'Encoding',
    'sectionDiscMenu': 'Menu and video',
    'sectionStatus': 'Task status',
    'sectionLog': 'Log',
    'sectionActions': 'Actions',
    'sourceDir': 'Source folder',
    'finalDir': 'Output folder',
    'discTitle': 'Disc title',
    'discCapacity': 'Disc capacity',
    'capacityDvd5': 'DVD5 (4.7 GB)',
    'capacityDvd9': 'DVD9 (8.5 GB)',
    'capacityCustom': 'Custom size',
    'customBytes': 'Custom size (bytes)',
    'capacitySummary': 'Capacity {size}',
    'showAdvanced': 'Show advanced settings',
    'moreSettings': 'More settings',
    'authorCredits': 'About',
    'authorRole': 'Independent developer · project maintainer',
    'authorBio': 'Creator of DVD-Audio Maker. Maintains the Rust core plus the Windows and Android clients.',
    'projectHome': 'Project home',
    'flutterLicenses': 'View Flutter package licenses',
    'ffmpegLicenses': 'FFmpeg license',
    'bundledLicenses': 'Bundled license files',
    'appInfo': 'App information',
    'updateCheck': 'Check for updates',
    'updateChecking': 'Checking for updates…',
    'updateAvailable': 'Version {version} is available',
    'updateUpToDate': 'You are up to date ({version})',
    'updateCheckFailed':
        'The update check failed (invalid response or error). Try again later.',
    'updateCurrentVersion': 'Current version: {version}',
    'updateDownload': 'Download',
    'updateNetworkFailed': 'Network unavailable or the request timed out. Check the connection and try again.',
    'updateClose': 'OK',
    'updateNotificationTitle': 'Update available',
    'updateNotificationText':
        'Version {version} is available. Tap to download.',
    'updateDownloading': 'Downloading update {version}…',
    'updateVerifying': 'Verifying {version}…',
    'updateReadyTitle': 'Update ready to install',
    'updateReadyText': 'Version {version} is ready. Tap to install.',
    'updateInstall': 'Install',
    'updatePermissionRequired':
        'Allow installing apps from this source, then tap Install.',
    'updateDownloadFailed': 'Update download failed. Please try again.',
    'updateRetry': 'Retry',
    'advancedSettingsHint': 'Controls disc grouping, image prefix, menu fonts and other advanced options.',
    'advancedHint': 'These settings are enough for a first disc. Enable “Show advanced settings” above for work paths, menu fonts and other advanced options.',
    'mlpNote': 'MLP lossless compression suits most DVD-Audio projects. Sample rate and bit depth follow the selected settings.',
    'lpcmNote': 'LPCM is faster but uncompressed and uses more space. Check the disc capacity.',
    'isoPrefix': 'Image filename prefix',
    'groupTrackLimit': 'Max tracks per group',
    'titleMode': 'Title grouping',
    'titleModeHelp': 'album, one, or a positive integer',
    'albumLimit': 'Album limit (0 = unlimited)',
    'keepTmp': 'Keep temporary files',
    'resumeHint': 'Interrupted builds can be resumed; you will be asked when a build starts.',
    'browse': 'Browse',
    'audioMode': 'Encoding mode',
    'modeMlp': 'MLP',
    'modeLpcm': 'LPCM',
    'modeExternal': 'Import MLP',
    'externalDir': 'MLP folder',
    'externalDirHelp': 'Choose the folder containing the MLP files to import.',
    'sampleRate': 'Sample rate',
    'bits': 'Bit depth',
    'dither16': '16-bit output dither',
    'ditherHint': 'Recommended when outputting 16-bit audio.',
    'makeMenu': 'Create navigation menus (album index + track pages)',
    'menuStills': 'Show album cover during playback',
    'menuHint': 'Off plays directly without menus. On creates track pages and adds a first-level album index when the album-page threshold is reached.',
    'stillsHint':
        'Only adds playback stills; it does not control menu backgrounds.',
    'tracksPerPage': 'Tracks per page (track menu)',
    'coverDim': 'Menu background cover dimming',
    'norm': 'Menu video standard',
    'normPal': 'PAL',
    'normSecam': 'SECAM',
    'normNtsc': 'NTSC',
    'fontSc': 'Chinese menu font',
    'fontJp': 'Japanese menu font',
    'fontKr': 'Korean menu font',
    'fontHelp': 'Leave blank to use the system font.',
    'actionBuild': 'Start build',
    'actionCancel': 'Stop task',
    'actionOpenOutput': 'Show in folder',
    'actionDiscard': 'Discard progress',
    'actionStatus': 'Status',
    'statusUnfinished': 'An unfinished build is present',
    'statusNoUnfinished': 'No unfinished build',
    'statusReady': 'Ready',
    'statusRunning': 'Running...',
    'statusStopping': 'Stopping...',
    'statusDone': 'Completed',
    'statusFailed': 'Failed',
    'statusCancelled': 'Cancelled',
    'statusBuildFailed': 'Production failed',
    'cancelledHint': 'You stopped this task. The unfinished progress was kept; you can delete it from the settings.',
    'retentionCancelledTitle': 'Cancelled',
    'retentionCancelledBody': "You stopped this task. Keep progress to continue next time? Deleting progress removes only this task's intermediate files, not the sources or already exported ISOs.",
    'retentionFailedTitle': 'Production failed',
    'retentionFailedBody': "Production failed: {error}. Keep progress to continue next time? Deleting progress removes only this task's intermediate files, not the sources or already exported ISOs.",
    'copyLog': 'Copy current view',
    'logSearchPlaceholder': 'Search all logs',
    'clearSearch': 'Clear search',
    'exportLog': 'Export full log...',
    'logCopied': 'Log copied',
    'logExported': 'Log exported',
    'logExportFailed': 'Could not export log',
    'onlyIssues': 'Problems only',
    'noOutput': 'The output folder does not exist yet.',
    'selectSourceRequired':
        'Select a source folder with the Android file browser first.',
    'selectFinalRequired':
        'Select an output folder with the Android file browser first.',
    'selectExternalRequired':
        'Select the MLP folder with the Android file browser first.',
    'exportFailed':
        'The disc was built, but exporting it to the selected folder failed.',
    'runningConfirm': 'A task is still running. Stop it and exit?',
    'stopAndExit': 'Stop and exit',
    'themeSystem': 'Theme: system',
    'themeLight': 'Theme: light',
    'themeDark': 'Theme: dark',
    'statistics': 'Elapsed {hours}:{minutes}:{seconds} · Notices {problems}',
    'logStarted': 'Processing: {0}',
    'logPcmStarted': 'Preparing audio: {0}',
    'logPcmProgress': 'Preparing audio: {0} ({1}%)',
    'logPcmFinished': 'Audio ready. Starting MLP encoding: {0}',
    'logEncoded': 'MLP encoding completed: {0}; {1} Hz / {2} bit / {3} channels, {4} bytes',
    'logPcmError': 'Audio conversion message: {0}; {1}',
    'progressLabel': 'Progress',
    'logLabel': 'Log',
    'logEmpty': 'No log yet.',
    'logEmptyIssues': 'Nothing needs your attention',
    'logEmptySearch': 'No matching entries',
    'diagnosticsLabel': 'Diagnostics',
    'unfinishedTitle': 'Unfinished build found',
    'unfinishedBody': 'Resume validates and reuses saved progress. Restart deletes this task intermediate files and starts over. Source audio and finished ISO files are never deleted.',
    'buildContinue': 'Resume',
    'buildRestart': 'Restart',
    'retentionTitle': 'Build unfinished',
    'retentionBody': 'Keep this progress so you can resume later? Discarding only removes this task intermediate files; source audio and finished ISO files are kept.',
    'keepProgress': 'Keep progress',
    'deleteProgress': 'Delete progress',
    'resultSuccess': 'Done',
    'resultFailure': 'Failed',
    'profileLoaded': 'Profile loaded',
    'profileSaved': 'Profile saved',
    'profileSaveFailed': 'Could not save profile',
    'profileOpenFailed': 'Could not read profile',
    'profileInvalid': 'Invalid profile JSON',
    'storageHint': 'Allow storage access in system settings.',
    'cancel': 'Cancel',
    'tasksIdleHint': 'Start the build when ready. You can stop it at any time.',
    'runningHint': 'The task runs in the background; the UI stays responsive.',
    'exportingOutput': 'Preparing to write the ISO files...',
    'exportProgress': 'Writing ISO {done}/{total}',
    'verifyIsoProgress': 'Verifying ISO {done}/{total}',
    'finalizingOutput': 'Saving the verified ISO files...',
    'cleaningWorkspace': 'Cleaning up the workspace...',
    'sourceSpaceInsufficient': 'Not enough internal storage to prepare the selected folder. Free some space and try again.',
    'cleanupFailedRetained': 'The disc was exported, but cleaning up the internal workspace failed. The workspace was kept so you can retry the cleanup.',
    'retryCleanup': 'Retry cleanup',
    'cleanupRetrying': 'Retrying the internal cleanup...',
    'cleanupInternalCaches': 'Clean internal caches / old copies...',
    'cleanupInternalCachesBody': 'Removes only rebuildable app-private data from older versions: SAF source mirrors, verification ISO mirrors and the old internal output folder. Your granted folders, exported ISOs and unfinished task workspace are kept. This does not replace the normal cleanup after a build.',
    'cleanupInternalCachesDone': 'Cleaned internal caches: {size}',
    'cleanupInternalCachesNothing': 'No internal caches to clean',
    'cleanupInternalCachesFailed': 'Could not clean the internal caches',
    'discardAndCleanup': 'Delete progress and clean up...',
    'discardAndCleanupBody': 'Deletes the unfinished task workspace and rebuildable app-private data (SAF source mirrors, verification ISO mirrors and the old internal output folder). Your granted folders and exported ISOs are kept.',
    'discardAndCleanupAction': 'Delete and clean',
    'discardAndCleanupDone': 'Progress deleted; internal cleanup freed {size}',
    'discardAndCleanupNothing':
        'Progress deleted; no internal data needed cleaning',
    'discardAndCleanupFailed':
        'Could not delete progress or clean the internal data',
    'progressPercent': '{percent}%',
    'settings': 'Settings',
    'sectionAppearance': 'Appearance',
    'themeLabel': 'Theme',
    'dynamicColor': 'Dynamic color',
    'dynamicColorHint': 'Match the app colors to your wallpaper',
    'dynamicColorUnavailable': 'Requires Android 12 or later',
    'sectionProduction': 'Production',
    'sectionProfile': 'Settings profile',
    'profileHint': 'Save every option to a JSON file, or load one',
    'sectionMaintenance': 'Storage',
    'sectionFolders': 'Folders',
    'sectionDisc': 'Disc',
    'sectionFormat': 'Output format',
    'sectionFonts': 'Menu fonts',
    'notSelected': 'Not selected',
    'choose': 'Choose',
    'clear': 'Clear',
    'readyTitle': 'Ready to build',
    'readyBody': 'Folders are set. Review the options, then start.',
    'notReadyTitle': 'A few steps left',
    'notReadyBody': 'Choose the folders below to start building.',
    'modeMlpDesc': 'Lossless compression, smaller discs',
    'modeLpcmDesc': 'Uncompressed, faster to build',
    'modeExternalDesc': 'Use MLP files you already have',
    'statElapsed': 'Elapsed',
    'statNotices': 'Notices',
    'logAll': 'All',
    'logFullscreen': 'Full screen',
    'openSettings': 'Open settings',
    'advancedHiddenHint': 'Grouping, image prefix and menu fonts are hidden. Turn on advanced settings to change them.',
    'openProject': 'Open project page',
    'copyLink': 'Copy link',
    'linkCopied': 'Link copied',
    'coverDimHint': 'Higher values darken the album cover behind the menu.',
    'decrease': 'Decrease',
    'increase': 'Increase',
    'developer': 'Developer',
    'running': 'Production in progress',
    'runningLocked': 'Settings are locked while a disc is being made.',
    'themeOptionSystem': 'System',
    'themeOptionLight': 'Light',
    'themeOptionDark': 'Dark',
    'invalidBits':
        'MLP bit depth must be 16, 20, or 24; LPCM bit depth must be 16 or 24.',
    'invalidSampleRate': 'The MLP target sample rate is invalid.',
    'initFontError': 'Cannot install the bundled menu font: {reason}',
    'initPathsError': 'Cannot access the app-private working directories',
  });

  static const AppStrings simplifiedChinese = AppStrings._(<String, String>{
    'appTitle': 'DVD-Audio Maker',
    'appTagline': '在手机上制作 DVD-Audio 光盘',
    'tabSetup': '基本设置',
    'tabAudio': '音频编码',
    'tabMenu': '光盘菜单',
    'tabTask': '任务管理',
    'setupSubtitle': '音源、输出位置与光盘参数',
    'audioSubtitle': 'MLP / LPCM 编码与采样设置',
    'menuSubtitle': '选曲菜单、封面与视频制式',
    'taskSubtitle': '进度、日志与成品验证',
    'language': '语言',
    'openProfile': '打开方案',
    'saveProfile': '保存方案',
    'storageAccess': '存储权限',
    'discardProgress': '删除进度',
    'sectionStorage': '光盘与目录',
    'sectionAdvanced': '高级设置',
    'sectionEncoding': '音频编码',
    'sectionDiscMenu': '菜单与画面',
    'sectionStatus': '任务状态',
    'sectionLog': '运行日志',
    'sectionActions': '操作',
    'sourceDir': '音源文件夹',
    'finalDir': '成品保存位置',
    'discTitle': '光盘名称',
    'discCapacity': '光盘容量',
    'capacityDvd5': 'DVD5 (4.7 GB)',
    'capacityDvd9': 'DVD9 (8.5 GB)',
    'capacityCustom': '自定义容量',
    'customBytes': '自定义容量（字节）',
    'capacitySummary': '容量 {size}',
    'showAdvanced': '显示高级设置',
    'moreSettings': '更多设置',
    'authorCredits': '关于',
    'authorRole': '独立开发者 · 项目维护者',
    'authorBio': 'DVD-Audio Maker 的作者，负责 Rust 核心、Windows 与 Android 客户端的开发与维护。',
    'projectHome': '项目主页',
    'flutterLicenses': '查看 Flutter 依赖许可',
    'ffmpegLicenses': 'FFmpeg 许可证',
    'bundledLicenses': '随包许可文件',
    'appInfo': '应用信息',
    'updateCheck': '检查更新',
    'updateChecking': '正在检查更新…',
    'updateAvailable': '发现新版本 {version}',
    'updateUpToDate': '已是最新版本（{version}）',
    'updateCheckFailed': '检查更新失败（响应无效或发生错误），请稍后重试。',
    'updateCurrentVersion': '当前版本：{version}',
    'updateDownload': '下载',
    'updateNetworkFailed': '网络不可用或请求超时，请检查网络连接后重试。',
    'updateClose': '确定',
    'updateNotificationTitle': '有可用更新',
    'updateNotificationText': '版本 {version} 已发布，点击下载。',
    'updateDownloading': '正在下载更新 {version}…',
    'updateVerifying': '正在校验 {version}…',
    'updateReadyTitle': '更新已下载完成',
    'updateReadyText': '版本 {version} 已就绪，点击安装。',
    'updateInstall': '安装',
    'updatePermissionRequired': '请允许安装来自此来源的应用，然后点击安装。',
    'updateDownloadFailed': '更新下载失败，请重试。',
    'updateRetry': '重试',
    'advancedSettingsHint': '控制光盘分组、镜像前缀、菜单字体等进阶选项。',
    'advancedHint': '这些设置已经足够制作第一张光盘。需要光盘分组、菜单字体等高级选项时，请在右上角齿轮中开启“显示高级设置”。',
    'mlpNote': 'MLP 编码会进行无损压缩，适合大多数 DVD-Audio 制作。采样率和位深按所选设置处理。',
    'lpcmNote': 'LPCM 不压缩音频，速度较快但占用空间更大。请确认光盘容量足够。',
    'isoPrefix': '镜像文件名前缀',
    'groupTrackLimit': '每组最多曲目',
    'titleMode': '标题分组',
    'titleModeHelp': 'album、one 或正整数',
    'albumLimit': '限制专辑数量（0 表示不限）',
    'keepTmp': '保留临时/中间文件',
    'resumeHint': '制作中断后可继续；未完成任务会在开始制作时询问。',
    'browse': '浏览',
    'audioMode': '音频编码方式',
    'modeMlp': 'MLP',
    'modeLpcm': 'LPCM',
    'modeExternal': '导入 MLP',
    'externalDir': 'MLP 文件目录',
    'externalDirHelp': '选择包含导入 MLP 文件的目录。',
    'sampleRate': '采样率',
    'bits': '位深',
    'dither16': '16-bit 输出抖动',
    'ditherHint': '推荐在 16-bit 输出时启用。',
    'makeMenu': '创建导航菜单（专辑索引 + 曲目页）',
    'menuStills': '播放曲目时显示专辑封面',
    'menuHint': '关闭时为无菜单直接播放；开启后生成曲目页，并在专辑页达到门槛时加入一级专辑索引。',
    'stillsHint': '仅影响播放曲目时的静像，不影响菜单背景。',
    'tracksPerPage': '每页曲目数（选曲菜单）',
    'coverDim': '菜单背景封面暗化',
    'norm': '菜单视频制式',
    'normPal': 'PAL',
    'normSecam': 'SECAM',
    'normNtsc': 'NTSC',
    'fontSc': '中文菜单字体',
    'fontJp': '日文菜单字体',
    'fontKr': '韩文菜单字体',
    'fontHelp': '可留空使用系统默认字体。',
    'actionBuild': '开始制作',
    'actionCancel': '停止任务',
    'actionOpenOutput': '在文件夹中显示',
    'actionDiscard': '删除进度',
    'actionStatus': '状态',
    'statusUnfinished': '存在未完成的制作',
    'statusNoUnfinished': '没有未完成的制作',
    'statusReady': '就绪',
    'statusRunning': '运行中...',
    'statusStopping': '正在停止...',
    'statusDone': '已完成',
    'statusFailed': '失败',
    'statusCancelled': '已取消',
    'statusBuildFailed': '制作失败',
    'cancelledHint': '你主动停止了本次任务，未完成的进度已保留；可在设置中删除进度并清理。',
    'retentionCancelledTitle': '已取消',
    'retentionCancelledBody':
        '你主动停止了本次任务。是否保留进度以便下次继续制作？删除进度只会删除此任务的中间文件，不会删除音源或已输出的 ISO。',
    'retentionFailedTitle': '制作失败',
    'retentionFailedBody':
        '本次制作失败：{error}。是否保留进度以便下次继续制作？删除进度只会删除此任务的中间文件，不会删除音源或已输出的 ISO。',
    'copyLog': '复制当前内容',
    'logSearchPlaceholder': '搜索全部日志',
    'clearSearch': '清除搜索',
    'exportLog': '导出详细日志...',
    'logCopied': '已复制日志',
    'logExported': '日志已导出',
    'logExportFailed': '日志导出失败',
    'onlyIssues': '仅显示问题',
    'noOutput': '尚未找到成品路径，请先完成制作。',
    'selectSourceRequired': '请先通过 Android 文件浏览器选择音源文件夹。',
    'selectFinalRequired': '请先通过 Android 文件浏览器选择成品保存文件夹。',
    'selectExternalRequired': '请先通过 Android 文件浏览器选择 MLP 文件夹。',
    'exportFailed': '制作已完成，但导出到所选文件夹失败。',
    'runningConfirm': '任务仍在运行。要停止任务并退出吗？',
    'stopAndExit': '停止并退出',
    'themeSystem': '主题：跟随系统',
    'themeLight': '主题：浅色',
    'themeDark': '主题：深色',
    'statistics': '用时 {hours}:{minutes}:{seconds} · 提醒 {problems}',
    'logStarted': '开始处理：{0}',
    'logPcmStarted': '正在准备音频：{0}',
    'logPcmProgress': '正在准备音频：{0}（{1}%）',
    'logPcmFinished': '音频准备完成，开始 MLP 编码：{0}',
    'logEncoded': 'MLP 编码完成：{0}；{1} Hz / {2} 位 / {3} 声道，{4} 字节',
    'logPcmError': '音频转换提示：{0}；{1}',
    'progressLabel': '进度',
    'logLabel': '运行日志',
    'logEmpty': '尚无日志。',
    'logEmptyIssues': '没有需要关注的提醒',
    'logEmptySearch': '没有匹配的日志',
    'diagnosticsLabel': '诊断信息',
    'unfinishedTitle': '发现未完成的制作',
    'unfinishedBody':
        '继续制作会校验并使用已保存的进度；重新制作会删除该任务的中间文件，从头开始。音源和已输出的 ISO 不会被删除。',
    'buildContinue': '继续制作',
    'buildRestart': '重新制作',
    'retentionTitle': '制作未完成',
    'retentionBody': '是否保留本次进度，以便下次继续制作？删除进度只会删除此任务的中间文件，不会删除音源或已输出的 ISO。',
    'keepProgress': '保留进度',
    'deleteProgress': '删除进度',
    'resultSuccess': '完成',
    'resultFailure': '失败',
    'profileLoaded': '已载入方案',
    'profileSaved': '方案已保存',
    'profileSaveFailed': '方案保存失败',
    'profileOpenFailed': '无法读取方案文件',
    'profileInvalid': '方案 JSON 格式无效',
    'storageHint': '请在系统设置中允许访问存储。',
    'cancel': '取消',
    'tasksIdleHint': '准备就绪后开始制作。制作过程可以随时停止。',
    'runningHint': '任务在后台运行，界面保持可响应。',
    'exportingOutput': '正在准备写入 ISO...',
    'exportProgress': '正在写入 ISO {done}/{total}',
    'verifyIsoProgress': '正在校验 ISO {done}/{total}',
    'finalizingOutput': '正在保存已校验的 ISO...',
    'cleaningWorkspace': '正在清理工作区...',
    'sourceSpaceInsufficient': '内部存储空间不足，无法准备所选文件夹。请释放空间后重试。',
    'cleanupFailedRetained': '光盘已导出，但内部清理失败。工作区已保留，可重试清理。',
    'retryCleanup': '重试清理',
    'cleanupRetrying': '正在重试内部清理...',
    'cleanupInternalCaches': '清理内部缓存/旧副本...',
    'cleanupInternalCachesBody': '仅删除旧版本留下的可重建应用内部数据：SAF 音源镜像、验证用 ISO 镜像和旧内部输出目录。不会删除你授权的文件夹、已导出的 ISO 和未完成任务工作区；此入口也不能代替制作结束时的正常清理。',
    'cleanupInternalCachesDone': '已清理内部缓存：{size}',
    'cleanupInternalCachesNothing': '没有可清理的内部缓存',
    'cleanupInternalCachesFailed': '清理内部缓存失败',
    'discardAndCleanup': '删除进度并清理...',
    'discardAndCleanupBody': '删除未完成任务工作区，以及可重建的应用内部数据（SAF 音源镜像、验证用 ISO 镜像和旧内部输出目录）。不会删除你授权的文件夹和已导出的 ISO。',
    'discardAndCleanupAction': '删除并清理',
    'discardAndCleanupDone': '已删除进度并清理内部数据：{size}',
    'discardAndCleanupNothing': '已删除进度，没有可清理的内部数据',
    'discardAndCleanupFailed': '删除进度或清理内部数据失败',
    'progressPercent': '{percent}%',
    'settings': '设置',
    'sectionAppearance': '外观',
    'themeLabel': '主题',
    'dynamicColor': '动态取色',
    'dynamicColorHint': '根据壁纸生成界面配色',
    'dynamicColorUnavailable': '需要 Android 12 及以上版本',
    'sectionProduction': '制作',
    'sectionProfile': '设置方案',
    'profileHint': '将全部选项保存为 JSON 文件，或从文件载入',
    'sectionMaintenance': '存储空间',
    'sectionFolders': '文件夹',
    'sectionDisc': '光盘',
    'sectionFormat': '输出规格',
    'sectionFonts': '菜单字体',
    'notSelected': '未选择',
    'choose': '选择',
    'clear': '清除',
    'readyTitle': '可以开始制作',
    'readyBody': '文件夹已就绪，确认选项后即可开始。',
    'notReadyTitle': '还差几步',
    'notReadyBody': '选择下方的文件夹后即可开始制作。',
    'modeMlpDesc': '无损压缩，占用空间更小',
    'modeLpcmDesc': '不压缩，制作更快',
    'modeExternalDesc': '使用已有的 MLP 文件',
    'statElapsed': '用时',
    'statNotices': '提醒',
    'logAll': '全部',
    'logFullscreen': '全屏查看',
    'openSettings': '打开设置',
    'advancedHiddenHint': '光盘分组、镜像前缀和菜单字体等高级选项已隐藏，可在设置中开启。',
    'openProject': '打开项目主页',
    'copyLink': '复制链接',
    'linkCopied': '链接已复制',
    'coverDimHint': '数值越大，菜单背景中的专辑封面越暗。',
    'decrease': '减少',
    'increase': '增加',
    'developer': '开发者',
    'running': '正在制作',
    'runningLocked': '制作期间设置已锁定。',
    'themeOptionSystem': '跟随系统',
    'themeOptionLight': '浅色',
    'themeOptionDark': '深色',
    'invalidBits': 'MLP 位深必须为 16、20 或 24；LPCM 位深必须为 16 或 24。',
    'invalidSampleRate': 'MLP 目标采样率无效。',
    'initFontError': '无法安装内置菜单字体：{reason}',
    'initPathsError': '无法访问应用私有工作目录',
  });

  static const AppStrings traditionalChinese = AppStrings._(<String, String>{
    'appTitle': 'DVD-Audio Maker',
    'appTagline': '在手機上製作 DVD-Audio 光碟',
    'tabSetup': '基本設定',
    'tabAudio': '音訊編碼',
    'tabMenu': '光碟選單',
    'tabTask': '任務管理',
    'setupSubtitle': '音源、輸出位置與光碟參數',
    'audioSubtitle': 'MLP / LPCM 編碼與取樣設定',
    'menuSubtitle': '選曲選單、封面與視訊制式',
    'taskSubtitle': '進度、日誌與成品驗證',
    'language': '語言',
    'openProfile': '開啟方案',
    'saveProfile': '儲存方案',
    'storageAccess': '儲存權限',
    'discardProgress': '刪除進度',
    'sectionStorage': '光碟與目錄',
    'sectionAdvanced': '進階設定',
    'sectionEncoding': '音訊編碼',
    'sectionDiscMenu': '選單與畫面',
    'sectionStatus': '任務狀態',
    'sectionLog': '執行日誌',
    'sectionActions': '操作',
    'sourceDir': '音源資料夾',
    'finalDir': '成品儲存位置',
    'discTitle': '光碟名稱',
    'discCapacity': '光碟容量',
    'capacityDvd5': 'DVD5 (4.7 GB)',
    'capacityDvd9': 'DVD9 (8.5 GB)',
    'capacityCustom': '自訂容量',
    'customBytes': '自訂容量（位元組）',
    'capacitySummary': '容量 {size}',
    'showAdvanced': '顯示進階設定',
    'moreSettings': '更多設定',
    'authorCredits': '關於',
    'authorRole': '獨立開發者 · 專案維護者',
    'authorBio': 'DVD-Audio Maker 的作者，負責 Rust 核心、Windows 與 Android 用戶端的開發與維護。',
    'projectHome': '專案首頁',
    'flutterLicenses': '查看 Flutter 相依套件授權',
    'ffmpegLicenses': 'FFmpeg 授權',
    'bundledLicenses': '隨包授權文件',
    'appInfo': '應用程式資訊',
    'updateCheck': '檢查更新',
    'updateChecking': '正在檢查更新…',
    'updateAvailable': '發現新版本 {version}',
    'updateUpToDate': '已是最新版本（{version}）',
    'updateCheckFailed': '檢查更新失敗（回應無效或發生錯誤），請稍後再試。',
    'updateCurrentVersion': '目前版本：{version}',
    'updateDownload': '下載',
    'updateNetworkFailed': '網路無法使用或請求逾時，請檢查網路連線後再試。',
    'updateClose': '確定',
    'updateNotificationTitle': '有可用更新',
    'updateNotificationText': '版本 {version} 已發布，點擊下載。',
    'updateDownloading': '正在下載更新 {version}…',
    'updateVerifying': '正在校驗 {version}…',
    'updateReadyTitle': '更新已下載完成',
    'updateReadyText': '版本 {version} 已就緒，點擊安裝。',
    'updateInstall': '安裝',
    'updatePermissionRequired': '請允許安裝來自此來源的應用程式，然後點擊安裝。',
    'updateDownloadFailed': '更新下載失敗，請重試。',
    'updateRetry': '重試',
    'advancedSettingsHint': '控制光碟分組、映像前綴、選單字型等進階選項。',
    'advancedHint': '這些設定已足夠製作第一張光碟。需要光碟分組、選單字型等進階選項時，請在右上角齒輪中開啟「顯示進階設定」。',
    'mlpNote': 'MLP 編碼會進行無損壓縮，適合大多數 DVD-Audio 製作。取樣率和位元深度按所選設定處理。',
    'lpcmNote': 'LPCM 不壓縮音訊，速度較快但占用空間更大。請確認光碟容量足夠。',
    'isoPrefix': '映像檔名前綴',
    'groupTrackLimit': '每組最多曲目',
    'titleMode': '標題分組',
    'titleModeHelp': 'album、one 或正整數',
    'albumLimit': '限制專輯數量（0 表示不限）',
    'keepTmp': '保留暫存/中間檔案',
    'resumeHint': '製作中斷後可繼續；未完成任務會在開始製作時詢問。',
    'browse': '瀏覽',
    'audioMode': '音訊編碼方式',
    'modeMlp': 'MLP',
    'modeLpcm': 'LPCM',
    'modeExternal': '匯入 MLP',
    'externalDir': 'MLP 檔案目錄',
    'externalDirHelp': '選擇包含匯入 MLP 檔案的目錄。',
    'sampleRate': '取樣率',
    'bits': '位元深度',
    'dither16': '16-bit 輸出抖動',
    'ditherHint': '建議在 16-bit 輸出時啟用。',
    'makeMenu': '建立導覽選單（專輯索引 + 曲目頁）',
    'menuStills': '播放曲目時顯示專輯封面',
    'menuHint': '關閉時為無選單直接播放；開啟後產生曲目頁，並在專輯頁達到門檻時加入一級專輯索引。',
    'stillsHint': '僅影響播放曲目時的靜像，不影響選單背景。',
    'tracksPerPage': '每頁曲目數（選曲選單）',
    'coverDim': '選單背景封面暗化',
    'norm': '選單視訊標準',
    'normPal': 'PAL',
    'normSecam': 'SECAM',
    'normNtsc': 'NTSC',
    'fontSc': '中文選單字型',
    'fontJp': '日文選單字型',
    'fontKr': '韓文選單字型',
    'fontHelp': '可留空使用系統預設字型。',
    'actionBuild': '開始製作',
    'actionCancel': '停止任務',
    'actionOpenOutput': '在資料夾中顯示',
    'actionDiscard': '刪除進度',
    'actionStatus': '狀態',
    'statusUnfinished': '存在未完成的製作',
    'statusNoUnfinished': '沒有未完成的製作',
    'statusReady': '就緒',
    'statusRunning': '執行中...',
    'statusStopping': '正在停止...',
    'statusDone': '已完成',
    'statusFailed': '失敗',
    'statusCancelled': '已取消',
    'statusBuildFailed': '製作失敗',
    'cancelledHint': '你主動停止了本次任務，未完成的進度已保留；可在設定中刪除進度並清理。',
    'retentionCancelledTitle': '已取消',
    'retentionCancelledBody':
        '你主動停止了本次任務。是否保留進度以便下次繼續製作？刪除進度只會刪除此任務的中間檔案，不會刪除音源或已輸出的 ISO。',
    'retentionFailedTitle': '製作失敗',
    'retentionFailedBody':
        '本次製作失敗：{error}。是否保留進度以便下次繼續製作？刪除進度只會刪除此任務的中間檔案，不會刪除音源或已輸出的 ISO。',
    'copyLog': '複製目前內容',
    'logSearchPlaceholder': '搜尋全部日誌',
    'clearSearch': '清除搜尋',
    'exportLog': '匯出詳細日誌...',
    'logCopied': '已複製日誌',
    'logExported': '日誌已匯出',
    'logExportFailed': '日誌匯出失敗',
    'onlyIssues': '僅顯示問題',
    'noOutput': '尚未找到成品路徑，請先完成製作。',
    'selectSourceRequired': '請先透過 Android 檔案瀏覽器選擇音源資料夾。',
    'selectFinalRequired': '請先透過 Android 檔案瀏覽器選擇成品儲存資料夾。',
    'selectExternalRequired': '請先透過 Android 檔案瀏覽器選擇 MLP 資料夾。',
    'exportFailed': '製作已完成，但匯出到所選資料夾失敗。',
    'runningConfirm': '任務仍在執行。要停止任務並退出嗎？',
    'stopAndExit': '停止並退出',
    'themeSystem': '主題：跟隨系統',
    'themeLight': '主題：淺色',
    'themeDark': '主題：深色',
    'statistics': '用時 {hours}:{minutes}:{seconds} · 提醒 {problems}',
    'logStarted': '開始處理：{0}',
    'logPcmStarted': '正在準備音訊：{0}',
    'logPcmProgress': '正在準備音訊：{0}（{1}%）',
    'logPcmFinished': '音訊準備完成，開始 MLP 編碼：{0}',
    'logEncoded': 'MLP 編碼完成：{0}；{1} Hz / {2} 位 / {3} 聲道，{4} 位元組',
    'logPcmError': '音訊轉換提示：{0}；{1}',
    'progressLabel': '進度',
    'logLabel': '執行日誌',
    'logEmpty': '尚無日誌。',
    'logEmptyIssues': '沒有需要關注的提醒',
    'logEmptySearch': '沒有符合的日誌',
    'diagnosticsLabel': '診斷資訊',
    'unfinishedTitle': '發現未完成的製作',
    'unfinishedBody':
        '繼續製作會驗證並使用已儲存的進度；重新製作會刪除該任務的中間檔案，從頭開始。音源和已輸出的 ISO 不會被刪除。',
    'buildContinue': '繼續製作',
    'buildRestart': '重新製作',
    'retentionTitle': '製作未完成',
    'retentionBody': '是否保留本次進度，以便下次繼續製作？刪除進度只會刪除此任務的中間檔案，不會刪除音源或已輸出的 ISO。',
    'keepProgress': '保留進度',
    'deleteProgress': '刪除進度',
    'resultSuccess': '完成',
    'resultFailure': '失敗',
    'profileLoaded': '已載入方案',
    'profileSaved': '方案已儲存',
    'profileSaveFailed': '方案儲存失敗',
    'profileOpenFailed': '無法讀取方案檔案',
    'profileInvalid': '方案 JSON 格式無效',
    'storageHint': '請在系統設定中允許存取儲存空間。',
    'cancel': '取消',
    'tasksIdleHint': '準備就緒後開始製作。製作過程可以隨時停止。',
    'runningHint': '任務在背景執行，介面保持可回應。',
    'exportingOutput': '正在準備寫入 ISO...',
    'exportProgress': '正在寫入 ISO {done}/{total}',
    'verifyIsoProgress': '正在驗證 ISO {done}/{total}',
    'finalizingOutput': '正在儲存已驗證的 ISO...',
    'cleaningWorkspace': '正在清理工作區...',
    'sourceSpaceInsufficient': '內部儲存空間不足，無法準備所選資料夾。請釋放空間後重試。',
    'cleanupFailedRetained': '光碟已匯出，但內部清理失敗。工作區已保留，可重試清理。',
    'retryCleanup': '重試清理',
    'cleanupRetrying': '正在重試內部清理...',
    'cleanupInternalCaches': '清理內部快取/舊副本...',
    'cleanupInternalCachesBody': '僅刪除舊版本留下的可重建應用程式內部資料：SAF 音源鏡像、驗證用 ISO 鏡像和舊內部輸出目錄。不會刪除你授權的資料夾、已匯出的 ISO 和未完成任務工作區；此入口也不能代替製作結束時的正常清理。',
    'cleanupInternalCachesDone': '已清理內部快取：{size}',
    'cleanupInternalCachesNothing': '沒有可清理的內部快取',
    'cleanupInternalCachesFailed': '清理內部快取失敗',
    'discardAndCleanup': '刪除進度並清理...',
    'discardAndCleanupBody': '刪除未完成任務工作區，以及可重建的應用程式內部資料（SAF 音源鏡像、驗證用 ISO 鏡像和舊內部輸出目錄）。不會刪除你授權的資料夾和已匯出的 ISO。',
    'discardAndCleanupAction': '刪除並清理',
    'discardAndCleanupDone': '已刪除進度並清理內部資料：{size}',
    'discardAndCleanupNothing': '已刪除進度，沒有可清理的內部資料',
    'discardAndCleanupFailed': '刪除進度或清理內部資料失敗',
    'progressPercent': '{percent}%',
    'settings': '設定',
    'sectionAppearance': '外觀',
    'themeLabel': '主題',
    'dynamicColor': '動態取色',
    'dynamicColorHint': '依據桌布產生介面配色',
    'dynamicColorUnavailable': '需要 Android 12 以上版本',
    'sectionProduction': '製作',
    'sectionProfile': '設定方案',
    'profileHint': '將全部選項儲存為 JSON 檔案，或從檔案載入',
    'sectionMaintenance': '儲存空間',
    'sectionFolders': '資料夾',
    'sectionDisc': '光碟',
    'sectionFormat': '輸出規格',
    'sectionFonts': '選單字型',
    'notSelected': '未選擇',
    'choose': '選擇',
    'clear': '清除',
    'readyTitle': '可以開始製作',
    'readyBody': '資料夾已就緒，確認選項後即可開始。',
    'notReadyTitle': '還差幾步',
    'notReadyBody': '選擇下方的資料夾後即可開始製作。',
    'modeMlpDesc': '無損壓縮，占用空間更小',
    'modeLpcmDesc': '不壓縮，製作更快',
    'modeExternalDesc': '使用現有的 MLP 檔案',
    'statElapsed': '用時',
    'statNotices': '提醒',
    'logAll': '全部',
    'logFullscreen': '全螢幕檢視',
    'openSettings': '開啟設定',
    'advancedHiddenHint': '光碟分組、映像前綴與選單字型等進階選項已隱藏，可在設定中開啟。',
    'openProject': '開啟專案首頁',
    'copyLink': '複製連結',
    'linkCopied': '連結已複製',
    'coverDimHint': '數值越大，選單背景中的專輯封面越暗。',
    'decrease': '減少',
    'increase': '增加',
    'developer': '開發者',
    'running': '正在製作',
    'runningLocked': '製作期間設定已鎖定。',
    'themeOptionSystem': '跟隨系統',
    'themeOptionLight': '淺色',
    'themeOptionDark': '深色',
    'invalidBits': 'MLP 位深必須為 16、20 或 24；LPCM 位深必須為 16 或 24。',
    'invalidSampleRate': 'MLP 目標取樣率無效。',
    'initFontError': '無法安裝內建選單字型：{reason}',
    'initPathsError': '無法存取應用程式私有工作目錄',
  });

  static const AppStrings japanese = AppStrings._(<String, String>{
    'appTitle': 'DVD-Audio Maker',
    'appTagline': 'スマートフォンで DVD-Audio を作成',
    'tabSetup': '基本設定',
    'tabAudio': 'オーディオ',
    'tabMenu': 'メニュー',
    'tabTask': 'タスク管理',
    'setupSubtitle': 'ソース・出力先・ディスク設定',
    'audioSubtitle': 'MLP / LPCM エンコードとサンプリング',
    'menuSubtitle': '選曲メニュー・カバー・映像方式',
    'taskSubtitle': '進捗・ログ・成品検証',
    'language': '言語',
    'openProfile': 'プロファイルを開く',
    'saveProfile': 'プロファイルを保存',
    'storageAccess': 'ストレージ権限',
    'discardProgress': '進捗を削除',
    'sectionStorage': 'ディスクとフォルダー',
    'sectionAdvanced': '詳細設定',
    'sectionEncoding': 'エンコード',
    'sectionDiscMenu': 'メニューと映像',
    'sectionStatus': 'タスク状態',
    'sectionLog': '実行ログ',
    'sectionActions': '操作',
    'sourceDir': 'ソースフォルダー',
    'finalDir': '出力先フォルダー',
    'discTitle': 'ディスク名',
    'discCapacity': 'ディスク容量',
    'capacityDvd5': 'DVD5 (4.7 GB)',
    'capacityDvd9': 'DVD9 (8.5 GB)',
    'capacityCustom': 'カスタム容量',
    'customBytes': 'カスタム容量（バイト）',
    'capacitySummary': '容量 {size}',
    'showAdvanced': '詳細設定を表示',
    'moreSettings': 'その他の設定',
    'authorCredits': '情報',
    'authorRole': '個人開発者・プロジェクトメンテナー',
    'authorBio':
        'DVD-Audio Maker の作者。Rust コアと Windows / Android クライアントの開発・保守を担当しています。',
    'projectHome': 'プロジェクトページ',
    'flutterLicenses': 'Flutter パッケージのライセンスを表示',
    'ffmpegLicenses': 'FFmpeg ライセンス',
    'bundledLicenses': '同梱ライセンスファイル',
    'appInfo': 'アプリ情報',
    'updateCheck': 'アップデートを確認',
    'updateChecking': 'アップデートを確認中…',
    'updateAvailable': '新しいバージョン {version} があります',
    'updateUpToDate': '最新バージョンです（{version}）',
    'updateCheckFailed': 'アップデートの確認に失敗しました（応答が無効、またはエラー）。後でもう一度お試しください。',
    'updateCurrentVersion': '現在のバージョン：{version}',
    'updateDownload': 'ダウンロード',
    'updateNetworkFailed': 'ネットワークに接続できないか、タイムアウトしました。接続を確認して再試行してください。',
    'updateClose': 'OK',
    'updateNotificationTitle': 'アップデートがあります',
    'updateNotificationText': 'バージョン {version} が公開されました。タップしてダウンロード。',
    'updateDownloading': 'アップデート {version} をダウンロード中…',
    'updateVerifying': '{version} を検証中…',
    'updateReadyTitle': 'インストールの準備完了',
    'updateReadyText': 'バージョン {version} の準備ができました。タップしてインストール。',
    'updateInstall': 'インストール',
    'updatePermissionRequired': 'この提供元からのアプリインストールを許可してから、インストールをタップしてください。',
    'updateDownloadFailed': 'アップデートのダウンロードに失敗しました。再試行してください。',
    'updateRetry': '再試行',
    'advancedSettingsHint': 'ディスクのグループ化、イメージ接頭辞、メニューフォントなどを制御します。',
    'advancedHint': 'これらの設定だけで最初のディスクを作成できます。作業パスやメニューフォントなどを変更する場合は、上部の「詳細設定を表示」を有効にしてください。',
    'mlpNote':
        'MLP はロスレス圧縮で、ほとんどの DVD-Audio 制作に適しています。サンプルレートとビット深度は選択した設定に従います。',
    'lpcmNote': 'LPCM は高速ですが無圧縮のため容量を多く使用します。ディスク容量を確認してください。',
    'isoPrefix': 'イメージファイル名の接頭辞',
    'groupTrackLimit': 'グループあたりの最大曲数',
    'titleMode': 'タイトルの区切り',
    'titleModeHelp': 'album、one、正の整数',
    'albumLimit': 'アルバム数制限（0 = 無制限）',
    'keepTmp': '一時ファイルを保持',
    'resumeHint': '中断した制作は再開できます。未完了タスクは制作開始時に確認します。',
    'browse': '参照',
    'audioMode': 'エンコード方式',
    'modeMlp': 'MLP',
    'modeLpcm': 'LPCM',
    'modeExternal': 'MLP を取り込む',
    'externalDir': 'MLP フォルダー',
    'externalDirHelp': '取り込む MLP ファイルを含むフォルダーを選択します。',
    'sampleRate': 'サンプルレート',
    'bits': 'ビット深度',
    'dither16': '16-bit 出力ディザ',
    'ditherHint': '16-bit 出力時に有効にすることをおすすめします。',
    'makeMenu': 'ナビゲーションメニューを作成（アルバム索引＋曲目ページ）',
    'menuStills': '再生中にアルバム画像を表示',
    'menuHint':
        'オフではメニューなしで直接再生します。オンでは曲目ページを作成し、アルバムページがしきい値に達すると一級アルバム索引を追加します。',
    'stillsHint': '再生中の静止画像のみに影響し、メニュー背景は変わりません。',
    'tracksPerPage': '1 ページの曲数（曲目メニュー）',
    'coverDim': 'メニュー背景画像の暗さ',
    'norm': 'メニュー映像方式',
    'normPal': 'PAL',
    'normSecam': 'SECAM',
    'normNtsc': 'NTSC',
    'fontSc': '中国語メニューフォント',
    'fontJp': '日本語メニューフォント',
    'fontKr': '韓国語メニューフォント',
    'fontHelp': '空欄の場合はシステムフォントを使用します。',
    'actionBuild': '制作を開始',
    'actionCancel': 'タスクを停止',
    'actionOpenOutput': 'フォルダーで表示',
    'actionDiscard': '進捗を削除',
    'actionStatus': '状態',
    'statusUnfinished': '未完了の制作があります',
    'statusNoUnfinished': '未完了の制作はありません',
    'statusReady': '準備完了',
    'statusRunning': '実行中...',
    'statusStopping': '停止中...',
    'statusDone': '完了',
    'statusFailed': '失敗',
    'statusCancelled': 'キャンセル',
    'statusBuildFailed': '作成失敗',
    'cancelledHint': 'ユーザーが今回のタスクを停止しました。未完了の進捗は保持され、設定から削除できます。',
    'retentionCancelledTitle': 'キャンセルしました',
    'retentionCancelledBody': 'ユーザーが今回のタスクを停止しました。次回再開するため進捗を保存しますか？削除するのはタスクの一時ファイルのみで、音源や出力済み ISO は削除しません。',
    'retentionFailedTitle': '作成に失敗しました',
    'retentionFailedBody': '今回の作成に失敗しました：{error}。次回再開するため進捗を保存しますか？削除するのはタスクの一時ファイルのみで、音源や出力済み ISO は削除しません。',
    'copyLog': '表示をコピー',
    'logSearchPlaceholder': 'すべてのログを検索',
    'clearSearch': '検索をクリア',
    'exportLog': 'ログを保存...',
    'logCopied': 'ログをコピーしました',
    'logExported': 'ログを保存しました',
    'logExportFailed': 'ログを保存できませんでした',
    'onlyIssues': '問題のみ表示',
    'noOutput': '出力フォルダーがまだありません。',
    'selectSourceRequired': 'まず Android のファイルブラウザーでソースフォルダーを選択してください。',
    'selectFinalRequired': 'まず Android のファイルブラウザーで出力フォルダーを選択してください。',
    'selectExternalRequired': 'まず Android のファイルブラウザーで MLP フォルダーを選択してください。',
    'exportFailed': '制作は完了しましたが、選択したフォルダーへのエクスポートに失敗しました。',
    'runningConfirm': 'タスクが実行中です。停止して終了しますか？',
    'stopAndExit': '停止して終了',
    'themeSystem': 'テーマ：システム',
    'themeLight': 'テーマ：ライト',
    'themeDark': 'テーマ：ダーク',
    'statistics': '経過時間 {hours}:{minutes}:{seconds} · 注意 {problems}',
    'logStarted': '処理を開始：{0}',
    'logPcmStarted': '音声を準備中：{0}',
    'logPcmProgress': '音声を準備中：{0}（{1}%）',
    'logPcmFinished': '音声の準備完了。MLP エンコードを開始：{0}',
    'logEncoded': 'MLP エンコード完了：{0}；{1} Hz / {2} ビット / {3} チャンネル、{4} バイト',
    'logPcmError': '音声変換メッセージ：{0}；{1}',
    'progressLabel': '進捗',
    'logLabel': '実行ログ',
    'logEmpty': 'ログはまだありません。',
    'logEmptyIssues': '注意が必要な項目はありません',
    'logEmptySearch': '一致するログはありません',
    'diagnosticsLabel': '診断情報',
    'unfinishedTitle': '未完了の制作があります',
    'unfinishedBody': '制作を再開すると保存済みの進捗を検証して使用します。作り直すとこのタスクの中間ファイルを削除して最初からやり直します。音源と出力済み ISO は削除されません。',
    'buildContinue': '制作を再開',
    'buildRestart': '作り直す',
    'retentionTitle': '制作が未完了です',
    'retentionBody':
        '今回の進捗を保持して後で再開しますか？削除するとこのタスクの中間ファイルのみ削除され、音源と出力済み ISO は残ります。',
    'keepProgress': '進捗を保持',
    'deleteProgress': '進捗を削除',
    'resultSuccess': '完了',
    'resultFailure': '失敗',
    'profileLoaded': 'プロファイルを読み込みました',
    'profileSaved': 'プロファイルを保存しました',
    'profileSaveFailed': 'プロファイルを保存できませんでした',
    'profileOpenFailed': 'プロファイルを読み込めません',
    'profileInvalid': 'プロファイル JSON が無効です',
    'storageHint': 'システム設定でストレージへのアクセスを許可してください。',
    'cancel': 'キャンセル',
    'tasksIdleHint': '準備ができたら制作を開始します。いつでも停止できます。',
    'runningHint': 'タスクはバックグラウンドで実行され、UI は応答し続けます。',
    'exportingOutput': 'ISO の書き込みを準備しています...',
    'exportProgress': 'ISO を書き込み中 {done}/{total}',
    'verifyIsoProgress': 'ISO を検証中 {done}/{total}',
    'finalizingOutput': '検証済みの ISO を保存しています...',
    'cleaningWorkspace': '作業フォルダーを整理しています...',
    'sourceSpaceInsufficient':
        '内部ストレージの空き容量が足りないため、選択したフォルダーを準備できません。容量を確保して再試行してください。',
    'cleanupFailedRetained':
        'ディスクはエクスポートされましたが、内部の後片付けに失敗しました。ワークスペースは保持されているため、後片付けを再試行できます。',
    'retryCleanup': '後片付けを再試行',
    'cleanupRetrying': '内部の後片付けを再試行しています...',
    'cleanupInternalCaches': '内部キャッシュ/旧コピーを削除...',
    'cleanupInternalCachesBody': '古いバージョンが残した再生成可能なアプリ内部データ（SAF ソースミラー、検証用 ISO ミラー、旧内部出力フォルダー）だけを削除します。許可したフォルダー、エクスポート済み ISO、未完了タスクのワークスペースは削除しません。制作終了時の通常の後片付けの代わりにはなりません。',
    'cleanupInternalCachesDone': '内部キャッシュを削除しました：{size}',
    'cleanupInternalCachesNothing': '削除できる内部キャッシュはありません',
    'cleanupInternalCachesFailed': '内部キャッシュを削除できませんでした',
    'discardAndCleanup': '進捗を削除して後片付け...',
    'discardAndCleanupBody': '未完了タスクのワークスペースと、再生成可能なアプリ内部データ（SAF ソースミラー、検証用 ISO ミラー、旧内部出力フォルダー）を削除します。許可したフォルダーとエクスポート済み ISO は削除しません。',
    'discardAndCleanupAction': '削除して後片付け',
    'discardAndCleanupDone': '進捗を削除し、内部データを整理しました：{size}',
    'discardAndCleanupNothing': '進捗を削除しました。整理する内部データはありません',
    'discardAndCleanupFailed': '進捗の削除または内部データの整理に失敗しました',
    'progressPercent': '{percent}%',
    'settings': '設定',
    'sectionAppearance': '外観',
    'themeLabel': 'テーマ',
    'dynamicColor': 'ダイナミックカラー',
    'dynamicColorHint': '壁紙に合わせて配色します',
    'dynamicColorUnavailable': 'Android 12 以降が必要です',
    'sectionProduction': '制作',
    'sectionProfile': '設定プロファイル',
    'profileHint': 'すべての設定を JSON に保存、または読み込みます',
    'sectionMaintenance': 'ストレージ',
    'sectionFolders': 'フォルダー',
    'sectionDisc': 'ディスク',
    'sectionFormat': '出力形式',
    'sectionFonts': 'メニューフォント',
    'notSelected': '未選択',
    'choose': '選択',
    'clear': 'クリア',
    'readyTitle': '制作を開始できます',
    'readyBody': 'フォルダーの準備ができました。設定を確認して開始してください。',
    'notReadyTitle': 'あと少しです',
    'notReadyBody': '下のフォルダーを選ぶと制作を開始できます。',
    'modeMlpDesc': 'ロスレス圧縮でサイズを抑えます',
    'modeLpcmDesc': '非圧縮で制作が速い',
    'modeExternalDesc': '手持ちの MLP ファイルを使用',
    'statElapsed': '経過時間',
    'statNotices': '注意',
    'logAll': 'すべて',
    'logFullscreen': '全画面表示',
    'openSettings': '設定を開く',
    'advancedHiddenHint': 'グループ、イメージ名、メニューフォントなどの詳細設定は非表示です。設定から表示できます。',
    'openProject': 'プロジェクトページを開く',
    'copyLink': 'リンクをコピー',
    'linkCopied': 'リンクをコピーしました',
    'coverDimHint': '値が大きいほどメニュー背景のアルバムカバーが暗くなります。',
    'decrease': '減らす',
    'increase': '増やす',
    'developer': '開発者',
    'running': '制作中',
    'runningLocked': '制作中は設定を変更できません。',
    'themeOptionSystem': 'システム',
    'themeOptionLight': 'ライト',
    'themeOptionDark': 'ダーク',
    'invalidBits': 'MLP のビット深度は 16、20、24 のいずれか、LPCM は 16 または 24 です。',
    'invalidSampleRate': 'MLP の目標サンプルレートが無効です。',
    'initFontError': '内蔵メニューフォントをインストールできません：{reason}',
    'initPathsError': 'アプリ専用の作業ディレクトリにアクセスできません',
  });

  static const AppStrings korean = AppStrings._(<String, String>{
    'appTitle': 'DVD-Audio Maker',
    'appTagline': '휴대폰에서 DVD-Audio 디스크 제작',
    'tabSetup': '기본 설정',
    'tabAudio': '오디오',
    'tabMenu': '메뉴',
    'tabTask': '작업 관리',
    'setupSubtitle': '소스, 출력 위치 및 디스크 설정',
    'audioSubtitle': 'MLP / LPCM 인코딩 및 샘플링',
    'menuSubtitle': '트랙 메뉴, 커버 및 비디오 규격',
    'taskSubtitle': '진행률, 로그 및 결과 검증',
    'language': '언어',
    'openProfile': '프로필 열기',
    'saveProfile': '프로필 저장',
    'storageAccess': '저장소 권한',
    'discardProgress': '진행 삭제',
    'sectionStorage': '디스크 및 폴더',
    'sectionAdvanced': '고급 설정',
    'sectionEncoding': '인코딩',
    'sectionDiscMenu': '메뉴 및 화면',
    'sectionStatus': '작업 상태',
    'sectionLog': '실행 로그',
    'sectionActions': '작업',
    'sourceDir': '소스 폴더',
    'finalDir': '출력 폴더',
    'discTitle': '디스크 이름',
    'discCapacity': '디스크 용량',
    'capacityDvd5': 'DVD5 (4.7 GB)',
    'capacityDvd9': 'DVD9 (8.5 GB)',
    'capacityCustom': '사용자 지정 용량',
    'customBytes': '사용자 지정 용량(바이트)',
    'capacitySummary': '용량 {size}',
    'showAdvanced': '고급 설정 표시',
    'moreSettings': '추가 설정',
    'authorCredits': '정보',
    'authorRole': '독립 개발자 · 프로젝트 유지관리자',
    'authorBio': 'DVD-Audio Maker의 제작자입니다. Rust 코어와 Windows 및 Android 클라이언트를 개발하고 유지관리합니다.',
    'projectHome': '프로젝트 홈',
    'flutterLicenses': 'Flutter 패키지 라이선스 보기',
    'ffmpegLicenses': 'FFmpeg 라이선스',
    'bundledLicenses': '앱에 포함된 라이선스 파일',
    'appInfo': '앱 정보',
    'updateCheck': '업데이트 확인',
    'updateChecking': '업데이트 확인 중…',
    'updateAvailable': '새 버전 {version}이(가) 있습니다',
    'updateUpToDate': '최신 버전입니다({version})',
    'updateCheckFailed': '업데이트 확인에 실패했습니다(응답이 잘못되었거나 오류 발생). 나중에 다시 시도하세요.',
    'updateCurrentVersion': '현재 버전: {version}',
    'updateDownload': '다운로드',
    'updateNetworkFailed': '네트워크를 사용할 수 없거나 요청 시간이 초과되었습니다. 연결을 확인하고 다시 시도하세요.',
    'updateClose': '확인',
    'updateNotificationTitle': '업데이트가 있습니다',
    'updateNotificationText': '버전 {version}이(가) 출시되었습니다. 탭하여 다운로드하세요.',
    'updateDownloading': '업데이트 {version} 다운로드 중…',
    'updateVerifying': '{version} 검증 중…',
    'updateReadyTitle': '업데이트 설치 준비 완료',
    'updateReadyText': '버전 {version}이(가) 준비되었습니다. 탭하여 설치하세요.',
    'updateInstall': '설치',
    'updatePermissionRequired': '이 출처의 앱 설치를 허용한 뒤 설치를 탭하세요.',
    'updateDownloadFailed': '업데이트 다운로드에 실패했습니다. 다시 시도하세요.',
    'updateRetry': '다시 시도',
    'advancedSettingsHint': '디스크 그룹, 이미지 접두사, 메뉴 글꼴 등 고급 옵션을 제어합니다.',
    'advancedHint':
        '이 설정만으로 첫 디스크를 만들 수 있습니다. 작업 경로나 메뉴 글꼴 등을 변경하려면 위의 “고급 설정 표시”를 켜세요.',
    'mlpNote':
        'MLP 무손실 압축은 대부분의 DVD-Audio 제작에 적합합니다. 샘플 레이트와 비트 심도는 선택한 설정을 따릅니다.',
    'lpcmNote': 'LPCM은 빠르지만 압축되지 않아 더 많은 공간을 사용합니다. 디스크 용량을 확인하세요.',
    'isoPrefix': '이미지 파일 이름 접두사',
    'groupTrackLimit': '그룹당 최대 트랙 수',
    'titleMode': '타이틀 그룹',
    'titleModeHelp': 'album, one 또는 양의 정수',
    'albumLimit': '앨범 수 제한(0 = 무제한)',
    'keepTmp': '임시 파일 유지',
    'resumeHint': '중단된 빌드는 이어서 할 수 있으며, 빌드 시작 시 확인합니다.',
    'browse': '찾아보기',
    'audioMode': '인코딩 방식',
    'modeMlp': 'MLP',
    'modeLpcm': 'LPCM',
    'modeExternal': 'MLP 가져오기',
    'externalDir': 'MLP 폴더',
    'externalDirHelp': '가져올 MLP 파일이 있는 폴더를 선택하세요.',
    'sampleRate': '샘플 레이트',
    'bits': '비트 심도',
    'dither16': '16-bit 출력 디더',
    'ditherHint': '16-bit 출력 시 사용을 권장합니다.',
    'makeMenu': '탐색 메뉴 만들기(앨범 색인 + 트랙 페이지)',
    'menuStills': '재생 중 앨범 표지 표시',
    'menuHint':
        '끄면 메뉴 없이 바로 재생합니다. 켜면 트랙 페이지를 만들고 앨범 페이지가 기준에 도달하면 1단계 앨범 색인을 추가합니다.',
    'stillsHint': '재생 중 정지 화면에만 적용되며 메뉴 배경과는 무관합니다.',
    'tracksPerPage': '페이지당 트랙 수(트랙 메뉴)',
    'coverDim': '메뉴 배경 표지 어둡기',
    'norm': '메뉴 비디오 표준',
    'normPal': 'PAL',
    'normSecam': 'SECAM',
    'normNtsc': 'NTSC',
    'fontSc': '중국어 메뉴 글꼴',
    'fontJp': '일본어 메뉴 글꼴',
    'fontKr': '한국어 메뉴 글꼴',
    'fontHelp': '비워 두면 시스템 글꼴을 사용합니다.',
    'actionBuild': '빌드 시작',
    'actionCancel': '작업 중지',
    'actionOpenOutput': '폴더에서 보기',
    'actionDiscard': '진행 삭제',
    'actionStatus': '상태',
    'statusUnfinished': '미완료 빌드가 있습니다',
    'statusNoUnfinished': '미완료 빌드가 없습니다',
    'statusReady': '준비됨',
    'statusRunning': '실행 중...',
    'statusStopping': '중지 중...',
    'statusDone': '완료',
    'statusFailed': '실패',
    'statusCancelled': '취소됨',
    'statusBuildFailed': '제작 실패',
    'cancelledHint': '사용자가 이번 작업을 중지했습니다. 미완료 진행 상황은 유지되며 설정에서 삭제할 수 있습니다.',
    'retentionCancelledTitle': '취소됨',
    'retentionCancelledBody': '사용자가 이번 작업을 중지했습니다. 다음에 계속할 수 있도록 진행 상황을 보관할까요? 삭제 시 이 작업의 중간 파일만 삭제하며 음원과 출력된 ISO는 삭제하지 않습니다.',
    'retentionFailedTitle': '제작 실패',
    'retentionFailedBody': '이번 제작에 실패했습니다: {error}. 다음에 계속할 수 있도록 진행 상황을 보관할까요? 삭제 시 이 작업의 중간 파일만 삭제하며 음원과 출력된 ISO는 삭제하지 않습니다.',
    'copyLog': '현재 보기 복사',
    'logSearchPlaceholder': '전체 로그 검색',
    'clearSearch': '검색 지우기',
    'exportLog': '전체 로그 남겨두기...',
    'logCopied': '로그를 복사했습니다',
    'logExported': '로그를 남겼습니다',
    'logExportFailed': '로그를 남기지 못했습니다',
    'onlyIssues': '문제만 표시',
    'noOutput': '출력 폴더가 아직 없습니다.',
    'selectSourceRequired': '먼저 Android 파일 브라우저에서 소스 폴더를 선택하세요.',
    'selectFinalRequired': '먼저 Android 파일 브라우저에서 출력 폴더를 선택하세요.',
    'selectExternalRequired': '먼저 Android 파일 브라우저에서 MLP 폴더를 선택하세요.',
    'exportFailed': '빌드는 완료되었지만 선택한 폴더로 남기지 못했습니다.',
    'runningConfirm': '작업이 진행 중입니다. 중지하고 종료할까요?',
    'stopAndExit': '중지하고 종료',
    'themeSystem': '테마: 시스템',
    'themeLight': '테마: 라이트',
    'themeDark': '테마: 다크',
    'statistics': '경과 시간 {hours}:{minutes}:{seconds} · 알림 {problems}',
    'logStarted': '처리 중: {0}',
    'logPcmStarted': '오디오 준비 중: {0}',
    'logPcmProgress': '오디오 준비 중: {0} ({1}%)',
    'logPcmFinished': '오디오 준비 완료. MLP 인코딩 시작: {0}',
    'logEncoded': 'MLP 인코딩 완료: {0}; {1} Hz / {2}비트 / {3}채널, {4}바이트',
    'logPcmError': '오디오 변환 메시지: {0}; {1}',
    'progressLabel': '진행률',
    'logLabel': '실행 로그',
    'logEmpty': '아직 로그가 없습니다.',
    'logEmptyIssues': '확인이 필요한 알림이 없습니다',
    'logEmptySearch': '일치하는 로그 없음',
    'diagnosticsLabel': '진단 정보',
    'unfinishedTitle': '미완료 빌드 발견',
    'unfinishedBody': '이어서 빌드하면 저장된 진행 상황을 검증해 사용합니다. 다시 만들면 이 작업의 중간 파일을 삭제하고 처음부터 시작합니다. 소스와 출력된 ISO는 삭제되지 않습니다.',
    'buildContinue': '이어서 빌드',
    'buildRestart': '다시 빌드',
    'retentionTitle': '빌드 미완료',
    'retentionBody':
        '이번 진행 상황을 저장해 나중에 이어서 할까요? 삭제하면 이 작업의 중간 파일만 제거되며 소스와 출력된 ISO는 유지됩니다.',
    'keepProgress': '진행 유지',
    'deleteProgress': '진행 삭제',
    'resultSuccess': '완료',
    'resultFailure': '실패',
    'profileLoaded': '프로필을 불러왔습니다',
    'profileSaved': '프로필을 저장했습니다',
    'profileSaveFailed': '프로필을 저장하지 못했습니다',
    'profileOpenFailed': '프로필을 읽을 수 없습니다',
    'profileInvalid': '프로필 JSON이 올바르지 않습니다',
    'storageHint': '시스템 설정에서 저장소 접근을 허용하세요.',
    'cancel': '취소',
    'tasksIdleHint': '준비가 되면 빌드를 시작하세요. 언제든지 중지할 수 있습니다.',
    'runningHint': '작업은 백그라운드에서 실행되며 UI는 계속 응답합니다.',
    'exportingOutput': 'ISO 쓰기 준비 중...',
    'exportProgress': 'ISO 쓰는 중 {done}/{total}',
    'verifyIsoProgress': 'ISO 검증 중 {done}/{total}',
    'finalizingOutput': '검증된 ISO 저장 중...',
    'cleaningWorkspace': '작업 공간 정리 중...',
    'sourceSpaceInsufficient':
        '내부 저장 공간이 부족하여 선택한 폴더를 준비할 수 없습니다. 공간을 확보한 뒤 다시 시도하세요.',
    'cleanupFailedRetained':
        '디스크는 내보냈지만 내부 정리에 실패했습니다. 작업 공간이 유지되었으므로 정리를 다시 시도할 수 있습니다.',
    'retryCleanup': '정리 다시 시도',
    'cleanupRetrying': '내부 정리를 다시 시도하는 중...',
    'cleanupInternalCaches': '내부 캐시/이전 복사본 정리...',
    'cleanupInternalCachesBody': '이전 버전이 남긴 재생성 가능한 앱 내부 데이터(SAF 소스 미러, 검증용 ISO 미러, 이전 내부 출력 폴더)만 삭제합니다. 권한을 부여한 폴더, 내보낸 ISO, 미완료 작업 공간은 삭제하지 않습니다. 이 항목은 빌드 종료 시의 일반 정리를 대신하지 않습니다.',
    'cleanupInternalCachesDone': '내부 캐시를 정리했습니다: {size}',
    'cleanupInternalCachesNothing': '정리할 내부 캐시가 없습니다',
    'cleanupInternalCachesFailed': '내부 캐시를 정리하지 못했습니다',
    'discardAndCleanup': '진행 삭제 및 정리...',
    'discardAndCleanupBody': '미완료 작업 공간과 재생성 가능한 앱 내부 데이터(SAF 소스 미러, 검증용 ISO 미러, 이전 내부 출력 폴더)를 삭제합니다. 권한을 부여한 폴더와 내보낸 ISO는 삭제하지 않습니다.',
    'discardAndCleanupAction': '삭제 및 정리',
    'discardAndCleanupDone': '진행을 삭제하고 내부 데이터를 정리했습니다: {size}',
    'discardAndCleanupNothing': '진행을 삭제했습니다. 정리할 내부 데이터가 없습니다',
    'discardAndCleanupFailed': '진행 삭제 또는 내부 데이터 정리에 실패했습니다',
    'progressPercent': '{percent}%',
    'settings': '설정',
    'sectionAppearance': '모양',
    'themeLabel': '테마',
    'dynamicColor': '동적 색상',
    'dynamicColorHint': '배경화면에 맞춰 앱 색상을 적용합니다',
    'dynamicColorUnavailable': 'Android 12 이상이 필요합니다',
    'sectionProduction': '제작',
    'sectionProfile': '설정 프로필',
    'profileHint': '모든 옵션을 JSON 파일로 저장하거나 불러옵니다',
    'sectionMaintenance': '저장 공간',
    'sectionFolders': '폴더',
    'sectionDisc': '디스크',
    'sectionFormat': '출력 형식',
    'sectionFonts': '메뉴 글꼴',
    'notSelected': '선택 안 됨',
    'choose': '선택',
    'clear': '지우기',
    'readyTitle': '제작 준비 완료',
    'readyBody': '폴더가 준비되었습니다. 옵션을 확인한 후 시작하세요.',
    'notReadyTitle': '몇 단계만 남았습니다',
    'notReadyBody': '아래 폴더를 선택하면 제작을 시작할 수 있습니다.',
    'modeMlpDesc': '무손실 압축, 더 작은 용량',
    'modeLpcmDesc': '비압축, 더 빠른 제작',
    'modeExternalDesc': '이미 있는 MLP 파일 사용',
    'statElapsed': '경과 시간',
    'statNotices': '알림',
    'logAll': '전체',
    'logFullscreen': '전체 화면',
    'openSettings': '설정 열기',
    'advancedHiddenHint':
        '그룹, 이미지 접두사, 메뉴 글꼴 등 고급 옵션이 숨겨져 있습니다. 설정에서 켤 수 있습니다.',
    'openProject': '프로젝트 페이지 열기',
    'copyLink': '링크 복사',
    'linkCopied': '링크를 복사했습니다',
    'coverDimHint': '값이 클수록 메뉴 배경의 앨범 표지가 어두워집니다.',
    'decrease': '줄이기',
    'increase': '늘리기',
    'developer': '개발자',
    'running': '제작 중',
    'runningLocked': '제작 중에는 설정이 잠깁니다.',
    'themeOptionSystem': '시스템',
    'themeOptionLight': '라이트',
    'themeOptionDark': '다크',
    'invalidBits': 'MLP 비트 깊이는 16, 20 또는 24, LPCM은 16 또는 24여야 합니다.',
    'invalidSampleRate': 'MLP 대상 샘플 레이트가 올바르지 않습니다.',
    'initFontError': '내장 메뉴 글꼴을 설치할 수 없습니다: {reason}',
    'initPathsError': '앱 전용 작업 디렉터리에 접근할 수 없습니다',
  });

  static AppStrings forCode(String code) {
    switch (code) {
      case 'zh-TW':
        return traditionalChinese;
      case 'en':
        return english;
      case 'ja':
        return japanese;
      case 'ko':
        return korean;
      default:
        return simplifiedChinese;
    }
  }

  String _text(String key) => _values[key] ?? english._values[key] ?? key;

  String capacitySummary(String size) =>
      _text('capacitySummary').replaceAll('{size}', size);

  String progressPercent(int percent) =>
      _text('progressPercent').replaceAll('{percent}', percent.toString());

  String _isoProgress(String key, int done, int total) =>
      _text(key)
          .replaceAll('{done}', done.toString())
          .replaceAll('{total}', total.toString());

  String exportProgress(int done, int total) =>
      _isoProgress('exportProgress', done, total);

  String verifyIsoProgress(int done, int total) =>
      _isoProgress('verifyIsoProgress', done, total);

  String cleanupInternalCachesDone(String size) =>
      _text('cleanupInternalCachesDone').replaceAll('{size}', size);

  String statistics(int seconds, int problems) {
    final hours = (seconds ~/ 3600).toString();
    final minutes = ((seconds ~/ 60) % 60).toString().padLeft(2, '0');
    final remainder = (seconds % 60).toString().padLeft(2, '0');
    return _text('statistics')
        .replaceAll('{hours}', hours)
        .replaceAll('{minutes}', minutes)
        .replaceAll('{seconds}', remainder)
        .replaceAll('{problems}', problems.toString());
  }

  String get logStarted => _text('logStarted');
  String get logPcmStarted => _text('logPcmStarted');
  String get logPcmProgress => _text('logPcmProgress');
  String get logPcmFinished => _text('logPcmFinished');
  String get logEncoded => _text('logEncoded');
  String get logPcmError => _text('logPcmError');

  String get appTitle => _text('appTitle');
  String get appTagline => _text('appTagline');
  String get tabSetup => _text('tabSetup');
  String get tabAudio => _text('tabAudio');
  String get tabMenu => _text('tabMenu');
  String get tabTask => _text('tabTask');
  String get setupSubtitle => _text('setupSubtitle');
  String get audioSubtitle => _text('audioSubtitle');
  String get menuSubtitle => _text('menuSubtitle');
  String get taskSubtitle => _text('taskSubtitle');
  String get language => _text('language');
  String get openProfile => _text('openProfile');
  String get saveProfile => _text('saveProfile');
  String get storageAccess => _text('storageAccess');
  String get discardProgress => _text('discardProgress');
  String get sectionStorage => _text('sectionStorage');
  String get sectionAdvanced => _text('sectionAdvanced');
  String get sectionEncoding => _text('sectionEncoding');
  String get sectionDiscMenu => _text('sectionDiscMenu');
  String get sectionStatus => _text('sectionStatus');
  String get sectionLog => _text('sectionLog');
  String get sectionActions => _text('sectionActions');
  String get sourceDir => _text('sourceDir');
  String get finalDir => _text('finalDir');
  String get discTitle => _text('discTitle');
  String get discCapacity => _text('discCapacity');
  String get capacityDvd5 => _text('capacityDvd5');
  String get capacityDvd9 => _text('capacityDvd9');
  String get capacityCustom => _text('capacityCustom');
  String get customBytes => _text('customBytes');
  String get showAdvanced => _text('showAdvanced');
  String get moreSettings => _text('moreSettings');
  String get authorCredits => _text('authorCredits');
  String get authorRole => _text('authorRole');
  String get authorBio => _text('authorBio');
  String get projectHome => _text('projectHome');
  String get flutterLicenses => _text('flutterLicenses');
  String get ffmpegLicenses => _text('ffmpegLicenses');
  String get bundledLicenses => _text('bundledLicenses');
  String get appInfo => _text('appInfo');

  String get updateCheck => _text('updateCheck');

  String get updateChecking => _text('updateChecking');

  String updateAvailable(String version) =>
      _text('updateAvailable').replaceAll('{version}', version);

  String updateUpToDate(String version) =>
      _text('updateUpToDate').replaceAll('{version}', version);

  String get updateCheckFailed => _text('updateCheckFailed');

  String get updateNetworkFailed => _text('updateNetworkFailed');

  String get updateClose => _text('updateClose');

  String updateCurrentVersion(String version) =>
      _text('updateCurrentVersion').replaceAll('{version}', version);

  String get updateDownload => _text('updateDownload');

  String get updateNotificationTitle => _text('updateNotificationTitle');

  String updateNotificationText(String version) =>
      _text('updateNotificationText').replaceAll('{version}', version);

  String updateDownloading(String version) =>
      _text('updateDownloading').replaceAll('{version}', version);

  String updateVerifying(String version) =>
      _text('updateVerifying').replaceAll('{version}', version);

  String get updateReadyTitle => _text('updateReadyTitle');

  String updateReadyText(String version) =>
      _text('updateReadyText').replaceAll('{version}', version);

  String get updateInstall => _text('updateInstall');

  String get updatePermissionRequired => _text('updatePermissionRequired');

  String get updateDownloadFailed => _text('updateDownloadFailed');

  String get updateRetry => _text('updateRetry');
  String get advancedSettingsHint => _text('advancedSettingsHint');
  String get advancedHint => _text('advancedHint');
  String get mlpNote => _text('mlpNote');
  String get lpcmNote => _text('lpcmNote');
  String get isoPrefix => _text('isoPrefix');
  String get groupTrackLimit => _text('groupTrackLimit');
  String get titleMode => _text('titleMode');
  String get titleModeHelp => _text('titleModeHelp');
  String get albumLimit => _text('albumLimit');
  String get keepTmp => _text('keepTmp');
  String get resumeHint => _text('resumeHint');
  String get browse => _text('browse');
  String get audioMode => _text('audioMode');
  String get modeMlp => _text('modeMlp');
  String get modeLpcm => _text('modeLpcm');
  String get modeExternal => _text('modeExternal');
  String get externalDir => _text('externalDir');
  String get externalDirHelp => _text('externalDirHelp');
  String get sampleRate => _text('sampleRate');
  String get bits => _text('bits');
  String get dither16 => _text('dither16');
  String get ditherHint => _text('ditherHint');
  String get makeMenu => _text('makeMenu');
  String get menuStills => _text('menuStills');
  String get menuHint => _text('menuHint');
  String get stillsHint => _text('stillsHint');
  String get tracksPerPage => _text('tracksPerPage');
  String get coverDim => _text('coverDim');
  String get norm => _text('norm');
  String get normPal => _text('normPal');
  String get normSecam => _text('normSecam');
  String get normNtsc => _text('normNtsc');
  String get fontSc => _text('fontSc');
  String get fontJp => _text('fontJp');
  String get fontKr => _text('fontKr');
  String get fontHelp => _text('fontHelp');
  String get actionBuild => _text('actionBuild');
  String get actionCancel => _text('actionCancel');
  String get actionOpenOutput => _text('actionOpenOutput');
  String get actionDiscard => _text('actionDiscard');
  String get actionStatus => _text('actionStatus');
  String get statusUnfinished => _text('statusUnfinished');
  String get statusNoUnfinished => _text('statusNoUnfinished');
  String get statusReady => _text('statusReady');
  String get statusRunning => _text('statusRunning');
  String get statusStopping => _text('statusStopping');
  String get statusDone => _text('statusDone');
  String get statusFailed => _text('statusFailed');
  String get statusCancelled => _text('statusCancelled');

  String get statusBuildFailed => _text('statusBuildFailed');

  String get cancelledHint => _text('cancelledHint');

  String get retentionCancelledTitle => _text('retentionCancelledTitle');

  String get retentionCancelledBody => _text('retentionCancelledBody');

  String get retentionFailedTitle => _text('retentionFailedTitle');

  String retentionFailedBody(String error) =>
      _text('retentionFailedBody').replaceAll('{error}', error);
  String get copyLog => _text('copyLog');
  String get logSearchPlaceholder => _text('logSearchPlaceholder');
  String get clearSearch => _text('clearSearch');
  String get exportLog => _text('exportLog');
  String get logCopied => _text('logCopied');
  String get logExported => _text('logExported');
  String get logExportFailed => _text('logExportFailed');
  String get onlyIssues => _text('onlyIssues');
  String get noOutput => _text('noOutput');
  String get selectSourceRequired => _text('selectSourceRequired');
  String get selectFinalRequired => _text('selectFinalRequired');
  String get selectExternalRequired => _text('selectExternalRequired');
  String get exportFailed => _text('exportFailed');

  String get exportingOutput => _text('exportingOutput');

  String get finalizingOutput => _text('finalizingOutput');

  String get cleaningWorkspace => _text('cleaningWorkspace');

  String get sourceSpaceInsufficient => _text('sourceSpaceInsufficient');

  String get cleanupFailedRetained => _text('cleanupFailedRetained');

  String get retryCleanup => _text('retryCleanup');

  String get cleanupRetrying => _text('cleanupRetrying');

  String get cleanupInternalCaches => _text('cleanupInternalCaches');

  String get cleanupInternalCachesBody => _text('cleanupInternalCachesBody');

  String get cleanupInternalCachesNothing =>
      _text('cleanupInternalCachesNothing');

  String get cleanupInternalCachesFailed =>
      _text('cleanupInternalCachesFailed');

  String get discardAndCleanup => _text('discardAndCleanup');

  String get discardAndCleanupBody => _text('discardAndCleanupBody');

  String get discardAndCleanupAction => _text('discardAndCleanupAction');

  String get discardAndCleanupNothing => _text('discardAndCleanupNothing');

  String get discardAndCleanupFailed => _text('discardAndCleanupFailed');

  String discardAndCleanupDone(String size) =>
      _text('discardAndCleanupDone').replaceAll('{size}', size);
  String get runningConfirm => _text('runningConfirm');
  String get stopAndExit => _text('stopAndExit');
  String get themeSystem => _text('themeSystem');
  String get themeLight => _text('themeLight');
  String get themeDark => _text('themeDark');
  String get progressLabel => _text('progressLabel');
  String get logLabel => _text('logLabel');
  String get logEmpty => _text('logEmpty');
  String get logEmptyIssues => _text('logEmptyIssues');
  String get logEmptySearch => _text('logEmptySearch');
  String get diagnosticsLabel => _text('diagnosticsLabel');
  String get unfinishedTitle => _text('unfinishedTitle');
  String get unfinishedBody => _text('unfinishedBody');
  String get buildContinue => _text('buildContinue');
  String get buildRestart => _text('buildRestart');
  String get retentionTitle => _text('retentionTitle');
  String get retentionBody => _text('retentionBody');
  String get keepProgress => _text('keepProgress');
  String get deleteProgress => _text('deleteProgress');
  String get resultSuccess => _text('resultSuccess');
  String get resultFailure => _text('resultFailure');
  String get profileLoaded => _text('profileLoaded');
  String get profileSaved => _text('profileSaved');
  String get profileSaveFailed => _text('profileSaveFailed');
  String get profileOpenFailed => _text('profileOpenFailed');
  String get profileInvalid => _text('profileInvalid');
  String get storageHint => _text('storageHint');
  String get cancel => _text('cancel');
  String get tasksIdleHint => _text('tasksIdleHint');
  String get runningHint => _text('runningHint');
  String get settings => _text('settings');
  String get sectionAppearance => _text('sectionAppearance');
  String get themeLabel => _text('themeLabel');
  String get dynamicColor => _text('dynamicColor');
  String get dynamicColorHint => _text('dynamicColorHint');
  String get dynamicColorUnavailable => _text('dynamicColorUnavailable');
  String get sectionProduction => _text('sectionProduction');
  String get sectionProfile => _text('sectionProfile');
  String get profileHint => _text('profileHint');
  String get sectionMaintenance => _text('sectionMaintenance');
  String get sectionFolders => _text('sectionFolders');
  String get sectionDisc => _text('sectionDisc');
  String get sectionFormat => _text('sectionFormat');
  String get sectionFonts => _text('sectionFonts');
  String get notSelected => _text('notSelected');
  String get choose => _text('choose');
  String get clear => _text('clear');
  String get readyTitle => _text('readyTitle');
  String get readyBody => _text('readyBody');
  String get notReadyTitle => _text('notReadyTitle');
  String get notReadyBody => _text('notReadyBody');
  String get modeMlpDesc => _text('modeMlpDesc');
  String get modeLpcmDesc => _text('modeLpcmDesc');
  String get modeExternalDesc => _text('modeExternalDesc');
  String get statElapsed => _text('statElapsed');
  String get statNotices => _text('statNotices');
  String get logAll => _text('logAll');
  String get logFullscreen => _text('logFullscreen');
  String get openSettings => _text('openSettings');
  String get advancedHiddenHint => _text('advancedHiddenHint');
  String get openProject => _text('openProject');
  String get copyLink => _text('copyLink');
  String get linkCopied => _text('linkCopied');
  String get coverDimHint => _text('coverDimHint');
  String get decrease => _text('decrease');
  String get increase => _text('increase');
  String get developer => _text('developer');
  String get running => _text('running');
  String get runningLocked => _text('runningLocked');
  String get themeOptionSystem => _text('themeOptionSystem');
  String get themeOptionLight => _text('themeOptionLight');
  String get themeOptionDark => _text('themeOptionDark');
  String get invalidBits => _text('invalidBits');
  String get invalidSampleRate => _text('invalidSampleRate');
  String initFontError(String reason) =>
      _text('initFontError').replaceAll('{reason}', reason);
  String get initPathsError => _text('initPathsError');
}
