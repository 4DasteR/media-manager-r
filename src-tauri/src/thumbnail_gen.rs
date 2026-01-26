use crate::data_sync::MediaType;
use fast_image_resize::images::Image;
use fast_image_resize::pixels::PixelType;
use fast_image_resize::{
    FilterType, ImageBufferError, ResizeAlg, ResizeError, ResizeOptions, Resizer,
};
use ffmpeg_sidecar::paths::ffmpeg_path;
use image::{ColorType, DynamicImage, ImageError};
use lofty::error::LoftyError;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use rayon::iter::ParallelIterator;
use rayon::prelude::IntoParallelRefIterator;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::io;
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

const DEFAULT_QUALITY: f32 = 90.0;
const VIDEO_SEEK_TIME: &'static str = "00:00:15";

const MAX_WIDTH: u32 = 600;
const MAX_HEIGHT: u32 = 450;

pub const THUMBNAIL_PREFIX: &'static Option<&str> = &Some("thumbnails");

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

fn process_and_save_thumbnail(
    mut img: DynamicImage,
    hash: &str,
    output_dir: &str,
) -> Result<(), ThumbnailError> {
    let src_width = img.width();
    let src_height = img.height();

    if src_width == 0 || src_height == 0 {
        return Err("Source image has zero dimensions".into());
    }

    let width_ratio = MAX_WIDTH as f64 / src_width as f64;
    let height_ratio = MAX_HEIGHT as f64 / src_height as f64;
    let ratio = width_ratio.min(height_ratio).min(1.0);

    let new_width = (((src_width as f64) * ratio).round() as u32).max(1);
    let new_height = (((src_height as f64) * ratio).round() as u32).max(1);

    let mut resizer = Resizer::new();
    let resize_alg = &ResizeOptions::new().resize_alg(ResizeAlg::Convolution(FilterType::Lanczos3));
    let webp_data = match img.color() {
        ColorType::Rgb8 => {
            if let Some(src_buffer) = img.as_mut_rgb8() {
                let src_image =
                    Image::from_slice_u8(src_width, src_height, src_buffer, PixelType::U8x3)?;

                let mut dst_image = Image::new(new_width, new_height, PixelType::U8x3);
                resizer.resize(&src_image, &mut dst_image, resize_alg)?;

                webp::Encoder::from_rgb(dst_image.buffer(), new_width, new_height)
                    .encode(DEFAULT_QUALITY)
            } else {
                return Err("Failed to convert image to RGB8 buffer".into());
            }
        }
        ColorType::Rgba8 => {
            if let Some(src_buffer) = img.as_mut_rgba8() {
                let src_image =
                    Image::from_slice_u8(src_width, src_height, src_buffer, PixelType::U8x4)?;

                let mut dst_image = Image::new(new_width, new_height, PixelType::U8x4);
                resizer.resize(&src_image, &mut dst_image, resize_alg)?;

                webp::Encoder::from_rgba(dst_image.buffer(), new_width, new_height)
                    .encode(DEFAULT_QUALITY)
            } else {
                return Err("Failed to convert image to RGBA8 buffer".into());
            }
        }
        _ => {
            let mut rgba_image = img.to_rgba8();
            let src_image =
                Image::from_slice_u8(src_width, src_height, rgba_image.as_mut(), PixelType::U8x4)?;

            let mut dst_image = Image::new(new_width, new_height, PixelType::U8x4);
            resizer.resize(&src_image, &mut dst_image, resize_alg)?;

            webp::Encoder::from_rgba(dst_image.buffer(), new_width, new_height)
                .encode(DEFAULT_QUALITY)
        }
    };

    let output_path = get_output_path(hash, output_dir);
    ensure_output_dir(&output_path)?;
    fs::write(&output_path, &*webp_data)?;

    Ok(())
}

pub fn generate_thumbnail_from_image(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &str,
) -> Result<(), ThumbnailError> {
    let img = image::open(input_path)?;
    process_and_save_thumbnail(img, hash, thumbnail_dir)
}

pub fn generate_thumbnail_from_video(
    input_path: &str,
    hash: &str,
    thumbnail_dir: &str,
) -> Result<(), ThumbnailError> {
    let ffmpeg_exe = ffmpeg_path();

    let ffmpeg_output = Command::new(&ffmpeg_exe)
        .args([
            "-ss",
            VIDEO_SEEK_TIME, // Seek to 5 seconds
            "-i",
            input_path, // Input file
            "-vframes",
            "1", // Extract single frame
            "-f",
            "image2pipe", // Output format to pipe
            "-c:v",
            "png", // Codec for the pipe
            "-",   // Output to stdout
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()?;

    if !ffmpeg_output.status.success() {
        let stderr = String::from_utf8_lossy(&ffmpeg_output.stderr);
        return Err(format!("ffmpeg failed to extract frame: {}", stderr).into());
    }

    if ffmpeg_output.stdout.is_empty() {
        return Err("ffmpeg produced no output to stdout".into());
    }

    let img = image::load_from_memory(&ffmpeg_output.stdout)?;
    process_and_save_thumbnail(img, hash, thumbnail_dir)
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

pub fn delete_thumbnail(
    thumbnail_dir: &str,
    hashes: HashSet<String>,
) -> Result<(), ThumbnailError> {
    let delete_file = |hash: &String| -> Result<(), ThumbnailError> {
        Ok(fs::remove_file(format!("{}/{}.webp", thumbnail_dir, hash))?)
    };

    match hashes.len() {
        0 => Ok(()),
        1..1000 => hashes.iter().try_for_each(delete_file),
        _ => hashes.par_iter().try_for_each(delete_file),
    }
}
