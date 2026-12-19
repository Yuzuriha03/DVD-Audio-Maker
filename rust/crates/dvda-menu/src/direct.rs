//! Direct static vendor boundary. The lock covers reset, callbacks, and cleanup.
pub use crate::{resources::ReadRgba, session::MenuRequest};
use std::{
    cell::Cell,
    ffi::{CStr, c_int},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuError(pub c_int);
static SESSION: Mutex<()> = Mutex::new(());
thread_local! { static ACTIVE: Cell<bool> = const { Cell::new(false) }; }
struct Active;
impl Drop for Active {
    fn drop(&mut self) {
        ACTIVE.set(false);
    }
}

fn with_session(run: impl FnOnce() -> c_int) -> c_int {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if ACTIVE.get() {
            return 1;
        }
        let Ok(_lock) = SESSION.lock() else {
            return 1;
        };
        ACTIVE.set(true);
        let _active = Active;
        run()
    }))
    .unwrap_or(1)
}

fn run_navigation_paths(xml: &Path, output: &Path) -> c_int {
    crate::nav::amgm::run(xml, output).map_or_else(
        |error| {
            eprintln!("ERR: invalid navigation XML: {error}");
            1
        },
        |()| 0,
    )
}

fn read_image_rgba(path: &Path, buffer: &mut [u8]) -> Result<(u32, u32), String> {
    let file = std::fs::File::open(path).map_err(|error| error.to_string())?;
    let image = dvda_image::codec::decode(std::io::BufReader::new(file))
        .map_err(|error| error.to_string())?;
    if buffer.len() < image.rgba().len() {
        return Err("RGBA buffer is too small".into());
    }
    buffer[..image.rgba().len()].copy_from_slice(image.rgba());
    Ok((image.dimensions().width(), image.dimensions().height()))
}

fn run_spu_paths(
    xml: &Path,
    input: &Path,
    output: &Path,
    read_rgba: Option<ReadRgba>,
) -> c_int {
    let mut callback = |path: &Path, buffer: &mut [u8]| -> Result<(u32, u32), String> {
        let Some(read) = read_rgba else {
            return read_image_rgba(path, buffer);
        };
        let name = path.to_str().ok_or("non-UTF-8 image path")?;
        let name = std::ffi::CString::new(name).map_err(|error| error.to_string())?;
        let (mut width, mut height) = (0u32, 0u32);
        // SAFETY: `read` follows the image ABI; `name` is NUL-terminated and lives
        // for this call, `buffer` is writable for its length, and `width`/`height`
        // are valid for writes. The callback must not unwind or retain pointers.
        let status = unsafe {
            read(
                name.as_ptr(),
                buffer.as_mut_ptr(),
                buffer.len(),
                &raw mut width,
                &raw mut height,
            )
        };
        if status != 0 {
            return Err(format!("image callback failed for {}", path.display()));
        }
        Ok((width, height))
    };
    run_spu_files(xml, input, output, &mut callback).map_or(1, |()| 0)
}

/// # Safety
/// `pointer` must be a non-null, NUL-terminated string valid for this call.
unsafe fn c_path(pointer: *const std::ffi::c_char) -> Option<PathBuf> {
    // SAFETY: the caller guarantees `pointer` is non-null and NUL-terminated.
    let value = unsafe { CStr::from_ptr(pointer) };
    value.to_str().ok().map(PathBuf::from)
}

/// # Safety
/// Request and UTF-8 C strings must remain valid for the call. The callback must
/// not unwind, longjmp, or retain pointers. On failure discard partial outputs.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dvda_menu_run_spu(request: *const MenuRequest) -> c_int {
    if request.is_null() {
        return 1;
    }
    // SAFETY: the null check above and the C ABI contract guarantee `request`
    // points to a valid, aligned MenuRequest for this call.
    let request = unsafe { &*request };
    if request.size as usize != size_of::<MenuRequest>()
        || request.xml.is_null()
        || request.input.is_null()
        || request.output.is_null()
    {
        return 1;
    }
    // SAFETY: the path pointers were checked non-null and the C ABI guarantees
    // they are NUL-terminated strings valid for the duration of this call.
    let (Some(xml), Some(input), Some(output)) = (unsafe {
        (
            c_path(request.xml),
            c_path(request.input),
            c_path(request.output),
        )
    }) else {
        return 1;
    };
    let read_rgba = request.read_rgba;
    with_session(|| run_spu_paths(&xml, &input, &output, read_rgba))
}

