//! Interface-only labels for the Slint layout: page descriptions, group
//! headers, state labels and empty states. Production and log messages stay in
//! [`crate::i18n`].

use crate::i18n::Lang;

/// One interface label in Simplified Chinese, Traditional Chinese, English,
/// Japanese and Korean.
type Labels = [&'static str; 5];

const fn pick(lang: Lang, labels: &Labels) -> &'static str {
    match lang {
        Lang::Zh => labels[0],
        Lang::ZhHant => labels[1],
        Lang::En => labels[2],
        Lang::Ja => labels[3],
        Lang::Ko => labels[4],
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "The interface label table keeps all language alternatives next to each key"
)]
pub(crate) fn ui_text(lang: Lang, key: &str) -> Option<&'static str> {
    let labels: &Labels = match key {
        "system_theme" => &["跟随系统", "跟隨系統", "System", "システム", "시스템"],
        "light_theme" => &["浅色", "淺色", "Light", "ライト", "라이트"],
        "dark_theme" => &["深色", "深色", "Dark", "ダーク", "다크"],
        "toggle_nav" => &[
            "切换导航栏",
            "切換導覽列",
            "Toggle navigation",
            "ナビゲーションの切り替え",
            "탐색 창 전환",
        ],
        "close_notice" => &["关闭", "關閉", "Close", "閉じる", "닫기"],
        "theme" => &[
            "应用主题",
            "應用程式主題",
            "App theme",
            "アプリのテーマ",
            "앱 테마",
        ],
        "theme_desc" => &[
            "选择浅色、深色，或跟随系统默认应用模式。",
            "選擇淺色、深色，或跟隨系統預設應用程式模式。",
            "Choose Light, Dark, or follow the system app mode.",
            "ライト、ダーク、またはシステムの既定モードに従います。",
            "라이트, 다크 또는 시스템 기본 앱 모드를 따릅니다.",
        ],
        "language_desc" => &[
            "界面、日志与提示所用的语言。",
            "介面、日誌與提示所用的語言。",
            "Language for the interface, logs and messages.",
            "画面、ログ、メッセージの表示言語です。",
            "화면, 로그 및 메시지에 사용할 언어입니다.",
        ],
        "prefs" => &[
            "偏好设置",
            "偏好設定",
            "Preferences",
            "環境設定",
            "환경 설정",
        ],
        "page_start_desc" => &[
            "选择音源与成品位置，并设置光盘名称和容量。",
            "選擇音源與成品位置，並設定光碟名稱和容量。",
            "Choose the music source and output folder, then name the disc and pick its capacity.",
            "音源と出力先を選び、ディスク名と容量を設定します。",
            "음원과 출력 위치를 선택하고 디스크 제목과 용량을 설정합니다.",
        ],
        "page_audio_desc" => &[
            "选择音频编码方式与输出规格。",
            "選擇音訊編碼方式與輸出規格。",
            "Choose how audio is encoded and its output format.",
            "音声のエンコード方式と出力形式を選択します。",
            "오디오 인코딩 방식과 출력 형식을 선택합니다.",
        ],
        "page_menu_desc" => &[
            "配置光盘导航菜单，以及播放时的封面显示。",
            "設定光碟導覽選單，以及播放時的封面顯示。",
            "Configure the disc navigation menu and cover art during playback.",
            "ディスクのナビゲーションメニューと再生中のカバー表示を設定します。",
            "디스크 탐색 메뉴와 재생 중 표지 표시를 설정합니다.",
        ],
        "page_task_desc" => &[
            "查看制作进度、提醒与日志。",
            "檢視製作進度、提醒與日誌。",
            "Follow production progress, notices and logs.",
            "制作の進行状況、注意、ログを確認します。",
            "제작 진행 상황, 알림 및 로그를 확인합니다.",
        ],
        "page_prefs_desc" => &[
            "外观、语言与设置方案。",
            "外觀、語言與設定方案。",
            "Appearance, language and settings profiles.",
            "外観、言語、設定プロファイル。",
            "모양, 언어 및 설정 프로필.",
        ],
        "page_about_desc" => &[
            "版本信息、更新与开源许可。",
            "版本資訊、更新與開源授權。",
            "Version, updates and open-source licenses.",
            "バージョン、更新、オープンソースライセンス。",
            "버전, 업데이트 및 오픈 소스 라이선스.",
        ],
        "group_source_output" => &[
            "音源与成品",
            "音源與成品",
            "Source and output",
            "音源と出力",
            "음원 및 출력",
        ],
        "group_disc" => &["光盘", "光碟", "Disc", "ディスク", "디스크"],
        "group_encoding" => &[
            "编码方式",
            "編碼方式",
            "Encoding",
            "エンコード方式",
            "인코딩 방식",
        ],
        "group_output_format" => &[
            "输出规格",
            "輸出規格",
            "Output format",
            "出力形式",
            "출력 형식",
        ],
        "group_navigation" => &[
            "导航菜单",
            "導覽選單",
            "Navigation menu",
            "ナビゲーションメニュー",
            "탐색 메뉴",
        ],
        "group_appearance" => &["外观", "外觀", "Appearance", "外観", "모양"],
        "advanced_desc_start" => &[
            "临时工作路径、ISO 文件名、分组与中间文件",
            "暫存工作路徑、ISO 檔名、分組與中間檔案",
            "Work folder, ISO file name, grouping and intermediate files",
            "作業フォルダー、ISO ファイル名、グループ、中間ファイル",
            "작업 폴더, ISO 파일 이름, 그룹 및 중간 파일",
        ],
        "advanced_desc_menu" => &[
            "中文、日文、韩文菜单字体",
            "中文、日文、韓文選單字型",
            "Chinese, Japanese and Korean menu fonts",
            "中国語・日本語・韓国語のメニューフォント",
            "중국어, 일본어, 한국어 메뉴 글꼴",
        ],
        "mode_mlp_desc" => &[
            "无损压缩，占用空间较小",
            "無損壓縮，占用空間較小",
            "Lossless compression, smaller size",
            "ロスレス圧縮でサイズが小さい",
            "무손실 압축, 작은 용량",
        ],
        "mode_lpcm_desc" => &[
            "不压缩，速度较快",
            "不壓縮，速度較快",
            "Uncompressed, faster to make",
            "非圧縮で処理が速い",
            "비압축, 빠른 제작",
        ],
        "mode_import_desc" => &[
            "使用已编码的 MLP 文件",
            "使用已編碼的 MLP 檔案",
            "Use already encoded MLP files",
            "エンコード済みの MLP を使用",
            "이미 인코딩된 MLP 사용",
        ],
        "profile_desc" => &[
            "将全部制作设置保存为 JSON 文件，或从文件载入。",
            "將全部製作設定儲存為 JSON 檔案，或從檔案載入。",
            "Save every production setting to a JSON file, or load one.",
            "すべての制作設定を JSON ファイルに保存、または読み込みます。",
            "모든 제작 설정을 JSON 파일로 저장하거나 불러옵니다.",
        ],
        "stat_status" => &["状态", "狀態", "Status", "状態", "상태"],
        "stat_progress" => &["进度", "進度", "Progress", "進行状況", "진행률"],
        "stat_elapsed" => &["用时", "用時", "Elapsed", "経過時間", "경과 시간"],
        "stat_notices" => &["提醒", "提醒", "Notices", "注意", "알림"],
        "state_ready" => &["准备就绪", "準備就緒", "Ready", "準備完了", "준비됨"],
        "state_running" => &["正在制作", "正在製作", "In progress", "制作中", "제작 중"],
        "state_stopping" => &["正在停止", "正在停止", "Stopping", "停止中", "중지 중"],
        "state_done" => &["已完成", "已完成", "Completed", "完了", "완료"],
        "state_failed" => &["失败", "失敗", "Failed", "失敗", "실패"],
        "state_cancelled" => &["已取消", "已取消", "Cancelled", "キャンセル", "취소됨"],
        "log_empty_title" => &[
            "还没有任务记录",
            "還沒有任務記錄",
            "No activity yet",
            "まだ記録はありません",
            "아직 작업 기록이 없습니다",
        ],
        "log_empty_hint" => &[
            "开始制作后，这里会实时显示进度、提醒和结果。",
            "開始製作後，這裡會即時顯示進度、提醒和結果。",
            "Progress, notices and results appear here once production starts.",
            "制作を開始すると、進行状況・注意・結果がここに表示されます。",
            "제작을 시작하면 진행 상황, 알림 및 결과가 여기에 표시됩니다.",
        ],
        "log_empty_issues" => &[
            "没有需要关注的提醒",
            "沒有需要關注的提醒",
            "Nothing needs your attention",
            "注意が必要な項目はありません",
            "확인이 필요한 알림이 없습니다",
        ],
        "licenses_desc" => &[
            "查看项目许可证与随包组件的第三方声明。",
            "檢視專案授權與隨附元件的第三方聲明。",
            "Read the project license and third-party notices for bundled components.",
            "プロジェクトのライセンスと同梱コンポーネントの第三者通知を表示します。",
            "프로젝트 라이선스와 포함된 구성 요소의 타사 고지를 확인합니다.",
        ],
        "documents" => &["文档", "文件", "Documents", "ドキュメント", "문서"],
        "updates" => &[
            "软件更新",
            "軟體更新",
            "Software updates",
            "ソフトウェア更新",
            "소프트웨어 업데이트",
        ],
        "current_version" => &[
            "当前版本",
            "目前版本",
            "Current version",
            "現在のバージョン",
            "현재 버전",
        ],
        _ => return None,
    };
    Some(pick(lang, labels))
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEYS: &[&str] = &[
        "system_theme",
        "light_theme",
        "dark_theme",
        "toggle_nav",
        "close_notice",
        "theme",
        "theme_desc",
        "language_desc",
        "prefs",
        "page_start_desc",
        "page_audio_desc",
        "page_menu_desc",
        "page_task_desc",
        "page_prefs_desc",
        "page_about_desc",
        "group_source_output",
        "group_disc",
        "group_encoding",
        "group_output_format",
        "group_navigation",
        "group_appearance",
        "advanced_desc_start",
        "advanced_desc_menu",
        "mode_mlp_desc",
        "mode_lpcm_desc",
        "mode_import_desc",
        "profile_desc",
        "stat_status",
        "stat_progress",
        "stat_elapsed",
        "stat_notices",
        "state_ready",
        "state_running",
        "state_stopping",
        "state_done",
        "state_failed",
        "state_cancelled",
        "log_empty_title",
        "log_empty_hint",
        "log_empty_issues",
        "licenses_desc",
        "documents",
        "updates",
        "current_version",
    ];

    #[test]
    fn every_interface_label_is_translated() {
        for lang in [Lang::Zh, Lang::ZhHant, Lang::En, Lang::Ja, Lang::Ko] {
            for key in KEYS {
                let text = ui_text(lang, key).unwrap_or_default();
                assert!(!text.trim().is_empty(), "{lang:?}: {key}");
            }
        }
        assert_eq!(ui_text(Lang::En, "unknown"), None);
    }

    #[test]
    fn slint_layout_only_requests_known_labels() {
        let layout = include_str!("../ui/app.slint");
        for key in KEYS {
            assert!(
                layout.contains(&format!("\"{key}\"")),
                "unused interface label {key}"
            );
        }
    }
}
