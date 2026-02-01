use crate::data_sync::MediaType;
use fast_image_resize::images::Image;
use fast_image_resize::pixels::PixelType;
use fast_image_resize::{
    CpuExtensions, FilterType, ImageBufferError, ResizeAlg, ResizeError, ResizeOptions, Resizer,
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
use sha2::{Digest, Sha256};
use std::cell::RefCell;
use std::fs;
use std::fs::File;
use std::io;
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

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

struct ResizeContext {
    resizer: Resizer,
    dst_buffer: Vec<u8>,
}

impl ResizeContext {
    fn new() -> Self {
        let mut resizer = Resizer::new();

        #[cfg(target_arch = "x86_64")]
        unsafe {
            if std::arch::is_x86_feature_detected!("avx2") {
                resizer.set_cpu_extensions(CpuExtensions::Avx2);
            } else if std::arch::is_x86_feature_detected!("sse4.1") {
                resizer.set_cpu_extensions(CpuExtensions::Sse4_1);
            }
        }

        #[cfg(target_arch = "aarch64")]
        unsafe {
            resizer.set_cpu_extensions(CpuExtensions::Neon);
        }

        Self {
            resizer,
            dst_buffer: Vec::with_capacity((MAX_WIDTH * MAX_HEIGHT * 4) as usize),
        }
    }
}

thread_local! {
    static RESIZE_CTX: RefCell<ResizeContext> = RefCell::new(ResizeContext::new());
}

static RESIZE_ALG: std::sync::LazyLock<ResizeOptions> = std::sync::LazyLock::new(|| {
    ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Bilinear))
});

const DEFAULT_QUALITY: f32 = 90.0;
const MAX_WIDTH: u32 = 600;
const MAX_HEIGHT: u32 = 450;
pub const THUMBNAIL_PREFIX: &Option<&str> = &Some("thumbnails");

pub fn sha256(input: &str) -> String {
    let mut hasher = Sha256::new();
    Digest::update(&mut hasher, input.as_bytes());
    format!("{:x}", hasher.finalize())
}

fn get_output_path(hash: &str, output_dir: &str) -> PathBuf {
    Path::new(output_dir).join(format!("{}.webp", hash))
}

fn ensure_output_dir(output_path: &Path) -> Result<(), ThumbnailError> {
    if let Some(parent) = output_path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

fn encode_and_save_direct(
    img: &DynamicImage,
    hash: &str,
    output_dir: &str,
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

    let output_path = get_output_path(hash, output_dir);
    ensure_output_dir(&output_path)?;
    fs::write(&output_path, &*webp_data)?;
    Ok(())
}

fn process_and_save_thumbnail(
    img: DynamicImage,
    hash: &str,
    output_dir: &str,
) -> Result<(), ThumbnailError> {
    let src_width = img.width();
    let src_height = img.height();

    if src_width == 0 || src_height == 0 {
        return Err("Source image has zero dimensions".into());
    }

    if src_width <= MAX_WIDTH && src_height <= MAX_HEIGHT {
        return encode_and_save_direct(&img, hash, output_dir);
    }

    let ratio = (MAX_WIDTH as f64 / src_width as f64).min(MAX_HEIGHT as f64 / src_height as f64);

    let new_width = ((src_width as f64 * ratio).round() as u32).max(1);
    let new_height = ((src_height as f64 * ratio).round() as u32).max(1);

    let is_rgb = img.color() == ColorType::Rgb8;
    let (mut src_rgb, mut src_rgba) = if is_rgb {
        (Some(img.into_rgb8()), None)
    } else {
        (None, Some(img.into_rgba8()))
    };

    let mut resize = |resizer: &mut Resizer,
                      dst_buffer: &mut Vec<u8>|
     -> Result<webp::WebPMemory, ThumbnailError> {
        let (src_slice, pixel_type, channels): (&mut [u8], PixelType, u32) = if is_rgb {
            (src_rgb.as_mut().unwrap().as_mut(), PixelType::U8x3, 3)
        } else {
            (src_rgba.as_mut().unwrap().as_mut(), PixelType::U8x4, 4)
        };

        let src_image = Image::from_slice_u8(src_width, src_height, src_slice, pixel_type)?;

        dst_buffer.resize((new_width * new_height * channels) as usize, 0);
        let mut dst_image = Image::from_slice_u8(new_width, new_height, dst_buffer, pixel_type)?;

        resizer.resize(&src_image, &mut dst_image, &*RESIZE_ALG)?;

        Ok(if is_rgb {
            webp::Encoder::from_rgb(dst_image.buffer(), new_width, new_height)
        } else {
            webp::Encoder::from_rgba(dst_image.buffer(), new_width, new_height)
        }
        .encode(DEFAULT_QUALITY))
    };

    let webp_data = RESIZE_CTX.with(|ctx_cell| match ctx_cell.try_borrow_mut() {
        Ok(mut guard) => {
            let ctx = &mut *guard;
            resize(&mut ctx.resizer, &mut ctx.dst_buffer)
        }
        Err(_) => {
            let mut ctx = ResizeContext::new();
            resize(&mut ctx.resizer, &mut ctx.dst_buffer)
        }
    })?;

    let output_path = get_output_path(hash, output_dir);
    ensure_output_dir(&output_path)?;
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

pub fn generate_thumbnail_from_image(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &str,
) -> Result<(), ThumbnailError> {
    let orientation = read_image_orientation(input_path)?;
    let file = File::open(input_path)?;
    let reader = BufReader::with_capacity(64 * 1024, file);
    let mut img = ImageReader::new(reader).with_guessed_format()?.decode()?;
    img.apply_orientation(orientation);

    process_and_save_thumbnail(img, hash, thumbnail_dir)
}

pub fn generate_thumbnail_from_video(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &str,
) -> Result<(), ThumbnailError> {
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
                "scale='min(600,iw)':min'(450,ih)':force_original_aspect_ratio=decrease",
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

pub fn generate_thumbnail_from_audio(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &str,
) -> Result<(), ThumbnailError> {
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
        .ok_or("No embedded picture found in audio file")?;

    let img = image::load_from_memory(picture.data()).map_err(|e| e.to_string())?;
    process_and_save_thumbnail(img, hash, thumbnail_dir)
}

pub fn generate_thumbnail(
    input_path: &str,
    media_type: &MediaType,
    hash: &str,
    thumbnail_dir: &str,
) -> Result<(), ThumbnailError> {
    match media_type {
        MediaType::Image => generate_thumbnail_from_image(input_path, hash, thumbnail_dir),
        MediaType::Video => generate_thumbnail_from_video(input_path, hash, thumbnail_dir),
        MediaType::Audio => generate_thumbnail_from_audio(input_path, hash, thumbnail_dir),
        MediaType::Unknown => Err("Unknown media type".into()),
    }
}

pub fn delete_thumbnail(thumbnail_dir: &str, hashes: Vec<String>) -> Result<(), ThumbnailError> {
    let delete_file = |hash: &String| -> Result<(), ThumbnailError> {
        let path = format!("{}/{}.webp", thumbnail_dir, hash);
        match fs::remove_file(path) {
            Ok(_) => Ok(()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(ThumbnailError::from(e)),
        }
    };

    match hashes.len() {
        0 => Ok(()),
        1..1000 => hashes.iter().try_for_each(delete_file),
        _ => hashes.par_iter().try_for_each(delete_file),
    }
}
