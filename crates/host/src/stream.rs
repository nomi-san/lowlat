//! The capture and encode loop, and the seats guests take on it.
//!
//! **One capture and one encode serve every guest** (docs/05-host.md section
//! 1). Per-guest work begins at packetization, where the sequence spaces and
//! the rings are already separate, so everything above that line lives here on
//! one thread and everything below it lives on the guest's own.
//!
//! The loop owns the source, the encoder, the frame pool, the delivery gate
//! and the bitrate budget. A guest owns its seat: a bounded ring of published
//! pool indices coming in, and three counters of transport pressure going out.
//!
//! # The seat protocol
//!
//! A seat moves through four states and **each transition has exactly one
//! owner**, which is what keeps the handoff free of locks:
//!
//! ```text
//!   Free  --guest claims-->  Claimed  --loop admits-->  Streaming
//!     ^                                                     |
//!     +---------- loop drains ---- Leaving <---- guest leaves
//! ```
//!
//! The loop promotes `Claimed` to `Streaming` at the top of a frame, before
//! the gate runs, so the set of seats a frame is delivered to is fixed for
//! that frame and a guest that arrives mid-frame waits for the next one. That
//! is what stops a joining guest being handed a predicted frame before the
//! gate has latched it to a keyframe.
//!
//! Teardown runs the other way. A leaving guest stops touching its ring and
//! marks the seat, and **the loop is what empties it**, because the loop is
//! the only thing that pushes: once it sees `Leaving` it publishes nothing
//! more there, releases whatever is still queued, and only then frees the
//! seat. A guest draining its own ring would race the push that is already in
//! flight, and every index lost that way is a pool slot that never comes back.

use std::sync::Arc;
use std::sync::atomic::{AtomicI32, AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;

use lowlat_capture::synthetic::{Marker, Synthetic};
use lowlat_common::spsc::Ring;
use lowlat_encode::{Encoder, Moved, Poll};
use lowlat_net::WakeHandle;

use crate::display::Display;
use crate::gate::{self, Gate, Keyframe};
use crate::timing::{Report, Stages};
use lowlat_common::pool::{self, Pool};
use lowlat_core::congestion::Controller;
use lowlat_core::control::status;

use crate::rate::{Budget, Sample};

/// What a stream is built on -- the display's device, the encoder that takes
/// its frames, the census of what those could code -- which is the
/// platform's; the loop in this module is written once.
#[cfg(target_os = "linux")]
#[path = "stream/linux.rs"]
mod sys;
#[cfg(windows)]
#[path = "stream/windows.rs"]
mod sys;

/// Seats, and therefore the compile-time guest cap.
pub const MAX_SEATS: usize = gate::MAX_GUESTS;

/// How many encoded frames may be queued to one guest before the gate has to
/// account for it.
///
/// Small on purpose. A guest that is more than a few frames behind is not
/// going to catch up by being given more buffer; it is going to be latched by
/// the gate and resynchronised on a keyframe, and a deep queue only delays
/// that decision while spending pool slots.
const PUBLISH_DEPTH: usize = 2;
/// Audio packets a guest may be behind before one is dropped.
///
/// **Deeper than the picture ring and still short.** A packet is 20 ms, so
/// this is a tenth of a second of slack for a guest whose thread was busy; past
/// that, a late packet is worth less than the one behind it and is dropped
/// rather than queued.
const AUDIO_DEPTH: usize = 5;

/// Encoded frames held at once.
///
/// One is being written, the rest are in flight to guests.
///
/// **Deliberately fewer than the guests could hold between them.** Sizing the
/// pool so exhaustion is impossible would mean a slot per guest per queued
/// frame, at the width of the largest frame a window can carry, which is tens
/// of megabytes for guests that are keeping up and need none of it. Exhaustion
/// is a legitimate back-pressure signal instead: it latches every guest and
/// asks for the refresh that recovers them, which is the same answer a full
/// window gets.
const POOL_SLOTS: usize = 4;

/// How long the loop waits between asking the encoder again.
///
/// **One millisecond, never less.** A shorter sleep is a busy wait with extra
/// steps, and what it is waiting for is an encode measured in milliseconds. A
/// not-ready answer costs a driver round trip, so the polls themselves are not
/// what needs pacing; the sleep is there so the thread is not spinning while
/// the hardware works.
const COLLECT_WAIT: std::time::Duration = std::time::Duration::from_millis(1);

/// The same figure as a number, for comparing against a remaining interval.
const POLL_MS: f64 = 1.0;

/// How long past the frame deadline the tick waits for a vblank event.
///
/// **A bound, not a pace.** The event normally arrives within one refresh of
/// the arm; this covers a display whose vblanks stop while the picture is
/// static (panel self-refresh) and a controller that simply never answers, so
/// neither can hold the stream. A tick that fires on the bound carries the
/// previous picture, which the digest already suppresses.
const VBLANK_CAP_MS: f64 = 50.0;

/// How long the stream start waits for one vblank event before deciding the
/// display has none.
///
/// **Once per stream, never per frame.** A refused arm answers immediately
/// and a working display answers within a refresh; only a display that takes
/// events and then stays silent costs the whole budget, and that is the one
/// case where paying it once is the only way to learn it.
const VBLANK_PROBE_MS: f64 = 150.0;

/// How far ahead of the expected present the device poke lands.
///
/// **The integrated device's wakeup, paid early.** Its compute block powers
/// down between frames, so a conversion-sized submission is sent this far
/// before the next vblank event, while the loop is waiting for it anyway, and
/// the conversion that follows the event runs warm.
///
/// **The device does not stay awake for long, and this is half of a pair.**
/// Measured with a whole-picture poke: the conversion after it costs 0.43 ms
/// at a lead of half a millisecond, 0.44 at one, 0.99 at two and 2.04 at
/// three, which is the same as never poking. Two milliseconds was the earlier
/// figure and it lands the conversion on the wrong side of that curve. The
/// other half is how much the poke covers, in the conversion module; neither
/// constant does anything on its own, so a change to one alone measures as no
/// change and reads as a refuted idea.
///
/// A lead that is too short wastes the poke, which costs microseconds. One
/// that is too long gives back the wakeup it exists to hide.
const POKE_LEAD_MS: f64 = 1.0;

/// Wait up to `budget_ms` for one vblank event, saying whether it arrived.
///
/// **For the stream start probe, not the loop.** The loop polls the card
/// itself so the poll can share its pass with the collect; this is one wait
/// for one answer.
fn vblank_event(desktop: &mut crate::display::Display, budget_ms: f64) -> bool {
    let began = lowlat_common::clock::Time::now();
    while lowlat_common::clock::diff_ms(began, lowlat_common::clock::Time::now()) < budget_ms {
        let remaining =
            budget_ms - lowlat_common::clock::diff_ms(began, lowlat_common::clock::Time::now());
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss,
            reason = "a timeout of at most VBLANK_PROBE_MS milliseconds"
        )]
        let timeout = remaining.ceil().max(1.0) as i32;
        if let Some(presented) = desktop.wait_present(timeout) {
            return presented;
        }
    }
    false
}

/// Whether this picture has to be sent even if it is the previous one.
///
/// **Every reason is enumerated here and nowhere else**, because the failure
/// this guards against is a screen that stops updating, and that is invisible
/// in every test that does not look for it. `since_forced_ms` is the time since
/// a picture was last actually submitted, which is what the heartbeat bounds.
///
/// **`full_fps` is a permission the boundary already offered.** It predates
/// duplicate suppression, and when suppression arrived it was not wired to
/// this, so an application that asked to be sent every picture was suppressed
/// anyway -- a promise the boundary made and did not keep.
fn must_send(
    full_fps: bool,
    changed: bool,
    refresh: bool,
    seats_moved: bool,
    since_forced_ms: f64,
    refining: bool,
) -> bool {
    full_fps || changed || refresh || seats_moved || refining || since_forced_ms >= HEARTBEAT_MS
}

/// How long a picture that stopped changing goes on being submitted: until
/// every picture of the last `SETTLED_MS` coded small.
///
/// **Suppression had no exit, and that is what made still text soft.** A
/// settled picture keeps whatever quality the motion that drew it could
/// afford: the frame carrying the scroll or the window switch was coded
/// against that instant's budget, and nothing re-codes it afterwards. The
/// heartbeat does not help -- it submits the same picture once a second, which
/// codes as almost all skip and refines nothing.
///
/// **Re-coding a settled picture is what refines it.** The encoder runs a
/// variable rate against an average far above what a still scene costs, so
/// each unchanged frame is cheap, the budget goes unspent, and the quantiser
/// walks down. That is why asking for every picture clears the blur, and this
/// is the bounded form of the same thing: spend the settle refining, then
/// stop, rather than a permanent stream or nothing at all.
///
/// **It stops when the encoder has nothing left to spend, not after a count.**
/// Refinement is bits over time. On a cut path a page of changed text codes at
/// the quantiser's ceiling and past the buffer, the encoder starves the
/// pictures after it until that is repaid, and only then refines. Measured on
/// 1080p text, a fixed fifteen pictures left the page at 22 dB at 2 Mbit/s and
/// 29 at 4, where refining until the encoder went quiet reached 41 dB in 2.6 s
/// and 45 in 1.4 s, and at 8 Mbit/s 50 in a second. **The quiet is counted only
/// once the change is paid for** (the bytes since it within what the rate
/// allowed): a starving encoder codes small pictures too, and at 1 Mbit/s its
/// starving outlasts the window.
const SETTLED_MS: f64 = 200.0;

/// The most a picture is refined for after it last changed.
///
/// **A bound, not a target**: a path slow enough to reach it is one where a
/// page is still sharpening, 33 dB at 1 Mbit/s, and a desk left alone has to
/// stop costing the path something.
const REFINE_CAP_MS: f64 = 3000.0;

/// How long a picture stays unchanged before an encoder on the processor
/// refines it.
///
/// **Between the frames of something moving there is nothing to refine.** A
/// game drawing at thirty under a capture at sixty leaves every other capture
/// unchanged, and refining each of those coded twice the pictures the game
/// drew -- on the cores the game draws on. Measured with a game on four
/// cores: half a core spent on the stream, and the game down from 39 frames a
/// second to 31. A tenth of a second is three frames at thirty, longer than
/// any pause in motion and short against the settle that follows.
const REFINE_HOLD_MS: f64 = 100.0;

/// The share of a picture's part of the rate under which a picture counts as
/// small: the encoder spending under a quarter of what it may.
///
/// **A share, with no absolute size beside it.** Real text with sub-pixel
/// colour goes on coding a kilobyte or two a picture at 10 Mbit/s long after
/// it is sharp, refining toward the quantiser's floor, which a fixed kilobyte
/// called refining until the bound; and on synthetic text up to 20 Mbit/s the
/// share stopped at the same picture as the kilobyte, at the same quality.
const SMALL_SHARE: f64 = 0.25;

/// A picture being refined since it last changed ([`SETTLED_MS`]).
#[derive(Debug, Clone, Copy)]
struct Settle {
    /// When it changed, on the loop's clock.
    began_ms: f64,
    /// What has been coded since, in bytes.
    coded: f64,
    /// When the encoder last coded a picture that was not small, or was still
    /// paying for the change.
    loud_ms: f64,
}

impl Settle {
    fn new(now_ms: f64) -> Self {
        Self {
            began_ms: now_ms,
            coded: 0.0,
            loud_ms: now_ms,
        }
    }

    /// Count what one pass collected, against the rate the encoder runs at,
    /// in bits a second, and the pace it is given pictures at.
    #[allow(
        clippy::cast_precision_loss,
        reason = "bytes of a few seconds of pictures, exact in a double"
    )]
    fn took(&mut self, coded: usize, largest: usize, now_ms: f64, rate_bps: f64, fps: u32) {
        self.coded += coded as f64;
        let interval_ms = 1000.0 / f64::from(fps.max(1));
        let small = rate_bps / 8.0 * interval_ms / 1000.0 * SMALL_SHARE;
        let allowed = rate_bps / 8.0 * (now_ms - self.began_ms + interval_ms) / 1000.0;
        if largest as f64 >= small || self.coded > allowed {
            self.loud_ms = now_ms;
        }
    }

    /// Refined as far as it will be, or for as long as it may.
    fn settled(&self, now_ms: f64) -> bool {
        now_ms - self.began_ms >= REFINE_CAP_MS || now_ms - self.loud_ms >= SETTLED_MS
    }
}

/// Whether this pass submits an unchanged picture to refine it: a change
/// starts a settle, and one that has settled ends, said once.
///
/// **Extracted so the decision can be tested without a display**, which is
/// the only source that reports a picture unchanged.
///
/// `hold_ms` is how long a picture has to stay unchanged before refining
/// starts ([`REFINE_HOLD_MS`]); the quiet is counted from where it ends.
fn refining(settle: &mut Option<Settle>, changed: bool, now_ms: f64, hold_ms: f64) -> bool {
    if changed {
        *settle = Some(Settle::new(now_ms));
        return false;
    }
    let Some(running) = settle.as_mut() else {
        return false;
    };
    if now_ms - running.began_ms < hold_ms {
        running.loud_ms = now_ms;
        return false;
    }
    if !running.settled(now_ms) {
        return true;
    }
    let running = *running;
    lowlat_common::log_debug!(
        "stream: settled {:.0} ms after the change, {:.1} KB coded since",
        now_ms - running.began_ms,
        running.coded / 1000.0
    );
    *settle = None;
    false
}

/// How long a picture may be suppressed before one is sent anyway.
///
/// **Not a cadence, a bound on being wrong.** The summary that decides a
/// picture is unchanged is sixty-four bits, so two different pictures can in
/// principle agree; more to the point, every other reason a frame might be
/// owed is enumerated by hand, and this is what limits the damage when that
/// enumeration turns out to be incomplete. A frozen screen for a second is
/// recoverable and a frozen screen forever is not.
const HEARTBEAT_MS: f64 = 1000.0;

/// How often the device is asked whether anything is still plugged into it.
///
/// **Slow on purpose.** It walks every connector on the card, and the state it
/// is looking for is a person moving a cable.
const ATTACHED_MS: f64 = 1000.0;

/// How often the pointer is looked at.
///
/// **An absolute figure and not a frame count.** A pointer that blinks for a
/// single frame must not flap a peer between states, and nothing a hand does
/// to a mouse is worth reporting faster than this. It is also what keeps the
/// read off the frame path: the plane is mapped and compared on the processor,
/// which is cheap at this rate and waste at every frame.
const POINTER_MS: f64 = 18.0;

/// Frames between one timing report and the next. Ten seconds at sixty.
const REPORT_FRAMES: u32 = 600;

/// What a seat is doing. See the module note; each transition has one owner.
mod seat_state {
    pub(super) const FREE: u32 = 0;
    pub(super) const CLAIMED: u32 = 1;
    pub(super) const STREAMING: u32 = 2;
    pub(super) const LEAVING: u32 = 3;
}

/// What can be changed about sound while a host runs.
///
/// **Atomics rather than a lock**, because two of these are read on the path
/// that publishes every packet and the third on the path that prices it.
#[derive(Debug)]
struct SoundCells {
    /// Whether sound is captured at all.
    on: AtomicU32,
    /// Whether a guest that asked for the uncompressed form may have it.
    allow_raw: AtomicU32,
    /// What the compressed form is encoded at.
    kbps: AtomicU32,
    /// Whether a guest's microphone is taken.
    accept_mic: AtomicU32,
}

impl SoundCells {
    fn new(config: &Config) -> Self {
        Self {
            // **Both, and not either.** A host with no source cannot be
            // switched on, and one that has a source can arrive switched off.
            on: AtomicU32::new(u32::from(config.audio_on && config.audio.is_some())),
            allow_raw: AtomicU32::new(u32::from(config.allow_raw_audio)),
            kbps: AtomicU32::new(config.audio_kbps),
            accept_mic: AtomicU32::new(u32::from(config.accept_microphone)),
        }
    }
}

/// What sound is set to, in both directions.
///
/// **One structure rather than a handful of arguments**, because every one of
/// these is live and they are read and written together; a call that took them
/// positionally would be four booleans at the call site inside a month.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundSettings {
    pub on: bool,
    pub allow_raw: bool,
    pub kbps: u32,
    pub accept_microphone: bool,
    pub live: lowlat_audio::Live,
}

/// One guest's place on the stream.
#[derive(Debug)]
struct Seat {
    /// Pool indices, loop to guest. **Single producer, single consumer**: the
    /// loop is the only pusher and the seat's guest the only popper.
    ring: Ring<u32, PUBLISH_DEPTH>,
    state: AtomicU32,
    /// Fragments between the send base and the send next, on the video
    /// channel. The gate's room test and the controller's window are the same
    /// number, read once per frame.
    window: AtomicU32,
    /// How many of them the sender's scan called stale.
    stale: AtomicU32,
    /// Times this guest's controller has cut its rate, since it sat down.
    ///
    /// **Published by the loop, because the controller lives there.** The
    /// guest's own thread is what reports telemetry and has no other way to
    /// reach the count of what congestion has cost it.
    cg_events: AtomicU32,
    /// Throughput since the last increase, as `f32` bits. A float in an atomic
    /// rather than a scaled integer, because the controller takes a float and
    /// a fixed-point round trip would quietly change what it is given.
    measured_bits: AtomicU32,
    /// A refresh this guest asked for outright.
    ///
    /// **A peer that cannot decode says so, and it is the only party that
    /// can.** Its decoder has failed on something the wire delivered intact,
    /// and it recovers by asking for a picture with no history behind it.
    /// Ignoring the request leaves it failing on every frame until it gives
    /// up, which from this side looks like a peer that simply stopped.
    refresh: AtomicU32,
    /// Frames this guest lost after the gate had already admitted them.
    ///
    /// **The gate lives on the loop's thread, so a guest cannot latch itself.**
    /// A send the transport refuses is a broken reference chain exactly as a
    /// full window is, and the guest has no other way to say so.
    missed: AtomicU32,
    /// What this guest declared it can decode, as the video flag bits.
    ///
    /// Written by the guest's thread whenever the declaration changes, read by
    /// the loop when a reconfiguration is asked for.
    flags: AtomicU32,
    /// This guest asked for the encoder to be reinitialized.
    ///
    /// **Not the same as a refresh.** A refresh is a picture with no history
    /// in the stream that is already running; this asks for a different stream
    /// and is answered by building one.
    reconfigure: AtomicU32,
    /// Audio packets, loop to guest, in the same shape as the picture ring
    /// beside it: single producer, single consumer, indices into the audio
    /// pool.
    audio: Ring<u32, AUDIO_DEPTH>,
    /// Whether this guest asked for the uncompressed form, from its own
    /// initialization. Read by the thread that captures, so it knows which
    /// encodings the room actually wants.
    wants_raw: AtomicU32,
    /// How to wake this guest when sound is published to it.
    ///
    /// **A second handle, because sound is published by a different thread**
    /// from the one that publishes pictures, and neither may hold the other's.
    /// Locked once per packet and never contended: only this seat's own guest
    /// writes it, and only when taking or leaving the seat.
    audio_wake: std::sync::Mutex<Option<WakeHandle>>,
    /// A reason this guest is being ended, or zero.
    ///
    /// **Zero is not a reason**, which is what makes it usable as the absent
    /// value: a peer stops on a non-zero status and carries on through a zero
    /// one, so there is no status a host would send that could be mistaken for
    /// no status at all.
    kick: AtomicI32,
}

impl Seat {
    fn new() -> Self {
        Self {
            ring: Ring::new(),
            state: AtomicU32::new(seat_state::FREE),
            window: AtomicU32::new(0),
            stale: AtomicU32::new(0),
            cg_events: AtomicU32::new(0),
            measured_bits: AtomicU32::new(0),
            missed: AtomicU32::new(0),
            refresh: AtomicU32::new(0),
            flags: AtomicU32::new(0),
            reconfigure: AtomicU32::new(0),
            kick: AtomicI32::new(0),
            audio: Ring::new(),
            wants_raw: AtomicU32::new(0),
            audio_wake: std::sync::Mutex::new(None),
        }
    }
}

/// What a guest sends the loop when it takes a seat.
#[derive(Debug)]
struct Join {
    seat: usize,
    /// How to wake that guest's loop once a frame is published to it. The
    /// handle owns its own descriptor, so it stays valid after the guest's own
    /// wake is gone and a late notify writes to a descriptor nobody reads
    /// rather than to whatever inherited the number.
    wake: WakeHandle,
    /// What it said of the picture it wants: what the host's own display is
    /// readied with when it arrives into an empty room.
    declared: Declared,
}

/// Everything both sides of the handoff can see.
#[derive(Debug)]
pub(crate) struct Shared {
    seats: [Seat; MAX_SEATS],
    pool: Pool,
    /// Sound, in its own pool because it is produced by its own thread on its
    /// own cadence. One slot per encoding a room actually wants, never one per
    /// guest.
    audio: Pool,
    /// The sound device, held exactly while somebody is listening.
    ///
    /// **Here rather than on the loop's stack**, because the loop that knows
    /// the room is empty is not the one that built it: `run` waits for a guest
    /// and `encode_loop` runs while there are none, so a device owned by the
    /// outer one is never given back. That is not hypothetical -- it held a
    /// capture and somebody's muted speakers across three sessions.
    held_sound: std::sync::Mutex<Option<crate::audio::Sound>>,
    /// Whether the room wants sound now, and a counter of how often that
    /// answer has changed.
    ///
    /// **The decision is recorded even when no device is configured**, which is
    /// what makes it testable without one.
    sound_demand: AtomicU32,
    sound_epoch: AtomicU32,
    /// The half of sound's settings the capture thread reads for itself.
    ///
    /// **Held here rather than by the capture**, so what an application asked
    /// for survives the device being closed and reopened when the room empties
    /// and fills again.
    sound_live: Arc<lowlat_audio::Wanted>,
    /// What sound is set to now.
    ///
    /// **Read on the frame that uses it rather than latched**, because every
    /// one of these is cheap to consult and a stale copy would be a host
    /// running settings nobody can see.
    sound: SoundCells,
    /// Capture to bitstream collected for the last picture, in microseconds.
    ///
    /// **A property of the stream, not of a guest**: one encode serves every
    /// guest, so they all wait the same time for it. Each guest folds it into
    /// its own smoothed figure, because the cadence that reports it is per
    /// guest.
    encode_us: AtomicU32,
    /// What one guest is allowed to send, in the decimal megabits the
    /// boundary reports, as `f32` bits.
    ///
    /// **The configured rate divided by the room, not the configured rate.**
    /// A guest is told the undivided figure on the wire because that key is
    /// also how it asks for a change; this is the only place the number it
    /// actually gets is stated.
    allowed_bits: AtomicU32,
    /// The rate the encoder was last handed, in the same unit, as `f32` bits.
    ///
    /// **What the controllers decided, where `allowed_bits` is only their
    /// ceiling.** A stream under congestion runs below its ceiling, and
    /// without this the one figure that says how far is the encoder's own.
    applied_bits: AtomicU32,
    /// The same for one sound packet, in microseconds.
    ///
    /// **One encode serves the whole room here too**, so this is a property of
    /// the stream rather than of a guest, and every guest reports the same
    /// figure for its audio channel.
    audio_encode_us: AtomicU32,
    /// The last published stage report, so a caller can read the numbers
    /// without reaching into the thread that produces them.
    timing: TimingCells,
    /// The last refresh window, published beside the timings.
    refreshes: RefreshCells,
    /// Pictures the loop decided nobody needed, since the stream started.
    ///
    /// **Cumulative rather than per window**, because what it answers is
    /// whether suppression is working at all, and a reader that samples it
    /// twice gets the rate for free.
    suppressed: AtomicU32,
    /// What is being captured, as a checksum of its name. Zero until a display
    /// has been opened.
    ///
    /// **A checksum because a name is a string and this must stay lock free**,
    /// and a reader has the names already: it matches this against the outputs
    /// it can enumerate. A miss is not a hazard, only a reader that has to fall
    /// back to what the host *would* choose.
    ///
    /// **Published rather than inferred, because the loop can change it on its
    /// own.** A display that moves to another card is followed here, and
    /// nothing above would know.
    captured: AtomicU32,
    /// Bumped when a different output has been asked for.
    ///
    /// **A counter rather than the name.** The name is a string and cannot be
    /// an atomic, but the loop does not need it: it needs only to know that it
    /// must hand the encoder back, and the pass that rebuilds reads the name
    /// from the channel where it can own it.
    output_asked: AtomicU32,
    /// What `output_asked` stood at when the channel was last drained: the
    /// mark the loop compares it against.
    ///
    /// **Marked at the drain, not when the loop starts.** A build runs between
    /// the two and takes long enough for an ask to land in it; a count read
    /// once the loop starts would already hold that ask while its name waited
    /// in the channel, so the loop would never see the count move and the
    /// stream would stay on the output the guest asked to leave. Read before
    /// the drain, an ask racing the drain itself costs at most one rebuild onto
    /// the output just taken. Only the stream's own thread touches it.
    output_taken: AtomicU32,
    /// Bumped when a live video setting changes.
    ///
    /// **A counter and a lock, rather than packed atomics.** The loop reads the
    /// counter every pass and takes the lock only when it moved, so the frame
    /// path pays one load and the lock is held once per change rather than once
    /// per frame (AGENTS 6.8).
    video_asked: AtomicU32,
    video: std::sync::Mutex<LiveVideo>,
    /// The frame rate last asked for, before any display bounded it.
    ///
    /// **Kept apart from the live figure**, which the build overwrites with
    /// the pace it settled on: a rebuild settles again from what was asked,
    /// not from what the last display allowed, and the host's own display
    /// takes its refresh from it.
    asked_fps: AtomicU32,
    /// The refresh the last build settled the pace against, zero where it had
    /// none, so a request made while the stream runs is settled against it as
    /// a build settles one ([`take_live_video`]).
    settled_refresh: AtomicU32,
    /// The congestion level last asked for ([`LiveVideo::cg_level`]), for the
    /// guests' threads.
    ///
    /// **Beside the live figure rather than read out of it.** Every guest's
    /// thread looks at it on every pass, and the lock is the loop's.
    cg_level: AtomicU32,
    /// What the host's own display is asked to be, and a counter bumped when
    /// that changes: the same counter and lock as the live video above.
    own_asked: AtomicU32,
    own_display: std::sync::Mutex<OwnDisplay>,
    /// The application every guest is held to, the owner too, for the
    /// picture ([`Stream::set_scope`]).
    #[cfg(windows)]
    scope: ScopeCell,
    /// Where this loop announces what only it knows.
    ///
    /// **Here rather than threaded through every call.** Everything else the
    /// loop publishes goes through this structure already, and what is being
    /// captured is published from the one place both backends meet.
    raise: Option<crate::events::Sender>,
    /// Raised to end the loop; the loop checks it once per frame.
    stopping: AtomicU32,
    /// The picture the stream is really producing, as width in the high half
    /// and height in the low.
    ///
    /// **Not the configured size.** A display decides its own, and a guest
    /// that describes the stream with the configured numbers tells its peer a
    /// coordinate space the picture is not in: the peer then sends absolute
    /// input against a rectangle of the wrong size, and every position lands
    /// scaled by the ratio between the two.
    picture: AtomicU32,
    /// The captured output's rectangle in the desktop, four sixteen-bit fields
    /// from the top: x, y, width, height. Zero until a session has described
    /// it, and zero is also what one output honestly is.
    ///
    /// **The size here is the desktop's units and `picture` is the picture's**,
    /// which differ by the display scale. Keeping both is what lets one place
    /// convert between them instead of every reader assuming they agree.
    place_rect: AtomicU64,
    /// The desktop that rectangle sits in, width in the high half.
    ///
    /// **Stored before the rectangle and read after it**, so a reader that
    /// sees a rectangle sees the desktop it was measured against. Written once
    /// per display, and a reader that manages to catch the pair mid-write
    /// takes the whole of it again on its next pass.
    place_desktop: AtomicU32,
    /// Which way the session has turned the captured output, as the video
    /// header says it, stored beside the rectangle under the same discipline.
    place_rotation: AtomicU8,
    /// Whether something on the host holds the pointer's motion, as the
    /// display last looked: the bit as it turns, not as it is said, since a
    /// guest converts absolute motion on it as the motion arrives
    /// (docs/05-host.md section 7). Zero from a display with no source.
    relative: AtomicU32,
    /// Where a guest last told the pointer to be, and how many times one has:
    /// the position in the low half and a count in the high.
    ///
    /// **The only thing on this host that knows where the pointer was asked to
    /// go.** Nothing reports a pointer's hotspot, and the difference between
    /// this and where the display then drew the pointer is exactly it. The
    /// count is what says a command is not the one already accounted for.
    commanded: AtomicU64,
    /// The pointer, as the loop last read it.
    cursor: CursorCell,
    /// Counts encoder reinitializations.
    ///
    /// **A guest has to know, and cannot infer it.** A new encoder is a new
    /// reference chain and a new set of parameter sets, which the peer learns
    /// from the generation in the video header; a guest that never noticed
    /// would keep announcing the old one.
    epoch: AtomicU32,
    /// What the running encoder is coding: the codec in the low byte, as the
    /// boundary numbers it, and the depth above it.
    ///
    /// **Zero until an encoder has been built**, which is the honest answer
    /// the same way a picture of no size is: until then there is nothing being
    /// coded and a configuration is only a request.
    colour: AtomicU32,
    /// Whether the encoder behind that epoch codes ten bits a sample.
    ///
    /// **Published beside the epoch because it travels with it.** The depth
    /// is in the video header every frame carries, and a peer builds its
    /// decoder from that header before parsing anything -- so a guest still
    /// stamping the old depth after a rebuild describes the stream wrongly to
    /// every peer, in the one field where being wrong fails every picture.
    ten_bit: AtomicU32,
    /// Whether the encoder behind that epoch codes full-resolution chroma.
    ///
    /// **Read on the status, not carried per frame.** The frame header has no
    /// chroma bit; a peer reads this from the stream declaration and the
    /// bitstream's own sets, so this is what a status reader is owed.
    chroma_444: AtomicU32,
    /// Preference bits this pipeline tried and could not build.
    ///
    /// **A property of the device, so it is sticky until the device changes.**
    /// Dropped after a failed build and masked out of the consensus from then
    /// on: without that the guests still declare what they prefer, the loop
    /// still wants it, and the encoder is rebuilt and fails again on every
    /// pass. Cleared when the captured output moves, because the next device
    /// is owed the question afresh.
    refused: AtomicU32,
}

/// The pointer as a guest needs to report it, in the captured picture's own
/// coordinates.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PointerState {
    pub x: u16,
    pub y: u16,
    pub hot_x: u16,
    pub hot_y: u16,
    /// The drawn part's size, which is what travels; a plane is a fixed
    /// allocation and almost all of it is padding.
    pub width: u16,
    pub height: u16,
    /// Names the picture, for a peer that keeps them.
    pub checksum: u32,
    /// Nothing is compositing a pointer, held long enough to mean it.
    ///
    /// **This is the bit a client reads as relative mode** (`relative ||
    /// hidden`), so it takes a guest's pointer away and turns its motion into
    /// deltas. That is wanted when an application took the pointer over, and
    /// a display that only sees the hardware plane cannot see that directly:
    /// what it sees is the plane emptying, which happens for that reason and
    /// for two others.
    pub hidden: bool,
    /// Something wants the pointer's motion rather than its position, where
    /// the system says so: false from a display with no source for it.
    pub relative: bool,
    /// The system holds the pointer back while a touch or a pen drives.
    pub suppressed: bool,
}

/// How long the pointer plane must stay empty before it means anything.
///
/// **The plane emptying is a noisy version of "an application took the
/// pointer".** It is that when a game hides the cursor to aim, and it is not
/// when a pointer merely grew past what the plane can carry, or for the moment
/// after a display mode change while the pipeline is being rebuilt. Both of
/// those pass; an application holding the pointer does not.
///
/// So it is slow to hide and immediate to show. A quarter second before a
/// pointer disappears on entering a game is not noticeable; a quarter second
/// of a guest wrongly locked into relative motion is, which is why the other
/// edge has no delay at all.
const HIDDEN_AFTER_MS: f64 = 250.0;

/// Whether the display is drawing a pointer, and since when.
#[derive(Debug, Default)]
struct Presence {
    /// When the plane was first found empty, while it still is.
    dark_since: Option<f64>,
    /// The last pointer actually seen, which is what a report of nothing being
    /// drawn has to carry: the plane holds the position too, so there is no
    /// fresh one to send.
    ///
    /// **Absent until one has been seen, and that is load bearing.** "Nothing
    /// is drawn" only means anything against something having been drawn
    /// before. A stream can start onto an idle desktop whose compositor is not
    /// using the pointer plane at all, and reporting that as a pointer taken
    /// over tells a guest to hide its cursor and switch to deltas before it
    /// has been shown a pointer even once.
    last: Option<PointerState>,
}

/// One read of the pointer, as the presence rule needs it.
#[derive(Debug, Clone, Copy)]
struct Seen {
    state: PointerState,
    /// Whether this read examined the pixels. See [`crate::capture`].
    looked: bool,
}

impl Presence {
    /// Take one read into account and say what to publish, if anything.
    ///
    /// **The whole rule in one place, because it was got wrong at the call
    /// site rather than here.** A read that did not look at the pixels cannot
    /// say a pointer is still there, and letting one clear the wait resets it
    /// three times out of four, so it never expires.
    fn observe(&mut self, seen: Option<Seen>, now_ms: f64) -> Option<PointerState> {
        let Some(seen) = seen else {
            return self.dark(now_ms);
        };
        if seen.looked {
            self.lit(seen.state);
            return Some(seen.state);
        }
        // Mid-decision: saying anything here reports a pointer that may
        // already be gone, and undoes the wait that is about to answer.
        if self.waiting() {
            return None;
        }
        Some(PointerState {
            x: seen.state.x,
            y: seen.state.y,
            ..self.carried()
        })
    }

    /// Nothing is being drawn. Say so, once it has been true long enough.
    fn dark(&mut self, now_ms: f64) -> Option<PointerState> {
        // Nothing has ever been drawn, so nothing has stopped being drawn.
        let last = self.last?;
        let since = *self.dark_since.get_or_insert(now_ms);
        if now_ms - since < HIDDEN_AFTER_MS {
            return None;
        }
        let state = PointerState {
            hidden: true,
            ..last
        };
        self.last = Some(state);
        Some(state)
    }

    /// Whether a decision about the pointer going away is pending.
    ///
    /// While it is, a read that did not look at the pixels says nothing: it
    /// would report a pointer that may already be gone.
    fn waiting(&self) -> bool {
        self.dark_since.is_some()
    }

    /// The last pointer seen, for a read that only has a position to add.
    fn carried(&self) -> PointerState {
        self.last.unwrap_or_default()
    }

    /// A pointer is being drawn again.
    ///
    /// **Immediate, and deliberately not debounced**: the cost of being late
    /// on this edge is a guest that cannot see its own pointer for that long.
    fn lit(&mut self, state: PointerState) {
        self.dark_since = None;
        self.last = Some(state);
    }
}

/// The pointer the loop last saw, and a counter that says so cheaply.
///
/// **The one lock this stream has, and the exception the rule allows** (AGENTS
/// section 6 rule 8): many readers during a stream, one writer, and a
/// variable-length picture that cannot be an atomic. A guest copies under it
/// and does everything else outside it, and the counter beside it is what
/// keeps a guest from taking it at all on the passes where nothing moved,
/// which is almost all of them.
#[derive(Debug, Default)]
struct CursorCell {
    generation: AtomicU32,
    held: std::sync::Mutex<Held>,
}

/// What a guest copies out.
#[derive(Debug, Default)]
struct Held {
    state: PointerState,
    png: Vec<u8>,
}

/// A congestion level as the cell holds it. One past the range cannot be
/// named, so it reads back as the out-of-range index it was, which
/// [`lowlat_core::congestion::level`] serves at the default.
fn level_word(level: usize) -> u32 {
    u32::try_from(level).unwrap_or(u32::MAX)
}

/// The application every guest is held to, the owner too, as the picture
/// takes it (docs/05-host.md section 7.4): what was set last, a counter
/// bumped at each set, and the mark the last build read it at.
///
/// **The output's own counter and mark, for the same reason**
/// (`Shared::output_taken`): marked as the build reads it, so a set landing
/// during the build is a change to the loop that follows, and the loop pays
/// one load a pass.
#[cfg(windows)]
#[derive(Debug, Default)]
struct ScopeCell {
    held: std::sync::Mutex<Option<Arc<lowlat_inject::Scope>>>,
    asked: AtomicU32,
    taken: AtomicU32,
}

#[cfg(windows)]
impl ScopeCell {
    fn set(&self, scope: Option<Arc<lowlat_inject::Scope>>) {
        // Named first, then announced, as an output is.
        *self
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = scope;
        self.asked.fetch_add(1, Ordering::Release);
    }

    /// The application as a build reads it, the mark taken first.
    pub(crate) fn take(&self) -> Option<Arc<lowlat_inject::Scope>> {
        self.taken
            .store(self.asked.load(Ordering::Acquire), Ordering::Relaxed);
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    /// Whether it was set since the build read it.
    fn moved(&self) -> bool {
        self.asked.load(Ordering::Acquire) != self.taken.load(Ordering::Relaxed)
    }
}

impl Shared {
    /// The frame rate last asked for, before any display bounded it.
    pub(crate) fn asked_fps(&self) -> u32 {
        self.asked_fps.load(Ordering::Relaxed)
    }

    /// What the host's own display is asked to be.
    pub(crate) fn own_display(&self) -> OwnDisplay {
        self.own_display
            .lock()
            .map_or_else(|held| *held.into_inner(), |held| *held)
    }

    /// Which encodings the seated guests actually want.
    ///
    /// **Asked once per frame rather than assumed.** A room with nobody in it
    /// wants neither, and producing either would be work nobody receives.
    pub(crate) fn audio_wanted(&self) -> (bool, bool) {
        let mut compressed = false;
        let mut uncompressed = false;
        for index in 0..self.seats.len() {
            match self.seat_raw(index) {
                None => {}
                Some(false) => compressed = true,
                Some(true) => uncompressed = true,
            }
        }
        (compressed, uncompressed)
    }

    /// What one seat is actually sent, or `None` when it is not listening.
    ///
    /// **A guest asks and a host permits**, and this is where the two meet.
    /// Everything that produces, prices or labels a packet reads it here, so a
    /// permission withdrawn while a guest is connected reaches all three at
    /// once rather than in whatever order they happen to be called.
    pub(crate) fn seat_raw(&self, index: usize) -> Option<bool> {
        let seat = self.seats.get(index)?;
        if seat.state.load(Ordering::Acquire) != seat_state::STREAMING {
            return None;
        }
        let asked = seat.wants_raw.load(Ordering::Relaxed) != 0;
        Some(asked && self.sound.allow_raw.load(Ordering::Relaxed) != 0)
    }

    /// The settings the capture thread reads for itself.
    pub(crate) fn sound_wanted(&self) -> &Arc<lowlat_audio::Wanted> {
        &self.sound_live
    }

    /// Whether sound is being captured at all.
    pub(crate) fn sound_on(&self) -> bool {
        self.sound.on.load(Ordering::Relaxed) != 0
    }

    /// Whether a guest that asked for the uncompressed form may have it.
    pub(crate) fn sound_allow_raw(&self) -> bool {
        self.sound.allow_raw.load(Ordering::Relaxed) != 0
    }

    /// What the compressed form is encoded at.
    pub(crate) fn sound_kbps(&self) -> u32 {
        self.sound.kbps.load(Ordering::Relaxed)
    }

    /// Whether a guest's microphone is taken.
    pub(crate) fn accept_microphone(&self) -> bool {
        self.sound.accept_mic.load(Ordering::Relaxed) != 0
    }

    /// Change what sound is set to, while it runs.
    pub(crate) fn set_sound(&self, on: bool, allow_raw: bool, kbps: u32) {
        self.sound.on.store(u32::from(on), Ordering::Relaxed);
        self.sound
            .allow_raw
            .store(u32::from(allow_raw), Ordering::Relaxed);
        self.sound.kbps.store(kbps.max(1), Ordering::Relaxed);
    }

    /// The same for the uplink, which is a separate decision.
    pub(crate) fn set_accept_microphone(&self, accept: bool) {
        self.sound
            .accept_mic
            .store(u32::from(accept), Ordering::Relaxed);
    }

    /// What the room's sound costs, across every guest listening to it.
    ///
    /// **Walked rather than counted as guests arrive**, because a guest's
    /// choice lands after it is seated: it declares the encoding it wants when
    /// its initialization is parsed, which is a pass or two later.
    pub(crate) fn audio_mbps(&self, compressed_kbps: u32) -> f64 {
        let mut total = 0.0;
        for index in 0..self.seats.len() {
            if let Some(raw) = self.seat_raw(index) {
                total += crate::audio::guest_mbps(raw, compressed_kbps);
            }
        }
        total
    }

    /// Hand one packet to every seat that asked for this encoding.
    ///
    /// **A slot per encoding, not per guest**: the pool holds the bytes once
    /// and every guest is given the index. A seat whose ring is full keeps its
    /// place and loses this packet, which is what a late packet is worth.
    /// What the last sound packet cost to encode.
    pub(crate) fn note_audio_encode(&self, ms: f64) {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "clamped to the range before the conversion"
        )]
        self.audio_encode_us.store(
            (ms * 1000.0).clamp(0.0, f64::from(u32::MAX)) as u32,
            Ordering::Relaxed,
        );
    }

    pub(crate) fn publish_audio(&self, raw: bool, payload: &[u8]) {
        let Some(mut writer) = self.audio.acquire() else {
            // Every slot is still held, which means every guest is behind on
            // sound. Dropping is the whole policy: nothing here is
            // retransmitted and nothing depends on the packet before it.
            return;
        };
        if !writer.fill(payload) {
            return;
        }
        let Some(filler) = self.seats.first() else {
            return;
        };
        let mut rings: [&Ring<u32, AUDIO_DEPTH>; MAX_SEATS] = [&filler.audio; MAX_SEATS];
        let mut waking: [usize; MAX_SEATS] = [0; MAX_SEATS];
        let mut n = 0usize;
        for (index, seat) in self.seats.iter().enumerate() {
            if self.seat_raw(index) != Some(raw) {
                continue;
            }
            if let (Some(target), Some(who)) = (rings.get_mut(n), waking.get_mut(n)) {
                *target = &seat.audio;
                *who = index;
                n += 1;
            }
        }
        // The keyframe tag means nothing to sound; the pool carries one for
        // pictures and this path leaves it clear.
        let _ = writer.publish(0, rings.get(..n).unwrap_or(&[]));
        for index in waking.get(..n).unwrap_or(&[]) {
            if let Some(seat) = self.seats.get(*index)
                && let Ok(held) = seat.audio_wake.lock()
                && let Some(wake) = held.as_ref()
            {
                let _ = wake.notify();
            }
        }
    }

    /// Where a guest just told the pointer to be, and the count that goes with
    /// it.
    fn commanded(&self) -> Option<(u64, u16, u16)> {
        let packed = self.commanded.load(Ordering::Acquire);
        let count = packed >> 32;
        if count == 0 {
            return None;
        }
        let x = u16::try_from((packed >> 16) & 0xFFFF).ok()?;
        let y = u16::try_from(packed & 0xFFFF).ok()?;
        Some((count, x, y))
    }

    /// Say what size the stream is really producing.
    fn publish_picture(&self, width: u32, height: u32) {
        let packed = (width.min(0xFFFF) << 16) | height.min(0xFFFF);
        self.picture.store(packed, Ordering::Release);
    }

    /// Say which output is being captured.
    fn publish_captured(&self, id: Option<&str>) {
        let checksum = id.map_or(0, |id| lowlat_core::crc32::of(id.as_bytes()));
        self.captured.store(checksum, Ordering::Release);
    }

    /// Whether `id` is the output being captured.
    fn names_captured(&self, id: &str) -> bool {
        let checksum = self.captured.load(Ordering::Acquire);
        checksum != 0 && lowlat_core::crc32::of(id.as_bytes()) == checksum
    }

    /// Which way the session has turned the captured output, flat when no
    /// session has said.
    fn rotation(&self) -> lowlat_core::video::Rotation {
        if self.place_rect.load(Ordering::Acquire) == 0 {
            return lowlat_core::video::Rotation::None;
        }
        match lowlat_core::video::Rotation::from_bits(self.place_rotation.load(Ordering::Acquire)) {
            lowlat_core::video::Rotation::Unknown => lowlat_core::video::Rotation::None,
            known => known,
        }
    }

    /// Say where the captured output sits in the desktop around it.
    ///
    /// Nothing said is one output, which needs no placing: the absolute axis
    /// already spans exactly the picture.
    fn publish_place(&self, place: Option<lowlat_capture::Placement>) {
        let Some(place) = place else {
            self.place_rect.store(0, Ordering::Release);
            return;
        };
        let field = |value: u32| u64::from(value.min(0xFFFF));
        self.place_rotation
            .store(place.rotation as u8, Ordering::Release);
        self.place_desktop.store(
            (place.desktop_width.min(0xFFFF) << 16) | place.desktop_height.min(0xFFFF),
            Ordering::Release,
        );
        let packed = (field(place.x) << 48)
            | (field(place.y) << 32)
            | (field(place.width) << 16)
            | field(place.height);
        self.place_rect.store(packed, Ordering::Release);
    }

    /// Publish what the loop just read of the pointer.
    ///
    /// `image` is the picture, and is present only when it is one no guest has
    /// been shown yet. **Nothing is published when nothing changed**, so a
    /// stationary pointer costs guests one atomic load a pass and no message.
    fn publish_pointer(&self, state: PointerState, image: Option<&[u8]>) {
        let mut held = self
            .cursor
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if held.state == state && image.is_none() {
            return;
        }
        held.state = state;
        if let Some(image) = image {
            held.png.clear();
            held.png.extend_from_slice(image);
        }
        drop(held);
        // Released after the write above, so a guest that sees the new count
        // sees the state that goes with it.
        self.cursor.generation.fetch_add(1, Ordering::Release);
    }
}

/// A stage report, in microseconds, published as plain atomics.
///
/// Fifteen independent stores rather than one snapshot, which means a reader
/// can catch a report half written. That is deliberate: the alternative is a
/// lock on the path that produces frames, and the cost of a torn report is a
/// percentile from two adjacent reports rather than one, in a figure that is
/// already a rolling estimate.
#[derive(Debug, Default)]
struct TimingCells {
    cells: [AtomicU32; 18],
}

/// The last refresh window, for a reader outside the loop.
///
/// **The same arrangement as [`TimingCells`], for the same reason.** The loop
/// owns the counts and publishes a snapshot once a window; a reader never
/// touches the frame path.
#[derive(Debug, Default)]
struct RefreshCells {
    cells: [AtomicU32; 7],
}

impl RefreshCells {
    fn publish(&self, of: &Refreshes) {
        for (cell, value) in self.cells.iter().zip(of.counts()) {
            cell.store(value, Ordering::Relaxed);
        }
    }

    #[cfg(all(test, not(loom)))]
    fn read(&self) -> Refreshes {
        let mut counts = [0u32; 7];
        for (slot, cell) in counts.iter_mut().zip(&self.cells) {
            *slot = cell.load(Ordering::Relaxed);
        }
        Refreshes::from_counts(counts)
    }
}

impl TimingCells {
    fn publish(&self, report: &Report) {
        let values = [
            report.acquire.p50,
            report.acquire.p95,
            report.acquire.p99,
            report.convert.p50,
            report.convert.p95,
            report.convert.p99,
            report.pointer.p50,
            report.pointer.p95,
            report.pointer.p99,
            report.encode.p50,
            report.encode.p95,
            report.encode.p99,
            report.publish.p50,
            report.publish.p95,
            report.publish.p99,
            report.interval.p50,
            report.interval.p95,
            report.interval.p99,
        ];
        for (cell, value) in self.cells.iter().zip(values) {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a stage duration clamped to the range before conversion"
            )]
            cell.store(
                (value * 1000.0).clamp(0.0, f64::from(u32::MAX)) as u32,
                Ordering::Relaxed,
            );
        }
    }

    fn read(&self) -> Report {
        let mut ms = [0.0f64; 18];
        for (at, cell) in self.cells.iter().enumerate() {
            if let Some(slot) = ms.get_mut(at) {
                *slot = f64::from(cell.load(Ordering::Relaxed)) / 1000.0;
            }
        }
        let stage = |at: usize| crate::timing::Percentiles {
            p50: ms.get(at).copied().unwrap_or(0.0),
            p95: ms.get(at + 1).copied().unwrap_or(0.0),
            p99: ms.get(at + 2).copied().unwrap_or(0.0),
            count: 0,
        };
        Report {
            acquire: stage(0),
            convert: stage(3),
            pointer: stage(6),
            encode: stage(9),
            publish: stage(12),
            interval: stage(15),
        }
    }
}

/// Where a host sits between delay and picture, named here so a consumer
/// does not have to depend on the encode crate to say it.
pub use lowlat_encode::Quality;

/// Which bitstream the stream produces.
///
/// **One encode serves every guest**, so this is a property of the stream
/// chosen before anyone connects, not something negotiated per guest. A peer
/// that cannot decode it has to be refused rather than accommodated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    H264,
    H265,
}

/// Which encoder produces it.
///
/// Both implement the same trait and one loop drives either. The choice is a
/// deployment one: what the machine has, and which vendor's driver is less
/// unhappy on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backend {
    /// The open stack, through the render node.
    Open,
    /// The vendor's encoder, through its own runtime.
    Vendor,
    /// The processor, through the machine's own libavcodec: the encoder of
    /// a machine with no hardware path.
    Software,
}

/// How the stream is configured. Fixed for its lifetime.
///
/// **Not `Copy` any more**: the output is named rather than numbered, and a
/// name is as long as the system chose to make it.
#[derive(Debug, Clone)]
pub struct Config {
    /// Where sound is read from, or **nothing for a host with no sound source
    /// at all**, which is a decision taken when the stream is built and never
    /// after.
    ///
    /// A failure to open it is not a failure to host: sound goes off, the
    /// reason is logged once, and the session runs.
    pub audio: Option<lowlat_audio::Config>,
    /// Whether a guest's microphone is taken.
    ///
    /// **Off by default and its own decision.** Taking one means accepting a
    /// packet every ten milliseconds on the channel the control messages share
    /// -- and telling the peer we will, without which it sends nothing at all.
    pub accept_microphone: bool,
    /// Whether sound is switched on.
    ///
    /// **Separate from having a source, because this one is live.** Switching
    /// sound off gives the device back and switching it on takes it again, and
    /// a host that arrived here switched off must still be able to do the
    /// second -- so what a caller can change and what it cannot are two fields
    /// rather than the presence of one.
    pub audio_on: bool,
    /// What the compressed form is encoded at.
    pub audio_kbps: u32,
    /// **A permission, not a request.** A guest asks for the uncompressed form
    /// in its own initialization; this is whether a host will serve it, and it
    /// costs an order of magnitude more of the uplink.
    pub allow_raw_audio: bool,
    pub codec: Codec,
    /// Whether the stream codes ten bits a sample.
    ///
    /// **Settled by what the seated guests declare, not configured.** One
    /// encode serves every seat, so a person choosing a depth would be
    /// choosing for guests whose decoders they cannot see; a session runs
    /// eight-bit until a guest asks otherwise and the encoder is rebuilt for
    /// it ([05 §3](../../../docs/05-host.md)). What a host owes instead is the
    /// truth about what it is producing, which is on the status.
    pub ten_bit: bool,
    /// Whether the stream codes chroma at full resolution.
    ///
    /// **Settled the same way as the depth, and gated harder.** The encoder of
    /// the output being captured has to be able to code it, or the offer is
    /// refused with the gate named; a move onto an output whose encoder cannot
    /// drops it at that rebuild (D11).
    pub chroma_444: bool,
    /// Which encoder to build, or **nothing to follow the display**.
    ///
    /// **Following is the right default and choosing is the override.** A
    /// conversion target is allocated on the device the display is on, and an
    /// encoder belonging to another device cannot take it: on a machine with
    /// two cards, a backend picked in advance is right only while the display
    /// stays where it was. Configuring one is for forcing a particular
    /// encoder on a machine where either would do.
    pub backend: Option<Backend>,
    /// Prefer the encoder that shares the capture's device, where the device
    /// can serve it.
    ///
    /// **An operator's knob, never a boundary field**: the boundary names
    /// meanings and this names a mechanism, the same rule that keeps the
    /// conversion interface off it. A device that cannot serve it logs the
    /// reason once and the stream follows the display as it always did; a
    /// device that can, and then fails building, keeps its refusal. The
    /// environment (`LOWLAT_VULKAN_ENCODE=1`) is read beside this, so a rig
    /// reaches it without a flag.
    pub prefer_vulkan: bool,
    pub width: u32,
    pub height: u32,
    pub fps: u32,
    /// What the operator asked for, before it is divided among guests.
    pub configured_mbps: f64,
    /// The floor a controller may not descend below.
    pub min_mbps: f64,
    /// Rows of unpredictable detail the source paints, from the top.
    ///
    /// **Zero is the flat picture every recorded measurement was taken
    /// against.** A nonzero band makes frames large enough to need more than
    /// one fragment, which is the only way the fragmenting path here and the
    /// reassembly a peer runs are exercised together.
    pub detail_rows: u32,
    /// Which output to capture, by the name [`crate::display::Display::outputs`]
    /// gives, or the first one lit.
    ///
    /// **Not a fallback when it names nothing.** A host asked for one screen
    /// and given another looks like it worked, and the person who asked is
    /// looking at the wrong desk.
    pub output: Option<String>,
    /// Which display interface the import and conversion run on, or nothing
    /// to follow the device.
    ///
    /// **Following is the default and naming one is the override**, kept off
    /// the boundary because an application has no way to know which interface
    /// a machine should use. Following means the compute interface where the
    /// device has it and the fallback where it does not; the fallback costs
    /// about a millisecond more per frame, so a name pins the choice for
    /// measurement and is honoured or refused, never substituted.
    pub convert: Option<lowlat_capture::Backend>,
    /// Capture the real display rather than generating pictures.
    ///
    /// **Not a preference between two sources of equal standing.** The
    /// generator exists so everything above it can be built and measured
    /// without a screen; a display is what the product streams. Which node
    /// that is is not configured, because it is discovered: see
    /// [`crate::display::Display::open`].
    pub display: bool,
    /// Whether to emit at `fps` even when the picture has not changed.
    ///
    /// **The initial value of the live setting**, which is why it is here as
    /// well as there: without it the cell is built from a default and whatever
    /// a caller set when the host started is silently dropped.
    pub full_fps: bool,
    /// Where this host sits between delay and picture.
    ///
    /// **The initial value of the live setting**, as `full_fps` is; every
    /// build after the first takes the live one ([`LiveVideo::quality`]).
    pub quality: lowlat_encode::Quality,
    /// Which congestion control level every guest's controller runs at.
    ///
    /// **Level 0 is the most aggressive, not "off"** ([`lowlat_core::congestion`]),
    /// and it is compatibility-only. This was pinned at 0 in the guest loop and
    /// nothing configured it, so every session ran the setting that declares
    /// congestion on any stale fragment.
    ///
    /// **The initial value of the live setting** ([`LiveVideo::cg_level`]),
    /// as the quality is.
    pub cg_level: usize,
    /// Whether the host plugs its own display when nothing else is lit.
    ///
    /// **Settled when hosting starts, and a change to the machine**, so off in
    /// the library's defaults. The display then lives as long as the host,
    /// whatever lights up later; asking for it by [`crate::display::VIRTUAL`]
    /// plugs it either way. Only Windows has one.
    pub virtual_fallback: bool,
    /// Whether a stream wakes the display it captures as it starts.
    ///
    /// **Holding a display on does not wake one that slept**: asleep, it
    /// gives no pictures until input wakes it (docs/05-host.md section 2), so
    /// with this off a guest's first input does, and on, the stream does as
    /// it starts, with one pointer move of no distance. **Off in the library's
    /// defaults**, since a connection would light the desk's monitors by
    /// itself. Settled when hosting starts; only Windows acts on it.
    pub wake_display: bool,
    /// Whether a stream on an NVIDIA GPU holds the GPU's memory clock at a
    /// floor for as long as it runs.
    ///
    /// **The driver's light-load memory states bound the encoder**: at
    /// 1080p, 4 to 5 ms a picture in the middle one against 1 to 2 above it
    /// (docs/05-host.md section 4.2). **Off in the library's defaults**,
    /// since it changes the machine and needs the administrator. Settled
    /// when hosting starts; only Windows acts on it.
    pub hold_memory_clock: bool,
    /// What the host's own display is asked to be when hosting starts: the
    /// first value of the live setting ([`Stream::set_own_display`]).
    pub own_display: OwnDisplay,
}

/// What the host's own display is asked to be, while a host runs: zero lets
/// the host decide (docs/06-api.md section 14).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct OwnDisplay {
    pub width: u32,
    pub height: u32,
    pub refresh_hz: u32,
}

/// What a guest said of the picture it wants, as it took its seat.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Declared {
    /// The guest owns the machine.
    pub owner: bool,
    /// The size it stated, where it stated one.
    pub size: Option<(u32, u32)>,
    /// The largest picture it accepts, where it named one.
    pub limit: Option<(u32, u32)>,
}

/// The refresh the host's own display is held at: the one asked of it, else
/// the stream's frame-rate ceiling. **A display composing faster than the
/// stream takes pictures composes pictures nobody is sent**, and the refresh
/// a client states is a fixed number rather than a reading of its screen.
///
/// **None when neither is asked**: the display's own refresh then stands --
/// the one the system restores for it as it is plugged, 60 where it restores
/// none, and whatever its display settings set after -- and the stream paces
/// from it, as from any display's.
pub fn own_refresh(asked_fps: u32, own: OwnDisplay) -> Option<u32> {
    match (own.refresh_hz, asked_fps) {
        (0, 0) => None,
        (0, asked) => Some(asked),
        (refresh, _) => Some(refresh),
    }
}

/// The size the host's own display takes: the one asked of it; else, as
/// `joining` arrives into an empty room, the size it states when it owns the
/// machine -- the owner's machine is not resized for a guest it let in --
/// or the size the display has; either one within the largest picture that
/// guest accepts.
pub fn own_size(current: (u32, u32), own: OwnDisplay, joining: Option<Declared>) -> (u32, u32) {
    if own.width != 0 && own.height != 0 {
        return (own.width, own.height);
    }
    let Some(joining) = joining else {
        return current;
    };
    let (width, height) = joining.size.filter(|_| joining.owner).unwrap_or(current);
    match joining.limit {
        Some((max_width, max_height)) => (width.min(max_width), height.min(max_height)),
        None => (width, height),
    }
}

/// The part of a video configuration that changes while the stream runs.
///
/// **Everything here is applied without rebuilding the session.** The bitrate
/// re-bases the budget and reaches the encoder through the reconfigure it
/// already does every pass; a frame rate that moves the pace moves the
/// encoder, rebuilding it only where it cannot move; the quality moves the
/// running encoder, at a keyframe where its backend needs one, and
/// rebuilds it only where the backend cannot move at all; the congestion level
/// moves every guest from the next pass.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LiveVideo {
    /// **A ceiling, not a target.** Capture runs at the display's own rate.
    pub fps: u32,
    pub bitrate_mbps: f64,
    pub min_mbps: f64,
    /// Whether to emit at `fps` even when the picture has not changed.
    ///
    /// **Off by default, which is a statement of intent rather than of
    /// behaviour.** There is no damage signal here at all, so nothing yet
    /// skips a repeated picture; what this clears is the *permission* to send
    /// one anyway, and a host that keeps sending costs bitrate rather than
    /// being wrong. Defaulting it on would promise to spend that bitrate
    /// forever, which is not what anybody wants asked for on their behalf.
    pub full_fps: bool,
    /// Where this host sits between delay and picture
    /// ([`lowlat_encode::Encoder::set_quality`]).
    pub quality: lowlat_encode::Quality,
    /// Which congestion level every guest runs at ([`lowlat_core::congestion`]):
    /// the thresholds its session counts stale fragments by and the ratio its
    /// controller judges the count by, **one setting moving both halves**. A
    /// change reaches every controller on the loop's next pass and every
    /// guest's session on its own, with nothing rebuilt and no keyframe.
    pub cg_level: usize,
}

impl Default for LiveVideo {
    fn default() -> Self {
        Self {
            fps: 60,
            bitrate_mbps: 10.0,
            min_mbps: 1.0,
            full_fps: false,
            quality: lowlat_encode::Quality::default(),
            cg_level: lowlat_core::congestion::DEFAULT_LEVEL,
        }
    }
}

/// The running loop, and the handle the seam holds it by.
#[derive(Debug)]
pub struct Stream {
    shared: Arc<Shared>,
    joins: Option<mpsc::Sender<Join>>,
    /// Where a request to capture something else is put.
    ///
    /// **Its own channel rather than a lock.** The loop reads it once per
    /// rebuild and never on a frame, and a channel keeps the name owned by
    /// one side at a time without the stream growing a second mutex.
    outputs: Option<mpsc::Sender<Option<String>>>,
    /// The output an application's configuration last asked for
    /// ([`Stream::configure`]); the callers' alone, never the loop's.
    configured: std::sync::Mutex<Option<String>>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Stream {
    /// Start the loop.
    ///
    /// It parks while no seat is taken, so a host with no guests holds no
    /// encoder and no hardware. The encoder is built on the first guest and
    /// released with the last, on this thread, because that is where the
    /// device context has to live.
    pub fn start(config: Config) -> Self {
        Self::announcing(config, None)
    }

    /// The same, raising what only this loop can know: what it is capturing
    /// now, and that it cannot continue.
    pub fn announcing(config: Config, raise: Option<crate::events::Sender>) -> Self {
        let shared = Arc::new(Shared {
            seats: core::array::from_fn(|_| Seat::new()),
            pool: Pool::new(POOL_SLOTS, max_frame_bytes()),
            audio: crate::audio::pool(),
            held_sound: std::sync::Mutex::new(None),
            sound_demand: AtomicU32::new(0),
            sound_epoch: AtomicU32::new(0),
            sound_live: config.audio.as_ref().map_or_else(
                || Arc::new(lowlat_audio::Wanted::default()),
                |audio| Arc::clone(&audio.wanted),
            ),
            sound: SoundCells::new(&config),
            encode_us: AtomicU32::new(0),
            audio_encode_us: AtomicU32::new(0),
            allowed_bits: AtomicU32::new(0),
            applied_bits: AtomicU32::new(0),
            timing: TimingCells::default(),
            refreshes: RefreshCells::default(),
            suppressed: AtomicU32::new(0),
            picture: AtomicU32::new(0),
            place_rect: AtomicU64::new(0),
            place_desktop: AtomicU32::new(0),
            place_rotation: AtomicU8::new(0),
            relative: AtomicU32::new(0),
            commanded: AtomicU64::new(0),
            cursor: CursorCell::default(),
            stopping: AtomicU32::new(0),
            captured: AtomicU32::new(0),
            output_asked: AtomicU32::new(0),
            output_taken: AtomicU32::new(0),
            raise: raise.clone(),
            video_asked: AtomicU32::new(0),
            video: std::sync::Mutex::new(LiveVideo {
                fps: config.fps,
                bitrate_mbps: config.configured_mbps,
                min_mbps: config.min_mbps,
                full_fps: config.full_fps,
                quality: config.quality,
                cg_level: config.cg_level,
            }),
            asked_fps: AtomicU32::new(config.fps),
            settled_refresh: AtomicU32::new(0),
            cg_level: AtomicU32::new(level_word(config.cg_level)),
            own_asked: AtomicU32::new(0),
            own_display: std::sync::Mutex::new(config.own_display),
            #[cfg(windows)]
            scope: ScopeCell::default(),
            epoch: AtomicU32::new(0),
            colour: AtomicU32::new(0),
            ten_bit: AtomicU32::new(0),
            chroma_444: AtomicU32::new(0),
            refused: AtomicU32::new(0),
        });
        let (joins, arrivals) = mpsc::channel();
        let (outputs, asked) = mpsc::channel();
        let configured = std::sync::Mutex::new(config.output.clone());
        let owned = Arc::clone(&shared);
        let thread = std::thread::Builder::new()
            .name("lowlat-stream".to_string())
            .spawn(move || run(&owned, &arrivals, &asked, config))
            .ok();
        Self {
            shared,
            joins: Some(joins),
            outputs: Some(outputs),
            configured,
            thread,
        }
    }

    /// Change what sound is set to, while a host runs.
    ///
    /// **Every one of these is live.** Turning sound off gives the device back
    /// and restores the speakers, exactly as the last guest leaving does; the
    /// rest are read on the frame that uses them.
    pub fn set_audio(&self, settings: &SoundSettings) {
        self.shared
            .set_sound(settings.on, settings.allow_raw, settings.kbps);
        self.shared
            .set_accept_microphone(settings.accept_microphone);
        self.shared.sound_wanted().set(&settings.live);
    }

    /// What sound is set to now.
    pub fn audio(&self) -> SoundSettings {
        SoundSettings {
            on: self.shared.sound_on(),
            allow_raw: self.shared.sound_allow_raw(),
            kbps: self.shared.sound_kbps(),
            accept_microphone: self.shared.accept_microphone(),
            live: self.shared.sound_wanted().read(),
        }
    }

    /// What sound is **doing** now: whether a device is being read, and which.
    ///
    /// Different from the settings above in the way the picture's size is
    /// different from the configured one. Sound is off in an empty room
    /// however it is configured, a capture that could not be opened is not
    /// reading anything, and an empty device asks for the default rather than
    /// naming what that turned out to be.
    ///
    /// **Tried rather than waited for.** The loop holds this while it opens a
    /// device, which can take seconds against a sound server that is not
    /// answering, and a caller asking what is happening must not be parked
    /// behind that. Busy means the loop is opening or closing it, which is not
    /// reading either.
    pub fn sound_state(&self) -> (bool, Option<String>) {
        self.shared
            .held_sound
            .try_lock()
            .map_or((false, None), |held| {
                (
                    held.as_ref().is_some_and(crate::audio::Sound::alive),
                    held.as_ref().and_then(crate::audio::Sound::device),
                )
            })
    }

    /// Capture a different output, without ending anybody's session.
    ///
    /// **It costs one coded refresh and nothing else.** The encoder and the
    /// conversion are built around one picture, so a different source is the
    /// same rebuild a display changing size already is: the guests keep their
    /// seats and their channel, and are told the reference chain restarted.
    /// Nothing is special-cased for two outputs of equal size, because the
    /// content is entirely different and the refresh is owed either way.
    pub fn select_output(&self, id: Option<String>) {
        let Some(outputs) = self.outputs.as_ref() else {
            return;
        };
        // **Named first, then announced.** The loop reads the counter and only
        // then takes the name, so a name that had not arrived yet would make
        // it rebuild onto the one it already had.
        if outputs.send(id).is_ok() {
            self.shared.output_asked.fetch_add(1, Ordering::Release);
        }
    }

    /// Show the guests one application in place of the output's own
    /// picture, or let them see the output again (docs/05-host.md section
    /// 7.4), live: the stream is rebuilt onto the output the application's
    /// window is on, its window drawn at its place on a canvas of that
    /// output's size and black around it. **One stream serves every seat**,
    /// so the owner sees what a held guest sees; while it is set, a request
    /// for another output waits for it to be cleared.
    ///
    /// **And they hear it alone**: the sound is the application's own
    /// processes' in place of the output's mix (section 9.7), by the same
    /// question of each process's image.
    #[cfg(windows)]
    pub fn set_scope(&self, scope: Option<Arc<lowlat_inject::Scope>>) {
        self.shared.sound_wanted().set_application(
            scope
                .clone()
                .map(|scope| lowlat_audio::Application::new(move |image| scope.holds(image))),
        );
        self.shared.scope.set(scope);
    }

    /// Change what can be changed without rebuilding anything.
    ///
    /// **Named before it is announced**, exactly as an output change is: the
    /// loop reads the counter and only then takes the values, so a value that
    /// had not landed yet would be applied a pass late.
    /// Say where the captured picture sits in the desktop around it.
    ///
    /// **Told rather than read, because only a session knows.** The display
    /// device reports a position inside its own framebuffer and nothing about
    /// the desktop that framebuffer is part of, so this is the one number the
    /// stream cannot discover for itself -- and the one that goes stale the
    /// moment a display is added.
    pub fn set_place(&self, place: Option<lowlat_capture::Placement>) {
        self.shared.publish_place(place);
    }

    pub fn set_video(&self, video: LiveVideo) {
        let Ok(mut held) = self.shared.video.lock() else {
            return;
        };
        *held = video;
        drop(held);
        self.shared.asked_fps.store(video.fps, Ordering::Relaxed);
        self.shared
            .cg_level
            .store(level_word(video.cg_level), Ordering::Relaxed);
        self.shared.video_asked.fetch_add(1, Ordering::Release);
    }

    /// Ask the host's own display for a size and a refresh, zero letting the
    /// host decide (docs/06-api.md section 14): put within a second while
    /// nobody is seated, by a rebuild while it is being captured, and at the
    /// next build while another output is.
    pub fn set_own_display(&self, own: OwnDisplay) {
        let Ok(mut held) = self.shared.own_display.lock() else {
            return;
        };
        *held = own;
        drop(held);
        self.shared.own_asked.fetch_add(1, Ordering::Release);
    }

    /// What the host's own display is asked to be: the request, which the
    /// display's own size is not.
    pub fn own_display(&self) -> OwnDisplay {
        self.shared.own_display()
    }

    /// Take an application's whole video configuration (docs/06-api.md
    /// section 3): the live part at once, and the host's own display and the
    /// output **only where they differ from what is asked** -- either is a
    /// rebuild, and an application changing its bitrate sets the rest again as
    /// it was, or as it read it back.
    pub fn configure(&self, video: LiveVideo, own: OwnDisplay, output: Option<String>) {
        self.set_video(video);
        if own != self.shared.own_display() {
            self.set_own_display(own);
        }
        let Ok(mut configured) = self.configured.lock() else {
            return;
        };
        // **What reads back is what is captured**, and "whichever this host
        // picks" is wherever a stream already is: naming the captured output
        // asks for nothing, unless another request is still on its way, which
        // the last word has to win over.
        let here = |id: &str| self.shared.names_captured(id);
        let settled = configured
            .as_deref()
            .map_or(self.shared.captured.load(Ordering::Acquire) != 0, here);
        if *configured == output || (output.as_deref().is_some_and(here) && settled) {
            return;
        }
        self.select_output(output.clone());
        *configured = output;
    }

    /// The frame rate last asked for, zero for the display's own, where
    /// [`Self::video`] answers the pace it settled into.
    pub fn asked_fps(&self) -> u32 {
        self.shared.asked_fps()
    }

    /// What the stream is running at now.
    pub fn video(&self) -> LiveVideo {
        self.shared
            .video
            .lock()
            .map_or_else(|held| *held.into_inner(), |held| *held)
    }

    /// Which way the session has turned the captured output, as last told.
    pub fn rotation(&self) -> lowlat_core::video::Rotation {
        self.shared.rotation()
    }

    /// What size the stream is really producing, once it is known.
    ///
    /// **The picture, never the configuration.** A display decides its own
    /// size and the stream follows it, so anything describing this stream from
    /// what it was configured with describes a stream nobody is producing
    /// (docs/05-host.md section 7).
    pub fn picture(&self) -> Option<(u32, u32)> {
        let packed = self.shared.picture.load(Ordering::Acquire);
        if packed == 0 {
            return None;
        }
        Some((packed >> 16, packed & 0xFFFF))
    }

    /// What is being captured, as a checksum of its name.
    ///
    /// Zero before a display has been opened. See [`Shared::captured`].
    pub fn captured(&self) -> u32 {
        self.shared.captured.load(Ordering::Acquire)
    }

    /// What the running encoder codes, or nothing before one exists.
    ///
    /// **Read from the loop, not from the configuration.** A seated guest can
    /// move all three of these while the stream runs, so what was asked for
    /// at the start stops being the answer as soon as one does.
    pub fn colour(&self) -> Option<(Codec, bool, bool)> {
        let packed = self.shared.colour.load(Ordering::Acquire);
        let codec = match packed & 0xFF {
            1 => Codec::H264,
            2 => Codec::H265,
            _ => return None,
        };
        Some((codec, packed & 0x100 != 0, packed & 0x200 != 0))
    }

    /// The last stage report the loop published.
    ///
    /// Zero until the first report is due, which is what makes a reader that
    /// checks the count rather than the values necessary.
    pub fn timings(&self) -> Report {
        self.shared.timing.read()
    }

    /// A handle for one guest's thread.
    ///
    /// Cloning the shared state costs one reference count per session, on the
    /// approval path. Nothing on a frame path touches it again.
    pub fn seats(&self) -> Seats {
        Seats {
            shared: Arc::clone(&self.shared),
            joins: self.joins.clone(),
        }
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        self.shared.stopping.store(1, Ordering::Release);
        // Dropped before the join so the loop's receive ends rather than
        // waiting on a sender that is still alive.
        self.joins = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Whether a published picture was tagged a keyframe. The pool carries a
/// word; a picture's is one for a keyframe and zero otherwise.
pub fn is_keyframe(frame: &pool::Frame<'_>) -> bool {
    frame.tag() != 0
}

/// A guest thread's way onto the stream.
#[derive(Debug, Clone)]
pub struct Seats {
    shared: Arc<Shared>,
    joins: Option<mpsc::Sender<Join>>,
}

impl Seats {
    /// The congestion level this guest's session counts its stale fragments
    /// at: the one the stream was last asked for, which its controllers judge
    /// the count by ([`LiveVideo::cg_level`]).
    ///
    /// **Read before a seat is taken as well as after**, so a guest arriving
    /// after a change counts at it from its first pass.
    pub fn cg_level(&self) -> usize {
        self.shared.cg_level.load(Ordering::Relaxed) as usize
    }

    /// Take a seat, or `None` when every one is occupied.
    ///
    /// Called by the guest's thread once it is streamable, never before: a
    /// seat taken by a guest that has not declared itself is a share of the
    /// bitrate budget spent on a peer that may never decode anything.
    pub fn take(
        &self,
        wake: WakeHandle,
        audio_wake: WakeHandle,
        declared: Declared,
    ) -> Option<SeatHold> {
        let joins = self.joins.as_ref()?;
        for (index, seat) in self.shared.seats.iter().enumerate() {
            if seat
                .state
                .compare_exchange(
                    seat_state::FREE,
                    seat_state::CLAIMED,
                    Ordering::AcqRel,
                    Ordering::Relaxed,
                )
                .is_ok()
            {
                seat.window.store(0, Ordering::Relaxed);
                seat.stale.store(0, Ordering::Relaxed);
                seat.measured_bits.store(0, Ordering::Relaxed);
                seat.missed.store(0, Ordering::Relaxed);
                seat.refresh.store(0, Ordering::Relaxed);
                // **The declaration belongs to the guest, not to the seat.**
                // Left standing, an arriving guest would be counted in the
                // consensus as whatever the last occupant could decode, until
                // its own initialization landed.
                seat.flags.store(0, Ordering::Relaxed);
                seat.reconfigure.store(0, Ordering::Relaxed);
                seat.kick.store(0, Ordering::Relaxed);
                // **Cleared with the rest of the declaration**, or an arriving
                // guest is sent whatever encoding the last occupant asked for
                // until its own initialization lands.
                seat.wants_raw.store(0, Ordering::Relaxed);
                if let Ok(mut held) = seat.audio_wake.lock() {
                    *held = Some(audio_wake);
                }
                if joins
                    .send(Join {
                        seat: index,
                        wake,
                        declared,
                    })
                    .is_err()
                {
                    if let Ok(mut held) = seat.audio_wake.lock() {
                        *held = None;
                    }
                    seat.state.store(seat_state::FREE, Ordering::Release);
                    return None;
                }
                return Some(SeatHold {
                    shared: Arc::clone(&self.shared),
                    index,
                });
            }
        }
        None
    }
}

/// One guest's hold on a seat, for as long as it streams.
///
/// **Releases itself**, in the same shape as a hold on a pool slot: the seat
/// comes back on drop, whatever path the guest's thread left by.
#[derive(Debug)]
pub struct SeatHold {
    shared: Arc<Shared>,
    index: usize,
}

impl SeatHold {
    /// The next published frame, or `None`.
    ///
    /// The frame releases its hold on the pool slot when it is dropped, so a
    /// path that returns early cannot leak one.
    pub fn next_frame(&self) -> Option<pool::Frame<'_>> {
        let seat = self.shared.seats.get(self.index)?;
        let index = seat.ring.pop()?;
        self.shared.pool.claim(index)
    }

    /// The next published packet of sound, or `None`.
    ///
    /// Releases its hold on the pool slot when it is dropped, exactly as a
    /// picture does.
    pub fn next_audio(&self) -> Option<pool::Frame<'_>> {
        let seat = self.shared.seats.get(self.index)?;
        let index = seat.audio.pop()?;
        self.shared.audio.claim(index)
    }

    /// What this guest is actually sent: what it asked for, as far as the host
    /// permits.
    ///
    /// **The header must say what the payload is**, so the guest's own loop
    /// reads this rather than remembering what the peer asked for.
    pub fn audio_raw(&self) -> bool {
        self.shared.seat_raw(self.index).unwrap_or(false)
    }

    /// Whether this host is taking a guest's microphone.
    ///
    /// **Read every pass rather than latched**, because it is live: a host
    /// that stops taking one has to tell the peer, which otherwise goes on
    /// sending it.
    pub fn accept_microphone(&self) -> bool {
        self.shared.accept_microphone()
    }

    /// Say which encoding this guest asked for.
    ///
    /// **From its own initialization, and it may say so more than once.** A
    /// peer that repeats its declaration is not changing anything; a peer that
    /// changes it is answered from the next packet.
    pub fn declare_audio(&self, raw: bool) {
        if let Some(seat) = self.shared.seats.get(self.index) {
            seat.wants_raw.store(u32::from(raw), Ordering::Relaxed);
        }
    }

    /// Report this guest's transport pressure. Once per pass, from the loop
    /// that already has the numbers.
    pub fn report(&self, window: u32, stale: u32, measured_mbps: f64) {
        let Some(seat) = self.shared.seats.get(self.index) else {
            return;
        };
        seat.window.store(window, Ordering::Relaxed);
        seat.stale.store(stale, Ordering::Relaxed);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a throughput figure; f32 range covers it and the controller takes a float"
        )]
        seat.measured_bits
            .store((measured_mbps as f32).to_bits(), Ordering::Relaxed);
    }

    /// What size the stream is really producing, once it is known.
    ///
    /// **Read when a guest takes its seat**, which is after the loop has
    /// settled the size, and it is what the peer has to be told: the picture's
    /// own pixels are the space its absolute input is expressed in.
    pub fn picture(&self) -> Option<(u16, u16)> {
        let packed = self.shared.picture.load(Ordering::Acquire);
        if packed == 0 {
            return None;
        }
        #[allow(
            clippy::cast_possible_truncation,
            reason = "both halves were clamped to sixteen bits when they were stored"
        )]
        Some(((packed >> 16) as u16, (packed & 0xFFFF) as u16))
    }

    /// Where the captured output sits in the desktop, when a session said.
    ///
    /// **Read every pass beside the picture's size**, and for the same reason:
    /// a guest takes its seat before the loop has opened a display, so the
    /// answer at that moment is that nothing is known yet.
    pub fn place(&self) -> Option<lowlat_inject::event::Place> {
        let rect = self.shared.place_rect.load(Ordering::Acquire);
        if rect == 0 {
            return None;
        }
        self.placed_rect(rect)
    }

    /// Which way the session has turned the captured output.
    ///
    /// **Known exactly when the placement is.** A host with no session to ask
    /// is not told, and declares the picture flat: that is the honest reading
    /// of nothing, and it is right whenever the picture is.
    pub fn rotation(&self) -> lowlat_core::video::Rotation {
        self.shared.rotation()
    }

    /// Whether something on the host holds the pointer's motion.
    ///
    /// **Read every pass, ahead of the input it applies to**: absolute motion
    /// is converted to deltas while it holds, for a peer that goes on sending
    /// positions (docs/05-host.md section 7).
    pub fn relative(&self) -> bool {
        self.shared.relative.load(Ordering::Relaxed) != 0
    }

    fn placed_rect(&self, rect: u64) -> Option<lowlat_inject::event::Place> {
        let desktop = self.shared.place_desktop.load(Ordering::Acquire);
        let field = |shift: u32| u32::try_from((rect >> shift) & 0xFFFF).unwrap_or(0);
        Some(lowlat_inject::event::Place {
            x: field(48),
            y: field(32),
            width: field(16),
            height: field(0),
            desktop_width: desktop >> 16,
            desktop_height: desktop & 0xFFFF,
        })
    }

    /// Say where this guest just told the pointer to be.
    ///
    /// **Only what was really injected.** A position the permission gate or
    /// the arbiter refused was never commanded, and reading it as though it
    /// were would learn a hotspot from a pointer that never moved.
    pub fn command_pointer(&self, x: u16, y: u16) {
        let previous = self.shared.commanded.load(Ordering::Relaxed);
        // Wrapped inside its own half, and never back to zero, because zero is
        // what "nothing has commanded anything" is spelled as.
        let count = ((previous >> 32).wrapping_add(1)) & 0xFFFF_FFFF;
        let count = if count == 0 { 1 } else { count };
        let packed = (count << 32) | (u64::from(x) << 16) | u64::from(y);
        self.shared.commanded.store(packed, Ordering::Release);
    }

    /// How many times the pointer has changed.
    ///
    /// **Read every pass and the lock is not**, which is the point of it:
    /// nothing about the pointer moves on most passes.
    pub fn pointer_generation(&self) -> u32 {
        self.shared.cursor.generation.load(Ordering::Acquire)
    }

    /// Copy the pointer out, picture included.
    ///
    /// **Copied under the lock and used outside it.** Encoding a message while
    /// holding it would put the whole of a guest's pointer work inside a lock
    /// every other guest is waiting on.
    pub fn pointer(&self, image: &mut Vec<u8>) -> Option<PointerState> {
        let held = self
            .shared
            .cursor
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        image.clear();
        image.extend_from_slice(&held.png);
        Some(held.state)
    }

    /// Capture to bitstream collected for the last picture, in milliseconds.
    ///
    /// What the encode-latency message carries, once a guest has smoothed it.
    pub fn encode_latency_ms(&self) -> f64 {
        f64::from(self.shared.encode_us.load(Ordering::Relaxed)) / 1000.0
    }

    /// The same for the last sound packet, in milliseconds.
    ///
    /// **Not smoothed and not reported to the peer.** It is a roster figure
    /// only; the peer is told about video alone.
    pub fn audio_encode_latency_ms(&self) -> f64 {
        f64::from(self.shared.audio_encode_us.load(Ordering::Relaxed)) / 1000.0
    }

    /// What this guest is allowed to send, in decimal megabits.
    ///
    /// **The configured rate divided by the room.** Zero before the rate loop
    /// has ticked once. A guest is told the undivided figure on the wire
    /// because that key is also how it asks for a change, so this is the only
    /// statement of what it actually gets.
    pub fn allowed_mbps(&self) -> f64 {
        f64::from(f32::from_bits(
            self.shared.allowed_bits.load(Ordering::Relaxed),
        ))
    }

    /// What the encoder was last told to code at, in decimal megabits: the
    /// controllers' answer under [`Self::allowed_mbps`]'s ceiling. Zero before
    /// the rate loop has moved it once.
    pub fn applied_mbps(&self) -> f64 {
        f64::from(f32::from_bits(
            self.shared.applied_bits.load(Ordering::Relaxed),
        ))
    }

    /// What the running encoder codes, or nothing before one exists.
    pub fn colour(&self) -> Option<(Codec, bool, bool)> {
        let packed = self.shared.colour.load(Ordering::Acquire);
        let codec = match packed & 0xFF {
            1 => Codec::H264,
            2 => Codec::H265,
            _ => return None,
        };
        Some((codec, packed & 0x100 != 0, packed & 0x200 != 0))
    }

    /// Times congestion has cut this guest's rate since it sat down.
    ///
    /// Zero before the loop has ticked once, which is the honest answer: a
    /// guest that has not been rate controlled yet has lost nothing to it.
    pub fn cg_events(&self) -> u32 {
        self.shared
            .seats
            .get(self.index)
            .map_or(0, |seat| seat.cg_events.load(Ordering::Relaxed))
    }

    /// This guest asked for a refresh.
    ///
    /// Taken by the loop on its next frame. It goes through the gate's
    /// throttle like every other request, so a peer failing on every frame
    /// cannot turn its own recovery into a refresh per frame.
    pub fn request_refresh(&self) {
        if let Some(seat) = self.shared.seats.get(self.index) {
            seat.refresh.store(1, Ordering::Relaxed);
        }
    }

    /// A frame the gate admitted did not reach the wire.
    ///
    /// The loop latches this guest on its next pass. Reported rather than
    /// handled here, because the gate is the only thing allowed to latch and
    /// it lives on the other thread.
    pub fn missed_frame(&self) {
        if let Some(seat) = self.shared.seats.get(self.index) {
            seat.missed.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// What this guest can decode, as the video flag bits.
    ///
    /// Published on every change rather than once, because the declaration
    /// arrives in two places and the second is how a peer changes its mind.
    pub fn declare(&self, flags: u32) {
        if let Some(seat) = self.shared.seats.get(self.index) {
            seat.flags.store(flags, Ordering::Relaxed);
        }
    }

    /// This guest asked for the encoder to be reinitialized.
    ///
    /// **Declare first.** The loop reads every seat's flags when it takes this
    /// request, so a request that arrives before the flags it is asking for
    /// would be answered against the old ones.
    pub fn request_reconfigure(&self) {
        if let Some(seat) = self.shared.seats.get(self.index) {
            seat.reconfigure.store(1, Ordering::Release);
        }
    }

    /// Why this guest is being ended, if it is.
    ///
    /// Set by the loop, read by the guest, and the guest is what turns it into
    /// a message: the loop has no session to write to and the guest has no way
    /// of knowing the encoder is gone.
    pub fn kicked(&self) -> Option<i32> {
        let reason = self
            .shared
            .seats
            .get(self.index)?
            .kick
            .load(Ordering::Acquire);
        (reason != 0).then_some(reason)
    }

    /// How many times the stream's encoder has been reinitialized.
    ///
    /// A guest compares this against what it last saw; a change means the
    /// reference chain restarted and a new generation has to be announced.
    pub fn epoch(&self) -> u32 {
        self.shared.epoch.load(Ordering::Acquire)
    }

    /// Whether the encoder behind the current epoch codes ten bits.
    pub fn ten_bit(&self) -> bool {
        self.shared.ten_bit.load(Ordering::Acquire) != 0
    }

    /// Whether the encoder behind the current epoch codes full chroma.
    pub fn chroma_444(&self) -> bool {
        self.shared.chroma_444.load(Ordering::Acquire) != 0
    }
}

impl Drop for SeatHold {
    /// Hand the seat back. **The loop empties the ring, not this**; see the
    /// module note on why the leaving side must not.
    fn drop(&mut self) {
        if let Some(seat) = self.shared.seats.get(self.index) {
            seat.state.store(seat_state::LEAVING, Ordering::Release);
        }
    }
}

/// The largest frame that can reach a guest at all.
///
/// Not an estimate: a frame past this cannot be enqueued, because the send
/// window is the peer's ring depth and the length prefix and video header ride
/// inside it. Sizing a pool slot above it would buy storage for a frame that
/// could only ever be refused.
fn max_frame_bytes() -> usize {
    let body = lowlat_core::DEFAULT_DATAGRAM
        - lowlat_core::envelope::ENVELOPE_LEN
        - lowlat_core::packet::HEADER_LEN;
    gate::ceiling(f32::MAX) as usize * body
        - lowlat_core::message::LENGTH_PREFIX_LEN
        - lowlat_core::video::VIDEO_HEADER_LEN
}

/// One guest, as the loop sees it.
struct Active {
    seat: usize,
    wake: WakeHandle,
}

/// The seated guests, and the per-guest state that goes with them.
///
/// **Owned above the encoder, deliberately.** An encoder rebuilt mid-session
/// must not take the seated guests with it: a seat is announced exactly once,
/// when the guest claims it, so a loop that started fresh would never hear
/// about a guest that was already streaming and would publish to nobody.
#[derive(Default)]
struct Roster {
    active: Vec<Active>,
    guests: Vec<gate::Guest>,
    controllers: Vec<Controller>,
    /// Joins received ahead of a build and not yet admitted
    /// ([`receive_joins`]).
    pending: Vec<Join>,
    /// **The delivery gate is the session's, not the encoder's.** It carries
    /// the largest frame the session has produced, and a latched guest is
    /// retested against that rather than against the frame in hand. Rebuilt
    /// with the encoder it starts at nothing, so every guest the rebuild
    /// latched is re-admitted on the next frame whatever its size -- which is
    /// the keyframe that does not fit, the grant spent, and the spike paid for
    /// a recovery that did not happen.
    gate: Gate,
}

/// The loop.
fn run(
    shared: &Arc<Shared>,
    arrivals: &mpsc::Receiver<Join>,
    asked: &mpsc::Receiver<Option<String>>,
    mut config: Config,
) {
    // **The construction differs and the loop does not.** Each backend owns a
    // device, a context and an encoder whose lifetimes nest, so they are built
    // here and the same generic loop is handed whichever one exists.
    //
    // **And it is built more than once.** A peer changes what it can decode
    // with a message rather than by reconnecting, and a different codec is a
    // different encoder, so the loop can hand this one back and ask for
    // another. The guests outlive that; see [`Roster`].
    let mut roster = Roster::default();
    // Codec and depth together: a reconfiguration settles both, so reverting
    // one and not the other leaves a configuration nobody asked for.
    // **What the capture was on before a guest asked to move it.**
    //
    // Held for the same reason the codec above is: a request that turns out to
    // be unservable has to leave the session where it was, not where it was
    // asked to go. Without it a switch to an output this machine cannot
    // capture wedges the session permanently -- the request is remembered,
    // every rebuild tries it again and fails, and each new guest is ended on
    // arrival, so reconnecting cannot recover it either.
    let mut previous_output: Option<Option<String>> = None;
    // When the device first refused an encoder in the current run of
    // refusals, so a refusal that persists can be told from one that passes.
    let mut refused_since: Option<lowlat_common::clock::Time> = None;
    // **The host's own display lives with this thread**, which is the host's:
    // plugged before anybody connects where the configuration wants it, and
    // gone when the host ends (docs/impl-plan-windows.md W3).
    let mut own = sys::Own::default();
    // **So does the hold on the GPU's memory clock**, taken by each stream
    // for as long as it runs where the host is asked to (docs/05-host.md
    // section 4.2); one a host before this one left held is given back here.
    let clock = sys::MemoryClock::new(config.hold_memory_clock);
    loop {
        // Waiting rather than holding hardware. A host advertises itself long
        // before anyone connects, and an encoder open across that whole time
        // is a device another application cannot have.
        //
        // **Waited for on every pass, not once.** A build that fails ends the
        // guests that were waiting on it, and the next guest to arrive is owed
        // the same attempt: a device busy a moment ago may not be, and one
        // that is still busy has to say so again rather than leaving the
        // arrival connected to a thread that gave up before it got here.
        loop {
            // **The waiting loop has to retire seats too.** A guest that has
            // been told the session is over gives its seat back, and only this
            // thread may empty one; a wait that just tested occupancy would
            // see the leaving seat, call it occupied, and rebuild the encoder
            // that had just failed, at whatever rate the device refuses it.
            retire_leaving(shared);
            if occupied(shared) {
                break;
            }
            reconcile_sound(shared, 0, &config);
            if shared.stopping.load(Ordering::Acquire) != 0 {
                return;
            }
            // **Taken while nobody is seated too**, so an output named while
            // the room is empty -- the host's own display among them -- is
            // the one the room's first guest finds.
            take_output(shared, asked, &mut config, &mut previous_output);
            own.idle(shared, &config);
            std::thread::sleep(IDLE_WAIT);
        }

        // **Taken before the encoder**, so the first guest hears the desktop
        // while the picture is still being built.
        reconcile_sound(shared, 1, &config);

        // Drained here, where the configuration is owned.
        take_output(shared, asked, &mut config, &mut previous_output);

        // **The display is readied before anything is built on it**: the
        // host's own display plugged where it is wanted, held at its mode,
        // and put at the size a guest arriving into an empty room states, so
        // that guest's first picture is already at it.
        let joining = receive_joins(shared, arrivals, &mut roster);
        own.prepare(shared, &config, joining);

        // **Built at what was asked for last**, which a running stream may
        // have moved since the configuration was made.
        adopt_live_video(shared, &mut config);

        // **What this run will produce, published before it produces it.** A
        // status read from the configuration says what was asked for; a guest
        // can move the codec and the depth underneath it, and only the loop
        // knows which it is coding right now.
        publish_colour(shared, &config);
        let exit = sys::build(shared, arrivals, &config, &mut roster, &mut own, &clock);
        match exit {
            Exit::Stopped => return,
            Exit::NoDisplay => {
                if answer_no_display(shared, &mut roster, &mut config, &mut previous_output) {
                    // Paced as an end below is: the guests have to read the
                    // reason and leave before their seats free.
                    std::thread::sleep(IDLE_WAIT);
                }
            }
            // **A configuration the device refuses ends nobody.** Every bit a
            // peer declares is a preference -- the codec as much as the two
            // colour axes -- so a guest asks for one and takes what the stream
            // turns out to be. This used to end the guest that asked, on the
            // reasoning that it had rebuilt its decoder for a stream it would
            // never receive; that is true of a peer which cannot decode what it
            // is sent, and none of these are that. What it did instead was end
            // a session over a preference the host could not meet, which is the
            // one thing a preference must never cost.
            Exit::Failed(reason) => {
                // **A preference is dropped before a screen is.** What a guest
                // asked to look at is the thing it asked for; the colour and
                // the codec are what it would prefer to see it in, and a
                // device that cannot serve them can still serve the picture.
                // Put the output back instead and the guest is silently left
                // on the screen it asked to leave, over a preference -- which
                // is the wrong one of the two to give up. So the axes come off
                // one at a time, highest first, on whatever output is current,
                // and only a device that cannot encode at all reaches past
                // this. **Remembered as it goes**, because the guests keep
                // declaring what they prefer and the loop would otherwise want
                // it back, rebuild, and fail again on every pass.
                if let Some((bit, dropped)) = degrade(&mut config) {
                    shared.refused.fetch_or(bit, Ordering::Relaxed);
                    lowlat_common::log_warn!(
                        "stream: {} could not be configured here (reason={}), dropping {} and \
                         staying on {}",
                        dropped.asked,
                        reason,
                        dropped.name,
                        config
                            .output
                            .as_deref()
                            .unwrap_or("the first output that is lit")
                    );
                    continue;
                }
                // **Nothing left to drop.** This is the baseline every encoder
                // in the plan carries, so a device refusing it is a device
                // that cannot encode; the screen is what goes back now, if a
                // request for one is what brought us here.
                if let Some(back) = previous_output.take() {
                    lowlat_common::log_warn!(
                        "stream: {} encodes nothing (reason={}), staying on {}",
                        config.output.as_deref().unwrap_or("that output"),
                        reason,
                        back.as_deref().unwrap_or("the first output that is lit")
                    );
                    config.output = back;
                    // A different device is owed the question afresh.
                    shared.refused.store(0, Ordering::Relaxed);
                    continue;
                }
                // **A refusal that passes is not a refusal.** The vendor's
                // compute runtime answers "unavailable" for a moment while a
                // session takes the device over -- measured at a login, ten
                // refusals in half a second and then an encoder -- and a
                // guest ended on the first of them was ended over nothing.
                // So the device is asked again for a while before anybody is
                // told, at the same pace the wait below sets.
                let since = *refused_since.get_or_insert_with(lowlat_common::clock::Time::now);
                if lowlat_common::clock::elapsed_ms(since) < REFUSAL_GRACE_MS {
                    std::thread::sleep(IDLE_WAIT);
                    continue;
                }
                {
                    lowlat_common::log_error!(
                        "stream: no encoder for codec={:?}, ending {} guest(s), reason={}",
                        config.codec,
                        occupied_seats(shared),
                        reason
                    );
                    kick_all(shared, &roster.active, reason);
                    // **Nobody could be served, and every guest was told.**
                    // The loop goes back to waiting rather than dying, but for
                    // the application this is the session not continuing.
                    if let Some(raise) = shared.raise.as_ref() {
                        raise.send(crate::admission::Event::Fatal { reason });
                    }
                    // Back to waiting rather than out. The seats free as their
                    // guests read the reason, and the next arrival gets its own
                    // attempt at the device.
                    //
                    // **Paced, because the guests do not leave instantly.**
                    // They have to notice, say goodbye and be retired, and
                    // rebuilding on every pass until then asks a device that
                    // just refused for an encoder thousands of times a second.
                    roster = Roster::default();
                    std::thread::sleep(IDLE_WAIT);
                    continue;
                }
            }
            Exit::Rediscover(_) | Exit::Reconfigure(..) | Exit::Requality => {
                refused_since = None;
                // **Disarmed, because the output it was holding worked.** A
                // run that got this far captured the screen it was asked for,
                // so a failure later belongs to whatever changed after it and
                // reverting the output then would move a guest off a screen
                // that was serving it perfectly well.
                previous_output = None;
                if let Exit::Reconfigure(codec, ten_bit, chroma_444) = exit {
                    lowlat_common::log_info!(
                        "stream: reconfiguring codec={:?} -> {:?}, ten_bit={} -> {}, \
                         chroma_444={} -> {}",
                        config.codec,
                        codec,
                        config.ten_bit,
                        ten_bit,
                        config.chroma_444,
                        chroma_444
                    );
                    config.codec = codec;
                    config.ten_bit = ten_bit;
                    config.chroma_444 = chroma_444;
                } else if let Exit::Rediscover(why) = exit {
                    // What it changed to is not carried: the loop reads it
                    // from the display on the way back in, which is the one
                    // place that knows.
                    lowlat_common::log_info!("stream: {why}, rebuilding");
                } else {
                    lowlat_common::log_info!(
                        "stream: the encoder cannot move to the quality asked for, rebuilding"
                    );
                }
                // **Every guest is latched and the generation moves.** The new
                // encoder has no history at all, so a guest still expecting the
                // old reference chain waits for the refresh that opens the new
                // one, and its peer is told the chain restarted rather than
                // being left to infer it.
                for guest in &mut roster.guests {
                    guest.mark_skipping();
                }
                // Set before the epoch, so a guest that notices the epoch
                // reads a depth, and a codec, that already belong to it.
                shared
                    .ten_bit
                    .store(u32::from(config.ten_bit), Ordering::Release);
                shared
                    .chroma_444
                    .store(u32::from(config.chroma_444), Ordering::Release);
                publish_colour(shared, &config);
                shared.epoch.fetch_add(1, Ordering::Release);
            }
        }
    }
}

/// Take the output last asked for into the configuration, remembering the one
/// it replaces in case the new one cannot be served.
fn take_output(
    shared: &Shared,
    asked: &mpsc::Receiver<Option<String>>,
    config: &mut Config,
    previous_output: &mut Option<Option<String>>,
) {
    // **Marked before the drain**, so an ask that lands after it -- during the
    // build, say -- is a change to the loop that follows.
    shared.output_taken.store(
        shared.output_asked.load(Ordering::Acquire),
        Ordering::Relaxed,
    );
    let Some(id) = requested(asked) else {
        return;
    };
    *previous_output = Some(config.output.take());
    // **A different device is owed the question afresh.** What the last one
    // refused says nothing about this one, and a mask carried across the move
    // would deny a preference on hardware that has it.
    shared.refused.store(0, Ordering::Relaxed);
    config.output = id;
    lowlat_common::log_info!(
        "stream: capturing {}",
        config
            .output
            .as_deref()
            .unwrap_or("the first output that is lit")
    );
}

/// How long a build waits for the join of a seat already claimed: it is sent
/// with the claim, so this bounds a guest that went away in between.
const JOIN_WAIT: std::time::Duration = std::time::Duration::from_millis(100);

/// Receive, ahead of the build, the joins of every seat claimed and not yet
/// admitted; and when they arrive into an empty room, answer what the first
/// of them declared -- an owner's first -- which is what the host's own
/// display is readied with. The joins wait in the roster to be admitted.
fn receive_joins(
    shared: &Shared,
    arrivals: &mpsc::Receiver<Join>,
    roster: &mut Roster,
) -> Option<Declared> {
    let claimed = shared
        .seats
        .iter()
        .filter(|seat| seat.state.load(Ordering::Acquire) == seat_state::CLAIMED)
        .count();
    while roster.pending.len() < claimed {
        match arrivals.recv_timeout(JOIN_WAIT) {
            Ok(join) => roster.pending.push(join),
            Err(_) => break,
        }
    }
    if !roster.active.is_empty() {
        return None;
    }
    roster
        .pending
        .iter()
        .map(|join| join.declared)
        .find(|declared| declared.owner && declared.size.is_some())
        .or_else(|| roster.pending.first().map(|join| join.declared))
}

/// Publish what the loop codes: the codec in the low byte as the boundary
/// numbers it, the depth and the chroma above it.
fn publish_colour(shared: &Shared, config: &Config) {
    shared.colour.store(
        u32::from(config.codec == Codec::H265) << 1
            | u32::from(config.codec == Codec::H264)
            | u32::from(config.ten_bit) << 8
            | u32::from(config.chroma_444) << 9,
        Ordering::Release,
    );
}

/// Why the encode loop handed the encoder back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Exit {
    /// The host is stopping.
    Stopped,
    /// The encoder could not be built, or stopped working, and the guests are
    /// owed the reason.
    Failed(i32),
    /// Nothing scanned out for the whole of the wait for a display
    /// ([`DISPLAY_WAIT`]).
    ///
    /// **Not a configuration the device refused**, which is what a failure is
    /// answered as: a preference taken off over a display that went away stays
    /// off for every guest after it ([`answer_no_display`]).
    NoDisplay,
    /// Every seated guest can decode this codec at this depth and chroma, and
    /// at least one asked for a configuration the running encoder does not
    /// produce.
    Reconfigure(Codec, bool, bool),
    /// The quality was moved and the running encoder cannot follow it: built
    /// again at the one asked for.
    Requality,
    /// What is being captured changed, and the pipeline has to be found again.
    ///
    /// **The encoder is built around one display and cannot follow one.** A
    /// size change leaves it coding the old size, so the new picture lands in
    /// a corner of a frame the rest of which never changes again; a display
    /// unplugged from this device leaves the controller scanning out the last
    /// thing it held, for ever. The reason is carried for the log because the
    /// two look identical from here: the loop hands the encoder back and the
    /// display is discovered again.
    Rediscover(&'static str),
}

/// What dropping one preference cost, for the line that reports it.
struct Dropped {
    /// The configuration as it was asked for, before the axis came off.
    asked: String,
    /// What came off, named the way a person reads it.
    name: &'static str,
}

/// Take the highest preference this configuration still carries.
///
/// **Highest first, and the order is not arbitrary.** Depth costs the most
/// bytes for the least visible difference, full chroma the next, and the codec
/// is last because dropping it doubles the rate for the same picture. Answers
/// the flag bit that came off and what to call it, or nothing once the
/// configuration is the baseline every encoder in the plan carries: the first
/// codec, eight bits, half-resolution chroma.
fn degrade(config: &mut Config) -> Option<(u32, Dropped)> {
    let asked = format!(
        "codec={:?} ten_bit={} chroma_444={}",
        config.codec, config.ten_bit, config.chroma_444
    );
    if config.ten_bit {
        config.ten_bit = false;
        return Some((
            lowlat_core::init::FLAG_10BIT,
            Dropped {
                asked,
                name: "ten-bit colour",
            },
        ));
    }
    if config.chroma_444 {
        config.chroma_444 = false;
        return Some((
            lowlat_core::init::FLAG_COLOR444,
            Dropped {
                asked,
                name: "full chroma",
            },
        ));
    }
    if config.codec == Codec::H265 {
        config.codec = Codec::H264;
        return Some((
            lowlat_core::init::FLAG_HEVC,
            Dropped {
                asked,
                name: "the second codec",
            },
        ));
    }
    None
}

/// The wait for a display ran out ([`Exit::NoDisplay`]). True when the guests
/// were ended.
///
/// **A display that is not there is not a preference refused.** A failure is
/// answered by taking the guests' preferences off one at a time and
/// remembering each, which is right for a device that cannot code what was
/// asked and wrong here: a display gone for longer than the wait -- its driver
/// reinstalled, a GPU slow to come back, a panel switched off -- left every
/// later guest without the codec and the colour it asked for, while the line
/// that said the guests were ended kept them (2026-10-24, at W3's gate). So
/// nothing comes off. An output a guest asked for that never lit goes back to
/// the one before it, as an output that encodes nothing does; otherwise every
/// guest is told why, as the wait's own deadline promises, and the loop goes
/// back to waiting.
fn answer_no_display(
    shared: &Shared,
    roster: &mut Roster,
    config: &mut Config,
    previous_output: &mut Option<Option<String>>,
) -> bool {
    if let Some(back) = previous_output.take() {
        lowlat_common::log_warn!(
            "stream: {} never lit, staying on {}",
            config.output.as_deref().unwrap_or("that output"),
            back.as_deref().unwrap_or("the first output that is lit")
        );
        config.output = back;
        // A different device is owed the question afresh.
        shared.refused.store(0, Ordering::Relaxed);
        return false;
    }
    lowlat_common::log_error!(
        "stream: no display came back, ending {} guest(s), reason={}",
        occupied_seats(shared),
        status::CAPTURE_UNAVAILABLE
    );
    kick_all(shared, &roster.active, status::CAPTURE_UNAVAILABLE);
    // **Nobody could be served**, as at an encoder that will not build: for
    // the application this is the session not continuing.
    if let Some(raise) = shared.raise.as_ref() {
        raise.send(crate::admission::Event::Fatal {
            reason: status::CAPTURE_UNAVAILABLE,
        });
    }
    *roster = Roster::default();
    true
}

/// End every seated guest, with a reason.
///
/// **The loop cannot send anything itself.** It owns no session; each guest
/// owns its own and is the only thing that can write to its peer. So the
/// reason is left on the seat and the guest turns it into a message.
fn kick_all(shared: &Shared, active: &[Active], reason: i32) {
    // **Every occupied seat, not only the ones the loop knows about.** A seat
    // is promoted into the roster on the loop's first pass, so a build that
    // fails before that has a guest holding a seat and no entry to find it by,
    // and it was left connected to nothing until its own deadline noticed.
    for seat in &shared.seats {
        if seat.state.load(Ordering::Acquire) != seat_state::FREE {
            seat.kick.store(reason, Ordering::Release);
        }
    }
    // The wake is an optimisation over the guest's own polling, and only the
    // seats the loop has admitted have a handle to wake by.
    for entry in active {
        let _ = entry.wake.notify();
    }
}

/// Give back the seats whose guests have left.
///
/// **Only this thread may**, which is the seat protocol's whole point: the
/// loop is the only pusher, so it is the only thing that can know nothing more
/// is going into a ring. See the module note.
fn retire_leaving(shared: &Shared) {
    for seat in &shared.seats {
        if seat.state.load(Ordering::Acquire) == seat_state::LEAVING {
            release(seat, shared);
            seat.state.store(seat_state::FREE, Ordering::Release);
        }
    }
}

/// Bind the rate and the gate to the number of guests sharing the stream.
///
/// **The gate's ceiling is the divided rate, not the configured one.** A
/// guest's room test scales with what that guest is allowed to send, so a
/// second guest halves both the rate and the window it is measured against.
fn rebind(
    budget: &mut Budget,
    guests_seated: usize,
    guests: &mut [gate::Guest],
    controllers: &mut [Controller],
) {
    #[allow(
        clippy::cast_possible_truncation,
        reason = "bounded by MAX_SEATS, which is sixteen"
    )]
    budget.rebound(guests_seated as u32, controllers);
    let ceiling = ceiling_step(budget);
    for guest in guests.iter_mut() {
        guest.set_rate(ceiling);
    }
}

/// Hold the sound device exactly while somebody is listening.
///
/// **Called from the loop that knows the room's size**, every pass, because a
/// room empties without anything else happening: no rebuild, no arrival, no
/// error. The loop that waits for a guest is not the loop that runs while
/// there are none, so a device owned by the first is never given back by the
/// second -- which is not hypothetical: it held a capture, and somebody's muted
/// speakers, across three sessions.
///
/// **The same is true of the device itself, one level down.** A capture ends
/// on its own thread -- a sound server that restarts takes it with it -- and
/// nothing announces that either, so whether it is still delivering is asked
/// here rather than assumed from having opened it once.
///
/// Cheap when nothing changed: one atomic, one uncontended lock and one load,
/// with nothing cloned or allocated on the pass that finds everything in
/// order. **The decision is recorded even when no device is configured**,
/// which is what makes it testable without one.
fn reconcile_sound(shared: &Arc<Shared>, listeners: usize, config: &Config) {
    let want = u32::from(listeners > 0 && shared.sound_on());
    if shared.sound_demand.swap(want, Ordering::AcqRel) != want {
        shared.sound_epoch.fetch_add(1, Ordering::Release);
    }
    let Ok(mut held) = shared.held_sound.lock() else {
        return;
    };
    if want == 0 {
        if held.take().is_some() {
            // Dropping it stops the capture, joins its thread, and puts the
            // speakers at the desk back.
            lowlat_common::log_info!("audio: nobody is listening, the sound device is back");
        }
        return;
    }
    let Some(audio) = config.audio.as_ref() else {
        return;
    };
    match held.as_mut() {
        // Held and delivering, which is every pass but two in a session. One
        // atomic load, and nothing is cloned.
        Some(sound) if sound.alive() => {}
        // **A capture ends on its own thread and says nothing to anybody.** A
        // sound server that restarts under a running session takes it with it,
        // and this pass is the only thing that can notice.
        Some(sound) => sound.regain(shared, audio),
        None => *held = Some(crate::audio::Sound::start(shared, audio)),
    }
}

/// What a codec is called on a log line.
///
/// **Named rather than derived**, so the string a live run is read by does not
/// move when a variant is renamed.
pub(crate) fn codec_name(codec: Codec) -> &'static str {
    match codec {
        Codec::H264 => "h264",
        Codec::H265 => "h265",
    }
}

/// The gate's view of a guest's ceiling.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a rate in megabits, only used to pick one of three ceiling steps"
)]
fn ceiling_step(budget: &Budget) -> f32 {
    // The gate's steps are defined on the boundary's decimal scale, so the
    // budget's mebibit ceiling converts back and the documented thresholds
    // keep their meaning.
    crate::rate::to_decimal_mbps(budget.ceiling()) as f32
}

/// Seats with a guest on them, admitted or not.
fn occupied_seats(shared: &Shared) -> usize {
    shared
        .seats
        .iter()
        .filter(|seat| seat.state.load(Ordering::Acquire) != seat_state::FREE)
        .count()
}

/// Capability bits a peer can declare that this pipeline cannot emit on the
/// named codec, regardless of the machine.
///
/// **The full-range bit is not listed here.** This host codes the video range
/// whatever is declared, and the bit is a preference, so it is never refused;
/// testing it as a capability reported a refusal on every ordinary request,
/// which is what it did while it was taken for a base flag.
fn not_emitted(codec: Codec) -> u32 {
    let mut refused = 0;
    // **Ten bits is HEVC only, and full chroma is too**, and that is the
    // hardware rather than a policy. No encoder on any of the three
    // interfaces offers a first-codec profile above eight bits and one of
    // them cannot express one at all, and the full-chroma profiles live on
    // the second codec alone.
    if codec == Codec::H264 {
        refused |= lowlat_core::init::FLAG_10BIT | lowlat_core::init::FLAG_COLOR444;
    }
    refused
}

/// The codec `asked` names: the second where its own bit is set, **or ten
/// bits or full chroma**, which exist on it alone ([`not_emitted`]). An
/// established client asks for ten bits with its second-codec preference off,
/// and an established host answers on the second codec. A refused codec
/// takes neither with it: the depth and the chroma are dropped before it is
/// ([`degrade`]).
fn codec_asked(asked: u32) -> Codec {
    let second = lowlat_core::init::FLAG_HEVC
        | lowlat_core::init::FLAG_10BIT
        | lowlat_core::init::FLAG_COLOR444;
    if asked & second != 0 {
        Codec::H265
    } else {
        Codec::H264
    }
}

/// The rate an encoder opens at, before the controller has said anything.
fn start_bps(config: &Config) -> u32 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a configured bitrate in megabits, well inside u32 as bits per second"
    )]
    {
        (config.configured_mbps * 1_000_000.0) as u32
    }
}

/// How long the loop sleeps while no guest is seated.
const IDLE_WAIT: std::time::Duration = std::time::Duration::from_millis(50);

/// How long a device may refuse an encoder before its guests are told.
///
/// Long enough to cover a session taking the device over, which is when the
/// refusals that pass were seen; short enough that a device which really has
/// no encoder answers within the time a peer would wait for a first frame.
const REFUSAL_GRACE_MS: f64 = 3000.0;

/// Pictures the encoder may hold at once.
const ENCODE_DEPTH: usize = 4;

/// Collects in a row that must fail before the encoder is called stopped.
///
/// **Not one.** A device can refuse a single collect and answer the next, and
/// ending every guest over one refusal would turn a hiccup into a
/// disconnection. A run of them is a device that is not coming back.
const COLLECT_FAILURES: u32 = 5;

fn occupied(shared: &Shared) -> bool {
    shared
        .seats
        .iter()
        .any(|seat| seat.state.load(Ordering::Acquire) != seat_state::FREE)
}

/// Hotspots learned per shape.
///
/// **Nothing reports a pointer's hotspot on this backend**, and it is load
/// bearing: the far side draws the picture against its own pointer, so the
/// offset it applies is the one we send. Sending zero draws every pointer down
/// and to the right of where it really is, by its own hotspot -- invisible on
/// an arrow, obvious on an I-beam or a crosshair whose point is in the middle.
///
/// So it is derived from the one thing this host knows that no driver does:
/// **we put the pointer there ourselves.** A guest commands a position, the
/// display draws the picture with its hotspot on that point, and the
/// difference between the command and the drawn corner is the hotspot exactly.
#[derive(Debug)]
struct Hotspots {
    /// Shape checksum, then its hotspot. Small: a desktop cycles through a
    /// handful of pointers and an entry that falls out is learned again.
    known: [(u32, u16, u16); HOTSPOTS],
    count: usize,
    next: usize,
    /// The command this last looked at, so a position that has not moved since
    /// is not sampled twice.
    seen: u64,
    /// Whether the command above still owes a sample.
    pending: bool,
}

/// Shapes whose hotspot is remembered at once.
const HOTSPOTS: usize = 16;

impl Hotspots {
    fn new() -> Self {
        Self {
            known: [(0, 0, 0); HOTSPOTS],
            count: 0,
            next: 0,
            seen: 0,
            pending: false,
        }
    }

    /// What is known about this shape, or zero.
    fn of(&self, checksum: u32) -> (u16, u16) {
        self.known
            .get(..self.count)
            .unwrap_or_default()
            .iter()
            .find(|(shape, _, _)| *shape == checksum)
            .map_or((0, 0), |(_, x, y)| (*x, *y))
    }

    /// Learn this shape's hotspot from a command and where the pointer was
    /// then drawn.
    ///
    /// **Refused unless the command lands inside the picture that was drawn**,
    /// which is the whole of the validation and most of what makes this safe:
    /// a sample taken while the pointer was moving, or one taken from a
    /// position somebody at the desk produced rather than a guest, does not
    /// land inside its own shape except by coincidence.
    fn learn(&mut self, checksum: u32, command: (u16, u16), drawn: (u16, u16, u16, u16)) -> bool {
        let (cx, cy) = command;
        let (x, y, width, height) = drawn;
        let (Some(hot_x), Some(hot_y)) = (cx.checked_sub(x), cy.checked_sub(y)) else {
            return false;
        };
        if hot_x >= width || hot_y >= height {
            return false;
        }
        if let Some(slot) = self
            .known
            .get_mut(..self.count)
            .unwrap_or_default()
            .iter_mut()
            .find(|(shape, _, _)| *shape == checksum)
        {
            *slot = (checksum, hot_x, hot_y);
            return true;
        }
        // **Oldest out.** A cache that filled and then refused to learn would
        // freeze whatever sixteen shapes it happened to see first.
        if let Some(slot) = self.known.get_mut(self.next) {
            *slot = (checksum, hot_x, hot_y);
        }
        self.next = (self.next + 1) % HOTSPOTS;
        self.count = (self.count + 1).min(HOTSPOTS);
        true
    }

    /// Take one command into account and answer what this shape's hotspot is.
    ///
    /// **Sampled once per command, on the read after it.** A pointer is drawn
    /// where it was told to be only once the display has caught up, and a
    /// sample taken on every read afterwards would keep re-deriving from a
    /// command that no longer says anything about where the pointer is -- which
    /// is what somebody at the desk moving the mouse produces.
    fn update(
        &mut self,
        command: Option<(u64, u16, u16)>,
        checksum: u32,
        drawn: (u16, u16, u16, u16),
    ) -> (u16, u16) {
        if let Some((count, cx, cy)) = command {
            if count != self.seen {
                self.seen = count;
                self.pending = true;
            } else if self.pending {
                self.pending = false;
                self.learn(checksum, (cx, cy), drawn);
            }
        }
        self.of(checksum)
    }
}

/// Where a pointer sits in the picture, or nothing when it is not in it.
///
/// **Skipped rather than clamped.** A pointer outside the picture is not this
/// stream's to describe, and a clamped one is a pointer parked against an edge
/// it is not at. The far side keeps drawing the last one it was told about,
/// which is what it should do.
///
/// **The bounds are the picture's, and getting them from anywhere else is a
/// bug that hides.** Tested against a smaller rectangle than the picture, every
/// pointer beyond it is dropped: the guest keeps whatever shape it last had
/// while the screen shows another, and it looks like a shape-detection fault
/// rather than a bounds one because it depends on where the pointer is.
fn within(x: i32, y: i32, width: u32, height: u32) -> Option<(u16, u16)> {
    // Negative is a pointer straddling the left or top edge: not representable
    // here, and outside by the same rule.
    let (Ok(x), Ok(y)) = (u16::try_from(x), u16::try_from(y)) else {
        return None;
    };
    (u32::from(x) < width && u32::from(y) < height).then_some((x, y))
}

/// Read the pointer and publish it for the guests to report.
///
/// **Skipped rather than clamped when the pointer is not on this stream.** A
/// pointer outside the picture is not this stream's to describe, and a clamped
/// one is a pointer parked against an edge it is not at. The far side keeps
/// drawing the last one it was told about, which is what it should do.
fn publish_pointer(
    shared: &Shared,
    display: Option<&mut crate::display::Display>,
    width: u32,
    height: u32,
    hotspots: &mut Hotspots,
    presence: &mut Presence,
    now_ms: f64,
) {
    let Some(desktop) = display else { return };
    // **The plane is drawn turned with the display**, and everything a peer
    // is told about the pointer is in the desktop's own orientation: the
    // picture is turned back before it is encoded, and the drawn part's
    // place is turned here, so a command -- which arrives in that
    // orientation -- can be compared against it for the hotspot.
    let turn = shared.rotation();
    desktop.set_pointer_turn(turn);
    let Some(seen) = desktop.pointer() else {
        // **Nothing is compositing a pointer, which usually means something
        // took it over.** Held for long enough, it is reported: a client turns
        // it into relative motion, which is what a game hiding the cursor to
        // aim actually wants. Below that it is one of the transients and
        // nothing is said, so the guest keeps drawing the last pointer where
        // it was. A display that reports the pointer itself answers nothing
        // here when no message is owed, and never reaches the rule below, so
        // the rule has seen nothing drawn and stays silent for it.
        if let Some(state) = presence.observe(None, now_ms) {
            shared.publish_pointer(state, None);
        }
        return;
    };
    // **What the system reports is published as it reports it**: its
    // position, hotspot and bits are already the desktop's own and already
    // settled by the display, so none of what follows for a drawn pointer
    // -- the turn, the learned hotspot, the presence rule -- applies.
    if let Some(reported) = seen.reported {
        let state = PointerState {
            x: reported.x,
            y: reported.y,
            hot_x: reported.hot_x,
            hot_y: reported.hot_y,
            width: seen.width,
            height: seen.height,
            checksum: seen.checksum,
            hidden: reported.hidden,
            relative: reported.relative,
            suppressed: reported.suppressed,
        };
        let image = seen.fresh.then(|| desktop.pointer_image());
        shared.publish_pointer(state, image);
        return;
    }
    let (x, y, drawn_width, drawn_height) = lowlat_capture::upright_rect(
        turn,
        (width, height),
        (
            seen.x,
            seen.y,
            u32::from(seen.width),
            u32::from(seen.height),
        ),
    );
    let (desktop_width, desktop_height) = if turn.quarter_turn() {
        (height, width)
    } else {
        (width, height)
    };
    let Some((x, y)) = within(x, y, desktop_width, desktop_height) else {
        return;
    };
    let drawn_width = u16::try_from(drawn_width).unwrap_or(u16::MAX);
    let drawn_height = u16::try_from(drawn_height).unwrap_or(u16::MAX);
    // Derived from what a guest told the pointer to be, against where the
    // display then drew it. Zero until this shape has been seen once with a
    // command settled behind it.
    let (hot_x, hot_y) = hotspots.update(
        shared.commanded(),
        seen.checksum,
        (x, y, drawn_width, drawn_height),
    );
    let state = PointerState {
        x,
        y,
        hot_x,
        hot_y,
        width: drawn_width,
        height: drawn_height,
        checksum: seen.checksum,
        hidden: false,
        // **The intent, where the session says it** -- an application took
        // the pointer while it is still drawn -- and false where nothing does.
        relative: desktop.relative(),
        suppressed: false,
    };
    let Some(state) = presence.observe(
        Some(Seen {
            state,
            looked: seen.looked,
        }),
        now_ms,
    ) else {
        return;
    };
    // The picture travels only when it is one nothing has been shown yet,
    // which can only be a read that looked.
    let image = (seen.fresh && seen.looked).then(|| desktop.pointer_image());
    shared.publish_pointer(state, image);
}

/// How long a guest waits for a display that is not scanning out.
///
/// Long enough that a screen blanked while nobody was looking has a chance to
/// come back when somebody arrives, short enough that a guest on a machine
/// with no display at all is told so rather than held.
const DISPLAY_WAIT: std::time::Duration = std::time::Duration::from_secs(20);

/// The output most recently asked for, or nothing if none was.
///
/// **Only the last request matters.** A caller that changed its mind while the
/// loop was mid-frame meant the second answer, and rebuilding once per request
/// would capture each output it was briefly pointed at on the way.
fn requested(asked: &mpsc::Receiver<Option<String>>) -> Option<Option<String>> {
    let mut last = None;
    while let Ok(id) = asked.try_recv() {
        last = Some(id);
    }
    last
}

/// Resolve the pace against the display, and publish it where the loop reads
/// it.
///
/// **Published as well as returned**, because the loop paces from the live
/// figure rather than from the configuration: a display that came back at
/// another rate has to move the pacing, not only what the encoder was built
/// for.
fn settle_pace(shared: &Shared, asked: u32, refresh_hz: u32) -> u32 {
    shared.settled_refresh.store(refresh_hz, Ordering::Relaxed);
    let settled = paced(asked, refresh_hz);
    if let Ok(mut live) = shared.video.lock() {
        if live.fps == settled {
            return settled;
        }
        live.fps = settled;
    }
    shared.video_asked.fetch_add(1, Ordering::Release);
    lowlat_common::log_info!(
        "stream: pacing at {settled} fps, display={refresh_hz} asked={}",
        if asked == 0 {
            "the display".to_string()
        } else {
            asked.to_string()
        }
    );
    settled
}

/// The rate a stream of this display is paced at.
///
/// **Public because it is asked twice**, at the two ends of the same
/// question: here, when a pipeline is built, and above the boundary, when a
/// guest changes the rate while one is running. Two answers to that would let
/// a panel report a rate nothing is producing.
///
/// **The display is the ceiling and the configuration is the request.** A
/// capture paced faster than the display presents produces the same picture
/// twice, and the loop already refuses to run ahead of the presents, so a
/// number above the display's rate is one the stream cannot reach and would
/// still be configured against: it feeds the encoder's own budget, where
/// asking for twice the frames halves what each may spend.
///
/// **Absent means follow the display**, which is the answer this can give
/// without being told. Zero from the device -- a mode it will not describe --
/// leaves the request alone, including when the request is itself absent, and
/// then the default stands.
pub fn paced(asked: u32, refresh_hz: u32) -> u32 {
    match (asked, refresh_hz) {
        (0, 0) => DEFAULT_FPS,
        (0, refresh) => refresh,
        (asked, 0) => asked,
        (asked, refresh) => asked.min(refresh),
    }
}

/// What a stream runs at when neither the configuration nor the display says.
const DEFAULT_FPS: u32 = 60;

#[cfg(test)]
mod own_tests {
    use super::{Declared, OwnDisplay, own_refresh, own_size};

    /// **The refresh asked of the display, else the stream's ceiling, else
    /// none -- the display's own**: a display composing faster than the
    /// stream takes pictures composes pictures nobody is sent, and with
    /// nothing asked a refresh set in its display settings stands rather than
    /// being put back.
    #[test]
    fn the_refresh_is_the_one_asked_else_the_ceiling_else_the_displays_own() {
        let none = OwnDisplay::default();
        assert_eq!(
            own_refresh(0, none),
            None,
            "a refresh nobody asked for held"
        );
        assert_eq!(own_refresh(144, none), Some(144));
        let asked = OwnDisplay {
            refresh_hz: 90,
            ..none
        };
        assert_eq!(
            own_refresh(144, asked),
            Some(90),
            "the display's own request lost"
        );
        assert_eq!(own_refresh(0, asked), Some(90));
    }

    /// **The size asked of the display wins; else an owner's, into an empty
    /// room; else the size it has -- within the largest picture that guest
    /// accepts.**
    #[test]
    fn the_size_is_asked_else_an_owners_else_kept_within_the_guests_limit() {
        let none = OwnDisplay::default();
        let current = (1920, 1080);
        let owner = Declared {
            owner: true,
            size: Some((3420, 2148)),
            limit: None,
        };
        assert_eq!(
            own_size(current, none, None),
            current,
            "nobody arriving moved it"
        );
        assert_eq!(own_size(current, none, Some(owner)), (3420, 2148));
        assert_eq!(
            own_size(
                current,
                none,
                Some(Declared {
                    owner: false,
                    ..owner
                })
            ),
            current,
            "the owner's machine was resized for a guest it let in"
        );
        assert_eq!(
            own_size(
                current,
                none,
                Some(Declared {
                    limit: Some((2560, 1440)),
                    ..owner
                })
            ),
            (2560, 1440),
            "a size past the guest's largest picture was not brought within it"
        );
        assert_eq!(
            own_size(
                (3840, 2160),
                none,
                Some(Declared {
                    owner: false,
                    size: None,
                    limit: Some((1920, 1080)),
                })
            ),
            (1920, 1080),
            "the size kept was not brought within the arriving guest's limit"
        );
        let asked = OwnDisplay {
            width: 2560,
            height: 1440,
            refresh_hz: 0,
        };
        assert_eq!(own_size(current, asked, Some(owner)), (2560, 1440));
        // A half-asked size is no request: both or neither.
        let half = OwnDisplay { height: 0, ..asked };
        assert_eq!(own_size(current, half, None), current);
    }
}

#[cfg(test)]
mod pace_tests {
    use super::{DEFAULT_FPS, paced};

    /// **The display is a ceiling and the request is a request.** Asking for
    /// more than the display presents is a rate the loop will not reach, and
    /// configuring the encoder for it divides each frame's budget by a number
    /// of frames that never arrive.
    #[test]
    fn the_pace_is_the_lesser_of_what_was_asked_and_what_the_display_does() {
        assert_eq!(paced(60, 60), 60);
        assert_eq!(
            paced(120, 60),
            60,
            "a display cannot present faster than it does"
        );
        assert_eq!(
            paced(30, 144),
            30,
            "a ceiling below the display is honoured"
        );
        assert_eq!(paced(240, 120), 120);
    }

    /// **Absent means follow the display**, which is the whole point of the
    /// zero: it is the one answer that cannot be given before a display has
    /// been looked at.
    #[test]
    fn nothing_asked_takes_the_displays_own_rate() {
        assert_eq!(paced(0, 144), 144);
        assert_eq!(paced(0, 60), 60);
    }

    /// A device that will not describe its mode leaves the request standing,
    /// and the default stands when there is no request either. Guessing a
    /// rate here would configure the encoder against a display nobody read.
    #[test]
    fn a_display_that_will_not_say_leaves_the_request_alone() {
        assert_eq!(paced(90, 0), 90);
        assert_eq!(paced(0, 0), DEFAULT_FPS);
    }
}

/// How far either side of a refresh a deadline is placed, and the least past
/// one that a deadline skipping refreshes is ([`Slots`]).
///
/// **A composition lands within a fraction of a millisecond of its refresh**,
/// 0.2 to 0.4 ms after it on the development machine, so half a millisecond
/// keeps a deadline on the side of the refresh it is meant for without a
/// latency figure seeing it.
const SLOT_MARGIN_MS: f64 = 0.5;

/// How many recent landings the margin past a skipped refresh is learned
/// from: several seconds of them, the 99th percentile their sixth-latest.
///
/// **Fewer read low.** A 99th percentile of 128 is their third-latest, which
/// came out at 0.86 ms on a laptop whose compositions reached 1.3 to 1.5 past
/// their refresh, and 14 of 480 pictures were taken a refresh old there.
const LANDINGS: usize = 512;

/// The frame clock against a display that says when it composed each picture
/// (docs/05-host.md section 2).
///
/// **The rate and the phase are kept apart.** The rate is a grid advanced by
/// one interval per picture taken, so a stream keeps its rate exactly whatever
/// the refresh: ninety a second on a 120 Hz display alternates one refresh and
/// two. The phase is the display's, because a composition lands only on a
/// refresh, counted from the last one taken. Each deadline is the refresh
/// nearest the grid: just before it when no refresh lies between it and the
/// last picture, so its composition is taken as it lands, and just after it
/// when refreshes between are skipped, so its own composition supersedes one
/// left pending from a skipped refresh.
///
/// **A grid anchored once and kept is what this replaces.** A composition
/// landing between a tick and the next deadline waited for that deadline: up
/// to an interval on every frame of content whose phase fell that way, and on
/// about half of all desktop updates.
///
/// **Past a skipped refresh, the margin is learned** (*2026-11-14*): where
/// nearly every composition lands, the 99th percentile of how late the recent
/// ones landed against the refresh they were expected on, and never under
/// [`SLOT_MARGIN_MS`]. A deadline sooner than its own composition takes the
/// skipped refresh's, a refresh old: at sixty a second of ninety, on a laptop
/// whose compositions landed up to 1.5 ms past their refresh, 105 of 1800
/// pictures so with the least margin, 21 with the learned one (1.3 ms),
/// measured. Nothing is given back to wait for a later picture instead,
/// since the one in hand may be the last change there is: a keystroke's,
/// which would then wait for the next -- 186 ms, where a probe did.
#[derive(Debug)]
struct Slots {
    /// Where the rate puts the next picture, on the loop's clock.
    grid_ms: Option<f64>,
    /// The refresh the last deadline expected a composition on.
    expected_ms: Option<f64>,
    /// Whether the last deadline skips refreshes, so lands past its own.
    skipping: bool,
    /// How late recent compositions landed against the refresh they were
    /// expected on, in milliseconds, the oldest overwritten first.
    late_ms: [f64; LANDINGS],
    /// How many landings have been recorded.
    landings: usize,
}

impl Default for Slots {
    fn default() -> Self {
        Self {
            grid_ms: None,
            expected_ms: None,
            skipping: false,
            late_ms: [0.0; LANDINGS],
            landings: 0,
        }
    }
}

impl Slots {
    /// The deadline after a tick that took the picture composed at
    /// `composed_ms`.
    ///
    /// **A picture composed more than half a refresh after its grid point ends
    /// a stall**, and the grid starts again from it: nothing was composed for
    /// the grid to keep. One composed before its grid point -- left pending
    /// from a skipped refresh -- keeps the grid, which is what stops it
    /// bringing the next picture a refresh early.
    ///
    /// **A landing is a picture within half a refresh of the refresh it was
    /// expected on**, taken at a deadline that skipped nothing. One further
    /// off is a stall's end, or the picture left from a skipped refresh, and
    /// says nothing of where compositions land; and one taken past a skip is
    /// seen only if it landed within the margin already set, so it would
    /// teach that margin back to itself -- 14 of 480 pictures a refresh old
    /// where it was counted, measured.
    fn after_picture(&mut self, composed_ms: f64, interval_ms: f64, refresh_ms: f64) -> f64 {
        if let Some(expected) = self.expected_ms
            && !self.skipping
        {
            let late = composed_ms - expected;
            if late.abs() < refresh_ms / 2.0 {
                self.late_ms[self.landings % LANDINGS] = late;
                self.landings = self.landings.saturating_add(1);
            }
        }
        let grid = match self.grid_ms {
            Some(grid) if composed_ms <= grid + refresh_ms / 2.0 => grid,
            _ => composed_ms,
        } + interval_ms;
        self.grid_ms = Some(grid);
        let steps = ((grid - composed_ms) / refresh_ms).round();
        let slot = composed_ms + steps * refresh_ms;
        self.expected_ms = Some(slot);
        self.skipping = steps > 1.0;
        if self.skipping {
            slot + self.margin_past(refresh_ms)
        } else {
            slot - SLOT_MARGIN_MS
        }
    }

    /// Whether the last deadline skips refreshes, so lands past its own
    /// refresh rather than before it.
    fn skipping(&self) -> bool {
        self.skipping
    }

    /// How far past its refresh a deadline that skips refreshes is placed:
    /// the 99th percentile of the recent landings, at least [`SLOT_MARGIN_MS`]
    /// and at most half a refresh.
    fn margin_past(&self, refresh_ms: f64) -> f64 {
        let recorded = self.landings.min(LANDINGS);
        let mut late = self.late_ms;
        let late = &mut late[..recorded];
        late.sort_unstable_by(f64::total_cmp);
        let p99 = late
            .get(recorded.saturating_sub(1) * 99 / 100)
            .copied()
            .unwrap_or(0.0);
        p99.clamp(SLOT_MARGIN_MS, (refresh_ms / 2.0).max(SLOT_MARGIN_MS))
    }
}

#[cfg(test)]
mod slot_tests {
    use super::{LANDINGS, SLOT_MARGIN_MS, Slots};

    const REFRESH: f64 = 1000.0 / 120.0;
    const EXACT: f64 = 1e-6;

    /// A stream of `interval` against a display that composes on the
    /// refreshes `composes` names, from zero: at each deadline the picture
    /// taken is the newest composition at or before it, or else the first
    /// after it, caught as it lands. Each picture's deadline and composition.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        reason = "refresh counts of a few thousand"
    )]
    fn stream(interval: f64, pictures: usize, composes: impl Fn(i64) -> bool) -> Vec<(f64, f64)> {
        let mut slots = Slots::default();
        let mut taken = Vec::with_capacity(pictures);
        let (mut deadline, mut last) = (0.0f64, -1i64);
        while taken.len() < pictures {
            let reached = (deadline / REFRESH).floor() as i64;
            let pending = (last + 1..=reached).rev().find(|&k| composes(k));
            let k = pending.unwrap_or_else(|| {
                (reached.max(last) + 1..)
                    .find(|&k| composes(k))
                    .expect("a composition")
            });
            let composed = k as f64 * REFRESH;
            taken.push((deadline, composed));
            last = k;
            deadline = slots.after_picture(composed, interval, REFRESH);
        }
        taken
    }

    /// [`stream`] against a display whose every refresh is composed, each
    /// composition landing `late(k)` ms past its refresh: each picture's
    /// deadline and composition.
    #[allow(
        clippy::cast_precision_loss,
        reason = "refresh counts of a few thousand"
    )]
    fn stream_late(interval: f64, pictures: usize, late: impl Fn(i64) -> f64) -> Vec<(f64, f64)> {
        let at = |k: i64| k as f64 * REFRESH + late(k);
        let mut slots = Slots::default();
        let mut taken = Vec::with_capacity(pictures);
        let (mut deadline, mut last) = (0.0f64, -1i64);
        while taken.len() < pictures {
            let mut k = last + 1;
            while at(k) <= deadline && at(k + 1) <= deadline {
                k += 1;
            }
            taken.push((deadline, at(k)));
            last = k;
            deadline = slots.after_picture(at(k), interval, REFRESH);
        }
        taken
    }

    /// Compositions landing past their refresh as far as a laptop's did,
    /// spread from a tenth of a millisecond to 1.2 with nothing a stride of
    /// refreshes can follow: a mix of the refresh's index, not a sequence
    /// whose differences repeat.
    #[allow(
        clippy::cast_precision_loss,
        clippy::cast_sign_loss,
        reason = "a refresh index mixed as bits, and 53 of them as a fraction"
    )]
    fn laptop_late(k: i64) -> f64 {
        let mut x = (k as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        x ^= x >> 31;
        0.1 + 1.1 * ((x >> 11) as f64 / (1u64 << 53) as f64)
    }

    /// **A deadline past a skipped refresh waits out compositions that land
    /// late**: ninety a second on 120 skips every third refresh, and with
    /// compositions landing up to 1.2 ms past their refresh, the margin
    /// learned from the pictures caught as they land puts nearly every such
    /// deadline past its own composition -- the 99th percentile's worth --
    /// where half a millisecond took the skipped refresh's, a refresh old,
    /// for about one picture in ten.
    #[test]
    fn a_deadline_past_a_skipped_refresh_waits_out_late_compositions() {
        let interval = 1000.0 / 90.0;
        let taken = stream_late(interval, 900, laptop_late);
        let counted = &taken[64..];
        let stale = counted
            .iter()
            .filter(|(deadline, composed)| deadline - composed > REFRESH / 2.0)
            .count();
        assert!(
            stale * 100 <= counted.len(),
            "{stale} of {} pictures a refresh old",
            counted.len()
        );
        assert!((mean_gap(&taken) - interval).abs() < 0.01 * interval);
    }

    /// **Only a landing teaches the margin**: a picture caught a refresh past
    /// the one it was expected on (that one left empty), one from a refresh
    /// before it, and a stall's end all leave it at the least; so does every
    /// picture taken past a skip, which is seen only if it landed within the
    /// margin already set. Compositions landing late within half a refresh at
    /// deadlines that skip nothing raise it to where they land.
    #[test]
    fn only_a_landing_teaches_the_margin() {
        let teach = |interval: f64, late: &dyn Fn(usize, f64) -> f64, rounds: usize| {
            let mut slots = Slots::default();
            slots.after_picture(0.0, interval, REFRESH);
            for round in 0..rounds {
                let expected = slots.expected_ms.expect("a deadline was placed");
                slots.after_picture(late(round, expected), interval, REFRESH);
            }
            slots.margin_past(REFRESH)
        };
        let no_landing = |round: usize, expected: f64| match round % 3 {
            0 => expected + REFRESH,
            1 => expected - REFRESH,
            _ => expected + 100.0 * REFRESH,
        };
        let taught = teach(REFRESH, &no_landing, 300);
        assert!(
            (taught - SLOT_MARGIN_MS).abs() < EXACT,
            "taught by no landing: {taught:.3} ms"
        );
        let past_a_skip = teach(2.0 * REFRESH, &|_, expected| expected + 0.9, LANDINGS);
        assert!(
            (past_a_skip - SLOT_MARGIN_MS).abs() < EXACT,
            "taught by pictures past a skip: {past_a_skip:.3} ms"
        );
        let landed = teach(REFRESH, &|_, expected| expected + 0.9, LANDINGS);
        assert!(
            (landed - 0.9).abs() < 1e-9,
            "landings 0.9 ms late: {landed:.3} ms"
        );
    }

    #[allow(clippy::cast_precision_loss, reason = "a few hundred pictures")]
    fn mean_gap(taken: &[(f64, f64)]) -> f64 {
        (taken[taken.len() - 1].0 - taken[0].0) / (taken.len() - 1) as f64
    }

    /// **At the display's own rate every composition is taken as it lands**:
    /// the deadline falls just before the refresh it lands on, never just
    /// after one, which is where a composition waits an interval.
    #[test]
    fn at_the_displays_rate_every_composition_is_taken_as_it_lands() {
        let taken = stream(REFRESH, 240, |_| true);
        for (i, pair) in taken.windows(2).enumerate() {
            let ((_, before), (deadline, composed)) = (pair[0], pair[1]);
            assert!(
                (composed - before - REFRESH).abs() < EXACT,
                "picture {i}: the next refresh's"
            );
            assert!(
                deadline < composed && composed - deadline <= SLOT_MARGIN_MS + EXACT,
                "picture {i}: deadline {deadline:.3} not just before {composed:.3}"
            );
        }
    }

    /// At half the refresh the deadline falls just after every other refresh,
    /// so its own composition is taken, a margin old, and never the one before
    /// it left pending.
    #[test]
    fn at_half_the_refresh_every_other_composition_is_taken() {
        let taken = stream(2.0 * REFRESH, 240, |_| true);
        for (i, pair) in taken.windows(2).enumerate() {
            let ((_, before), (deadline, composed)) = (pair[0], pair[1]);
            assert!((composed - before - 2.0 * REFRESH).abs() < EXACT);
            assert!(
                (deadline - composed - SLOT_MARGIN_MS).abs() < EXACT,
                "picture {i}: composed {composed:.3}, taken at {deadline:.3}"
            );
        }
    }

    /// **A composition left from a skipped refresh does not move the rate.**
    /// Content that leaves the grid's refresh empty hands the loop the one
    /// before it, a refresh stale; taken as where the next picture is counted
    /// from, it brought that picture a refresh early, and the stream ran fast.
    #[test]
    fn a_composition_left_from_a_skipped_refresh_keeps_the_rate() {
        let interval = 2.0 * REFRESH;
        let taken = stream(interval, 600, |k| k % 4 != 2);
        assert!(
            taken
                .iter()
                .any(|&(deadline, composed)| deadline - composed > REFRESH / 2.0),
            "the content leaves compositions pending from skipped refreshes"
        );
        let shortest = taken
            .windows(2)
            .map(|pair| pair[1].0 - pair[0].0)
            .fold(f64::INFINITY, f64::min);
        assert!(
            shortest > interval - REFRESH / 2.0,
            "a picture a refresh early: gap {shortest:.3} ms"
        );
        assert!((mean_gap(&taken) - interval).abs() < 0.01 * interval);
    }

    /// **A rate that is no whole number of refreshes keeps its rate and its
    /// refreshes both**: ninety on 120 alternates one refresh and two, each
    /// picture taken within the margin of its deadline -- before the refresh
    /// for one, after it for two.
    #[test]
    fn ninety_on_a_120_display_keeps_its_rate_on_the_refreshes() {
        let interval = 1000.0 / 90.0;
        let taken = stream(interval, 900, |_| true);
        for (i, &(deadline, composed)) in taken.iter().enumerate() {
            assert!(
                (deadline - composed).abs() <= SLOT_MARGIN_MS + EXACT,
                "picture {i}: composed {composed:.3}, deadline {deadline:.3}"
            );
        }
        assert!((mean_gap(&taken) - interval).abs() < 0.01 * interval);
    }

    /// A display driver's pictures, on the loop's clock: the first
    /// composition of a compositor at `clock` a second at or after each of
    /// the driver's own refreshes at `vsync` a second, the first `phase` ms
    /// in -- two clocks drifting past each other a composition at a time.
    #[allow(
        clippy::cast_precision_loss,
        reason = "refresh counts of a few thousand"
    )]
    fn driver(vsync: f64, clock: f64, phase: f64, count: usize) -> Vec<f64> {
        let (own, composed) = (1000.0 / vsync, 1000.0 / clock);
        let mut pictures: Vec<f64> = Vec::with_capacity(count);
        for refresh in 0..count {
            let at = ((phase + refresh as f64 * own) / composed).ceil() * composed;
            if pictures.last().is_none_or(|&last| at > last) {
                pictures.push(at);
            }
        }
        pictures
    }

    /// How long after it landed each picture taken was taken, the loop's
    /// deadlines on `refresh`: at each deadline the newest not yet taken at
    /// or before it, else the first after it, caught as it lands.
    fn ages(pictures: &[f64], interval: f64, refresh: f64, takes: usize) -> Vec<f64> {
        let mut slots = Slots::default();
        let (mut deadline, mut next) = (0.0f64, 0usize);
        let mut ages = Vec::with_capacity(takes);
        while ages.len() < takes {
            let landed = pictures[next..]
                .iter()
                .take_while(|&&at| at <= deadline)
                .count();
            let (taken, at) = if landed > 0 {
                (next + landed - 1, deadline)
            } else {
                (next, pictures[next].max(deadline))
            };
            ages.push(at - pictures[taken]);
            next = taken + 1;
            deadline = slots.after_picture(pictures[taken], interval, refresh);
        }
        ages
    }

    /// **A display driver's pictures are taken as they land on the driver's
    /// own period**: at 60 under a compositor at 120.001 it is handed the
    /// first composition after each of its own refreshes, and the two clocks
    /// drift a composition apart now and then. Deadlines on its own period
    /// take each picture as it lands, but for the one a drift brings early;
    /// on the compositor's clock, after such a drift, every deadline fell just
    /// after a composition that carried no picture and the loop took the one
    /// before it, a composition old, at every tick.
    #[test]
    fn a_drivers_pictures_are_taken_as_they_land_on_its_own_period() {
        let (interval, own) = (1000.0 / 60.0, 1000.0 / 60.0);
        for vsync in [60.0, 60.008, 60.1, 59.94] {
            for phase in [0.0, 2.0, 4.0, 6.0, 8.0] {
                let ages = ages(&driver(vsync, 120.001, phase, 3000), interval, own, 2400);
                // Past the margin and then some: a deadline placed a margin
                // after a refresh takes its picture that long after it lands,
                // give or take the two clocks' difference.
                let late = |age: &f64| *age > 2.0 * SLOT_MARGIN_MS;
                let in_a_row = ages.windows(2).filter(|pair| pair.iter().all(late)).count();
                let count = ages.iter().filter(|age| late(age)).count();
                assert_eq!(
                    in_a_row, 0,
                    "{vsync} a second, phase {phase}: pictures taken late in a row"
                );
                assert!(
                    count * 100 <= ages.len(),
                    "{vsync} a second, phase {phase}: {count} of {} taken late",
                    ages.len()
                );
            }
        }
    }

    /// **A stall starts the grid again on the picture that ends it**: the next
    /// deadline is an interval after that picture, not a refresh counted back
    /// toward where the grid stood before the desktop went still.
    #[test]
    fn a_stall_starts_the_grid_again_on_the_picture_that_ends_it() {
        let mut slots = Slots::default();
        slots.after_picture(0.0, REFRESH, REFRESH);
        let resumed = 120.0 * REFRESH;
        let next = slots.after_picture(resumed, REFRESH, REFRESH);
        assert!(
            (next - (resumed + REFRESH - SLOT_MARGIN_MS)).abs() < EXACT,
            "deadline {next:.3} after a picture composed at {resumed:.3}"
        );
    }
}

/// Handing over a picture that is already on the device.
///
/// **Host-local and deliberately narrow.** One backend can take a frame this
/// way today and the other cannot, so putting it on the encoder interface would
/// be an abstraction over a single implementation. When the second exists it
/// moves there and this goes away, which is the point at which a type parameter
/// would have earned its place.
trait FromDevice {
    /// True when the picture was queued. False is back pressure or a backend
    /// that does not take frames this way, and the caller treats both the same:
    /// it goes round and tries again.
    fn submit_from_device(
        &mut self,
        registration: &crate::display::Registration,
        force_keyframe: bool,
    ) -> bool;
}

#[cfg(test)]
impl FromDevice for tests::Fake {
    fn submit_from_device(
        &mut self,
        _registration: &crate::display::Registration,
        _force_keyframe: bool,
    ) -> bool {
        false
    }
}

/// The frame loop, written against the trait rather than a backend, so the
/// second implementation is a construction change and not a second loop.
///
/// **Two deadlines, not one.** A loop that submits a frame and then waits for
/// it is serialised: nothing prepares the next frame while the hardware works,
/// and the pipeline caps at one frame per encode however fast the encoder is.
/// This one asks the encoder for a finished picture on every pass and reaches
/// for a new frame when the frame clock says so, so an encode overlaps the
/// acquire and the submit behind it, and a picture leaves within a poll of
/// being ready rather than at the next frame boundary.
fn encode_loop<E: Encoder + FromDevice>(
    shared: &Arc<Shared>,
    arrivals: &mpsc::Receiver<Join>,
    mut config: Config,
    roster: &mut Roster,
    encoder: &mut E,
    display: Option<&mut crate::display::Display>,
    own: Option<&mut sys::Own>,
) -> Exit {
    let mut display = display;
    let mut own = own;
    // The mark the last drain left (see `Shared::output_taken`): the loop only
    // has to notice that the count moved past it.
    let asked_at = shared.output_taken.load(Ordering::Relaxed);
    // **An application's window shown in the output's place holds the
    // output**: a request for another waits for the scope to be cleared, or a
    // held guest could move the picture off the application.
    #[cfg(windows)]
    let holds_output = display
        .as_ref()
        .is_some_and(|display| display.shows_window());
    #[cfg(not(windows))]
    let holds_output = false;
    // **Said once, here, where both backends meet.** The picture's size is
    // published before the display is opened, because the encoder is built
    // against it; where that picture sits in the desktop cannot be known until
    // the display exists, so it arrives one step later and the guests pick it
    // up on the pass after.
    shared.publish_place(display.as_ref().and_then(|desktop| desktop.place()));
    let selected = display.as_ref().and_then(|desktop| desktop.selected());
    shared.publish_captured(selected);
    // **Announced from the one place that knows both halves.** The size and
    // the output are what a peer is told it is watching and what its absolute
    // input is expressed against, and an application left to notice by polling
    // is one asking a question this loop already answered.
    if let Some(raise) = shared.raise.as_ref() {
        raise.send(crate::admission::Event::CaptureChanged {
            width: config.width,
            height: config.height,
            output: selected.unwrap_or_default().to_string(),
        });
    }
    // **The block says which codec is on the wire**, so a live run is
    // identifiable from the picture rather than from a log on the other
    // machine. Nothing downstream reads it; it is for the person watching.
    let marker = match config.codec {
        Codec::H264 => Marker::BLUE,
        Codec::H265 => Marker::GREEN,
    };
    let mut source =
        Synthetic::with_detail(config.width, config.height, config.detail_rows).with_marker(marker);
    // The configuration speaks decimal megabits; the control path runs in
    // mebibits. Converted once, here and at the live change below.
    let mut budget = Budget::new(
        crate::rate::from_decimal_mbps(config.configured_mbps),
        crate::rate::from_decimal_mbps(config.min_mbps),
    );
    let mut stages = Stages::default();

    // Compact and parallel: one entry per streaming guest, in no particular
    // order. Compaction happens on join and leave, which are rare, so the
    // per-frame work is a walk over exactly the guests that exist. They are
    // lent from above rather than owned here; see [`Roster`].
    let Roster {
        active,
        guests,
        controllers,
        pending,
        gate,
    } = roster;
    let mut samples: Vec<Sample> = Vec::with_capacity(MAX_SEATS);
    // **The budget is new and the guests are not.** It is rebound when a
    // guest joins or leaves, and a rebuilt encoder is neither, so it would
    // start again at a count of none and read as undivided. Nothing downstream
    // reads that count today -- the controllers and the gate ceilings ride in
    // the roster with their divided bounds intact -- so this states the
    // invariant rather than repairing a fault, and keeps the loop from
    // depending on that being true by accident.
    rebind(&mut budget, active.len(), guests, controllers);
    // When each picture still inside the encoder was captured and submitted,
    // oldest first. **A stamp per picture, not one for the loop**: with more
    // than one in flight, the picture that comes back is not the one that
    // went in last, and a single stamp would report the wrong frame's latency
    // for every frame after the first.
    let mut in_flight: std::collections::VecDeque<(
        lowlat_common::clock::Time,
        lowlat_common::clock::Time,
    )> = std::collections::VecDeque::with_capacity(ENCODE_DEPTH + 1);

    let started = lowlat_common::clock::Time::now();
    // **The count before the cell**, as a change is taken below, so one landing
    // between the two is taken again rather than counted as seen and lost; and
    // **settled as a change is**, so one asked while this run was being built
    // reads as the rate it would run at.
    let mut video_seen = shared.video_asked.load(Ordering::Acquire);
    let mut live = live_video(shared);
    // What the encoder was built with, which a live change moves.
    let mut quality = config.quality;
    // What the host's own display was asked when this run began: a change is
    // its rebuild, below.
    let mut own_seen = shared.own_asked.load(Ordering::Acquire);
    let mut asked_seen = shared.asked_fps();
    let own_refresh_seen = own_refresh(asked_seen, shared.own_display());
    let mut interval_ms = 1000.0 / f64::from(live.fps.max(1));
    let mut next_frame_ms = 0.0f64;
    let mut previous_submit: Option<lowlat_common::clock::Time> = None;
    // **A rate asked while this run was being built** is moved as a change of
    // pace is below, before the first picture rather than never.
    let mut force_keyframe = match move_pace(encoder, &mut config, live.fps) {
        Ok(keyframe) => keyframe,
        Err(exit) => return exit,
    };
    // When a picture was last actually submitted, which is what the heartbeat
    // measures from. Starts long ago, so the first frame is never suppressed.
    let mut forced_ms = f64::MIN;
    let mut settle: Option<Settle> = None;
    let refine_hold_ms = if encoder.codes_on_processor() {
        REFINE_HOLD_MS
    } else {
        0.0
    };
    let mut suppressed = 0u32;
    let mut refined = 0u32;
    let mut refreshes = Refreshes::default();
    let mut since_report = 0u32;
    let mut failures = 0u32;
    // Whether the last pass found the display dark.
    let mut held = false;
    // **The vblank is the display's own pace.** Once the frame clock's
    // deadline has passed, the tick waits for the event that says the picture
    // on screen is a fresh one, so the capture lands on what is presented
    // rather than at an arbitrary moment inside a refresh. `seen` starts true
    // so the first frame fires without waiting; it is consumed by each tick
    // and set again when the event arrives, or when the bound above says the
    // display is not answering. `armed` says whether an event is pending, so
    // one is requested per tick and never doubled.
    let mut vblank_seen = true;
    let mut vblank_armed = false;
    // The frame clock's grid, where the display says when it composed.
    let mut slots = Slots::default();
    // **When the vblanks arrive, and what they promise.** The arrival time is
    // how the poke below is scheduled: the next event is one observed period
    // after the last one, and the poke lands a moment before it. Nothing
    // until the first event has been seen, which costs the first few ticks a
    // cold conversion and nothing more.
    let mut vblank_at_ms: Option<f64> = None;
    let mut next_poke_ms: f64 = f64::INFINITY;
    // **Whether the display actually delivers vblank events.** Probed once,
    // before the loop: a refused arm answers immediately and a working
    // display answers within a refresh. Without this a display that cannot
    // deliver events -- the vendor driver here refuses them outright -- would
    // pace the stream at the cap instead of at the frame clock, which is a
    // capture latency of up to the cap rather than a phase-locked tick.
    let vblank_live = display.as_deref_mut().is_some_and(|desktop| {
        desktop.arm_vblank().is_ok() && vblank_event(desktop, VBLANK_PROBE_MS)
    });
    if display.is_some() && !vblank_live {
        lowlat_common::log_info!("stream: no vblank events from this display, the timer paces");
    }
    // When the pointer was last looked at, and what is known about where each
    // shape points.
    let mut pointer_ms = -POINTER_MS;
    let mut hotspots = Hotspots::new();
    let mut presence = Presence::default();
    let mut attached_ms = 0.0f64;
    // **Asked once, because the answer is a set of device properties.** The
    // census opens devices, which is not frame-path work; it runs the first
    // time a guest asks for full chroma and is remembered for the rest of the
    // run.
    let mut full_chroma_census: Option<Result<(), &'static str>> = None;

    loop {
        if shared.stopping.load(Ordering::Acquire) != 0 {
            return Exit::Stopped;
        }

        let moved = admit_and_retire(
            shared,
            arrivals,
            &config,
            active,
            guests,
            controllers,
            pending,
        );
        if moved {
            rebind(&mut budget, active.len(), guests, controllers);
        }
        // **What sound costs is taken off the picture's ceiling**, and it
        // changes without a guest arriving: a peer declares the encoding it
        // wants a pass or two after it is seated. Compared rather than
        // recomputed into place, because moving a ceiling reconfigures every
        // controller.
        let sound_mbps = if shared.sound_on() {
            shared.audio_mbps(shared.sound_kbps())
        } else {
            0.0
        };
        if (sound_mbps - budget.audio_mbps()).abs() > crate::rate::DEADBAND_MBPS {
            budget.set_audio(sound_mbps, controllers);
            let ceiling = ceiling_step(&budget);
            for guest in guests.iter_mut() {
                guest.set_rate(ceiling);
            }
            lowlat_common::log_info!(
                "stream: sound costs {sound_mbps:.2} Mibit/s, the picture may use {:.2}",
                budget.ceiling()
            );
        }
        // **Every pass, because the room's size changes here and nowhere
        // else.** Switching sound off while a host runs arrives the same way.
        reconcile_sound(shared, active.len(), &config);
        if active.is_empty() {
            // **The host's own display is looked after here as the waiting
            // loop looks after it**, once a second: a run outlives its last
            // guest, and a driver that went and came back while the room was
            // empty left the display unplugged until somebody arrived.
            if let Some(own) = own.as_deref_mut() {
                own.idle(shared, &config);
            }
            std::thread::sleep(IDLE_WAIT);
            next_frame_ms = lowlat_common::clock::elapsed_ms(started);
            continue;
        }

        // **A peer changes what it can decode with a message, not by
        // reconnecting**, so the answer is a different encoder rather than a
        // different session. Taken outside the frame clock: a reconfiguration
        // is not worth a frame's wait and the encoder is about to be replaced
        // anyway.
        // **A declaration is a reason on its own, not only a request.** A peer
        // states what it can decode when it joins, and a host that acted only
        // on an explicit reinitialization left a guest that asked for one
        // codec being sent the other until it went away and came back. What
        // every seated guest can decode is the whole of the decision, so a
        // change in it is the trigger.
        // **Less what this device already refused.** The guests go on
        // declaring what they prefer, so without the mask a preference the
        // pipeline dropped a moment ago is wanted again on the very next pass:
        // the encoder is rebuilt, fails the same way, drops it again, and the
        // stream spends itself rebuilding. Cleared when the output moves,
        // because the refusal belonged to a device rather than to the guests.
        let asked = consensus(shared, active) & !shared.refused.load(Ordering::Relaxed);
        let wanted = codec_asked(asked);
        // **Granted only where the codec can carry it.** The depth is refused
        // rather than silently dropped on H.264, because a peer builds one
        // decoder from what it declared and does not switch on what arrives.
        let wanted_ten_bit = asked & lowlat_core::init::FLAG_10BIT != 0
            && not_emitted(wanted) & lowlat_core::init::FLAG_10BIT == 0;
        // **Full chroma is the census gate on top of the codec rule.** The
        // encoder of the output being captured has to be able to code it,
        // asked once a run and remembered, and the refusal names the gate --
        // once, when the census is taken: a guest goes on asking on every
        // pass, and a line per pass was thousands a minute.
        let mut wanted_chroma = false;
        if asked & lowlat_core::init::FLAG_COLOR444 != 0 {
            if full_chroma_census.is_none() {
                let gate = sys::chroma_census(&config);
                if let Err(why) = gate {
                    lowlat_common::log_warn!("stream: full chroma asked and refused: {why}");
                }
                full_chroma_census = Some(gate);
            }
            wanted_chroma = full_chroma_census == Some(Ok(()));
        }
        let disagrees = asked != 0
            && (wanted != config.codec
                || wanted_ten_bit != config.ten_bit
                || wanted_chroma != config.chroma_444);
        if reconfigure_asked(shared, active) || disagrees {
            let refused = asked & not_emitted(wanted);
            if refused != 0 {
                lowlat_common::log_warn!(
                    "stream: guests asked for flags={:#x} and a {:?} pipeline cannot emit \
                     {:#x} of it, so it is not granted",
                    asked,
                    wanted,
                    refused
                );
            }
            // **The whole decision on one line.** What every seat agreed on,
            // how many seats that was over, what settled the codec, and which
            // of the two reasons brought us here: a request that changes
            // nothing, a request that is outvoted, and a declaration nobody
            // asked about look identical from the outside otherwise.
            lowlat_common::log_info!(
                "stream: reinit {}, consensus={:#x} over {} seat(s), codec={:?} -> {:?}, \
                 ten_bit={} -> {}, chroma_444={} -> {}",
                if disagrees { "by declaration" } else { "asked" },
                asked,
                active.len(),
                config.codec,
                wanted,
                config.ten_bit,
                wanted_ten_bit,
                config.chroma_444,
                wanted_chroma
            );
            if wanted != config.codec
                || wanted_ten_bit != config.ten_bit
                || wanted_chroma != config.chroma_444
            {
                return Exit::Reconfigure(wanted, wanted_ten_bit, wanted_chroma);
            }
            // Nothing here this encoder does not already produce, so what the
            // request is owed is what a reinitialization would have given it:
            // a picture with no history behind it.
            force_keyframe = true;
            refreshes.reinit = refreshes.reinit.saturating_add(1);
        }

        let now_ms = lowlat_common::clock::elapsed_ms(started);

        // **Is anything still plugged into the device being captured?** A
        // controller whose connector has gone keeps scanning out the last
        // picture it held, so nothing above this notices: every read succeeds
        // and the stream carries a desktop that stopped changing. Asked on its
        // own slow cadence, because it walks every connector.
        if now_ms - attached_ms >= ATTACHED_MS {
            attached_ms = now_ms;
            if display.as_deref().is_some_and(|d| !d.attached()) {
                return Exit::Rediscover("nothing is plugged into the device being captured");
            }
            // **A dark display whose picture has moved to another card.** A
            // panel moved from one card to the other leaves the first
            // connector reporting itself connected and disabled, so the
            // check above says plugged and the read above says dark, and
            // the loop would hold the last picture forever while the desktop
            // is lit on a device it is not looking at. Where nothing was
            // asked for by name, the rule that chose this output is asked
            // again, and a different answer is followed.
            if held
                && config.output.is_none()
                && let Some(desktop) = display.as_deref()
                && let Some(lit) = crate::display::Display::preferred()
                && desktop.selected() != Some(lit.as_str())
            {
                lowlat_common::log_info!(
                    "stream: the desktop is lit on {lit} now, not on {}",
                    desktop.selected().unwrap_or("this output")
                );
                return Exit::Rediscover("the lit output moved");
            }
            // **The desktop moves around an output whose picture stays**, and
            // the place published as the display opened goes stale with it:
            // the display reads it again, and a place that moved reaches the
            // guests as the first one did.
            if let Some(place) = display.as_deref_mut().and_then(|d| d.moved()) {
                shared.publish_place(Some(place));
            }
        }
        // **The tick splits around the collect.** The conversion is submitted
        // before the collect below, so the device works on it while the loop
        // collects the previous picture: the collect's lock is the largest
        // block of the pass, and overlapped with it the conversion costs the
        // frame path nothing. The picture itself is collected on the other
        // side.
        // **The frame clock caps the rate and the vblank sets the phase.** A
        // tick is due once the deadline has passed and the display has
        // presented since it did; with no display, or one without vblank
        // events, the clock alone decides, as before. The bound covers a
        // panel whose vblanks stop while nothing moves, so a stream cannot be
        // held by a display that stopped answering.
        //
        // **Where the display's wait is the composition itself, a deadline
        // that skips no refresh is met by the composition**
        // ([`Display::waits_for_composition`]): the wait is entered once the
        // tick is done (below), and a composition landing before the deadline
        // is taken as it lands rather than held for it.
        let straight = vblank_live
            && !slots.skipping()
            && display
                .as_deref()
                .is_some_and(Display::waits_for_composition);
        let deadline_passed = now_ms >= next_frame_ms || (straight && vblank_seen);
        let due = deadline_passed
            && (display.is_none()
                || !vblank_live
                || vblank_seen
                || now_ms >= next_frame_ms + VBLANK_CAP_MS);
        if due {
            // The deadline advances by the interval rather than from now, so
            // the frame clock does not drift, and it is pulled forward after a
            // stall rather than catching up in a burst nobody can use.
            next_frame_ms = if next_frame_ms + interval_ms < now_ms {
                now_ms + interval_ms
            } else {
                next_frame_ms + interval_ms
            };
        }
        let began = if due {
            Some(lowlat_common::clock::Time::now())
        } else {
            None
        };
        // When the submission half of the acquire finished, for the acquire
        // stage. The synthetic source's acquire is timed where it happens,
        // below.
        let mut acquired_at: Option<lowlat_common::clock::Time> = None;
        if due {
            // **The desktop when there is one, and the generator otherwise.**
            // A picture from the display is already on the device and is
            // handed over by reference; the generator's is bytes and is
            // uploaded. Nothing else in this loop can tell them apart.
            // **A display that cannot be read holds its last picture; it never
            // falls back to the generator.** The two are not interchangeable
            // sources: one is the machine and the other is a test pattern, and
            // a guest whose screen turned into moving colour bars would have
            // no way to tell that from the host having gone wrong.
            if let Some(desktop) = display.as_deref_mut() {
                let read = desktop.acquire();
                let dark = read.is_err();
                if dark != held {
                    held = dark;
                    // Once per transition. Per frame it is sixty lines a
                    // second saying the same thing.
                    match &read {
                        Err(error) => lowlat_common::log_warn!(
                            "stream: the display stopped, holding the last picture, {error}"
                        ),
                        Ok(_) => lowlat_common::log_info!("stream: the display came back"),
                    }
                }
                acquired_at = Some(lowlat_common::clock::Time::now());
            }
        }

        // **Only while the encoder holds something.** A pass with nothing in
        // flight has nothing to collect, and asking anyway is a driver round
        // trip for an answer that cannot have changed. `in_flight` is exactly
        // the set of submitted pictures: pushed on submit, popped as each one
        // comes back.
        //
        // **A stopped encoder is still caught**, because one that has stopped
        // answering is one whose submissions never come back, which leaves
        // this non-empty and keeps the poll running.
        let pending = !in_flight.is_empty();
        // Anything the hardware finished while this loop was elsewhere. Never
        // waits: a picture that is not ready costs a driver round trip and the
        // loop goes on to the frame clock.
        let collected = if pending {
            collect(
                shared,
                encoder,
                gate,
                active,
                guests,
                &mut in_flight,
                &mut stages,
                started,
                &mut refreshes,
            )
        } else {
            Collected {
                keyframe: false,
                failed: false,
                coded: 0,
                largest: 0,
            }
        };
        force_keyframe |= collected.keyframe;
        // **What the encoder spent on a settling picture**, which is what says
        // when to stop refining it.
        if let Some(settle) = settle.as_mut() {
            settle.took(
                collected.coded,
                collected.largest,
                now_ms,
                budget.applied_mbps() * 1_048_576.0,
                live.fps,
            );
        }
        // **A stopped encoder used to be a log line per pass, forever.** The
        // guests went on holding seats and receiving nothing, and the only
        // thing that eventually noticed was each peer's own liveness deadline.
        failures = if collected.failed { failures + 1 } else { 0 };
        if failures >= COLLECT_FAILURES {
            // **A device that went away is a rebuild, not a refusal.** An
            // encoder whose device was reset or lost its driver fails every
            // collect, and a stream built again on the device as it is now
            // carries on; read as a refusal, the failure would cost the
            // guests their preferences one by one on the way back.
            if display
                .as_deref()
                .is_some_and(|desktop| !desktop.attached())
            {
                return Exit::Rediscover("the device being captured went away");
            }
            lowlat_common::log_error!(
                "stream: encoder stopped answering after {failures} attempts, ending {} guest(s)",
                active.len()
            );
            return Exit::Failed(status::ENCODE_FAILED);
        }

        if let Some(began) = began {
            // The picture the acquire above submitted, now collected. **The
            // wait is the whole point of the split**: the device has had the
            // collect to finish the conversion, so this is normally already
            // done when it is asked.
            let convert_began = lowlat_common::clock::Time::now();
            let ready = match display.as_deref_mut() {
                Some(desktop) => match desktop.converted() {
                    Ok(Some(got)) => Some(got),
                    // **A display that could not be read holds its last
                    // picture, and holding it is not a change.** Calling a
                    // failed read new would send the same frame at the full
                    // rate for as long as the display is dark.
                    Ok(None) => Some(crate::display::Acquired {
                        at: began,
                        changed: false,
                        composed_before_ms: None,
                        keyframe: false,
                    }),
                    Err(error) => {
                        lowlat_common::log_warn!(
                            "stream: the conversion failed, holding the last picture, {error}"
                        );
                        Some(crate::display::Acquired {
                            at: began,
                            changed: false,
                            composed_before_ms: None,
                            keyframe: false,
                        })
                    }
                },
                None => None,
            };
            stages.convert.record(lowlat_common::clock::diff_ms(
                convert_began,
                lowlat_common::clock::Time::now(),
            ));
            // **Where the display says when it composed, the next deadline is
            // on its refresh** ([`Slots`]). A tick that took nothing new waits
            // again at once, so a composition is taken as it lands rather than
            // at a deadline an interval on. A display out of reach answers its
            // wait at once, so for it the clock's own deadline stands, which
            // is what paces asking for it again.
            if let Some(refresh_ms) = display.as_deref().and_then(Display::refresh_ms) {
                match ready.and_then(|got| got.composed_before_ms.map(|before| (got.at, before))) {
                    Some((at, before_ms)) => {
                        let composed_ms = lowlat_common::clock::diff_ms(started, at) - before_ms;
                        next_frame_ms = slots.after_picture(composed_ms, interval_ms, refresh_ms);
                    }
                    None if !held => next_frame_ms = lowlat_common::clock::elapsed_ms(started),
                    None => {}
                }
            }
            // **Where the picture stops and the pointer starts.** The two
            // were one figure and the pointer is not the small half of it.
            let picture_at = lowlat_common::clock::Time::now();
            // **The pointer, on its own cadence and after the picture.** It
            // is read from the same device and the same thread as the frame,
            // which is what the state it reports is a property of; a thread
            // outside this one sees another seat or nothing at all.
            //
            // **Not while the display is dark.** A display that is not
            // scanning out has an empty pointer plane too, and reading that
            // as "an application took the pointer" would put every guest
            // into relative mode for the whole of a greeter that draws
            // through no plane at all. Nothing is known, so nothing is said,
            // and the last state stands.
            if now_ms - pointer_ms >= POINTER_MS && !held {
                pointer_ms = now_ms;
                publish_pointer(
                    shared,
                    display.as_deref_mut(),
                    config.width,
                    config.height,
                    &mut hotspots,
                    &mut presence,
                    now_ms,
                );
                // **Beside the pointer, and as it turns**: a guest converts
                // absolute motion on this as motion arrives, and the settled
                // message comes a window later.
                if let Some(desktop) = display.as_deref() {
                    shared
                        .relative
                        .store(u32::from(desktop.relative()), Ordering::Relaxed);
                }
            }

            // **A mode of the host's own display the system refused is asked
            // again** while the stream runs, which otherwise asks only as it
            // is built; one that takes is a resize, answered just below.
            if let Some(own) = own.as_deref_mut() {
                own.streaming();
            }
            // **Before anything is encoded from it.** A frame taken at the
            // new size and coded by an encoder built for the old one is the
            // picture in a corner of a stale frame, which is what a peer sees
            // until it is told otherwise.
            if display.as_deref_mut().is_some_and(Display::take_resize) {
                return Exit::Rediscover("the display changed its mode");
            }
            // **The host's own display is put at a new mode by a rebuild**,
            // whose preparation puts it before anything is built on it: a
            // size or a refresh asked of it, or a frame rate its refresh
            // follows. Compared only when a counter moved, so an unchanged
            // stream pays two loads a pass.
            let own_moved = shared.own_asked.load(Ordering::Acquire) != own_seen;
            if (own_moved || shared.asked_fps() != asked_seen)
                && display.as_deref().and_then(Display::selected) == Some(crate::display::VIRTUAL)
            {
                let wanted = own_refresh(shared.asked_fps(), shared.own_display());
                if own_moved || wanted != own_refresh_seen {
                    return Exit::Rediscover("the host's own display was asked for another mode");
                }
            }
            own_seen = shared.own_asked.load(Ordering::Acquire);
            asked_seen = shared.asked_fps();
            // **The same rebuild, for the same reason.** A picture from another
            // output is no more absorbable than one of another size: the
            // encoder and the conversion target are built around the one that
            // was there when they were made.
            if shared.output_asked.load(Ordering::Acquire) != asked_at && !holds_output {
                return Exit::Rediscover("a different output was asked for");
            }
            #[cfg(windows)]
            if shared.scope.moved() {
                return Exit::Rediscover("the application the guests are held to changed");
            }
            // **Applied without rebuilding, which is what separates these from
            // an output change**, all but a frame rate that moves the pace.
            // The bitrate re-bases the budget and reaches the encoder through
            // the reconfigure the rate loop already does. Read only when the
            // counter moved, so an unchanged stream pays one load a pass.
            if take_live_video(shared, &mut video_seen, &mut live) {
                interval_ms = 1000.0 / f64::from(live.fps.max(1));
                budget.reconfigure(
                    crate::rate::from_decimal_mbps(live.bitrate_mbps),
                    crate::rate::from_decimal_mbps(live.min_mbps),
                    controllers,
                );
                lowlat_common::log_info!(
                    "stream: live video change, fps={} bitrate={:.1} floor={:.1} full_fps={} \
                     quality={:?} cg_level={}",
                    live.fps,
                    live.bitrate_mbps,
                    live.min_mbps,
                    u8::from(live.full_fps),
                    live.quality,
                    live.cg_level
                );
                // **A pace the encoder does not run at is moved on it.** Its
                // rate control and its buffer share the rate out per picture
                // at the rate it runs at, so pictures paced slower each get the
                // share of a faster rate: under an encoder at 120, a stream
                // paced at 30 spends a quarter of the rate asked, and the
                // motion that needs it most smears.
                match move_pace(encoder, &mut config, live.fps) {
                    Ok(keyframe) => force_keyframe |= keyframe,
                    Err(exit) => return exit,
                }
                // **Every controller judges by the new level from its next
                // tick**, the guests' sessions counting at it from theirs.
                if live.cg_level != config.cg_level {
                    for controller in controllers.iter_mut() {
                        controller.set_level(live.cg_level);
                    }
                }
                // **What a guest admitted from here on is built at**, which
                // is otherwise the configuration this run started from.
                config.cg_level = live.cg_level;
                config.configured_mbps = live.bitrate_mbps;
                config.min_mbps = live.min_mbps;
                // **Asked of the encoder only when it differs**: an
                // application moving its bitrate sends the quality again as it
                // was, and a move can cost a keyframe.
                if live.quality != quality {
                    match encoder.set_quality(live.quality) {
                        Ok(Moved::Live) => {}
                        // The next picture goes out whatever the desktop is
                        // doing, so the keyframe lands now rather than at the
                        // next change on screen.
                        Ok(Moved::Refresh) => force_keyframe = true,
                        Ok(Moved::Rebuild) => return Exit::Requality,
                        Err(error) => {
                            lowlat_common::log_warn!(
                                "stream: the encoder refused the quality {:?} ({error}), \
                                 rebuilding at it",
                                live.quality
                            );
                            return Exit::Requality;
                        }
                    }
                    lowlat_common::log_info!(
                        "stream: quality {:?} -> {:?}, {}",
                        quality,
                        live.quality,
                        if force_keyframe {
                            "at a keyframe"
                        } else {
                            "live"
                        }
                    );
                    quality = live.quality;
                }
            }

            stages.pointer.record(lowlat_common::clock::diff_ms(
                picture_at,
                lowlat_common::clock::Time::now(),
            ));

            let synthetic = if display.is_none() {
                Some(source.acquire())
            } else {
                None
            };
            let captured_at = ready
                .map(|got| got.at)
                .or_else(|| synthetic.as_ref().map(|frame| frame.captured_at))
                .unwrap_or(began);
            // **The generator has no summary and its frames all differ**, so a
            // stream without a display is untouched by any of this.
            let changed = ready.is_none_or(|got| got.changed);
            // **A picture already sent that was read half written** is
            // followed by a keyframe: what went out cannot be taken back.
            force_keyframe |= ready.is_some_and(|got| got.keyframe);
            // **What the acquire cost, not when the picture is stamped.** A
            // display reports the moment it began, because that is when the
            // picture on screen was the one being taken and it is what the
            // latency a peer is told counts from; measuring the stage against
            // that stamp compares a clock reading with itself and reports
            // zero. The stage is the submission half only: the read, the
            // import and the conversion submit. The conversion's own wait is
            // the convert stage, recorded above, which is the figure that
            // used to hide in here.
            stages.acquire.record(lowlat_common::clock::diff_ms(
                began,
                acquired_at.unwrap_or_else(lowlat_common::clock::Time::now),
            ));

            // **The tick is the frame.** The controller counts its periods in
            // ticks, so this belongs here and not on the poll pass.
            tick_rate(
                shared,
                active,
                guests,
                controllers,
                &mut samples,
                &mut budget,
                encoder,
            );

            // **A peer that cannot decode is the only party that knows.** Its
            // decoder has failed on something the wire delivered intact, and
            // the only recovery is a picture with no history behind it.
            // Throttled like every other request, so a peer failing on every
            // frame cannot ask for one per frame.
            if refresh_asked(shared, active) {
                let asked_at = lowlat_common::clock::elapsed_ms(started);
                if gate.request_keyframe(asked_at) == Keyframe::Request {
                    force_keyframe = true;
                    refreshes.asked = refreshes.asked.saturating_add(1);
                }
            }

            // **A picture nobody needs is not submitted.** Everything below
            // this -- the encoder, the packetisation, the encryption, the wire
            // -- exists to carry a difference, and there is none.
            //
            // Three things override that, each a case where an identical
            // picture is still owed to somebody:
            //
            // - **a refresh is owed.** A guest that has fallen out of the
            //   reference chain, or one that just joined, needs a picture with
            //   no history behind it, and a screen that is not moving is
            //   exactly the case where it would otherwise wait forever.
            // - **the seats changed.** Someone arriving or leaving alters who
            //   the next frame is for, and an arrival has received nothing.
            // - **the heartbeat is due.** See `HEARTBEAT_MS`: it bounds how
            //   long any mistake in this reasoning can leave a screen frozen.
            // **The settle, not a timer.** A picture that changed re-arms the
            // burst; one that did not spends a frame of it. So the frames land
            // where the blur is -- just after the motion that drew the picture
            // -- and a desk nobody is touching stops costing anything once the
            // encoder has nothing left to spend on it ([`SETTLED_MS`]).
            let refining = refining(&mut settle, changed, now_ms, refine_hold_ms);
            let send = must_send(
                live.full_fps,
                changed,
                force_keyframe,
                moved,
                now_ms - forced_ms,
                refining,
            );
            if send {
                forced_ms = now_ms;
                refined = refined.saturating_add(u32::from(refining));
            } else {
                suppressed = suppressed.saturating_add(1);
                shared.suppressed.fetch_add(1, Ordering::Relaxed);
            }

            let submitted_at = lowlat_common::clock::Time::now();
            // Read before the submit, because a picture that goes in clears it.
            let refreshing = force_keyframe;
            // **Not an early return.** The wait at the foot of the loop is what
            // keeps this thread off the processor, and skipping it to skip a
            // frame would turn a suppressed stream into a spinning one.
            let queued = match (send, &synthetic, display.as_deref_mut()) {
                (false, _, _) => false,
                (true, Some(frame), _) => encoder.submit(frame, force_keyframe).is_ok(),
                (true, None, Some(desktop)) => match desktop.presented() {
                    Some(input) => encoder.submit_from_device(input, force_keyframe),
                    None => false,
                },
                (true, None, None) => false,
            };
            if queued {
                if refreshing {
                    refreshes.sent = refreshes.sent.saturating_add(1);
                }
                force_keyframe = false;
                if let Some(previous) = previous_submit {
                    stages
                        .interval
                        .record(lowlat_common::clock::diff_ms(previous, submitted_at));
                }
                previous_submit = Some(submitted_at);
                in_flight.push_back((captured_at, submitted_at));
            }
            // A refusal is the encoder holding as many pictures as it will:
            // back pressure rather than a fault, and the next frame goes in
            // once a collect has made room.

            // **Counted per frame considered, not per frame sent.** A
            // suppressed stream submits once a second, and a report that waited
            // for six hundred of those would arrive every ten minutes -- so the
            // one number that says whether suppression is working would be the
            // hardest to see.
            since_report += 1;
            {
                if since_report >= REPORT_FRAMES {
                    since_report = 0;
                    let report = stages.report();
                    shared.timing.publish(&report);
                    // **Where the time goes, not just how much of it there
                    // is.** The figure a peer is told is one number covering
                    // capture, conversion, submission and the wait for the
                    // hardware, and the four move for different reasons: a
                    // slower device, a larger picture, and a stage that
                    // blocks all read the same from outside.
                    lowlat_common::log_info!(
                        "stream: stages ms p50/p99 acquire={:.3}/{:.3} convert={:.3}/{:.3} \
                         pointer={:.3}/{:.3} encode={:.3}/{:.3} publish={:.3}/{:.3} \
                         interval={:.3}/{:.3}",
                        report.acquire.p50,
                        report.acquire.p99,
                        report.convert.p50,
                        report.convert.p99,
                        report.pointer.p50,
                        report.pointer.p99,
                        report.encode.p50,
                        report.encode.p99,
                        report.publish.p50,
                        report.publish.p99,
                        report.interval.p50,
                        report.interval.p99,
                    );
                    // **Separate from the stages line because it is a count
                    // over the window, not a distribution.** The stages are a
                    // rolling percentile and this resets, so a rate can be
                    // read off it directly.
                    lowlat_common::log_info!(
                        "stream: refresh over {} frames sent={} no_slot={} too_large={} \
                         no_room={} asked={} reinit={} starved={}",
                        REPORT_FRAMES,
                        refreshes.sent,
                        refreshes.no_slot,
                        refreshes.too_large,
                        refreshes.no_room,
                        refreshes.asked,
                        refreshes.reinit,
                        refreshes.starved,
                    );
                    // **Who the loop believes it is serving, beside what the
                    // seats say.** A guest that is connected and receiving
                    // nothing looks identical here to no guest at all: every
                    // counter above reads zero either way, because they count
                    // decisions made about guests and there is no line for a
                    // guest no decision was made about. The two numbers
                    // disagreeing is the fault itself.
                    let seated = occupied_seats(shared);
                    let waiting = guests.iter().filter(|guest| guest.is_skipping()).count();
                    if seated != active.len() {
                        lowlat_common::log_warn!(
                            "stream: {seated} seat(s) occupied but the loop is serving                              {}, so {} guest(s) are connected and being sent nothing",
                            active.len(),
                            seated.saturating_sub(active.len())
                        );
                    } else {
                        lowlat_common::log_info!(
                            "stream: serving {} guest(s), {waiting} waiting for a keyframe",
                            active.len()
                        );
                    }
                    // **The number that says whether any of this is working.**
                    // A static desktop should suppress nearly every frame and a
                    // moving one nearly none, so a figure that never moves in
                    // either direction is the interesting failure.
                    // **And what refining a still picture cost**, which on a
                    // slow path runs for seconds after each change.
                    lowlat_common::log_info!(
                        "stream: suppressed {suppressed} of {} frames since the last report, \
                         {refined} sent to refine a still picture",
                        REPORT_FRAMES
                    );
                    suppressed = 0;
                    refined = 0;
                    shared.refreshes.publish(&refreshes);
                    refreshes = Refreshes::default();
                }
            }
        }

        // The event that fired this tick is spent. The next one is armed at
        // the foot of the pass, once, so the arm is never doubled.
        if due {
            vblank_seen = false;
        }

        // **Arm after the tick, never before it.** The event fires on the
        // next vblank after the call, which is the one the next tick's
        // deadline will be waiting on. A refused arm leaves the timer as the
        // sole pacer, which is the behaviour a display with no events gets.
        if due
            && vblank_live
            && !vblank_armed
            && let Some(desktop) = display.as_deref_mut()
        {
            vblank_armed = desktop.arm_vblank().is_ok();
        }

        // Wait for the sooner of the next thing this loop owes anybody. **A
        // millisecond is the floor**, because anything shorter asked of the
        // scheduler is a busy wait with extra steps; the final approach to a
        // frame deadline is the one place an accurate landing is worth its
        // spin, and it happens once per frame rather than once per poll.
        //
        // **The poll cadence applies only while something is in flight.**
        // Without that this waits a millisecond at a time whatever is
        // happening, which on an untouched desktop is roughly seven hundred
        // wakeups a second to discover that nothing has changed.
        // **Asked again here, not reused from the top of the pass.** A picture
        // was very likely submitted since then, and it is the pass that submits
        // one which most needs to poll: taking the answer from before the
        // submit sleeps until the next frame instead, so every picture waits a
        // whole frame interval to be collected and the latency reported to a
        // peer grows by one.
        let waiting = !in_flight.is_empty();
        let now_ms = lowlat_common::clock::elapsed_ms(started);
        let mut until = next_frame_ms - now_ms;
        if !waiting {
            // The connector check is the only other thing owed on a pass, and
            // on a slow frame rate it can fall due first.
            until = until.min(attached_ms + ATTACHED_MS - now_ms);
        }
        // **The display's own present paces the tick.** With a passed
        // deadline and no vblank seen, poll the card for the event the arm
        // promised; when it arrives, the next pass ticks on the picture that
        // was just presented. The bound in the tick gate is the fallback, so
        // a poll that never fires cannot hold the stream.
        //
        // **A deadline that skips no refresh is not slept to** where the
        // display's wait is the composition itself: the wait is entered now,
        // once a picture in flight has been waited for as below, and returns
        // as the composition lands -- the moment the sleep and its spin
        // ended just before, for none of their cost (8.1 % of a core at 90,
        // measured). A deadline past a skipped refresh is still slept to,
        // since what waits before it is the skipped refresh's picture.
        let early = vblank_live
            && !slots.skipping()
            && !(waiting && until > POLL_MS * 2.0)
            && display
                .as_deref()
                .is_some_and(Display::waits_for_composition);
        if vblank_live
            && (now_ms >= next_frame_ms || early)
            && !vblank_seen
            && let Some(desktop) = display.as_deref_mut()
        {
            // **The wakeup is paid here rather than by the conversion.** The
            // device powers its compute block down after a few milliseconds
            // of idle, so a trivial submission lands a moment before the
            // next present is expected; the conversion that follows the
            // event then runs warm. A poke that arrives too late is a
            // wasted few microseconds and corrects itself on the next event.
            //
            // **A picture in flight is polled for whatever the poke's
            // schedule.** The wait waiting for the poke held a finished
            // picture uncollected for up to a refresh: every picture submitted
            // by a tick that found nothing new, once the tick began waiting
            // again at once ([`Slots`]).
            let timeout = if next_poke_ms.is_finite() && now_ms >= next_poke_ms {
                if let Err(error) = desktop.poke() {
                    lowlat_common::log_warn!("stream: the device poke failed, {error}");
                }
                next_poke_ms = f64::INFINITY;
                1
            } else if waiting {
                1
            } else if next_poke_ms.is_finite() {
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_precision_loss,
                    reason = "a poll timeout of at most a few milliseconds"
                )]
                {
                    ((next_poke_ms - now_ms).ceil() as i32).clamp(1, 20)
                }
            } else {
                20
            };
            // Entered early, the wait's bound still counts from the deadline.
            if now_ms < next_frame_ms {
                desktop.wait_early(next_frame_ms - now_ms);
            }
            if let Some(presented) = desktop.wait_present(timeout) {
                vblank_seen = presented;
                if vblank_seen {
                    vblank_armed = false;
                    // The event just fired; the next poke is scheduled one
                    // observed period on, a moment before the next one.
                    let at = lowlat_common::clock::elapsed_ms(started);
                    if let Some(previous) = vblank_at_ms {
                        next_poke_ms = at + (at - previous) - POKE_LEAD_MS;
                    }
                    vblank_at_ms = Some(at);
                }
            }
            continue;
        }
        if waiting && until > POLL_MS * 2.0 {
            // **On the picture itself where the encoder can say**, so the
            // collect lands as it finishes rather than on the poll after, and
            // never into the frame's final approach. Elsewhere, the polls.
            let limit = std::time::Duration::try_from_secs_f64((until - POLL_MS * 2.0) / 1000.0)
                .unwrap_or(COLLECT_WAIT);
            if !encoder.wait_finished(limit) {
                std::thread::sleep(COLLECT_WAIT);
            }
        } else if until > 0.0 {
            lowlat_common::clock::precise_sleep(std::time::Duration::from_secs_f64(until / 1000.0));
        }
    }
}

/// One pass of the controller over every guest, and the reconfigure it asks
/// for.
#[allow(
    clippy::too_many_arguments,
    reason = "one call site, lifted out of the loop for legibility alone"
)]
fn tick_rate<E: Encoder>(
    shared: &Shared,
    active: &[Active],
    guests: &mut [gate::Guest],
    controllers: &mut [Controller],
    samples: &mut Vec<Sample>,
    budget: &mut Budget,
    encoder: &mut E,
) {
    samples.clear();
    for entry in active {
        let Some(seat) = shared.seats.get(entry.seat) else {
            continue;
        };
        samples.push(Sample {
            window: seat.window.load(Ordering::Relaxed),
            stale: seat.stale.load(Ordering::Relaxed),
            measured_mbps: f64::from(f32::from_bits(seat.measured_bits.load(Ordering::Relaxed))),
        });
    }
    for ((guest, sample), entry) in guests.iter_mut().zip(samples.iter()).zip(active.iter()) {
        guest.set_outstanding(sample.window);
        // A frame the transport refused after the gate admitted it. The count
        // is taken rather than read, so one loss latches once.
        if let Some(seat) = shared.seats.get(entry.seat)
            && seat.missed.swap(0, Ordering::Relaxed) != 0
        {
            guest.mark_skipping();
        }
    }
    if let Some(rate_mbps) = budget.tick(controllers, samples) {
        let bps = crate::rate::to_encoder_bps(rate_mbps);
        // A live change. It reinitialises nothing and forces no refresh, which
        // is what keeps the stream unbroken across a reconfigure.
        let _ = encoder.reconfigure(bps);
        shared
            .applied_bits
            .store(decimal_f32(rate_mbps).to_bits(), Ordering::Relaxed);
    }
    // **What each guest may send, published where it is decided.** It is the
    // same for every seat by construction -- the budget divides by the room --
    // so it lives beside the stream's other per-pass figures rather than on a
    // seat.
    shared
        .allowed_bits
        .store(ceiling_step(budget).to_bits(), Ordering::Relaxed);
    // **Published after the tick, so the count includes this pass.** The
    // controllers are parallel to `active`, and each one belongs to the seat
    // at the same index.
    for ((entry, controller), sample) in active.iter().zip(controllers.iter()).zip(samples.iter()) {
        let Some(seat) = shared.seats.get(entry.seat) else {
            continue;
        };
        let total = controller.total_decreases();
        // **Each cut said with what it was cut from**: the peak the next cut
        // takes 0.7 of, and the throughput that peak follows, resends
        // included. The applied rate alone cannot tell a cut that reached
        // under a cap from one taken off a peak the resends lifted over it.
        // Only a count that rose is a cut: a seat taken by a new guest still
        // holds its last guest's count until this pass.
        if total > seat.cg_events.swap(total, Ordering::Relaxed) {
            lowlat_common::log_info!(
                "stream: rate cut on seat {}, the encoder at {:.2} Mbit/s, the peak {:.2}, \
                 sent {:.2}, window={} stale={}",
                entry.seat,
                decimal_f32(budget.applied_mbps()),
                decimal_f32(controller.peak_mbps()),
                decimal_f32(sample.measured_mbps),
                sample.window,
                sample.stale
            );
        }
    }
}

/// A control-path rate as the decimal megabits a report states.
#[allow(
    clippy::cast_possible_truncation,
    reason = "a rate in megabits, for a report; f32 range covers it"
)]
fn decimal_f32(rate_mib: f64) -> f32 {
    crate::rate::to_decimal_mbps(rate_mib) as f32
}

/// Take a live video change if one was asked for.
///
/// **Extracted so the decision can be tested without a display.** The loop it
/// belongs to needs a render node and does not run by default, and a check that
/// never runs proves nothing: pinning this counter so no change was ever seen
/// passed the entire suite, because the only test watching read the settings
/// back out of the cell rather than out of the loop.
///
/// Answers whether anything moved, so the caller recomputes only then.
fn take_live_video(shared: &Shared, seen: &mut u32, live: &mut LiveVideo) -> bool {
    let asked = shared.video_asked.load(Ordering::Acquire);
    if asked == *seen {
        return false;
    }
    *seen = asked;
    *live = live_video(shared);
    true
}

/// Move the encoder to `fps`, the pace the loop runs at, where the encoder
/// runs at another: whether the next picture has to be a keyframe for it, or
/// the exit that builds the stream again at it.
///
/// **On the running encoder where it moves**, a call of a tenth of a
/// millisecond on NVIDIA's, measured; a rebuild, where it cannot, takes the
/// capture down with the encoder -- a tenth of a second without pictures.
fn move_pace<E: Encoder>(encoder: &mut E, config: &mut Config, fps: u32) -> Result<bool, Exit> {
    if fps == config.fps {
        return Ok(false);
    }
    let keyframe = match encoder.set_fps(fps) {
        Ok(Moved::Live) => false,
        Ok(Moved::Refresh) => true,
        Ok(Moved::Rebuild) => return Err(Exit::Rediscover("the frame rate moved")),
        Err(error) => {
            lowlat_common::log_warn!(
                "stream: the encoder refused {fps} fps ({error}), rebuilding at it"
            );
            return Err(Exit::Rediscover("the frame rate moved"));
        }
    };
    lowlat_common::log_info!(
        "stream: frame rate {} -> {fps}, {}",
        config.fps,
        if keyframe { "at a keyframe" } else { "live" }
    );
    config.fps = fps;
    Ok(keyframe)
}

/// The live video as asked, its frame rate settled.
///
/// **Settled as a build settles it** (06 section 3): zero is the display's own
/// rate and any request is bounded by the refresh the last build settled at,
/// the pace written back under the same lock, so what reads back is what the
/// loop runs at. Taken raw, a zero paced the loop at one picture a second and a
/// request past the display was not bounded.
fn live_video(shared: &Shared) -> LiveVideo {
    let refresh_hz = shared.settled_refresh.load(Ordering::Relaxed);
    match shared.video.lock() {
        Ok(mut held) => {
            held.fps = paced(held.fps, refresh_hz);
            *held
        }
        Err(poisoned) => *poisoned.into_inner(),
    }
}

/// Put what a running stream was moved to into the configuration the next
/// build is made from: the quality, the congestion level, and the rate and
/// its floor.
///
/// **Everything a build makes from the rate is made from these** -- the
/// budget, every guest's controller, the encoder's opening rate and Intel's
/// buffer -- and the loop starts having seen every change made before it, so
/// nothing takes them again. Left at the configuration's, a rebuild for any
/// other reason (another output, a guest's codec, a display's mode) ran at
/// the rate the host started with while the stream reported the one asked
/// for, until the next change. The frame rate is not here: a build settles
/// it from what was asked ([`settle_pace`]).
fn adopt_live_video(shared: &Shared, config: &mut Config) {
    let live = shared
        .video
        .lock()
        .map_or_else(|held| *held.into_inner(), |held| *held);
    config.quality = live.quality;
    config.cg_level = live.cg_level;
    config.configured_mbps = live.bitrate_mbps;
    config.min_mbps = live.min_mbps;
}

/// Whether any guest has asked for the encoder to be reinitialized, clearing
/// the requests.
fn reconfigure_asked(shared: &Shared, active: &[Active]) -> bool {
    let mut asked = false;
    for entry in active {
        if let Some(seat) = shared.seats.get(entry.seat) {
            asked |= seat.reconfigure.swap(0, Ordering::AcqRel) != 0;
        }
    }
    asked
}

/// What every seated guest can decode, as the video flag bits.
///
/// **The intersection, not the last request.** One encode serves every seat
/// (docs/00-overview.md D11), so a capability only some of them declare is one
/// none of them can be sent: granting it would hand the others a stream their
/// decoders were not built for, and they report that as a decode failure
/// rather than as a mismatch. With a single seat the intersection is exactly
/// what that seat asked for, which is the ordinary case.
///
/// No seats is no capability, rather than every capability. An empty
/// intersection is vacuously everything, and acting on that would configure a
/// stream from nobody's declaration at all.
fn consensus(shared: &Shared, active: &[Active]) -> u32 {
    let mut flags: Option<u32> = None;
    for entry in active {
        if let Some(seat) = shared.seats.get(entry.seat) {
            let declared = seat.flags.load(Ordering::Relaxed);
            // **A seat that has declared nothing is not a vote.** A guest takes
            // its seat the moment it is streamable and its declaration reaches
            // the seat a pass later, so counting that gap as "can decode
            // nothing" drags the stream down to the base codec and back again.
            // Every declaration is recorded with the full-range bit put in
            // (the session's negotiation), so zero is only ever the gap.
            if declared == 0 {
                continue;
            }
            flags = Some(flags.map_or(declared, |all| all & declared));
        }
    }
    flags.unwrap_or(0)
}

/// Whether any guest has asked for a refresh, clearing the requests.
fn refresh_asked(shared: &Shared, active: &[Active]) -> bool {
    let mut asked = false;
    for entry in active {
        if let Some(seat) = shared.seats.get(entry.seat) {
            asked |= seat.refresh.swap(0, Ordering::Relaxed) != 0;
        }
    }
    asked
}

/// Promote the guests that have arrived and retire the ones that have gone.
///
/// Returns whether the guest count moved, because that is the event a
/// controller has to be told about rather than discovering on a tick.
fn admit_and_retire(
    shared: &Shared,
    arrivals: &mpsc::Receiver<Join>,
    config: &Config,
    active: &mut Vec<Active>,
    guests: &mut Vec<gate::Guest>,
    controllers: &mut Vec<Controller>,
    pending: &mut Vec<Join>,
) -> bool {
    let mut moved = false;

    // **Those received ahead of the build first**, then whoever arrived since.
    let arrived = pending
        .drain(..)
        .chain(core::iter::from_fn(|| arrivals.try_recv().ok()));
    for join in arrived {
        let Some(seat) = shared.seats.get(join.seat) else {
            continue;
        };
        // A guest that gave up between claiming and being admitted.
        if seat.state.load(Ordering::Acquire) != seat_state::CLAIMED {
            release(seat, shared);
            continue;
        }
        seat.state.store(seat_state::STREAMING, Ordering::Release);
        active.push(Active {
            seat: join.seat,
            wake: join.wake,
        });
        // **A fresh guest starts pending**, which is what produces its join
        // keyframe rather than a separate arrangement.
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a configured rate in megabits, only used to pick a ceiling step"
        )]
        guests.push(gate::Guest::joining(config.configured_mbps as f32));
        // In the control path's unit, which the configuration's figures are
        // not: the bounds are set again as the room is rebound, but the rate
        // a controller opens at is this floor.
        controllers.push(Controller::new(
            config.cg_level,
            crate::rate::from_decimal_mbps(config.min_mbps),
            crate::rate::from_decimal_mbps(config.configured_mbps),
        ));
        moved = true;
    }

    let mut at = 0;
    while at < active.len() {
        let Some(entry) = active.get(at) else { break };
        let Some(seat) = shared.seats.get(entry.seat) else {
            break;
        };
        if seat.state.load(Ordering::Acquire) != seat_state::LEAVING {
            at += 1;
            continue;
        }
        // Nothing is pushed here any more, so what is left is ours to release.
        // Every index dropped instead is a pool slot that never comes back.
        release(seat, shared);
        seat.state.store(seat_state::FREE, Ordering::Release);
        active.swap_remove(at);
        guests.swap_remove(at);
        controllers.swap_remove(at);
        moved = true;
    }

    moved
}

/// Empty a seat's ring, giving every queued frame back to the pool.
fn release(seat: &Seat, shared: &Shared) {
    // **Both rings, and the wake.** A slot left in either pool never comes
    // back, and a wake left standing points at a descriptor the departing
    // guest is about to close.
    while let Some(index) = seat.audio.pop() {
        drop(shared.audio.claim(index));
    }
    if let Ok(mut held) = seat.audio_wake.lock() {
        *held = None;
    }
    let pool = &shared.pool;
    while let Some(index) = seat.ring.pop() {
        drop(pool.claim(index));
    }
}

/// Refreshes over one report window, by what asked for them.
///
/// **A refresh costs a picture with no history behind it**, so a stream that
/// sends them often spends most of its rate on recovery rather than on
/// content, and nothing about the frame rate or the encode time says so. The
/// causes are separated because they call for different answers: a starved
/// pool is back pressure, a refused room test is a peer that cannot keep up,
/// and a reinitialization is neither.
///
/// **`sent` is not the sum of the rest.** Several causes landing in one frame
/// interval produce one refresh, and the throttle in [`gate`] refuses most of
/// what is asked for, so `sent` is what reached the wire and the others are
/// what wanted to.
#[derive(Debug, Clone, Copy, Default)]
struct Refreshes {
    /// Pictures submitted asking the encoder for one.
    sent: u32,
    /// Granted because every pool slot was still held.
    no_slot: u32,
    /// Granted because a coded frame did not fit the slot it was given.
    too_large: u32,
    /// Granted because the gate refused a guest room for the frame.
    no_room: u32,
    /// Granted because a peer could not decode what it was sent.
    asked: u32,
    /// Forced by a stream reinitialization. **Not throttled**, unlike every
    /// other row here, so it is the one that can run away.
    reinit: u32,
    /// Passes that found no pool slot, whether or not one was granted. The
    /// pressure behind `no_slot`, which the throttle otherwise hides.
    starved: u32,
}

impl Refreshes {
    /// **Order is the wire between [`RefreshCells`] and this**, so the two
    /// conversions are written together and a field added to one without the
    /// other does not compile.
    fn counts(&self) -> [u32; 7] {
        [
            self.sent,
            self.no_slot,
            self.too_large,
            self.no_room,
            self.asked,
            self.reinit,
            self.starved,
        ]
    }

    #[cfg(all(test, not(loom)))]
    fn from_counts(counts: [u32; 7]) -> Self {
        let [sent, no_slot, too_large, no_room, asked, reinit, starved] = counts;
        Self {
            sent,
            no_slot,
            too_large,
            no_room,
            asked,
            reinit,
            starved,
        }
    }
}

/// What one pass of collecting found.
#[derive(Debug, Clone, Copy)]
struct Collected {
    /// A guest is latched and wants a keyframe.
    keyframe: bool,
    /// The encoder refused to answer.
    ///
    /// **One of these is not a fault.** A device can refuse a single collect
    /// for reasons that clear on the next pass, so what says an encoder has
    /// stopped is a run of them, and the run is what the loop counts.
    failed: bool,
    /// What the pictures taken cost, in bytes, and the largest of them: what
    /// tells a settling picture that the encoder has stopped refining it
    /// ([`Settle`]).
    coded: usize,
    largest: usize,
}

/// Take whatever the encoder has finished, and deliver each picture.
///
/// Returns whether a keyframe was asked for. **Never waits.** A picture that
/// is not ready costs a driver round trip and the caller goes on to its frame
/// clock; waiting here is what would serialise the pipeline.
#[allow(
    clippy::too_many_arguments,
    reason = "one call site; a struct here would only rename the arguments"
)]
fn collect<E: Encoder>(
    shared: &Shared,
    encoder: &mut E,
    gate: &mut Gate,
    active: &[Active],
    guests: &mut [gate::Guest],
    in_flight: &mut std::collections::VecDeque<(
        lowlat_common::clock::Time,
        lowlat_common::clock::Time,
    )>,
    stages: &mut Stages,
    started: lowlat_common::clock::Time,
    refreshes: &mut Refreshes,
) -> Collected {
    let mut wanted = false;
    let (mut coded, mut largest) = (0usize, 0usize);
    loop {
        match encoder.poll() {
            Err(_) => {
                lowlat_common::log_error!("stream: collect failed");
                return Collected {
                    keyframe: wanted,
                    failed: true,
                    coded,
                    largest,
                };
            }
            Ok(Poll::Pending) => {
                return Collected {
                    keyframe: wanted,
                    failed: false,
                    coded,
                    largest,
                };
            }
            Ok(Poll::Ready {
                bitstream,
                keyframe,
            }) => {
                let len = bitstream.len();
                coded += len;
                largest = largest.max(len);
                let collected_at = lowlat_common::clock::Time::now();
                // The oldest picture in the encoder is the one that came back.
                let (captured_at, submitted_at) = in_flight
                    .pop_front()
                    .unwrap_or((collected_at, collected_at));
                stages
                    .encode
                    .record(lowlat_common::clock::diff_ms(submitted_at, collected_at));
                // Stamped against the capture, which is what every latency
                // figure in docs/05-host.md section 10 is measured from. A
                // stage that restamps it destroys the measurement rather than
                // merely losing it.
                let elapsed_us = lowlat_common::clock::diff_ms(captured_at, collected_at) * 1000.0;
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "clamped to the range before the conversion"
                )]
                shared.encode_us.store(
                    elapsed_us.clamp(0.0, f64::from(u32::MAX)) as u32,
                    Ordering::Relaxed,
                );

                let now_ms = lowlat_common::clock::elapsed_ms(started);
                let Some(mut writer) = shared.pool.acquire() else {
                    // Every slot is still held, so every guest is behind. The
                    // frame is dropped for all of them, and they are latched:
                    // a dropped frame breaks the reference chain whatever the
                    // reason for dropping it.
                    //
                    // **And the refresh is asked for here**, because the pass
                    // that would otherwise ask is the one that just failed to
                    // take a slot.
                    for guest in guests.iter_mut() {
                        guest.mark_skipping();
                    }
                    refreshes.starved = refreshes.starved.saturating_add(1);
                    if gate.request_keyframe(now_ms) == Keyframe::Request {
                        wanted = true;
                        refreshes.no_slot = refreshes.no_slot.saturating_add(1);
                    }
                    return Collected {
                        keyframe: wanted,
                        failed: false,
                        coded,
                        largest,
                    };
                };
                if !writer.fill(bitstream) {
                    // A sizing error rather than a transient one: the slot is
                    // as wide as a deliverable frame can be, so a frame past
                    // it is one no window could have carried either.
                    lowlat_common::log_error!(
                        "stream: coded frame exceeds the pool slot, bytes={len}"
                    );
                    for guest in guests.iter_mut() {
                        guest.mark_skipping();
                    }
                    if gate.request_keyframe(now_ms) == Keyframe::Request {
                        wanted = true;
                        refreshes.too_large = refreshes.too_large.saturating_add(1);
                    }
                    return Collected {
                        keyframe: wanted,
                        failed: false,
                        coded,
                        largest,
                    };
                }

                let mut picked = [0usize; MAX_SEATS];
                let mut count = 0usize;
                let request = gate.admit(fragments_for(len), keyframe, now_ms, guests, |index| {
                    if let Some(slot) = picked.get_mut(count) {
                        *slot = index;
                        count += 1;
                    }
                });
                if request == Keyframe::Request {
                    wanted = true;
                    refreshes.no_room = refreshes.no_room.saturating_add(1);
                }
                deliver(shared, active, &picked, count, guests, writer, keyframe);
                stages.publish.record(lowlat_common::clock::diff_ms(
                    collected_at,
                    lowlat_common::clock::Time::now(),
                ));
            }
        }
    }
}

fn deliver(
    shared: &Shared,
    active: &[Active],
    picked: &[usize; MAX_SEATS],
    count: usize,
    guests: &mut [gate::Guest],
    writer: pool::Writer<'_>,
    keyframe: bool,
) {
    // Something real to fill the array with, so the publish takes a slice of
    // references without an uninitialised element in it. Only the first `n`
    // are ever read.
    let Some(filler) = shared.seats.first() else {
        return;
    };
    let mut rings: [&Ring<u32, PUBLISH_DEPTH>; MAX_SEATS] = [&filler.ring; MAX_SEATS];
    let mut n = 0usize;
    for at in picked.get(..count).unwrap_or(&[]) {
        let Some(entry) = active.get(*at) else {
            continue;
        };
        let Some(seat) = shared.seats.get(entry.seat) else {
            continue;
        };
        if let Some(target) = rings.get_mut(n) {
            *target = &seat.ring;
            n += 1;
        }
    }

    let taken = writer.publish(u32::from(keyframe), rings.get(..n).unwrap_or(&[]));

    // **A ring that refused is a guest that missed a frame**, and a guest that
    // misses one frame must miss every frame until a keyframe. The pool gives
    // the hold back on its own, but only the gate can latch, so the shortfall
    // is acted on here rather than counted and forgotten.
    for at in 0..n {
        if taken & (1u32 << at) != 0 {
            continue;
        }
        if let Some(index) = picked.get(at)
            && let Some(guest) = guests.get_mut(*index)
        {
            guest.mark_skipping();
        }
    }

    for at in picked.get(..count).unwrap_or(&[]) {
        if let Some(entry) = active.get(*at) {
            let _ = entry.wake.notify();
        }
    }
}

/// Fragments one coded frame occupies, header and prefix included.
///
/// Exact rather than the `bytes / mtu` a peer uses, which rounds down and
/// accounts for no header. Being one fragment more conservative than the peer
/// is the safe direction for a room test.
fn fragments_for(len: usize) -> u32 {
    let body = lowlat_core::DEFAULT_DATAGRAM
        - lowlat_core::envelope::ENVELOPE_LEN
        - lowlat_core::packet::HEADER_LEN;
    let total =
        len + lowlat_core::video::VIDEO_HEADER_LEN + lowlat_core::message::LENGTH_PREFIX_LEN;
    u32::try_from(total.div_ceil(body)).unwrap_or(u32::MAX)
}

// The loop's own state is plain atomics, but the pool it publishes into is
// the model-checked one, and under the model those primitives may only be
// touched inside a model run. The pool's own loom test is where that
// obligation is met; these drive real threads and real time.
#[cfg(all(test, not(loom)))]
mod tests {

    /// **A live change reaches the loop, and only when one was asked for.**
    ///
    /// The loop that consumes this needs a render node and does not run by
    /// default, so the decision is tested here instead. It is not hypothetical:
    /// pinning the counter so no change was ever seen passed the whole suite,
    /// because the only test watching read the settings back out of the cell
    /// the setter had just written.
    #[test]
    fn a_live_video_change_is_taken_once_and_then_not_again() {
        let stream = Stream::start(Config {
            quality: lowlat_encode::Quality::default(),
            ten_bit: false,
            chroma_444: false,
            audio: None,
            convert: None,
            prefer_vulkan: false,
            audio_on: false,
            accept_microphone: false,
            audio_kbps: 128,
            allow_raw_audio: false,
            output: None,
            display: false,
            virtual_fallback: false,
            wake_display: false,
            hold_memory_clock: false,
            own_display: OwnDisplay::default(),
            width: 320,
            height: 240,
            fps: 60,
            cg_level: 1,
            full_fps: false,
            codec: Codec::H264,
            backend: Some(Backend::Open),
            configured_mbps: 10.0,
            min_mbps: 1.0,
            detail_rows: 0,
        });
        let shared = Arc::clone(&stream.shared);
        let mut seen = shared.video_asked.load(Ordering::Acquire);
        let mut live = stream.video();
        assert!(
            !take_live_video(&shared, &mut seen, &mut live),
            "a change was taken when none was asked for"
        );

        let wanted = LiveVideo {
            fps: 30,
            bitrate_mbps: 4.0,
            min_mbps: 2.0,
            full_fps: false,
            quality: lowlat_encode::Quality::Highest,
            cg_level: 2,
        };
        stream.set_video(wanted);
        assert!(
            take_live_video(&shared, &mut seen, &mut live),
            "a change was asked for and the loop would not have seen it"
        );
        assert_eq!(live, wanted);

        // And exactly once: a second pass over an unchanged counter must not
        // re-apply, or every frame would re-base the budget.
        assert!(!take_live_video(&shared, &mut seen, &mut live));
    }
    use super::*;

    /// An encoder that answers at once with a canned access unit.
    ///
    /// **The trait is what makes this possible**, and it is the second thing
    /// the trait buys after the two hardware backends: the loop under test is
    /// the same code that drives them, with the hardware's latency and its
    /// device removed.
    #[derive(Debug)]
    pub(super) struct Fake {
        unit: Vec<u8>,
        /// One entry per picture in flight, true where a refresh was asked
        /// for. **A fake that never answers a refresh request would hold every
        /// guest latched forever**, which looks exactly like the loop not
        /// running, so the answer is part of what makes the harness honest.
        queued: std::collections::VecDeque<bool>,
        /// Refresh requests seen, which is how the recovery path is observed
        /// from outside the gate.
        forced: Arc<AtomicU32>,
        /// Collects still to be refused, so a device that stops answering can
        /// be played back a chosen number of times.
        refuse: u32,
        /// Takes frames and produces none, which is how a second run of the
        /// loop can be made to change nothing it inherited.
        mute: bool,
        /// What a move of quality answers, and what the loop asked of it.
        moves: Arc<std::sync::Mutex<Moves>>,
    }

    /// The quality and frame-rate moves a [`Fake`] was asked for, what it
    /// answered both, and what came after.
    #[derive(Debug)]
    pub(super) struct Moves {
        pub(super) answer: Moved,
        pub(super) asked: Vec<lowlat_encode::Quality>,
        pub(super) rates: Vec<u32>,
        pub(super) submitted: u32,
        /// Whether the first picture after a move was asked to be a keyframe.
        pub(super) after: Option<bool>,
        pending: bool,
    }

    impl Default for Moves {
        fn default() -> Self {
            Self {
                answer: Moved::Live,
                asked: Vec::new(),
                rates: Vec::new(),
                submitted: 0,
                after: None,
                pending: false,
            }
        }
    }

    #[derive(Debug)]
    pub(super) struct Never;

    impl core::fmt::Display for Never {
        fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("never")
        }
    }

    impl core::error::Error for Never {}

    impl Encoder for Fake {
        type Error = Never;

        fn submit(
            &mut self,
            _frame: &lowlat_capture::Frame<'_>,
            force_keyframe: bool,
        ) -> Result<(), Never> {
            if force_keyframe {
                self.forced.fetch_add(1, Ordering::Relaxed);
            }
            if let Ok(mut moves) = self.moves.lock() {
                moves.submitted += 1;
                if core::mem::take(&mut moves.pending) {
                    moves.after = Some(force_keyframe);
                }
            }
            self.queued.push_back(force_keyframe);
            Ok(())
        }

        fn poll(&mut self) -> Result<Poll<'_>, Never> {
            if self.mute {
                return Ok(Poll::Pending);
            }
            if self.refuse > 0 {
                self.refuse -= 1;
                return Err(Never);
            }
            let Some(keyframe) = self.queued.pop_front() else {
                return Ok(Poll::Pending);
            };
            Ok(Poll::Ready {
                bitstream: &self.unit,
                keyframe,
            })
        }

        fn reconfigure(&mut self, _bitrate_bps: u32) -> Result<(), Never> {
            Ok(())
        }

        fn set_quality(&mut self, quality: lowlat_encode::Quality) -> Result<Moved, Never> {
            let mut moves = self.moves.lock().expect("the record");
            moves.asked.push(quality);
            moves.pending = true;
            Ok(moves.answer)
        }

        fn set_fps(&mut self, fps: u32) -> Result<Moved, Never> {
            let mut moves = self.moves.lock().expect("the record");
            moves.rates.push(fps);
            moves.pending = true;
            Ok(moves.answer)
        }
    }

    /// A stream with the loop running against the fake, small and fast.
    struct Harness {
        stream: Stream,
        forced: Arc<AtomicU32>,
    }

    impl Harness {
        fn start() -> Self {
            Self::with_pool(POOL_SLOTS)
        }

        /// A pool of a chosen size, which is how the two ways of losing a
        /// frame are told apart. At the real size a guest that consumes
        /// nothing fills its ring first; at one slot the pool runs out while
        /// that ring still has room, so each path can be reached on its own.
        fn with_pool(slots: usize) -> Self {
            let config = Config {
                ten_bit: false,
                chroma_444: false,
                audio: None,
                convert: None,
                prefer_vulkan: false,
                audio_on: false,
                accept_microphone: false,
                audio_kbps: 128,
                allow_raw_audio: false,
                output: None,
                display: false,
                virtual_fallback: false,
                wake_display: false,
                hold_memory_clock: false,
                own_display: OwnDisplay::default(),
                width: 320,
                height: 240,
                // The rate the cell holds, as a build leaves the two.
                fps: 60,
                codec: Codec::H264,
                quality: lowlat_encode::Quality::default(),
                backend: Some(Backend::Open),
                configured_mbps: 10.0,
                min_mbps: 1.0,
                detail_rows: 0,
                full_fps: false,
                cg_level: 1,
            };
            let shared = Arc::new(Shared {
                audio: crate::audio::pool(),
                held_sound: std::sync::Mutex::new(None),
                sound_demand: AtomicU32::new(0),
                sound_epoch: AtomicU32::new(0),
                sound: SoundCells::new(&test_config(Codec::H264)),
                sound_live: Arc::new(lowlat_audio::Wanted::default()),
                seats: core::array::from_fn(|_| Seat::new()),
                pool: Pool::new(slots, max_frame_bytes()),
                encode_us: AtomicU32::new(0),
                audio_encode_us: AtomicU32::new(0),
                allowed_bits: AtomicU32::new(0),
                applied_bits: AtomicU32::new(0),
                timing: TimingCells::default(),
                refreshes: RefreshCells::default(),
                suppressed: AtomicU32::new(0),
                picture: AtomicU32::new(0),
                place_rect: AtomicU64::new(0),
                place_desktop: AtomicU32::new(0),
                place_rotation: AtomicU8::new(0),
                relative: AtomicU32::new(0),
                commanded: AtomicU64::new(0),
                cursor: CursorCell::default(),
                stopping: AtomicU32::new(0),
                captured: AtomicU32::new(0),
                output_asked: AtomicU32::new(0),
                output_taken: AtomicU32::new(0),
                raise: None,
                video_asked: AtomicU32::new(0),
                video: std::sync::Mutex::new(LiveVideo::default()),
                asked_fps: AtomicU32::new(0),
                settled_refresh: AtomicU32::new(0),
                cg_level: AtomicU32::new(1),
                own_asked: AtomicU32::new(0),
                own_display: std::sync::Mutex::new(OwnDisplay::default()),
                #[cfg(windows)]
                scope: ScopeCell::default(),
                epoch: AtomicU32::new(0),
                colour: AtomicU32::new(0),
                ten_bit: AtomicU32::new(0),
                chroma_444: AtomicU32::new(0),
                refused: AtomicU32::new(0),
            });
            let (joins, arrivals) = mpsc::channel();
            let forced = Arc::new(AtomicU32::new(0));
            let owned = Arc::clone(&shared);
            let counter = Arc::clone(&forced);
            let thread = std::thread::Builder::new()
                .name("lowlat-stream-test".to_string())
                .spawn(move || {
                    let mut encoder = Fake {
                        unit: vec![0x41; 900],
                        queued: std::collections::VecDeque::new(),
                        forced: counter,
                        refuse: 0,
                        mute: false,
                        moves: Arc::default(),
                    };
                    let mut roster = Roster::default();
                    encode_loop(
                        &owned,
                        &arrivals,
                        config,
                        &mut roster,
                        &mut encoder,
                        None,
                        None,
                    );
                })
                .expect("thread");
            Self {
                stream: Stream {
                    shared,
                    joins: Some(joins),
                    outputs: None,
                    configured: std::sync::Mutex::new(None),
                    thread: Some(thread),
                },
                forced,
            }
        }

        fn seat(&self) -> SeatHold {
            let wake = lowlat_net::Wake::new().expect("wake");
            self.stream
                .seats()
                .take(
                    wake.handle().expect("handle"),
                    wake.handle().expect("a second handle"),
                    Declared::default(),
                )
                .expect("a free seat")
        }
    }

    /// A stream whose loop this thread drives, so a return can be observed.
    fn parked() -> (Arc<Shared>, Stream, mpsc::Receiver<Join>) {
        let shared = Arc::new(Shared {
            audio: crate::audio::pool(),
            sound: SoundCells::new(&test_config(Codec::H264)),
            held_sound: std::sync::Mutex::new(None),
            sound_demand: AtomicU32::new(0),
            sound_epoch: AtomicU32::new(0),
            sound_live: Arc::new(lowlat_audio::Wanted::default()),
            seats: core::array::from_fn(|_| Seat::new()),
            pool: Pool::new(POOL_SLOTS, max_frame_bytes()),
            encode_us: AtomicU32::new(0),
            audio_encode_us: AtomicU32::new(0),
            allowed_bits: AtomicU32::new(0),
            applied_bits: AtomicU32::new(0),
            timing: TimingCells::default(),
            refreshes: RefreshCells::default(),
            suppressed: AtomicU32::new(0),
            picture: AtomicU32::new(0),
            place_rect: AtomicU64::new(0),
            place_desktop: AtomicU32::new(0),
            place_rotation: AtomicU8::new(0),
            relative: AtomicU32::new(0),
            commanded: AtomicU64::new(0),
            cursor: CursorCell::default(),
            stopping: AtomicU32::new(0),
            captured: AtomicU32::new(0),
            output_asked: AtomicU32::new(0),
            output_taken: AtomicU32::new(0),
            raise: None,
            video_asked: AtomicU32::new(0),
            video: std::sync::Mutex::new(LiveVideo::default()),
            asked_fps: AtomicU32::new(0),
            settled_refresh: AtomicU32::new(0),
            cg_level: AtomicU32::new(1),
            own_asked: AtomicU32::new(0),
            own_display: std::sync::Mutex::new(OwnDisplay::default()),
            #[cfg(windows)]
            scope: ScopeCell::default(),
            epoch: AtomicU32::new(0),
            colour: AtomicU32::new(0),
            ten_bit: AtomicU32::new(0),
            chroma_444: AtomicU32::new(0),
            refused: AtomicU32::new(0),
        });
        let (joins, arrivals) = mpsc::channel();
        let stream = Stream {
            shared: Arc::clone(&shared),
            joins: Some(joins),
            outputs: None,
            configured: std::sync::Mutex::new(None),
            thread: None,
        };
        (shared, stream, arrivals)
    }

    /// **What a guest declared reaches the build before anything is built**,
    /// and only an arrival into an empty room is answered: the host's own
    /// display is put at an owner's size before the first picture, never
    /// resized for a guest joining a room already watching.
    #[test]
    fn a_declaration_travels_with_the_seat_to_the_build() {
        let (shared, stream, arrivals) = parked();
        let guest = Declared {
            owner: false,
            size: Some((1920, 1080)),
            limit: None,
        };
        let owner = Declared {
            owner: true,
            size: Some((3420, 2148)),
            limit: None,
        };
        let _guest = stream
            .seats()
            .take(wake_handle(), wake_handle(), guest)
            .expect("a free seat");
        let _owner = stream
            .seats()
            .take(wake_handle(), wake_handle(), owner)
            .expect("a free seat");
        let mut roster = Roster::default();
        assert_eq!(
            receive_joins(&shared, &arrivals, &mut roster),
            Some(owner),
            "an owner arriving with another guest did not size the display"
        );
        assert_eq!(
            roster.pending.len(),
            2,
            "the joins were not kept to be admitted"
        );

        // Admitted from the roster, not lost by being received early.
        let config = test_config(Codec::H264);
        let (mut active, mut guests, mut controllers) = (Vec::new(), Vec::new(), Vec::new());
        assert!(admit_and_retire(
            &shared,
            &arrivals,
            &config,
            &mut active,
            &mut guests,
            &mut controllers,
            &mut roster.pending,
        ));
        assert_eq!(
            active.len(),
            2,
            "a join received ahead of the build was never admitted"
        );
        assert!(roster.pending.is_empty());

        // **A room already watching answers nothing**, whoever arrives.
        roster.active = active;
        let _second = stream
            .seats()
            .take(wake_handle(), wake_handle(), owner)
            .expect("a second seat");
        assert_eq!(receive_joins(&shared, &arrivals, &mut roster), None);
        assert_eq!(roster.pending.len(), 1);
    }

    /// **The frame rate asked for outlives the pace a display allowed.** A
    /// rebuild settles again from what was asked; settled from the live figure
    /// instead, a guest that asked 144 of a display then at 120 would be held
    /// at 120 after the display came back faster.
    #[test]
    fn the_rate_asked_for_is_kept_apart_from_the_pace_settled() {
        let (shared, stream, _arrivals) = parked();
        stream.set_video(LiveVideo {
            fps: 144,
            ..LiveVideo::default()
        });
        assert_eq!(settle_pace(&shared, shared.asked_fps(), 120), 120);
        assert_eq!(stream.video().fps, 120, "the live figure is the pace");
        assert_eq!(
            shared.asked_fps(),
            144,
            "the request was overwritten by a pace"
        );
        assert_eq!(settle_pace(&shared, shared.asked_fps(), 144), 144);
    }

    /// **A request made while the stream runs is settled as a build settles
    /// one**: zero, the display's own rate, is the refresh the last build
    /// settled at, never a picture a second; a request past it is bounded;
    /// one under it stands; and the request itself is kept apart.
    #[test]
    fn a_rate_asked_while_running_is_settled_as_a_build_settles_it() {
        let (shared, stream, _arrivals) = parked();
        assert_eq!(settle_pace(&shared, shared.asked_fps(), 120), 120);
        let mut seen = shared.video_asked.load(Ordering::Acquire);
        let mut live = stream.video();
        for (asked, paced) in [(0, 120), (240, 120), (30, 30), (0, 120)] {
            stream.set_video(LiveVideo {
                fps: asked,
                ..stream.video()
            });
            assert!(take_live_video(&shared, &mut seen, &mut live));
            assert_eq!(live.fps, paced, "asked {asked}");
            assert_eq!(stream.video().fps, paced, "the read-back for {asked}");
            assert_eq!(stream.asked_fps(), asked, "the request kept for {asked}");
        }
        assert!(
            !take_live_video(&shared, &mut seen, &mut live),
            "taken twice"
        );
    }

    /// **A rebuild is made at what a running stream was moved to**, not at
    /// what the host started with. The rate and the floor were left out: a
    /// stream rebuilt for another output or a guest's codec ran at the
    /// start-up rate, under the start-up floor, while the read-back said the
    /// live ones. The congestion level is the third figure every guest's
    /// controller is built from.
    #[test]
    fn a_rebuild_is_made_at_what_the_stream_was_moved_to() {
        let (shared, stream, _arrivals) = parked();
        let mut config = test_config(Codec::H264);
        stream.set_video(LiveVideo {
            bitrate_mbps: 4.0,
            min_mbps: 2.0,
            quality: lowlat_encode::Quality::Highest,
            cg_level: 2,
            ..LiveVideo::default()
        });
        adopt_live_video(&shared, &mut config);
        assert_eq!(
            (
                config.configured_mbps,
                config.min_mbps,
                config.quality,
                config.cg_level
            ),
            (4.0, 2.0, lowlat_encode::Quality::Highest, 2),
            "the build was configured from the start, not from the stream"
        );
        assert_eq!(
            start_bps(&config),
            4_000_000,
            "the encoder opens at the start-up rate"
        );
    }

    /// **A guest's controller opens at the floor in the control path's
    /// unit.** The configuration speaks decimal megabits and the controller
    /// mebibits; handed the decimal figures, it opened at the floor's number
    /// read as mebibits, five percent above the floor, until its first climb
    /// snapped it down.
    #[test]
    fn a_guest_s_controller_opens_at_the_floor_in_mebibits() {
        let (shared, stream, arrivals) = parked();
        let _seat = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a free seat");
        let mut roster = Roster::default();
        receive_joins(&shared, &arrivals, &mut roster);
        let config = test_config(Codec::H264);
        let (mut active, mut guests, mut controllers) = (Vec::new(), Vec::new(), Vec::new());
        assert!(admit_and_retire(
            &shared,
            &arrivals,
            &config,
            &mut active,
            &mut guests,
            &mut controllers,
            &mut roster.pending,
        ));
        let floor = crate::rate::from_decimal_mbps(config.min_mbps);
        let opening = controllers.first().expect("a controller").rate_mbps();
        assert!(
            (opening - floor).abs() < 1e-9,
            "the controller opened at {opening} Mibit/s against a floor of {floor}"
        );
    }

    /// **The order preferences come off, and that it bottoms out.**
    ///
    /// A device that cannot serve the whole configuration is asked for less
    /// rather than refused, so this walk is what a guest ends up watching when
    /// its screen is on hardware that codes none of what it asked for. Depth
    /// goes first because it costs the most bytes for the least visible
    /// difference and the codec goes last because dropping it doubles the rate
    /// for the same picture; and it has to stop, or a build that fails at the
    /// baseline degrades for ever instead of reporting that nothing encodes.
    #[test]
    fn preferences_come_off_one_at_a_time_and_stop_at_the_baseline() {
        let mut config = Config {
            ten_bit: true,
            chroma_444: true,
            ..test_config(Codec::H265)
        };

        let (bit, dropped) = degrade(&mut config).expect("ten-bit colour comes off first");
        assert_eq!(bit, lowlat_core::init::FLAG_10BIT);
        assert_eq!(dropped.name, "ten-bit colour");
        assert!(!config.ten_bit);
        assert!(config.chroma_444, "more than one axis came off at once");
        assert_eq!(config.codec, Codec::H265);

        let (bit, dropped) = degrade(&mut config).expect("full chroma comes off second");
        assert_eq!(bit, lowlat_core::init::FLAG_COLOR444);
        assert_eq!(dropped.name, "full chroma");
        assert!(!config.chroma_444);
        assert_eq!(config.codec, Codec::H265);

        let (bit, dropped) = degrade(&mut config).expect("the codec comes off last");
        assert_eq!(bit, lowlat_core::init::FLAG_HEVC);
        assert_eq!(dropped.name, "the second codec");
        assert_eq!(config.codec, Codec::H264);

        assert!(
            degrade(&mut config).is_none(),
            "the baseline degraded further, so a failure there would never be reported"
        );
        assert_eq!(config.codec, Codec::H264);
        assert!(!config.ten_bit);
        assert!(!config.chroma_444);
    }

    fn test_config(codec: Codec) -> Config {
        Config {
            quality: lowlat_encode::Quality::default(),
            ten_bit: false,
            chroma_444: false,
            audio: None,
            convert: None,
            prefer_vulkan: false,
            audio_on: false,
            accept_microphone: false,
            audio_kbps: 128,
            allow_raw_audio: false,
            output: None,
            display: false,
            virtual_fallback: false,
            wake_display: false,
            hold_memory_clock: false,
            own_display: OwnDisplay::default(),
            width: 320,
            height: 240,
            // **The rate a parked stream's cell holds**, as a build leaves the
            // two: a loop whose live rate is not the one it was built at
            // rebuilds before its first picture.
            fps: 60,
            codec,
            backend: Some(Backend::Open),
            configured_mbps: 10.0,
            min_mbps: 1.0,
            detail_rows: 0,
            full_fps: false,
            cg_level: 1,
        }
    }

    fn fake_encoder() -> Fake {
        Fake {
            unit: vec![0x41; 900],
            queued: std::collections::VecDeque::new(),
            forced: Arc::new(AtomicU32::new(0)),
            refuse: 0,
            mute: false,
            moves: Arc::default(),
        }
    }

    /// **A count nothing publishes is a count nobody can read, and a healthy
    /// session cannot tell the two apart.** The controllers live on the loop's
    /// thread and the guest that reports telemetry does not, so the seat is
    /// the only path between them. Every live run so far read zero here
    /// because nothing congested -- which is exactly the state in which a
    /// publish that never happens looks correct.
    ///
    /// Both links in one test: the loop stores what the controller counted,
    /// and the handle a guest holds reads it back.
    #[test]
    fn congestion_events_reach_the_seat_a_guest_reads() {
        let (shared, stream, _joins) = parked();
        let wake = lowlat_net::Wake::new().expect("wake");
        let hold = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");
        let active = [seat_of(0)];
        let mut guests = std::vec![gate::Guest::joining(10.0)];
        let mut controllers = std::vec![Controller::new(1, 1.0, 10.0)];
        let mut samples = Vec::new();
        let mut budget = Budget::new(10.0, 1.0);
        let mut encoder = fake_encoder();

        assert_eq!(hold.cg_events(), 0, "nothing has been rate controlled yet");

        // Past the window floor and well over the stale ratio, which together
        // are what "chronically behind" means to the controller. A window
        // inside the floor is never congested however stale it is, so a test
        // that used one would pass on a controller that had stopped working.
        let seat = shared.seats.first().expect("a seat");
        seat.window.store(200, Ordering::Relaxed);
        seat.stale.store(100, Ordering::Relaxed);
        tick_rate(
            &shared,
            &active,
            &mut guests,
            &mut controllers,
            &mut samples,
            &mut budget,
            &mut encoder,
        );

        assert_eq!(
            controllers[0].total_decreases(),
            1,
            "the first congested tick did not cut"
        );
        assert_eq!(hold.cg_events(), 1, "the cut never reached the seat");

        // And a clean pass publishes the same total rather than clearing it:
        // what a guest reports is what congestion has cost it for the whole
        // session, not what it cost on the last frame.
        seat.stale.store(0, Ordering::Relaxed);
        tick_rate(
            &shared,
            &active,
            &mut guests,
            &mut controllers,
            &mut samples,
            &mut budget,
            &mut encoder,
        );
        assert_eq!(hold.cg_events(), 1, "a clean pass reset the count");
    }

    /// **The rate the encoder runs at reaches the seat a guest reads**, cut
    /// and climbing. The ceiling a guest already reports says nothing of a
    /// stream held under it, which is the one state a congestion run needs
    /// read; so the check is that the figure follows the encoder, not only
    /// that one was published.
    #[test]
    fn the_rate_the_encoder_runs_at_reaches_the_seat_a_guest_reads() {
        let (shared, stream, _joins) = parked();
        let wake = lowlat_net::Wake::new().expect("wake");
        let hold = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");
        let active = [seat_of(0)];
        let mut guests = std::vec![gate::Guest::joining(10.0)];
        let mut controllers = std::vec![Controller::new(1, 1.0, 10.0)];
        let mut samples = Vec::new();
        let mut budget = Budget::new(10.0, 1.0);
        let mut encoder = fake_encoder();
        let mut pass = |budget: &mut Budget, controllers: &mut [Controller]| {
            tick_rate(
                &shared,
                &active,
                &mut guests,
                controllers,
                &mut samples,
                budget,
                &mut encoder,
            );
        };
        let as_published = |budget: &Budget| crate::rate::to_decimal_mbps(budget.applied_mbps());

        assert!(hold.applied_mbps() == 0.0, "a rate before the loop ran");
        let seat = shared.seats.first().expect("a seat");
        seat.window.store(200, Ordering::Relaxed);
        seat.stale.store(100, Ordering::Relaxed);
        pass(&mut budget, &mut controllers);
        assert!(budget.applied_mbps() > 0.0, "the cut applied nothing");
        assert!(
            (hold.applied_mbps() - as_published(&budget)).abs() < 1e-3,
            "the seat reads {} where the encoder was handed {}",
            hold.applied_mbps(),
            as_published(&budget)
        );

        // Two increases on: the first snaps to the floor, the second climbs.
        let cut = budget.applied_mbps();
        seat.stale.store(0, Ordering::Relaxed);
        for _ in 0..2 * lowlat_core::congestion::INCREASE_PERIOD {
            pass(&mut budget, &mut controllers);
        }
        assert!(budget.applied_mbps() > cut, "nothing climbed");
        assert!(
            (hold.applied_mbps() - as_published(&budget)).abs() < 1e-3,
            "the seat kept {} after the encoder moved to {}",
            hold.applied_mbps(),
            as_published(&budget)
        );
    }

    fn seat_of(index: usize) -> Active {
        let wake = lowlat_net::Wake::new().expect("wake");
        Active {
            seat: index,
            wake: wake.handle().expect("handle"),
        }
    }

    /// **The intersection, and it has to be.** One encode serves every seat,
    /// so a capability only one of them declared is one none of them can be
    /// sent. Granting it would hand the others a stream their decoders were
    /// not built for, which they report as a decode failure rather than as a
    /// mismatch.
    /// **A read that did not look at the pixels is not evidence of a pointer.**
    /// The picture is read on a cadence and the reads between report the one
    /// already held; counting those as a pointer still being drawn resets the
    /// timer three times out of four, so it never expires and a game that hid
    /// the cursor never reaches the guest.
    #[test]
    fn only_a_read_that_looked_clears_the_wait() {
        let seen = PointerState {
            x: 10,
            y: 20,
            ..PointerState::default()
        };
        let mut presence = Presence::default();
        assert_eq!(
            presence.observe(
                Some(Seen {
                    state: seen,
                    looked: true
                }),
                0.0
            ),
            Some(seen)
        );

        // Nothing drawn, then the reads in between that did not look, then
        // nothing drawn again -- which is exactly the pattern a game that
        // hides the cursor produces, three ticks in four.
        let blind = Some(Seen {
            state: seen,
            looked: false,
        });
        assert_eq!(
            presence.observe(None, 100.0),
            None,
            "the wait did not start"
        );
        for at in [118.0, 136.0, 154.0] {
            assert_eq!(
                presence.observe(blind, at),
                None,
                "a read that did not look spoke for the pointer"
            );
        }
        assert_eq!(presence.observe(None, 172.0), None);
        for at in [190.0, 208.0, 226.0] {
            assert_eq!(presence.observe(blind, at), None);
        }

        let held = presence
            .observe(None, 100.0 + HIDDEN_AFTER_MS)
            .expect("the deadline never arrived");
        assert!(held.hidden, "the wait expired into the wrong answer");

        // And a read that did look, with a pointer in it, ends it at once.
        assert_eq!(
            presence.observe(
                Some(Seen {
                    state: seen,
                    looked: true
                }),
                999.0
            ),
            Some(seen)
        );
        assert!(!presence.waiting());
    }

    /// **The plane emptying is a noisy version of "an application took the
    /// pointer".** It is that when a game hides the cursor to aim, and it is
    /// not when a pointer grew past what the plane can carry or when a display
    /// mode has just changed. Both of those pass and an application holding
    /// the pointer does not, so the answer is held before it is believed --
    /// and released the moment the pointer is back, because the cost of being
    /// late on that edge is a guest that cannot see its own pointer.
    #[test]
    fn nothing_drawn_is_believed_only_after_it_persists() {
        // **Nothing drawn before anything ever was says nothing.** A stream
        // starting onto an idle desktop whose compositor is not using the
        // pointer plane would otherwise tell a guest its pointer had been
        // taken over before it had been shown one.
        let mut fresh = Presence::default();
        assert_eq!(fresh.dark(1000.0), None);
        assert_eq!(fresh.dark(1000.0 + HIDDEN_AFTER_MS * 10.0), None);

        let mut presence = Presence {
            dark_since: None,
            last: Some(PointerState {
                x: 10,
                y: 20,
                ..PointerState::default()
            }),
        };

        // A transient blank says nothing at all.
        assert_eq!(presence.dark(1000.0), None);
        assert_eq!(presence.dark(1000.0 + HIDDEN_AFTER_MS - 1.0), None);

        // Held, it is reported, and it carries the last position because the
        // plane that holds the position is the one that went away.
        let held = presence.dark(1000.0 + HIDDEN_AFTER_MS).expect("a report");
        assert!(held.hidden);
        assert_eq!((held.x, held.y), (10, 20));

        // And a pointer coming back clears it with no delay at all.
        presence.lit(PointerState {
            x: 30,
            y: 40,
            ..PointerState::default()
        });
        assert_eq!(presence.dark(2000.0), None, "the clock did not restart");
        assert_eq!(
            presence.dark(2000.0 + HIDDEN_AFTER_MS).map(|s| (s.x, s.y)),
            Some((30, 40)),
            "and it reports where the pointer was last seen"
        );
    }

    /// A request carries a name and says that it did.
    ///
    /// **The ordering between the two is not what this checks**, and it was
    /// written as though it were: the name is put on the channel before the
    /// counter moves, because the loop reads the counter and only then takes
    /// the name -- but a single-threaded test sees both after the fact whichever
    /// order they happened in, and this one passed with them reversed. The
    /// ordering lives on the implementation, where it can be read; what is
    /// checked here is that both halves happen at all, and that a caller which
    /// changed its mind is answered with its last word.
    #[test]
    fn a_request_carries_a_name_and_the_last_one_wins() {
        let shared = Arc::new(Shared {
            audio: crate::audio::pool(),
            sound: SoundCells::new(&test_config(Codec::H264)),
            held_sound: std::sync::Mutex::new(None),
            sound_demand: AtomicU32::new(0),
            sound_epoch: AtomicU32::new(0),
            sound_live: Arc::new(lowlat_audio::Wanted::default()),
            seats: core::array::from_fn(|_| Seat::new()),
            pool: Pool::new(2, 64),
            encode_us: AtomicU32::new(0),
            audio_encode_us: AtomicU32::new(0),
            allowed_bits: AtomicU32::new(0),
            applied_bits: AtomicU32::new(0),
            timing: TimingCells::default(),
            refreshes: RefreshCells::default(),
            suppressed: AtomicU32::new(0),
            picture: AtomicU32::new(0),
            place_rect: AtomicU64::new(0),
            place_desktop: AtomicU32::new(0),
            place_rotation: AtomicU8::new(0),
            relative: AtomicU32::new(0),
            commanded: AtomicU64::new(0),
            cursor: CursorCell::default(),
            stopping: AtomicU32::new(0),
            captured: AtomicU32::new(0),
            output_asked: AtomicU32::new(0),
            output_taken: AtomicU32::new(0),
            raise: None,
            video_asked: AtomicU32::new(0),
            video: std::sync::Mutex::new(LiveVideo::default()),
            asked_fps: AtomicU32::new(0),
            settled_refresh: AtomicU32::new(0),
            cg_level: AtomicU32::new(1),
            own_asked: AtomicU32::new(0),
            own_display: std::sync::Mutex::new(OwnDisplay::default()),
            #[cfg(windows)]
            scope: ScopeCell::default(),
            epoch: AtomicU32::new(0),
            colour: AtomicU32::new(0),
            ten_bit: AtomicU32::new(0),
            chroma_444: AtomicU32::new(0),
            refused: AtomicU32::new(0),
        });
        let (outputs, asked) = mpsc::channel();
        let stream = Stream {
            shared: Arc::clone(&shared),
            joins: None,
            outputs: Some(outputs),
            configured: std::sync::Mutex::new(None),
            thread: None,
        };

        assert_eq!(shared.output_asked.load(Ordering::Acquire), 0);
        stream.select_output(Some("card0:DP-2".to_string()));
        assert_eq!(
            asked.try_recv().expect("the name never arrived"),
            Some("card0:DP-2".to_string()),
            "the counter moved without a name behind it"
        );
        assert_eq!(shared.output_asked.load(Ordering::Acquire), 1);
        assert_eq!(
            requested(&asked),
            None,
            "a drained channel asks for nothing"
        );

        // **Asking twice is one rebuild's worth of work, not two.** A caller
        // that changed its mind gets what it asked for second, and the output
        // it was briefly pointed at is never captured.
        stream.select_output(None);
        stream.select_output(Some("card1:HDMI-A-1".to_string()));
        assert_eq!(
            requested(&asked),
            Some(Some("card1:HDMI-A-1".to_string())),
            "a superseded request was rebuilt onto"
        );
        assert_eq!(shared.output_asked.load(Ordering::Acquire), 3);
    }

    /// **An output asked for while the encoder is being built is the next one
    /// built.** The pass that builds drains the channel first, and a build
    /// takes long enough for an ask to land inside it -- one did, live, and the
    /// stream stayed on the output its guest had asked to leave, the name
    /// unread in the channel until something else rebuilt.
    #[test]
    fn an_output_asked_during_a_build_is_rebuilt_onto() {
        let (shared, mut stream, arrivals) = parked();
        let (outputs, asked) = mpsc::channel();
        stream.outputs = Some(outputs);
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");

        // The pass's drain, then the ask, landing as the build runs.
        let mut config = test_config(Codec::H264);
        take_output(&shared, &asked, &mut config, &mut None);
        stream.select_output(Some("card1:HDMI-A-1".to_string()));

        // A loop that never notices runs until the watcher stops it.
        let done = Arc::new(AtomicU32::new(0));
        let returned = Arc::clone(&done);
        let watchdog = watcher(&shared, move |_| returned.load(Ordering::Acquire) != 0);
        let exit = encode_loop(
            &shared,
            &arrivals,
            config,
            &mut Roster::default(),
            &mut fake_encoder(),
            None,
            None,
        );
        done.store(1, Ordering::Release);
        watchdog.join().expect("watchdog");
        assert_eq!(
            exit,
            Exit::Rediscover("a different output was asked for"),
            "an output asked during the build was never noticed"
        );
        assert_eq!(
            requested(&asked),
            Some(Some("card1:HDMI-A-1".to_string())),
            "the name was not left for the next pass to take"
        );
        drop(held);
    }

    /// **A quality is asked of the encoder once per change, and its answer is
    /// kept.** Asked while the loop runs and then set again as it stands, as
    /// an application changing its bitrate does: one ask. A live move sends
    /// the next picture as it would have gone, a move at a keyframe sends it
    /// as one, and a move the encoder cannot make ends the run to be rebuilt
    /// at the new setting.
    #[test]
    fn a_quality_is_asked_of_the_encoder_once_and_its_answer_kept() {
        for answer in [Moved::Live, Moved::Refresh, Moved::Rebuild] {
            let (shared, stream, arrivals) = parked();
            let held = stream
                .seats()
                .take(wake_handle(), wake_handle(), Declared::default())
                .expect("a seat");
            let mut encoder = fake_encoder();
            let moves = Arc::clone(&encoder.moves);
            moves.lock().expect("the record").answer = answer;

            // The change made from outside while the loop runs, as the seam
            // makes it: the cell, then the count.
            fn ask(shared: &Shared) {
                if let Ok(mut live) = shared.video.lock() {
                    live.quality = lowlat_encode::Quality::Highest;
                }
                shared.video_asked.fetch_add(1, Ordering::Release);
            }
            let watched = Arc::clone(&moves);
            let (mut step, mut seen) = (0, 0);
            let watchdog = watcher(&shared, move |shared| {
                let (submitted, asked) = {
                    let record = watched.lock().expect("the record");
                    (record.submitted, record.asked.len())
                };
                match step {
                    // Past the seat's own keyframe, so the one after the move
                    // is the move's.
                    0 if submitted >= 5 => {
                        ask(shared);
                        step = 1;
                    }
                    // The run ended on the first ask.
                    1 if asked > 0 && answer == Moved::Rebuild => return true,
                    // Asked: the same setting again, which is no change.
                    1 if asked > 0 => {
                        ask(shared);
                        seen = submitted;
                        step = 2;
                    }
                    // Long enough after for a second ask to have come.
                    2 if submitted >= seen + 5 => return true,
                    _ => {}
                }
                false
            });
            let exit = encode_loop(
                &shared,
                &arrivals,
                test_config(Codec::H264),
                &mut Roster::default(),
                &mut encoder,
                None,
                None,
            );
            assert!(
                watchdog.join().expect("watchdog"),
                "{answer:?}: the change never landed"
            );
            let record = moves.lock().expect("the record");
            assert_eq!(
                record.asked,
                [lowlat_encode::Quality::Highest],
                "{answer:?}: asked once per change"
            );
            match answer {
                Moved::Live => {
                    assert_eq!(exit, Exit::Stopped);
                    assert_eq!(record.after, Some(false), "a live move sent a refresh");
                }
                Moved::Refresh => {
                    assert_eq!(exit, Exit::Stopped);
                    assert_eq!(
                        record.after,
                        Some(true),
                        "the move's keyframe was not asked"
                    );
                }
                Moved::Rebuild => {
                    assert_eq!(exit, Exit::Requality, "a move the encoder cannot make");
                    assert_eq!(record.after, None, "a picture went in after it");
                }
            }
            drop(held);
        }
    }

    /// **A frame rate that moves the pace is moved on the encoder, and one
    /// that leaves the pace where it was asks nothing of it**, asked while the
    /// run goes or while it was being built; an encoder that cannot move is
    /// built again at it. The encoder shares the rate out per picture at the
    /// rate it runs at, so a pace moved under it spends another rate's share
    /// on every picture. On a 60 Hz display built at 60, the same rate again,
    /// one past the display and the display's own all settle at the pace
    /// built; 30 does not.
    #[test]
    fn a_frame_rate_that_moves_the_pace_is_moved_on_the_encoder() {
        // What is asked, whether before the run, and what the encoder answers.
        for (asked, early, answer) in [
            (60, false, Moved::Live),
            (240, false, Moved::Live),
            (0, false, Moved::Live),
            (30, false, Moved::Live),
            (30, false, Moved::Refresh),
            (30, false, Moved::Rebuild),
            (0, true, Moved::Live),
            (30, true, Moved::Live),
            (30, true, Moved::Rebuild),
        ] {
            let (shared, stream, arrivals) = parked();
            // The display the run was built on, as its build leaves it.
            shared.settled_refresh.store(60, Ordering::Relaxed);
            let held = stream
                .seats()
                .take(wake_handle(), wake_handle(), Declared::default())
                .expect("a seat");
            let mut encoder = fake_encoder();
            let moves = Arc::clone(&encoder.moves);
            moves.lock().expect("the record").answer = answer;
            let watched = Arc::clone(&moves);
            // As the seam asks it.
            let ask = move |stream: &Stream| {
                stream.set_video(LiveVideo {
                    fps: asked,
                    ..stream.video()
                });
            };
            if early {
                ask(&stream);
            }
            let done = Arc::new(AtomicU32::new(0));
            let returned = Arc::clone(&done);
            let (mut step, mut seen) = (0, 0);
            let watchdog = watcher(&shared, move |_| {
                let submitted = watched.lock().expect("the record").submitted;
                match step {
                    // Past the seat's own keyframe, so the one after the move
                    // is the move's.
                    0 if early || submitted >= 5 => {
                        if !early {
                            ask(&stream);
                        }
                        seen = submitted;
                        step = 1;
                    }
                    // Ended, or long enough after for it to have.
                    1 if returned.load(Ordering::Acquire) != 0 || submitted >= seen + 5 => {
                        return true;
                    }
                    _ => {}
                }
                false
            });
            let exit = encode_loop(
                &shared,
                &arrivals,
                test_config(Codec::H264),
                &mut Roster::default(),
                &mut encoder,
                None,
                None,
            );
            done.store(1, Ordering::Release);
            let case = format!("{asked} (early {early}, {answer:?})");
            assert!(
                watchdog.join().expect("watchdog"),
                "{case}: the change never landed"
            );
            let moved = paced(asked, 60) != 60;
            let record = moves.lock().expect("the record");
            let rates: &[u32] = if moved { &[30] } else { &[] };
            assert_eq!(record.rates, rates, "{case}: asked of the encoder");
            assert_eq!(
                exit,
                if moved && answer == Moved::Rebuild {
                    Exit::Rediscover("the frame rate moved")
                } else {
                    Exit::Stopped
                },
                "{case}"
            );
            // **A keyframe where the move costs one, and only there.**
            if moved && !early && answer != Moved::Rebuild {
                assert_eq!(
                    record.after,
                    Some(answer == Moved::Refresh),
                    "{case}: the picture after the move"
                );
            }
            drop(record);
            drop(held);
        }
    }

    /// **A level moved while a stream runs reaches every controller, and the
    /// guest who sits down after it.** A controller left at the old level
    /// judges the new count by the old ratio, and one built from the
    /// configuration the run started from keeps the old level for as long as
    /// its guest stays.
    #[test]
    fn a_level_moved_while_it_streams_reaches_every_controller() {
        let (shared, stream, arrivals) = parked();
        let first = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let mut encoder = fake_encoder();
        let moves = Arc::clone(&encoder.moves);
        let seats = stream.seats();
        // Kept past the loop, so the second guest is still seated when the
        // controllers are read.
        let second: Arc<std::sync::Mutex<Option<SeatHold>>> = Arc::default();
        let seated = Arc::clone(&second);
        let (mut step, mut seen) = (0, 0);
        let watchdog = watcher(&shared, move |shared| {
            let submitted = moves.lock().expect("the record").submitted;
            match step {
                // The change made from outside, as the seam makes it.
                0 if submitted >= 5 => {
                    if let Ok(mut live) = shared.video.lock() {
                        live.cg_level = 0;
                    }
                    shared.cg_level.store(0, Ordering::Relaxed);
                    shared.video_asked.fetch_add(1, Ordering::Release);
                    seen = submitted;
                    step = 1;
                }
                1 if submitted >= seen + 5 => {
                    *seated.lock().expect("the seat") =
                        seats.take(wake_handle(), wake_handle(), Declared::default());
                    seen = submitted;
                    step = 2;
                }
                2 if submitted >= seen + 5 => return true,
                _ => {}
            }
            false
        });
        let mut roster = Roster::default();
        let exit = encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H264),
            &mut roster,
            &mut encoder,
            None,
            None,
        );
        assert!(
            watchdog.join().expect("watchdog"),
            "the change never landed"
        );
        assert_eq!(exit, Exit::Stopped);
        assert_eq!(
            roster.controllers.len(),
            2,
            "the second guest was never admitted"
        );
        // Level 0 declares on one stale fragment past the window floor; the
        // level the run started at does not.
        let floor = lowlat_core::congestion::WINDOW_FLOOR;
        for (at, controller) in roster.controllers.iter().enumerate() {
            assert!(
                controller.is_congested(floor + 1, 1),
                "controller {at} judges at the level the run started at"
            );
        }
        assert_eq!(
            stream.seats().cg_level(),
            0,
            "the guests read another level"
        );
        drop(second);
        drop(first);
    }

    /// **A configuration set again rebuilds nothing.** An application changing
    /// its bitrate sets the rest as it was -- or as it read it back, which names
    /// the output being captured where it asked for none -- and only another
    /// output, or another request of the host's own display, is a rebuild.
    #[test]
    fn a_configuration_set_again_rebuilds_nothing() {
        let shared = Arc::new(Shared {
            audio: crate::audio::pool(),
            sound: SoundCells::new(&test_config(Codec::H264)),
            held_sound: std::sync::Mutex::new(None),
            sound_demand: AtomicU32::new(0),
            sound_epoch: AtomicU32::new(0),
            sound_live: Arc::new(lowlat_audio::Wanted::default()),
            seats: core::array::from_fn(|_| Seat::new()),
            pool: Pool::new(2, 64),
            encode_us: AtomicU32::new(0),
            audio_encode_us: AtomicU32::new(0),
            allowed_bits: AtomicU32::new(0),
            applied_bits: AtomicU32::new(0),
            timing: TimingCells::default(),
            refreshes: RefreshCells::default(),
            suppressed: AtomicU32::new(0),
            picture: AtomicU32::new(0),
            place_rect: AtomicU64::new(0),
            place_desktop: AtomicU32::new(0),
            place_rotation: AtomicU8::new(0),
            relative: AtomicU32::new(0),
            commanded: AtomicU64::new(0),
            cursor: CursorCell::default(),
            stopping: AtomicU32::new(0),
            captured: AtomicU32::new(0),
            output_asked: AtomicU32::new(0),
            output_taken: AtomicU32::new(0),
            raise: None,
            video_asked: AtomicU32::new(0),
            video: std::sync::Mutex::new(LiveVideo::default()),
            asked_fps: AtomicU32::new(0),
            settled_refresh: AtomicU32::new(0),
            cg_level: AtomicU32::new(1),
            own_asked: AtomicU32::new(0),
            own_display: std::sync::Mutex::new(OwnDisplay::default()),
            #[cfg(windows)]
            scope: ScopeCell::default(),
            epoch: AtomicU32::new(0),
            colour: AtomicU32::new(0),
            ten_bit: AtomicU32::new(0),
            chroma_444: AtomicU32::new(0),
            refused: AtomicU32::new(0),
        });
        let (outputs, asked) = mpsc::channel();
        let stream = Stream {
            shared: Arc::clone(&shared),
            joins: None,
            outputs: Some(outputs),
            configured: std::sync::Mutex::new(None),
            thread: None,
        };
        let rebuilds = || {
            (
                shared.output_asked.load(Ordering::Acquire),
                shared.own_asked.load(Ordering::Acquire),
            )
        };
        let faster = LiveVideo {
            bitrate_mbps: 20.0,
            ..LiveVideo::default()
        };
        let sized = OwnDisplay {
            width: 2560,
            height: 1440,
            refresh_hz: 0,
        };

        stream.configure(LiveVideo::default(), OwnDisplay::default(), None);
        stream.configure(faster, OwnDisplay::default(), None);
        assert_eq!(
            rebuilds(),
            (0, 0),
            "a configuration changing only its bitrate asked for a rebuild"
        );
        assert_eq!(
            shared.video_asked.load(Ordering::Acquire),
            2,
            "a live change was not taken"
        );

        shared.publish_captured(Some("card0:DP-2"));
        stream.configure(
            faster,
            OwnDisplay::default(),
            Some("card0:DP-2".to_string()),
        );
        assert_eq!(
            rebuilds(),
            (0, 0),
            "the output being captured, as read back, asked for a rebuild"
        );

        stream.configure(faster, sized, Some("card1:HDMI-A-1".to_string()));
        assert_eq!(rebuilds(), (1, 1), "another output and size asked nothing");
        assert_eq!(requested(&asked), Some(Some("card1:HDMI-A-1".to_string())));
        stream.configure(faster, sized, Some("card1:HDMI-A-1".to_string()));
        assert_eq!(rebuilds(), (1, 1), "a request asked again was asked twice");

        // **Its last word wins**: the captured output named again while
        // another request is on its way is a request of its own.
        stream.configure(faster, sized, Some("card0:DP-2".to_string()));
        assert_eq!(
            rebuilds(),
            (2, 1),
            "a request still on its way was left to win over the last one"
        );
        // And whichever this host picks, asked after a name, is asked.
        stream.configure(faster, sized, None);
        assert_eq!(
            rebuilds(),
            (3, 1),
            "a return to the host's own pick asked nothing"
        );
    }

    /// **The hotspot comes from the one thing this host knows and no driver
    /// does: it put the pointer there itself.** A guest commands a position,
    /// the display draws the shape with its point on it, and the difference
    /// between the command and the drawn corner is the hotspot exactly.
    #[test]
    fn a_hotspot_is_the_difference_between_the_command_and_the_drawing() {
        let mut hotspots = Hotspots::new();
        let arrow = 0xAAAA_AAAA;
        let drawn = (100u16, 100u16, 21u16, 24u16);

        // A command nothing has settled behind yet teaches nothing.
        assert_eq!(hotspots.update(Some((1, 110, 108)), arrow, drawn), (0, 0));
        // The read after it is where the display has caught up.
        assert_eq!(hotspots.update(Some((1, 110, 108)), arrow, drawn), (10, 8));
        // And it is remembered for that shape without another command.
        assert_eq!(hotspots.update(None, arrow, drawn), (10, 8));
        // A shape nothing has been learned about is still zero, which is
        // wrong by a hotspot rather than wrong by an unknown.
        assert_eq!(hotspots.update(None, 0xBBBB_BBBB, drawn), (0, 0));
    }

    /// **A sample that does not land inside the shape it is meant to be in is
    /// refused.** That is the whole of the validation, and it is what keeps
    /// somebody at the desk moving the mouse from teaching a hotspot: a
    /// position that was not ours does not land inside its own picture except
    /// by coincidence.
    #[test]
    fn a_hotspot_outside_its_own_shape_is_refused() {
        let mut hotspots = Hotspots::new();
        let shape = 0xCCCC_CCCC;
        let drawn = (100u16, 100u16, 21u16, 24u16);

        // Past the right edge of the picture.
        hotspots.update(Some((1, 500, 108)), shape, drawn);
        assert_eq!(hotspots.update(Some((1, 500, 108)), shape, drawn), (0, 0));

        // Before its corner, which is a command from above or to the left of
        // where the pointer was drawn.
        let mut hotspots = Hotspots::new();
        hotspots.update(Some((1, 90, 108)), shape, drawn);
        assert_eq!(hotspots.update(Some((1, 90, 108)), shape, drawn), (0, 0));
    }

    /// The cache holds a handful of shapes and keeps learning past that, or a
    /// desktop that cycles more pointers than it holds would freeze on the
    /// first ones it saw.
    #[test]
    fn a_full_hotspot_cache_keeps_learning() {
        let mut hotspots = Hotspots::new();
        let drawn = (100u16, 100u16, 21u16, 24u16);
        let over = u32::try_from(HOTSPOTS).expect("a small cache") + 4;
        for shape in 0..over {
            let command = Some((u64::from(shape) + 1, 105, 104));
            hotspots.update(command, shape, drawn);
            assert_eq!(hotspots.update(command, shape, drawn), (5, 4), "at {shape}");
        }
    }

    /// **A pointer is judged against the picture, not against what the host
    /// was configured with.** A 2560x1440 display tested against 1920x1080
    /// drops every update from the right third and the bottom quarter of the
    /// screen, and the guest keeps whatever shape it last had while the screen
    /// shows another. It reads as a shape-detection fault because it depends
    /// on where the pointer is, which is why it survived a cursor that was
    /// otherwise working.
    #[test]
    fn a_pointer_is_judged_against_the_whole_picture() {
        assert_eq!(within(100, 100, 2560, 1440), Some((100, 100)));
        assert_eq!(
            within(2000, 1200, 2560, 1440),
            Some((2000, 1200)),
            "the part of a larger display that smaller bounds would drop"
        );
        assert_eq!(within(2000, 1200, 1920, 1080), None, "genuinely outside");

        // A pointer straddling an edge is outside, not wrapped to the far one.
        assert_eq!(within(-1, 5, 2560, 1440), None);
        assert_eq!(within(5, -1, 2560, 1440), None);
        assert_eq!(within(2560, 0, 2560, 1440), None, "one past the last pixel");
    }

    /// **The size a peer is told is the size its input comes back in.** A
    /// display decides its own, and a guest that described the stream with the
    /// configured numbers instead put every absolute position through the
    /// ratio between the two: measured live, a 2560x1440 display described as
    /// 1920x1080 reached the right edge of the screen three quarters of the
    /// way across the picture.
    #[test]
    fn the_settled_picture_size_reaches_a_guest_exactly() {
        let (shared, stream, _arrivals) = parked();
        let wake = lowlat_net::Wake::new().expect("wake");
        let seat = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");

        assert_eq!(seat.picture(), None, "a size nothing has settled on yet");
        shared.publish_picture(2560, 1440);
        assert_eq!(seat.picture(), Some((2560, 1440)));

        // The packing is two halves of one word, and a size that did not fit
        // would arrive as a different picture rather than as a refusal.
        shared.publish_picture(1920, 1080);
        assert_eq!(seat.picture(), Some((1920, 1080)));
    }

    /// **The turn travels with the placement and is flat without one.** A
    /// host with no session to ask is not told which way the display faces,
    /// and declaring the picture flat is the honest reading of nothing.
    #[test]
    fn the_sessions_turn_reaches_a_guest_with_the_placement() {
        use lowlat_core::video::Rotation;
        let (shared, stream, _arrivals) = parked();
        let wake = lowlat_net::Wake::new().expect("wake");
        let seat = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");

        assert_eq!(seat.rotation(), Rotation::None, "nothing placed is flat");
        let mut place = lowlat_capture::Placement {
            x: 2560,
            y: 0,
            width: 1440,
            height: 2560,
            desktop_width: 4000,
            desktop_height: 2560,
            rotation: Rotation::Deg90,
        };
        shared.publish_place(Some(place));
        assert_eq!(seat.rotation(), Rotation::Deg90);
        assert_eq!(seat.place().map(|placed| placed.width), Some(1440));

        place.rotation = Rotation::None;
        shared.publish_place(Some(place));
        assert_eq!(seat.rotation(), Rotation::None);

        shared.publish_place(None);
        assert_eq!(
            seat.rotation(),
            Rotation::None,
            "a placement withdrawn takes its turn"
        );
    }

    #[test]
    fn the_consensus_is_what_every_seat_can_decode() {
        const BASE: u32 = lowlat_core::init::FLAG_FULL_RANGE;
        const HEVC: u32 = lowlat_core::init::FLAG_FULL_RANGE | lowlat_core::init::FLAG_HEVC;

        let (shared, _stream, _arrivals) = parked();
        let active = [seat_of(0), seat_of(1)];

        shared.seats[0].flags.store(HEVC, Ordering::Relaxed);
        shared.seats[1].flags.store(BASE, Ordering::Relaxed);
        assert_eq!(
            consensus(&shared, &active),
            BASE,
            "one seat's capability was granted on behalf of both"
        );

        shared.seats[1].flags.store(HEVC, Ordering::Relaxed);
        assert_eq!(consensus(&shared, &active), HEVC, "agreement was not seen");

        // Vacuously everything is the wrong answer: it would configure a
        // stream from nobody's declaration at all.
        assert_eq!(consensus(&shared, &[]), 0, "no seats claimed everything");
    }

    /// **A seat that has not declared yet is not a vote against everything.**
    /// A guest takes its seat the moment it is streamable and its declaration
    /// reaches the seat a pass later; counting that gap as "can decode
    /// nothing" drags the stream to the base codec and straight back, which is
    /// two encoder rebuilds and two keyframes for nothing.
    #[test]
    fn a_seat_that_has_not_declared_does_not_vote() {
        const HEVC: u32 = lowlat_core::init::FLAG_FULL_RANGE | lowlat_core::init::FLAG_HEVC;

        let (shared, _stream, _arrivals) = parked();
        let active = [seat_of(0), seat_of(1)];

        shared.seats[0].flags.store(HEVC, Ordering::Relaxed);
        shared.seats[1].flags.store(0, Ordering::Relaxed);
        assert_eq!(
            consensus(&shared, &active),
            HEVC,
            "a seat mid-join was counted as decoding nothing"
        );

        // And once it does declare, it counts.
        shared.seats[1]
            .flags
            .store(lowlat_core::init::FLAG_FULL_RANGE, Ordering::Relaxed);
        assert_eq!(
            consensus(&shared, &active),
            lowlat_core::init::FLAG_FULL_RANGE
        );
    }

    /// **A seat already held follows the microphone answer as it changes.**
    /// The guest's loop reads it through its seat on every pass, so a host that
    /// changes its answer mid-session has to reach the seat taken before the
    /// change -- read here through that seat, not out of the cell the setter
    /// has just written.
    #[test]
    fn a_held_seat_follows_a_live_microphone_answer() {
        let (_shared, stream, _arrivals) = parked();
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let mut settings = stream.audio();
        for accept in [true, false, true] {
            settings.accept_microphone = accept;
            stream.set_audio(&settings);
            assert_eq!(
                held.accept_microphone(),
                accept,
                "the seat did not follow the host's answer"
            );
        }
    }

    /// A seat carries its occupant's declaration and not the last one's.
    #[test]
    fn a_claimed_seat_declares_nothing_until_its_guest_does() {
        let (shared, stream, _arrivals) = parked();
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        held.declare(lowlat_core::init::FLAG_FULL_RANGE | lowlat_core::init::FLAG_HEVC);
        held.request_reconfigure();
        drop(held);

        // The loop frees a leaving seat; do that part by hand.
        shared.seats[0]
            .state
            .store(seat_state::FREE, Ordering::Release);
        let next = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        assert_eq!(
            shared.seats[0].flags.load(Ordering::Relaxed),
            0,
            "the new guest inherited what the last one could decode"
        );
        assert_eq!(
            shared.seats[0].reconfigure.load(Ordering::Relaxed),
            0,
            "the new guest inherited a request it never made"
        );
        drop(next);
    }

    /// Watch for something the loop does, then stop the loop.
    ///
    /// **The stop is unconditional**, whether or not what was watched for
    /// happened. A watcher that only stops on success turns a failing
    /// assertion into a test that hangs, which reports less and costs more.
    fn watcher(
        shared: &Arc<Shared>,
        mut happened: impl FnMut(&Shared) -> bool + Send + 'static,
    ) -> std::thread::JoinHandle<bool> {
        let shared = Arc::clone(shared);
        std::thread::spawn(move || {
            let began = lowlat_common::clock::Time::now();
            let mut seen = false;
            while lowlat_common::clock::elapsed_ms(began) < 2000.0 {
                if happened(&shared) {
                    seen = true;
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            shared.stopping.store(1, Ordering::Release);
            seen
        })
    }

    fn wake_handle() -> WakeHandle {
        lowlat_net::Wake::new()
            .expect("wake")
            .handle()
            .expect("handle")
    }

    /// Promote a taken seat without running the loop, which is what admits one
    /// in a session.
    fn streaming(shared: &Shared, index: usize) {
        shared.seats[index]
            .state
            .store(seat_state::STREAMING, Ordering::Release);
    }

    /// **One packet, one slot, and only the guests that asked for that
    /// encoding.** A room holding both kinds of guest is the case that cannot
    /// be checked by watching one of them.
    #[test]
    fn sound_reaches_only_the_seats_that_asked_for_that_encoding() {
        let (shared, stream, _arrivals) = parked();
        let compressed = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let uncompressed = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        streaming(&shared, 0);
        streaming(&shared, 1);
        // The uncompressed form is a permission as well as a request.
        shared.set_sound(true, true, 128);
        compressed.declare_audio(false);
        uncompressed.declare_audio(true);
        assert_eq!(shared.audio_wanted(), (true, true));

        shared.publish_audio(false, b"compressed");
        let taken = compressed
            .next_audio()
            .expect("the compressed guest heard nothing");
        assert_eq!(taken.bytes(), b"compressed");
        drop(taken);
        assert!(
            uncompressed.next_audio().is_none(),
            "a guest was sent an encoding it did not ask for"
        );

        shared.publish_audio(true, b"uncompressed");
        let taken = uncompressed
            .next_audio()
            .expect("the uncompressed guest heard nothing");
        assert_eq!(taken.bytes(), b"uncompressed");
        drop(taken);
        assert!(compressed.next_audio().is_none());
    }

    /// **A guest asks and a host permits, and the header follows the host.** A
    /// peer that asked for the uncompressed form and was not granted it is sent
    /// the compressed one, and everything that produces, prices or labels a
    /// packet has to agree about which -- a guest sent one and told the other
    /// hears noise.
    #[test]
    fn a_guest_denied_the_uncompressed_form_is_sent_the_compressed_one() {
        let (shared, stream, _arrivals) = parked();
        let hold = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        streaming(&shared, 0);
        hold.declare_audio(true);

        shared.set_sound(true, false, 128);
        assert!(!hold.audio_raw(), "the permission was not consulted");
        assert_eq!(shared.audio_wanted(), (true, false));
        shared.publish_audio(false, b"compressed");
        assert!(hold.next_audio().is_some(), "nothing was sent");

        // Granted, the same guest gets what it asked for.
        shared.set_sound(true, true, 128);
        assert!(hold.audio_raw());
        assert_eq!(shared.audio_wanted(), (false, true));
        shared.publish_audio(true, b"uncompressed");
        let taken = hold.next_audio().expect("nothing was sent");
        assert_eq!(taken.bytes(), b"uncompressed");
    }

    /// **What sound costs follows the permission too**, or a host would price a
    /// guest at ten times what it is actually sending it.
    #[test]
    fn the_price_follows_what_is_actually_sent() {
        let (shared, stream, _arrivals) = parked();
        let hold = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        streaming(&shared, 0);
        hold.declare_audio(true);

        shared.set_sound(true, false, 128);
        let denied = shared.audio_mbps(128);
        shared.set_sound(true, true, 128);
        let granted = shared.audio_mbps(128);
        assert!(
            granted > denied * 5.0,
            "denied {denied} and granted {granted} were priced the same"
        );
    }

    /// **A room produces only what somebody is listening for**, which is what
    /// keeps the codec off a machine where every guest asked for the
    /// uncompressed form, and both off a machine with nobody in it.
    #[test]
    fn an_empty_room_wants_neither_encoding() {
        let (shared, stream, _arrivals) = parked();
        assert_eq!(shared.audio_wanted(), (false, false));
        let hold = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        // A seat that is claimed but not yet admitted is not listening either.
        assert_eq!(shared.audio_wanted(), (false, false));
        streaming(&shared, 0);
        shared.set_sound(true, true, 128);
        hold.declare_audio(false);
        assert_eq!(shared.audio_wanted(), (true, false));
        hold.declare_audio(true);
        assert_eq!(shared.audio_wanted(), (false, true));
    }

    /// **A room that empties gives the sound device back.**
    ///
    /// This is the one the live run caught: the device was taken by the loop
    /// that waits for a guest and given back by the same loop, which is never
    /// reached again while the encode loop is running -- so a host held a
    /// capture, and somebody's muted speakers, across three whole sessions.
    /// The decision now lives where the room's size is known, and it is
    /// recorded whether or not a device is configured, which is what lets this
    /// run without one.
    #[test]
    fn the_sound_device_is_given_back_when_the_room_empties() {
        let (shared, stream, arrivals) = parked();
        let hold = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        hold.declare(lowlat_core::init::FLAG_FULL_RANGE);
        shared.set_sound(true, false, 128);

        let mut roster = Roster::default();
        let config = test_config(Codec::H264);
        // One pass to seat the guest, stopped as soon as it is streaming.
        let ticker = watcher(&shared, |shared| {
            shared.sound_demand.load(Ordering::Acquire) != 0
        });
        encode_loop(
            &shared,
            &arrivals,
            config.clone(),
            &mut roster,
            &mut fake_encoder(),
            None,
            None,
        );
        assert!(
            ticker.join().expect("ticker"),
            "the room never wanted sound"
        );
        assert_eq!(shared.sound_demand.load(Ordering::Acquire), 1);
        let asked = shared.sound_epoch.load(Ordering::Acquire);
        shared.stopping.store(0, Ordering::Release);

        // The guest leaves. **Nothing else happens**: no rebuild, no arrival,
        // no error -- which is exactly the case that was missed.
        drop(hold);
        let ticker = watcher(&shared, |shared| {
            shared.sound_demand.load(Ordering::Acquire) == 0
        });
        encode_loop(
            &shared,
            &arrivals,
            config,
            &mut roster,
            &mut fake_encoder(),
            None,
            None,
        );
        assert!(
            ticker.join().expect("ticker"),
            "the device was still held with nobody listening"
        );
        assert!(
            shared.sound_epoch.load(Ordering::Acquire) > asked,
            "the decision never changed"
        );
    }

    /// **A capture that stops is taken again.** The test above is that the
    /// pass which knows the room's size is the only thing that can give a
    /// device back; this is its other half, one level down. A capture ends on
    /// its own thread when the sound server goes away and tells nobody, so a
    /// host that had opened one once held a thread that had already returned,
    /// with the room still saying somebody was listening.
    ///
    /// Off by default: it needs a sound server, and it reaches that server
    /// through a proxy it can cut, which is how a server going away is
    /// produced without disturbing the one the machine is using.
    #[test]
    #[ignore = "needs a sound server and socat"]
    fn a_capture_that_stops_is_taken_again() {
        let socket = std::env::temp_dir().join(format!("lowlat-sound-{}", std::process::id()));
        let mut proxy = spawn_proxy(&socket).expect("a proxy to the sound server");
        let (shared, _stream, _arrivals) = parked();
        shared.set_sound(true, false, 128);
        let mut config = test_config(Codec::H264);
        config.audio = Some(lowlat_audio::Config {
            server: Some(format!("unix:{}", socket.display())),
            wanted: Arc::new(lowlat_audio::Wanted::default()),
        });

        reconcile_sound(&shared, 1, &config);
        assert!(reading(&shared), "the device was never taken");

        // The server goes away under a running capture.
        proxy.cut();
        assert!(
            settles(&shared, false, 5_000.0),
            "the capture never noticed that it had ended"
        );

        // **And a later pass takes it again, with nothing else happening**: no
        // arrival, no departure, no rebuild, and nobody asking.
        proxy = spawn_proxy(&socket).expect("a proxy to the sound server");
        assert!(
            retaken(&shared, &config, 15_000.0),
            "the device was never taken again"
        );

        reconcile_sound(&shared, 0, &config);
        drop(proxy);
        let _ = std::fs::remove_file(&socket);
    }

    /// **Having a sound source and being switched on are two things.** They
    /// were one, and the one they were was the source: a host that arrived
    /// with sound off had no source built, so the setter could turn the
    /// setting on and nothing would ever take a device -- the single field of
    /// that configuration that was not live, in the one structure documented
    /// as having no settled half.
    #[test]
    fn a_source_is_not_the_same_as_being_switched_on() {
        let mut config = test_config(Codec::H264);
        config.audio = Some(lowlat_audio::Config::default());

        config.audio_on = false;
        assert_eq!(
            SoundCells::new(&config).on.load(Ordering::Relaxed),
            0,
            "a host that arrived switched off started reading"
        );
        config.audio_on = true;
        assert_eq!(SoundCells::new(&config).on.load(Ordering::Relaxed), 1);

        // And a host with no source at all cannot be switched on, which is
        // what the daemon's own flag asks for.
        config.audio = None;
        assert_eq!(
            SoundCells::new(&config).on.load(Ordering::Relaxed),
            0,
            "sound was on with nothing to read"
        );
    }

    /// The same rule end to end: **switched on after starting off really takes
    /// the device**, and switched off gives it back.
    #[test]
    #[ignore = "needs a sound server"]
    fn sound_switched_on_after_starting_off_takes_the_device() {
        let (shared, _stream, _arrivals) = parked();
        let mut config = test_config(Codec::H264);
        config.audio = Some(lowlat_audio::Config::default());
        config.audio_on = false;
        // What the boundary sets when a host starts.
        shared.set_sound(config.audio_on, false, 128);

        reconcile_sound(&shared, 1, &config);
        assert!(
            !reading(&shared),
            "sound was taken while it was switched off"
        );

        shared.set_sound(true, false, 128);
        reconcile_sound(&shared, 1, &config);
        assert!(
            reading(&shared),
            "sound was never taken after being switched on"
        );

        shared.set_sound(false, false, 128);
        reconcile_sound(&shared, 1, &config);
        assert!(!reading(&shared), "the device was not given back");
    }

    /// A proxy that is cut however the test leaves.
    ///
    /// **Including through a failed assertion**, which otherwise leaves a
    /// listener behind holding the harness's own output open: the test reports
    /// nothing until somebody kills it by hand.
    struct Proxy(std::process::Child);

    impl Proxy {
        fn cut(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    impl Drop for Proxy {
        fn drop(&mut self) {
            self.cut();
        }
    }

    /// Whether the host is reading the sound device right now.
    fn reading(shared: &Shared) -> bool {
        shared
            .held_sound
            .lock()
            .is_ok_and(|held| held.as_ref().is_some_and(crate::audio::Sound::alive))
    }

    /// Wait for the device to be held, or not held, without a pass of the loop.
    fn settles(shared: &Shared, want: bool, within_ms: f64) -> bool {
        let began = lowlat_common::clock::Time::now();
        while lowlat_common::clock::elapsed_ms(began) < within_ms {
            if reading(shared) == want {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        false
    }

    /// The same, running the pass that is allowed to take it again.
    fn retaken(shared: &Arc<Shared>, config: &Config, within_ms: f64) -> bool {
        let began = lowlat_common::clock::Time::now();
        while lowlat_common::clock::elapsed_ms(began) < within_ms {
            reconcile_sound(shared, 1, config);
            if reading(shared) {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        false
    }

    /// A path to the session's sound server that this test may cut.
    fn spawn_proxy(socket: &std::path::Path) -> Option<Proxy> {
        let runtime = std::env::var("XDG_RUNTIME_DIR").ok()?;
        let native = std::path::Path::new(&runtime).join("pulse").join("native");
        let _ = std::fs::remove_file(socket);
        // **One connection, served in this process.** A forking proxy leaves
        // the child holding the live connection when the listener is killed,
        // so the server would still be there after this test thought it had
        // taken it away.
        let child = std::process::Command::new("socat")
            .arg(format!("UNIX-LISTEN:{}", socket.display()))
            .arg(format!("UNIX-CONNECT:{}", native.display()))
            .spawn()
            .ok()?;
        // **The path exists before it is connectable and not before it is
        // bound**, so a connect that arrives first is refused rather than
        // queued.
        let began = lowlat_common::clock::Time::now();
        while !socket.exists() && lowlat_common::clock::elapsed_ms(began) < 2_000.0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        Some(Proxy(child))
    }

    /// **A guest behind on sound loses packets and the room does not.** The
    /// pool is shared, so a guest that stopped draining would otherwise hold
    /// every slot and silence everybody.
    #[test]
    fn a_guest_that_stops_listening_loses_packets_rather_than_the_room() {
        let (shared, stream, _arrivals) = parked();
        let behind = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let listening = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        streaming(&shared, 0);
        streaming(&shared, 1);
        shared.set_sound(true, true, 128);
        behind.declare_audio(false);
        listening.declare_audio(false);

        // Far more than either ring holds, with one guest never draining.
        for _ in 0..AUDIO_DEPTH * 4 {
            shared.publish_audio(false, b"packet");
            let taken = listening
                .next_audio()
                .expect("the listening guest fell behind");
            assert_eq!(taken.bytes(), b"packet");
        }
        let mut held = 0usize;
        while let Some(packet) = behind.next_audio() {
            assert_eq!(packet.bytes(), b"packet");
            held += 1;
        }
        assert_eq!(
            held, AUDIO_DEPTH,
            "the ring grew or lost more than it holds"
        );
    }

    /// **A rebuilt encoder arrives with its guests already seated**, and the
    /// budget that divides the stream between them does not: it is rebound
    /// when a guest joins or leaves, which a rebuild is not, so it starts
    /// again at a count of none and reads as undivided.
    ///
    /// **This is an invariant made explicit rather than a defect repaired.**
    /// Nothing downstream reads the count today: the controllers and the gate
    /// ceilings ride in the roster with their divided bounds intact, and the
    /// next join passes the real count anyway. It is written down because the
    /// loop currently depends on that accident, and a change to how a guest is
    /// admitted would end it silently.
    #[test]
    fn a_rebuilt_encoder_divides_the_stream_between_the_guests_it_inherited() {
        let (shared, stream, arrivals) = parked();
        let first = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let second = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        first.declare(lowlat_core::init::FLAG_FULL_RANGE);
        second.declare(lowlat_core::init::FLAG_FULL_RANGE);

        // One pass to admit both, which is the state a rebuild inherits.
        let mut roster = Roster::default();
        let ticker = watcher(&shared, |shared| {
            shared.seats[1].ring.pop().is_some() || shared.seats[0].ring.pop().is_some()
        });
        let config = test_config(Codec::H264);
        encode_loop(
            &shared,
            &arrivals,
            config.clone(),
            &mut roster,
            &mut fake_encoder(),
            None,
            None,
        );
        ticker.join().expect("ticker");
        assert_eq!(roster.active.len(), 2, "both guests did not seat");
        shared.stopping.store(0, Ordering::Release);

        // What entering the loop again with that roster has to do.
        let mut budget = Budget::new(config.configured_mbps, config.min_mbps);
        assert!(
            (budget.ceiling() - config.configured_mbps).abs() < f64::EPSILON,
            "a fresh budget starts undivided, which is the trap"
        );
        rebind(
            &mut budget,
            roster.active.len(),
            &mut roster.guests,
            &mut roster.controllers,
        );
        assert!(
            (budget.ceiling() - config.configured_mbps / 2.0).abs() < f64::EPSILON,
            "two guests were each handed the whole stream: {}",
            budget.ceiling()
        );
        drop(first);
        drop(second);
    }

    /// **The largest frame the session has produced is the session's, not the
    /// encoder's.** A latched guest is retested against it, so a rebuild that
    /// forgot it re-admits every guest it just latched against a mark of
    /// nothing: the keyframe they need does not fit, the grant is spent, and
    /// the spike is paid for a recovery that did not happen.
    #[test]
    fn a_rebuilt_encoder_keeps_the_largest_frame_the_session_has_seen() {
        let (shared, stream, arrivals) = parked();
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        held.declare(lowlat_core::init::FLAG_FULL_RANGE);

        let mut roster = Roster::default();
        let ticker = watcher(&shared, |shared| shared.seats[0].ring.pop().is_some());
        encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H264),
            &mut roster,
            &mut fake_encoder(),
            None,
            None,
        );
        assert!(ticker.join().expect("ticker"), "nothing was delivered");
        shared.stopping.store(0, Ordering::Release);

        let largest = roster.gate.largest();
        assert!(largest > 0, "the session never recorded a frame size");

        // **A second run that produces nothing at all**, so what the gate
        // holds afterwards is only what survived the rebuild. A run that
        // encoded would re-accumulate a mark and hide the loss.
        let mut mute = fake_encoder();
        mute.mute = true;
        let watchdog = watcher(&shared, |_| false);
        encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H265),
            &mut roster,
            &mut mute,
            None,
            None,
        );
        watchdog.join().expect("watchdog");
        assert_eq!(
            roster.gate.largest(),
            largest,
            "the largest frame the session had seen was rebuilt away with the encoder"
        );
        drop(held);
    }

    /// **The full-range bit is a preference, never refused.** Counting it as a
    /// capability this pipeline does not emit reported a refusal on every
    /// ordinary request for the second codec, which is what it did until a
    /// live run showed the line.
    #[test]
    fn the_full_range_bit_is_not_a_capability_that_can_be_refused() {
        for codec in [Codec::H264, Codec::H265] {
            assert_eq!(
                lowlat_core::init::FLAG_FULL_RANGE & not_emitted(codec),
                0,
                "the full-range bit is being read as a request on {codec:?}"
            );
            let ordinary = lowlat_core::init::FLAG_FULL_RANGE | lowlat_core::init::FLAG_HEVC;
            assert_eq!(
                ordinary & not_emitted(codec),
                0,
                "an ordinary request for the second codec reports something ungranted"
            );
        }
    }

    /// **Ten bits and full chroma are refused on one codec and granted on the
    /// other**, and that is the hardware rather than a policy: no encoder on
    /// any of the three interfaces offers a first-codec profile above eight
    /// bits, and one of them cannot describe one at all. Granting either
    /// there would leave a peer building a decoder for a stream nothing can
    /// produce. On the second codec, full chroma has a further gate -- the
    /// census over every selectable encoder -- which is not this function's
    /// to decide.
    #[test]
    fn depth_and_full_chroma_are_refused_on_the_codec_that_cannot_carry_them() {
        for flag in [
            lowlat_core::init::FLAG_10BIT,
            lowlat_core::init::FLAG_COLOR444,
        ] {
            assert_ne!(
                flag & not_emitted(Codec::H264),
                0,
                "{flag:#x} was granted on a codec with no profile for it"
            );
            assert_eq!(
                flag & not_emitted(Codec::H265),
                0,
                "{flag:#x} was refused by the codec rule on the codec that carries it"
            );
        }
    }

    /// **Ten bits or full chroma ask for the second codec, with its own bit
    /// clear or set**, as an established host answers an established client
    /// that prefers ten bits with its second-codec preference off; the full
    /// range alone asks for the first.
    #[test]
    fn ten_bits_or_full_chroma_ask_for_the_second_codec() {
        use lowlat_core::init::{FLAG_10BIT, FLAG_COLOR444, FLAG_FULL_RANGE, FLAG_HEVC};
        for (asked, codec) in [
            (0, Codec::H264),
            (FLAG_FULL_RANGE, Codec::H264),
            (FLAG_FULL_RANGE | FLAG_HEVC, Codec::H265),
            (FLAG_FULL_RANGE | FLAG_10BIT, Codec::H265),
            (FLAG_COLOR444, Codec::H265),
            (FLAG_HEVC | FLAG_10BIT | FLAG_COLOR444, Codec::H265),
        ] {
            assert_eq!(codec_asked(asked), codec, "{asked:#x}");
        }
    }

    /// **Preferring the third encoder refuses full chroma before any device is
    /// asked**, which is the census gate a mixed selection ends at, forced
    /// rather than read off the code.
    #[cfg(target_os = "linux")]
    #[test]
    fn full_chroma_is_refused_when_the_third_encoder_is_preferred() {
        let mut config = test_config(Codec::H265);
        config.backend = None;
        config.prefer_vulkan = true;
        let Err(gate) = sys::chroma_census(&config) else {
            panic!("the third encoder passed a census it cannot pass");
        };
        assert!(
            gate.contains("third encoder"),
            "the gate named {gate:?}, not the preferred encoder"
        );
    }

    /// A configuration that follows the display and captures `output`.
    #[cfg(any(target_os = "linux", windows))]
    fn capturing(output: &str) -> Config {
        Config {
            display: true,
            backend: None,
            output: Some(output.to_owned()),
            ..test_config(Codec::H265)
        }
    }

    /// **The census answers for the captured output's encoder alone**: each
    /// output asked about by name, and a refusal naming that output's own
    /// encoder -- the vendor's on the vendor's driver, the open stack's
    /// elsewhere -- never another part's. Off by default because the answers
    /// are the machine's; one with outputs on two kinds of part says the most.
    #[cfg(target_os = "linux")]
    #[test]
    #[ignore = "the answers are the machine's"]
    fn the_census_answers_for_the_captured_outputs_encoder() {
        let outputs = crate::display::Display::outputs();
        assert!(!outputs.is_empty(), "no output to ask about");
        for output in outputs {
            let vendor =
                crate::display::Display::driver(Some(&output.id)).as_deref() == Some("nvidia");
            let answer = sys::chroma_census(&capturing(&output.id));
            println!("{} (vendor {vendor}): {answer:?}", output.id);
            if let Err(gate) = answer {
                let own = if vendor {
                    "vendor encoder"
                } else {
                    "open encoder"
                };
                assert!(
                    gate.contains(own),
                    "{}: the refusal named {gate:?}, not its own encoder",
                    output.id
                );
            }
        }
    }

    /// **The census answers for the captured output's encoder alone**: each
    /// output of the desktop asked about by name, at both depths -- granted
    /// or refused by the vendor's encoder on an output of NVIDIA's GPU, and
    /// on Intel's by Intel's encoder asked for the depth; refused naming the
    /// output's GPU on any other. Off by default because the answers are the
    /// machine's; one with outputs on two vendors' GPUs says the most.
    #[cfg(windows)]
    #[test]
    #[ignore = "the answers are the machine's"]
    fn the_census_answers_for_the_captured_outputs_encoder() {
        let outputs = crate::display::Display::outputs();
        assert!(!outputs.is_empty(), "no output to ask about");
        for output in outputs {
            let adapter = crate::display::Display::locate(Some(&output.id))
                .expect("a listed output")
                .adapter;
            for ten_bit in [false, true] {
                let answer = sys::chroma_census(&Config {
                    ten_bit,
                    ..capturing(&output.id)
                });
                println!(
                    "{} on {}, ten-bit {ten_bit}: {answer:?}",
                    output.id, adapter.description
                );
                // The vendors' own GPUs, written out.
                if adapter.vendor == 0x10de {
                    if let Err(gate) = answer {
                        assert!(
                            gate.contains("vendor encoder"),
                            "{}: the refusal named {gate:?}",
                            output.id
                        );
                    }
                } else if adapter.vendor == 0x8086 && lowlat_drivers::vpl::has_current(&adapter) {
                    if let Err(gate) = answer {
                        assert!(
                            gate.contains("at this depth"),
                            "{}: refused before its encoder was asked, {gate:?}",
                            output.id
                        );
                    }
                } else {
                    assert!(
                        answer.is_err_and(|gate| gate.contains("output's GPU")),
                        "{}: not refused for its own GPU",
                        output.id
                    );
                }
            }
        }
    }

    /// **A stream moved between outputs on two vendors' GPUs keeps its
    /// guest**, each output encoded by its own GPU's encoder: a seat taken on
    /// the first, the stream asked for the second and back, the guest never
    /// ended, a keyframe after each move, and each output's pictures at its
    /// pace -- every one sent (`full_fps`), so a still desktop counts, and an
    /// encoder that takes one picture at a time never left with every other
    /// one. The outputs from `LOWLAT_OUTPUTS` (`DISPLAY2,DISPLAY5`), else the
    /// first two on different vendors' GPUs; `LOWLAT_CODEC=hevc` for the
    /// second codec. Needs an interactive desktop.
    #[cfg(windows)]
    #[test]
    #[ignore = "requires outputs on two vendors' GPUs and an interactive desktop"]
    fn a_stream_moved_between_two_gpus_outputs_keeps_its_guest() {
        use crate::display::Display;

        let _timer = lowlat_common::clock::TimerResolution::raise();
        let vendor = |id: &str| Display::locate(Some(id)).map(|output| output.adapter.vendor);
        let outputs: Vec<String> = match std::env::var("LOWLAT_OUTPUTS") {
            Ok(list) => list.split(',').map(str::to_owned).collect(),
            Err(_) => {
                let lit = Display::outputs();
                let first = lit.first().expect("an output").id.clone();
                let second = lit
                    .iter()
                    .map(|output| output.id.clone())
                    .find(|id| vendor(id) != vendor(&first))
                    .expect("an output on another vendor's GPU");
                vec![first, second]
            }
        };
        let codec = match std::env::var("LOWLAT_CODEC").as_deref() {
            Ok("hevc" | "h265") => Codec::H265,
            _ => Codec::H264,
        };
        let stream = Stream::start(Config {
            display: true,
            output: outputs.first().cloned(),
            backend: None,
            full_fps: true,
            // Past any display, so each output runs at its own refresh.
            fps: 240,
            ..test_config(codec)
        });
        let wake = lowlat_net::Wake::new().expect("wake");
        let seat = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");
        let mut captured = 0;
        for output in outputs.iter().chain(outputs.first()) {
            let (width, height, hz) = Display::shape_of_display(Some(output)).expect("a shape");
            if captured != 0 {
                stream.select_output(Some(output.clone()));
            }
            // **The move is taken once the stream says it captures another
            // output**; a keyframe after that is the new encoder's first
            // picture, which the old one, asked for none, never made.
            until_within(20_000.0, "the output captured", || {
                while seat.next_frame().is_some() {}
                stream.captured() != captured
            });
            captured = stream.captured();
            until_within(5_000.0, "a keyframe after the move", || {
                let mut keyframe = false;
                while let Some(frame) = seat.next_frame() {
                    keyframe |= is_keyframe(&frame);
                }
                keyframe
            });
            // Capture to collected, per picture as each arrives: this leg's
            // own, where the stage report may still be the last leg's.
            let began = lowlat_common::clock::Time::now();
            let mut latency = Vec::with_capacity(2048);
            until_within(10_000.0, "six seconds of pictures", || {
                while seat.next_frame().is_some() {
                    latency.push(seat.encode_latency_ms());
                }
                lowlat_common::clock::elapsed_ms(began) >= 6000.0
            });
            let rate = latency.len() as f64 * 1000.0 / lowlat_common::clock::elapsed_ms(began);
            latency.sort_by(f64::total_cmp);
            let rank = |percent: usize| {
                latency
                    .get(latency.len().saturating_sub(1) * percent / 100)
                    .copied()
                    .unwrap_or(0.0)
            };
            println!(
                "{output} {width}x{height}@{hz} on vendor {:#06x}: {rate:.1} pictures a second; \
                 capture to collected p50/p99 {:.3}/{:.3} ms",
                vendor(output).unwrap_or(0),
                rank(50),
                rank(99)
            );
            assert_eq!(seat.kicked(), None, "{output}: the guest was ended");
            assert_eq!(
                stream.picture(),
                Some((width, height)),
                "{output}: not its picture"
            );
            // **A still desktop's tick comes a refresh past its wait**, so its
            // pace falls short of the refresh by the loop's own time; every
            // other picture is half of it.
            assert!(
                rate >= 0.75 * f64::from(hz),
                "{output}: {rate:.1} pictures a second at {hz} Hz"
            );
        }
        drop(seat);
    }

    /// **A peer changes what it can decode with a message, not by
    /// reconnecting.** The loop hands the encoder back and names the codec to
    /// build instead.
    #[test]
    fn a_request_for_the_other_codec_hands_the_encoder_back() {
        let (shared, stream, arrivals) = parked();
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        held.declare(lowlat_core::init::FLAG_FULL_RANGE | lowlat_core::init::FLAG_HEVC);
        held.request_reconfigure();

        let mut roster = Roster::default();
        // **A loop that never hands the encoder back would hang here.** The
        // watchdog turns that into a failed assertion, which says what
        // happened; a hung test says only that something did. It waits on the
        // loop rather than on a fixed budget, so it costs nothing when the
        // loop returns as it should.
        let done = Arc::new(AtomicU32::new(0));
        let returned = Arc::clone(&done);
        let guarded = Arc::clone(&shared);
        let watchdog = std::thread::spawn(move || {
            let began = lowlat_common::clock::Time::now();
            while returned.load(Ordering::Acquire) == 0
                && lowlat_common::clock::elapsed_ms(began) < 2000.0
            {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            guarded.stopping.store(1, Ordering::Release);
        });
        let exit = encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H264),
            &mut roster,
            &mut fake_encoder(),
            None,
            None,
        );
        done.store(1, Ordering::Release);
        watchdog.join().expect("watchdog");
        shared.stopping.store(0, Ordering::Release);
        assert_eq!(
            exit,
            Exit::Reconfigure(Codec::H265, false, false),
            "the request for the other codec was not answered with one"
        );

        // **The guests outlive the encoder, and the proof is the second
        // run.** A seat is announced exactly once, when the guest claims it,
        // so nothing arrives on the channel this time: a loop that rebuilt its
        // roster would find no guests and publish to nobody, forever, while
        // every seat still reads as streaming.
        for guest in &mut roster.guests {
            guest.mark_skipping();
        }
        let ticker = watcher(&shared, |shared| shared.seats[0].ring.pop().is_some());
        let exit = encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H265),
            &mut roster,
            &mut fake_encoder(),
            None,
            None,
        );
        assert!(
            ticker.join().expect("ticker"),
            "the rebuilt loop published to nobody"
        );
        assert_eq!(exit, Exit::Stopped);
        assert_eq!(roster.active.len(), 1, "the seated guest was dropped");
        assert_eq!(roster.guests.len(), 1);
        assert_eq!(roster.controllers.len(), 1);
        drop(held);
    }

    /// The same request against a stream already producing what was asked for
    /// is a refresh, not a rebuild: there is nothing to build differently.
    ///
    /// **The request is made after the guest has settled**, because a guest
    /// that has just joined is owed a keyframe anyway. Asking before that
    /// would let the join keyframe stand in for the answer, and the check
    /// would pass with the request ignored entirely.
    #[test]
    fn a_request_for_what_is_already_running_is_answered_with_a_refresh() {
        let (shared, stream, arrivals) = parked();
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        held.declare(lowlat_core::init::FLAG_FULL_RANGE | lowlat_core::init::FLAG_HEVC);

        let mut roster = Roster::default();
        let forced = Arc::new(AtomicU32::new(0));
        let mut encoder = Fake {
            unit: vec![0x41; 900],
            queued: std::collections::VecDeque::new(),
            forced: Arc::clone(&forced),
            refuse: 0,
            mute: false,
            moves: Arc::default(),
        };

        let counted = Arc::clone(&forced);
        let asked = Arc::clone(&shared);
        let ticker = std::thread::spawn(move || {
            let began = lowlat_common::clock::Time::now();
            let mut settled = None;
            let mut answered = false;
            while lowlat_common::clock::elapsed_ms(began) < 3000.0 {
                // **Keep up on this guest's behalf.** A ring left to fill
                // latches the guest, and a latched guest is owed a keyframe
                // for a reason that has nothing to do with this test: the
                // check would then pass with the request ignored entirely.
                while let Some(index) = asked.seats[0].ring.pop() {
                    drop(asked.pool.claim(index));
                }
                let now = counted.load(Ordering::Relaxed);
                match settled {
                    // The join keyframe, which this test is not about.
                    None if now > 0 => {
                        settled = Some(now);
                        asked.seats[0].reconfigure.store(1, Ordering::Release);
                    }
                    Some(before) if now > before => {
                        answered = true;
                        break;
                    }
                    _ => {}
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            asked.stopping.store(1, Ordering::Release);
            answered
        });

        let exit = encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H265),
            &mut roster,
            &mut encoder,
            None,
            None,
        );
        assert!(
            ticker.join().expect("ticker"),
            "a settled guest asked to reinitialize and got nothing"
        );
        assert_eq!(
            exit,
            Exit::Stopped,
            "an encoder that already fits was rebuilt"
        );
        drop(held);
    }

    /// **A stopped encoder used to be a log line per pass, forever.** The
    /// guests kept their seats and received nothing, and the only thing that
    /// eventually noticed was each peer's own liveness deadline.
    #[test]
    fn an_encoder_that_stops_answering_ends_the_guests_with_a_reason() {
        let (shared, stream, arrivals) = parked();
        let held = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        held.declare(lowlat_core::init::FLAG_FULL_RANGE);

        let mut roster = Roster::default();
        let mut encoder = fake_encoder();
        encoder.refuse = u32::MAX;
        // A loop that never notices would hang here rather than fail.
        let done = Arc::new(AtomicU32::new(0));
        let returned = Arc::clone(&done);
        let guarded = Arc::clone(&shared);
        let watchdog = std::thread::spawn(move || {
            let began = lowlat_common::clock::Time::now();
            while returned.load(Ordering::Acquire) == 0
                && lowlat_common::clock::elapsed_ms(began) < 2000.0
            {
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
            guarded.stopping.store(1, Ordering::Release);
        });
        let exit = encode_loop(
            &shared,
            &arrivals,
            test_config(Codec::H264),
            &mut roster,
            &mut encoder,
            None,
            None,
        );
        done.store(1, Ordering::Release);
        watchdog.join().expect("watchdog");
        shared.stopping.store(0, Ordering::Release);
        assert_eq!(
            exit,
            Exit::Failed(status::ENCODE_FAILED),
            "an encoder that answered nothing was never noticed"
        );
        assert_eq!(
            held.kicked(),
            None,
            "the loop kicked before anyone was told"
        );

        // The reason is left on the seat by the caller of the loop, because
        // only the guest can turn it into a message.
        kick_all(&shared, &roster.active, status::ENCODE_FAILED);
        assert_eq!(held.kicked(), Some(status::ENCODE_FAILED));
    }

    /// **One refusal is not a stopped device.** A device can refuse a collect
    /// and answer the next, and ending every guest over that turns a hiccup
    /// into a disconnection.
    ///
    /// **Written against literals, not against the threshold.** Stating the
    /// count as `COLLECT_FAILURES - 1` makes the check move with the constant,
    /// so lowering the constant to one leaves this refusing nothing at all and
    /// passing while a single hiccup ends every session.
    #[test]
    fn a_single_refusal_is_not_a_stopped_encoder() {
        for refusals in [1u32, 2] {
            let (shared, stream, arrivals) = parked();
            let held = stream
                .seats()
                .take(wake_handle(), wake_handle(), Declared::default())
                .expect("a seat");
            held.declare(lowlat_core::init::FLAG_FULL_RANGE);

            let mut roster = Roster::default();
            let mut encoder = fake_encoder();
            encoder.refuse = refusals;
            let watchdog = watcher(&shared, |_| false);
            let exit = encode_loop(
                &shared,
                &arrivals,
                test_config(Codec::H264),
                &mut roster,
                &mut encoder,
                None,
                None,
            );
            watchdog.join().expect("watchdog");
            assert_eq!(
                exit,
                Exit::Stopped,
                "{refusals} refusal(s) in a row ended the guests"
            );
            drop(held);
        }
    }

    /// A reason reaches every seat, and a seat carries it until its guest
    /// reads it.
    #[test]
    fn a_reason_reaches_every_seat() {
        let (shared, stream, _arrivals) = parked();
        let first = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let second = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let active = [seat_of(0), seat_of(1)];

        assert_eq!(first.kicked(), None);
        kick_all(&shared, &active, status::NO_ROOM);
        assert_eq!(first.kicked(), Some(status::NO_ROOM));
        assert_eq!(second.kicked(), Some(status::NO_ROOM));
    }

    /// **A display gone past the wait ends the guests and costs no preference.**
    ///
    /// The wait's deadline promises the guests are told; and a display that is
    /// not there says nothing about what the device can code, so the codec and
    /// the colour a guest asked for stay asked for, for it and every guest
    /// after it.
    #[test]
    fn a_display_gone_past_the_wait_ends_the_guests_and_drops_no_preference() {
        let (shared, stream, _arrivals) = parked();
        let guest = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let mut roster = Roster::default();
        let mut config = Config {
            ten_bit: true,
            chroma_444: true,
            ..test_config(Codec::H265)
        };
        let mut previous_output = None;

        assert!(
            answer_no_display(&shared, &mut roster, &mut config, &mut previous_output),
            "the guests were kept waiting on a display that did not come back"
        );

        assert_eq!(
            guest.kicked(),
            Some(status::CAPTURE_UNAVAILABLE),
            "the guest was not told why"
        );
        assert_eq!(
            shared.refused.load(Ordering::Relaxed),
            0,
            "a preference was remembered as refused, for every guest after"
        );
        assert_eq!(config.codec, Codec::H265, "the codec came off");
        assert!(config.ten_bit, "ten-bit colour came off");
        assert!(config.chroma_444, "full chroma came off");
    }

    /// **An output asked for that never lit goes back to the one before it**,
    /// ending nobody, as an output that encodes nothing does -- and what the
    /// old one refused does not follow the guests back.
    #[test]
    fn an_output_that_never_lit_goes_back_and_ends_nobody() {
        let (shared, stream, _arrivals) = parked();
        let guest = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let mut roster = Roster::default();
        let mut config = Config {
            output: Some("DISPLAY9".to_owned()),
            ..test_config(Codec::H265)
        };
        let mut previous_output = Some(Some("DISPLAY1".to_owned()));
        shared
            .refused
            .store(lowlat_core::init::FLAG_10BIT, Ordering::Relaxed);

        assert!(
            !answer_no_display(&shared, &mut roster, &mut config, &mut previous_output),
            "the guests were ended over an output they can leave"
        );

        assert_eq!(config.output.as_deref(), Some("DISPLAY1"));
        assert!(
            previous_output.is_none(),
            "the way back was kept for a second use"
        );
        assert_eq!(guest.kicked(), None, "a guest was ended");
        assert_eq!(
            shared.refused.load(Ordering::Relaxed),
            0,
            "the other output's refusals came back with the guests"
        );
    }

    /// **A request that could not be granted ends nobody.**
    ///
    /// Every bit a peer declares is a preference, so a guest asks for a codec
    /// or a colour and takes what the stream turns out to be. Ending it over
    /// one the host could not meet is the one thing a preference must never
    /// cost, and this host did exactly that until 2026-09-01.
    #[test]
    fn a_request_that_could_not_be_granted_ends_nobody() {
        let (shared, stream, _arrivals) = parked();
        let asker = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let watcher = stream
            .seats()
            .take(wake_handle(), wake_handle(), Declared::default())
            .expect("a seat");
        let active = [seat_of(0), seat_of(1)];

        asker.request_reconfigure();
        assert!(reconfigure_asked(&shared, &active), "the request was lost");

        assert_eq!(asker.kicked(), None, "the guest that asked was ended");
        assert_eq!(
            watcher.kicked(),
            None,
            "a guest that asked for nothing was ended"
        );
    }

    /// Spin until `predicate` holds or the budget runs out, so a test reports
    /// what it was waiting for rather than hanging.
    fn until(what: &str, predicate: impl FnMut() -> bool) {
        until_within(5000.0, what, predicate);
    }

    /// The same with the budget stated, for runs whose length is the point.
    fn until_within(budget_ms: f64, what: &str, mut predicate: impl FnMut() -> bool) {
        let began = lowlat_common::clock::Time::now();
        while !predicate() {
            assert!(
                lowlat_common::clock::elapsed_ms(began) < budget_ms,
                "timed out waiting for {what}"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// **Every reason a duplicate is still owed to somebody.**
    ///
    /// The failure this guards is a screen that stops updating, which no other
    /// test looks for and which a person notices before any measurement does.
    /// Each arm is here because dropping it breaks something specific, and the
    /// heartbeat is here because this list is written by hand and may be
    /// incomplete.
    #[test]
    fn a_duplicate_is_still_sent_when_somebody_needs_it() {
        // The whole point: an unchanged picture nobody is waiting for.
        assert!(
            !must_send(false, false, false, false, 0.0, false),
            "an unchanged picture was sent with nothing owed, so nothing is ever suppressed"
        );

        // A changed picture always goes, whatever else is true.
        assert!(
            must_send(false, true, false, false, 0.0, false),
            "a changed picture was held"
        );

        // A refresh is owed: a guest has fallen out of the reference chain or
        // has just joined, and a still screen is exactly when it would wait
        // forever.
        assert!(
            must_send(false, false, true, false, 0.0, false),
            "a guest waiting for a keyframe was made to wait for the screen to move"
        );

        // The seats moved: an arrival has received nothing at all.
        assert!(
            must_send(false, false, false, true, 0.0, false),
            "a guest that just took a seat was sent nothing because the screen was still"
        );

        // The heartbeat bounds how long any mistake above can freeze a screen.
        assert!(
            !must_send(false, false, false, false, HEARTBEAT_MS - 1.0, false),
            "the heartbeat fired early, which costs a picture a second for nothing"
        );
        assert!(
            must_send(false, false, false, false, HEARTBEAT_MS, false),
            "the heartbeat did not fire on its own boundary"
        );
        assert!(
            must_send(false, false, false, false, HEARTBEAT_MS * 10.0, false),
            "a screen suppressed for ten heartbeats stayed suppressed"
        );
    }

    /// **The permission the boundary offered and the loop ignored.**
    ///
    /// `full_fps` reached the live configuration and the log and stopped
    /// there: an application that asked for every picture was suppressed
    /// exactly as one that had not. Nothing failed, which is why it survived
    /// -- a still desktop looks the same either way from the host's side.
    #[test]
    fn asking_for_every_picture_defeats_suppression() {
        assert!(
            must_send(true, false, false, false, 0.0, false),
            "an unchanged picture was suppressed for an application that asked for all of them"
        );

        // **A picture that settles is still sent, for a bounded run.** The
        // frame that carried the motion was coded against that instant's
        // budget; re-coding the settled picture is what walks the quantiser
        // down, and nothing else in this rule ever asks for it.
        assert!(
            must_send(false, false, false, false, 0.0, true),
            "a settling picture was suppressed, so nothing refines it"
        );
        // And the burst is the only new reason: with it spent, an unchanged
        // picture inside the heartbeat is suppressed exactly as before.
        assert!(
            !must_send(false, false, false, false, HEARTBEAT_MS - 1.0, false),
            "a still desk kept costing frames after the burst was out"
        );
        // And it is only a permission: it does not make an unasked-for stream
        // spend the bitrate.
        assert!(
            !must_send(false, false, false, false, 0.0, false),
            "suppression stopped working for everyone else"
        );
    }

    /// **Under a hold, a picture changing every other pass is never refined**,
    /// and one that stops changing is refined once the hold has passed, for
    /// the whole window after it.
    #[test]
    fn a_hold_skips_refining_between_frames_of_motion() {
        let step = 1000.0 / 60.0;
        let mut settle = None;
        let mut now = 0.0;
        for pass in 0..60 {
            now += step;
            let changed = pass % 2 == 0;
            assert!(
                !refining(&mut settle, changed, now, REFINE_HOLD_MS),
                "refined between frames at {now:.0} ms"
            );
        }
        // The last pass above was unchanged; the one before it changed.
        let changed_at = now - step;
        while now + step - changed_at < REFINE_HOLD_MS {
            now += step;
            assert!(!refining(&mut settle, false, now, REFINE_HOLD_MS));
        }
        now += step;
        assert!(
            refining(&mut settle, false, now, REFINE_HOLD_MS),
            "not refined after the hold"
        );
        now += SETTLED_MS - 3.0 * step;
        assert!(
            refining(&mut settle, false, now, REFINE_HOLD_MS),
            "the window was spent in the hold"
        );
    }

    /// **A settling picture is refined until the encoder goes quiet, counted
    /// once the change is paid for.** The figures are a page of text changing
    /// on a 2 Mbit/s path at 60: the change codes 46 KB, eleven pictures of the
    /// rate, and the encoder starves the pictures after it while it repays --
    /// small pictures that say nothing about the page being sharp.
    #[test]
    fn a_settling_picture_is_refined_until_the_encoder_goes_quiet() {
        let (rate, fps) = (2_000_000.0, 60);
        let step = 1000.0 / 60.0;
        let mut settle = None;
        assert!(
            !refining(&mut settle, true, 0.0, 0.0),
            "the change itself is no refinement"
        );
        let pass = |settle: &mut Option<Settle>, now: f64, coded: usize| {
            if let Some(running) = settle.as_mut() {
                running.took(coded, coded, now, rate, fps);
            }
            refining(settle, false, now, 0.0)
        };
        let mut now = 0.0;
        assert!(pass(&mut settle, now, 46_000), "the change was not refined");
        // Repaid at about 170 ms; quiet only from then, so settled near 370.
        while now < 350.0 {
            now += step;
            assert!(
                pass(&mut settle, now, 100),
                "settled at {now:.0} ms, while the encoder was repaying the change"
            );
        }
        while now < 400.0 {
            now += step;
            pass(&mut settle, now, 100);
        }
        assert!(
            settle.is_none(),
            "still refining at {now:.0} ms with nothing to spend"
        );

        // **A picture that refines restarts the quiet.**
        let mut settle = None;
        refining(&mut settle, true, 0.0, 0.0);
        let mut now = 0.0;
        while now < 150.0 {
            now += step;
            pass(&mut settle, now, 100);
        }
        assert!(pass(&mut settle, now, 3_000), "a refining picture ended it");
        let refined_at = now;
        // Eleven pictures: 183 ms of quiet, short of the window.
        for _ in 0..11 {
            now += step;
            assert!(
                pass(&mut settle, now, 100),
                "settled {:.0} ms after a refining picture",
                now - refined_at
            );
        }

        // **And it ends at the bound** however much the encoder goes on
        // spending.
        let mut settle = None;
        refining(&mut settle, true, 0.0, 0.0);
        let mut now = 0.0;
        while now < REFINE_CAP_MS - step {
            now += step;
            assert!(
                pass(&mut settle, now, 4_000),
                "ended at {now:.0} ms while still refining"
            );
        }
        assert!(
            !pass(&mut settle, REFINE_CAP_MS, 4_000),
            "went on past the bound"
        );
    }

    /// **Small is a share of the rate.** At 1 Mbit/s and 120 a second a
    /// picture's whole share is about a kilobyte, so a fixed kilobyte would
    /// call every picture small; at 10 Mbit/s real text goes on coding a
    /// kilobyte or two a picture long after it is sharp, which a fixed
    /// kilobyte called refining until the bound.
    #[test]
    fn small_is_a_share_of_what_a_picture_may_cost() {
        let mut slow = Settle::new(0.0);
        slow.took(0, 0, 100.0, 1_000_000.0, 120);
        slow.took(500, 500, 110.0, 1_000_000.0, 120);
        assert!(
            (slow.loud_ms - 110.0).abs() < 1e-9,
            "half a kilobyte passed for small where a picture may cost one"
        );
        let mut fast = Settle::new(0.0);
        fast.took(1_500, 1_500, 100.0, 10_000_000.0, 60);
        assert!(
            fast.loud_ms.abs() < 1e-9,
            "a kilobyte and a half counted as refining at 10 Mbit/s"
        );
    }

    /// **A finished picture is collected within a poll, not within a frame.**
    ///
    /// The loop only polls the encoder while it holds something, and the flag
    /// that says so has to be read after the submit rather than before it.
    /// Read before, the pass that submits a picture concludes there is nothing
    /// to collect and sleeps to the next frame tick, so every picture sits
    /// finished for a whole interval and the latency reported to a peer grows
    /// by one frame.
    ///
    /// **Pacing does not show this and neither does the frame rate.** Both stay
    /// exactly right while every picture is a frame late, which is how it
    /// reached a live session: the stage to watch is `encode`, not `interval`.
    /// The fake encoder answers immediately, so anything approaching an
    /// interval here is waiting rather than encoding.
    #[test]
    fn a_finished_picture_does_not_wait_for_the_next_frame() {
        let harness = Harness::start();
        let seat = harness.seat();

        // The report is published on a frame count, so the run has to reach it.
        let mut received = 0usize;
        until_within(30_000.0, "the timing report", || {
            while seat.next_frame().is_some() {
                received += 1;
            }
            received > REPORT_FRAMES as usize && harness.stream.timings().encode.p50 > 0.0
        });

        let report = harness.stream.timings();
        let interval = 1000.0 / 240.0;
        println!(
            "encode p50 {:.3} ms p99 {:.3} ms against a {interval:.3} ms interval",
            report.encode.p50, report.encode.p99
        );
        // **The tail is where this lives, not the median.** Only the pass that
        // submits is affected, so half the picture is collected normally and
        // the median barely moves: measured, the median was 1.08 ms either way
        // while the tail went from 1.07 to 16.6. Watching the median is how it
        // shipped.
        assert!(
            report.encode.p99 < interval,
            "a picture that was ready immediately took {:.3} ms at the tail, which is a whole \
             {interval:.3} ms frame interval -- it waited for the frame clock rather than the \
             poll (median {:.3} ms, which is why the median is not what is asserted)",
            report.encode.p99,
            report.encode.p50
        );
    }

    /// The whole handoff, end to end: a guest takes a seat, the loop admits it
    /// at the top of a frame, and frames arrive.
    #[test]
    fn a_seated_guest_receives_frames() {
        let harness = Harness::start();
        let seat = harness.seat();

        let mut received = 0usize;
        until("frames to arrive", || {
            while let Some(frame) = seat.next_frame() {
                assert_eq!(frame.bytes().len(), 900, "a frame arrived truncated");
                received += 1;
            }
            received >= 8
        });
    }

    /// **The loop empties a leaving seat's ring, and nothing else can.** The
    /// guest stops touching the ring before it is marked, so a push already in
    /// flight lands after that; every index left there is a pool slot that
    /// never comes back, and a host that leaks one per session runs out.
    /// *Named regression test.*
    #[test]
    fn a_guest_that_leaves_strands_no_pool_slot() {
        let harness = Harness::start();
        let seat = harness.seat();

        // Deliberately not consumed, so the ring is holding slots when the
        // seat goes. Consuming them would release the holds by the ordinary
        // path and prove nothing about the drain.
        until("the ring to hold frames", || {
            harness.stream.shared.pool.free_slots() < POOL_SLOTS
        });
        drop(seat);

        until("every slot to come back", || {
            harness.stream.shared.pool.free_slots() == POOL_SLOTS
        });
    }

    /// A frame a guest did not get is a broken reference chain, whatever the
    /// reason it was dropped: a ring that refused, or a pool with nothing
    /// free. Both must latch the guest and both must reach the refresh that
    /// recovers it. Neither the pool path nor the ring path asks for a refresh
    /// on its own, so removing either one fails this. *Named regression test.*
    #[test]
    fn a_guest_whose_ring_fills_is_latched_and_a_refresh_is_asked_for() {
        // The real pool, where a single guest that reads nothing fills its own
        // ring while slots are still free. So the loss here is the publish
        // refusing, and nothing else.
        let harness = Harness::start();
        let _seat = harness.seat();

        // **More than one, and that is the whole test.** A joining guest
        // starts latched and asks for its first refresh on arrival, so a
        // single request says nothing about what happens when a ring fills.
        // The second one can only come from the shortfall being acted on.
        until("a refresh after the join refresh", || {
            harness.forced.load(Ordering::Relaxed) >= 2
        });
    }

    /// The other way to lose a frame: nothing free to copy it into. It latches
    /// every guest, because the frame reached none of them, and it has to ask
    /// for the refresh itself -- the pass that would otherwise ask is the one
    /// that could not take a slot. *Named regression test.*
    #[test]
    fn a_frame_with_no_pool_slot_free_latches_and_asks_for_a_refresh() {
        // One slot, so the first published frame holds it and the next finds
        // nothing free while the guest's ring still has room. That is the pool
        // path with the ring path kept out of it.
        let harness = Harness::with_pool(1);
        let _seat = harness.seat();

        until("a refresh after the join refresh", || {
            harness.forced.load(Ordering::Relaxed) >= 2
        });
    }

    /// The construction path the fake encoder skips entirely: a real device,
    /// a real encoder, and the frames a guest would actually be sent.
    ///
    /// Needs a render node, so it is off by default. Run with
    /// `cargo test -p lowlat-host -- --ignored the_real_encoder`.
    #[test]
    #[ignore = "requires a render node"]
    fn the_real_encoder_serves_a_seated_guest() {
        let stream = Stream::start(Config {
            quality: lowlat_encode::Quality::default(),
            ten_bit: false,
            chroma_444: false,
            audio: None,
            convert: None,
            prefer_vulkan: false,
            audio_on: false,
            accept_microphone: false,
            audio_kbps: 128,
            allow_raw_audio: false,
            output: None,
            display: false,
            virtual_fallback: false,
            wake_display: false,
            hold_memory_clock: false,
            own_display: OwnDisplay::default(),
            width: 1920,
            height: 1080,
            fps: 60,
            cg_level: 1,
            full_fps: false,
            codec: Codec::H264,
            backend: Some(Backend::Open),
            configured_mbps: 10.0,
            min_mbps: 1.0,
            detail_rows: 0,
        });
        let wake = lowlat_net::Wake::new().expect("wake");
        let seat = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");

        let mut received = 0usize;
        let mut bytes = 0usize;
        let mut first_is_a_refresh = None;
        until("real frames to arrive", || {
            while let Some(frame) = seat.next_frame() {
                // A coded unit begins with a start code, so this says the
                // bytes are a bitstream and not an empty or partial slot.
                assert_eq!(
                    frame.bytes().get(..4),
                    Some([0, 0, 0, 1].as_slice()),
                    "frame {received} does not begin with a start code"
                );
                if first_is_a_refresh.is_none() {
                    // A sequence parameter set, which only a refresh carries.
                    first_is_a_refresh = frame.bytes().get(4).map(|byte| byte & 0x1F == 7);
                }
                bytes += frame.bytes().len();
                received += 1;
            }
            received >= 60
        });

        // **The first frame a joining guest sees has to be a refresh.** It has
        // no reference chain yet, so anything else decodes to nothing.
        assert_eq!(
            first_is_a_refresh,
            Some(true),
            "the first frame a joining guest received was not a refresh"
        );
        println!("received {received} frames, {bytes} bytes");
    }

    /// Write what a seated guest actually receives, so the exact bytes can be
    /// put through an independent decoder.
    ///
    /// Needs a render node, so it is off by default.
    #[test]
    #[ignore = "requires a render node"]
    fn dump_what_a_guest_receives() {
        let rows: u32 = std::env::var("LOWLAT_DETAIL_ROWS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        // **Reachable at the configuration a live stream runs**, because that
        // is the only way this dump answers what a guest was actually sent. A
        // fault appearing on one output, one codec and one size is not
        // reproduced by a synthetic source at another.
        let codec = match std::env::var("LOWLAT_CODEC").as_deref() {
            Ok("hevc" | "h265") => Codec::H265,
            _ => Codec::H264,
        };
        let output = std::env::var("LOWLAT_OUTPUT").ok();
        // A still desktop sends about one picture a second, so a dump of a
        // real output needs the suppression off or it never fills.
        let full_fps = std::env::var("LOWLAT_FULL_FPS").is_ok();
        let display = output.is_some();
        let width: u32 = std::env::var("LOWLAT_W")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1920);
        let height: u32 = std::env::var("LOWLAT_H")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1080);
        let stream = Stream::start(Config {
            quality: lowlat_encode::Quality::default(),
            ten_bit: std::env::var("LOWLAT_TEN_BIT").is_ok_and(|v| v != "0"),
            // **The colour a guest negotiated, not the one a session starts
            // at.** A fault that appears only at full chroma is not reproduced
            // by a dump of the subsampled stream, and the negotiation cannot
            // be driven from here; this is the configuration the loop would
            // have been rebuilt into.
            chroma_444: std::env::var("LOWLAT_CHROMA").is_ok_and(|v| v == "444"),
            audio: None,
            convert: None,
            prefer_vulkan: false,
            audio_on: false,
            accept_microphone: false,
            audio_kbps: 128,
            allow_raw_audio: false,
            output,
            display,
            virtual_fallback: false,
            wake_display: false,
            hold_memory_clock: false,
            own_display: OwnDisplay::default(),
            width,
            height,
            fps: 60,
            cg_level: 1,
            full_fps,
            codec,
            // The third encoder is only ever chosen over an unnamed backend
            // on a real output, so a dump of its stream leaves the backend
            // unnamed and lets the preference decide.
            backend: if std::env::var("LOWLAT_VULKAN_ENCODE").is_ok_and(|v| v == "1") {
                None
            } else {
                Some(Backend::Open)
            },
            configured_mbps: 10.0,
            min_mbps: 1.0,
            detail_rows: rows,
        });
        let wake = lowlat_net::Wake::new().expect("wake");
        let seat = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");

        let mut out = Vec::new();
        let mut sizes = Vec::new();
        until_within(30_000.0, "frames", || {
            while let Some(frame) = seat.next_frame() {
                sizes.push((frame.bytes().len(), is_keyframe(&frame)));
                out.extend_from_slice(frame.bytes());
            }
            sizes.len() >= 400
        });
        let path =
            std::env::var("LOWLAT_SEAT_DUMP").unwrap_or_else(|_| "/tmp/lowlat-seat.h264".into());
        std::fs::write(&path, &out).expect("write");
        // One access-unit length per line, so a consumer can feed a decoder
        // the way a guest's loop does rather than as one stream.
        let index: String = sizes.iter().map(|(len, _)| format!("{len}\n")).collect();
        std::fs::write("/tmp/lowlat-seat.idx", index).expect("write index");
        let body = 1193usize;
        let fragments = |len: usize| (len + 10 + 4).div_ceil(body);
        let multi = sizes.iter().filter(|(len, _)| fragments(*len) > 1).count();
        let largest = sizes.iter().map(|(len, _)| *len).max().unwrap_or(0);
        println!(
            "detail_rows={rows}: {} units, {} bytes, largest {largest} ({} fragments), \
             {multi} need more than one fragment",
            sizes.len(),
            out.len(),
            fragments(largest)
        );
        for (at, (len, key)) in sizes.iter().take(6).enumerate() {
            println!("  unit {at}: {len} bytes, keyframe {key}");
        }
    }

    /// **A refresh is counted where it was asked for, and only there.**
    ///
    /// The counter exists to say whether a stream is spending its rate on
    /// recovery, so the thing that has to be shown is that it moves under back
    /// pressure and stays still without it. A seat nobody drains fills its
    /// publish ring, the ring refuses, every guest behind it latches, and the
    /// gate grants a refresh: that path must land on `no_room` or `no_slot`.
    /// A seat drained promptly must not.
    ///
    /// A real pipeline, so it needs a render node and is off by default. Run
    /// with `cargo test -p lowlat-host -- --ignored a_refresh_is_counted`.
    #[test]
    #[ignore = "requires a render node"]
    fn a_refresh_is_counted_where_it_was_asked_for() {
        // The control first. Frames are taken as fast as they are made, so
        // nothing is ever behind and nothing asks for a recovery.
        let calm = {
            let stream = report_stream();
            let wake = lowlat_net::Wake::new().expect("wake");
            let seat = stream
                .seats()
                .take(
                    wake.handle().expect("handle"),
                    wake.handle().expect("a second handle"),
                    Declared::default(),
                )
                .expect("a free seat");
            let mut received = 0usize;
            let mut keyframes = 0usize;
            until_within(30_000.0, "the calm window to report", || {
                while let Some(frame) = seat.next_frame() {
                    received += 1;
                    if is_keyframe(&frame) {
                        keyframes += 1;
                    }
                }
                received >= REPORT_FRAMES as usize + 60
            });
            let counted = stream.shared.refreshes.read();
            println!("calm: {received} frames, {keyframes} keyframes on the wire, {counted:?}");
            // **The wire is the independent witness.** The count is taken
            // inside the loop and the keyframes are what left it, so a counter
            // wired to the wrong thing disagrees with them.
            assert!(
                u64::from(counted.sent) <= keyframes as u64,
                "more refreshes counted than keyframes reached the wire: {counted:?} against \
                 {keyframes}"
            );
            counted
        };
        assert_eq!(
            calm.reinit, 0,
            "a run that reconfigured nothing counted a reinitialization refresh"
        );
        assert_eq!(
            calm.too_large, 0,
            "a frame that fitted its slot counted as one that did not"
        );

        // Now the pressure. The seat is taken and never read, so the publish
        // ring fills, refuses, and every frame after that is one its guest
        // missed.
        let squeezed = {
            let stream = report_stream();
            let wake = lowlat_net::Wake::new().expect("wake");
            let _seat = stream
                .seats()
                .take(
                    wake.handle().expect("handle"),
                    wake.handle().expect("a second handle"),
                    Declared::default(),
                )
                .expect("a free seat");
            until_within(30_000.0, "the squeezed window to report", || {
                stream
                    .shared
                    .refreshes
                    .read()
                    .counts()
                    .iter()
                    .any(|n| *n > 0)
            });
            let counted = stream.shared.refreshes.read();
            println!("squeezed: {counted:?}");
            counted
        };

        assert!(
            squeezed.no_room > 0 || squeezed.no_slot > 0,
            "a guest that never took a frame produced no refresh: {squeezed:?}"
        );
        assert!(
            squeezed.sent > 0,
            "refreshes were granted and none reached the encoder: {squeezed:?}"
        );
        assert_eq!(
            squeezed.reinit, 0,
            "back pressure was attributed to a reinitialization: {squeezed:?}"
        );
        assert!(
            squeezed.sent > calm.sent,
            "back pressure asked for no more refreshes than an idle stream: {squeezed:?} against \
             {calm:?}"
        );
    }

    /// A stream shaped for the refresh test: real pipeline, no display, and a
    /// rate low enough that a guest which never drains runs out of room.
    fn report_stream() -> Stream {
        Stream::start(Config {
            ten_bit: false,
            chroma_444: false,
            audio: None,
            convert: None,
            prefer_vulkan: false,
            audio_on: false,
            accept_microphone: false,
            audio_kbps: 128,
            allow_raw_audio: false,
            output: None,
            display: false,
            virtual_fallback: false,
            wake_display: false,
            hold_memory_clock: false,
            own_display: OwnDisplay::default(),
            width: 1920,
            height: 1080,
            fps: 60,
            codec: Codec::H264,
            quality: lowlat_encode::Quality::default(),
            backend: Some(Backend::Open),
            configured_mbps: 10.0,
            min_mbps: 1.0,
            detail_rows: 0,
            full_fps: false,
            cg_level: 1,
        })
    }

    /// Run the real pipeline at `fps` until it has reported, and print the
    /// table docs/05-host.md section 10 asks for.
    fn measure(fps: u32, frames: usize) -> Report {
        let stream = Stream::start(Config {
            quality: lowlat_encode::Quality::default(),
            ten_bit: false,
            chroma_444: false,
            audio: None,
            convert: None,
            prefer_vulkan: false,
            audio_on: false,
            accept_microphone: false,
            audio_kbps: 128,
            allow_raw_audio: false,
            output: None,
            display: false,
            virtual_fallback: false,
            wake_display: false,
            hold_memory_clock: false,
            own_display: OwnDisplay::default(),
            width: 1920,
            height: 1080,
            fps,
            codec: Codec::H264,
            backend: Some(Backend::Open),
            configured_mbps: 10.0,
            min_mbps: 1.0,
            detail_rows: 0,
            full_fps: false,
            cg_level: 1,
        });
        let wake = lowlat_net::Wake::new().expect("wake");
        let seat = stream
            .seats()
            .take(
                wake.handle().expect("handle"),
                wake.handle().expect("a second handle"),
                Declared::default(),
            )
            .expect("a free seat");

        let mut received = 0usize;
        // Long enough for the report to be due at the paced rate, which is
        // ten seconds of frames plus the margin a first refresh costs.
        let budget = 4.0 * 1000.0 * frames as f64 / f64::from(fps.max(1)) + 5000.0;
        until_within(budget, "the run to finish", || {
            while seat.next_frame().is_some() {
                received += 1;
            }
            // The report is published on a frame count, so a run shorter than
            // that reads zeros.
            received >= frames && stream.timings().encode.p50 > 0.0
        });

        let report = stream.timings();
        println!("  fps target {fps}, {received} frames");
        for (name, stage) in [
            ("acquire ", report.acquire),
            ("pointer ", report.pointer),
            ("encode  ", report.encode),
            ("publish ", report.publish),
            ("interval", report.interval),
        ] {
            println!(
                "    {name}  p50 {:7.3} ms  p95 {:7.3} ms  p99 {:7.3} ms",
                stage.p50, stage.p95, stage.p99
            );
        }
        println!(
            "    host stages p50 {:.3} ms, p99 {:.3} ms",
            report.host_p50(),
            report.host_p99()
        );
        report
    }

    /// **Gate A item 7.** Every stage reports its percentiles, and the
    /// host-side stages sum to less than one frame interval at the negotiated
    /// rate. A pipeline that cannot clear a frame within a frame interval
    /// cannot hold the frame rate, so this is the floor rather than a target.
    ///
    /// Needs a render node, so it is off by default.
    #[test]
    #[ignore = "requires a render node"]
    fn the_host_stages_clear_a_frame_within_a_frame_interval() {
        let report = measure(60, REPORT_FRAMES as usize + 60);
        let interval = 1000.0 / 60.0;

        assert!(
            report.acquire.p50 > 0.0,
            "the acquire stage reported nothing"
        );
        assert!(report.encode.p50 > 0.0, "the encode stage reported nothing");
        assert!(
            report.host_p50() < interval,
            "the host stages take {:.3} ms at the median, past a {interval:.3} ms frame",
            report.host_p50()
        );
        assert!(
            report.host_p99() < interval,
            "the host stages take {:.3} ms at p99, past a {interval:.3} ms frame",
            report.host_p99()
        );
    }

    /// **Gate A item 6.** The per-stage times sum to more than the wall-clock
    /// interval between frames, and stages that sum past the interval they fit
    /// inside can only have run concurrently.
    ///
    /// **Measured unpaced.** At sixty frames a second on this hardware the
    /// pipeline idles most of the interval, so the sum is under it whether the
    /// stages overlap or not and the arithmetic proves nothing. Removing the
    /// frame clock makes the interval the pipeline's own throughput, which is
    /// where the question has an answer: a serialised loop's interval is the
    /// sum of its stages, and an overlapped one's is the longest of them.
    ///
    /// Needs a render node, so it is off by default.
    #[test]
    #[ignore = "requires a render node"]
    fn encode_overlaps_the_next_frames_preparation() {
        let report = measure(100_000, REPORT_FRAMES as usize + 60);
        let stages = report.acquire.p50 + report.encode.p50 + report.publish.p50;

        assert!(
            stages > report.interval.p50,
            "stages sum to {stages:.3} ms inside a {:.3} ms interval, which is what a \
             serialised pipeline looks like",
            report.interval.p50
        );
        println!(
            "    stages {stages:.3} ms across a {:.3} ms interval, overlap {:.3} ms",
            report.interval.p50,
            stages - report.interval.p50
        );
    }

    /// The pool slot and the send ring are sized from the same arithmetic, so
    /// a frame that fits a slot is a frame the window can carry. Sizing either
    /// alone lets the loop copy a frame nothing could send.
    #[test]
    fn the_largest_frame_a_slot_holds_is_the_largest_a_window_carries() {
        assert_eq!(
            fragments_for(max_frame_bytes()),
            gate::ceiling(f32::MAX),
            "the pool slot and the peer's ring depth have parted company"
        );
        assert_eq!(
            fragments_for(max_frame_bytes() + 1),
            gate::ceiling(f32::MAX) + 1,
            "the slot is not the largest frame that fits"
        );
    }
}
