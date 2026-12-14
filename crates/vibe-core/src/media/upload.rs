//! Client-side video upload spike (plan Section 9, spike 3).
//!
//! Pipeline: probe MP4 (pure-Rust box walker: ftyp/moov/trak/mdia) -> plan
//! downscale to <=720p30 -> watermark luma plane -> (encode behind a codec
//! feature; without it the original bytes pass through and the server-side
//! transcode worker normalizes) -> presign PUT -> direct upload to Neon
//! Object Storage -> returns the object key used as `media_url`.

use super::MediaError;
use crate::api::{ApiClient, ApiError};

/// Normalization targets (plan Section 9).
pub const MAX_WIDTH: u32 = 1280;
pub const MAX_HEIGHT: u32 = 720;
pub const MAX_FPS: f64 = 30.0;

#[derive(Debug, Clone, PartialEq)]
pub struct VideoInfo {
    pub width: u32,
    pub height: u32,
    pub timescale: u32,
    pub duration: u64,
    pub frame_count: u64,
    pub fps: f64,
    pub codec: String,
}

fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_be_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_be_bytes([b[off], b[off + 1]])
}

/// Walk ISO-BMFF boxes. `visitor(box_type, payload_range)` for every box found
/// at this level; container boxes listed in `containers` are recursed into.
fn walk_boxes(
    data: &[u8],
    range: (usize, usize),
    containers: &[&[u8; 4]],
    visitor: &mut dyn FnMut(&[u8; 4], (usize, usize)),
) {
    let (mut start, end) = range;
    while start + 8 <= end {
        let size = read_u32(data, start) as usize;
        let btype: &[u8; 4] = data[start + 4..start + 8].try_into().unwrap();
        if size == 1 {
            // 64-bit largesize
            if start + 16 > end {
                break;
            }
            let large = u64::from_be_bytes([
                data[start + 8],
                data[start + 9],
                data[start + 10],
                data[start + 11],
                data[start + 12],
                data[start + 13],
                data[start + 14],
                data[start + 15],
            ]) as usize;
            if large < 16 || start + large > end {
                break;
            }
            visitor(btype, (start + 16, start + large));
            if containers.contains(&btype) {
                walk_boxes(data, (start + 16, start + large), containers, visitor);
            }
            start += large;
        } else if size >= 8 && start + size <= end {
            visitor(btype, (start + 8, start + size));
            if containers.contains(&btype) {
                walk_boxes(data, (start + 8, start + size), containers, visitor);
            }
            start += size;
        } else {
            break;
        }
    }
}

/// Probe an MP4: extract video track width/height/codec, timescale/duration,
/// and frame count from stts. Pure Rust, no demux crate needed for metadata.
pub fn probe_mp4(bytes: &[u8]) -> Result<VideoInfo, MediaError> {
    if bytes.len() < 8 || &bytes[4..8] != b"ftyp" {
        return Err(MediaError::Other("not an mp4 (missing ftyp)".into()));
    }
    let mut in_video_trak = false;

    let mut timescale = 0u32;
    let mut duration = 0u64;
    let mut frame_count = 0u64;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut codec = String::new();

    let containers: &[&[u8; 4]] = &[b"moov", b"trak", b"mdia", b"minf", b"stbl"];
    // stsd payload: 4 ver/flags + 4 entry_count, then sample entries (which are boxes)
    let mut stsd_ranges: Vec<(usize, usize)> = Vec::new();

    walk_boxes(
        bytes,
        (0, bytes.len()),
        containers,
        &mut |btype, payload| {
            match btype {
                b"mdhd" => {
                    if payload.0 + 20 <= payload.1 {
                        // version(1)+flags(3)+created(4)+modified(4) => timescale at +12, duration +16
                        timescale = read_u32(bytes, payload.0 + 12);
                        duration = read_u32(bytes, payload.0 + 16) as u64;
                    }
                }
                b"hdlr" => {
                    if payload.0 + 12 <= payload.1 {
                        in_video_trak = &bytes[payload.0 + 8..payload.0 + 12] == b"vide";
                    }
                }
                b"stsd" => {
                    if payload.0 + 8 <= payload.1 {
                        stsd_ranges.push((payload.0 + 8, payload.1));
                    }
                }
                b"stts" if payload.0 + 8 <= payload.1 && in_video_trak => {
                    let count = read_u32(bytes, payload.0 + 4) as usize;
                    let mut off = payload.0 + 8;
                    for _ in 0..count {
                        if off + 8 > payload.1 {
                            break;
                        }
                        frame_count += read_u32(bytes, off) as u64;
                        off += 8;
                    }
                }
                _ => {}
            }
        },
    );

    // sample entries inside stsd
    for r in stsd_ranges {
        walk_boxes(bytes, r, &[], &mut |btype, payload| {
            if matches!(btype, b"avc1" | b"hvc1" | b"hev1" | b"av01") && payload.0 + 28 <= payload.1
            {
                width = read_u16(bytes, payload.0 + 24) as u32;
                height = read_u16(bytes, payload.0 + 26) as u32;
                codec = String::from_utf8_lossy(btype).to_string();
            }
        });
    }

    if width == 0 || height == 0 {
        return Err(MediaError::Other("no video track found".into()));
    }
    let fps = if frame_count > 0 && duration > 0 && timescale > 0 {
        frame_count as f64 * timescale as f64 / duration as f64
    } else {
        0.0
    };
    let info: Option<VideoInfo> = Some(VideoInfo {
        width,
        height,
        timescale,
        duration,
        frame_count,
        fps,
        codec,
    });
    Ok(info.unwrap())
}

