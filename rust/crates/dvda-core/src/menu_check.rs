//! Check authored button/navigation and overlay output before publishing.
use crate::{build::Job, diagnostic, disc::Disc, menu};
use dvda_native::media::Callbacks;
use serde_json::{Value, json};
use std::{fs, path::Path};

fn issue(code: &str, message: String) -> Value {
    let mut value = json!({"Severity":2,"Code":code});
    value["Message"] = Value::String(message);
    value
}
fn numbers(text: &str, prefix: &str, suffix: &str) -> Vec<u32> {
    text.split(prefix)
        .skip(1)
        .filter_map(|tail| {
            let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
            (!digits.is_empty() && tail[digits.len()..].starts_with(suffix))
                .then(|| digits.parse().ok())
                .flatten()
        })
        .collect()
}
fn pgc_pages(project: &str) -> Vec<&str> {
    // Generated PGC elements may carry attributes, including the palette that
    // keeps white text and black shadows aligned after navigation is merged.
    project
        .split("<pgc")
        .skip(1)
        .filter_map(|tail| {
            if !tail.starts_with('>') && !tail.starts_with(char::is_whitespace) {
                return None;
            }
            let (_, content) = tail.split_once('>')?;
            let (content, _) = content.split_once("</pgc>")?;
            Some(content)
        })
        .collect()
}

#[must_use]
pub fn buttons(directory: &Path, total: usize, index: usize) -> Vec<Value> {
    let mut issues = Vec::new();
    let project = match fs::read_to_string(directory.join("xmltemp")) {
        Ok(text) => text,
        Err(error) => return vec![issue("MENU_BUTTON_XML_MISSING", error.to_string())],
    };
    let pages = pgc_pages(&project);
    if pages.len() != total {
        issues.push(issue(
            "MENU_BUTTON_PAGE_MISMATCH",
            format!("菜单跳转 XML 有 {} 页，规划为 {total} 页。", pages.len()),
        ));
    }
    for (page, data) in pages.iter().enumerate() {
        let Ok(overlay) = fs::read_to_string(directory.join(format!("spu_xmltemp_{page}.xml")))
        else {
            issues.push(issue(
                "MENU_BUTTON_OVERLAY_XML_MISSING",
                format!("第 {} 页缺少按钮位置 XML。", page + 1),
            ));
            continue;
        };
        let jumps = numbers(data, "name=\"button", "\"");
        let positions = numbers(&overlay, "name=\"button", "\"");
        if jumps != positions || jumps.is_empty() {
            issues.push(issue(
                "MENU_BUTTON_MISMATCH",
                format!(
                    "第 {} 页按钮编号不一致：跳转 {jumps:?}，位置 {positions:?}。",
                    page + 1
                ),
            ));
        }
        if index > 0 && page >= index && numbers(data, ">jump menu ", ";").last() != Some(&1) {
            issues.push(issue(
                "MENU_RETURN_BUTTON_MISSING",
                format!(
                    "第 {} 个菜单页缺少末尾的 jump menu 1 返回索引按钮。",
                    page + 1
                ),
            ));
        }
    }
    issues
}
/// # Errors
/// Returns an error if menu planning fails, its page counts are invalid, or the
/// caller cancels image inspection. Missing menu assets and overlay/button
/// defects are returned as diagnostics rather than errors.
pub fn verify(
    job: &Job,
    disc: &Disc,
    output: &Path,
    temporary: &Path,
    author_arguments: &[String],
    caller: &mut dyn Callbacks,
) -> Result<Vec<Value>, String> {
    let vob = output.join("AUDIO_TS/AUDIO_TS.VOB");
    if fs::metadata(&vob).map_or(true, |m| m.len() == 0) {
        return Ok(vec![issue(
            "MENU_VOB_MISSING",
            format!("未生成菜单文件 {}。", vob.display()),
        )]);
    }
    let plan = menu::plan(json!({"Disc":disc,"Title":job.title,
        "MenuTracksPerPage":job.menu_tracks_per_page,"MenuIndexMinimumAlbums":job.menu_index_minimum_albums}))?;
    let total = plan["TotalPages"]
        .as_u64()
        .ok_or("Invalid menu page count")?;
    let total = usize::try_from(total).unwrap_or(usize::MAX);
    let index = plan["IndexPages"]
        .as_u64()
        .ok_or("Invalid menu index page count")?;
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    let mut issues = buttons(temporary, total, index);
    issues.extend(still_warnings(output, author_arguments));
    if issues.iter().any(diagnostic::is_error) {
        return Ok(issues);
    }
    let read = |path: &Path| {
        std::fs::File::open(path)
            .and_then(|file| dvda_image::codec::decode(std::io::BufReader::new(file)))
    };
    for page in 0..total {
        if caller.cancelled() {
            return Err("Build cancelled".into());
        }
        let normal = read(&temporary.join(format!("impic{page}.png")));
        let highlighted = read(&temporary.join(format!("hlpic{page}.png")));
        let (Ok(normal), Ok(highlighted)) = (normal, highlighted) else {
            issues.push(issue(
                "MENU_OVERLAY_MISSING",
                format!("第 {} 页缺少可读取的文字层或高亮层。", page + 1),
            ));
            continue;
        };
        let size = normal.dimensions();
        let (width, height) = (size.width(), size.height());
        let highlighted_size = highlighted.dimensions();
        let (hw, hh) = (highlighted_size.width(), highlighted_size.height());
        let normal = normal.rgba();
        let highlighted = highlighted.rgba();
        let alpha = |data: &[u8]| {
            data.as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| u64::from(pixel[3]))
                .sum::<u64>()
        };
        if (width, height) != (hw, hh) || alpha(highlighted) <= alpha(normal) {
            issues.push(issue(
                "MENU_OVERLAY_EMPTY",
                format!("第 {} 页高亮层没有比文字层增加墨迹。", page + 1),
            ));
        }
        if page < index && index > 1 {
            let arrow = normal
                .as_chunks::<4>()
                .0
                .iter()
                .enumerate()
                .any(|(i, pixel)| {
                    let y = i / width as usize;
                    (488 * height as usize / 576..560 * height as usize / 576).contains(&y)
                        && pixel[3] > 0
                });
            if !arrow {
                issues.push(issue(
                    "MENU_INDEX_ARROW_MISSING",
                    format!("第 {} 个索引页的翻页箭头区域没有墨迹。", page + 1),
                ));
            }
        }
    }
    Ok(issues)
}

