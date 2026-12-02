//! Conversion diagnostic. Captures the display, imports it, converts it, and
//! measures the round trip against the source.
//!
//!   sudo convert-probe [/dev/dri/card1] [/tmp/converted.ppm] [--dither]
//!
//! **Read the saturated figure, not the overall one.** A colour transform with
//! the wrong matrix still produces a plausible picture, so the source is read
//! twice -- once as captured, once through the conversion and back -- and the
//! difference reported. But a grey pixel has equal channels, every luma matrix
//! returns the same luma for it, and it carries no chroma at all; a dark
//! desktop is almost entirely such pixels, so the overall average cannot see
//! the matrix and says nothing about it.
//!
//! Measured on this machine against a desktop, with the shader deliberately
//! given the wrong coefficients as a control:
//!
//!   matrix    overall   saturated
//!   correct      0.17        2.64
//!   wrong        0.28        7.32
//!
//! So the overall figure moved by half and the saturated one by nearly three
//! times. Even that separation is thinner than it looks, because a desktop
//! offers few saturated pixels and most of them are text edges where chroma
//! subsampling dominates. **A synthetic pattern compared against a reference
//! computed on the processor is the check that would settle it**, and it needs
//! no display; this program is what can be run against a real one.

use std::io::{Seek, Write};
use std::os::fd::IntoRawFd;
use std::path::{Path, PathBuf};