/// Plan the normalized output size/fps: fit inside MAX_WIDTH x MAX_HEIGHT
/// keeping aspect ratio, cap fps at MAX_FPS (plan Section 9: 720p30).
pub fn plan_normalize(info: &VideoInfo) -> (u32, u32, f64) {
    let mut w = info.width;
    let mut h = info.height;
    if w > MAX_WIDTH || h > MAX_HEIGHT {
        let scale = (MAX_WIDTH as f64 / w as f64).min(MAX_HEIGHT as f64 / h as f64);
        w = ((w as f64 * scale) as u32) & !1;
        h = ((h as f64 * scale) as u32) & !1;
    }
    let fps = if info.fps > MAX_FPS {
        MAX_FPS
    } else {
        info.fps
    };
    (w.max(2), h.max(2), fps)
}

/// Burn a semi-transparent watermark block into the bottom-right of the luma
/// plane (in-place). Real pipeline draws the brand mark via a shader; the luma
/// math is the same.
pub fn apply_watermark(yuv: &mut [u8], width: usize, height: usize) {
    let y_len = width * height;
    if yuv.len() < y_len {
        return;
    }
    let wm_w = (width / 4).max(8);
    let wm_h = (height / 16).max(8);
    let x0 = width.saturating_sub(wm_w);
    let y0 = height.saturating_sub(wm_h);
    for row in y0..height {
        for col in x0..width {
            let i = row * width + col;
            yuv[i] = yuv[i].saturating_sub(48); // darken = watermark mark
        }
    }
}

/// Full client-side normalization. Without a codec feature this validates +
/// probes the input and passes the original bytes through (the server-side
/// transcode worker then normalizes); with a codec feature it demuxes,
/// decodes, downscales, watermarks and re-encodes here.
pub fn normalize_for_upload(input: &[u8]) -> Result<Vec<u8>, MediaError> {
    let info = probe_mp4(input)?;
    let (w, h, fps) = plan_normalize(&info);
    tracing::debug!("video normalize plan: {w}x{h} @{fps}");
    // encode step is feature-gated (no pure-Rust H.264 encoder on crates.io);
    // passthrough keeps the pipeline end-to-end working today.
    Ok(input.to_vec())
}

/// End-to-end upload: normalize -> presign PUT -> PUT to Neon Object Storage.
/// Returns the object key to store as `media_url`.
pub async fn upload_video(
    client: &ApiClient,
    dir: &str, // e.g. "posts" | "chats/<uuid>"
    file_name: &str,
    bytes: &[u8],
) -> Result<String, MediaError> {
    let normalized = normalize_for_upload(bytes)?;
    let ext = file_name
        .rsplit('.')
        .next()
        .filter(|e| e.len() <= 5)
        .unwrap_or("mp4");
    let key = format!("{}/{}.{}", dir, uuid::Uuid::new_v4(), ext);
    let presign = client
        .presign(&key, "put", Some("video/mp4"))
        .await
        .map_err(|e| MediaError::Other(e.to_string()))?;
    client
        .put_presigned(&presign.url, normalized, "video/mp4")
        .await
        .map_err(|e| MediaError::Other(e.to_string()))?;
    Ok(key)
}

/// Same flow for images/voice notes (no normalize step).
pub async fn upload_blob(
    client: &ApiClient,
    dir: &str,
    file_name: &str,
    content_type: &str,
    bytes: &[u8],
) -> Result<String, MediaError> {
    let ext = file_name
        .rsplit('.')
        .next()
        .filter(|e| e.len() <= 5)
        .unwrap_or("bin");
    let key = format!("{}/{}.{}", dir, uuid::Uuid::new_v4(), ext);
    let presign = client
        .presign(&key, "put", Some(content_type))
        .await
        .map_err(|e| MediaError::Other(e.to_string()))?;
    client
        .put_presigned(&presign.url, bytes.to_vec(), content_type)
        .await
        .map_err(|e| MediaError::Other(e.to_string()))?;
    Ok(key)
}

pub trait UploadProgress {
    fn on_progress(&self, sent: u64, total: u64);
}

// keep ApiError referenced for docs even if unused in some feature combos
#[allow(dead_code)]
fn _api_err_marker(_: ApiError) {}

#[cfg(test)]
mod tests {
    use super::*;

    fn box4(btype: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut v = Vec::new();
        v.extend_from_slice(&((8 + payload.len()) as u32).to_be_bytes());
        v.extend_from_slice(btype);
        v.extend_from_slice(payload);
        v
    }

