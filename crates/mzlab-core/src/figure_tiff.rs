//! Classic little-endian TIFF for a frozen, top-down RGBA8 preview. The input
//! uses straight alpha, including RGB under transparent pixels. Stream strips
//! without seeking or allocating another raster. DPI changes only the metadata.
//! An opaque raster is written as RGB: journals refuse a TIFF with an alpha channel.

use std::io::{self, Write};

pub const MAX_PIXELS: u32 = 16_777_216;
pub const MAX_STRIP_BYTES: u32 = 256 * 1024;
pub const MAX_STRIPS: u32 = 4096;

/// Pixels converted at a time from RGBA to RGB.
const RGB_PIXELS: usize = 16 * 1024;

#[derive(Debug)]
pub enum TiffError {
    Dimensions,
    Resolution,
    StripLimit,
    PixelLength,
    Output(io::Error),
}

/// Immutable layout. Call `new` before reading any pixels or opening the sink.
#[derive(Debug)]
pub struct Layout {
    width: u32,
    height: u32,
    dpi: u32,
    channels: u32,
    rows: u32,
    strips: u32,
    strip_bytes: u32,
    data_bytes: u32,
    start: u32,
}

impl Layout {
    /// The RGBA layout. A positive integer DPI is represented exactly as a TIFF RATIONAL.
    pub fn new(width: u32, height: u32, dpi: u32) -> Result<Self, TiffError> {
        if dpi == 0 {
            return Err(TiffError::Resolution);
        }
        width
            .checked_mul(height)
            .filter(|n| (1..=MAX_PIXELS).contains(n))
            .ok_or(TiffError::Dimensions)?;
        Self::with_channels(width, height, dpi, 4)
    }

    /// The layout for these pixels: RGB without the alpha channel when every pixel is opaque.
    pub fn for_pixels(self, rgba: &[u8]) -> Result<Self, TiffError> {
        if rgba.len() != self.pixel_bytes() {
            return Err(TiffError::PixelLength);
        }
        if rgba.chunks_exact(4).all(|p| p[3] == 255) {
            Self::with_channels(self.width, self.height, self.dpi, 3)
        } else {
            Ok(self)
        }
    }

    fn with_channels(width: u32, height: u32, dpi: u32, channels: u32) -> Result<Self, TiffError> {
        // A nonempty raster under the pixel cap bounds both stride and size to 64 MiB.
        let stride = width * channels;
        let rows = (MAX_STRIP_BYTES / stride).min(64);
        if rows == 0 || height > rows * MAX_STRIPS {
            return Err(TiffError::StripLimit);
        }
        let strips = height.div_ceil(rows);
        // Single LONGs live inside their directory entries. Otherwise reserve
        // two arrays of at most 4096 LONGs. The last offset fits classic TIFF.
        let start = if strips == 1 {
            offsets(channels)
        } else {
            offsets(channels) + 8 * strips
        };
        Ok(Self {
            width,
            height,
            dpi,
            channels,
            rows,
            strips,
            strip_bytes: stride * rows,
            data_bytes: stride * height,
            start,
        })
    }

    /// The length of the RGBA input.
    pub fn pixel_bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }

    pub fn file_bytes(&self) -> usize {
        (self.start + self.data_bytes) as usize
    }

    /// The sink must start at offset zero. An RGB layout leaves the alpha out. Discard partial output on I/O failure.
    pub fn write(&self, rgba: &[u8], out: &mut impl Write) -> Result<(), TiffError> {
        if rgba.len() != self.pixel_bytes() {
            return Err(TiffError::PixelLength);
        }
        self.header(out).map_err(TiffError::Output)?;
        if self.channels == 4 {
            for strip in rgba.chunks(self.strip_bytes as usize) {
                out.write_all(strip).map_err(TiffError::Output)?;
            }
            return Ok(());
        }
        let mut rgb = Vec::with_capacity(RGB_PIXELS.min(rgba.len() / 4) * 3);
        for part in rgba.chunks(RGB_PIXELS * 4) {
            rgb.clear();
            for p in part.chunks_exact(4) {
                rgb.extend_from_slice(&p[..3]);
            }
            out.write_all(&rgb).map_err(TiffError::Output)?;
        }
        Ok(())
    }

    fn header(&self, out: &mut impl Write) -> io::Result<()> {
        let n = self.strips;
        let (bits, places) = (bits(self.channels), offsets(self.channels));
        let resolution = bits + 8;
        let (place, counts) = if n == 1 {
            (self.start, self.data_bytes)
        } else {
            (places, places + 4 * n)
        };
        // Sorted IFD. SHORT fields occupy the low two bytes in little-endian order.
        let tags: [(u16, u16, u32, u32); 14] = [
            (256, 4, 1, self.width),
            (257, 4, 1, self.height),
            (258, 3, self.channels, bits),
            (259, 3, 1, 1), // uncompressed
            (262, 3, 1, 2), // RGB
            (273, 4, n, place),
            (277, 3, 1, self.channels),
            (278, 4, 1, self.rows),
            (279, 4, n, counts),
            (282, 5, 1, resolution),
            (283, 5, 1, resolution),
            (284, 3, 1, 1), // interleaved
            (296, 3, 1, 2), // inches
            (338, 3, 1, 2), // unassociated alpha, the last one: left out of RGB
        ];
        out.write_all(b"II\x2a\0\x08\0\0\0")?;
        let tags = &tags[..tag_count(self.channels) as usize];
        out.write_all(&(tags.len() as u16).to_le_bytes())?;
        for (tag, kind, count, value) in tags {
            out.write_all(&tag.to_le_bytes())?;
            out.write_all(&kind.to_le_bytes())?;
            out.write_all(&count.to_le_bytes())?;
            out.write_all(&value.to_le_bytes())?;
        }
        out.write_all(&0_u32.to_le_bytes())?; // no next IFD
        let fourth = if self.channels == 4 { 8 } else { 0 };
        out.write_all(&[8, 0, 8, 0, 8, 0, fourth, 0])?;
        out.write_all(&self.dpi.to_le_bytes())?;
        out.write_all(&1_u32.to_le_bytes())?;
        if n > 1 {
            for i in 0..n {
                out.write_all(&(self.start + i * self.strip_bytes).to_le_bytes())?;
            }
            for i in 0..n {
                let remaining = self.data_bytes - i * self.strip_bytes;
                out.write_all(&remaining.min(self.strip_bytes).to_le_bytes())?;
            }
        }
        Ok(())
    }
}