use lowlat_capture::convert::Converter;
use lowlat_capture::scanout::Card;
use lowlat_capture::vulkan::{Device, Imports, PlaneLayout};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dither = args.iter().any(|arg| arg == "--dither");
    let mut positional = args.iter().filter(|arg| !arg.starts_with("--"));
    let node = positional
        .next()
        .map_or_else(|| PathBuf::from("/dev/dri/card1"), PathBuf::from);
    let out = positional
        .next()
        .map_or_else(|| PathBuf::from("/tmp/converted.ppm"), PathBuf::from);

    let card = Card::open(&node).unwrap_or_else(|error| fail(&format!("open {node:?}: {error}")));
    let layout = card
        .scan()
        .unwrap_or_else(|error| fail(&format!("scan: {error}")));
    let fb = &layout.primary;
    println!(
        "captured {}x{} {:?} modifier {:#018x}",
        fb.width,
        fb.height,
        fb.format,
        fb.modifier.map_or(0, u64::from)
    );

    let device =
        Device::for_display(&node).unwrap_or_else(|error| fail(&format!("device: {error}")));
    println!("device {}, dither {}", device.name(), dither);

    let planes: Vec<PlaneLayout> = fb
        .planes()
        .map(|buffer| PlaneLayout {
            offset: buffer.offset,
            pitch: buffer.pitch,
        })
        .collect();
    let first = fb.planes().next().unwrap_or_else(|| fail("no buffers"));
    let fd = card
        .export(first)
        .unwrap_or_else(|error| fail(&format!("export: {error}")));
    let imported = device
        .import(&Imports {
            width: fb.width,
            height: fb.height,
            format: fb.format,
            modifier: fb.modifier.map_or(0, u64::from),
            fd: fd.into_raw_fd(),
            planes: &planes,
        })
        .unwrap_or_else(|error| fail(&format!("import: {error}")));

    // The source as captured, for the comparison below.
    let source = device
        .read_back(&imported)
        .unwrap_or_else(|error| fail(&format!("read back: {error}")));

    let mut converter =
        Converter::new(&device).unwrap_or_else(|error| fail(&format!("pipeline: {error}")));
    let target = device
        .allocate_nv12(fb.width, fb.height)
        .unwrap_or_else(|error| fail(&format!("allocate: {error}")));
    converter
        .run(&device, &imported, &target.target(), dither)
        .unwrap_or_else(|error| fail(&format!("convert: {error}")));

    // **The packed full-chroma layout, on the same captured picture.**
    // `LOWLAT_CHROMA=444` converts the frame a second time into the layout the
    // open stack's full-chroma encoder reads and reports what landed in it,
    // row by row at the edges. A row the conversion never wrote holds whatever
    // the allocation came with, and the alpha byte is the tell: this shader
    // writes 255 into every word it stores, so a row whose alpha is anything
    // else was not converted.
    if std::env::var("LOWLAT_CHROMA").is_ok_and(|v| v == "444") {
        let packed = device
            .allocate_packed_444(fb.width, fb.height, lowlat_capture::convert::Depth::Eight)
            .unwrap_or_else(|error| fail(&format!("allocate packed: {error}")));
        converter
            .run(&device, &imported, &packed.target(), dither)
            .unwrap_or_else(|error| fail(&format!("convert packed: {error}")));
        let words = device
            .read_packed_444(&packed)
            .unwrap_or_else(|error| fail(&format!("read packed: {error}")));
        let stride = packed.pitch as usize;
        println!(
            "packed 4:4:4: {}x{} pitch {stride} ({} bytes, {} rows of it)",
            packed.width,
            packed.height,
            words.len(),
            words.len() / stride.max(1)
        );
        let row = |y: usize| {
            let mut unwritten = 0usize;
            let (mut lo, mut hi) = (255u8, 0u8);
            for x in 0..packed.width as usize {
                let at = y * stride + x * 4;
                let Some(word) = words.get(at..at + 4) else {
                    break;
                };
                if word[3] != 255 {
                    unwritten += 1;
                }
                lo = lo.min(word[2]);
                hi = hi.max(word[2]);
            }
            (unwritten, lo, hi)
        };
        for y in [0, 1, 2, 3, 4, 8, 16, packed.height as usize - 1] {
            let (unwritten, lo, hi) = row(y);
            println!("  row {y:4}: {unwritten} word(s) the shader did not write, luma {lo}..{hi}");
        }
        device.release_packed_444(packed);
    }

    // **What one conversion costs, repeated.** The stage this sits in is the
    // largest single item in a frame on one of the two drivers, and the figure
    // a stream reports covers the display reads and the export as well, so it
    // cannot say how much of that is the conversion itself. The first run is
    // excluded: it carries the pipeline's own warm-up.
    let repeats: usize = std::env::var("LOWLAT_CONVERT_REPEATS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    if repeats > 0 {
        let mut each: Vec<f64> = Vec::with_capacity(repeats);
        for _ in 0..repeats {
            let began = std::time::Instant::now();
            converter
                .run(&device, &imported, &target.target(), dither)
                .unwrap_or_else(|error| fail(&format!("convert: {error}")));
            each.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        each.sort_by(f64::total_cmp);
        // Rank by integer arithmetic, so no percentile is a float cast.
        let at = |num: usize, den: usize| each[(each.len() - 1) * num / den];
        println!(
            "convert only, {repeats} runs: p50 {:.3} ms  p95 {:.3} ms  p99 {:.3} ms  max {:.3} ms",
            at(50, 100),
            at(95, 100),
            at(99, 100),
            at(1, 1)
        );
    }

    // **The other half of a frame's capture.** What the loop does before it
    // converts: re-read the plane's framebuffer, export its first buffer, and
    // take the identity off the descriptor. Timed here because the stream's
    // acquire figure covers both halves and cannot be split from outside.
    if repeats > 0 {
        let mut each: Vec<f64> = Vec::with_capacity(repeats);
        for _ in 0..repeats {
            let began = std::time::Instant::now();
            let again = card
                .framebuffer_on(layout.primary_plane)
                .unwrap_or_else(|error| fail(&format!("re-read: {error}")));
            let buffer = again.planes().next().unwrap_or_else(|| fail("no buffers"));
            let handle = card
                .export(buffer)
                .unwrap_or_else(|error| fail(&format!("export: {error}")));
            let _ = lowlat_capture::scanout::identity(&handle);
            drop(handle);
            each.push(began.elapsed().as_secs_f64() * 1000.0);
        }
        each.sort_by(f64::total_cmp);
        let at = |num: usize, den: usize| each[(each.len() - 1) * num / den];
        println!(
            "display read only, {repeats} runs: p50 {:.3} ms  p95 {:.3} ms  p99 {:.3} ms  \
             max {:.3} ms",
            at(50, 100),
            at(95, 100),
            at(99, 100),
            at(1, 1)
        );
    }

    // **The pointer, which the loop reads inside the same stage.** Its plane
    // is mapped uncached and copied on the processor, and it runs on an 18 ms
    // cadence against a 16.7 ms frame, so nearly every frame pays it. Timed
    // here because the stream's acquire figure includes it without saying so.
    match layout.cursor_plane.as_ref() {
        None => println!("no pointer plane on this device, nothing to time"),
        Some(cursor_plane) if repeats > 0 => {
            let mut each: Vec<f64> = Vec::with_capacity(repeats);
            let mut drawn = 0usize;
            for _ in 0..repeats {
                let began = std::time::Instant::now();
                let seen = card
                    .cursor_on(cursor_plane)
                    .unwrap_or_else(|error| fail(&format!("pointer: {error}")));
                each.push(began.elapsed().as_secs_f64() * 1000.0);
                if seen.is_some() {
                    drawn += 1;
                }
            }
            each.sort_by(f64::total_cmp);
            let at = |num: usize, den: usize| each[(each.len() - 1) * num / den];
            println!(
                "pointer read only, {repeats} runs ({drawn} drawn): p50 {:.3} ms  p95 {:.3} ms  \
                 p99 {:.3} ms  max {:.3} ms",
                at(50, 100),
                at(95, 100),
                at(99, 100),
                at(1, 1)
            );
        }
        Some(_) => {}
    }

    // **Ground truth, where the buffer is laid out plainly enough to have
    // one.** A linear source can be mapped and read directly, which is the
    // only thing here that does not go through the interface being tested. The
    // luma the conversion produced is checked against the luma computed from
    // those bytes, so a channel order that is wrong anywhere in the capture
    // path shows up as a large difference rather than as a plausible picture.
    if fb.modifier.map_or(0, u64::from) == 0
        && fb.format == lowlat_capture::scanout::Fourcc::ARGB8888
    {
        match card.export(first) {
            Err(error) => println!("cannot re-export for the direct read: {error}"),
            Ok(fd) => {
                let pitch = first.pitch as usize;
                let bytes = pitch * (fb.height as usize);
                // SAFETY: a read-only shared map of a descriptor the kernel
                // gave us, of the size the pitch and height describe.
                let base = unsafe {
                    libc::mmap(
                        core::ptr::null_mut(),
                        bytes,
                        libc::PROT_READ,
                        libc::MAP_SHARED,
                        std::os::fd::AsRawFd::as_raw_fd(&fd),
                        0,
                    )
                };
                if base == libc::MAP_FAILED {
                    println!("the linear source would not map, skipping the direct read");
                } else {
                    // SAFETY: mapped just above for `bytes`, read only.
                    let raw = unsafe { core::slice::from_raw_parts(base.cast::<u8>(), bytes) };
                    let (nv12_luma, _) = device.read_nv12(&target).unwrap_or_else(|error| {
                        fail(&format!("read planes for the direct check: {error}"))
                    });
                    let mut worst = 0.0f64;
                    let mut sampled = 0usize;
                    for y in (0..fb.height as usize).step_by(37) {
                        for x in (0..fb.width as usize).step_by(41) {
                            let at = y * pitch + x * 4;
                            // ARGB8888 is packed little-endian, so blue first.
                            let b = f64::from(raw[at]);
                            let g = f64::from(raw[at + 1]);
                            let r = f64::from(raw[at + 2]);
                            let y709 = 0.2126 * r + 0.7152 * g + 0.0722 * b;
                            let want = y709 * (219.0 / 255.0) + 16.0;
                            let got = f64::from(nv12_luma[y * (target.width as usize) + x]);
                            worst = worst.max((want - got).abs());
                            sampled += 1;
                        }
                    }
                    println!(
                        "direct read of the linear source: worst luma difference {worst:.2} \
                         over {sampled} samples"
                    );
                    // SAFETY: mapped above and not referenced after this.
                    unsafe { libc::munmap(base, bytes) };
                }
            }
        }
    }

    let (luma, chroma) = device
        .read_nv12(&target)
        .unwrap_or_else(|error| fail(&format!("read planes: {error}")));
    println!(
        "converted, {} luma and {} chroma bytes",
        luma.len(),
        chroma.len()
    );

    let width = target.width as usize;
    let height = target.height as usize;
    let rgb = to_rgb(&luma, &chroma, width, height);

    let (error, saturated, counted) = mean_error(
        &source,
        &rgb,
        fb.width as usize,
        fb.height as usize,
        width,
        fb.format,
    );
    println!("mean absolute error {error:.2} per channel out of 255");
    // **The overall figure cannot see the colour matrix.** A grey pixel has
    // equal channels, so every luma matrix returns the same luma and no chroma
    // at all; a dark desktop is nearly all such pixels and averages the
    // interesting ones away. This is the number that moves.
    println!("over saturated pixels only: {saturated:.2} across {counted} of them");

    // The same frame as an encoder will take it, at a real size, because the
    // padding a driver applies is not visible at test dimensions.
    match device.export_nv12(&target, true) {
        Ok((fd, exported)) => {
            let size = std::fs::File::from(fd)
                .seek(std::io::SeekFrom::End(0))
                .unwrap_or(0);
            println!(
                "exported {size} bytes, modifier {:#018x}, luma offset {} pitch {}, chroma offset {} pitch {}",
                exported.modifier,
                exported.planes[0].offset,
                exported.planes[0].pitch,
                exported.planes[1].offset,
                exported.planes[1].pitch
            );
            let wanted = u64::from(exported.planes[0].pitch) * u64::from(exported.height);
            println!(
                "  colour begins one luma plane in: {}",
                u64::from(exported.planes[1].offset) == wanted
            );
        }
        Err(error) => eprintln!("export failed: {error}"),
    }

    if let Err(why) = write_ppm(&out, width, height, &rgb) {
        eprintln!("cannot write {}: {why}", out.display());
    } else {
        println!("wrote {}", out.display());
    }

    converter.destroy(&device);
    device.release_nv12(target);
    device.release(imported);
}

