//! The software encoder: the machine's own libavcodec, resolved at runtime
//! through [`lowlat_drivers::lavc`], coding on the processor.
//!
//! **The encoder for a machine with no hardware path.** It takes the frame
//! in system memory, as [`crate::Encoder::submit`] hands it, and codes it
//! with the first of a codec's encoders the library carries: `libx264`, then
//! `libopenh264`, for H.264; `libx265` for HEVC. Only eight bits and 4:2:0.
//!
//! **Tuned for delay, as the hardware backends are**: no B-pictures, one
//! reference, no lookahead, slice threads rather than frame threads (frame
//! threads hold a picture per thread), keyframes only when asked, and a
//! buffer of one picture's share of the rate.
//!
//! **Which library loads decides what codes.** `libx264` and `libx265` are
//! only in a GPL build of the library, which this loads only with the
//! `gpl-libavcodec` feature.

use core::ffi::{CStr, c_int};
use std::ffi::CString;

use lowlat_drivers::lavc::{
    AVCodec, AVCodecContext, AVDictionary, DICT_IGNORE_SUFFIX, EAGAIN, Frame, FrameFields, Lavc,
    PICTURE_TYPE_I, PICTURE_TYPE_NONE, PKT_FLAG_KEY, Packet,
};

use crate::{Encoder as EncoderTrait, Poll, Quality};

/// The library the encoder codes through, for the caller that loads it.
pub use lowlat_drivers::lavc::Lavc as Library;

/// What is coded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    H265,
}

impl Codec {
    /// The library's encoders for this codec, preferred first.
    fn names(self) -> &'static [&'static CStr] {
        match self {
            Self::H264 => &[c"libx264", c"libopenh264"],
            Self::H265 => &[c"libx265"],
        }
    }
}

/// What an encoder is opened with.
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    pub codec: Codec,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    pub bitrate_bps: u32,
    pub quality: Quality,
}

/// Why the software encoder could not be opened or could not code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// The library's frames are laid out in neither known way, so a picture
    /// type and a timestamp cannot be set on one.
    Layout,
    /// None of the codec's encoders is in the library, or none opened.
    NoEncoder,
    /// The library could not allocate a context, a frame or a packet.
    Allocation,
    /// A frame's size is not the size the encoder was opened at, or is odd.
    Size,
    /// As many pictures are in flight as the encoder holds: collect first.
    QueueFull,
    /// The library answered this error code.
    Library(c_int),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Layout => f.write_str("the codec library's frames are laid out unexpectedly"),
            Self::NoEncoder => f.write_str("the codec library has no encoder for the codec"),
            Self::Allocation => f.write_str("the codec library could not allocate"),
            Self::Size => f.write_str("the frame is not the size the encoder was opened at"),
            Self::QueueFull => f.write_str("the encoder holds as many pictures as it will"),
            Self::Library(code) => write!(f, "the codec library answered {code}"),
        }
    }
}

impl core::error::Error for Error {}

/// A dictionary of options, freed when dropped.
struct Options<'a> {
    lavc: &'a Lavc,
    dict: *mut AVDictionary,
}

impl<'a> Options<'a> {
    fn new(lavc: &'a Lavc) -> Self {
        Self {
            lavc,
            dict: core::ptr::null_mut(),
        }
    }

    fn set(&mut self, key: &CStr, value: &str) {
        let Ok(value) = CString::new(value) else {
            return;
        };
        // SAFETY: both strings are NUL-terminated and copied by the library
        // (no ownership flags are passed).
        unsafe { (self.lavc.dict_set)(&raw mut self.dict, key.as_ptr(), value.as_ptr(), 0) };
    }