const fn tag_count(channels: u32) -> u32 {
    10 + channels
}

/// Where the bits per sample start: after the header and the directory.
const fn bits(channels: u32) -> u32 {
    8 + 2 + 12 * tag_count(channels) + 4
}

/// Where the strip arrays start: after the bits per sample (eight bytes also for three values, to keep the alignment) and the resolution.
const fn offsets(channels: u32) -> u32 {
    bits(channels) + 8 + 8
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long(data: &[u8], pos: usize) -> u32 {
        u32::from_le_bytes(data[pos..pos + 4].try_into().unwrap())
    }

    #[test]
    fn inline_strip_preserves_hidden_rgb() {
        let layout = Layout::new(2, 1, 300).unwrap();
        let rgba = [9, 34, 255, 0, 88, 99, 7, 127];
        let mut out = Vec::new();
        layout.write(&rgba, &mut out).unwrap();
        assert_eq!(out.len(), layout.file_bytes());
        assert_eq!(long(&out, 10 + 5 * 12 + 8), 198);
        assert_eq!(long(&out, 10 + 8 * 12 + 8), 8);
        assert_eq!(long(&out, 190), 300);
        assert_eq!(&out[198..], &rgba);
    }

    #[test]
    fn opaque_pixels_leave_the_alpha_channel_out() {
        let rgba = [9, 34, 255, 255, 88, 99, 7, 255];
        let layout = Layout::new(2, 1, 300).unwrap().for_pixels(&rgba).unwrap();
        let mut out = Vec::new();
        layout.write(&rgba, &mut out).unwrap();
        assert_eq!(out.len(), layout.file_bytes());
        assert_eq!(out[8], 13);
        assert_eq!(&out[out.len() - 6..], &[9, 34, 255, 88, 99, 7]);
        // One pixel that is not opaque keeps all four channels.
        let mut soft = rgba;
        soft[7] = 254;
        let layout = Layout::new(2, 1, 300).unwrap().for_pixels(&soft).unwrap();
        let mut out = Vec::new();
        layout.write(&soft, &mut out).unwrap();
        assert_eq!(&out[198..], &soft);
        assert!(matches!(
            Layout::new(2, 1, 300).unwrap().for_pixels(&soft[..7]),
            Err(TiffError::PixelLength)
        ));
    }

    #[test]
    fn deterministic_partial_last_strip() {
        let layout = Layout::new(720, 360, 300).unwrap();
        let rgba = vec![42; layout.pixel_bytes()];
        let mut out = Vec::new();
        layout.write(&rgba, &mut out).unwrap();
        assert_eq!(out.len(), 1_037_046);
        assert_eq!(long(&out, 198), 246);
        assert_eq!(long(&out, 218), 246 + 5 * 64 * 720 * 4);
        assert_eq!(long(&out, 242), 40 * 720 * 4);
        let mut again = Vec::new();
        layout.write(&rgba, &mut again).unwrap();
        assert_eq!(out, again);
    }

    #[test]
    fn limits_before_input_or_output() {
        for (w, h) in [
            (0, 1),
            (1, 0),
            (u32::MAX, 2),
            (4096, 4097),
            (65537, 1),
            (1, 262145),
        ] {
            assert!(Layout::new(w, h, 300).is_err());
        }
        assert!(Layout::new(1, 1, 0).is_err());
        assert_eq!(Layout::new(1, 262144, 72).unwrap().strips, MAX_STRIPS);
        let max = Layout::new(65536, 256, 72).unwrap();
        assert_eq!(max.pixel_bytes(), 64 * 1024 * 1024);
        assert_eq!(max.strip_bytes, MAX_STRIP_BYTES);
        let layout = Layout::new(1, 1, 72).unwrap();
        let mut out = Vec::new();
        for size in [3, 5] {
            assert!(matches!(
                layout.write(&[0; 5][..size], &mut out),
                Err(TiffError::PixelLength)
            ));
            assert!(out.is_empty());
        }
        let mut short = [0; 201];
        assert!(matches!(
            layout.write(&[0; 4], &mut &mut short[..]),
            Err(TiffError::Output(_))
        ));
    }
}