/// # Safety
/// Same lifetime and failure contract as `dvda_menu_run_spu`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dvda_menu_run_navigation(request: *const MenuRequest) -> c_int {
    if request.is_null() {
        return 1;
    }
    // SAFETY: the null check above and the C ABI contract guarantee `request`
    // points to a valid, aligned MenuRequest for this call.
    let request = unsafe { &*request };
    if request.size as usize != size_of::<MenuRequest>()
        || request.xml.is_null()
        || request.output.is_null()
    {
        return 1;
    }
    // SAFETY: the path pointers were checked non-null and the C ABI guarantees
    // they are NUL-terminated strings valid for the duration of this call.
    let (Some(xml), Some(output)) =
        (unsafe { (c_path(request.xml), c_path(request.output)) })
    else {
        return 1;
    };
    with_session(|| run_navigation_paths(&xml, &output))
}

/// # Safety
/// `read_rgba`, when present, must accept the image ABI, obey its buffer capacity,
/// and not unwind, longjmp, or retain any supplied pointer. Paths must be UTF-8.
/// Discard partial outputs when this call fails.
///
/// # Errors
/// Returns the native menu status when XML, image, MPEG, or output processing fails.
pub unsafe fn run_spu(
    xml: &CStr,
    input: &CStr,
    output: &CStr,
    read_rgba: Option<ReadRgba>,
) -> Result<(), MenuError> {
    let (Ok(xml), Ok(input), Ok(output)) = (
        xml.to_str().map(PathBuf::from),
        input.to_str().map(PathBuf::from),
        output.to_str().map(PathBuf::from),
    ) else {
        return Err(MenuError(1));
    };
    let status = with_session(|| run_spu_paths(&xml, &input, &output, read_rgba));
    if status == 0 {
        Ok(())
    } else {
        Err(MenuError(status))
    }
}

/// Rust subpicture pipeline entry used by tests and the differential harness.
/// The RGBA callback must fill the provided buffer for the requested image path.
///
/// # Errors
/// Returns `MenuError(1)` for invalid XML, image, MPEG, scheduling, or output failures.
#[cfg(feature = "direct-link")]
pub fn run_spu_files(
    xml: &std::path::Path,
    input: &std::path::Path,
    output: &std::path::Path,
    rgba: &mut crate::spu::RgbaReader<'_>,
) -> Result<(), MenuError> {
    crate::spu::run(xml, input, output, rgba).map_err(|error| {
        eprintln!("ERR: invalid menu XML: {error}");
        MenuError(1)
    })
}

/// Generate DVD navigation packs for an already-authored menu video.
///
/// # Errors
/// Returns the native navigation status for invalid XML, malformed menu data, or output failures.
pub fn run_navigation(xml: &CStr, output: &CStr) -> Result<(), MenuError> {
    let (Ok(xml), Ok(output)) = (
        xml.to_str().map(PathBuf::from),
        output.to_str().map(PathBuf::from),
    ) else {
        return Err(MenuError(1));
    };
    let status = with_session(|| run_navigation_paths(&xml, &output));
    if status == 0 {
        Ok(())
    } else {
        Err(MenuError(status))
    }
}

#[cfg(test)]
mod image_tests {
    use super::read_image_rgba;

    #[test]
    fn rust_reader_preserves_alpha_and_checks_capacity() {
        let directory =
            std::env::temp_dir().join(format!("dvda menu image {}", std::process::id()));
        std::fs::create_dir_all(&directory).unwrap();
        let path = directory.join("图层.png");
        let image = dvda_image::raster::Raster::from_rgba(
            dvda_image::geometry::Dimensions::new(2, 1).unwrap(),
            vec![255, 9, 17, 0, 0, 128, 255, 128],
        )
        .unwrap();
        dvda_image::codec::write_png(&image, std::fs::File::create(&path).unwrap()).unwrap();
        let mut small = [77; 7];
        assert!(read_image_rgba(&path, &mut small).is_err());
        assert_eq!(small, [77; 7]);
        let mut output = [77; 12];
        assert_eq!(read_image_rgba(&path, &mut output).unwrap(), (2, 1));
        assert_eq!(&output[..8], image.rgba());
        assert_eq!(&output[8..], &[77; 4]);
        std::fs::write(&path, b"invalid").unwrap();
        assert!(read_image_rgba(&path, &mut output).is_err());
        std::fs::remove_dir_all(directory).unwrap();
    }
}