    /// The keys the open did not take, for the log.
    fn left(&self) -> Vec<String> {
        let mut keys = Vec::new();
        let mut entry = core::ptr::null();
        loop {
            // SAFETY: an iteration over the library's own dictionary, each
            // entry handed back as the cursor for the next.
            entry =
                unsafe { (self.lavc.dict_get)(self.dict, c"".as_ptr(), entry, DICT_IGNORE_SUFFIX) };
            if entry.is_null() {
                return keys;
            }
            // SAFETY: an entry's key is a NUL-terminated string the
            // dictionary owns.
            keys.push(
                unsafe { CStr::from_ptr((*entry).key) }
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
}

impl Drop for Options<'_> {
    fn drop(&mut self) {
        // SAFETY: the library's own dictionary, freed once.
        unsafe { (self.lavc.dict_free)(&raw mut self.dict) };
    }
}

/// One software encoder.
#[derive(Debug)]
pub struct Encoder<'a> {
    lavc: &'a Lavc,
    context: *mut AVCodecContext,
    frame: *mut Frame,
    packet: *mut Packet,
    fields: FrameFields,
    /// The packet holds a picture handed out, released on the next call.
    held: bool,
    name: &'static CStr,
    width: u32,
    height: u32,
    fps: u32,
    next_pts: i64,
}

impl<'a> Encoder<'a> {
    /// Open the first of the codec's encoders the library carries that opens
    /// at these settings.
    pub fn open(lavc: &'a Lavc, settings: &Settings) -> Result<Self, Error> {
        let Some(fields) = lavc.frame_fields else {
            return Err(Error::Layout);
        };
        if settings.width % 2 != 0 || settings.height % 2 != 0 || settings.width == 0 {
            return Err(Error::Size);
        }
        for &name in settings.codec.names() {
            // SAFETY: a name lookup on the library's static table.
            let codec = unsafe { (lavc.find_encoder_by_name)(name.as_ptr()) };
            if codec.is_null() {
                lowlat_common::log_info!(
                    "encode: {} is not in the codec library",
                    name.to_string_lossy()
                );
                continue;
            }
            match Self::open_one(lavc, codec, name, settings, fields) {
                Ok(encoder) => return Ok(encoder),
                Err(error) => lowlat_common::log_warn!(
                    "encode: {} would not open, {error}",
                    name.to_string_lossy()
                ),
            }
        }
        Err(Error::NoEncoder)
    }

    fn open_one(
        lavc: &'a Lavc,
        codec: *const AVCodec,
        name: &'static CStr,
        settings: &Settings,
        fields: FrameFields,
    ) -> Result<Self, Error> {
        // SAFETY: a context for a codec the library handed out.
        let context = unsafe { (lavc.alloc_context)(codec) };
        if context.is_null() {
            return Err(Error::Allocation);
        }
        // Built from here on, so every exit below frees what was made.
        let mut encoder = Self {
            lavc,
            context,
            frame: core::ptr::null_mut(),
            packet: core::ptr::null_mut(),
            fields,
            held: false,
            name,
            width: settings.width,
            height: settings.height,
            fps: settings.fps.max(1),
            next_pts: 0,
        };

        let fps = settings.fps.max(1);
        let bitrate = settings.bitrate_bps.max(1);
        let mut options = Options::new(lavc);
        options.set(
            c"video_size",
            &format!("{}x{}", settings.width, settings.height),
        );
        options.set(c"pixel_format", "yuv420p");
        options.set(c"time_base", &format!("1/{fps}"));
        options.set(c"b", &bitrate.to_string());
        options.set(c"maxrate", &bitrate.to_string());
        options.set(c"bufsize", &(bitrate / fps).max(1).to_string());
        // **Keyframes only when asked**, as the hardware backends code: an
        // interval past any session, and no scene cut deciding for us.
        options.set(c"g", &(1u32 << 30).to_string());
        options.set(c"sc_threshold", "0");
        options.set(c"bf", "0");
        options.set(c"refs", "1");
        // **Half the cores, not all of them.** The application being streamed
        // draws on the same cores, and `auto` takes one and a half threads a
        // core, each a slice that codes a little worse than a whole picture.
        let threads = std::thread::available_parallelism()
            .map_or(1, |cores| cores.get() / 2)
            .clamp(1, 4);
        options.set(c"threads", &threads.to_string());
        // **Slices, never frames.** Frame threads hold a picture per thread,
        // which is that many frames of delay.
        options.set(c"thread_type", "slice");
        let min_qp = settings.quality.min_qp();
        if min_qp > 0 {
            options.set(c"qmin", &min_qp.to_string());
        }
        options.set(c"color_range", "tv");
        options.set(c"colorspace", "bt709");
        options.set(c"color_primaries", "bt709");
        options.set(c"color_trc", "bt709");
        if name != c"libopenh264" {
            options.set(
                c"preset",
                match settings.quality {
                    Quality::LowestLatency => "ultrafast",
                    Quality::Balanced => "superfast",
                    Quality::Highest => "veryfast",
                },
            );
            options.set(c"tune", "zerolatency");
            options.set(c"forced-idr", "1");
        }

        // SAFETY: the context and codec are the library's; the dictionary is
        // read and left holding what was not taken.
        let opened = unsafe { (lavc.open)(context, codec, &raw mut options.dict) };
        if opened < 0 {
            return Err(Error::Library(opened));
        }
        let left = options.left();
        if !left.is_empty() {
            lowlat_common::log_info!(
                "encode: {} took no option named {}",
                name.to_string_lossy(),
                left.join(", ")
            );
        }

        // SAFETY: allocations through the library's own entry points.
        encoder.frame = unsafe { (lavc.frame_alloc)() };
        encoder.packet = unsafe { (lavc.packet_alloc)() };
        if encoder.frame.is_null() || encoder.packet.is_null() {
            return Err(Error::Allocation);
        }
        let yuv420p = lavc.formats.yuv420p;
        // SAFETY: the frame is fresh and ours; its leading fields are the
        // view every major accepted lays out, and the buffer call reads them.
        let buffered = unsafe {
            (*encoder.frame).width = settings.width as c_int;
            (*encoder.frame).height = settings.height as c_int;
            (*encoder.frame).format = yuv420p;
            (lavc.frame_get_buffer)(encoder.frame, 0)
        };
        if buffered < 0 {
            return Err(Error::Library(buffered));
        }
        lowlat_common::log_info!(
            "encode: software encoder {} open, {}x{} at {} fps, {} bit/s, {:?}",
            name.to_string_lossy(),
            settings.width,
            settings.height,
            fps,
            bitrate,
            settings.quality
        );
        Ok(encoder)
    }

