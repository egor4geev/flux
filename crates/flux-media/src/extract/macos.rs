//! macOS offline extraction via AVFoundation (`AVAssetReader` for audio, `AVAssetImageGenerator`
//! for video frames). Both APIs are thread-safe and run cleanly off the main thread.

use std::ffi::c_void;
use std::path::Path;
use std::ptr::NonNull;

use image::RgbImage;
use objc2::runtime::AnyObject;
use objc2_av_foundation::{
    AVAsset, AVAssetImageGenerator, AVAssetReader, AVAssetReaderStatus, AVAssetReaderTrackOutput,
    AVMediaTypeAudio, AVMediaTypeVideo, AVURLAsset,
};
use objc2_avf_audio::{
    AVFormatIDKey, AVLinearPCMBitDepthKey, AVLinearPCMIsBigEndianKey, AVLinearPCMIsFloatKey,
    AVLinearPCMIsNonInterleaved, AVNumberOfChannelsKey, AVSampleRateKey,
};
use objc2_core_audio_types::kAudioFormatLinearPCM;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGBitmapContextCreate, CGColorSpace, CGContext, CGImage, CGImageAlphaInfo,
};
use objc2_core_media::CMTime;
use objc2_foundation::{NSDictionary, NSNumber, NSString, NSURL};

use super::{DecodedAudio, MAX_AUDIO_SAMPLES, RawFrame, TARGET_SAMPLE_RATE, sample_timestamps_ms};
use crate::MediaError;

/// Decodes the first audio track of an AVFoundation-readable container (MP4/AAC, M4A, MOV, MP3,
/// WAV) directly into 16 kHz mono signed 16-bit PCM.
pub(super) fn decode_audio_16k(path: &Path) -> Result<DecodedAudio, MediaError> {
    let url_str = NSString::from_str(&path.to_string_lossy());
    // SAFETY: standard AVFoundation calls on valid Objective-C objects; all buffers are copied
    // before the sample buffer is dropped.
    unsafe {
        let url = NSURL::fileURLWithPath(&url_str);
        let asset = AVURLAsset::URLAssetWithURL_options(&url, None);
        let base_asset: &AVAsset = &asset;
        let audio_type = AVMediaTypeAudio
            .ok_or_else(|| MediaError::Unsupported("AVMediaTypeAudio unavailable".into()))?;
        #[allow(deprecated)]
        let tracks = base_asset.tracksWithMediaType(audio_type);
        if tracks.is_empty() {
            return Err(MediaError::Format("the file has no audio track".into()));
        }
        let track = tracks.objectAtIndex(0);

        let reader = AVAssetReader::assetReaderWithAsset_error(base_asset)
            .map_err(|err| MediaError::Format(format!("AVAssetReader: {err}")))?;

        let (
            Some(k_format),
            Some(k_rate),
            Some(k_channels),
            Some(k_bits),
            Some(k_big_endian),
            Some(k_float),
            Some(k_non_interleaved),
        ) = (
            AVFormatIDKey,
            AVSampleRateKey,
            AVNumberOfChannelsKey,
            AVLinearPCMBitDepthKey,
            AVLinearPCMIsBigEndianKey,
            AVLinearPCMIsFloatKey,
            AVLinearPCMIsNonInterleaved,
        )
        else {
            return Err(MediaError::Unsupported(
                "AVAudioSettings keys unavailable".into(),
            ));
        };

        let v_format = NSNumber::new_u32(kAudioFormatLinearPCM);
        let v_rate = NSNumber::new_f64(f64::from(TARGET_SAMPLE_RATE));
        let v_channels = NSNumber::new_u32(1);
        let v_bits = NSNumber::new_u32(16);
        let v_false = NSNumber::new_bool(false);

        let keys: [&NSString; 7] = [
            k_format,
            k_rate,
            k_channels,
            k_bits,
            k_big_endian,
            k_float,
            k_non_interleaved,
        ];
        let values: [&AnyObject; 7] = [
            &v_format,
            &v_rate,
            &v_channels,
            &v_bits,
            &v_false,
            &v_false,
            &v_false,
        ];
        let settings = NSDictionary::from_slices(&keys, &values);

        let output = AVAssetReaderTrackOutput::assetReaderTrackOutputWithTrack_outputSettings(
            &track,
            Some(&settings),
        );
        reader.addOutput(&output);
        if !reader.startReading() {
            let detail = reader
                .error()
                .map(|err| err.to_string())
                .unwrap_or_else(|| "could not start reading audio".into());
            return Err(MediaError::Format(detail));
        }

        let mut pcm_i16: Vec<i16> = Vec::new();
        let mut scratch: Vec<u8> = Vec::new();
        while pcm_i16.len() < MAX_AUDIO_SAMPLES {
            let Some(sample_buf) = output.copyNextSampleBuffer() else {
                break;
            };
            let Some(block_buf) = sample_buf.data_buffer() else {
                continue;
            };
            let len = block_buf.data_length();
            if len == 0 {
                continue;
            }
            scratch.resize(len, 0);
            let Some(dst) = NonNull::new(scratch.as_mut_ptr().cast::<c_void>()) else {
                continue;
            };
            let status = block_buf.copy_data_bytes(0, len, dst);
            if status != 0 {
                reader.cancelReading();
                return Err(MediaError::Format(format!(
                    "CMBlockBufferCopyDataBytes failed: {status}"
                )));
            }
            let remaining = MAX_AUDIO_SAMPLES - pcm_i16.len();
            for &chunk in scratch.as_chunks::<2>().0.iter().take(remaining) {
                pcm_i16.push(i16::from_le_bytes(chunk));
            }
        }

        if reader.status() == AVAssetReaderStatus::Failed {
            let detail = reader
                .error()
                .map(|err| err.to_string())
                .unwrap_or_else(|| "audio decoding failed".into());
            return Err(MediaError::Format(detail));
        }
        if reader.status() == AVAssetReaderStatus::Reading {
            reader.cancelReading();
        }
        if pcm_i16.is_empty() {
            return Err(MediaError::Format(
                "audio track contained no samples".into(),
            ));
        }

        let duration_ms = ((pcm_i16.len() as u64 * 1000) / u64::from(TARGET_SAMPLE_RATE)) as u32;
        Ok(DecodedAudio {
            pcm_i16,
            sample_rate: TARGET_SAMPLE_RATE,
            duration_ms,
        })
    }
}

