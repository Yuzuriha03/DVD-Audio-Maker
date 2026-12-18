//! UI languages and the translation table.

use crate::native;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lang {
    Zh,
    ZhHant,
    En,
    Ja,
    Ko,
}

impl Lang {
    pub(crate) fn from_code(value: &str) -> Self {
        match value.trim().to_ascii_lowercase().as_str() {
            "zh" | "zh-cn" | "zh-hans" | "中文" | "简体中文" => Self::Zh,
            "zh-tw" | "zh-hant" | "zh-hk" | "zh-mo" | "繁體中文" | "繁体中文" => {
                Self::ZhHant
            }
            "en" | "en-us" | "en-gb" | "english" => Self::En,
            "ko" | "ko-kr" | "korean" | "한국어" => Self::Ko,
            "ja" | "ja-jp" | "japanese" | "日本語" => Self::Ja,
            _ => match native::default_ui_language() {
                1028 | 3076 | 5124 => Self::ZhHant,
                ui if ui & 0x3ff == 4 => Self::Zh,
                ui if ui & 0x3ff == 18 => Self::Ko,
                ui if ui & 0x3ff == 17 => Self::Ja,
                _ => Self::En,
            },
        }
    }
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::Zh => "zh-CN",
            Self::ZhHant => "zh-TW",
            Self::En => "en",
            Self::Ja => "ja",
            Self::Ko => "ko",
        }
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "The complete UI translation table keeps all language alternatives next to each key"
)]
pub(crate) fn tr(lang: Lang, key: &str) -> &'static str {
    if let Some(label) = crate::ui_text::ui_text(lang, key) {
        return label;
    }
    match lang {
        Lang::Ko => match key {
            "app_subtitle" => "음악으로 DVD-Audio 디스크 이미지 만들기",
            "advanced_hint" => {
                "처음 디스크를 만들 때는 이 설정으로 충분합니다. 임시 폴더, 메뉴 글꼴 등을 변경하려면 왼쪽의 고급 설정을 켜세요."
            }
            "profile" => "설정 프로필",
            "open" => "프로필 열기",
            "save" => "프로필 저장",
            "save_as" => "다른 이름으로 저장…",
            "advanced" => "고급 설정",
            "font_filter" => "글꼴 파일",
            "title_mode" => "타이틀 그룹 (album / one / 타이틀당 곡 수)",
            "album_limit" => "앨범 수 제한 (0 = 무제한)",
            "language" => "언어",
            "source" => "음원 경로",
            "final" => "출력 경로",
            "title" => "디스크 제목",
            "capacity" => "디스크 용량",
            "work_dir" => "임시 작업 경로",
            "iso_prefix" => "ISO 파일 이름 접두사",
            "group_limit" => "그룹당 곡 수",
            "cache" => "음원 검사 결과 재사용",
            "audio_mode" => "오디오 인코딩",
            "sample_rate" => "샘플 레이트",
            "bits" => "비트 깊이",
            "dither16" => "16-bit 출력 디더 (권장)",
            "menu" => "디스크 메뉴",
            "menu_enable" => "탐색 메뉴 만들기(앨범 색인 + 트랙 페이지)",
            "stills" => "재생 중 앨범 표지 표시",
            "tracks" => "페이지당 트랙 수(트랙 메뉴)",
            "cover" => "메뉴 배경 표지 어둡기 (%)",
            "norm" => "메뉴 비디오 표준",
            "norm_pal" => "PAL (중국, 유럽)",
            "norm_secam" => "SECAM (프랑스, 러시아)",
            "norm_ntsc" => "NTSC (한국, 미국, 일본)",
            "index" => "앨범 색인 기준",
            "font_sc" => "중국어 메뉴 글꼴",
            "font_jp" => "일본어 메뉴 글꼴",
            "font_kr" => "한국어 메뉴 글꼴",
            "tools" => "기타 설정",
            "author" => "디스크 제작 도구",
            "keep_tmp" => "임시 파일 유지",
            "keep_intermediate" => "중간 파일 유지",
            "keep_files" => "임시/중간 파일 유지",
            "loss_warn" => "길이 차이 경고 (초)",
            "loss_error" => "길이 차이 제한 (초)",
            "browse" => "찾아보기…",
            "start" => "기본 설정",
            "audio" => "오디오",
            "about" | "author_page_title" | "dialog_info_title" => "정보",
            "build" => "디스크 만들기",
            "cancel" => "작업 중지",
            "open_output" => "폴더에서 보기",
            "summary" => "작업 요약",
            "detail" => "상세 로그",
            "issues" => "문제만 표시",
            "live" => "실시간 갱신",
            "copy" => "현재 보기 복사",
            "export" => "전체 로그 내보내기…",
            "ready" => "준비됨",
            "ready_hint" => "음원 폴더와 출력 폴더를 선택한 다음 디스크 만들기를 누르세요.",
            "operation_section" => "작업 상태",
            "log_section" => "작업 로그",
            "statistics" => "경과 {0}:{1}:{2} · 알림 {3}",
            "running_confirm" => "작업이 진행 중입니다. 중지하고 종료할까요?",
            "log_found_audio" => "오디오 파일 {0}개를 찾았습니다. 곡 정보를 읽는 중입니다.",
            "log_resample_none" => {
                "음원 샘플 레이트가 설정과 일치하므로 리샘플링이 필요하지 않습니다."
            }
            "log_resample_count" => "{0}곡의 샘플 레이트를 변환해야 합니다.",
            "log_cache_metadata" => "음원 검사 캐시: {0}개 재사용, {1}개 재검사.",
            "log_cache_verified" => "디코딩 검사 캐시: {0}개 재사용, {1}개 재검사.",
            "log_encoding" => "MLP 오디오 인코딩 중: {0}",
            "log_lpcm" => "LPCM: {0}",
            "log_author_disc" => "디스크 {0} 제작 중.",
            "log_loaded_tracks" => "{0}곡을 불러왔습니다. 디스크를 계획하는 중입니다.",
            "log_total_tracks" => "{0}곡의 음원 검사를 완료했습니다.",
            "log_report_written" => "음원 검사 보고서 저장됨: {0}",
            "log_manifest_written" => "음원 목록 생성됨: {0}",
            "log_warning_prefix" => "경고: ",
            "log_error_prefix" => "오류: ",
            "loaded" => "프로필을 불러왔습니다.",
            "saved" => "프로필 저장됨: ",
            "profile_missing" => "프로필이 없습니다: ",
            "profile_error" => "프로필을 불러올 수 없습니다: ",
            "started_build" => "음원 검사, 디스크 제작 및 출력 검증 중…",
            "done" => "작업이 완료되었습니다.",
            "failed" => "작업이 실패했습니다.",
            "cancelled" => "작업이 취소되었습니다.",
            "stopping" => "작업을 중지하는 중입니다. 잠시 기다려 주세요…",
            "cancelled_detail" => {
                "작업이 취소되었습니다. 완료되지 않은 진행 상태는 유지되었습니다. 제작을 계속하거나 이 작업의 중간 파일을 삭제할 수 있습니다. 음원과 출력된 ISO 파일에는 영향을 주지 않습니다."
            }
            "failed_build" => "제작 실패",
            "json_filter" => "JSON 설정 프로필",
            "text_filter" => "텍스트 로그",
            "all_filter" => "모든 파일",
            "export_failed" => "로그를 저장할 수 없습니다: ",
            "log_started" => "처리 중: {0}",
            "log_pcm_started" => "오디오 준비 중: {0}",
            "log_pcm_progress" => "오디오 준비 중: {0} ({1}%)",
            "log_pcm_finished" => "오디오 준비 완료. MLP 인코딩 시작: {0}",
            "log_encoded" => "MLP 인코딩 완료: {0}; {1} Hz / {2}비트 / {3}채널, {4}바이트",
            "log_pcm_error" => "오디오 변환 메시지: {0}; {1}",
            "import" => "기존 MLP 파일 가져오기",
            "import_folder" => "MLP 파일 경로",
            "custom" => "사용자 지정 용량",
            "custom_bytes" => "사용자 지정 용량 (바이트)",
            "no_output" => "출력 폴더가 아직 없습니다.",
            "language_zh" => "简体中文",
            "language_zh_hant" => "繁體中文",
            "language_en" => "English",
            "language_ja" => "日本語",
            "language_ko" => "한국어",
            "mlp" => "MLP 인코딩",
            "lpcm" => "LPCM 인코딩",
            "dvd5" => "DVD5 (4.7 GB)",
            "dvd9" => "DVD9 (8.5 GB)",
            "import_note" => {
                "MLP는 무손실 압축을, LPCM은 비압축 방식을 사용합니다. MLP 파일을 가져오려면 음원 폴더 구조와 일치하는 폴더를 선택하세요."
            }
            "mlp_note" => {
                "MLP는 무손실 압축으로 대부분의 DVD-Audio 프로젝트에 적합합니다. 샘플 레이트와 비트 깊이는 아래 설정을 따릅니다."
            }
            "lpcm_note" => {
                "LPCM은 오디오를 압축하지 않고 저장합니다. 빠르지만 디스크 공간을 더 사용하므로 선택한 용량이 충분한지 확인하세요."
            }
            "invalid_sample_rate" => "MLP 대상 샘플 레이트가 올바르지 않습니다.",
            "invalid_bits" => "MLP 비트 깊이는 16, 20 또는 24, LPCM은 16 또는 24여야 합니다.",
            "author_name" => "Yuzuriha03",
            "author_role" => "독립 개발자 · 프로젝트 유지관리자",
            "author_version" => "DVD-Audio Maker",
            "check_updates" => "업데이트 확인",
            "checking_updates" => "확인 중…",
            "update_available_title" => "새 버전 있음",
            "update_available_message" => {
                "새 버전이 있습니다: {0}. 이 PC용 Windows 실행 파일(.exe)을 다운로드하여 확인한 뒤 교체하고 다시 시작할까요?"
            }
            "update_download" => "다운로드",
            "update_later" => "나중에",
            "update_downloading" => "업데이트 {0} 다운로드 중…",
            "update_verifying" => "{0} 검증 중…",
            "update_applying" => "업데이트를 적용하고 다시 시작하는 중…",
            "update_busy_wait" => {
                "작업이 실행 중입니다. 현재 작업이 끝난 뒤 업데이트를 적용하세요."
            }
            "update_saved_readonly" => {
                "프로그램 폴더가 읽기 전용입니다. 검증된 새 .exe 파일을 다음 위치에 저장했습니다:\n{0}\n\n기존 .exe 파일을 수동으로 교체해 주세요."
            }
            "update_download_failed" => "업데이트 다운로드 실패: {0}",
            "update_cancelled" => "업데이트 다운로드가 취소되었습니다.",
            "update_open_folder" => "폴더 열기",
            "update_open_failed" => "업데이트 다운로드를 시작할 수 없습니다: {0}",
            "update_none" => "사용 가능한 업데이트가 없습니다.",
            "update_failed" => "업데이트 확인 실패: {0}",
            "update_network_failed" => {
                "업데이트 서버에 연결할 수 없습니다. 네트워크를 확인한 후 다시 시도하세요.\n{0}"
            }
            "dialog_ok" => "확인",
            "dialog_close" => "닫기",
            "dialog_error_title" => "오류",
            "dialog_warning_title" => "경고",
            "author_bio" => {
                "DVD-Audio Maker의 제작자입니다. Rust 코어와 Windows 및 Android 클라이언트를 개발하고 유지관리합니다."
            }
            "project_home" => "프로젝트 홈",
            "project_url" => "https://github.com/Yuzuriha03/DVD-Audio-Maker",
            "author_licenses" => "포함 라이선스",
            "source_preparation_cancelled" => "음원 준비가 취소되었습니다.",
            "author_license_hint" => {
                "라이선스와 타사 고지가 내장되어 있으며 포함 라이선스 창에서 읽을 수 있습니다."
            }
            "open_project" => "프로젝트 홈 열기",
            "open_licenses" => "포함 라이선스 보기",
            "open_ffmpeg_license" => "FFmpeg 라이선스 보기",
            "licenses_missing" => "내장 라이선스 콘텐츠를 찾을 수 없습니다.",
            "invalid_integer" => "{0}에서 {1} 사이의 정수를 입력하세요.",
            "invalid_nonnegative" => "0 이상의 유한한 수를 입력하세요.",
            "invalid_title_mode" => "타이틀 그룹은 album, one 또는 양의 정수여야 합니다.",
            "invalid_album_limit" => "0 이상의 정수를 입력하거나 비워 두세요.",
            "select_profile" => "JSON 프로필 선택",
            "select_log" => "로그 저장",
            "copy_ok" => "로그를 클립보드에 복사했습니다.",
            "external_tools" => {
                "필요한 미디어 구성 요소와 Noto CJK 메뉴 글꼴이 포함되어 있습니다. FFmpeg 또는 외부 MLP 인코더를 설치할 필요가 없습니다."
            }
            _ => "",
        },
        Lang::Zh => match key {
            "app_subtitle" => "把音乐制作成 DVD-Audio 光盘镜像",
            "advanced_hint" => {
                "在左侧开启“高级设置”可更改临时目录、ISO 前缀和菜单字体。菜单字体默认使用内置 Noto CJK。"
            }
            "profile" => "设置方案",
            "open" => "打开方案",
            "save" => "保存方案",
            "save_as" => "另存方案",
            "advanced" => "高级设置",
            "font_filter" => "字体文件",
            "title_mode" => "标题分组（album / one / 每组曲数）",
            "album_limit" => "限制专辑数量（0 表示不限）",
            "language" => "语言",
            "source" => "音源路径",
            "final" => "成品保存路径",
            "title" => "光盘名称",
            "capacity" => "光盘容量",
            "work_dir" => "临时工作路径",
            "iso_prefix" => "镜像文件名前缀",
            "group_limit" => "每组最多曲目",
            "cache" => "复用检查结果",
            "audio_mode" => "音频编码方式",
            "sample_rate" => "采样率",
            "bits" => "音频位深",
            "dither16" => "16-bit 输出抖动（推荐）",
            "menu" => "光盘菜单",
            "menu_enable" => "创建导航菜单（专辑索引 + 曲目页）",
            "stills" => "播放曲目时显示专辑封面",
            "tracks" => "每页曲目数（选曲菜单）",
            "cover" => "菜单背景封面暗化 (%)",
            "norm" => "菜单视频制式",
            "norm_pal" => "PAL（中国、欧洲）",
            "norm_secam" => "SECAM（法国、俄罗斯）",
            "norm_ntsc" => "NTSC（美国、日本）",
            "index" => "专辑目录启用门槛",
            "font_sc" => "中文菜单字体",
            "font_jp" => "日文菜单字体",
            "font_kr" => "韩文菜单字体",
            "tools" => "其他设置",
            "author" => "光盘制作工具",
            "keep_tmp" => "保留临时文件",
            "keep_intermediate" => "保留制作中间文件",
            "keep_files" => "保留临时/中间文件",
            "loss_warn" => "时长差异提醒 (秒)",
            "loss_error" => "时长差异上限 (秒)",
            "browse" => "浏览…",
            "start" => "基本设置",
            "audio" => "音频编码",
            "about" | "author_page_title" => "关于",
            "build" => "开始制作",
            "cancel" => "停止任务",
            "open_output" => "在文件夹中显示",
            "summary" => "任务摘要",
            "detail" => "详细日志",
            "issues" => "只看提醒",
            "live" => "实时更新",
            "copy" => "复制当前内容",
            "export" => "导出详细日志…",
            "ready" => "准备就绪",
            "ready_hint" => "选择音源和成品位置，然后点击“开始制作”。",
            "operation_section" => "任务状态",
            "log_section" => "活动日志",
            "statistics" => "用时 {0}:{1}:{2} · 提醒 {3}",
            "running_confirm" => "任务仍在运行。要停止任务并退出吗？",
            "log_found_audio" => "发现 {0} 个音频文件，正在读取曲目信息。",
            "log_resample_none" => "音源采样率符合设置，无需重采样。",
            "log_resample_count" => "有 {0} 首音频需要调整采样率。",
            "log_cache_metadata" => "音源检查缓存：复用 {0} 首，重新检查 {1} 首。",
            "log_cache_verified" => "解码检查缓存：复用 {0} 首，重新检查 {1} 首。",
            "log_encoding" => "正在进行 MLP 无损编码：{0}",
            "log_lpcm" => "LPCM：{0}",
            "log_author_disc" => "正在制作第 {0} 张光盘。",
            "log_loaded_tracks" => "已读取 {0} 首曲目，开始规划光盘。",
            "log_total_tracks" => "已完成 {0} 首音频检查。",
            "log_report_written" => "音源检查报告已保存：{0}",
            "log_manifest_written" => "音源清单已生成：{0}",
            "log_warning_prefix" => "提醒：",
            "log_error_prefix" => "错误：",
            "loaded" => "方案已加载。",
            "saved" => "方案已保存：",
            "profile_missing" => "方案文件不存在：",
            "profile_error" => "方案无法加载：",
            "started_build" => "正在检查音源、制作光盘并验证成品…",
            "done" => "任务完成。",
            "failed" => "任务失败。",
            "cancelled" => "任务已取消。",
            "stopping" => "正在停止任务，请稍候…",
            "cancelled_detail" => {
                "任务已取消。未完成的进度已保留；你可以选择继续制作，或删除本次任务的中间文件。音源和已输出的 ISO 不受影响。"
            }
            "failed_build" => "制作失败",
            "json_filter" => "JSON 设置方案",
            "text_filter" => "文本日志",
            "all_filter" => "所有文件",
            "export_failed" => "日志保存失败：",
            "log_started" => "开始处理：{0}",
            "log_pcm_started" => "正在准备音频：{0}",
            "log_pcm_progress" => "正在准备音频：{0}（{1}%）",
            "log_pcm_finished" => "音频准备完成，开始 MLP 编码：{0}",
            "log_encoded" => "MLP 编码完成：{0}；{1} Hz / {2} 位 / {3} 声道，{4} 字节",
            "log_pcm_error" => "音频转换提示：{0}；{1}",
            "import" => "导入现有 MLP 文件",
            "import_folder" => "MLP 文件路径",
            "custom" => "自定义容量",
            "custom_bytes" => "自定义容量 (字节)",
            "no_output" => "尚未找到成品路径，请先完成制作。",
            "language_zh" => "简体中文",
            "language_zh_hant" => "繁體中文",
            "language_en" => "English",
            "language_ja" => "日本語",
            "language_ko" => "한국어",
            "mlp" => "MLP 编码",
            "lpcm" => "LPCM 编码",
            "dvd5" => "DVD5 (4.7 GB)",
            "dvd9" => "DVD9 (8.5 GB)",
            "import_note" => {
                "MLP 无损压缩、占用较小；LPCM 不压缩。导入现有 MLP 时，选择与音源目录结构对应的路径。"
            }
            "mlp_note" => {
                "MLP 编码会进行无损压缩，适合大多数 DVD-Audio 制作。采样率和位深按下方设置处理。"
            }
            "lpcm_note" => "LPCM 不压缩音频，速度较快但占用空间更大。请确认光盘容量足够。",
            "invalid_sample_rate" => "MLP 目标采样率无效。",
            "invalid_bits" => "MLP 位深必须为 16、20 或 24；LPCM 位深必须为 16 或 24。",
            "author_name" => "Yuzuriha03",
            "author_role" => "独立开发者 · 项目维护者",
            "author_version" => "DVD-Audio Maker",
            "check_updates" => "检查更新",
            "checking_updates" => "正在检查…",
            "update_available_title" => "发现新版本",
            "update_available_message" => {
                "发现新版本 {0}。是否下载并校验适用于此电脑的 Windows 可执行程序（.exe），然后自动替换并重启？"
            }
            "update_download" => "下载",
            "update_later" => "稍后",
            "update_downloading" => "正在下载更新 {0}…",
            "update_verifying" => "正在校验 {0}…",
            "update_applying" => "正在替换并重启…",
            "update_busy_wait" => "当前有任务正在运行，请等待任务完成后再更新并重启。",
            "update_saved_readonly" => {
                "程序所在目录只读，已将校验通过的新版 .exe 保存到：\n{0}\n\n请手动替换原有 .exe 文件。"
            }
            "update_download_failed" => "下载或更新失败：{0}",
            "update_cancelled" => "已取消下载更新。",
            "update_open_folder" => "打开所在文件夹",
            "update_open_failed" => "无法启动更新下载：{0}",
            "update_none" => "当前没有可用更新。",
            "update_failed" => "检查更新失败：{0}",
            "update_network_failed" => "无法连接更新服务器，请检查网络后重试。\n{0}",
            "dialog_ok" => "确定",
            "dialog_close" => "关闭",
            "dialog_error_title" => "错误",
            "dialog_warning_title" => "警告",
            "dialog_info_title" => "提示",
            "author_bio" => {
                "DVD-Audio Maker 的作者，负责 Rust 核心、Windows 与 Android 客户端的开发与维护。"
            }
            "project_home" => "项目主页",
            "project_url" => "https://github.com/Yuzuriha03/DVD-Audio-Maker",
            "author_licenses" => "随包许可",
            "source_preparation_cancelled" => "音源准备已取消。",
            "author_license_hint" => "许可证与第三方声明已内置，可在“随包许可”窗口中阅读。",
            "open_project" => "打开项目主页",
            "open_licenses" => "查看随包许可",
            "open_ffmpeg_license" => "查看 FFmpeg 许可证",
            "licenses_missing" => "未找到内置许可证内容。",
            "invalid_integer" => "请输入 {0} 至 {1} 的整数。",
            "invalid_nonnegative" => "请输入非负有限数值。",
            "invalid_title_mode" => "标题分组规则须为 album、one 或正整数。",
            "invalid_album_limit" => "请输入非负整数，或留空。",
            "select_profile" => "选择 JSON 方案",
            "select_log" => "保存日志",
            "copy_ok" => "日志已复制到剪贴板。",
            "external_tools" => {
                "随包提供所需的媒体组件和 Noto CJK 菜单字体，无需安装 FFmpeg 或外部 MLP 编码器。"
            }
            _ => "",
        },
        Lang::ZhHant => match key {
            "app_subtitle" => "把音樂製作成 DVD-Audio 光碟映像",
            "advanced_hint" => {
                "在左側開啟「進階設定」可變更暫存目錄、ISO 前綴與選單字型。選單字型預設使用內建 Noto CJK。"
            }
            "profile" => "設定方案",
            "open" => "開啟方案",
            "save" => "儲存方案",
            "save_as" => "另存方案",
            "advanced" => "進階設定",
            "font_filter" => "字型檔案",
            "title_mode" => "標題分組（album / one / 每組曲數）",
            "album_limit" => "限制專輯數量（0 表示不限）",
            "language" => "語言",
            "source" => "音源路徑",
            "final" => "成品儲存路徑",
            "title" => "光碟名稱",
            "capacity" => "光碟容量",
            "work_dir" => "暫存工作路徑",
            "iso_prefix" => "映像檔案名前綴",
            "group_limit" => "每組最多曲目",
            "cache" => "重用檢查結果",
            "audio_mode" => "音訊編碼方式",
            "sample_rate" => "取樣率",
            "bits" => "音訊位元深度",
            "dither16" => "16-bit 輸出抖動（建議）",
            "menu" => "光碟選單",
            "menu_enable" => "建立導覽選單（專輯索引 + 曲目頁）",
            "stills" => "播放曲目時顯示專輯封面",
            "tracks" => "每頁曲目數（選曲選單）",
            "cover" => "選單背景封面暗化 (%)",
            "norm" => "選單視訊標準",
            "norm_pal" => "PAL（中國、歐洲）",
            "norm_secam" => "SECAM（法國、俄羅斯）",
            "norm_ntsc" => "NTSC（美國、日本）",
            "index" => "專輯目錄啟用門檻",
            "font_sc" => "中文選單字型",
            "font_jp" => "日文選單字型",
            "font_kr" => "韓文選單字型",
            "tools" => "其他設定",
            "author" => "光碟製作工具",
            "keep_tmp" => "保留暫存檔案",
            "keep_intermediate" => "保留製作中間檔案",
            "keep_files" => "保留暫存/中間檔案",
            "loss_warn" => "時長差異提醒 (秒)",
            "loss_error" => "時長差異上限 (秒)",
            "browse" => "瀏覽…",
            "start" => "基本設定",
            "audio" => "音訊編碼",
            "about" | "author_page_title" => "關於",
            "build" => "開始製作",
            "cancel" => "停止任務",
            "open_output" => "在資料夾中顯示",
            "summary" => "任務摘要",
            "detail" => "詳細日誌",
            "issues" => "只看提醒",
            "live" => "即時更新",
            "copy" => "複製目前內容",
            "export" => "匯出詳細日誌…",
            "ready" => "準備就緒",
            "ready_hint" => "選擇音源和成品位置，然後按一下「開始製作」。",
            "operation_section" => "任務狀態",
            "log_section" => "活動日誌",
            "statistics" => "用時 {0}:{1}:{2} · 提醒 {3}",
            "running_confirm" => "任務仍在執行。要停止任務並結束嗎？",
            "log_found_audio" => "發現 {0} 個音訊檔案，正在讀取曲目資訊。",
            "log_resample_none" => "音源取樣率符合設定，無需重取樣。",
            "log_resample_count" => "有 {0} 首音訊需要調整取樣率。",
            "log_cache_metadata" => "音源檢查快取：重用 {0} 首，重新檢查 {1} 首。",
            "log_cache_verified" => "解碼檢查快取：重用 {0} 首，重新檢查 {1} 首。",
            "log_encoding" => "正在進行 MLP 無損編碼：{0}",
            "log_lpcm" => "LPCM：{0}",
            "log_author_disc" => "正在製作第 {0} 張光碟。",
            "log_loaded_tracks" => "已讀取 {0} 首曲目，開始規劃光碟。",
            "log_total_tracks" => "已完成 {0} 首音訊檢查。",
            "log_report_written" => "音源檢查報告已儲存：{0}",
            "log_manifest_written" => "音源清單已生成：{0}",
            "log_warning_prefix" => "提醒：",
            "log_error_prefix" => "錯誤：",
            "loaded" => "方案已載入。",
            "saved" => "方案已儲存：",
            "profile_missing" => "方案檔案不存在：",
            "profile_error" => "方案無法載入：",
            "started_build" => "正在檢查音源、製作光碟並驗證成品…",
            "done" => "任務完成。",
            "failed" => "任務失敗。",
            "cancelled" => "任務已取消。",
            "stopping" => "正在停止任務，請稍候…",
            "cancelled_detail" => {
                "任務已取消。未完成的進度已保留；你可以選擇繼續製作，或刪除本次任務的中間檔案。音源和已輸出的 ISO 不會受到影響。"
            }
            "failed_build" => "製作失敗",
            "json_filter" => "JSON 設定方案",
            "text_filter" => "文字日誌",
            "all_filter" => "所有檔案",
            "export_failed" => "日誌儲存失敗：",
            "log_started" => "開始處理：{0}",
            "log_pcm_started" => "正在準備音訊：{0}",
            "log_pcm_progress" => "正在準備音訊：{0}（{1}%）",
            "log_pcm_finished" => "音訊準備完成，開始 MLP 編碼：{0}",
            "log_encoded" => "MLP 編碼完成：{0}；{1} Hz / {2} 位 / {3} 聲道，{4} 位元組",
            "log_pcm_error" => "音訊轉換提示：{0}；{1}",
            "import" => "匯入現有 MLP 檔案",
            "import_folder" => "MLP 檔案路徑",
            "custom" => "自訂容量",
            "custom_bytes" => "自訂容量 (位元組)",
            "no_output" => "尚未找到成品路徑，請先完成製作。",
            "language_zh" => "简体中文",
            "language_zh_hant" => "繁體中文",
            "language_en" => "English",
            "language_ja" => "日本語",
            "language_ko" => "한국어",
            "mlp" => "MLP 編碼",
            "lpcm" => "LPCM 編碼",
            "dvd5" => "DVD5 (4.7 GB)",
            "dvd9" => "DVD9 (8.5 GB)",
            "import_note" => {
                "MLP 無損壓縮、佔用較小；LPCM 不壓縮。匯入現有 MLP 時，選擇與音源目錄結構對應的路徑。"
            }
            "mlp_note" => {
                "MLP 編碼會進行無損壓縮，適合大多數 DVD-Audio 製作。取樣率和位元深度按下方設定處理。"
            }
            "lpcm_note" => "LPCM 不壓縮音訊，速度較快但佔用空間更大。請確認光碟容量足夠。",
            "invalid_sample_rate" => "MLP 目標取樣率無效。",
            "invalid_bits" => "MLP 位元深度必須為 16、20 或 24；LPCM 位元深度必須為 16 或 24。",
            "author_name" => "Yuzuriha03",
            "author_role" => "獨立開發者 · 專案維護者",
            "author_version" => "DVD-Audio Maker",
            "check_updates" => "檢查更新",
            "checking_updates" => "正在檢查…",
            "update_available_title" => "發現新版本",
            "update_available_message" => {
                "發現新版本 {0}。是否下載並校驗適用於這台電腦的 Windows 可執行檔（.exe），然後自動替換並重新啟動？"
            }
            "update_download" => "下載",
            "update_later" => "稍後",
            "update_downloading" => "正在下載更新 {0}…",
            "update_verifying" => "正在校驗 {0}…",
            "update_applying" => "正在替換並重新啟動…",
            "update_busy_wait" => "目前有工作正在執行，請等待完成後再更新並重新啟動。",
            "update_saved_readonly" => {
                "程式所在資料夾為唯讀，已將通過校驗的新版 .exe 儲存至：\n{0}\n\n請手動替換原有的 .exe 檔案。"
            }
            "update_download_failed" => "下載或更新失敗：{0}",
            "update_cancelled" => "已取消下載更新。",
            "update_open_folder" => "開啟所在資料夾",
            "update_open_failed" => "無法啟動更新下載：{0}",
            "update_none" => "目前沒有可用更新。",
            "update_failed" => "檢查更新失敗：{0}",
            "update_network_failed" => "無法連線至更新伺服器，請檢查網路後重試。\n{0}",
            "dialog_ok" => "確定",
            "dialog_close" => "關閉",
            "dialog_error_title" => "錯誤",
            "dialog_warning_title" => "警告",
            "dialog_info_title" => "提示",
            "author_bio" => {
                "DVD-Audio Maker 的作者，負責 Rust 核心、Windows 與 Android 用戶端的開發與維護。"
            }
            "project_home" => "專案首頁",
            "project_url" => "https://github.com/Yuzuriha03/DVD-Audio-Maker",
            "author_licenses" => "隨包授權",
            "source_preparation_cancelled" => "音源準備已取消。",
            "author_license_hint" => "授權與第三方聲明已內建，可在「隨包授權」視窗中閱讀。",
            "open_project" => "開啟專案首頁",
            "open_licenses" => "查看隨包授權",
            "open_ffmpeg_license" => "查看 FFmpeg 授權",
            "licenses_missing" => "找不到內建授權內容。",
            "invalid_integer" => "請輸入 {0} 至 {1} 的整數。",
            "invalid_nonnegative" => "請輸入非負有限數值。",
            "invalid_title_mode" => "標題分組規則須為 album、one 或正整數。",
            "invalid_album_limit" => "請輸入非負整數，或留空。",
            "select_profile" => "選擇 JSON 方案",
            "select_log" => "儲存日誌",
            "copy_ok" => "日誌已複製到剪貼簿。",
            "external_tools" => {
                "隨包提供所需的媒體元件與 Noto CJK 選單字型，無需安裝 FFmpeg 或外部 MLP 編碼器。"
            }
            _ => "",
        },
        Lang::En => match key {
            "app_subtitle" => "Create DVD-Audio disc images from your music",
            "advanced_hint" => {
                "Use Advanced settings in the sidebar to change the temporary folder, ISO prefix, and menu fonts. The built-in Noto CJK font is used by default."
            }
            "profile" => "Settings profile",
            "open" => "Open profile",
            "save" => "Save profile",
            "save_as" => "Save as…",
            "advanced" => "Advanced settings",
            "font_filter" => "Font files",
            "title_mode" => "Title grouping (album / one / tracks per title)",
            "album_limit" => "Album limit (0 = unlimited)",
            "language" => "Language",
            "source" => "Source path",
            "final" => "Output path",
            "title" => "Disc title",
            "capacity" => "Disc capacity",
            "work_dir" => "Temporary work path",
            "iso_prefix" => "ISO filename prefix",
            "group_limit" => "Tracks per group",
            "cache" => "Reuse source checks",
            "audio_mode" => "Audio encoding",
            "sample_rate" => "Sample rate",
            "bits" => "Bit depth",
            "dither16" => "16-bit output dither (recommended)",
            "menu" => "Disc menu",
            "menu_enable" => "Create navigation menus (album index + track pages)",
            "stills" => "Show album cover during playback",
            "tracks" => "Tracks per page (track menu)",
            "cover" => "Menu background cover dimming (%)",
            "norm" => "Menu video standard",
            "norm_pal" => "PAL (China, Europe)",
            "norm_secam" => "SECAM (France, Russia)",
            "norm_ntsc" => "NTSC (US, Japan)",
            "index" => "Album index threshold",
            "font_sc" => "Chinese menu font",
            "font_jp" => "Japanese menu font",
            "font_kr" => "Korean menu font",
            "tools" => "Other settings",
            "author" => "Disc author",
            "keep_tmp" => "Keep temporary files",
            "keep_intermediate" => "Keep intermediate files",
            "keep_files" => "Keep temp/intermediate files",
            "loss_warn" => "Duration warning (seconds)",
            "loss_error" => "Duration limit (seconds)",
            "browse" => "Browse…",
            "start" => "Basic settings",
            "audio" => "Audio",
            "about" | "author_page_title" => "About",
            "build" => "Build discs",
            "cancel" => "Stop task",
            "open_output" => "Show in folder",
            "summary" => "Task summary",
            "detail" => "Detailed log",
            "issues" => "Problems only",
            "live" => "Live update",
            "copy" => "Copy current view",
            "export" => "Export full log…",
            "ready" => "Ready",
            "ready_hint" => "Choose a source and output folder, then select Build discs.",
            "operation_section" => "Task status",
            "log_section" => "Activity log",
            "statistics" => "Elapsed {0}:{1}:{2} · Notices {3}",
            "running_confirm" => "A task is still running. Stop it and exit?",
            "log_found_audio" => "Found {0} audio files. Reading track information.",
            "log_resample_none" => {
                "Source sample rates match the selected settings; no resampling is needed."
            }
            "log_resample_count" => "{0} tracks need sample-rate conversion.",
            "log_cache_metadata" => "Source-check cache: reused {0}; inspected again {1}.",
            "log_cache_verified" => "Decode-check cache: reused {0}; checked again {1}.",
            "log_encoding" => "Encoding MLP audio: {0}",
            "log_lpcm" => "LPCM: {0}",
            "log_author_disc" => "Building disc {0}.",
            "log_loaded_tracks" => "Loaded {0} tracks. Planning discs.",
            "log_total_tracks" => "Completed source checks for {0} tracks.",
            "log_report_written" => "Source-check report saved: {0}",
            "log_manifest_written" => "Source manifest created: {0}",
            "log_warning_prefix" => "Warning: ",
            "log_error_prefix" => "Error: ",
            "loaded" => "Profile loaded.",
            "saved" => "Profile saved: ",
            "profile_missing" => "Profile does not exist: ",
            "profile_error" => "Profile could not be loaded: ",
            "started_build" => "Checking the source, building discs, and verifying the output…",
            "done" => "Task completed.",
            "failed" => "Task failed.",
            "cancelled" => "Task cancelled.",
            "stopping" => "Stopping the task. Please wait…",
            "cancelled_detail" => {
                "Task cancelled. The unfinished progress was kept. You can continue production or delete this task's intermediate files. Source audio and published ISO files are not affected."
            }
            "failed_build" => "Production failed",
            "json_filter" => "JSON settings profiles",
            "text_filter" => "Text logs",
            "all_filter" => "All files",
            "export_failed" => "Could not save the log: ",
            "log_started" => "Processing: {0}",
            "log_pcm_started" => "Preparing audio: {0}",
            "log_pcm_progress" => "Preparing audio: {0} ({1}%)",
            "log_pcm_finished" => "Audio ready. Starting MLP encoding: {0}",
            "log_encoded" => {
                "MLP encoding completed: {0}; {1} Hz / {2} bit / {3} channels, {4} bytes"
            }
            "log_pcm_error" => "Audio conversion message: {0}; {1}",
            "import" => "Import existing MLP files",
            "import_folder" => "MLP file path",
            "custom" => "Custom capacity",
            "custom_bytes" => "Custom capacity (bytes)",
            "no_output" => "The output folder does not exist yet.",
            "language_zh" => "简体中文",
            "language_zh_hant" => "繁體中文",
            "language_en" => "English",
            "language_ja" => "日本語",
            "language_ko" => "한국어",
            "mlp" => "MLP encoding",
            "lpcm" => "LPCM encoding",
            "dvd5" => "DVD5 (4.7 GB)",
            "dvd9" => "DVD9 (8.5 GB)",
            "import_note" => {
                "MLP uses lossless compression; LPCM is uncompressed. To import MLP files, select a folder matching your source folder structure."
            }
            "mlp_note" => {
                "MLP uses lossless compression and is suitable for most DVD-Audio projects. The sample rate and bit depth follow the settings below."
            }
            "lpcm_note" => {
                "LPCM stores uncompressed audio. It is quick, but uses more disc space; make sure the selected capacity is sufficient."
            }
            "invalid_sample_rate" => "The MLP target sample rate is invalid.",
            "invalid_bits" => {
                "MLP bit depth must be 16, 20, or 24; LPCM bit depth must be 16 or 24."
            }
            "author_name" => "Yuzuriha03",
            "author_role" => "Independent developer · project maintainer",
            "author_version" => "DVD-Audio Maker",
            "check_updates" => "Check for updates",
            "checking_updates" => "Checking…",
            "update_available_title" => "Update available",
            "update_available_message" => {
                "Version {0} is available. Download and verify the Windows executable (.exe), then replace it and restart?"
            }
            "update_download" => "Download",
            "update_later" => "Later",
            "update_downloading" => "Downloading update {0}…",
            "update_verifying" => "Verifying {0}…",
            "update_applying" => "Applying update and restarting…",
            "update_busy_wait" => {
                "A task is currently running. Wait for it to finish before applying the update."
            }
            "update_saved_readonly" => {
                "The program folder is read-only. The verified new .exe was saved to:\n{0}\n\nReplace the existing .exe manually."
            }
            "update_download_failed" => "Update download failed: {0}",
            "update_cancelled" => "Update download cancelled.",
            "update_open_folder" => "Open folder",
            "update_open_failed" => "Could not start the update download: {0}",
            "update_none" => "No update is available.",
            "update_failed" => "Update check failed: {0}",
            "update_network_failed" => {
                "Could not reach the update server. Check your connection and try again.\n{0}"
            }
            "dialog_ok" => "OK",
            "dialog_close" => "Close",
            "dialog_error_title" => "Error",
            "dialog_warning_title" => "Warning",
            "dialog_info_title" => "Information",
            "author_bio" => {
                "Creator of DVD-Audio Maker. Maintains the Rust core plus the Windows and Android clients."
            }
            "project_home" => "Project home",
            "project_url" => "https://github.com/Yuzuriha03/DVD-Audio-Maker",
            "author_licenses" => "Bundled licenses",
            "source_preparation_cancelled" => "Source preparation was cancelled.",
            "author_license_hint" => {
                "Licenses and third-party notices are embedded and can be read in Bundled licenses."
            }
            "open_project" => "Open project home",
            "open_licenses" => "View bundled licenses",
            "open_ffmpeg_license" => "View FFmpeg license",
            "licenses_missing" => "Bundled license content was not found.",
            "invalid_integer" => "Enter an integer from {0} to {1}.",
            "invalid_nonnegative" => "Enter a finite non-negative number.",
            "invalid_title_mode" => "Title grouping must be album, one, or a positive integer.",
            "invalid_album_limit" => "Enter a non-negative integer, or leave this blank.",
            "select_profile" => "Select JSON profile",
            "select_log" => "Save log",
            "copy_ok" => "Log copied to the clipboard.",
            "external_tools" => {
                "Required media components and the Noto CJK menu font are bundled. No FFmpeg installation or external MLP encoder is needed."
            }
            _ => "",
        },
        Lang::Ja => match key {
            "app_subtitle" => "音楽から DVD-Audio ディスクイメージを作成",
            "advanced_hint" => {
                "左側の「詳細設定」から、一時フォルダー、ISO プレフィックス、メニューフォントを変更できます。メニューフォントは既定で Noto CJK を使用します。"
            }
            "profile" => "設定プロファイル",
            "open" => "プロファイルを開く",
            "save" => "プロファイルを保存",
            "save_as" => "名前を付けて保存",
            "advanced" => "詳細設定",
            "font_filter" => "フォントファイル",
            "title_mode" => "タイトルの区切り（album / one / 曲数）",
            "album_limit" => "アルバム数の上限（0 = 無制限）",
            "language" => "言語",
            "source" => "音源パス",
            "final" => "出力パス",
            "title" => "ディスク名",
            "capacity" => "ディスク容量",
            "work_dir" => "一時作業パス",
            "iso_prefix" => "ISO ファイル名の接頭辞",
            "group_limit" => "グループの曲数",
            "cache" => "検査結果を再利用",
            "audio_mode" => "音声エンコード",
            "sample_rate" => "サンプルレート",
            "bits" => "ビット深度",
            "dither16" => "16-bit 出力ディザ（推奨）",
            "menu" => "ディスクメニュー",
            "menu_enable" => "ナビゲーションメニューを作成（アルバム索引＋曲目ページ）",
            "stills" => "再生中にアルバム画像を表示",
            "tracks" => "1 ページの曲数（曲目メニュー）",
            "cover" => "メニュー背景画像の暗さ (%)",
            "norm" => "メニュー映像方式",
            "norm_pal" => "PAL（中国・欧州）",
            "norm_secam" => "SECAM（仏・露）",
            "norm_ntsc" => "NTSC（日本・米国）",
            "index" => "アルバム索引のしきい値",
            "font_sc" => "中国語メニューフォント",
            "font_jp" => "日本語メニューフォント",
            "font_kr" => "韓国語メニューフォント",
            "tools" => "その他の設定",
            "author" => "ディスク作成ツール",
            "keep_tmp" => "一時ファイルを保持",
            "keep_intermediate" => "中間ファイルを保持",
            "keep_files" => "一時/中間ファイルを保持",
            "loss_warn" => "時間差の警告 (秒)",
            "loss_error" => "時間差の上限 (秒)",
            "browse" => "参照…",
            "start" => "基本設定",
            "audio" => "音声",
            "about" | "author_page_title" | "dialog_info_title" => "情報",
            "build" => "ディスクを作成",
            "cancel" => "タスクを停止",
            "open_output" | "update_open_folder" => "フォルダーを開く",
            "summary" => "タスク概要",
            "detail" => "詳細ログ",
            "issues" => "問題のみ",
            "live" => "ライブ更新",
            "copy" => "表示をコピー",
            "export" => "ログを保存…",
            "ready" => "準備完了",
            "ready_hint" => "音源と出力フォルダーを選び、「ディスクを作成」を押してください。",
            "operation_section" => "タスクの状態",
            "log_section" => "アクティビティログ",
            "statistics" => "経過時間 {0}:{1}:{2} · 注意 {3}",
            "running_confirm" => "タスクが実行中です。停止して終了しますか？",
            "log_found_audio" => "音声ファイルが {0} 件見つかりました。曲情報を確認しています。",
            "log_resample_none" => {
                "音源のサンプリング周波数は設定と一致しています。リサンプリングは不要です。"
            }
            "log_resample_count" => "サンプリング周波数の変換が必要な曲は {0} 件です。",
            "log_cache_metadata" => "音源確認キャッシュ：{0} 件を再利用、{1} 件を再確認。",
            "log_cache_verified" => "デコード確認キャッシュ：{0} 件を再利用、{1} 件を再確認。",
            "log_encoding" => "MLP ロスレスエンコード中：{0}",
            "log_lpcm" => "LPCM：{0}",
            "log_author_disc" => "ディスク {0} を作成しています。",
            "log_loaded_tracks" => "{0} 曲を読み込みました。ディスクを計画しています。",
            "log_total_tracks" => "{0} 曲の音源確認が完了しました。",
            "log_report_written" => "音源確認レポートを保存しました：{0}",
            "log_manifest_written" => "音源マニフェストを作成しました：{0}",
            "log_warning_prefix" => "注意：",
            "log_error_prefix" => "エラー：",
            "loaded" => "プロファイルを読み込みました。",
            "saved" => "プロファイルを保存しました: ",
            "profile_missing" => "プロファイルがありません: ",
            "profile_error" => "プロファイルを読み込めません: ",
            "started_build" => "音源を確認し、ディスクを作成して完成品を検証しています…",
            "done" => "タスクが完了しました。",
            "failed" => "タスクに失敗しました。",
            "cancelled" => "タスクをキャンセルしました。",
            "stopping" => "タスクを停止しています。しばらくお待ちください…",
            "cancelled_detail" => {
                "タスクをキャンセルしました。未完了の進捗は保持されています。制作を続行するか、このタスクの中間ファイルを削除できます。音源と出力済みの ISO ファイルには影響しません。"
            }
            "failed_build" => "作成に失敗しました",
            "json_filter" => "JSON 設定プロファイル",
            "text_filter" => "テキストログ",
            "all_filter" => "すべてのファイル",
            "export_failed" => "ログを保存できません：",
            "log_started" => "処理を開始：{0}",
            "log_pcm_started" => "音声を準備中：{0}",
            "log_pcm_progress" => "音声を準備中：{0}（{1}%）",
            "log_pcm_finished" => "音声の準備完了。MLP エンコードを開始：{0}",
            "log_encoded" => {
                "MLP エンコード完了：{0}；{1} Hz / {2} ビット / {3} チャンネル、{4} バイト"
            }
            "log_pcm_error" => "音声変換メッセージ：{0}；{1}",
            "import" => "既存の MLP ファイルを読み込む",
            "import_folder" => "MLP ファイルパス",
            "custom" => "容量を指定",
            "custom_bytes" => "指定容量 (バイト)",
            "no_output" => "出力フォルダーがまだありません。",
            "language_zh" => "简体中文",
            "language_zh_hant" => "繁體中文",
            "language_en" => "English",
            "language_ja" => "日本語",
            "language_ko" => "한국어",
            "mlp" => "MLP エンコード",
            "lpcm" => "LPCM エンコード",
            "dvd5" => "DVD5 (4.7 GB)",
            "dvd9" => "DVD9 (8.5 GB)",
            "import_note" => {
                "MLP はロスレス圧縮、LPCM は非圧縮です。MLP を読み込む場合は、音源と同じフォルダー構成の場所を選択してください。"
            }
            "mlp_note" => {
                "MLP はロスレス圧縮で、多くの DVD-Audio 制作に適しています。サンプルレートとビット深度は下の設定を使用します。"
            }
            "lpcm_note" => {
                "LPCM は非圧縮音声です。処理は速いですが容量を多く使うため、ディスク容量を確認してください。"
            }
            "invalid_sample_rate" => "MLP の目標サンプルレートが無効です。",
            "invalid_bits" => {
                "MLP のビット深度は 16、20、24 のいずれか、LPCM は 16 または 24 です。"
            }
            "author_name" => "Yuzuriha03",
            "author_role" => "個人開発者・プロジェクトメンテナー",
            "author_version" => "DVD-Audio Maker",
            "check_updates" => "更新を確認",
            "checking_updates" => "確認中…",
            "update_available_title" => "新しいバージョン",
            "update_available_message" => {
                "新しいバージョン {0} を利用できます。この PC 用の Windows 実行ファイル（.exe）をダウンロードして検証し、置き換えて再起動しますか？"
            }
            "update_download" => "ダウンロード",
            "update_later" => "後で",
            "update_downloading" => "更新 {0} をダウンロード中…",
            "update_verifying" => "{0} を検証中…",
            "update_applying" => "更新を適用して再起動中…",
            "update_busy_wait" => {
                "タスクを実行中です。現在の処理が完了してから更新を適用してください。"
            }
            "update_saved_readonly" => {
                "アプリのフォルダーが読み取り専用のため、検証済みの新しい .exe を次に保存しました：\n{0}\n\n手動で既存の .exe を置き換えてください。"
            }
            "update_download_failed" => "更新のダウンロードに失敗しました：{0}",
            "update_cancelled" => "更新のダウンロードをキャンセルしました。",
            "update_open_failed" => "更新のダウンロードを開始できません：{0}",
            "update_none" => "利用可能な更新はありません。",
            "update_failed" => "更新の確認に失敗しました：{0}",
            "update_network_failed" => {
                "更新サーバーに接続できません。ネットワークを確認して再試行してください。\n{0}"
            }
            "dialog_ok" => "OK",
            "dialog_close" => "閉じる",
            "dialog_error_title" => "エラー",
            "dialog_warning_title" => "警告",
            "author_bio" => {
                "DVD-Audio Maker の作者。Rust コアと Windows / Android クライアントの開発・保守を担当しています。"
            }
            "project_home" => "プロジェクトページ",
            "project_url" => "https://github.com/Yuzuriha03/DVD-Audio-Maker",
            "author_licenses" => "同梱ライセンス",
            "source_preparation_cancelled" => "音源の準備を中止しました。",
            "author_license_hint" => {
                "ライセンスと第三者通知はアプリに内蔵されており、「同梱ライセンス」で確認できます。"
            }
            "open_project" => "プロジェクトページを開く",
            "open_licenses" => "同梱ライセンスを表示",
            "open_ffmpeg_license" => "FFmpeg ライセンスを表示",
            "licenses_missing" => "同梱ライセンスの内容が見つかりません。",
            "invalid_integer" => "{0} から {1} までの整数を入力してください。",
            "invalid_nonnegative" => "0 以上の有限な数値を入力してください。",
            "invalid_title_mode" => "タイトルの区切りは album、one、または正の整数です。",
            "invalid_album_limit" => "0 以上の整数を入力するか、空欄にしてください。",
            "select_profile" => "JSON プロファイルを選択",
            "select_log" => "ログを保存",
            "copy_ok" => "ログをクリップボードにコピーしました。",
            "external_tools" => {
                "必要なメディアコンポーネントと Noto CJK メニューフォントを同梱しています。FFmpeg や外部 MLP エンコーダーのインストールは不要です。"
            }
            _ => "",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[allow(
        clippy::too_many_lines,
        reason = "The exhaustive translation-key fixture is kept beside the all-language assertion"
    )]
    fn all_ui_keys_exist_in_all_languages() {
        for key in [
            "app_subtitle",
            "advanced_hint",
            "profile",
            "open",
            "save",
            "save_as",
            "advanced",
            "font_filter",
            "title_mode",
            "album_limit",
            "language",
            "source",
            "final",
            "title",
            "capacity",
            "work_dir",
            "iso_prefix",
            "group_limit",
            "cache",
            "audio_mode",
            "sample_rate",
            "bits",
            "dither16",
            "menu",
            "menu_enable",
            "stills",
            "tracks",
            "cover",
            "norm",
            "norm_pal",
            "norm_secam",
            "norm_ntsc",
            "index",
            "font_sc",
            "font_jp",
            "font_kr",
            "tools",
            "author",
            "keep_tmp",
            "keep_intermediate",
            "keep_files",
            "loss_warn",
            "loss_error",
            "browse",
            "start",
            "audio",
            "build",
            "cancel",
            "open_output",
            "summary",
            "detail",
            "issues",
            "live",
            "copy",
            "export",
            "ready",
            "ready_hint",
            "operation_section",
            "log_section",
            "statistics",
            "running_confirm",
            "log_found_audio",
            "log_resample_none",
            "log_resample_count",
            "log_cache_metadata",
            "log_cache_verified",
            "log_encoding",
            "log_lpcm",
            "log_author_disc",
            "log_loaded_tracks",
            "log_total_tracks",
            "log_report_written",
            "log_manifest_written",
            "log_warning_prefix",
            "log_error_prefix",
            "loaded",
            "saved",
            "profile_missing",
            "profile_error",
            "started_build",
            "done",
            "failed",
            "cancelled",
            "stopping",
            "cancelled_detail",
            "failed_build",
            "json_filter",
            "text_filter",
            "all_filter",
            "export_failed",
            "log_started",
            "log_pcm_started",
            "log_pcm_progress",
            "log_pcm_finished",
            "log_encoded",
            "log_pcm_error",
            "import",
            "import_folder",
            "custom",
            "custom_bytes",
            "no_output",
            "language_zh",
            "language_zh_hant",
            "language_en",
            "language_ja",
            "language_ko",
            "mlp",
            "lpcm",
            "import_note",
            "mlp_note",
            "lpcm_note",
            "invalid_sample_rate",
            "invalid_bits",
            "about",
            "author_page_title",
            "author_name",
            "author_role",
            "author_version",
            "check_updates",
            "checking_updates",
            "update_available_title",
            "update_available_message",
            "update_download",
            "update_later",
            "update_downloading",
            "update_verifying",
            "update_applying",
            "update_busy_wait",
            "update_saved_readonly",
            "update_download_failed",
            "update_cancelled",
            "update_open_folder",
            "update_open_failed",
            "update_none",
            "update_failed",
            "update_network_failed",
            "author_bio",
            "project_home",
            "project_url",
            "author_licenses",
            "author_license_hint",
            "open_project",
            "open_licenses",
            "open_ffmpeg_license",
            "licenses_missing",
            "invalid_integer",
            "invalid_nonnegative",
            "invalid_title_mode",
            "invalid_album_limit",
            "select_profile",
            "select_log",
            "copy_ok",
            "external_tools",
            "dialog_ok",
            "dialog_close",
            "dialog_error_title",
            "dialog_warning_title",
            "dialog_info_title",
            "dvd5",
            "dvd9",
            "source_preparation_cancelled",
        ] {
            for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
                assert!(
                    !tr(lang, key).is_empty(),
                    "missing {key} in {}",
                    lang.code()
                );
            }
        }
    }
    #[test]
    fn korean_language_aliases_and_names() {
        for code in ["ko", "ko-KR", "korean", "한국어"] {
            assert_eq!(Lang::from_code(code), Lang::Ko);
        }
        assert_eq!(Lang::Ko.code(), "ko");
        assert_eq!(tr(Lang::Ko, "language_ko"), "한국어");
    }

    #[test]
    fn update_prompt_describes_the_portable_windows_executable() {
        for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
            let prompt = tr(lang, "update_available_message").to_ascii_lowercase();
            assert!(prompt.contains(".exe"), "{}", lang.code());
            assert!(
                !prompt.contains("installer")
                    && !prompt.contains("安装程序")
                    && !prompt.contains("安裝程式")
                    && !prompt.contains("インストーラー")
                    && !prompt.contains("설치 프로그램"),
                "{}",
                lang.code()
            );
        }
    }

    #[test]
    fn traditional_language_aliases_and_names() {
        for code in ["zh-TW", "zh-Hant", "zh-HK", "zh-MO", "繁體中文"] {
            assert_eq!(Lang::from_code(code), Lang::ZhHant);
        }
        assert_eq!(Lang::ZhHant.code(), "zh-TW");
        assert_eq!(tr(Lang::ZhHant, "language_zh"), "简体中文");
        assert_eq!(tr(Lang::ZhHant, "language_zh_hant"), "繁體中文");
    }
}
