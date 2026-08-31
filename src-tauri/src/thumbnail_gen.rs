use crate::sync::data_sync::MediaType;
use fast_image_resize::images::Image;
use fast_image_resize::pixels::PixelType;
use fast_image_resize::{
    FilterType, ImageBufferError, ResizeAlg, ResizeError, ResizeOptions, Resizer,
};
use ffmpeg_sidecar::paths::ffmpeg_path;
use image::codecs::jpeg::JpegDecoder;
use image::metadata::Orientation;
use image::{ColorType, DynamicImage, ImageDecoder, ImageError, ImageReader, ImageResult};
use lofty::error::LoftyError;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelRefIterator;
use std::cell::RefCell;
use std::fs;
use std::fs::File;
use std::io;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Type representing all possible error variations in `thumbnail_gen` module.
#[derive(thiserror::Error, Debug)]
pub enum ThumbnailError {
    #[error(transparent)]
    ImageBuffer(#[from] ImageBufferError),

    #[error(transparent)]
    Image(#[from] ImageError),

    #[error(transparent)]
    Resize(#[from] ResizeError),

    #[error(transparent)]
    Lofty(#[from] LoftyError),

    #[error(transparent)]
    Io(#[from] io::Error),

    #[error("{0}")]
    Other(String),
}

impl From<&str> for ThumbnailError {
    fn from(err: &str) -> Self {
        ThumbnailError::Other(err.to_string())
    }
}

impl From<String> for ThumbnailError {
    fn from(err: String) -> Self {
        ThumbnailError::Other(err)
    }
}

/// Representation of resizer and its destination buffer.
struct ResizeContext {
    resizer: Resizer,
    dst_buffer: Vec<u8>,
}

impl ResizeContext {
    fn new() -> Self {
        Self {
            resizer: Resizer::new(),
            dst_buffer: Vec::with_capacity((MAX_WIDTH * MAX_HEIGHT * 4) as usize),
        }
    }
}

thread_local! {
    /// Reusable resizing context with the destination buffer.
    static RESIZE_CTX: RefCell<ResizeContext> = RefCell::new(ResizeContext::new());
}

/// Reusable resize algorithm options.
static RESIZE_ALG: std::sync::LazyLock<ResizeOptions> = std::sync::LazyLock::new(|| {
    ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear))
});

const DEFAULT_QUALITY: f32 = 90.0;
const MAX_WIDTH: u32 = 600;
const MAX_HEIGHT: u32 = 450;

fn get_no_thumb_path_buf(thumbnail_dir: &Path, hash: &str) -> PathBuf {
    thumbnail_dir
        .join("no_thumb")
        .join(format!("{hash}.no_thumb"))
}

/// Directly encodes and saves thumbnail of the image file.
///
/// # Arguments
/// * `img` - reference to the dynamic image.
/// * `hash` - computed content hash of the image file.
/// * `output_dir` - output directory for new thumbnail file.
///
/// # Errors
/// If thumbnail cannot be created, returns `Err`.
///
fn encode_and_save_direct(
    img: &DynamicImage,
    hash: &str,
    thumbnail_dir: &Path,
) -> Result<(), ThumbnailError> {
    let webp_data = match img {
        DynamicImage::ImageRgb8(rgb) => {
            webp::Encoder::from_rgb(rgb.as_raw(), img.width(), img.height()).encode(DEFAULT_QUALITY)
        }
        DynamicImage::ImageRgba8(rgba) => {
            webp::Encoder::from_rgba(rgba.as_raw(), img.width(), img.height())
                .encode(DEFAULT_QUALITY)
        }
        _ => {
            let rgba = img.to_rgba8();
            webp::Encoder::from_rgba(rgba.as_raw(), img.width(), img.height())
                .encode(DEFAULT_QUALITY)
        }
    };

    let output_path = thumbnail_dir.join(format!("{hash}.webp"));
    fs::write(&output_path, &*webp_data)?;
    Ok(())
}

/// Generates thumbnail file for the given multimedia file preserving aspect ratio.
///
/// If file doesn't exceed thumbnail size it is directly encoded into thumbnail.
///
/// # Arguments
/// * `img` - dynamic image.
/// * `hash` - computed content hash of the image file.
/// * `output_dir` - output directory for new thumbnail file.
///
/// # Errors
/// If thumbnail cannot be created, returns `Err`.
///
/// # Panics
/// Panics if binary data cannot be obtained from source image.
///
fn process_and_save_thumbnail(
    img: DynamicImage,
    hash: &str,
    thumbnail_dir: &Path,
) -> Result<(), ThumbnailError> {
    let src_width = img.width();
    let src_height = img.height();

    if src_width == 0 || src_height == 0 {
        return Err("Source image has zero dimensions".into());
    }

    // Encode directly if image is lower or equal thumbnail resolution
    if src_width <= MAX_WIDTH && src_height <= MAX_HEIGHT {
        return encode_and_save_direct(&img, hash, thumbnail_dir);
    }

    // Calculate aspect ratio factor
    let ratio = (MAX_WIDTH as f64 / src_width as f64).min(MAX_HEIGHT as f64 / src_height as f64);

    // Calculate new width and height preserving aspect ratio
    let new_width = ((src_width as f64 * ratio).round() as u32).max(1);
    let new_height = ((src_height as f64 * ratio).round() as u32).max(1);

    // Obtain RGB or RGBA image from source image
    let is_rgb = img.color() == ColorType::Rgb8;
    let (mut src_rgb, mut src_rgba) = if is_rgb {
        (Some(img.into_rgb8()), None)
    } else {
        (None, Some(img.into_rgba8()))
    };

    // Closure used for image resizing logic
    let mut resize = |resizer: &mut Resizer,
                      dst_buffer: &mut Vec<u8>|
     -> Result<webp::WebPMemory, ThumbnailError> {
        let (src_slice, pixel_type, channels): (&mut [u8], PixelType, u32) = if is_rgb {
            (src_rgb.as_mut().unwrap().as_mut(), PixelType::U8x3, 3)
        } else {
            (src_rgba.as_mut().unwrap().as_mut(), PixelType::U8x4, 4)
        };

        let src_image = Image::from_slice_u8(src_width, src_height, src_slice, pixel_type)?;

        // Allocation of the destination buffer for the thumbnail
        dst_buffer.resize((new_width * new_height * channels) as usize, 0);
        let mut dst_image = Image::from_slice_u8(new_width, new_height, dst_buffer, pixel_type)?;

        // Resizing original image into the destination buffer
        resizer.resize(&src_image, &mut dst_image, &*RESIZE_ALG)?;

        Ok(if is_rgb {
            webp::Encoder::from_rgb(dst_image.buffer(), new_width, new_height)
        } else {
            webp::Encoder::from_rgba(dst_image.buffer(), new_width, new_height)
        }
        .encode(DEFAULT_QUALITY))
    };

    // Thumbnail generation
    let webp_data = RESIZE_CTX.with(|ctx_cell| match ctx_cell.try_borrow_mut() {
        Ok(mut guard) => {
            let ctx = &mut *guard;
            resize(&mut ctx.resizer, &mut ctx.dst_buffer)
        }
        // If context cannot be borrowed create new one
        Err(_) => {
            let mut ctx = ResizeContext::new();
            resize(&mut ctx.resizer, &mut ctx.dst_buffer)
        }
    })?;

    let output_path = thumbnail_dir.join(format!("{hash}.webp"));
    fs::write(&output_path, &*webp_data)?;

    Ok(())
}

fn read_image_orientation(path: &str) -> ImageResult<Orientation> {
    File::open(path)
        .ok()
        .and_then(|f| JpegDecoder::new(BufReader::new(f)).ok())
        .map(|mut dec| dec.orientation())
        .unwrap_or(Ok(Orientation::NoTransforms))
}

/// Extracts embedded cover image from the given path to the file.
fn extract_embedded_cover(input_path: &str) -> Result<DynamicImage, ThumbnailError> {
    let tagged_file = Probe::open(input_path)?.read()?;

    let picture = tagged_file
        .primary_tag()
        .and_then(|tag| tag.pictures().first())
        .or_else(|| {
            tagged_file
                .tags()
                .first()
                .and_then(|tag| tag.pictures().first())
        })
        .ok_or("No embedded picture found in media file")?;

    let img = image::load_from_memory(picture.data())?;
    Ok(img)
}

fn generate_thumbnail_from_image(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &Path,
) -> Result<(), ThumbnailError> {
    let orientation = read_image_orientation(input_path)?;
    let file = File::open(input_path)?;
    let reader = BufReader::with_capacity(64 * 1024, file);
    let mut img = ImageReader::new(reader).with_guessed_format()?.decode()?;
    img.apply_orientation(orientation);

    process_and_save_thumbnail(img, hash, thumbnail_dir)
}

fn generate_thumbnail_from_video(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &Path,
) -> Result<(), ThumbnailError> {
    if let Ok(img) = extract_embedded_cover(input_path) {
        if process_and_save_thumbnail(img, hash, thumbnail_dir).is_ok() {
            return Ok(());
        }
    }

    let ffmpeg_exe = ffmpeg_path();

    for seek_time in ["00:00:15", "00:00:05", "00:00:00"] {
        let ffmpeg_output = Command::new(&ffmpeg_exe)
            .args([
                "-ss",
                seek_time,
                "-i",
                input_path,
                "-vframes",
                "1",
                "-vf",
                format!("scale='min({MAX_WIDTH},iw)':min'({MAX_HEIGHT},ih)':force_original_aspect_ratio=decrease").as_str(),
                "-f",
                "image2pipe",
                "-c:v",
                "png",
                "-",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .output();

        match ffmpeg_output {
            Ok(output) if output.status.success() && !output.stdout.is_empty() => {
                let img = image::load_from_memory(&output.stdout)?;
                return process_and_save_thumbnail(img, hash, thumbnail_dir);
            }
            _ => continue,
        }
    }

    Err("Failed to extract frame from video".into())
}

fn generate_thumbnail_from_audio(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &Path,
) -> Result<(), ThumbnailError> {
    let img = extract_embedded_cover(input_path)?;
    process_and_save_thumbnail(img, hash, thumbnail_dir)
}

pub fn generate_thumbnail(
    input_path: &str,
    media_type: MediaType,
    hash: &str,
    thumbnail_dir: &Path,
) -> Result<(), ThumbnailError> {
    let result = match media_type {
        MediaType::Image => generate_thumbnail_from_image(input_path, hash, thumbnail_dir),
        MediaType::Video => generate_thumbnail_from_video(input_path, hash, thumbnail_dir),
        MediaType::Audio => generate_thumbnail_from_audio(input_path, hash, thumbnail_dir),
        MediaType::Unknown => Err("Unknown media type".into()),
    };

    result.or_else(|_| {
        let no_thumb_path = get_no_thumb_path_buf(thumbnail_dir, hash);

        if let Some(parent) = no_thumb_path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(no_thumb_path, &[]).map_err(ThumbnailError::from)
    })
}

pub fn delete_thumbnail(thumbnail_dir: PathBuf, hashes: Vec<String>) -> Result<(), ThumbnailError> {
    let delete_file = |hash: &String| -> Result<(), ThumbnailError> {
        let webp_path = thumbnail_dir.join(format!("{hash}.webp"));

        if let Err(e) = fs::remove_file(webp_path) {
            if e.kind() != io::ErrorKind::NotFound {
                return Err(e.into());
            }

            let no_thumb_path = get_no_thumb_path_buf(&thumbnail_dir, hash);

            if let Err(e2) = fs::remove_file(no_thumb_path) {
                if e2.kind() != io::ErrorKind::NotFound {
                    return Err(e2.into());
                }
            }
        }
        Ok(())
    };

    match hashes.len() {
        0 => Ok(()),
        1..1000 => hashes.iter().try_for_each(delete_file),
        _ => hashes.par_iter().try_for_each(delete_file),
    }
}
