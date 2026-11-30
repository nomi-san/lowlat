//! The conversion on the processor: a scanout buffer read through a mapping
//! and written as 4:2:0 into system memory.
//!
//! **The tier for a display with no compute interface behind it**: a virtual
//! machine's display, whose buffers the device draws nothing into and which
//! offers neither Vulkan nor OpenGL to import them. The picture is already in
//! memory the processor can map, and the only encoder such a machine has
//! codes on the processor too, so nothing is copied that would not be.
//!
//! **Only linear layouts.** A tiled buffer read row by row is a scrambled
//! picture that converts and encodes without complaint, so anything that is
//! not linear is refused at the import rather than shown.
//!
//! The transform is the one the shaders implement: BT.709, limited range,
//! chroma from the average of each 2x2 block ([`crate::reference`] checks it).

use std::os::fd::{AsRawFd, OwnedFd};

use drm::buffer::DrmModifier;

use crate::convert::Digest;
use crate::scanout::{Buffer, Error, Fourcc};
use crate::{Frame, Plane};
use lowlat_common::clock::Time;

/// How the bytes of one pixel are laid out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Packing {
    /// Four bytes, blue first: `XR24` and `AR24`.
    Bgrx,
    /// Four bytes, red first: `XB24` and `AB24`.
    Rgbx,
    /// One little-endian word of ten bits a channel, blue lowest.
    Bgr30,
    /// The same, red lowest.
    Rgb30,
}

impl Packing {
    fn of(format: Fourcc) -> Option<Self> {
        match format {
            Fourcc::XRGB8888 | Fourcc::ARGB8888 => Some(Self::Bgrx),
            Fourcc::XBGR8888 | Fourcc::ABGR8888 => Some(Self::Rgbx),
            Fourcc::XRGB2101010 | Fourcc::ARGB2101010 => Some(Self::Bgr30),
            Fourcc::XBGR2101010 | Fourcc::ABGR2101010 => Some(Self::Rgb30),
            _ => None,
        }
    }

    /// Red, green and blue of the pixel at `x` of a row, eight bits each.
    #[inline(always)]
    fn rgb(self, row: &[u8], x: usize) -> (i32, i32, i32) {
        let at = x * 4;
        let Some(&[a, b, c, d]) = row
            .get(at..at + 4)
            .map(|bytes| <&[u8; 4]>::try_from(bytes).unwrap_or(&[0; 4]))
        else {
            return (0, 0, 0);
        };
        match self {
            Self::Bgrx => (i32::from(c), i32::from(b), i32::from(a)),
            Self::Rgbx => (i32::from(a), i32::from(b), i32::from(c)),
            Self::Bgr30 | Self::Rgb30 => {
                let word = u32::from_le_bytes([a, b, c, d]);
                // The top eight of each ten bits.
                let low = i32::from(u8::try_from((word >> 2) & 0xff).unwrap_or(0));
                let mid = i32::from(u8::try_from((word >> 12) & 0xff).unwrap_or(0));
                let high = i32::from(u8::try_from((word >> 22) & 0xff).unwrap_or(0));
                if self == Self::Bgr30 {
                    (high, mid, low)
                } else {
                    (low, mid, high)
                }
            }
        }
    }
}

/// Whether a buffer of this format and layout is one this tier reads.
///
/// **No modifier at all is linear**: a device that does not describe its
/// layouts is one whose buffers are the plain kind, which is what a virtual
/// display allocates.
#[must_use]
pub fn reads(format: Fourcc, modifier: Option<DrmModifier>) -> bool {
    Packing::of(format).is_some() && matches!(modifier, None | Some(DrmModifier::Linear))
}

/// `DMA_BUF_IOCTL_SYNC` and its flags: bracket a read so a device that
/// caches the buffer has written it back.
const DMA_BUF_IOCTL_SYNC: libc::c_ulong = 0x4008_6200;
const SYNC_READ: u64 = 1;
const SYNC_START: u64 = 0;
const SYNC_END: u64 = 4;

/// One scanout buffer mapped for reading, unmapped when dropped.
#[derive(Debug)]
pub struct Mapped {
    fd: OwnedFd,
    address: *mut libc::c_void,
    length: usize,
    offset: usize,
    pitch: usize,
    width: u32,
    height: u32,
    packing: Packing,
}