/// Inspect the effective --stillpics list, including developer menu arguments,
/// so disabled/missing source covers do not produce a false warning.
#[must_use]
pub fn still_warnings(output: &Path, author_arguments: &[String]) -> Vec<Value> {
    let has_pictures = author_arguments.windows(2).any(|args| {
        args[0] == "--stillpics" && args[1].split(';').any(|path| !path.trim().is_empty())
    });
    let path = output.join("AUDIO_TS/AUDIO_SV.VOB");
    if has_pictures && fs::metadata(&path).map_or(true, |m| m.len() == 0) {
        vec![
            json!({"Severity":1,"Code":"MENU_STILL_VOB_MISSING","Message":format!("配置了播放封面，但未生成有效的静图文件：{}",path.display())}),
        ]
    } else {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fmt::Write as _,
        path::PathBuf,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct Fixture(PathBuf);
    impl Fixture {
        fn new(open: &str) -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let directory = std::env::temp_dir().join(format!(
                "dvda-menu-buttons-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&directory).unwrap();
            let mut document = String::from("<dvdauthor><amgm><menus>");
            for page in 0..31 {
                let target = if page < 3 { page + 4 } else { 1 };
                let _ = write!(
                    document,
                    "{open}<button name=\"button01\">jump menu {target};</button></pgc>"
                );
                fs::write(
                    directory.join(format!("spu_xmltemp_{page}.xml")),
                    "<button name=\"button01\"/>",
                )
                .unwrap();
            }
            document.push_str("</menus></amgm></dvdauthor>");
            fs::write(directory.join("xmltemp"), document).unwrap();
            Self(directory)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn accepts_all_pages_with_plain_palette_and_multiline_pgc_attributes() {
        for open in [
            "<pgc>",
            "<pgc palette=\"menu-palette.yuv\">",
            "<pgc\n palette=\"menu-palette.yuv\" pause=\"inf\">",
        ] {
            let fixture = Fixture::new(open);
            assert!(buttons(&fixture.0, 31, 3).is_empty(), "failed for {open}");
            assert!(
                buttons(&fixture.0, 30, 3)
                    .iter()
                    .any(|issue| issue["Code"] == "MENU_BUTTON_PAGE_MISMATCH")
            );
        }
    }

    #[test]
    fn attributed_pages_still_reject_wrong_overlay_and_missing_return_button() {
        let fixture = Fixture::new("<pgc palette=\"menu-palette.yuv\">");
        fs::write(
            fixture.0.join("spu_xmltemp_0.xml"),
            "<button name=\"button999\"/>",
        )
        .unwrap();
        assert!(
            buttons(&fixture.0, 31, 3)
                .iter()
                .any(|issue| issue["Code"] == "MENU_BUTTON_MISMATCH")
        );
        fs::write(
            fixture.0.join("spu_xmltemp_0.xml"),
            "<button name=\"button01\"/>",
        )
        .unwrap();
        let path = fixture.0.join("xmltemp");
        let text = fs::read_to_string(&path)
            .unwrap()
            .replace(">jump menu 1;", ">jump menu 2;");
        fs::write(&path, text).unwrap();
        let issues = buttons(&fixture.0, 31, 3);
        assert_eq!(issues.len(), 28);
        assert!(
            issues
                .iter()
                .all(|issue| issue["Code"] == "MENU_RETURN_BUTTON_MISSING")
        );
    }

    #[test]
    fn program_chain_boundaries_exclude_similar_names_and_outside_buttons() {
        let text = "<pgcx><button name=\"button99\"/></pgcx><pgc palette=\"x\"><button name=\"button01\"/></pgc><button name=\"button88\"/>";
        let pages = pgc_pages(text);
        assert_eq!(pages.len(), 1);
        assert_eq!(numbers(pages[0], "name=\"button", "\""), [1]);
    }
}
