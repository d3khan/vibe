//! Wallpaper render spike (plan Section 9, spike 1).
//!
//! Render path: decoded YUV420 frame -> RGBA8 buffer (`yuv420_to_rgba`, BT.601)
//! -> `FrameRing` holding the latest frame, which the UI uploads as a Slint/wgpu
//! texture behind the window. Codec decode (H.264/HEVC/AV1) plugs into
//! `WallpaperRenderer::load` behind a codec feature; until then `load` reports
//! `FeatureDisabled` and tests feed synthetic frames directly into the ring.

use super::{Frame, MediaError, WallpaperPlayer};

/// RGBA8 frame ready to become a GPU texture / Slint image.
#[derive(Debug, Clone)]
pub struct RgbaFrame {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Keeps only the most recent frame (wallpaper = latest decoded frame, no queue).
#[derive(Debug, Default)]
pub struct FrameRing {
    latest: Option<RgbaFrame>,
    frames_seen: u64,
}

impl FrameRing {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, frame: &Frame) {
        self.latest = Some(RgbaFrame {
            width: frame.width,
            height: frame.height,
            rgba: yuv420_to_rgba(&frame.yuv, frame.width as usize, frame.height as usize),
        });
        self.frames_seen += 1;
    }

    pub fn latest(&self) -> Option<&RgbaFrame> {
        self.latest.as_ref()
    }

    pub fn frames_seen(&self) -> u64 {
        self.frames_seen
    }
}

/// YUV420 planar (I420: Y plane, then U, then V, each quarter resolution) -> RGBA8.
/// BT.601 limited-range, the format h264bsd/rust_h264-style decoders output.
pub fn yuv420_to_rgba(yuv: &[u8], width: usize, height: usize) -> Vec<u8> {
    let y_len = width * height;
    let uv_len = y_len / 4;
    let (y_plane, rest) = yuv.split_at(y_len.min(yuv.len()));
    let (u_plane, v_plane) = rest.split_at(uv_len.min(rest.len()));
    let u_plane = if u_plane.len() < uv_len {
        u_plane
    } else {
        u_plane
    };
    let v_plane = if v_plane.len() >= uv_len {
        &v_plane[..uv_len]
    } else {
        v_plane
    };

    let mut out = vec![0u8; width * height * 4];
    for row in 0..height {
        for col in 0..width {
            let yi = row * width + col;
            let y = y_plane.get(yi).copied().unwrap_or(16) as i32;
            let uvi = (row / 2) * (width / 2) + (col / 2);
            let u = u_plane.get(uvi).copied().unwrap_or(128) as i32 - 128;
            let v = v_plane.get(uvi).copied().unwrap_or(128) as i32 - 128;
            let c = y - 16;
            let r = (298 * c + 409 * v + 128) >> 8;
            let g = (298 * c - 100 * u - 208 * v + 128) >> 8;
            let b = (298 * c + 516 * u + 128) >> 8;
            let o = yi * 4;
            out[o] = r.clamp(0, 255) as u8;
            out[o + 1] = g.clamp(0, 255) as u8;
            out[o + 2] = b.clamp(0, 255) as u8;
            out[o + 3] = 255;
        }
    }
    out
}

/// Spike player: owns the frame ring + play/pause state. Battery/hidden
/// auto-pause is a flag consumed by the platform lifecycle hook.
pub struct WallpaperRenderer {
    pub ring: FrameRing,
    playing: bool,
    auto_pause_on_hidden: bool,
}

impl WallpaperRenderer {
    pub fn new() -> Self {
        Self {
            ring: FrameRing::new(),
            playing: false,
            auto_pause_on_hidden: true,
        }
    }

    pub fn is_playing(&self) -> bool {
        self.playing
    }

    /// Feed a decoded frame (called by the decoder thread each frame).
    pub fn push_frame(&mut self, frame: &Frame) {
        if self.playing {
            self.ring.push(frame);
        }
    }
}

impl Default for WallpaperRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl WallpaperPlayer for WallpaperRenderer {
    fn load(&mut self, _normalized_mp4: &[u8]) -> Result<(), MediaError> {
        // Codec decode lands here behind a codec feature (h264bsd for H.264,
        // rav1d for AV1). The render path below the codec is already real.
        Err(MediaError::FeatureDisabled)
    }

    fn play(&mut self) {
        self.playing = true;
    }

    fn pause(&mut self) {
        self.playing = false;
    }

    fn set_auto_pause_on_hidden(&mut self, enabled: bool) {
        self.auto_pause_on_hidden = enabled;
        if enabled {
            self.playing = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_frame(w: u32, h: u32, y_val: u8) -> Frame {
        let y_len = (w * h) as usize;
        let uv_len = y_len / 4;
        let mut yuv = vec![y_val; y_len + 2 * uv_len];
        for b in &mut yuv[y_len..] {
            *b = 128; // neutral chroma
        }
        Frame {
            pts: 0,
            width: w,
            height: h,
            yuv,
        }
    }

    #[test]
    fn yuv420_to_rgba_size_and_grey() {
        let f = synthetic_frame(4, 4, 128);
        let rgba = yuv420_to_rgba(&f.yuv, 4, 4);
        assert_eq!(rgba.len(), 4 * 4 * 4);
        // neutral chroma + mid luma -> r == g == b, alpha 255
        let px = &rgba[0..4];
        assert_eq!(px[3], 255);
        assert!((px[0] as i32 - px[1] as i32).abs() <= 2);
        assert!((px[1] as i32 - px[2] as i32).abs() <= 2);
    }

    #[test]
    fn frame_ring_keeps_latest_and_counts() {
        let mut ring = FrameRing::new();
        ring.push(&synthetic_frame(8, 8, 100));
        ring.push(&synthetic_frame(16, 16, 200));
        let latest = ring.latest().unwrap();
        assert_eq!((latest.width, latest.height), (16, 16));
        assert_eq!(latest.rgba.len(), 16 * 16 * 4);
        assert_eq!(ring.frames_seen(), 2);
    }

    #[test]
    fn player_pause_drops_frames() {
        let mut p = WallpaperRenderer::new();
        p.push_frame(&synthetic_frame(4, 4, 50));
        assert_eq!(p.ring.frames_seen(), 0); // not playing yet
        p.play();
        p.push_frame(&synthetic_frame(4, 4, 50));
        assert_eq!(p.ring.frames_seen(), 1);
        p.set_auto_pause_on_hidden(true);
        assert!(!p.is_playing());
        p.push_frame(&synthetic_frame(4, 4, 50));
        assert_eq!(p.ring.frames_seen(), 1);
    }
}