fn fail(what: &str) -> ! {
    eprintln!("{what}");
    std::process::exit(1)
}

/// Undo the conversion, so the result can be compared with where it started.
///
/// The inverse of what the shader does, written out rather than shared with it,
/// because a mistake shared by both directions would cancel and prove nothing.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "clamped to 0.0..=1.0 and scaled by 255 on the same line"
)]
fn to_rgb(luma: &[u8], chroma: &[u8], width: usize, height: usize) -> Vec<u8> {
    const KR: f32 = 0.2126;
    const KB: f32 = 0.0722;
    let kg = 1.0 - KR - KB;

    let mut rgb = vec![0u8; width * height * 3];
    for y in 0..height {
        for x in 0..width {
            let luma_at = y * width + x;
            let chroma_at = (y / 2) * (width / 2 * 2) + (x / 2) * 2;
            let yv = (f32::from(*luma.get(luma_at).unwrap_or(&0)) - 16.0) / 219.0;
            let u = (f32::from(*chroma.get(chroma_at).unwrap_or(&128)) - 128.0) / 224.0;
            let v = (f32::from(*chroma.get(chroma_at + 1).unwrap_or(&128)) - 128.0) / 224.0;

            let r = yv + v * (2.0 - 2.0 * KR);
            let b = yv + u * (2.0 - 2.0 * KB);
            let g = (yv - KR * r - KB * b) / kg;

            let at = luma_at * 3;
            for (offset, value) in [r, g, b].into_iter().enumerate() {
                if let Some(slot) = rgb.get_mut(at + offset) {
                    *slot = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            }
        }
    }
    rgb
}

/// How far the round trip landed from where it started.
///
/// The source arrives packed four bytes to a pixel in whatever depth it was
/// captured at, or eight at sixteen bits a channel; only the top eight bits of
/// each channel are compared, because that is all the conversion was ever going
/// to keep.
fn mean_error(
    source: &[u8],
    rgb: &[u8],
    width: usize,
    height: usize,
    stride: usize,
    format: lowlat_capture::scanout::Fourcc,
) -> (f64, f64, u64) {
    use lowlat_capture::scanout::Fourcc;

    let mut total = 0u64;
    let mut counted = 0u64;
    let mut vivid_total = 0u64;
    let mut vivid_counted = 0u64;
    // **Eight bytes a pixel is sixteen bits a channel**, red first: the read
    // back is sized by the format, so its length says which. Read four bytes at
    // a time it was half of one pixel and half of the next, and the figure
    // came out at 64 a channel for a conversion that was right.
    let wide = source.len() == width * height * 8;
    let bytes = if wide { 8 } else { 4 };
    for y in 0..height {
        for x in 0..width {
            let at = (y * width + x) * bytes;
            let Some(pixel) = source.get(at..at + bytes) else {
                continue;
            };
            let (sr, sg, sb) = match format {
                // The high byte of each channel, which is what the conversion
                // kept at eight bits.
                Fourcc::ABGR16161616 | Fourcc::XBGR16161616 => (pixel[1], pixel[3], pixel[5]),
                // Ten bits a channel in one little-endian word, red lowest.
                Fourcc::ABGR2101010 | Fourcc::XBGR2101010 => {
                    let word = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
                    (
                        u8::try_from((word & 0x3ff) >> 2).unwrap_or(0),
                        u8::try_from((word >> 10 & 0x3ff) >> 2).unwrap_or(0),
                        u8::try_from((word >> 20 & 0x3ff) >> 2).unwrap_or(0),
                    )
                }
                // The same word, blue lowest.
                Fourcc::ARGB2101010 | Fourcc::XRGB2101010 => {
                    let word = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
                    (
                        u8::try_from((word >> 20 & 0x3ff) >> 2).unwrap_or(0),
                        u8::try_from((word >> 10 & 0x3ff) >> 2).unwrap_or(0),
                        u8::try_from((word & 0x3ff) >> 2).unwrap_or(0),
                    )
                }
                // Bytes in memory are blue, green, red, alpha.
                Fourcc::ARGB8888 | Fourcc::XRGB8888 => (pixel[2], pixel[1], pixel[0]),
                _ => (pixel[0], pixel[1], pixel[2]),
            };
            let out = (y * stride + x) * 3;
            let Some(trio) = rgb.get(out..out + 3) else {
                continue;
            };
            // A pixel whose channels are far apart is one the matrix acts on.
            let high = sr.max(sg).max(sb);
            let low = sr.min(sg).min(sb);
            let vivid = high.abs_diff(low) > 60;
            for (a, b) in [sr, sg, sb].into_iter().zip(trio.iter().copied()) {
                let apart = u64::from(a.abs_diff(b));
                total += apart;
                counted += 1;
                if vivid {
                    vivid_total += apart;
                    vivid_counted += 1;
                }
            }
        }
    }
    let overall = if counted == 0 {
        f64::NAN
    } else {
        total as f64 / counted as f64
    };
    let vivid = if vivid_counted == 0 {
        f64::NAN
    } else {
        vivid_total as f64 / vivid_counted as f64
    };
    (overall, vivid, vivid_counted / 3)
}

fn write_ppm(path: &Path, width: usize, height: usize, rgb: &[u8]) -> std::io::Result<()> {
    let mut out = std::io::BufWriter::new(std::fs::File::create(path)?);
    write!(out, "P6\n{width} {height}\n255\n")?;
    out.write_all(rgb)?;
    out.flush()
}