    /// The library's name for the encoder that opened.
    #[must_use]
    pub fn name(&self) -> &'static str {
        self.name.to_str().unwrap_or("unknown")
    }

    /// Release the picture last handed out, if one is.
    fn release(&mut self) {
        if self.held {
            // SAFETY: the packet is ours and holds a reference the library
            // gave; unreferencing it leaves it reusable.
            unsafe { (self.lavc.packet_unref)(self.packet) };
            self.held = false;
        }
    }
}

impl EncoderTrait for Encoder<'_> {
    type Error = Error;

    fn codes_on_processor(&self) -> bool {
        true
    }

    fn submit(
        &mut self,
        frame: &lowlat_capture::Frame<'_>,
        force_keyframe: bool,
    ) -> Result<(), Error> {
        if frame.width != self.width || frame.height != self.height {
            return Err(Error::Size);
        }
        self.release();
        let width = self.width as usize;
        let height = self.height as usize;
        // SAFETY: the frame is ours, its buffers allocated at this size and
        // format; making it writable copies only if the encoder still holds
        // the last picture. Every row written lies within its plane, which
        // the library sized at no less than the width given, and the
        // pointers read and written are the leading fields and the two
        // resolved at load.
        unsafe {
            let made = (self.lavc.frame_make_writable)(self.frame);
            if made < 0 {
                return Err(Error::Library(made));
            }
            let data = (*self.frame).data;
            let linesize = (*self.frame).linesize;
            for y in 0..height {
                let Some(row) = frame.luma.row(y) else {
                    return Err(Error::Size);
                };
                let Some(row) = row.get(..width) else {
                    return Err(Error::Size);
                };
                let dst = data[0].offset(y as isize * linesize[0] as isize);
                core::ptr::copy_nonoverlapping(row.as_ptr(), dst, width);
            }
            for y in 0..height / 2 {
                let Some(row) = frame.chroma.row(y) else {
                    return Err(Error::Size);
                };
                let Some(row) = row.get(..width) else {
                    return Err(Error::Size);
                };
                let blue = data[1].offset(y as isize * linesize[1] as isize);
                let red = data[2].offset(y as isize * linesize[2] as isize);
                for (x, pair) in row.chunks_exact(2).enumerate() {
                    blue.add(x).write(pair[0]);
                    red.add(x).write(pair[1]);
                }
            }
            let base = self.frame.cast::<u8>();
            base.add(self.fields.pict_type)
                .cast::<c_int>()
                .write_unaligned(if force_keyframe {
                    PICTURE_TYPE_I
                } else {
                    PICTURE_TYPE_NONE
                });
            base.add(self.fields.pts)
                .cast::<i64>()
                .write_unaligned(self.next_pts);
        }
        // SAFETY: an open context and a frame filled above; the library
        // takes its own reference.
        let sent = unsafe { (self.lavc.send_frame)(self.context, self.frame) };
        match sent {
            0 => {
                self.next_pts += 1;
                Ok(())
            }
            EAGAIN => Err(Error::QueueFull),
            code => Err(Error::Library(code)),
        }
    }

    fn poll(&mut self) -> Result<Poll<'_>, Error> {
        self.release();
        // SAFETY: an open context and our packet, empty since the release.
        let received = unsafe { (self.lavc.receive_packet)(self.context, self.packet) };
        match received {
            0 => {
                self.held = true;
                // SAFETY: a packet the library just filled: its data spans
                // its size until it is unreferenced, which only the next
                // call on this encoder does.
                let (bitstream, keyframe) = unsafe {
                    let packet = &*self.packet;
                    let len = usize::try_from(packet.size).unwrap_or(0);
                    let bytes = if packet.data.is_null() || len == 0 {
                        &[][..]
                    } else {
                        core::slice::from_raw_parts(packet.data, len)
                    };
                    (bytes, packet.flags & PKT_FLAG_KEY != 0)
                };
                Ok(Poll::Ready {
                    bitstream,
                    keyframe,
                })
            }
            EAGAIN => Ok(Poll::Pending),
            code => Err(Error::Library(code)),
        }
    }

    fn reconfigure(&mut self, bitrate_bps: u32) -> Result<(), Error> {
        let bitrate = i64::from(bitrate_bps.max(1));
        // The rate as the context reads it; `libx264` compares it with its own
        // on the next picture and reconfigures without a keyframe.
        for (key, value) in [
            (c"b", bitrate),
            (c"maxrate", bitrate),
            (c"bufsize", (bitrate / i64::from(self.fps)).max(1)),
        ] {
            // SAFETY: an option set on an open context, whose first field is
            // its option class.
            let set =
                unsafe { (self.lavc.opt_set_int)(self.context.cast(), key.as_ptr(), value, 0) };
            if set < 0 {
                return Err(Error::Library(set));
            }
        }
        Ok(())
    }
}