impl Mapped {
    /// Map the first plane of a buffer the display device exported.
    pub fn new(
        fd: OwnedFd,
        width: u32,
        height: u32,
        format: Fourcc,
        modifier: Option<DrmModifier>,
        buffer: &Buffer,
    ) -> Result<Self, Error> {
        let (offset, pitch) = (buffer.offset, buffer.pitch);
        let Some(packing) = Packing::of(format) else {
            return Err(Error::UnknownFormat(format.0));
        };
        if !reads(format, modifier) {
            return Err(Error::UnknownFormat(format.0));
        }
        let offset = offset as usize;
        let pitch = pitch as usize;
        if pitch < (width as usize) * 4 {
            return Err(Error::UnknownFormat(format.0));
        }
        let length = offset + pitch * (height as usize);
        // SAFETY: the descriptor is a live buffer of at least `length` bytes
        // (the display device described it so), mapped read-only and shared;
        // the mapping is released in `drop` before the descriptor is closed.
        let address = unsafe {
            libc::mmap(
                core::ptr::null_mut(),
                length,
                libc::PROT_READ,
                libc::MAP_SHARED,
                fd.as_raw_fd(),
                0,
            )
        };
        if address == libc::MAP_FAILED {
            return Err(Error::Device(
                std::io::Error::last_os_error().raw_os_error().unwrap_or(0),
            ));
        }
        Ok(Self {
            fd,
            address,
            length,
            offset,
            pitch,
            width,
            height,
            packing,
        })
    }

    fn sync(&self, flags: u64) {
        let arg = flags | SYNC_READ;
        // SAFETY: an ioctl on our own descriptor with a pointer to one u64
        // that outlives the call. A device that does not need it may refuse,
        // which changes nothing about the read.
        unsafe {
            libc::ioctl(self.fd.as_raw_fd(), DMA_BUF_IOCTL_SYNC, &raw const arg);
        }
    }

    /// The mapped bytes, from the plane's own offset.
    fn bytes(&self) -> &[u8] {
        // SAFETY: the mapping covers `length` bytes and lives as long as
        // `self`; it is only ever read.
        let all = unsafe { core::slice::from_raw_parts(self.address.cast::<u8>(), self.length) };
        all.get(self.offset..).unwrap_or_default()
    }
}

impl Drop for Mapped {
    fn drop(&mut self) {
        // SAFETY: mapped in `new` at this address and length, and nothing
        // borrows it past `self`.
        unsafe {
            libc::munmap(self.address, self.length);
        }
    }
}

// SAFETY: the mapping is read-only and owned by this value alone; moving it
// to another thread moves the only reference.
unsafe impl Send for Mapped {}

/// BT.709 limited range, sixteen bits of fraction.
const Y_R: i32 = 11966;
const Y_G: i32 = 40254;
const Y_B: i32 = 4064;
const U_R: i32 = -6596;
const U_G: i32 = -22189;
const U_B: i32 = 28784;
const V_R: i32 = 28784;
const V_G: i32 = -26145;
const V_B: i32 = -2639;
const HALF: i32 = 1 << 15;

#[inline(always)]
fn sample(value: i32) -> u8 {
    u8::try_from(value.clamp(0, 255)).unwrap_or(0)
}

#[inline(always)]
fn luma(r: i32, g: i32, b: i32) -> u8 {
    sample(((Y_R * r + Y_G * g + Y_B * b + HALF) >> 16) + 16)
}

/// One 4:2:0 picture in system memory, written by the conversion.
#[derive(Debug)]
pub struct Nv12 {
    pub width: u32,
    pub height: u32,
    /// Full resolution, the width to a row.
    pub luma: Vec<u8>,
    /// Half resolution both ways, blue difference first, the width to a row.
    pub chroma: Vec<u8>,
}

impl Nv12 {
    /// A picture of this size, black, which the first conversion overwrites.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        let width = width.next_multiple_of(2);
        let height = height.next_multiple_of(2);
        let size = (width as usize) * (height as usize);
        Self {
            width,
            height,
            luma: vec![16; size],
            chroma: vec![128; size / 2],
        }
    }

    /// The picture as an encoder takes it.
    #[must_use]
    pub fn frame(&self, captured_at: Time, index: u64) -> Frame<'_> {
        Frame {
            width: self.width,
            height: self.height,
            luma: Plane {
                bytes: &self.luma,
                stride: self.width as usize,
            },
            chroma: Plane {
                bytes: &self.chroma,
                stride: self.width as usize,
            },
            captured_at,
            index,
        }
    }

    /// Convert what `source` holds into this picture, and say what it came to.
    ///
    /// **Rows are copied out of the mapping before they are read**: a scanout
    /// buffer is often mapped uncached, and the copy reads it in the long
    /// sequential runs such memory is only fast at.
    pub fn convert(&mut self, source: &Mapped, rows: &mut Vec<u8>) -> Digest {
        source.sync(SYNC_START);
        let pitch = source.pitch;
        let packing = source.packing;
        let bytes = source.bytes();
        let width = self.width as usize;
        // A source an odd pixel short repeats its last column and row.
        let source_width = (source.width as usize).min(width);
        let source_height = (source.height as usize).min(self.height as usize);
        let row_bytes = source_width * 4;
        rows.resize(row_bytes * 2, 0);
        let mut hash = Digest(0xcbf2_9ce4_8422_2325);

        for pair in 0..(self.height as usize) / 2 {
            let top = (pair * 2).min(source_height.saturating_sub(1));
            let bottom = (pair * 2 + 1).min(source_height.saturating_sub(1));
            let (first, second) = rows.split_at_mut(row_bytes);
            for (into, y) in [(&mut *first, top), (&mut *second, bottom)] {
                let start = y * pitch;
                match bytes.get(start..start + row_bytes) {
                    Some(row) => into.copy_from_slice(row),
                    None => into.fill(0),
                }
            }
            let luma = &mut self.luma[pair * 2 * width..(pair * 2 + 2) * width];
            let (luma_top, luma_bottom) = luma.split_at_mut(width);
            let chroma = &mut self.chroma[pair * width..(pair + 1) * width];
            convert_pair(
                packing,
                first,
                second,
                source_width,
                luma_top,
                luma_bottom,
                chroma,
            );
            hash = mix(hash, &self.luma[pair * 2 * width..(pair * 2 + 2) * width]);
            hash = mix(hash, &self.chroma[pair * width..(pair + 1) * width]);
        }
        source.sync(SYNC_END);
        hash
    }
}

