//! Directly linked menu implementation.
use std::path::Path;

#[must_use]
pub fn subpictures(xml: &Path, input: &Path, output: &Path) -> i32 {
    let mut read_rgba = |path: &Path, buffer: &mut [u8]| {
        let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
        let image = dvda_image::codec::decode(std::io::BufReader::new(file))
            .map_err(|error| error.to_string())?;
        if buffer.len() < image.rgba().len() {
            return Err("RGBA buffer is too small".into());
        }
        buffer[..image.rgba().len()].copy_from_slice(image.rgba());
        Ok((image.dimensions().width(), image.dimensions().height()))
    };
    dvda_menu::run_spu_files(xml, input, output, &mut read_rgba).map_or(1, |()| 0)
}

#[must_use]
pub fn navigation(xml: &Path, output: &Path) -> i32 {
    let cstring =
        |path: &Path| std::ffi::CString::new(path.to_string_lossy().as_bytes()).map_err(|_| 1);
    let (Ok(xml), Ok(output)) = (cstring(xml), cstring(output)) else {
        return 1;
    };
    dvda_menu::run_navigation(&xml, &output).map_or(1, |()| 0)
}