/// Extracts evenly spaced RGB frames from a video file using `AVAssetImageGenerator`.
pub(super) fn extract_video_frames(
    path: &Path,
    max_frames: u32,
    interval_secs: f32,
    tile_size: u32,
) -> Result<(u32, Vec<RawFrame>), MediaError> {
    let url_str = NSString::from_str(&path.to_string_lossy());
    // SAFETY: standard AVFoundation + CoreGraphics calls with verified non-null buffers.
    unsafe {
        let url = NSURL::fileURLWithPath(&url_str);
        let asset = AVURLAsset::URLAssetWithURL_options(&url, None);
        let base_asset: &AVAsset = &asset;
        let video_type = AVMediaTypeVideo
            .ok_or_else(|| MediaError::Unsupported("AVMediaTypeVideo unavailable".into()))?;
        #[allow(deprecated)]
        let video_tracks = base_asset.tracksWithMediaType(video_type);
        if video_tracks.is_empty() {
            return Err(MediaError::Format("the file has no video track".into()));
        }

        #[allow(deprecated)]
        let dur_cm = base_asset.duration();
        let dur_secs = dur_cm.seconds();
        let duration_ms = if dur_secs.is_finite() && dur_secs > 0.0 {
            (dur_secs * 1000.0).round() as u32
        } else {
            0
        };

        let targets = sample_timestamps_ms(duration_ms, interval_secs, max_frames);
        let generator = AVAssetImageGenerator::assetImageGeneratorWithAsset(base_asset);
        generator.setAppliesPreferredTrackTransform(true);
        generator.setMaximumSize(CGSize::new(f64::from(tile_size), f64::from(tile_size)));
        let tol = CMTime::with_seconds(0.35, 600);
        generator.setRequestedTimeToleranceBefore(tol);
        generator.setRequestedTimeToleranceAfter(tol);

        let mut frames = Vec::with_capacity(targets.len());
        let mut last_err: Option<String> = None;

        for ts_ms in targets {
            let requested = CMTime::with_seconds(f64::from(ts_ms) / 1000.0, 600);
            let mut actual = CMTime::with_seconds(0.0, 600);
            #[allow(deprecated)]
            let cg_res = generator.copyCGImageAtTime_actualTime_error(requested, &mut actual);
            match cg_res {
                Ok(cg_image) => {
                    if let Some(rgb) = cg_image_to_rgb(&cg_image) {
                        let actual_secs = actual.seconds();
                        let actual_ms = if actual_secs.is_finite() && actual_secs >= 0.0 {
                            (actual_secs * 1000.0).round() as u32
                        } else {
                            ts_ms
                        };
                        frames.push(RawFrame {
                            timestamp_ms: actual_ms,
                            image: rgb,
                        });
                    }
                }
                Err(err) => {
                    last_err = Some(err.to_string());
                }
            }
        }

        if frames.is_empty() {
            return Err(MediaError::Format(
                last_err.unwrap_or_else(|| "could not extract any video frames".into()),
            ));
        }
        Ok((duration_ms, frames))
    }
}

/// Renders a `CGImage` into a tightly packed RGB8 `RgbImage`.
fn cg_image_to_rgb(cg_image: &CGImage) -> Option<RgbImage> {
    let width = CGImage::width(Some(cg_image));
    let height = CGImage::height(Some(cg_image));
    if width == 0 || height == 0 || width > 4096 || height > 4096 {
        return None;
    }
    let color_space = CGColorSpace::new_device_rgb()?;
    let bytes_per_row = width.checked_mul(4)?;
    let mut rgba = vec![0u8; bytes_per_row.checked_mul(height)?];
    let bitmap_info = CGImageAlphaInfo::PremultipliedLast.0;

    // SAFETY: `rgba` is sized for `width * height * 4` bytes and outlives `ctx`.
    let ctx = unsafe {
        CGBitmapContextCreate(
            rgba.as_mut_ptr().cast::<c_void>(),
            width,
            height,
            8,
            bytes_per_row,
            Some(&color_space),
            bitmap_info,
        )
    }?;
    let rect = CGRect::new(
        CGPoint::new(0.0, 0.0),
        CGSize::new(width as f64, height as f64),
    );
    CGContext::draw_image(Some(&ctx), rect, Some(cg_image));
    drop(ctx);

    let mut rgb = Vec::with_capacity(width * height * 3);
    for px in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&px[..3]);
    }
    RgbImage::from_raw(width as u32, height as u32, rgb)
}