/// Two source rows into two luma rows and one chroma row.
#[inline(always)]
fn convert_pair(
    packing: Packing,
    top: &[u8],
    bottom: &[u8],
    source_width: usize,
    luma_top: &mut [u8],
    luma_bottom: &mut [u8],
    chroma: &mut [u8],
) {
    let last = source_width.saturating_sub(1);
    for (block, cbcr) in chroma.chunks_exact_mut(2).enumerate() {
        let left = (block * 2).min(last);
        let right = (block * 2 + 1).min(last);
        let (r0, g0, b0) = packing.rgb(top, left);
        let (r1, g1, b1) = packing.rgb(top, right);
        let (r2, g2, b2) = packing.rgb(bottom, left);
        let (r3, g3, b3) = packing.rgb(bottom, right);
        if let Some(out) = luma_top.get_mut(block * 2..block * 2 + 2) {
            out[0] = luma(r0, g0, b0);
            out[1] = luma(r1, g1, b1);
        }
        if let Some(out) = luma_bottom.get_mut(block * 2..block * 2 + 2) {
            out[0] = luma(r2, g2, b2);
            out[1] = luma(r3, g3, b3);
        }
        // The block's average, kept at two more bits than a sample.
        let r = r0 + r1 + r2 + r3;
        let g = g0 + g1 + g2 + g3;
        let b = b0 + b1 + b2 + b3;
        let quarter = 1 << 17;
        cbcr[0] = sample(((U_R * r + U_G * g + U_B * b + quarter) >> 18) + 128);
        cbcr[1] = sample(((V_R * r + V_G * g + V_B * b + quarter) >> 18) + 128);
    }
}

/// Fold a run of bytes into the picture's summary, eight at a time.
fn mix(hash: Digest, bytes: &[u8]) -> Digest {
    let mut value = hash.0;
    let mut words = bytes.chunks_exact(8);
    for word in &mut words {
        let word = u64::from_le_bytes(<[u8; 8]>::try_from(word).unwrap_or_default());
        value = (value ^ word)
            .wrapping_mul(0x0000_0100_0000_01b3)
            .rotate_left(29);
    }
    for &byte in words.remainder() {
        value = (value ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    Digest(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reference::{PATTERN, reference};

    /// **The processor's transform is the shaders'**, block by block, within
    /// one step of the reference computed from the definitions.
    #[test]
    fn the_transform_matches_the_reference() {
        for packing in [Packing::Bgrx, Packing::Rgbx] {
            for [r, g, b] in PATTERN {
                let pixel = match packing {
                    Packing::Bgrx => [b, g, r, 0xff],
                    _ => [r, g, b, 0xff],
                };
                let row: Vec<u8> = pixel.iter().copied().cycle().take(8).collect();
                let mut top = [0; 2];
                let mut bottom = [0; 2];
                let mut chroma = [0; 2];
                convert_pair(packing, &row, &row, 2, &mut top, &mut bottom, &mut chroma);
                let (y, u, v) = reference(r, g, b);
                for (got, want) in [(top[0], y), (bottom[1], y), (chroma[0], u), (chroma[1], v)] {
                    assert!(
                        got.abs_diff(want) <= 1,
                        "{packing:?} {r},{g},{b}: got {got} want {want}"
                    );
                }
            }
        }
    }

    /// The ten-bit words read as their top eight bits, in each order.
    #[test]
    fn ten_bit_words_unpack() {
        // Red 1023, green 0, blue 512, in the blue-lowest order.
        let word: u32 = (1023 << 20) | 512;
        let row = word.to_le_bytes();
        assert_eq!(Packing::Bgr30.rgb(&row, 0), (255, 0, 128));
        assert_eq!(Packing::Rgb30.rgb(&row, 0), (128, 0, 255));
    }

    /// Anything not linear is refused, and so is a format with no packing.
    #[test]
    fn only_linear_known_formats_are_read() {
        assert!(reads(Fourcc::XRGB8888, None));
        assert!(reads(Fourcc::XRGB8888, Some(DrmModifier::Linear)));
        assert!(!reads(
            Fourcc::XRGB8888,
            Some(DrmModifier::from(0x0100_0000_0000_0001))
        ));
        assert!(!reads(Fourcc::R8, None));
    }
}