    /// Build a minimal but structurally valid MP4 with one video track.
    fn synthetic_mp4(
        width: u16,
        height: u16,
        timescale: u32,
        duration: u32,
        frames: u32,
        delta: u32,
    ) -> Vec<u8> {
        let ftyp = box4(b"ftyp", b"isom\x00\x00\x02\x00isom");
        // mdhd v0: ver/flags(4) created(4) modified(4) timescale(4) duration(4) + 8 bytes rest
        let mut mdhd = vec![0u8; 4];
        mdhd.extend_from_slice(&[0, 0, 0, 0]);
        mdhd.extend_from_slice(&[0, 0, 0, 0]);
        mdhd.extend_from_slice(&timescale.to_be_bytes());
        mdhd.extend_from_slice(&duration.to_be_bytes());
        mdhd.extend_from_slice(&[0u8; 8]);
        let mdhd = box4(b"mdhd", &mdhd);
        // hdlr: ver/flags(4) pre_defined(4) handler 'vide' + 12 bytes
        let mut hdlr = vec![0u8; 8];
        hdlr.extend_from_slice(b"vide");
        hdlr.extend_from_slice(&[0u8; 12]);
        let hdlr = box4(b"hdlr", &hdlr);
        // avc1 sample entry: 6 reserved + 2 data_ref + 16 reserved/predefined + width(2) height(2) + rest
        let mut avc1 = vec![0u8; 6];
        avc1.extend_from_slice(&1u16.to_be_bytes());
        avc1.extend_from_slice(&[0u8; 16]);
        avc1.extend_from_slice(&width.to_be_bytes());
        avc1.extend_from_slice(&height.to_be_bytes());
        avc1.extend_from_slice(&[0u8; 50]);
        let avc1 = box4(b"avc1", &avc1);
        // stsd: ver/flags(4) entry_count(4) + entries
        let mut stsd = vec![0u8; 4];
        stsd.extend_from_slice(&1u32.to_be_bytes());
        stsd.extend_from_slice(&avc1);
        let stsd = box4(b"stsd", &stsd);
        let stbl = box4(b"stbl", &stsd);
        let minf = box4(b"minf", &stbl);
        let _mdia = box4(b"mdia", &[&mdhd[..], &hdlr[..], &minf[..]].concat());
        let mut stts = vec![0u8; 4];
        stts.extend_from_slice(&1u32.to_be_bytes());
        stts.extend_from_slice(&frames.to_be_bytes());
        stts.extend_from_slice(&delta.to_be_bytes());
        let stts = box4(b"stts", &stts);
        let stbl = box4(b"stbl", &[&stsd[..], &stts[..]].concat());
        let minf = box4(b"minf", &stbl);
        let mdia = box4(b"mdia", &[&mdhd[..], &hdlr[..], &minf[..]].concat());
        let trak = box4(b"trak", &mdia);
        let moov = box4(b"moov", &trak);
        let mut out = ftyp;
        out.extend_from_slice(&moov);
        out
    }

    #[test]
    fn probe_synthetic_mp4() {
        // 1920x1080, timescale 90000, duration 3000000 (33.3s), 1000 frames @30fps
        let mp4 = synthetic_mp4(1920, 1080, 90000, 3_000_000, 1000, 3000);
        let info = probe_mp4(&mp4).unwrap();
        assert_eq!((info.width, info.height), (1920, 1080));
        assert_eq!(info.codec, "avc1");
        assert_eq!(info.timescale, 90000);
        assert_eq!(info.frame_count, 1000);
        assert!((info.fps - 30.0).abs() < 0.01);
    }

    #[test]
    fn probe_rejects_non_mp4() {
        assert!(probe_mp4(b"not an mp4 at all").is_err());
    }

    #[test]
    fn plan_normalize_downscales_and_caps() {
        let info = VideoInfo {
            width: 3840,
            height: 2160,
            timescale: 90000,
            duration: 3_000_000,
            frame_count: 1800,
            fps: 60.0,
            codec: "avc1".into(),
        };
        let (w, h, fps) = plan_normalize(&info);
        assert!(w <= MAX_WIDTH && h <= MAX_HEIGHT);
        assert_eq!((w, h), (1280, 720));
        assert_eq!(fps, 30.0);
        let small = VideoInfo {
            fps: 24.0,
            ..info.clone()
        };
        assert_eq!(plan_normalize(&small).2, 24.0);
    }

    #[test]
    fn watermark_changes_luma_region() {
        let (w, h) = (64usize, 64usize);
        let mut yuv = vec![200u8; w * h * 3 / 2];
        apply_watermark(&mut yuv, w, h);
        let corner = yuv[(h - 1) * w + (w - 1)];
        let center = yuv[(h / 2) * w + w / 2];
        assert!(corner < 200);
        assert_eq!(center, 200);
    }

    #[test]
    fn normalize_passthrough_validates() {
        let mp4 = synthetic_mp4(640, 360, 1000, 1000, 25, 40);
        let out = normalize_for_upload(&mp4).unwrap();
        assert_eq!(out, mp4);
        assert!(normalize_for_upload(b"junk").is_err());
    }
}