impl Drop for Encoder<'_> {
    fn drop(&mut self) {
        // SAFETY: each freed once through the library's own entry point; the
        // free calls take null.
        unsafe {
            (self.lavc.packet_free)(&raw mut self.packet);
            (self.lavc.frame_free)(&raw mut self.frame);
            (self.lavc.free_context)(&raw mut self.context);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lowlat_capture::synthetic::Synthetic;

    /// **The generated picture codes, keyframe first and keyframe on demand**,
    /// through whatever library this machine carries; skipped where none
    /// loads or none of the codec's encoders opens.
    #[test]
    fn the_generated_picture_codes_with_keyframes_on_demand() {
        let Ok(lavc) = Library::load(None) else {
            eprintln!("no codec library on this machine, skipped");
            return;
        };
        let settings = Settings {
            codec: Codec::H264,
            width: 640,
            height: 360,
            fps: 60,
            bitrate_bps: 4_000_000,
            quality: Quality::LowestLatency,
        };
        let mut encoder = match Encoder::open(&lavc, &settings) {
            Ok(encoder) => encoder,
            Err(error) => {
                eprintln!("no H.264 encoder opened ({error}), skipped");
                return;
            }
        };
        let mut source = Synthetic::new(settings.width, settings.height);
        let mut keyframes = Vec::new();
        let mut collected = 0;
        for index in 0..30 {
            let frame = source.acquire();
            encoder.submit(&frame, index == 20).expect("submitted");
            if index == 10 {
                encoder.reconfigure(2_000_000).expect("reconfigured");
            }
            // **One picture in, one out**: no lookahead and no frame threads.
            match encoder.poll().expect("polled") {
                Poll::Ready {
                    bitstream,
                    keyframe,
                } => {
                    assert!(
                        bitstream.starts_with(&[0, 0, 0, 1]) || bitstream.starts_with(&[0, 0, 1])
                    );
                    if keyframe {
                        keyframes.push(collected);
                    }
                    collected += 1;
                }
                Poll::Pending => panic!("picture {index} held back by {}", encoder.name()),
            }
        }
        assert_eq!(collected, 30);
        assert_eq!(keyframes, vec![0, 20], "keyframes from {}", encoder.name());
    }
}
